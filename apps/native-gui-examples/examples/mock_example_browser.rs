//! Headless walkthrough of the Example Browser (default features, no display).
//!
//! Loads the real catalog from this checkout, checks the shared model in
//! `examples/common/example_browser_core.rs` (categories, search, doc
//! headers, label presentation, screenshot fallback, launch commands), then drives
//! the same `App` that `gui_example_browser` runs natively on `MockBackend`
//! with `dry_run` set: filter chips, search, row selection, the detail card,
//! and launching (recorded rather than spawned).

#[path = "common/example_browser_app.rs"]
mod example_browser_app;
#[path = "common/example_browser_core.rs"]
mod example_browser_core;

use example_browser_app::ExampleBrowser;
use example_browser_core::{
    about_without_summary, doc_header, humanize, is_meaningful_diagnostic, widget_kinds, Catalog,
    Category, ExampleEntry, Filter, LaunchPlan, Platform, SELF_ID,
};
use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{LabelWrap, TaskEvent, TaskId, Ui, UiEvent};
use std::path::{Path, PathBuf};

struct Report {
    passed: usize,
    failed: usize,
}

impl Report {
    fn check(&mut self, name: &str, ok: bool, detail: impl std::fmt::Display) {
        if ok {
            println!("[pass] {name} — {detail}");
            self.passed += 1;
        } else {
            println!("[fail] {name} — {detail}");
            self.failed += 1;
        }
    }
}

fn text(ui: &Ui<MockBackend>, id: native_gui::WidgetId) -> String {
    ui.widget(id)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut report = Report {
        passed: 0,
        failed: 0,
    };

    check_model(&root, &mut report);
    check_app(&root, &mut report);

    println!();
    if report.failed == 0 {
        println!("PASS mock_example_browser: {} checks passed", report.passed);
    } else {
        println!(
            "FAIL mock_example_browser: {} passed, {} failed",
            report.passed, report.failed
        );
        std::process::exit(1);
    }
}

fn check_model(root: &Path, report: &mut Report) {
    let catalog = Catalog::load(root);
    let total = catalog.entries.len();
    report.check("catalog loads", total >= 20, format!("{total} examples"));
    report.check(
        "browser does not list itself",
        catalog.find(SELF_ID).is_none(),
        SELF_ID,
    );
    report.check(
        "only gui_* examples are listed",
        catalog
            .entries
            .iter()
            .all(|entry| entry.id.starts_with("gui_")),
        "no mock_* or helper binaries",
    );
    let by_category: usize = Category::ALL
        .iter()
        .map(|category| catalog.count(Some(*category)))
        .sum();
    report.check(
        "categories partition the catalog",
        by_category == total && Category::ALL.iter().all(|c| catalog.count(Some(*c)) > 0),
        Category::ALL
            .iter()
            .map(|c| format!("{} {}", catalog.count(Some(*c)), c.plural()))
            .collect::<Vec<_>>()
            .join(", "),
    );

    let button = catalog.find("gui_widget_button");
    report.check(
        "manifest metadata merges in",
        button.is_some_and(|entry| {
            entry.category == Category::Widget
                && !entry.summary.is_empty()
                && entry.widgets.iter().any(|kind| kind == "Button")
                && entry.mock_twin.as_deref() == Some("mock_widget_button")
        }),
        "gui_widget_button: widget, summary, Button kind, mock twin",
    );

    let widgets_only = catalog.filtered(&Filter {
        category: Some(Category::Widget),
        query: String::new(),
    });
    report.check(
        "category filter",
        widgets_only.len() == catalog.count(Some(Category::Widget))
            && widgets_only
                .iter()
                .all(|&index| catalog.entries[index].category == Category::Widget),
        format!("{} widget examples", widgets_only.len()),
    );
    let search = catalog.filtered(&Filter {
        category: None,
        query: "TEXT input".to_owned(),
    });
    report.check(
        "search is case-insensitive and all-terms",
        search
            .iter()
            .any(|&index| catalog.entries[index].id == "gui_widget_text_input"),
        format!("\"TEXT input\" → {} matches", search.len()),
    );
    let none = catalog.filtered(&Filter {
        category: None,
        query: "zzz-no-such-example".to_owned(),
    });
    report.check("search with no matches", none.is_empty(), "empty result");

    report.check(
        "humanize ids",
        humanize("gui_widget_text_input") == "Text Input"
            && humanize("gui_todo_board") == "Todo Board",
        "Text Input / Todo Board",
    );
    let source = "// filepath: x\n//! First line\n//! continues.\n//!\n//! Second.\n\nfn main() {}";
    report.check(
        "doc header paragraphs",
        doc_header(source) == "First line continues.\n\nSecond.",
        format!("{:?}", doc_header(source)),
    );
    let listed =
        "//! Intro sentence.\n//!\n//! - First bullet\n//! - Second bullet\n\nfn main() {}";
    report.check(
        "doc header keeps list items on their own lines",
        doc_header(listed) == "Intro sentence.\n\n- First bullet\n- Second bullet",
        format!("{:?}", doc_header(listed)),
    );
    report.check(
        "widget kind scan",
        widget_kinds(
            "WidgetKind::Label; WidgetKind::Button; WidgetKind::Label; WidgetKind::default",
        ) == ["Button", "Label"],
        "Button, Label",
    );
    report.check(
        "about drops a restated summary",
        about_without_summary(
            "Searchable browser of the widget set with a live preview.",
            "Native lab: a searchable browser of the widget set with a live preview.\n\nMore.",
        ) == "More."
            && about_without_summary("Paint pixels.", "Unrelated opening.\n\nMore.")
                == "Unrelated opening.\n\nMore.",
        "restated paragraph removed, distinct one kept",
    );
    report.check(
        "status bar skips driver chatter",
        !is_meaningful_diagnostic("libEGL warning: DRI3 unavailable")
            && is_meaningful_diagnostic("thread 'main' panicked at src/main.rs")
            && is_meaningful_diagnostic("error[E0425]: cannot find value"),
        "libEGL ignored, panics/errors kept",
    );

    let fallback = ExampleEntry {
        shots: vec![
            example_browser_core::Shot {
                platform: Platform::Windows,
                status: "captured".to_owned(),
                path: Some(PathBuf::from("windows.png")),
            },
            example_browser_core::Shot {
                platform: Platform::Linux,
                status: "pending".to_owned(),
                path: None,
            },
        ],
        ..button
            .cloned()
            .expect("gui_widget_button is in the catalog")
    };
    report.check(
        "screenshot falls back across platforms",
        fallback
            .screenshot(Platform::Linux)
            .is_some_and(|(shot, _)| shot.platform == Platform::Windows),
        "Linux pending → Windows capture",
    );

    if let Some(vulkan) = catalog
        .entries
        .iter()
        .find(|entry| entry.extra_features.iter().any(|f| f == "vulkan-demo"))
    {
        let plan = LaunchPlan::cargo(root, vulkan, Some("gtk-backend"), false);
        report.check(
            "launch plan adds extra features",
            plan.command_line()
                == format!(
                    "cargo run --quiet --features gtk-backend,vulkan-demo --example {}",
                    vulkan.id
                ),
            plan.command_line(),
        );
    }
    if let Some(entry) = button {
        let plan = LaunchPlan::cargo(root, entry, None, true);
        report.check(
            "launch plan without a backend feature",
            plan.command_line() == "cargo run --quiet --release --example gui_widget_button",
            plan.command_line(),
        );
    }
}

fn check_app(root: &Path, report: &mut Report) {
    let mut ui = Ui::new(MockBackend::default());
    let mut browser = ExampleBrowser::new(root.to_path_buf());
    browser.dry_run = true;
    let window = match browser.build(&mut ui) {
        Ok(window) => window,
        Err(error) => {
            report.check("app builds on Mock", false, error);
            return;
        }
    };
    let ids = browser.ids;
    let total = browser.catalog.entries.len();
    report.check(
        "app builds on Mock",
        ui.widget(window).is_some() && ui.widget_count() > 30,
        format!("{} widgets", ui.widget_count()),
    );
    report.check(
        "detail prose uses the shared wrapping API",
        [ids.summary, ids.about, ids.widgets].iter().all(|id| {
            ui.widget(*id)
                .is_some_and(|spec| spec.label_wrap == LabelWrap::WordChar)
        }),
        "summary, about, and widget labels use WordChar",
    );
    report.check(
        "action buttons have stock icons configured",
        ui.widget(ids.launch).and_then(|spec| spec.icon) == Some(native_gui::IconRole::Play)
            && ui.widget(ids.copy).and_then(|spec| spec.icon) == Some(native_gui::IconRole::Copy)
            && ui.widget(ids.source).and_then(|spec| spec.icon) == Some(native_gui::IconRole::File)
            && ui.widget(ids.docs).and_then(|spec| spec.icon) == Some(native_gui::IconRole::Help),
        "launch (Play), copy (Copy), source (File), docs (Help)",
    );

    let rows = ui
        .widget(ids.list)
        .map(|spec| spec.list_rows.len())
        .unwrap_or(0);
    report.check(
        "list shows every example",
        rows == total && text(&ui, ids.count) == format!("Showing {total} of {total} examples"),
        text(&ui, ids.count),
    );
    let first = browser.catalog.entries[browser.visible[0]].title.clone();
    report.check(
        "first row is selected on start",
        browser.selected == Some(browser.visible[0]) && text(&ui, ids.detail_title) == first,
        &first,
    );

    let send = |browser: &mut ExampleBrowser, ui: &mut Ui<MockBackend>, event: UiEvent| {
        if let Err(error) = browser.update(ui, event) {
            println!("[warn] update failed: {error}");
        }
    };

    send(
        &mut browser,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.chips[3],
        },
    );
    let widget_count = browser.catalog.count(Some(Category::Widget));
    report.check(
        "Widgets chip filters the list",
        browser.visible.len() == widget_count
            && ui.widget(ids.list).map(|spec| spec.list_rows.len()) == Some(widget_count),
        text(&ui, ids.count),
    );

    send(
        &mut browser,
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.search,
            text: "button".to_owned(),
        },
    );
    let row = browser
        .visible
        .iter()
        .position(|&index| browser.catalog.entries[index].id == "gui_widget_button");
    report.check(
        "search narrows within the category",
        row.is_some() && browser.visible.len() < widget_count,
        text(&ui, ids.count),
    );

    // B-1452: Pressing Enter in search selects first visible match and focuses the list;
    // it MUST NOT spawn cargo run or record a launch.
    send(
        &mut browser,
        &mut ui,
        UiEvent::TextSubmitted {
            widget_id: ids.search,
            text: "button".to_owned(),
        },
    );
    report.check(
        "Enter in search does not launch and moves focus to list",
        browser.launched.is_empty()
            && browser.selected == Some(browser.visible[0])
            && ui.focused() == Some(ids.list),
        format!(
            "launched: {}, focused: {:?}",
            browser.launched.len(),
            ui.focused()
        ),
    );

    // B-1452 / F-10: with Launch disabled (simulate headless build), list Activated spawns nothing.
    browser.native_backend_override = Some(false);
    if let Some(r) = row {
        browser.select_row(&mut ui, Some(r));
    }
    report.check(
        "Launch is disabled in headless build",
        !browser.can_launch() && ui.widget(ids.launch).and_then(|spec| spec.enabled) == Some(false),
        "can_launch is false, launch button is disabled",
    );

    if let Some(row) = row {
        send(
            &mut browser,
            &mut ui,
            UiEvent::Activated {
                widget_id: ids.list,
                index: Some(row),
            },
        );
        report.check(
            "activating a row with Launch disabled spawns nothing (closes F-10)",
            browser.launched.is_empty(),
            format!("launched: {}", browser.launched.len()),
        );

        // Now simulate native backend availability and verify explicit launch
        browser.native_backend_override = Some(true);
        browser.select_row(&mut ui, Some(row));
        report.check(
            "Launch is enabled when native backend is available",
            browser.can_launch()
                && ui.widget(ids.launch).and_then(|spec| spec.enabled) == Some(true),
            "can_launch is true, launch button is enabled",
        );

        send(
            &mut browser,
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.list,
                selected: None,
                index: Some(row),
            },
        );
        report.check(
            "selecting a row renders the card",
            text(&ui, ids.detail_title) == "Button"
                && text(&ui, ids.detail_meta).contains("gui_widget_button")
                && !text(&ui, ids.summary).is_empty()
                && text(&ui, ids.command).ends_with("--example gui_widget_button"),
            text(&ui, ids.detail_meta),
        );
        report.check(
            "caption reports screenshot lanes",
            text(&ui, ids.caption).starts_with("Screenshots"),
            text(&ui, ids.caption),
        );

        send(
            &mut browser,
            &mut ui,
            UiEvent::Activated {
                widget_id: ids.list,
                index: Some(row),
            },
        );
        report.check(
            "activating a row launches exactly once when enabled",
            browser.launched.len() == 1
                && browser.launched[0].ends_with("--example gui_widget_button"),
            browser.launched.join(" | "),
        );

        // B-1452: while an example is running, it cannot be launched again
        browser.running.insert(TaskId(1), "Button".to_owned());
        browser.refresh_launch_button(&mut ui);
        report.check(
            "Launch is disabled while selected example is already running",
            !browser.can_launch()
                && ui.widget(ids.launch).and_then(|spec| spec.enabled) == Some(false),
            "Button is already running",
        );
        send(
            &mut browser,
            &mut ui,
            UiEvent::Activated {
                widget_id: ids.list,
                index: Some(row),
            },
        );
        report.check(
            "activating a running example spawns nothing",
            browser.launched.len() == 1,
            "still 1 launch recorded",
        );
        send(
            &mut browser,
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.launch,
            },
        );
        report.check(
            "clicking disabled launch button spawns nothing",
            browser.launched.len() == 1,
            "still 1 launch recorded",
        );

        // Complete the task and verify launch re-enabled
        send(
            &mut browser,
            &mut ui,
            UiEvent::Task(TaskEvent::Finished { task: TaskId(1) }),
        );
        report.check(
            "Launch is re-enabled when running task completes",
            browser.can_launch()
                && ui.widget(ids.launch).and_then(|spec| spec.enabled) == Some(true),
            "Button task finished, launch re-enabled",
        );

        send(
            &mut browser,
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.source,
            },
        );
        report.check(
            "View source opens the example file",
            browser
                .launched
                .last()
                .is_some_and(|line| line.ends_with("gui_widget_button.rs")),
            browser.launched.last().cloned().unwrap_or_default(),
        );
    }

    send(
        &mut browser,
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.search,
            text: "zzz-no-such-example".to_owned(),
        },
    );
    report.check(
        "empty search shows a friendly card",
        browser.selected.is_none()
            && text(&ui, ids.detail_title) == "No matching examples"
            && ui.widget(ids.launch).and_then(|spec| spec.enabled) == Some(false),
        text(&ui, ids.detail_title),
    );

    send(
        &mut browser,
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.search,
            text: String::new(),
        },
    );
    send(
        &mut browser,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.chips[0],
        },
    );
    report.check(
        "All chip restores the full catalog",
        browser.visible.len() == total,
        text(&ui, ids.count),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_walkthrough_checks() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut report = Report {
            passed: 0,
            failed: 0,
        };
        check_model(&root, &mut report);
        check_app(&root, &mut report);
        assert_eq!(report.failed, 0, "mock_example_browser checks failed");
    }

    #[test]
    fn search_enter_selects_first_match_without_launching_and_focuses_list() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut ui = Ui::new(MockBackend::default());
        let mut browser = ExampleBrowser::new(root);
        browser.dry_run = true;
        browser.native_backend_override = Some(true);
        let _ = browser.build(&mut ui).expect("build");
        let ids = browser.ids;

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
            "Enter in search must never launch"
        );
        assert_eq!(
            ui.focused(),
            Some(ids.list),
            "Enter in search must move focus to list"
        );
        assert_eq!(
            browser.selected,
            Some(browser.visible[0]),
            "Enter in search must select first visible match"
        );
    }

    #[test]
    fn headless_build_disables_launch_and_blocks_row_activation() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut ui = Ui::new(MockBackend::default());
        let mut browser = ExampleBrowser::new(root);
        browser.dry_run = true;
        browser.native_backend_override = Some(false);
        let _ = browser.build(&mut ui).expect("build");
        let ids = browser.ids;

        assert!(!browser.can_launch());
        assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(false));

        let _ = browser.update(
            &mut ui,
            UiEvent::Activated {
                widget_id: ids.list,
                index: Some(0),
            },
        );
        assert!(
            browser.launched.is_empty(),
            "Activated must not launch when can_launch is false"
        );
    }

    #[test]
    fn running_example_disables_launch_button_and_blocks_duplicate_activation() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut ui = Ui::new(MockBackend::default());
        let mut browser = ExampleBrowser::new(root);
        browser.dry_run = true;
        browser.native_backend_override = Some(true);
        let _ = browser.build(&mut ui).expect("build");
        let ids = browser.ids;

        assert!(browser.can_launch());
        assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(true));

        let entry = &browser.catalog.entries[browser.visible[0]];
        browser
            .running
            .insert(native_gui::TaskId(42), entry.title.clone());
        browser.refresh_launch_button(&mut ui);

        assert!(!browser.can_launch());
        assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(false));

        let _ = browser.update(
            &mut ui,
            UiEvent::Activated {
                widget_id: ids.list,
                index: Some(0),
            },
        );
        assert!(
            browser.launched.is_empty(),
            "Must not launch while example is already running"
        );

        // Complete the task
        let _ = browser.update(
            &mut ui,
            UiEvent::Task(native_gui::TaskEvent::Finished {
                task: native_gui::TaskId(42),
            }),
        );
        assert!(browser.can_launch());
        assert_eq!(ui.widget(ids.launch).and_then(|s| s.enabled), Some(true));
    }
}
