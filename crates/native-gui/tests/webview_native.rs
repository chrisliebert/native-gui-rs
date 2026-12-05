//! WebView contract on the native backends.
//!
//! Drives the platform browser engine (WebView2, WKWebView, WebKitGTK 6)
//! through the shared API: an HTML document with a base URL loads and
//! reports its title, the `window.nativeGui` bridge carries messages both
//! ways, scripts return JSON values and exception messages, page-started
//! navigations outside the allowed prefixes and new windows are blocked, a
//! failed load is reported, history moves back, and removing the widget
//! tears the engine down. Nothing touches the network: the document comes
//! from a string, the blocked URLs never load, and the failing load goes to
//! a closed port on the loopback address.
//!
//! The same body runs on Mock (always), whose page model answers the same
//! calls deterministically. The target uses `harness = false` because AppKit
//! must run on the main thread. Set `NATIVE_GUI_WEBVIEW_SHOT_DIR` to save a
//! PNG of the rendered window.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use native_gui::e2e::{CaptureTarget, Driver, E2eBackend, WaitOptions};
use native_gui::{
    ContainerDirection, LoopFlow, Ui, UiEvent, WebViewBackend, WebViewOptions, WidgetKind,
};

const SUITE_NAME: &str = "webview_native";

const BASE: &str = "https://contract.native-gui.invalid/";

/// Engines may add or drop a trailing slash on the document URL.
fn is_base_url(url: &str) -> bool {
    url.trim_end_matches('/') == BASE.trim_end_matches('/') || url.starts_with(BASE)
}

const PAGE: &str = r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<title>WebView contract</title>
<style>
  body { font: 16px system-ui, sans-serif; margin: 24px; background: #f4f7fb; color: #1c2733; }
  h1 { font-size: 22px; color: #2756a8; margin: 0 0 12px; }
  #status { padding: 10px 14px; border-radius: 8px; background: #dfe9f8; display: inline-block; }
</style>
</head>
<body>
<h1>WebView contract</h1>
<p id="status">Waiting for the application</p>
<script>
  window.nativeGui.addEventListener('message', function (event) {
    document.getElementById('status').textContent = 'Application said: ' + event.data;
    window.nativeGui.postMessage('echo:' + event.data);
  });
  window.nativeGui.postMessage('ready:' + document.title);
</script>
</body>
</html>
"#;

type Events = Rc<RefCell<Vec<UiEvent>>>;

fn has(events: &Events, matches: impl Fn(&UiEvent) -> bool) -> bool {
    events.borrow().iter().any(matches)
}

/// Runs the contract and returns the native paths it exercised.
fn run_contract<B: E2eBackend + WebViewBackend>(
    mut ui: Ui<B>,
    platform: &str,
    page: impl Fn(&mut Ui<B>, PageAction<'_>),
) -> Vec<&'static str> {
    let mut exercised = Vec::new();
    let engine = ui
        .webview_engine()
        .unwrap_or_else(|e| panic!("{platform}: engine: {e}"));
    println!("{platform}: engine {} {}", engine.name, engine.version);
    assert!(!engine.name.is_empty() && !engine.version.is_empty());

    let window = ui
        .create(WidgetKind::Window, Some("WebView contract"))
        .unwrap();
    let column = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(column, ContainerDirection::Vertical)
        .unwrap();
    let view = ui
        .create_webview(WebViewOptions::new().allow_navigation(BASE))
        .unwrap_or_else(|e| panic!("{platform}: create_webview: {e}"));
    assert!(ui.is_webview(view));
    assert!(!ui.is_webview(column));
    assert!(ui.webview_load_url(column, "https://x.invalid/").is_err());
    assert!(ui.webview_load_url(view, "not a url").is_err());
    ui.attach(window, column).unwrap();
    ui.set_flex_grow(column, 1.0).unwrap();
    ui.attach(column, view).unwrap();
    ui.set_flex_grow(view, 1.0).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 640, 400).unwrap();
    ui.compute_layout(window, 640.0, 400.0).unwrap();
    ui.show(window).unwrap();
    ui.webview_load_html(view, PAGE, Some(BASE)).unwrap();

    let events: Events = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&events);
    let mut driver = Driver::new(ui, move |_ui: &mut Ui<B>, event: UiEvent| {
        if let UiEvent::WebViewLoadFailed { url, error, .. } = &event {
            println!("load failed: {url}: {error}");
        }
        seen.borrow_mut().push(event);
        Ok(LoopFlow::Continue)
    });
    let wait = WaitOptions::new(Duration::from_secs(20));
    let wait_for = |driver: &mut Driver<B, _>, what: &str, test: &dyn Fn(&UiEvent) -> bool| {
        driver
            .wait_until(wait, |_| Ok(has(&events, test)))
            .unwrap_or_else(|e| {
                panic!(
                    "{platform}: {what}: {e}; recorded events: {:?}",
                    events.borrow()
                )
            });
    };

    // The document loads at its base URL, reports its title, and its
    // inline script reaches the application through the bridge.
    wait_for(
        &mut driver,
        "document loaded",
        &|event| matches!(event, UiEvent::WebViewLoadFinished { url, .. } if is_base_url(url)),
    );
    assert!(has(&events, |event| matches!(
        event,
        UiEvent::WebViewLoadStarted { url, .. } if is_base_url(url)
    )));
    page(
        driver.ui_mut(),
        PageAction::Message(view, "ready:WebView contract"),
    );
    wait_for(&mut driver, "ready message", &|event| {
        matches!(event, UiEvent::WebViewMessage { body, source, .. }
            if body == "ready:WebView contract" && is_base_url(source))
    });
    driver
        .wait_until(wait, |driver| {
            Ok(driver.ui().webview_state(view)?.title.as_deref() == Some("WebView contract"))
        })
        .unwrap_or_else(|e| panic!("{platform}: title: {e}"));
    let state = driver.ui().webview_state(view).unwrap();
    assert!(state.url.as_deref().is_some_and(is_base_url));
    assert!(!state.can_go_forward);
    exercised.push("load");

    // Scripts: values come back as JSON, exceptions as their message.
    let evaluate = |driver: &mut Driver<B, _>, script: &str| {
        let operation = driver
            .ui_mut()
            .webview_evaluate_script(view, script)
            .unwrap();
        assert!(driver.ui().operation_pending(operation));
        let mut found = None;
        driver
            .wait_until(wait, |_| {
                found = events.borrow().iter().find_map(|event| match event {
                    UiEvent::WebViewScriptResult {
                        operation: done,
                        result,
                        ..
                    } if *done == operation => Some(result.clone()),
                    _ => None,
                });
                Ok(found.is_some())
            })
            .unwrap_or_else(|e| panic!("{platform}: script {script:?}: {e}"));
        assert!(!driver.ui().operation_pending(operation));
        found.unwrap()
    };
    assert_eq!(evaluate(&mut driver, "1 + 2"), Ok("3".to_owned()));
    assert_eq!(
        evaluate(&mut driver, "document.title"),
        Ok("\"WebView contract\"".to_owned())
    );
    let thrown = evaluate(&mut driver, "throw new Error('boom')");
    assert!(
        thrown
            .as_ref()
            .is_err_and(|message| message.contains("boom")),
        "{platform}: exception reported: {thrown:?}"
    );
    if platform != "mock" {
        assert_eq!(
            evaluate(&mut driver, "({ list: [1, 'two'], flag: true })"),
            Ok(r#"{"list":[1,"two"],"flag":true}"#.to_owned())
        );
        assert_eq!(evaluate(&mut driver, "undefined"), Ok("null".to_owned()));
        exercised.push("scripts");
    }

    // A message to the page reaches its listener, which answers.
    driver.ui_mut().webview_post_message(view, "hello").unwrap();
    page(driver.ui_mut(), PageAction::Message(view, "echo:hello"));
    wait_for(
        &mut driver,
        "echo",
        &|event| matches!(event, UiEvent::WebViewMessage { body, .. } if body == "echo:hello"),
    );
    if platform != "mock" {
        exercised.push("messages");
    }

    if let Ok(dir) = std::env::var("NATIVE_GUI_WEBVIEW_SHOT_DIR") {
        for _ in 0..40 {
            driver.pump().unwrap();
            std::thread::sleep(Duration::from_millis(25));
        }
        let shot = driver
            .screenshot(CaptureTarget::Window(window))
            .unwrap_or_else(|e| panic!("{platform}: window capture failed: {e}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = std::path::Path::new(&dir).join(format!("webview_{platform}.png"));
        shot.save_png(&path).unwrap();
        println!("saved {}", path.display());
    }

    // The page cannot leave the allowed prefix or open windows.
    let blocked = "https://blocked.native-gui.invalid/";
    if platform == "mock" {
        page(driver.ui_mut(), PageAction::Navigate(view, blocked));
    } else {
        let _ = evaluate(&mut driver, &format!("location.href = '{blocked}'"));
    }
    wait_for(
        &mut driver,
        "navigation blocked",
        &|event| matches!(event, UiEvent::WebViewNavigationBlocked { url, .. } if url.starts_with(blocked)),
    );
    if platform != "mock" {
        let popup = "https://popup.native-gui.invalid/";
        let _ = evaluate(&mut driver, &format!("window.open('{popup}'), 0"));
        wait_for(
            &mut driver,
            "new window blocked",
            &|event| matches!(event, UiEvent::WebViewNavigationBlocked { url, .. } if url.starts_with(popup)),
        );
        exercised.push("policy");
    }
    assert!(!has(&events, |event| matches!(
        event,
        UiEvent::WebViewLoadStarted { url, .. } if url.contains("blocked") || url.contains("popup")
    )));

    // URL loads add history entries; going back returns to the first one.
    // (HTML documents loaded with `webview_load_html` are not history
    // entries on WebKitGTK, so the history check uses URL loads.)
    let first = "data:text/html,%3Ctitle%3EOne%3C/title%3EOne";
    let second = "data:text/html,%3Ctitle%3ETwo%3C/title%3ETwo";
    for (url, title) in [(first, "One"), (second, "Two")] {
        driver.ui_mut().webview_load_url(view, url).unwrap();
        // Engines may normalize a data: URL, so the page is recognized by
        // its title.
        driver
            .wait_until(wait, |driver| {
                let state = driver.ui().webview_state(view)?;
                Ok(!state.loading && state.title.as_deref() == Some(title))
            })
            .unwrap_or_else(|e| panic!("{platform}: history page {title}: {e}"));
    }
    driver
        .wait_until(wait, |driver| {
            Ok(driver.ui().webview_state(view)?.can_go_back)
        })
        .unwrap_or_else(|e| panic!("{platform}: history: {e}"));
    events.borrow_mut().clear();
    driver.ui_mut().webview_go_back(view).unwrap();
    driver
        .wait_until(wait, |driver| {
            let state = driver.ui().webview_state(view)?;
            Ok(state.can_go_forward && state.title.as_deref() == Some("One"))
        })
        .unwrap_or_else(|e| panic!("{platform}: back: {e}"));
    assert!(
        !has(&events, |event| matches!(
            event,
            UiEvent::WebViewNavigationBlocked { .. }
        )),
        "{platform}: going back must not be checked against the navigation policy"
    );
    exercised.push("history");

    // A load that cannot connect is reported as failed.
    if platform != "mock" {
        events.borrow_mut().clear();
        driver
            .ui_mut()
            .webview_load_url(view, "http://127.0.0.1:65530/")
            .unwrap();
        wait_for(&mut driver, "failed load", &|event| {
            matches!(event, UiEvent::WebViewLoadFailed { .. })
        });
        exercised.push("load-failure");
    }

    driver.ui_mut().remove(window).unwrap();
    assert!(!driver.ui().is_webview(view));
    assert!(driver.ui().webview_state(view).is_err());
    for _ in 0..10 {
        driver.pump().unwrap();
    }
    exercised
}

/// What the Mock page model is asked to do in place of page scripts.
enum PageAction<'a> {
    Message(native_gui::WidgetId, &'a str),
    Navigate(native_gui::WidgetId, &'a str),
}

/// Native lanes run real page scripts, so they ignore page actions.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn native_page<B>(_ui: &mut Ui<B>, _action: PageAction<'_>)
where
    B: native_gui::Backend,
{
}

fn run_suite() {
    let mut missing = Ui::new(native_gui::backend::mock::MockBackend::default());
    missing.backend_mut().webview_runtime_missing = true;
    assert!(matches!(
        missing.webview_engine(),
        Err(native_gui::GuiError::WebView(
            native_gui::WebViewError::RuntimeUnavailable(_)
        ))
    ));
    assert!(missing.create_webview(WebViewOptions::new()).is_err());

    let mock = run_contract(
        Ui::new(native_gui::backend::mock::MockBackend::default()),
        "mock",
        |ui, action| {
            let backend = ui.backend_mut();
            match action {
                PageAction::Message(view, body) => backend.webview_page_message(view, body),
                PageAction::Navigate(view, url) => backend.webview_page_navigate(view, url),
            }
            .unwrap();
        },
    );
    println!("mock: exercised {mock:?}");

    let native: Option<(&str, Vec<&str>)> = None;
    #[cfg(all(target_os = "linux", feature = "gtk-backend"))]
    let native = {
        let _ = native;
        gtk4::init().expect("GTK display");
        let backend =
            native_gui::backend::linux_gtk::GtkBackend::new("com.native_gui.tests.webview");
        Some(("gtk", run_contract(Ui::new(backend), "gtk", native_page)))
    };
    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    let native = {
        let _ = native;
        // A missing runtime is reported by name before anything is created.
        std::env::set_var(
            "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
            r"C:\native-gui-no-webview2-here",
        );
        let mut probe = Ui::new(
            native_gui::backend::windows_win32::Win32Backend::new("native_gui.tests.webview.probe")
                .expect("Win32 backend"),
        );
        let error = probe
            .webview_engine()
            .expect_err("runtime override is missing");
        println!("win32: missing runtime reports: {error}");
        assert!(
            matches!(
                &error,
                native_gui::GuiError::WebView(native_gui::WebViewError::RuntimeUnavailable(text))
                    if text.contains("WebView2 Runtime")
            ),
            "{error}"
        );
        drop(probe);
        std::env::remove_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER");

        let backend =
            native_gui::backend::windows_win32::Win32Backend::new("native_gui.tests.webview")
                .expect("Win32 backend");
        Some((
            "win32",
            run_contract(Ui::new(backend), "win32", native_page),
        ))
    };
    #[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
    let native = {
        let _ = native;
        let backend = native_gui::backend::macos_cocoa::MacosBackend::new().expect("Cocoa backend");
        Some((
            "cocoa",
            run_contract(Ui::new(backend), "cocoa", native_page),
        ))
    };
    if let Some((platform, paths)) = native {
        println!("{platform}: exercised {paths:?}");
        for path in [
            "load",
            "scripts",
            "messages",
            "policy",
            "history",
            "load-failure",
        ] {
            assert!(paths.contains(&path), "{platform} exercised {path}");
        }
    }
    println!("test {SUITE_NAME} ... ok");
}

fn main() {
    // Minimal libtest protocol for this `harness = false` target, so
    // `cargo nextest` can list it and filters keep working.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--list") {
        if !args.iter().any(|arg| arg == "--ignored") {
            println!("{SUITE_NAME}: test");
        }
        return;
    }
    let exact = args.iter().any(|arg| arg == "--exact");
    let filters: Vec<&String> = args.iter().filter(|arg| !arg.starts_with('-')).collect();
    let selected = filters.is_empty()
        || filters.iter().any(|filter| {
            if exact {
                filter.as_str() == SUITE_NAME
            } else {
                SUITE_NAME.contains(filter.as_str())
            }
        });
    if selected {
        run_suite();
    }
}
