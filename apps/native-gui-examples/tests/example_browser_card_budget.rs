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
use example_browser_core::Category;
use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{TaskEvent, TaskId, Ui, UiEvent};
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
    assert!(
        height(ids.subtitle) >= 26,
        "subtitle {}",
        height(ids.subtitle)
    );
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

    // Test disabled launch (headless / disabled backend)
    browser.native_backend_override = Some(false);
    browser.select_row(&mut ui, Some(0));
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
    assert_eq!(
        browser.launched.len(),
        1,
        "cannot duplicate-launch running example"
    );

    // Click on launch button while running does nothing
    let _ = browser.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.launch,
        },
    );
    assert_eq!(
        browser.launched.len(),
        1,
        "cannot duplicate-launch running example via button"
    );

    // Task finished re-enables launch
    let _ = browser.update(
        &mut ui,
        UiEvent::Task(TaskEvent::Finished { task: TaskId(101) }),
    );
    assert!(browser.can_launch());
    assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(true));
}

#[test]
fn category_filtering_and_count_sync() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut browser = ExampleBrowser::new(root);
    browser.dry_run = true;
    let mut ui = Ui::new(MockBackend::default());
    let _window = browser.build(&mut ui).expect("build");
    let ids = browser.ids;
    let total = browser.catalog.entries.len();

    // Initial state: All category selected
    assert_eq!(browser.visible.len(), total);
    let count_text = ui
        .widget(ids.count)
        .and_then(|s| s.text.clone())
        .unwrap_or_default();
    assert_eq!(count_text, format!("Showing {total} of {total} examples"));

    // Click Apps chip (index 1 in ids.chips)
    let _ = browser.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.chips[1],
        },
    );
    let app_count = browser.catalog.count(Some(Category::Application));
    assert_eq!(browser.visible.len(), app_count);
    assert!(browser
        .visible
        .iter()
        .all(|&idx| browser.catalog.entries[idx].category == Category::Application));
    let count_text = ui
        .widget(ids.count)
        .and_then(|s| s.text.clone())
        .unwrap_or_default();
    assert_eq!(
        count_text,
        format!("Showing {app_count} of {total} examples")
    );

    // Click Demos chip (index 2 in ids.chips)
    let _ = browser.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.chips[2],
        },
    );
    let demo_count = browser.catalog.count(Some(Category::Demo));
    assert_eq!(browser.visible.len(), demo_count);
    assert!(browser
        .visible
        .iter()
        .all(|&idx| browser.catalog.entries[idx].category == Category::Demo));

    // Click Widgets chip (index 3 in ids.chips)
    let _ = browser.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.chips[3],
        },
    );
    let widget_count = browser.catalog.count(Some(Category::Widget));
    assert_eq!(browser.visible.len(), widget_count);
    assert!(browser
        .visible
        .iter()
        .all(|&idx| browser.catalog.entries[idx].category == Category::Widget));

    // Click All chip (index 0 in ids.chips) restores all
    let _ = browser.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.chips[0],
        },
    );
    assert_eq!(browser.visible.len(), total);
}

#[test]
fn search_filtering_and_detail_card_sync() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut browser = ExampleBrowser::new(root);
    browser.dry_run = true;
    let mut ui = Ui::new(MockBackend::default());
    let _window = browser.build(&mut ui).expect("build");
    let ids = browser.ids;
    let total = browser.catalog.entries.len();

    // Search "button"
    let _ = browser.update(
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.search,
            text: "button".to_owned(),
        },
    );
    assert!(!browser.visible.is_empty());
    assert!(browser.visible.len() < total);

    // Verify detail title matches selected item
    let selected_idx = browser.selected.expect("a selection exists");
    let selected_entry = &browser.catalog.entries[selected_idx];
    let title_text = ui
        .widget(ids.detail_title)
        .and_then(|s| s.text.clone())
        .unwrap_or_default();
    assert_eq!(title_text, selected_entry.title);

    let command_text = ui
        .widget(ids.command)
        .and_then(|s| s.text.clone())
        .unwrap_or_default();
    assert!(command_text.contains(&selected_entry.id));

    // Search query with no matches
    let _ = browser.update(
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.search,
            text: "zzz_no_matching_example_xyz".to_owned(),
        },
    );
    assert!(browser.visible.is_empty());
    assert!(browser.selected.is_none());
    let title_text = ui
        .widget(ids.detail_title)
        .and_then(|s| s.text.clone())
        .unwrap_or_default();
    assert_eq!(title_text, "No matching examples");
    for btn in [ids.launch, ids.copy, ids.source, ids.docs] {
        assert_eq!(
            ui.widget(btn).and_then(|s| s.enabled),
            Some(false),
            "button must be disabled on empty match"
        );
    }

    // Clearing search restores entries
    let _ = browser.update(
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.search,
            text: String::new(),
        },
    );
    assert_eq!(browser.visible.len(), total);
    assert!(browser.selected.is_some());
}

#[test]
fn interactive_launch_and_multi_task_lifecycle() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut browser = ExampleBrowser::new(root);
    browser.dry_run = true;
    browser.native_backend_override = Some(true);
    let mut ui = Ui::new(MockBackend::default());
    let _window = browser.build(&mut ui).expect("build");
    let ids = browser.ids;

    // Launch first example
    browser.select_row(&mut ui, Some(0));
    let first_idx = browser.visible[0];
    let first_title = browser.catalog.entries[first_idx].title.clone();
    let _ = browser.update(
        &mut ui,
        UiEvent::Activated {
            widget_id: ids.list,
            index: Some(0),
        },
    );
    assert_eq!(browser.launched.len(), 1);

    // Simulate task 1 running
    let task1 = TaskId(201);
    browser.running.insert(task1, first_title.clone());
    browser.refresh_launch_button(&mut ui);
    assert!(!browser.can_launch());
    assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(false));

    // Select second example
    browser.select_row(&mut ui, Some(1));
    let second_idx = browser.visible[1];
    let second_title = browser.catalog.entries[second_idx].title.clone();
    assert!(browser.can_launch());
    assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(true));

    // Launch second example
    let _ = browser.update(
        &mut ui,
        UiEvent::Activated {
            widget_id: ids.list,
            index: Some(1),
        },
    );
    assert_eq!(browser.launched.len(), 2);

    // Simulate task 2 running (now 2 running)
    let task2 = TaskId(202);
    browser.running.insert(task2, second_title.clone());
    browser.refresh_launch_button(&mut ui);
    assert_eq!(browser.running.len(), 2);
    assert!(!browser.can_launch());

    // Task 1 finishes cleanly
    let _ = browser.update(&mut ui, UiEvent::Task(TaskEvent::Finished { task: task1 }));
    assert_eq!(browser.running.len(), 1);
    let status_text = ui
        .widget(ids.status)
        .and_then(|s| s.text.clone())
        .unwrap_or_default();
    assert!(
        status_text.contains(&format!("{first_title} closed.")),
        "status: {status_text}"
    );

    // Task 2 fails with error
    let _ = browser.update(
        &mut ui,
        UiEvent::Task(TaskEvent::Failed {
            task: task2,
            message: "process terminated by signal".to_owned(),
        }),
    );
    assert!(browser.running.is_empty());
    let status_text = ui
        .widget(ids.status)
        .and_then(|s| s.text.clone())
        .unwrap_or_default();
    assert!(
        status_text.contains("process terminated by signal"),
        "status: {status_text}"
    );

    // With all tasks completed, second example can be launched again
    assert!(browser.can_launch());
    assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(true));
}

#[test]
fn button_actions_copy_source_docs() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut browser = ExampleBrowser::new(root);
    browser.dry_run = true;
    let mut ui = Ui::new(MockBackend::default());
    let _window = browser.build(&mut ui).expect("build");
    let ids = browser.ids;

    browser.select_row(&mut ui, Some(0));

    // Click Copy command
    let _ = browser.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.copy,
        },
    );
    let status_text = ui
        .widget(ids.status)
        .and_then(|s| s.text.clone())
        .unwrap_or_default();
    assert!(
        status_text.contains("Copied the launch command"),
        "status: {status_text}"
    );

    // Click View Source
    let _ = browser.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.source,
        },
    );
    assert!(
        browser
            .launched
            .iter()
            .any(|cmd| cmd.starts_with("open ") && cmd.ends_with(".rs")),
        "View source records open path"
    );
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
#[test]
fn example_browser_win32_runtime_e2e_interactive_lifecycle() {
    use native_gui::backend::windows_win32::Win32Backend;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut browser = ExampleBrowser::new(root);
    browser.dry_run = true;
    let backend =
        Win32Backend::new("native_gui.test.example_browser_e2e_win32").expect("win32 backend");
    let mut ui = Ui::new(backend);
    let window = browser.build(&mut ui).expect("build on Win32");
    assert!(ui.widget(window).is_some());

    let ids = browser.ids;
    browser
        .update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.chips[1],
            },
        )
        .expect("click Apps chip");
    assert_eq!(
        browser.visible.len(),
        browser.catalog.count(Some(Category::Application))
    );

    browser
        .update(
            &mut ui,
            UiEvent::TextChanged {
                widget_id: ids.search,
                text: "todo".to_owned(),
            },
        )
        .expect("type search");

    browser
        .update(
            &mut ui,
            UiEvent::TextSubmitted {
                widget_id: ids.search,
                text: "todo".to_owned(),
            },
        )
        .expect("submit search");
    assert!(
        browser.launched.is_empty(),
        "Enter in search must not launch on Win32"
    );
    assert_eq!(ui.focused(), Some(ids.list));

    browser
        .update(
            &mut ui,
            UiEvent::Activated {
                widget_id: ids.list,
                index: Some(0),
            },
        )
        .expect("activate row on Win32");
    assert_eq!(browser.launched.len(), 1);

    let token = TaskId(888);
    let title = browser.catalog.entries[browser.visible[0]].title.clone();
    browser.running.insert(token, title);
    browser.refresh_launch_button(&mut ui);
    assert!(!browser.can_launch());

    browser
        .update(&mut ui, UiEvent::Task(TaskEvent::Finished { task: token }))
        .expect("finish task");
    assert!(browser.can_launch());
}

#[cfg(all(target_os = "macos", feature = "cocoa"))]
#[test]
fn example_browser_cocoa_runtime_e2e_interactive_lifecycle() {
    use native_gui::backend::macos_cocoa::MacosBackend;

    if !MacosBackend::is_main_thread() {
        // AppKit NSWindow and interactive controls require the main thread; libtest worker
        // threads must skip live Cocoa instantiation to prevent foreign exception aborts.
        return;
    }

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut browser = ExampleBrowser::new(root);
    browser.dry_run = true;
    let backend = MacosBackend::new().expect("cocoa backend");
    let mut ui = Ui::new(backend);
    let window = browser.build(&mut ui).expect("build on Cocoa");
    assert!(ui.widget(window).is_some());

    let ids = browser.ids;
    browser
        .update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.chips[2],
            },
        )
        .expect("click Demos chip");
    assert_eq!(
        browser.visible.len(),
        browser.catalog.count(Some(Category::Demo))
    );

    browser
        .update(
            &mut ui,
            UiEvent::TextChanged {
                widget_id: ids.search,
                text: "chart".to_owned(),
            },
        )
        .expect("search chart");

    browser
        .update(
            &mut ui,
            UiEvent::TextSubmitted {
                widget_id: ids.search,
                text: "chart".to_owned(),
            },
        )
        .expect("submit search");
    assert!(
        browser.launched.is_empty(),
        "Enter in search must not launch on Cocoa"
    );
    assert_eq!(ui.focused(), Some(ids.list));
}

/// The About pane and summaries are user-facing: maintainer tracker ids in
/// parentheses are dropped, other parentheses stay.
#[test]
fn tracker_ids_are_stripped_from_card_text() {
    use example_browser_core::strip_tracker_refs;
    assert_eq!(
        strip_tracker_refs("Native Log Viewer Application (B-712)."),
        "Native Log Viewer Application."
    );
    assert_eq!(
        strip_tracker_refs("a visual designer (backlog B-029/B-059) and (PLAN-004 / B-295) more"),
        "a visual designer and more"
    );
    assert_eq!(
        strip_tracker_refs("Native toolbar demo (NPC-008d, backlog B-393)."),
        "Native toolbar demo."
    );
    assert_eq!(
        strip_tracker_refs("keeps (the) words (x-1)"),
        "keeps (the) words (x-1)"
    );

    let catalog = example_browser_core::Catalog::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    for entry in &catalog.entries {
        assert!(
            !entry.summary.contains("(B-") && !entry.about.contains("(B-"),
            "{} card text still shows a tracker id: {}",
            entry.id,
            entry.summary
        );
    }
}

#[test]
fn tracker_ids_inside_prose_parentheses_are_dropped() {
    use example_browser_core::strip_tracker_refs;
    assert_eq!(
        strip_tracker_refs(
            "vertical (B-400; Win32's `CCS_VERT` is creation-time only) and (`IconRole`, B-483)"
        ),
        "vertical (Win32's `CCS_VERT` is creation-time only) and (`IconRole`)"
    );
}
