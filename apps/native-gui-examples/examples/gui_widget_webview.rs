//! WebView widget example: a small browser window with a native menu bar,
//! an art-provider toolbar, an address bar and a status line.
//!
//! The built-in page talks to the application through `window.nativeGui`:
//! its button posts a message, and the toolbar's Send tool posts one back.
//! Navigation inside the page is limited to `https://` addresses; the
//! address bar can open anything. Build with `--features webview` and a
//! native backend feature.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/webview_demo.rs"]
mod webview_demo;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui::{
    ContainerDirection, GuiResult, LoopFlow, ToolUpdate, Ui, UiEvent, WebViewOptions, WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    use webview_demo::*;

    let backend = platform_backend::make_backend("NativeGuiRsWebView").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("WebView widget example"))
        .expect("window should be created");
    let column = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(column, ContainerDirection::Vertical)
        .expect("vertical column");
    ui.set_container_gap(column, 6).expect("column gap");
    ui.set_container_padding(column, 8).expect("column padding");

    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.text = Some("Navigation".to_owned());
            spec.toolbar_items = toolbar_items();
        })
        .expect("toolbar should be created");

    let address_row = ui
        .create(WidgetKind::Container, None)
        .expect("address row should be created");
    ui.set_container_direction(address_row, ContainerDirection::Horizontal)
        .expect("horizontal address row");
    ui.set_container_gap(address_row, 6).expect("address gap");
    let address = ui
        .create(WidgetKind::TextInput, Some(HOME))
        .expect("address bar should be created");
    let _ = ui.set_accessible_name(address, "Address");
    let go = ui
        .create(WidgetKind::Button, Some("Go"))
        .expect("go button should be created");

    let engine = match ui.webview_engine() {
        Ok(engine) => format!("{} {}", engine.name, engine.version),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    let view = ui
        .create_webview(WebViewOptions::new().allow_navigation("https://"))
        .expect("webview should be created");
    let _ = ui.set_accessible_name(view, "Page");
    ui.set_flex_grow(view, 1.0).expect("page grows");

    let status = ui
        .create(WidgetKind::Label, Some(&format!("Engine: {engine}")))
        .expect("status label should be created");

    ui.attach(window, column).expect("attach column");
    ui.attach(column, toolbar).expect("attach toolbar");
    ui.attach(column, address_row).expect("attach address row");
    ui.attach(address_row, address).expect("attach address");
    ui.attach(address_row, go).expect("attach go");
    ui.set_flex_grow(address, 1.0).expect("address grows");
    ui.attach(column, view).expect("attach page");
    ui.attach(column, status).expect("attach status");

    native_gui::menu! { ui => window:
        _file "File" {
            open_home "Home Page" @ "Ctrl+H",
            quit "Quit" @ "Ctrl+Q",
        },
        _view "View" {
            reload "Reload" @ "Ctrl+R",
            stop "Stop",
        },
        _go "Go" {
            back "Back" @ "Alt+Left",
            forward "Forward" @ "Alt+Right",
        },
        _page "Page" {
            greet "Send Message" @ "Ctrl+M",
            title "Read Title" @ "Ctrl+T",
        },
    }

    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 860, 600).expect("window size");
    ui.show(window).expect("show window");
    ui.webview_load_html(view, PAGE, Some(HOME))
        .expect("load the built-in page");

    let mut sent = 0u32;
    let mut title_request = None;
    // A capture or smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_WEBVIEW_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::run_until_closed_with(
        &mut ui,
        &autoclose,
        |ui, event| -> GuiResult<LoopFlow> {
            enum Action {
                Back,
                Forward,
                Reload,
                Stop,
                Home,
                Greet,
                Title,
                Open,
                Quit,
            }
            let action = match &event {
                UiEvent::ToolActivated { widget_id, tool_id } if *widget_id == toolbar => {
                    match *tool_id {
                        TOOL_BACK => Some(Action::Back),
                        TOOL_FORWARD => Some(Action::Forward),
                        TOOL_RELOAD => Some(Action::Reload),
                        TOOL_STOP => Some(Action::Stop),
                        TOOL_HOME => Some(Action::Home),
                        TOOL_GREET => Some(Action::Greet),
                        TOOL_TITLE => Some(Action::Title),
                        _ => None,
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    let item = *item_id;
                    if item == back {
                        Some(Action::Back)
                    } else if item == forward {
                        Some(Action::Forward)
                    } else if item == reload {
                        Some(Action::Reload)
                    } else if item == stop {
                        Some(Action::Stop)
                    } else if item == open_home {
                        Some(Action::Home)
                    } else if item == greet {
                        Some(Action::Greet)
                    } else if item == title {
                        Some(Action::Title)
                    } else if item == quit {
                        Some(Action::Quit)
                    } else {
                        None
                    }
                }
                UiEvent::Clicked { widget_id } if *widget_id == go => Some(Action::Open),
                UiEvent::TextSubmitted { widget_id, .. } if *widget_id == address => {
                    Some(Action::Open)
                }
                _ => None,
            };
            match action {
                Some(Action::Back) => ui.webview_go_back(view)?,
                Some(Action::Forward) => ui.webview_go_forward(view)?,
                Some(Action::Reload) => ui.webview_reload(view)?,
                Some(Action::Stop) => ui.webview_stop(view)?,
                Some(Action::Home) => ui.webview_load_html(view, PAGE, Some(HOME))?,
                Some(Action::Greet) => {
                    sent += 1;
                    ui.webview_post_message(view, &format!("greeting #{sent} from the app"))?;
                    ui.set_text(status, &format!("Sent greeting #{sent} to the page"))?;
                }
                Some(Action::Title) => {
                    title_request = Some(ui.webview_evaluate_script(view, "document.title")?);
                }
                Some(Action::Open) => {
                    let url = ui.text(address)?.trim().to_owned();
                    if let Err(error) = ui.webview_load_url(view, &url) {
                        ui.set_text(status, &error.to_string())?;
                    }
                }
                Some(Action::Quit) => return Ok(LoopFlow::Exit),
                None => {}
            }

            match event {
                UiEvent::WebViewLoadStarted { widget_id, url } if widget_id == view => {
                    ui.set_text(status, &format!("Loading {url}"))?;
                }
                UiEvent::WebViewLoadFinished { widget_id, url } if widget_id == view => {
                    ui.set_text(address, &url)?;
                    ui.set_text(status, &format!("Loaded with {engine}"))?;
                }
                UiEvent::WebViewLoadFailed {
                    widget_id, error, ..
                } if widget_id == view => {
                    ui.set_text(status, &format!("Load failed: {error}"))?;
                }
                UiEvent::WebViewNavigationBlocked { widget_id, url } if widget_id == view => {
                    ui.set_text(status, &format!("Blocked by the navigation policy: {url}"))?;
                }
                UiEvent::WebViewTitleChanged { widget_id, title } if widget_id == view => {
                    let caption = if title.is_empty() {
                        "WebView widget example".to_owned()
                    } else {
                        format!("{title} - WebView widget example")
                    };
                    ui.set_text(window, &caption)?;
                }
                UiEvent::WebViewMessage {
                    widget_id, body, ..
                } if widget_id == view => {
                    ui.set_text(status, &format!("The page says: {body}"))?;
                }
                UiEvent::WebViewScriptResult {
                    widget_id,
                    operation,
                    result,
                } if widget_id == view && Some(operation) == title_request => {
                    let text = match result {
                        Ok(json) => format!("document.title = {json}"),
                        Err(error) => format!("Script failed: {error}"),
                    };
                    ui.set_text(status, &text)?;
                }
                UiEvent::WebViewEngineFailed { widget_id, error } if widget_id == view => {
                    ui.set_text(status, &format!("Engine problem: {error}"))?;
                }
                _ => {}
            }

            if let Ok(state) = ui.webview_state(view) {
                for (tool, enabled) in [
                    (TOOL_BACK, state.can_go_back),
                    (TOOL_FORWARD, state.can_go_forward),
                    (TOOL_STOP, state.loading),
                ] {
                    let _ = ui.update_tool(toolbar, tool, ToolUpdate::new().with_enabled(enabled));
                }
                let _ = ui.set_menu_item_enabled(back, state.can_go_back);
                let _ = ui.set_menu_item_enabled(forward, state.can_go_forward);
            }
            Ok(LoopFlow::Continue)
        },
    )
    .expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a desktop backend: --features webview with gtk-backend, windows-backend or cocoa-backend.");
}
