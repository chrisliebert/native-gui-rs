//! The Example Browser card keeps every text row at its declared height.
//!
//! r6b book review (Windows G.6): the detail card's fixed rows added up to
//! 652 px inside a 601 px card, so the shared layout shrank every row and
//! Win32 (which places controls at exactly the computed size, with 13 pt
//! fonts) clipped headings, the footer and the status bar vertically. The
//! "Copy command" button was also narrower than its icon plus label.

#[path = "../examples/common/example_browser_app.rs"]
mod example_browser_app;

#[path = "../examples/common/example_browser_core.rs"]
mod example_browser_core;

use example_browser_app::ExampleBrowser;
use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{TaskId, TaskEvent, Ui, UiEvent};
use std::path::PathBuf;

#[test]
fn detail_card_rows_are_not_compressed() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut browser = ExampleBrowser::new(root);
    browser.dry_run = true;
    let mut ui = Ui::new(MockBackend::default());
    let window = browser.build(&mut ui).expect("build");
    let (w, h) = ui.widget(window).and_then(|s| s.size).expect("window size");
    ui.compute_layout(window, w as f32, h as f32)
        .expect("layout");

    let ids = browser.ids;
    let height = |id| ui.widget(id).and_then(|s| s.size).expect("size").1;
    let width = |id| ui.widget(id).and_then(|s| s.size).expect("size").0;
    assert!(
        height(ids.detail_title) >= 40,
        "title {}",
        height(ids.detail_title)
    );
    for (name, id) in [
        ("meta", ids.detail_meta),
        ("caption", ids.caption),
        ("command", ids.command),
        ("count", ids.count),
        ("status", ids.status),
    ] {
        assert!(
            height(id) >= 24,
            "{name} row compressed to {}px",
            height(id)
        );
    }
    assert!(height(ids.summary) >= 54, "summary {}", height(ids.summary));
    assert!(height(ids.about) >= 80, "about {}", height(ids.about));
    assert!(width(ids.copy) >= 170, "Copy command {}", width(ids.copy));
    assert!(width(ids.badge) >= 190, "badge {}", width(ids.badge));
    assert!(height(ids.subtitle) >= 26, "subtitle {}", height(ids.subtitle));
    assert!(
        ui.widget(ids.subtitle)
            .and_then(|s| s.text.clone())
            .as_deref()
            .unwrap_or_default()
            .contains("available examples"),
        "subtitle should clarify platform-available count"
    );
}

#[test]
fn search_enter_and_launch_guard_lifecycle() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut browser = ExampleBrowser::new(root);
    browser.dry_run = true;
    let mut ui = Ui::new(MockBackend::default());
    let _window = browser.build(&mut ui).expect("build");
    let ids = browser.ids;

    // Default mock is headless: launch is disabled
    assert!(!browser.can_launch());
    assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(false));

    // Pressing Enter in search selects first match and focuses list without launching
    let _ = browser.update(
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.search,
            text: "button".to_owned(),
        },
    );
    let _ = browser.update(
        &mut ui,
        UiEvent::TextSubmitted {
            widget_id: ids.search,
            text: "button".to_owned(),
        },
    );
    assert!(
        browser.launched.is_empty(),
        "search Enter must not launch example"
    );
    assert_eq!(
        ui.focused(),
        Some(ids.list),
        "search Enter must move focus to list"
    );
    assert_eq!(
        browser.selected,
        Some(browser.visible[0]),
        "search Enter selects first visible match"
    );

    // Activation while disabled does not launch (closes F-10)
    let _ = browser.update(
        &mut ui,
        UiEvent::Activated {
            widget_id: ids.list,
            index: Some(0),
        },
    );
    assert!(
        browser.launched.is_empty(),
        "activating a row with Launch disabled must not launch"
    );

    // When backend launch is allowed
    browser.native_backend_override = Some(true);
    browser.select_row(&mut ui, Some(0));
    assert!(browser.can_launch());
    assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(true));

    // Activation launches
    let _ = browser.update(
        &mut ui,
        UiEvent::Activated {
            widget_id: ids.list,
            index: Some(0),
        },
    );
    assert_eq!(browser.launched.len(), 1);

    // While running, launch is disabled
    let entry = &browser.catalog.entries[browser.visible[0]];
    browser.running.insert(TaskId(101), entry.title.clone());
    browser.refresh_launch_button(&mut ui);
    assert!(!browser.can_launch());
    assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(false));

    // Activation while running does nothing
    let _ = browser.update(
        &mut ui,
        UiEvent::Activated {
            widget_id: ids.list,
            index: Some(0),
        },
    );
    assert_eq!(browser.launched.len(), 1, "cannot duplicate-launch running example");

    // Click on launch button while running does nothing
    let _ = browser.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.launch,
        },
    );
    assert_eq!(browser.launched.len(), 1, "cannot duplicate-launch running example via button");

    // Task finished re-enables launch
    let _ = browser.update(
        &mut ui,
        UiEvent::Task(TaskEvent::Finished {
            task: TaskId(101),
        }),
    );
    assert!(browser.can_launch());
    assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(true));
}
