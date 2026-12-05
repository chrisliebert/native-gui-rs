//! WebView on macOS: a `WKWebView` filling the host container's view.
//!
//! WebKit is a system framework, so nothing extra ships with the app. One
//! Objective-C object per view acts as navigation delegate, UI delegate,
//! title observer and script message handler; it calls back on the main
//! thread and reports through the bridged event queue.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use block2::{Block, RcBlock};
use objc2::runtime::{AnyProtocol, Bool, Sel};
use objc2::{class, msg_send, sel, ClassType};
use objc2_foundation::NSRect;
use objc2_web_kit::{WKNavigationActionPolicy, WKWebView};

use native_gui_core::advanced::{EngineInfo, OperationId};
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::events::UiEvent;
use native_gui_core::webview::{
    bridge_script, decode_script_result, deliver_script, matches_app_target, WebViewBackend,
    WebViewCommand, WebViewContent, WebViewError, WebViewOptions, WebViewState,
};
use native_gui_core::widgets::WidgetKind;
use native_gui_core::WidgetId;

use super::{
    class_get, id, make_nsstring, nil, nsstring_to_string, push_bridged_event, release_object,
    ClassDecl, IvarExt, MacosBackend, NO, YES,
};

/// Name of the script message handler behind `window.nativeGui`.
const HANDLER: &str = "nativeGui";
/// `NSViewWidthSizable | NSViewHeightSizable`.
const FILL_AUTORESIZING: u64 = 2 | 16;
/// `NSKeyValueObservingOptionNew`.
const KVO_NEW: u64 = 1;
/// `WebKitErrorFrameLoadInterruptedByPolicyChange`: reported after a
/// navigation the policy refused, which already produced its own event.
const POLICY_INTERRUPTED: i64 = 102;
/// `WKNavigationTypeBackForward`.
const NAVIGATION_BACK_FORWARD: isize = 2;
/// `WKNavigationTypeReload`.
const NAVIGATION_RELOAD: isize = 3;

/// One hosted `WKWebView` and the state its delegate reads.
struct CocoaWebView {
    view: id,
    delegate: id,
    options: WebViewOptions,
    /// URL of the load the application started, which the policy check lets
    /// through once.
    app_target: Option<String>,
    /// URL of the main-frame navigation the policy last allowed, for
    /// failure reports that do not name one.
    navigating: String,
}

thread_local! {
    /// WebViews by host widget id. AppKit and WebKit call delegates on the
    /// main thread, the same thread that owns the backend.
    static WEBVIEWS: RefCell<HashMap<u64, CocoaWebView>> = RefCell::new(HashMap::new());
}

fn engine_info() -> EngineInfo {
    // SAFETY: Main-thread AppKit call on a framework class; the returned objects are autoreleased and only read here.
    let version = unsafe {
        let bundle: id = msg_send![class!(NSBundle), bundleForClass: WKWebView::class()];
        let key = make_nsstring("CFBundleShortVersionString");
        let value: id = if bundle == nil {
            nil
        } else {
            msg_send![bundle, objectForInfoDictionaryKey: key]
        };
        release_object(key);
        nsstring_to_string(value)
    };
    EngineInfo {
        name: "WKWebView".into(),
        version: if version.is_empty() {
            "unknown".into()
        } else {
            version
        },
    }
}

/// Host widget id stored on a delegate object.
unsafe fn delegate_host(this: id) -> WidgetId {
    // SAFETY: `this` is a live delegate of the class registered below, which declares the ivar.
    WidgetId(unsafe { *this.get_ivar::<u64>("nativeGuiWidgetId") })
}

fn is_live(host: WidgetId) -> bool {
    WEBVIEWS.with(|views| views.borrow().contains_key(&host.0))
}

fn push_live(host: WidgetId, event: UiEvent) {
    if is_live(host) {
        push_bridged_event(event);
    }
}

/// `absoluteString` of an `NSURL`, or empty for nil.
unsafe fn url_string(url: id) -> String {
    if url == nil {
        return String::new();
    }
    // SAFETY: `url` is a live NSURL.
    unsafe {
        let text: id = msg_send![url, absoluteString];
        nsstring_to_string(text)
    }
}

unsafe fn webview_url(web_view: id) -> String {
    if web_view == nil {
        return String::new();
    }
    // SAFETY: `web_view` is the live WKWebView passed to a delegate method.
    unsafe {
        let url: id = msg_send![web_view, URL];
        url_string(url)
    }
}

unsafe fn error_text(error: id) -> String {
    if error == nil {
        return "unknown error".into();
    }
    // SAFETY: `error` is a live NSError passed by WebKit.
    unsafe {
        let text: id = msg_send![error, localizedDescription];
        nsstring_to_string(text)
    }
}

unsafe extern "C-unwind" fn decide_policy(
    this: id,
    _sel: Sel,
    _web_view: id,
    action: id,
    handler: *mut Block<dyn Fn(isize)>,
) {
    // SAFETY: WebKit passes a live navigation action; its frame and request objects are read without retaining them.
    let (host, url, target_frame, main_frame, kind) = unsafe {
        let host = delegate_host(this);
        let request: id = msg_send![action, request];
        let url: id = if request == nil {
            nil
        } else {
            msg_send![request, URL]
        };
        let kind: isize = msg_send![action, navigationType];
        let target: id = msg_send![action, targetFrame];
        let main_frame = if target == nil {
            false
        } else {
            let main: Bool = msg_send![target, isMainFrame];
            main.as_bool()
        };
        (host, url_string(url), target != nil, main_frame, kind)
    };
    let allowed = if !target_frame {
        // A request for a new window. WebView does not open windows.
        false
    } else if !main_frame || kind == NAVIGATION_BACK_FORWARD || kind == NAVIGATION_RELOAD {
        // Frames follow their page; history moves and reloads revisit
        // pages that were already allowed.
        true
    } else {
        WEBVIEWS.with(|views| {
            let mut views = views.borrow_mut();
            let Some(view) = views.get_mut(&host.0) else {
                return false;
            };
            let app_load = view
                .app_target
                .as_deref()
                .is_some_and(|target| matches_app_target(target, &url));
            let allowed = if app_load {
                view.app_target = None;
                true
            } else {
                view.options.allows(&url)
            };
            if allowed {
                view.navigating = url.clone();
            }
            allowed
        })
    };
    if !allowed {
        push_live(
            host,
            UiEvent::WebViewNavigationBlocked {
                widget_id: host,
                url,
            },
        );
    }
    let policy = if allowed {
        WKNavigationActionPolicy::Allow
    } else {
        WKNavigationActionPolicy::Cancel
    };
    // SAFETY: WebKit passes a live decision block that must be called once.
    unsafe {
        if let Some(handler) = handler.as_ref() {
            handler.call((policy.0,));
        }
    }
}

unsafe extern "C-unwind" fn did_start(this: id, _sel: Sel, web_view: id, _navigation: id) {
    // SAFETY: Delegate callback on the main thread with a live web view.
    let (host, url) = unsafe { (delegate_host(this), webview_url(web_view)) };
    push_live(
        host,
        UiEvent::WebViewLoadStarted {
            widget_id: host,
            url,
        },
    );
}

unsafe extern "C-unwind" fn did_finish(this: id, _sel: Sel, web_view: id, _navigation: id) {
    // SAFETY: Delegate callback on the main thread with a live web view.
    let (host, url) = unsafe { (delegate_host(this), webview_url(web_view)) };
    push_live(
        host,
        UiEvent::WebViewLoadFinished {
            widget_id: host,
            url,
        },
    );
}

unsafe fn report_failure(this: id, web_view: id, error: id) {
    // SAFETY: Delegate callback on the main thread; `error` is a live NSError and its user info is read without retaining it.
    unsafe {
        let host = delegate_host(this);
        let code: i64 = msg_send![error, code];
        let domain: id = msg_send![error, domain];
        if code == POLICY_INTERRUPTED && nsstring_to_string(domain) == "WebKitErrorDomain" {
            return;
        }
        let info: id = msg_send![error, userInfo];
        let key = make_nsstring("NSErrorFailingURLStringKey");
        let failing: id = if info == nil {
            nil
        } else {
            msg_send![info, objectForKey: key]
        };
        release_object(key);
        let mut url = nsstring_to_string(failing);
        if url.is_empty() {
            url = WEBVIEWS.with(|views| {
                views
                    .borrow()
                    .get(&host.0)
                    .map(|view| view.navigating.clone())
                    .unwrap_or_default()
            });
        }
        if url.is_empty() {
            url = webview_url(web_view);
        }
        push_live(
            host,
            UiEvent::WebViewLoadFailed {
                widget_id: host,
                url,
                error: error_text(error),
            },
        );
    }
}

unsafe extern "C-unwind" fn did_fail(this: id, _sel: Sel, web_view: id, _nav: id, error: id) {
    // SAFETY: Forwarded delegate arguments are live for this call.
    unsafe { report_failure(this, web_view, error) }
}

unsafe extern "C-unwind" fn did_fail_provisional(
    this: id,
    _sel: Sel,
    web_view: id,
    _nav: id,
    error: id,
) {
    // SAFETY: Forwarded delegate arguments are live for this call.
    unsafe { report_failure(this, web_view, error) }
}

unsafe extern "C-unwind" fn process_terminated(this: id, _sel: Sel, _web_view: id) {
    // SAFETY: Delegate callback on the main thread.
    let host = unsafe { delegate_host(this) };
    push_live(
        host,
        UiEvent::WebViewEngineFailed {
            widget_id: host,
            error: "the web content process ended".into(),
        },
    );
}

unsafe extern "C-unwind" fn create_web_view(
    this: id,
    _sel: Sel,
    _web_view: id,
    _configuration: id,
    action: id,
    _features: id,
) -> id {
    // SAFETY: UI delegate callback on the main thread with a live action.
    let (host, url) = unsafe {
        let request: id = msg_send![action, request];
        let url: id = if request == nil {
            nil
        } else {
            msg_send![request, URL]
        };
        (delegate_host(this), url_string(url))
    };
    push_live(
        host,
        UiEvent::WebViewNavigationBlocked {
            widget_id: host,
            url,
        },
    );
    nil
}

unsafe extern "C-unwind" fn observe_title(
    this: id,
    _sel: Sel,
    _key_path: id,
    object: id,
    _change: id,
    _context: *mut c_void,
) {
    // SAFETY: KVO callback for the `title` key of a live WKWebView.
    let (host, title) = unsafe {
        let title: id = msg_send![object, title];
        (delegate_host(this), nsstring_to_string(title))
    };
    push_live(
        host,
        UiEvent::WebViewTitleChanged {
            widget_id: host,
            title,
        },
    );
}

unsafe extern "C-unwind" fn receive_message(this: id, _sel: Sel, _controller: id, message: id) {
    // SAFETY: WebKit passes a live WKScriptMessage; its body, frame and web view are read without retaining them.
    let (host, source, body, main_frame) = unsafe {
        let frame: id = msg_send![message, frameInfo];
        let main: Bool = if frame == nil {
            NO
        } else {
            msg_send![frame, isMainFrame]
        };
        let web_view: id = msg_send![message, webView];
        let body: id = msg_send![message, body];
        let is_string: Bool = if body == nil {
            NO
        } else {
            msg_send![body, isKindOfClass: class!(NSString)]
        };
        let text = if is_string.as_bool() {
            nsstring_to_string(body)
        } else if body == nil {
            String::new()
        } else {
            let description: id = msg_send![body, description];
            nsstring_to_string(description)
        };
        (
            delegate_host(this),
            webview_url(web_view),
            text,
            main.as_bool(),
        )
    };
    // Only the top document gets the bridge; ignore anything else.
    if main_frame {
        push_live(
            host,
            UiEvent::WebViewMessage {
                widget_id: host,
                source,
                body,
            },
        );
    }
}

/// Returns the process-wide WebView delegate class, registering it on first use.
fn webview_delegate_class() -> &'static objc2::runtime::AnyClass {
    if let Some(class) = class_get("NativeGuiWebViewDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiWebViewDelegate", class!(NSObject))
        .expect("NativeGuiWebViewDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    for name in [
        c"WKNavigationDelegate",
        c"WKUIDelegate",
        c"WKScriptMessageHandler",
    ] {
        if let Some(protocol) = AnyProtocol::get(name) {
            decl.builder.add_protocol(protocol);
        }
    }
    // SAFETY: Each function's signature matches the selector's Objective-C signature, and AppKit calls them on the main thread.
    unsafe {
        decl.add_method(
            sel!(webView:decidePolicyForNavigationAction:decisionHandler:),
            decide_policy
                as unsafe extern "C-unwind" fn(id, Sel, id, id, *mut Block<dyn Fn(isize)>),
        );
        decl.add_method(
            sel!(webView:didStartProvisionalNavigation:),
            did_start as unsafe extern "C-unwind" fn(id, Sel, id, id),
        );
        decl.add_method(
            sel!(webView:didFinishNavigation:),
            did_finish as unsafe extern "C-unwind" fn(id, Sel, id, id),
        );
        decl.add_method(
            sel!(webView:didFailNavigation:withError:),
            did_fail as unsafe extern "C-unwind" fn(id, Sel, id, id, id),
        );
        decl.add_method(
            sel!(webView:didFailProvisionalNavigation:withError:),
            did_fail_provisional as unsafe extern "C-unwind" fn(id, Sel, id, id, id),
        );
        decl.add_method(
            sel!(webViewWebContentProcessDidTerminate:),
            process_terminated as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:),
            create_web_view as unsafe extern "C-unwind" fn(id, Sel, id, id, id, id) -> id,
        );
        decl.add_method(
            sel!(observeValueForKeyPath:ofObject:change:context:),
            observe_title as unsafe extern "C-unwind" fn(id, Sel, id, id, id, *mut c_void),
        );
        decl.add_method(
            sel!(userContentController:didReceiveScriptMessage:),
            receive_message as unsafe extern "C-unwind" fn(id, Sel, id, id),
        );
    }
    decl.register()
}

/// Builds an `NSURL`, or nil when Foundation rejects the text.
unsafe fn make_url(text: &str) -> id {
    // SAFETY: Main-thread Foundation calls; the temporary string is released.
    unsafe {
        let value = make_nsstring(text);
        let url: id = msg_send![class!(NSURL), URLWithString: value];
        release_object(value);
        url
    }
}

impl MacosBackend {
    fn cocoa_webview(&self, host: WidgetId) -> GuiResult<id> {
        if !self.widgets.contains_key(&host) {
            return Err(GuiError::WidgetNotFound(host.0));
        }
        WEBVIEWS
            .with(|views| views.borrow().get(&host.0).map(|view| view.view))
            .ok_or_else(|| WebViewError::NotAWebView(host).into())
    }

    /// Tears down a removed widget's web view; later callbacks stay quiet.
    pub(crate) fn forget_webview(&mut self, host: WidgetId) {
        let Some(entry) = WEBVIEWS.with(|views| views.borrow_mut().remove(&host.0)) else {
            return;
        };
        // SAFETY: Both objects were retained by `create_webview` and are released exactly once here, after the delegate is detached.
        unsafe {
            let key = make_nsstring("title");
            let _: () = msg_send![entry.view, removeObserver: entry.delegate, forKeyPath: key];
            release_object(key);
            let _: () = msg_send![entry.view, setNavigationDelegate: nil];
            let _: () = msg_send![entry.view, setUIDelegate: nil];
            let configuration: id = msg_send![entry.view, configuration];
            let controller: id = msg_send![configuration, userContentController];
            let name = make_nsstring(HANDLER);
            let _: () = msg_send![controller, removeScriptMessageHandlerForName: name];
            release_object(name);
            let _: () = msg_send![entry.view, stopLoading];
            let _: () = msg_send![entry.view, removeFromSuperview];
            release_object(entry.view);
            release_object(entry.delegate);
        }
    }
}

impl WebViewBackend for MacosBackend {
    fn webview_engine(&mut self) -> GuiResult<EngineInfo> {
        // WebKit is part of macOS, so the engine is always present.
        Ok(engine_info())
    }

    fn create_webview(&mut self, host: WidgetId, options: &WebViewOptions) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&host) else {
            return Err(GuiError::WidgetNotFound(host.0));
        };
        if widget.kind != WidgetKind::Container {
            return Err(GuiError::UnsupportedWidget("webview host"));
        }
        let container = widget.view;
        let bridge = bridge_script(
            "function(m){window.webkit.messageHandlers.nativeGui.postMessage(m);}",
            "",
        );
        // SAFETY: Main-thread AppKit and WebKit calls. Objects created with `new`/`alloc` are owned here: the configuration and script are released after use, and the view and delegate are kept in `WEBVIEWS` until `forget_webview` releases them.
        let (view, delegate) = unsafe {
            let configuration: id = msg_send![class!(WKWebViewConfiguration), new];
            let controller: id = msg_send![configuration, userContentController];
            let delegate: id = msg_send![webview_delegate_class(), new];
            delegate.set_ivar::<u64>("nativeGuiWidgetId", host.0);
            let name = make_nsstring(HANDLER);
            let _: () = msg_send![controller, addScriptMessageHandler: delegate, name: name];
            release_object(name);
            let source = make_nsstring(&bridge);
            let script: id = msg_send![class!(WKUserScript), alloc];
            let script: id = msg_send![
                script,
                initWithSource: source,
                injectionTime: objc2_web_kit::WKUserScriptInjectionTime::AtDocumentStart,
                forMainFrameOnly: YES
            ];
            release_object(source);
            let _: () = msg_send![controller, addUserScript: script];
            release_object(script);
            // Let script-opened windows reach the UI delegate, which refuses
            // them and reports the attempt, instead of WebKit dropping them
            // without a callback.
            let preferences: id = msg_send![configuration, preferences];
            let _: () = msg_send![preferences, setJavaScriptCanOpenWindowsAutomatically: YES];

            let bounds: NSRect = msg_send![container, bounds];
            let view: id = msg_send![class!(WKWebView), alloc];
            let view: id = msg_send![view, initWithFrame: bounds, configuration: configuration];
            release_object(configuration);
            let _: () = msg_send![view, setAutoresizingMask: FILL_AUTORESIZING];
            let _: () = msg_send![view, setNavigationDelegate: delegate];
            let _: () = msg_send![view, setUIDelegate: delegate];
            if options.devtools {
                let inspectable: Bool = msg_send![view, respondsToSelector: sel!(setInspectable:)];
                if inspectable.as_bool() {
                    let _: () = msg_send![view, setInspectable: YES];
                }
            }
            if let Some(agent) = &options.user_agent {
                let agent = make_nsstring(agent);
                let _: () = msg_send![view, setCustomUserAgent: agent];
                release_object(agent);
            }
            let key = make_nsstring("title");
            let _: () = msg_send![
                view,
                addObserver: delegate,
                forKeyPath: key,
                options: KVO_NEW,
                context: std::ptr::null_mut::<c_void>()
            ];
            release_object(key);
            let _: () = msg_send![container, addSubview: view];
            (view, delegate)
        };
        WEBVIEWS.with(|views| {
            views.borrow_mut().insert(
                host.0,
                CocoaWebView {
                    view,
                    delegate,
                    options: options.clone(),
                    app_target: None,
                    navigating: String::new(),
                },
            )
        });
        Ok(())
    }

    fn webview_load(&mut self, host: WidgetId, content: &WebViewContent) -> GuiResult<()> {
        let view = self.cocoa_webview(host)?;
        let target = match content {
            WebViewContent::Url(url) => url.clone(),
            WebViewContent::Html { base_url, .. } => {
                base_url.clone().unwrap_or_else(|| "about:blank".into())
            }
        };
        WEBVIEWS.with(|views| {
            if let Some(entry) = views.borrow_mut().get_mut(&host.0) {
                entry.app_target = Some(target);
            }
        });
        // SAFETY: Main-thread WebKit calls on the live view; temporary strings are released and autoreleased objects are not kept.
        unsafe {
            match content {
                WebViewContent::Url(url) => {
                    let native = make_url(url);
                    if native == nil {
                        return Err(WebViewError::InvalidUrl(url.clone()).into());
                    }
                    let request: id = msg_send![class!(NSURLRequest), requestWithURL: native];
                    let _: id = msg_send![view, loadRequest: request];
                }
                WebViewContent::Html { html, base_url } => {
                    let base = base_url.as_deref().map_or(nil, |url| make_url(url));
                    let html = make_nsstring(html);
                    // A simulated request (macOS 12 and later) makes the
                    // document a real history entry at its base URL;
                    // `loadHTMLString:baseURL:` does not add one.
                    let simulated: Bool = msg_send![
                        view,
                        respondsToSelector: sel!(loadSimulatedRequest:responseHTMLString:)
                    ];
                    if base != nil && simulated.as_bool() {
                        let request: id = msg_send![class!(NSURLRequest), requestWithURL: base];
                        let _: id = msg_send![
                            view,
                            loadSimulatedRequest: request,
                            responseHTMLString: html
                        ];
                    } else {
                        let _: id = msg_send![view, loadHTMLString: html, baseURL: base];
                    }
                    release_object(html);
                }
            }
        }
        Ok(())
    }

    fn webview_command(&mut self, host: WidgetId, command: WebViewCommand) -> GuiResult<()> {
        let view = self.cocoa_webview(host)?;
        // SAFETY: Main-thread WebKit calls on the live view.
        unsafe {
            match command {
                WebViewCommand::Reload => {
                    let _: id = msg_send![view, reload];
                }
                WebViewCommand::Stop => {
                    let _: () = msg_send![view, stopLoading];
                }
                WebViewCommand::GoBack => {
                    let _: id = msg_send![view, goBack];
                }
                WebViewCommand::GoForward => {
                    let _: id = msg_send![view, goForward];
                }
            }
        }
        Ok(())
    }

    fn webview_state(&self, host: WidgetId) -> GuiResult<WebViewState> {
        let view = self.cocoa_webview(host)?;
        // SAFETY: Main-thread WebKit property reads on the live view.
        unsafe {
            let url = webview_url(view);
            let title: id = msg_send![view, title];
            let title = nsstring_to_string(title);
            let loading: Bool = msg_send![view, isLoading];
            let back: Bool = msg_send![view, canGoBack];
            let forward: Bool = msg_send![view, canGoForward];
            Ok(WebViewState {
                url: (!url.is_empty()).then_some(url),
                title: (!title.is_empty()).then_some(title),
                loading: loading.as_bool(),
                can_go_back: back.as_bool(),
                can_go_forward: forward.as_bool(),
            })
        }
    }

    fn webview_evaluate(
        &mut self,
        host: WidgetId,
        operation: OperationId,
        script: &str,
    ) -> GuiResult<()> {
        let view = self.cocoa_webview(host)?;
        let handler = RcBlock::new(move |value: id, error: id| {
            if !is_live(host) {
                return;
            }
            // SAFETY: WebKit passes live result and error objects to the completion handler on the main thread.
            let result = unsafe {
                if error != nil {
                    Err(error_text(error))
                } else {
                    let is_string: Bool = if value == nil {
                        NO
                    } else {
                        msg_send![value, isKindOfClass: class!(NSString)]
                    };
                    if is_string.as_bool() {
                        decode_script_result(&nsstring_to_string(value))
                    } else {
                        Err("the script wrapper returned no text".to_owned())
                    }
                }
            };
            push_bridged_event(UiEvent::WebViewScriptResult {
                widget_id: host,
                operation,
                result,
            });
        });
        // SAFETY: Main-thread WebKit call; WebKit copies the block.
        unsafe {
            let source = make_nsstring(script);
            let _: () = msg_send![view, evaluateJavaScript: source, completionHandler: &*handler];
            release_object(source);
        }
        Ok(())
    }

    fn webview_post_message(&mut self, host: WidgetId, message: &str) -> GuiResult<()> {
        let view = self.cocoa_webview(host)?;
        // SAFETY: Main-thread WebKit call; a nil completion handler is allowed.
        unsafe {
            let source = make_nsstring(&deliver_script(message));
            let _: () = msg_send![
                view,
                evaluateJavaScript: source,
                completionHandler: None::<&Block<dyn Fn(id, id)>>
            ];
            release_object(source);
        }
        Ok(())
    }
}
