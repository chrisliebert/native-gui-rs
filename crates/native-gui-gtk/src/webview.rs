//! WebView on GTK: a WebKitGTK 6 `WebKitWebView` filling the host container.
//!
//! The `webkitgtk-6.0` library is LGPL-2.1 and is loaded dynamically, the
//! usual way GTK applications use it; building needs its development
//! package (`libwebkitgtk-6.0-dev` on Debian and Ubuntu).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use gtk4 as gtk;
use webkit6::prelude::*;

use native_gui_core::advanced::{EngineInfo, OperationId};
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::events::UiEvent;
use native_gui_core::webview::{
    bridge_script, decode_script_result, deliver_script, matches_app_target, WebViewBackend,
    WebViewCommand, WebViewContent, WebViewError, WebViewOptions, WebViewState,
};
use native_gui_core::WidgetId;

use crate::{GtkBackend, NativeWidget};

/// Name of the script message handler behind `window.nativeGui`.
const HANDLER: &str = "nativeGui";

/// State shared with the engine's signal handlers.
struct Shared {
    options: WebViewOptions,
    /// URL of the load the application started, which the policy check lets
    /// through once.
    app_target: Option<String>,
    /// Cleared when the widget is removed, so late callbacks stay quiet.
    alive: bool,
}

/// One hosted WebKit view.
pub(crate) struct GtkWebView {
    view: webkit6::WebView,
    shared: Rc<RefCell<Shared>>,
}

fn engine_info() -> EngineInfo {
    EngineInfo {
        name: "WebKitGTK".into(),
        version: format!(
            "{}.{}.{}",
            webkit6::functions::major_version(),
            webkit6::functions::minor_version(),
            webkit6::functions::micro_version()
        ),
    }
}

fn push(events: &Rc<RefCell<VecDeque<UiEvent>>>, shared: &Rc<RefCell<Shared>>, event: UiEvent) {
    if shared.borrow().alive {
        events.borrow_mut().push_back(event);
    }
}

impl GtkBackend {
    fn gtk_webview(&self, host: WidgetId) -> GuiResult<&GtkWebView> {
        if !self.widgets.contains_key(&host) {
            return Err(GuiError::WidgetNotFound(host.0));
        }
        self.webviews
            .get(&host)
            .ok_or_else(|| WebViewError::NotAWebView(host).into())
    }

    /// Stops a removed widget's engine and silences its callbacks.
    pub(crate) fn forget_webview(&mut self, host: WidgetId) {
        if let Some(webview) = self.webviews.remove(&host) {
            webview.shared.borrow_mut().alive = false;
            webview.view.stop_loading();
            webview.view.try_close();
        }
    }

    fn connect_webview_signals(&self, host: WidgetId, webview: &GtkWebView) {
        let view = &webview.view;
        let events = Rc::clone(&self.events);
        let shared = Rc::clone(&webview.shared);
        view.connect_load_changed(move |view, event| {
            let url = view.uri().map(|uri| uri.to_string()).unwrap_or_default();
            match event {
                webkit6::LoadEvent::Started => push(
                    &events,
                    &shared,
                    UiEvent::WebViewLoadStarted {
                        widget_id: host,
                        url,
                    },
                ),
                webkit6::LoadEvent::Finished => push(
                    &events,
                    &shared,
                    UiEvent::WebViewLoadFinished {
                        widget_id: host,
                        url,
                    },
                ),
                _ => {}
            }
        });

        let events = Rc::clone(&self.events);
        let shared = Rc::clone(&webview.shared);
        view.connect_load_failed(move |_view, _event, uri, error| {
            push(
                &events,
                &shared,
                UiEvent::WebViewLoadFailed {
                    widget_id: host,
                    url: uri.to_owned(),
                    error: error.message().to_owned(),
                },
            );
            // Let WebKit show its own error page as well.
            false
        });

        let events = Rc::clone(&self.events);
        let shared = Rc::clone(&webview.shared);
        view.connect_title_notify(move |view| {
            if let Some(title) = view.title() {
                push(
                    &events,
                    &shared,
                    UiEvent::WebViewTitleChanged {
                        widget_id: host,
                        title: title.to_string(),
                    },
                );
            }
        });

        let events = Rc::clone(&self.events);
        let shared = Rc::clone(&webview.shared);
        view.connect_decide_policy(move |_view, decision, kind| {
            let url = || {
                decision
                    .downcast_ref::<webkit6::NavigationPolicyDecision>()
                    .and_then(|navigation| navigation.navigation_action())
                    .and_then(|action| action.request())
                    .and_then(|request| request.uri())
                    .map(|uri| uri.to_string())
                    .unwrap_or_default()
            };
            match kind {
                webkit6::PolicyDecisionType::NavigationAction => {
                    let url = url();
                    // History moves and reloads revisit pages that were
                    // already allowed.
                    let revisit = decision
                        .downcast_ref::<webkit6::NavigationPolicyDecision>()
                        .and_then(|navigation| navigation.navigation_action())
                        .is_some_and(|action| {
                            matches!(
                                action.navigation_type(),
                                webkit6::NavigationType::BackForward
                                    | webkit6::NavigationType::Reload
                            )
                        });
                    if revisit {
                        return false;
                    }
                    let allowed = {
                        let mut state = shared.borrow_mut();
                        let app_load = state
                            .app_target
                            .as_deref()
                            .is_some_and(|target| matches_app_target(target, &url));
                        if app_load {
                            state.app_target = None;
                            true
                        } else {
                            state.options.allows(&url)
                        }
                    };
                    if !allowed {
                        decision.ignore();
                        push(
                            &events,
                            &shared,
                            UiEvent::WebViewNavigationBlocked {
                                widget_id: host,
                                url,
                            },
                        );
                        return true;
                    }
                    false
                }
                webkit6::PolicyDecisionType::NewWindowAction => {
                    let url = url();
                    decision.ignore();
                    push(
                        &events,
                        &shared,
                        UiEvent::WebViewNavigationBlocked {
                            widget_id: host,
                            url,
                        },
                    );
                    true
                }
                _ => false,
            }
        });

        // Script-opened windows (`window.open`) arrive here rather than as a
        // policy decision. WebView does not open windows. WebKit often asks
        // for the window before it knows the URL, so a hidden related view
        // takes the request, refuses its first navigation and reports that
        // URL.
        let events = Rc::clone(&self.events);
        let shared = Rc::clone(&webview.shared);
        view.connect_create(move |view, action| {
            let url = action
                .request()
                .and_then(|request| request.uri())
                .map(|uri| uri.to_string())
                .unwrap_or_default();
            if !url.is_empty() && url != "about:blank" {
                push(
                    &events,
                    &shared,
                    UiEvent::WebViewNavigationBlocked {
                        widget_id: host,
                        url,
                    },
                );
                return None;
            }
            let probe = webkit6::WebView::builder().related_view(view).build();
            let holder = Rc::new(RefCell::new(Some(probe.clone())));
            let events = Rc::clone(&events);
            let shared = Rc::clone(&shared);
            probe.connect_decide_policy(move |_probe, decision, _kind| {
                let url = decision
                    .downcast_ref::<webkit6::NavigationPolicyDecision>()
                    .and_then(|navigation| navigation.navigation_action())
                    .and_then(|action| action.request())
                    .and_then(|request| request.uri())
                    .map(|uri| uri.to_string())
                    .unwrap_or_default();
                decision.ignore();
                if let Some(probe) = holder.borrow_mut().take() {
                    push(
                        &events,
                        &shared,
                        UiEvent::WebViewNavigationBlocked {
                            widget_id: host,
                            url,
                        },
                    );
                    gtk::glib::idle_add_local_once(move || probe.try_close());
                }
                true
            });
            Some(probe.upcast())
        });

        let events = Rc::clone(&self.events);
        let shared = Rc::clone(&webview.shared);
        view.connect_web_process_terminated(move |_view, reason| {
            push(
                &events,
                &shared,
                UiEvent::WebViewEngineFailed {
                    widget_id: host,
                    error: format!("web process ended: {reason:?}"),
                },
            );
        });

        // Page permission requests (camera, location, notifications) are
        // refused; WebView has no API to grant them yet.
        view.connect_permission_request(|_view, request| {
            request.deny();
            true
        });

        if let Some(manager) = view.user_content_manager() {
            let events = Rc::clone(&self.events);
            let shared = Rc::clone(&webview.shared);
            let source_view = view.downgrade();
            manager.connect_script_message_received(Some(HANDLER), move |_manager, value| {
                let source = source_view
                    .upgrade()
                    .and_then(|view| view.uri())
                    .map(|uri| uri.to_string())
                    .unwrap_or_default();
                push(
                    &events,
                    &shared,
                    UiEvent::WebViewMessage {
                        widget_id: host,
                        source,
                        body: value.to_str().to_string(),
                    },
                );
            });
        }
    }
}

impl WebViewBackend for GtkBackend {
    fn webview_engine(&mut self) -> GuiResult<EngineInfo> {
        // WebKitGTK is linked at build time, so if this code runs the
        // library loaded.
        Ok(engine_info())
    }

    fn create_webview(&mut self, host: WidgetId, options: &WebViewOptions) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&host) else {
            return Err(GuiError::WidgetNotFound(host.0));
        };
        let NativeWidget::Container(container) = widget else {
            return Err(GuiError::UnsupportedWidget("webview host"));
        };

        let manager = webkit6::UserContentManager::new();
        if !manager.register_script_message_handler(HANDLER, None) {
            return Err(WebViewError::Engine("message handler registration failed".into()).into());
        }
        let bridge = bridge_script(
            "function(m){window.webkit.messageHandlers.nativeGui.postMessage(m);}",
            "",
        );
        manager.add_script(&webkit6::UserScript::new(
            &bridge,
            webkit6::UserContentInjectedFrames::TopFrame,
            webkit6::UserScriptInjectionTime::Start,
            &[],
            &[],
        ));
        let settings = webkit6::Settings::new();
        settings.set_enable_developer_extras(options.devtools);
        // Let script-opened windows reach the `create` handler, which
        // refuses them and reports the attempt, instead of WebKit dropping
        // them without a signal.
        settings.set_javascript_can_open_windows_automatically(true);
        if let Some(agent) = &options.user_agent {
            settings.set_user_agent(Some(agent));
        }
        let view = webkit6::WebView::builder()
            .user_content_manager(&manager)
            .settings(&settings)
            .hexpand(true)
            .vexpand(true)
            .build();

        // The engine scrolls its own content, so the host's scroller must
        // hand it the whole viewport rather than its natural size.
        container
            .scroller
            .set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never);
        container.content.append(&view);

        let webview = GtkWebView {
            view,
            shared: Rc::new(RefCell::new(Shared {
                options: options.clone(),
                app_target: None,
                alive: true,
            })),
        };
        self.connect_webview_signals(host, &webview);
        self.webviews.insert(host, webview);
        Ok(())
    }

    fn webview_load(&mut self, host: WidgetId, content: &WebViewContent) -> GuiResult<()> {
        let webview = self.gtk_webview(host)?;
        match content {
            WebViewContent::Url(url) => {
                webview.shared.borrow_mut().app_target = Some(url.clone());
                webview.view.load_uri(url);
            }
            WebViewContent::Html { html, base_url } => {
                webview.shared.borrow_mut().app_target =
                    Some(base_url.clone().unwrap_or_else(|| "about:blank".into()));
                webview.view.load_html(html, base_url.as_deref());
            }
        }
        Ok(())
    }

    fn webview_command(&mut self, host: WidgetId, command: WebViewCommand) -> GuiResult<()> {
        let view = &self.gtk_webview(host)?.view;
        match command {
            WebViewCommand::Reload => view.reload(),
            WebViewCommand::Stop => view.stop_loading(),
            WebViewCommand::GoBack if view.can_go_back() => view.go_back(),
            WebViewCommand::GoForward if view.can_go_forward() => view.go_forward(),
            _ => {}
        }
        Ok(())
    }

    fn webview_state(&self, host: WidgetId) -> GuiResult<WebViewState> {
        let view = &self.gtk_webview(host)?.view;
        Ok(WebViewState {
            url: view.uri().map(|uri| uri.to_string()),
            title: view
                .title()
                .map(|title| title.to_string())
                .filter(|title| !title.is_empty()),
            loading: view.is_loading(),
            can_go_back: view.can_go_back(),
            can_go_forward: view.can_go_forward(),
        })
    }

    fn webview_evaluate(
        &mut self,
        host: WidgetId,
        operation: OperationId,
        script: &str,
    ) -> GuiResult<()> {
        let webview = self.gtk_webview(host)?;
        let events = Rc::clone(&self.events);
        let shared = Rc::clone(&webview.shared);
        webview.view.evaluate_javascript(
            script,
            None,
            None,
            gtk::gio::Cancellable::NONE,
            move |result| {
                let result = match result {
                    Ok(value) => decode_script_result(&value.to_str()),
                    Err(error) => Err(error.message().to_owned()),
                };
                push(
                    &events,
                    &shared,
                    UiEvent::WebViewScriptResult {
                        widget_id: host,
                        operation,
                        result,
                    },
                );
            },
        );
        Ok(())
    }

    fn webview_post_message(&mut self, host: WidgetId, message: &str) -> GuiResult<()> {
        let webview = self.gtk_webview(host)?;
        webview.view.evaluate_javascript(
            &deliver_script(message),
            None,
            None,
            gtk::gio::Cancellable::NONE,
            |_| {},
        );
        Ok(())
    }
}
