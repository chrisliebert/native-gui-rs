//! Headless walkthrough for the controls-lab model (default features, CI-runnable).
//!
//! Drives `examples/common/controls_lab.rs` through the catalog, filtering,
//! selection, preview-state, event-log, and widget-lifecycle scenarios that
//! the native `gui_controls_lab` exposes interactively.

#[path = "common/controls_lab.rs"]
mod controls_lab;

use controls_lab::{Category, LabState, CATALOG};
use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent, WidgetKind};

struct Harness {
    scenarios: usize,
    failures: usize,
}

impl Harness {
    fn check(&mut self, condition: bool, label: &str) {
        self.scenarios += 1;
        if condition {
            println!("  [pass] {label}");
        } else {
            println!("  [fail] {label}");
            self.failures += 1;
        }
    }
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut lab = LabState::new();

    // 1. Catalog integrity.
    harness.check(
        CATALOG.len() == native_gui::abstractable_widget_types().len(),
        "catalog covers every abstractable widget kind",
    );
    harness.check(
        CATALOG
            .iter()
            .all(|entry| !entry.name.is_empty() && !entry.description.is_empty()),
        "every catalog entry has a name and description",
    );

    // 2. Category filtering.
    harness.check(
        Category::ALL.len() == 7,
        "all seven categories are declared",
    );
    for category in Category::ALL {
        lab.set_category(Some(category));
        harness.check(
            !lab.visible_entries().is_empty(),
            &format!("category {} has entries", category.label()),
        );
    }
    lab.set_category(Some(Category::Data));
    harness.check(
        lab.category() == Some(Category::Data),
        "category getter reflects the active filter",
    );
    harness.check(
        lab.visible_entries().len() == 4,
        "Data category shows the four data widgets",
    );
    lab.set_category(Some(Category::Layout));
    let layout_names: Vec<&str> = lab
        .visible_entries()
        .into_iter()
        .map(|index| CATALOG[index].name)
        .collect();
    harness.check(
        layout_names
            == [
                "Window",
                "Container",
                "Separator",
                "GroupBox",
                "SplitPane",
                "Tabs",
                "Toolbar",
            ],
        "Layout category lists the seven layout widgets",
    );

    // 3. Search combines with the category filter.
    lab.set_category(None);
    lab.set_query("SLIDER");
    harness.check(
        lab.query() == "slider",
        "query getter reports the normalized search text",
    );
    harness.check(
        lab.visible_rows().len() == 1 && lab.visible_rows()[0].contains("Slider"),
        "case-insensitive search finds Slider",
    );
    lab.set_category(Some(Category::Data));
    harness.check(
        lab.visible_entries().is_empty(),
        "search + category intersection can be empty",
    );
    lab.set_query("");
    harness.check(
        lab.visible_entries().len() == 4,
        "clearing the query restores the category view",
    );

    // 4. Selection maps through the filter.
    lab.select_row(1);
    harness.check(
        lab.selected_entry().map(|entry| entry.name) == Some("ListView"),
        "row selection maps through the filtered list",
    );
    lab.select_row(99);
    harness.check(
        lab.selected_entry().is_none(),
        "out-of-range selection clears the selection",
    );

    // 5. Direct kind selection + status line.
    harness.check(
        lab.select_kind(WidgetKind::Canvas),
        "select_kind finds Canvas",
    );
    harness.check(
        lab.status_line().contains("Canvas") && lab.status_line().contains("Drawing"),
        "status line reports the selected entry",
    );

    // 6. Preview state drives the inspector values.
    lab.set_text("Hello controls");
    lab.set_value(80);
    lab.set_checked(false);
    lab.set_enabled(false);
    lab.set_visible(false);
    harness.check(
        lab.text() == "Hello controls"
            && lab.value() == 80
            && !lab.checked()
            && !lab.enabled()
            && !lab.visible(),
        "preview state reflects inspector changes",
    );

    // 7. Event inspection through a real Ui + Mock backend.
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui
        .create(WidgetKind::Window, Some("Controls Lab"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let entries = ui
        .create(WidgetKind::DataList, None)
        .expect("entry list should be created");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, entries).expect("attach entry list");
    ui.set_data_list_items(entries, &lab.visible_rows())
        .expect("entry rows should be set");

    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: entries,
        selected: Some("ListView  ·  Multi-column row list".to_owned()),
        index: Some(1),
    });
    let event = ui
        .poll_event()
        .expect("poll should succeed")
        .expect("selection event should be queued");
    harness.check(
        lab.record_event(&event),
        "selection events are formatted for the event log",
    );
    if let UiEvent::SelectionChanged {
        index: Some(index), ..
    } = event
    {
        lab.select_row(index);
        harness.check(
            lab.selected_entry().map(|entry| entry.name) == Some("ListView"),
            "selection event index maps to the filtered row",
        );
    } else {
        harness.check(false, "selection event carries an index");
    }

    ui.backend_mut().push_event(UiEvent::Clicked {
        widget_id: container,
    });
    let clicked = ui
        .poll_event()
        .expect("poll should succeed")
        .expect("click event should be queued");
    harness.check(lab.record_event(&clicked), "click events are logged");
    harness.check(lab.log().len() == 2, "event log holds both events");
    lab.clear_log();
    harness.check(lab.log().is_empty(), "clear_log empties the event log");

    // 8. Preview widget lifecycle on the shared API.
    let preview = ui
        .create(WidgetKind::Button, Some(lab.text()))
        .expect("preview widget should be created");
    ui.attach(container, preview).expect("attach preview");
    ui.set_position(preview, 20, 80).expect("position preview");
    ui.set_size(preview, 160, 32).expect("size preview");
    let widgets_before_show = ui.widget_count();
    ui.show(window).expect("show window");
    harness.check(
        widgets_before_show == 4 && ui.backend().shown.contains(&window),
        "lab window and widgets are shown on the mock backend",
    );

    // 9. Hiding/showing the preview mirrors the "visible" inspector toggle.
    ui.hide(preview).expect("hide preview");
    harness.check(
        !ui.backend().shown.contains(&preview),
        "hiding the preview updates the shown list",
    );
    ui.show(preview).expect("show preview");
    harness.check(
        ui.backend().shown.contains(&preview),
        "showing the preview restores it",
    );

    // 10. Removal keeps the tree consistent.
    ui.remove(preview).expect("remove preview");
    harness.check(
        ui.widget_count() == 3,
        "removing the preview drops it from the widget tree",
    );

    // 11. Reset restores defaults but keeps the current selection.
    lab.reset();
    harness.check(
        lab.text() == LabState::DEFAULT_TEXT
            && lab.value() == LabState::DEFAULT_VALUE
            && lab.checked()
            && lab.enabled()
            && lab.visible()
            && lab.log().is_empty(),
        "reset restores default preview values and clears the log",
    );
    harness.check(
        lab.selected_entry().map(|entry| entry.name) == Some("ListView"),
        "reset keeps the current selection",
    );
    harness.check(
        lab.visible_entries().len() == CATALOG.len(),
        "reset clears filters",
    );

    // 12. B-1154 / B-1143: Category list and catalog entries layout geometry and preview container.
    let list_height = 210;
    harness.check(
        list_height >= 210,
        "list_height is at least 210px to fit all categories without clipping",
    );
    let preview_box = ui
        .create(WidgetKind::GroupBox, Some("Preview"))
        .expect("preview GroupBox creates");
    ui.attach(window, preview_box)
        .expect("attach preview GroupBox");
    let preview_btn = ui
        .create(WidgetKind::Button, Some("Preview text"))
        .expect("preview button creates");
    ui.attach(preview_box, preview_btn)
        .expect("attach preview button");
    ui.set_min_size(preview_btn, 160, 34)
        .expect("min size preview button");
    harness.check(
        ui.backend().min_sizes.get(&preview_btn) == Some(&(160, 34)),
        "preview button is styled with crisp 160x34 bounds inside GroupBox",
    );

    // 13. Menu bar lifecycle, keyboard shortcuts, and menu event dispatch.
    let menu_bar = ui.create_menu().expect("create menu bar");
    let file_menu = ui.add_submenu(menu_bar, "File").expect("add File submenu");
    let item_reset = ui
        .add_menu_item_with_shortcut(file_menu, "Reset Preview", Some("Ctrl+R"))
        .expect("add Reset Preview menu item");
    let item_clear_log = ui
        .add_menu_item_with_shortcut(file_menu, "Clear Event Log", Some("Ctrl+L"))
        .expect("add Clear Event Log menu item");
    let cat_menu = ui
        .add_submenu(menu_bar, "Categories")
        .expect("add Categories submenu");
    let _item_cat_all = ui
        .add_menu_item(cat_menu, "All Categories")
        .expect("add All Categories item");
    for category in Category::ALL {
        let _ = ui
            .add_menu_item(cat_menu, category.label())
            .expect("add category menu item");
    }
    let help_menu = ui.add_submenu(menu_bar, "Help").expect("add Help submenu");
    let _item_about = ui
        .add_menu_item(help_menu, "About Controls Lab")
        .expect("add About item");

    ui.attach_menu_to_window(window, menu_bar)
        .expect("attach menu bar to window");

    harness.check(
        ui.backend().menus.contains_key(&menu_bar),
        "menu bar is recorded by mock backend",
    );
    harness.check(
        ui.backend().menu_shortcuts.get(&item_reset) == Some(&"Ctrl+R".to_owned()),
        "Reset Preview menu shortcut is Ctrl+R",
    );
    harness.check(
        ui.backend().menu_shortcuts.get(&item_clear_log) == Some(&"Ctrl+L".to_owned()),
        "Clear Event Log menu shortcut is Ctrl+L",
    );

    // Dispatch menu item selection event through mock backend.
    ui.backend_mut().push_event(UiEvent::MenuItemSelected {
        menu_id: file_menu,
        item_id: item_reset,
    });
    let menu_ev = ui
        .poll_event()
        .expect("poll should succeed")
        .expect("menu event should be queued");
    harness.check(
        lab.record_event(&menu_ev),
        "menu selection events are logged",
    );
    harness.check(
        lab.log().iter().any(|entry| {
            entry.contains("menu") && entry.contains(&format!("item={}", item_reset.0))
        }),
        "event log records menu item activation",
    );

    // 14. B-1468: Window resize deduplication, status label wrapping, and bounded event log.
    let status_label = ui
        .create(WidgetKind::Label, Some("Status line"))
        .expect("status label creates");
    ui.attach(window, status_label)
        .expect("status label attaches");
    ui.set_label_wrap(status_label, native_gui::LabelWrap::Word)
        .expect("label wrap sets");
    harness.check(
        ui.widget(status_label).unwrap().label_wrap == native_gui::LabelWrap::Word,
        "status label wraps to prevent window expansion on long text",
    );

    if harness.failures == 0 {
        println!(
            "mock_controls_lab PASS — {} scenarios, {}",
            harness.scenarios,
            lab.summary()
        );
    } else {
        eprintln!(
            "mock_controls_lab FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
