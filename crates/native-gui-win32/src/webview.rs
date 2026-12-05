//! WebView on Windows: Microsoft Edge WebView2 hosted in the container's
//! window.
//!
//! The engine is the Evergreen WebView2 Runtime installed on the machine
//! (it ships with current Windows 10 and 11). Creating a view is
//! asynchronous: WebView2 reports the environment and controller through
//! callbacks that run while the backend pumps messages, so loads and
//! scripts issued before the view is ready wait in a queue. Callbacks queue
//! events here and the pump hands them to the application.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, CoTaskMemPWSTR,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DocumentTitleChangedEventHandler, ExecuteScriptCompletedHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler,
};
use windows::core::{Interface, BOOL, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use native_gui_core::advanced::{EngineInfo, OperationId};
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::events::UiEvent;
use native_gui_core::webview::{
    bridge_script, decode_json_string, decode_script_result, matches_app_target, WebViewBackend,
    WebViewCommand, WebViewContent, WebViewError, WebViewOptions, WebViewState,
};
use native_gui_core::widgets::WidgetKind;
use native_gui_core::WidgetId;

use crate::Win32Backend;

/// Where to get the runtime, for the error a missing runtime produces.
const RUNTIME_HELP: &str = "the Microsoft Edge WebView2 Runtime is not available; install the \
     Evergreen runtime from https://developer.microsoft.com/microsoft-edge/webview2/";

// The static WebView2 loader, so applications do not need to ship
// `WebView2Loader.dll`. `webview2-com-sys` puts the library on the link path.
#[link(name = "WebView2LoaderStatic", kind = "static")]
extern "system" {
    fn CreateCoreWebView2EnvironmentWithOptions(
        browser_folder: PCWSTR,
        user_data_folder: PCWSTR,
        options: *mut c_void,
        handler: *mut c_void,
    ) -> HRESULT;
    fn GetAvailableCoreWebView2BrowserVersionString(
        browser_folder: PCWSTR,
        version: *mut PWSTR,
    ) -> HRESULT;
}
#[link(name = "version")]
extern "system" {}

/// Work requested before the view finished creating.
enum Pending {
    Load(WebViewContent),
    Command(WebViewCommand),
    Evaluate(OperationId, String),
    Post(String),
}

/// One hosted WebView2 and the state its callbacks share.
struct View {
    hwnd: HWND,
    options: WebViewOptions,
    environment: Option<ICoreWebView2Environment>,
    controller: Option<ICoreWebView2Controller>,
    core: Option<ICoreWebView2>,
    pending: Vec<Pending>,
    /// URL of the load the application started, let through the policy once.
    app_target: Option<String>,
    /// HTML documents served at their base URL, by URL.
    documents: HashMap<String, String>,
    filters: HashSet<String>,
    /// URL of the navigation in progress, for failure reports.
    navigating: String,
    /// The policy cancelled the current navigation; its cancel report is
    /// not a load failure.
    cancelled: bool,
    loading: bool,
}

thread_local! {
    /// WebViews by host widget id. WebView2 calls back on the UI thread.
    static VIEWS: RefCell<HashMap<u64, Rc<RefCell<View>>>> = RefCell::new(HashMap::new());
    /// Events from WebView2 callbacks, drained by the pump.
    static EVENTS: RefCell<VecDeque<UiEvent>> = const { RefCell::new(VecDeque::new()) };
}

fn view_of(host: WidgetId) -> Option<Rc<RefCell<View>>> {
    VIEWS.with(|views| views.borrow().get(&host.0).cloned())
}

fn push(host: WidgetId, event: UiEvent) {
    if view_of(host).is_some() {
        EVENTS.with(|events| events.borrow_mut().push_back(event));
    }
}

fn take_string(value: PWSTR) -> String {
    CoTaskMemPWSTR::from(value).to_string()
}

/// Version of the installed runtime, or why there is none.
fn runtime_version() -> Result<String, WebViewError> {
    let mut version = PWSTR::null();
    let result =
        // SAFETY: The loader writes a CoTaskMem string (or null) into `version`, which `take_string` frees.
        unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version) };
    let text = if version.is_null() {
        String::new()
    } else {
        take_string(version)
    };
    if result.is_err() || text.is_empty() {
        return Err(WebViewError::RuntimeUnavailable(RUNTIME_HELP.into()));
    }
    Ok(text)
}

/// Per-application profile folder: `%LOCALAPPDATA%\<exe name>\WebView2`.
fn user_data_folder() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let app = std::env::current_exe()
        .ok()
        .and_then(|path| path.file_stem().map(|stem| stem.to_owned()))
        .unwrap_or_else(|| "native-gui".into());
    base.join(app).join("WebView2")
}

/// Sizes a WebView2 to its host window's client area.
fn fit(controller: &ICoreWebView2Controller, hwnd: HWND) {
    let mut rect = RECT::default();
    // SAFETY: `hwnd` is the live host window and `rect` is a local out value.
    unsafe {
        if GetClientRect(hwnd, &mut rect).is_ok() {
            let _ = controller.SetBounds(rect);
        }
    }
}

/// Called from the window procedure on `WM_SIZE` for any window; resizes
/// the WebView2 hosted in it, if there is one.
pub(crate) fn resize_host(hwnd: HWND) {
    let controller = VIEWS.with(|views| {
        views.borrow().values().find_map(|view| {
            let view = view.try_borrow().ok()?;
            (view.hwnd == hwnd)
                .then(|| view.controller.clone())
                .flatten()
        })
    });
    if let Some(controller) = controller {
        fit(&controller, hwnd);
    }
}

/// Readable text for a WebView2 navigation error status.
fn error_status_text(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> String {
    let name = match status.0 {
        1 => "certificate common name is incorrect",
        2 => "certificate expired",
        3 => "client certificate contains errors",
        4 => "certificate revoked",
        5 => "certificate is invalid",
        6 => "server unreachable",
        7 => "timeout",
        8 => "server returned an invalid response",
        9 => "connection aborted",
        10 => "connection reset",
        11 => "disconnected",
        12 => "cannot connect",
        13 => "host name not resolved",
        14 => "operation canceled",
        15 => "redirect failed",
        16 => "unexpected error",
        _ => "unknown error",
    };
    format!("{name} (WebView2 status {})", status.0)
}

fn engine_failed(host: WidgetId, error: String) {
    push(
        host,
        UiEvent::WebViewEngineFailed {
            widget_id: host,
            error,
        },
    );
}

fn on_environment(
    host: WidgetId,
    result: windows::core::Result<()>,
    environment: Option<ICoreWebView2Environment>,
) {
    let Some(view) = view_of(host) else { return };
    let environment = match (result, environment) {
        (Ok(()), Some(environment)) => environment,
        (Err(error), _) => return engine_failed(host, format!("WebView2 environment: {error}")),
        (Ok(()), None) => return engine_failed(host, "WebView2 environment missing".into()),
    };
    let hwnd = view.borrow().hwnd;
    view.borrow_mut().environment = Some(environment.clone());
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result, controller| {
            on_controller(host, result, controller);
            Ok(())
        },
    ));
    // SAFETY: `hwnd` is the live host window; WebView2 keeps its own reference to the handler until it completes.
    if let Err(error) = unsafe { environment.CreateCoreWebView2Controller(hwnd, &handler) } {
        engine_failed(host, format!("WebView2 controller: {error}"));
    }
}

fn on_controller(
    host: WidgetId,
    result: windows::core::Result<()>,
    controller: Option<ICoreWebView2Controller>,
) {
    let Some(view) = view_of(host) else {
        // Removed while creating: close what was made.
        if let Some(controller) = controller {
            // SAFETY: The controller is live and owned by this callback.
            let _ = unsafe { controller.Close() };
        }
        return;
    };
    let controller = match (result, controller) {
        (Ok(()), Some(controller)) => controller,
        (Err(error), _) => return engine_failed(host, format!("WebView2 controller: {error}")),
        (Ok(()), None) => return engine_failed(host, "WebView2 controller missing".into()),
    };
    if let Err(error) = setup(host, &view, &controller) {
        engine_failed(host, format!("WebView2 setup: {error}"));
    }
}

fn setup(
    host: WidgetId,
    view: &Rc<RefCell<View>>,
    controller: &ICoreWebView2Controller,
) -> windows::core::Result<()> {
    let (hwnd, options) = {
        let view = view.borrow();
        (view.hwnd, view.options.clone())
    };
    fit(controller, hwnd);
    // SAFETY: All calls below are WebView2 COM methods on live interfaces, made on the UI thread that created them; out values are locals and returned strings are freed by `take_string`.
    unsafe {
        controller.SetIsVisible(true)?;
        let core = controller.CoreWebView2()?;
        let settings = core.Settings()?;
        settings.SetAreDevToolsEnabled(options.devtools)?;
        settings.SetAreDefaultContextMenusEnabled(options.devtools)?;
        if let Some(agent) = &options.user_agent {
            if let Ok(settings) = settings.cast::<ICoreWebView2Settings2>() {
                settings.SetUserAgent(&HSTRING::from(agent.as_str()))?;
            }
        }
        let mut token = 0i64;

        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_sender, args| {
                let (Some(args), Some(view)) = (args, view_of(host)) else {
                    return Ok(());
                };
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                let url = take_string(uri);
                // History moves and reloads revisit pages that were already
                // allowed.
                let revisit = args
                    .cast::<ICoreWebView2NavigationStartingEventArgs3>()
                    .ok()
                    .and_then(|args| {
                        let mut kind = COREWEBVIEW2_NAVIGATION_KIND::default();
                        args.NavigationKind(&mut kind).ok().map(|()| kind)
                    })
                    .is_some_and(|kind| {
                        kind == COREWEBVIEW2_NAVIGATION_KIND_BACK_OR_FORWARD
                            || kind == COREWEBVIEW2_NAVIGATION_KIND_RELOAD
                    });
                let allowed = {
                    let mut state = view.borrow_mut();
                    let app_load = state
                        .app_target
                        .as_deref()
                        .is_some_and(|target| matches_app_target(target, &url));
                    if app_load {
                        state.app_target = None;
                    }
                    let allowed = app_load || revisit || state.options.allows(&url);
                    state.cancelled = !allowed;
                    state.loading = allowed;
                    state.navigating = url.clone();
                    allowed
                };
                if allowed {
                    push(
                        host,
                        UiEvent::WebViewLoadStarted {
                            widget_id: host,
                            url,
                        },
                    );
                } else {
                    args.SetCancel(true)?;
                    push(
                        host,
                        UiEvent::WebViewNavigationBlocked {
                            widget_id: host,
                            url,
                        },
                    );
                }
                Ok(())
            })),
            &mut token,
        )?;

        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                let (Some(sender), Some(args), Some(view)) = (sender, args, view_of(host)) else {
                    return Ok(());
                };
                view.borrow_mut().loading = false;
                let mut success = BOOL::default();
                args.IsSuccess(&mut success)?;
                if success.as_bool() {
                    let mut source = PWSTR::null();
                    sender.Source(&mut source)?;
                    let url = take_string(source);
                    push(
                        host,
                        UiEvent::WebViewLoadFinished {
                            widget_id: host,
                            url,
                        },
                    );
                    return Ok(());
                }
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                args.WebErrorStatus(&mut status)?;
                let (cancelled, url) = {
                    let mut state = view.borrow_mut();
                    let cancelled = std::mem::take(&mut state.cancelled);
                    (cancelled, state.navigating.clone())
                };
                if cancelled && status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                    return Ok(());
                }
                push(
                    host,
                    UiEvent::WebViewLoadFailed {
                        widget_id: host,
                        url,
                        error: format!("navigation failed: {}", error_status_text(status)),
                    },
                );
                Ok(())
            })),
            &mut token,
        )?;

        core.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(sender) = sender {
                    let mut title = PWSTR::null();
                    sender.DocumentTitle(&mut title)?;
                    let title = take_string(title);
                    push(
                        host,
                        UiEvent::WebViewTitleChanged {
                            widget_id: host,
                            title,
                        },
                    );
                }
                Ok(())
            })),
            &mut token,
        )?;

        core.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut source = PWSTR::null();
                args.Source(&mut source)?;
                let source = take_string(source);
                let mut body = PWSTR::null();
                // Non-string messages cannot come from the bridge; skip them.
                if args.TryGetWebMessageAsString(&mut body).is_ok() {
                    let body = take_string(body);
                    push(
                        host,
                        UiEvent::WebViewMessage {
                            widget_id: host,
                            source,
                            body,
                        },
                    );
                }
                Ok(())
            })),
            &mut token,
        )?;

        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                let url = take_string(uri);
                // Handled without a new window: nothing opens.
                args.SetHandled(true)?;
                push(
                    host,
                    UiEvent::WebViewNavigationBlocked {
                        widget_id: host,
                        url,
                    },
                );
                Ok(())
            })),
            &mut token,
        )?;

        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                args.ProcessFailedKind(&mut kind)?;
                engine_failed(host, format!("a WebView2 process ended (kind {})", kind.0));
                Ok(())
            })),
            &mut token,
        )?;

        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_sender, args| {
                let (Some(args), Some(view)) = (args, view_of(host)) else {
                    return Ok(());
                };
                let request = args.Request()?;
                let mut uri = PWSTR::null();
                request.Uri(&mut uri)?;
                let url = take_string(uri);
                let (html, environment) = {
                    let state = view.borrow();
                    let html = state
                        .documents
                        .iter()
                        .find(|(base, _)| matches_app_target(base, &url))
                        .map(|(_, html)| html.clone());
                    (html, state.environment.clone())
                };
                let (Some(html), Some(environment)) = (html, environment) else {
                    return Ok(());
                };
                let stream = SHCreateMemStream(Some(html.as_bytes()));
                let response = environment.CreateWebResourceResponse(
                    stream.as_ref(),
                    200,
                    &HSTRING::from("OK"),
                    &HSTRING::from("Content-Type: text/html; charset=utf-8"),
                )?;
                args.SetResponse(&response)?;
                Ok(())
            })),
            &mut token,
        )?;

        {
            let mut state = view.borrow_mut();
            state.controller = Some(controller.clone());
            state.core = Some(core.clone());
        }

        // Page loads wait for the bridge script, so every page has it.
        let bridge = bridge_script(
            "function(m){window.chrome.webview.postMessage(m);}",
            "window.chrome.webview.addEventListener('message',function(e){deliver(e.data);});",
        );
        core.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from(bridge),
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
                move |result, _id| {
                    if let Err(error) = result {
                        engine_failed(host, format!("WebView2 bridge script: {error}"));
                    }
                    flush(host);
                    Ok(())
                },
            )),
        )?;
    }
    Ok(())
}

/// Runs the work queued while the view was being created.
fn flush(host: WidgetId) {
    let Some(view) = view_of(host) else { return };
    let pending = std::mem::take(&mut view.borrow_mut().pending);
    for work in pending {
        if let Err(error) = apply(host, &view, work) {
            engine_failed(host, error);
        }
    }
}

/// Performs one request on a ready view.
fn apply(host: WidgetId, view: &Rc<RefCell<View>>, work: Pending) -> Result<(), String> {
    let Some(core) = view.borrow().core.clone() else {
        view.borrow_mut().pending.push(work);
        return Ok(());
    };
    // SAFETY: WebView2 COM calls on the live core view, on its UI thread.
    let result = unsafe {
        match work {
            Pending::Load(WebViewContent::Url(url)) => {
                view.borrow_mut().app_target = Some(url.clone());
                core.Navigate(&HSTRING::from(url.as_str()))
            }
            Pending::Load(WebViewContent::Html {
                html,
                base_url: None,
            }) => {
                view.borrow_mut().app_target = Some("about:blank".into());
                core.NavigateToString(&HSTRING::from(html))
            }
            Pending::Load(WebViewContent::Html {
                html,
                base_url: Some(base),
            }) => {
                let new_filter = {
                    let mut state = view.borrow_mut();
                    state.app_target = Some(base.clone());
                    state.documents.insert(base.clone(), html);
                    state.filters.insert(base.clone())
                };
                if new_filter {
                    core.AddWebResourceRequestedFilter(
                        &HSTRING::from(base.as_str()),
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
                    )
                    .map_err(|error| error.message())?;
                }
                core.Navigate(&HSTRING::from(base.as_str()))
            }
            Pending::Command(WebViewCommand::Reload) => core.Reload(),
            Pending::Command(WebViewCommand::Stop) => core.Stop(),
            Pending::Command(WebViewCommand::GoBack) => core.GoBack(),
            Pending::Command(WebViewCommand::GoForward) => core.GoForward(),
            Pending::Evaluate(operation, script) => core.ExecuteScript(
                &HSTRING::from(script),
                &ExecuteScriptCompletedHandler::create(Box::new(move |result, json| {
                    let result = match result {
                        Ok(()) => decode_json_string(&json)
                            .ok_or_else(|| format!("unexpected script result: {json}"))
                            .and_then(|raw| decode_script_result(&raw)),
                        Err(error) => Err(error.message()),
                    };
                    push(
                        host,
                        UiEvent::WebViewScriptResult {
                            widget_id: host,
                            operation,
                            result,
                        },
                    );
                    Ok(())
                })),
            ),
            Pending::Post(message) => core.PostWebMessageAsString(&HSTRING::from(message)),
        }
    };
    result.map_err(|error| error.message())
}

impl Win32Backend {
    /// Moves events from WebView2 callbacks into the backend queue.
    pub(crate) fn drain_webview_events(&mut self) {
        EVENTS.with(|events| self.pending_events.extend(events.borrow_mut().drain(..)));
    }

    /// Closes a removed widget's WebView2; later callbacks stay quiet.
    pub(crate) fn forget_webview(&mut self, host: WidgetId) {
        let Some(view) = VIEWS.with(|views| views.borrow_mut().remove(&host.0)) else {
            return;
        };
        let controller = view.borrow_mut().controller.take();
        if let Some(controller) = controller {
            // SAFETY: The controller is live; closing releases the browser.
            let _ = unsafe { controller.Close() };
        }
        EVENTS.with(|events| {
            events
                .borrow_mut()
                .retain(|event| event_widget(event) != Some(host))
        });
    }

    fn win32_webview(&self, host: WidgetId) -> GuiResult<Rc<RefCell<View>>> {
        if !self.widgets.contains_key(&host) {
            return Err(GuiError::WidgetNotFound(host.0));
        }
        view_of(host).ok_or_else(|| WebViewError::NotAWebView(host).into())
    }

    fn webview_request(&mut self, host: WidgetId, work: Pending) -> GuiResult<()> {
        let view = self.win32_webview(host)?;
        apply(host, &view, work).map_err(|error| WebViewError::Engine(error).into())
    }
}

fn event_widget(event: &UiEvent) -> Option<WidgetId> {
    match event {
        UiEvent::WebViewLoadStarted { widget_id, .. }
        | UiEvent::WebViewLoadFinished { widget_id, .. }
        | UiEvent::WebViewLoadFailed { widget_id, .. }
        | UiEvent::WebViewNavigationBlocked { widget_id, .. }
        | UiEvent::WebViewTitleChanged { widget_id, .. }
        | UiEvent::WebViewMessage { widget_id, .. }
        | UiEvent::WebViewScriptResult { widget_id, .. }
        | UiEvent::WebViewEngineFailed { widget_id, .. } => Some(*widget_id),
        _ => None,
    }
}

impl WebViewBackend for Win32Backend {
    fn webview_engine(&mut self) -> GuiResult<EngineInfo> {
        let version = runtime_version()?;
        Ok(EngineInfo {
            name: "WebView2".into(),
            version,
        })
    }

    fn create_webview(&mut self, host: WidgetId, options: &WebViewOptions) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&host) else {
            return Err(GuiError::WidgetNotFound(host.0));
        };
        if widget.kind != WidgetKind::Container {
            return Err(GuiError::UnsupportedWidget("webview host"));
        }
        let hwnd = widget.hwnd;
        runtime_version()?;
        // WebView2 needs a single-threaded apartment on the UI thread.
        self.ensure_com()?;
        let view = Rc::new(RefCell::new(View {
            hwnd,
            options: options.clone(),
            environment: None,
            controller: None,
            core: None,
            pending: Vec::new(),
            app_target: None,
            documents: HashMap::new(),
            filters: HashSet::new(),
            navigating: String::new(),
            cancelled: false,
            loading: false,
        }));
        VIEWS.with(|views| views.borrow_mut().insert(host.0, view));
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result, environment| {
                on_environment(host, result, environment);
                Ok(())
            },
        ));
        let folder = HSTRING::from(user_data_folder().as_os_str());
        // SAFETY: The strings outlive the call and the handler is a live COM object that WebView2 references until it completes.
        let result = unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(folder.as_ptr()),
                std::ptr::null_mut(),
                handler.as_raw(),
            )
        };
        if let Err(error) = result.ok() {
            VIEWS.with(|views| views.borrow_mut().remove(&host.0));
            return Err(WebViewError::Engine(format!("WebView2 environment: {error}")).into());
        }
        Ok(())
    }

    fn webview_load(&mut self, host: WidgetId, content: &WebViewContent) -> GuiResult<()> {
        self.webview_request(host, Pending::Load(content.clone()))
    }

    fn webview_command(&mut self, host: WidgetId, command: WebViewCommand) -> GuiResult<()> {
        self.webview_request(host, Pending::Command(command))
    }

    fn webview_state(&self, host: WidgetId) -> GuiResult<WebViewState> {
        let view = self.win32_webview(host)?;
        let Some(core) = view.borrow().core.clone() else {
            return Ok(WebViewState {
                url: None,
                title: None,
                loading: true,
                can_go_back: false,
                can_go_forward: false,
            });
        };
        // SAFETY: WebView2 property reads on the live core view; returned strings are freed by `take_string`.
        unsafe {
            let mut source = PWSTR::null();
            let mut title = PWSTR::null();
            let mut back = BOOL::default();
            let mut forward = BOOL::default();
            let read = core
                .Source(&mut source)
                .and_then(|()| core.DocumentTitle(&mut title))
                .and_then(|()| core.CanGoBack(&mut back))
                .and_then(|()| core.CanGoForward(&mut forward));
            let url = take_string(source);
            let title = take_string(title);
            read.map_err(|error| WebViewError::Engine(error.message()))?;
            let loading = view.borrow().loading;
            Ok(WebViewState {
                url: (!url.is_empty()).then_some(url),
                title: (!title.is_empty()).then_some(title),
                loading,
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
        self.webview_request(host, Pending::Evaluate(operation, script.to_owned()))
    }

    fn webview_post_message(&mut self, host: WidgetId, message: &str) -> GuiResult<()> {
        self.webview_request(host, Pending::Post(message.to_owned()))
    }
}

#[link(name = "user32")]
extern "system" {
    fn PrintWindow(hwnd: HWND, hdc: windows::Win32::Graphics::Gdi::HDC, flags: u32) -> BOOL;
}

/// `PW_RENDERFULLCONTENT`: include DirectComposition content such as
/// WebView2, which a plain `BitBlt` of the window DC leaves blank.
const PW_RENDERFULLCONTENT: u32 = 2;

/// Reports whether `hwnd` is, or contains, a WebView2 host window.
pub(crate) fn hosts_webview(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::IsChild;
    VIEWS.with(|views| {
        views.borrow().values().any(|view| {
            view.try_borrow().is_ok_and(|view| {
                // SAFETY: Both handles are windows owned by this backend; IsChild only reads the window tree.
                view.hwnd == hwnd || unsafe { IsChild(hwnd, view.hwnd).as_bool() }
            })
        })
    })
}

/// Captures a window that hosts WebView2 as top-down RGBA pixels, using
/// `PrintWindow` with full-content rendering and cropping to the client
/// area or the visible frame.
pub(crate) fn capture_full_content(
    hwnd: HWND,
    frame_inclusive: bool,
) -> GuiResult<(u32, u32, Vec<u8>)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    // SAFETY: `hwnd` is a live backend window; the GDI objects created here are selected, read and released in order before returning.
    unsafe {
        let mut window = RECT::default();
        GetWindowRect(hwnd, &mut window).map_err(|e| GuiError::Backend(e.message()))?;
        let mut target = RECT::default();
        if frame_inclusive {
            let bounds = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut target as *mut _ as *mut c_void,
                std::mem::size_of::<RECT>() as u32,
            );
            if bounds.is_err() {
                target = window;
            }
        } else {
            let _ = GetClientRect(hwnd, &mut target);
            let mut origin = POINT::default();
            let _ = ClientToScreen(hwnd, &mut origin);
            target.left += origin.x;
            target.right += origin.x;
            target.top += origin.y;
            target.bottom += origin.y;
        }
        let full_w = (window.right - window.left).max(1);
        let full_h = (window.bottom - window.top).max(1);
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, full_w, full_h);
        let previous = SelectObject(memory, bitmap.into());
        let printed = PrintWindow(hwnd, memory, PW_RENDERFULLCONTENT).as_bool();
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = full_w;
        info.bmiHeader.biHeight = -full_h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB.0;
        let mut full = vec![0u8; (full_w * full_h * 4) as usize];
        let lines = GetDIBits(
            memory,
            bitmap,
            0,
            full_h as u32,
            Some(full.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(None, screen);
        if !printed || lines != full_h {
            return Err(GuiError::Backend(
                "PrintWindow capture of a WebView2 window failed".into(),
            ));
        }
        let left = (target.left - window.left).clamp(0, full_w);
        let top = (target.top - window.top).clamp(0, full_h);
        let width = (target.right - target.left).clamp(1, full_w - left);
        let height = (target.bottom - target.top).clamp(1, full_h - top);
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for row in top..top + height {
            let start = ((row * full_w + left) * 4) as usize;
            pixels.extend_from_slice(&full[start..start + (width * 4) as usize]);
        }
        // The DIB carries BGRA quads without an alpha channel; publish RGBA.
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        Ok((width as u32, height as u32, pixels))
    }
}
