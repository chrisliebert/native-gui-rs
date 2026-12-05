//! Headless WebView walkthrough on the Mock backend: loads the demo page,
//! runs a script, exchanges messages, and checks the navigation policy.

#[path = "common/webview_demo.rs"]
mod webview_demo;

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent, WebViewOptions, WidgetKind};

fn drain(ui: &mut Ui<MockBackend>) -> Vec<UiEvent> {
    std::iter::from_fn(|| ui.poll_event().expect("poll")).collect()
}

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let engine = ui.webview_engine().expect("engine");
    let window = ui
        .create(WidgetKind::Window, Some("WebView widget example"))
        .expect("window");
    let view = ui
        .create_webview(WebViewOptions::new().allow_navigation("https://"))
        .expect("webview");
    ui.attach(window, view).expect("attach webview");
    ui.show(window).expect("show");

    // The built-in page loads at its fixed address and reports its title.
    ui.webview_load_html(view, webview_demo::PAGE, Some(webview_demo::HOME))
        .expect("load page");
    let events = drain(&mut ui);
    assert!(events
        .iter()
        .any(|event| matches!(event, UiEvent::WebViewLoadFinished { .. })));
    let state = ui.webview_state(view).expect("state");
    assert_eq!(state.url.as_deref(), Some(webview_demo::HOME));

    // A script result comes back as JSON with the id the call returned.
    let operation = ui.webview_evaluate_script(view, "1 + 2").expect("script");
    let answered = drain(&mut ui).into_iter().any(|event| {
        matches!(event, UiEvent::WebViewScriptResult { operation: id, result: Ok(ref json), .. } if id == operation && json == "3")
    });
    assert!(answered, "1 + 2 evaluates to 3");

    // The page posts a message; the application answers it.
    ui.backend_mut()
        .webview_page_message(view, "hello")
        .expect("page message");
    let received = drain(&mut ui)
        .into_iter()
        .any(|event| matches!(event, UiEvent::WebViewMessage { ref body, .. } if body == "hello"));
    assert!(received, "the page's message arrives");
    ui.webview_post_message(view, "hello from the application")
        .expect("post message");

    // A link to a non-https address is refused by the policy.
    ui.backend_mut()
        .webview_page_navigate(view, "http://example.invalid/")
        .expect("page navigation");
    let blocked = drain(&mut ui)
        .into_iter()
        .any(|event| matches!(event, UiEvent::WebViewNavigationBlocked { .. }));
    assert!(blocked, "plain http is outside the allowed prefixes");

    println!(
        "WebView example: {} {}, page {:?}, title {:?}",
        engine.name,
        engine.version,
        state.url.unwrap_or_default(),
        state.title.unwrap_or_default()
    );
}
