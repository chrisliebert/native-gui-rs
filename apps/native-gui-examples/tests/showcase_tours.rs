//! Action-showcase tours (B-1038): every documented action of the showcased
//! apps replays headlessly on Mock, lands in its expected state, and the
//! committed catalog `docs/screenshots/showcase.json` matches the tours.
//!
//! Bless the catalog after editing a tour with
//! `NATIVE_GUI_SHOWCASE_BLESS=1 cargo test -p native-gui-examples --test showcase_tours`.

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/sqlite_explorer.rs"]
#[allow(dead_code)]
mod sqlite_explorer;

#[path = "../examples/common/showcase_sqlite.rs"]
mod showcase_sqlite;

#[path = "../examples/common/csv_editor/mod.rs"]
mod csv_editor;

#[path = "../examples/common/showcase_csv.rs"]
mod showcase_csv;

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use csv_editor::shell::CsvEditorApp;
use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{GuiResult, MenuItemId, Ui, UiEvent, WidgetId, WidgetKind};
use showcase::{Input, Step, Tour};
use sqlite_explorer::SqliteExplorerApp;

type MockUi = Ui<MockBackend>;

/// One showcased app: how to build it fresh and how to deliver an event.
trait Harness: Sized + 'static {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self>;
    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()>;
    fn tour() -> Tour<Self>;
    fn menu_twin(&self, _item: MenuItemId) -> Option<WidgetId> {
        None
    }
    fn assert_step(&self, _ui: &MockUi, _step_id: &str) {}
}

impl Harness for SqliteExplorerApp {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self> {
        let mut app = SqliteExplorerApp::with_sample(showcase_sqlite::create_showcase_database);
        app.build(ui)?;
        Ok(app)
    }
    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()> {
        self.handle_event(ui, event)
    }
    fn tour() -> Tour<Self> {
        showcase_sqlite::tour()
    }
    fn assert_step(&self, ui: &MockUi, step_id: &str) {
        let ids = self.widget_ids().expect("sqlite widget ids");
        let query_text = text_of(ui, ids.query_input);
        let status_text = text_of(ui, ids.status_label);
        let page_text = text_of(ui, ids.lbl_page_info);
        let selected_table_idx = ui.widget(ids.table_list).and_then(|spec| spec.selected_index);

        match step_id {
            "overview" => {
                assert_eq!(
                    query_text,
                    "SELECT orders.id, users.username, orders.total_amount, orders.status FROM orders JOIN users ON orders.user_id = users.id;",
                );
                assert_eq!(page_text, "Page 1 of 4 (40 rows)");
            }
            "browse-table" => {
                assert_eq!(self.selected_table.as_deref(), Some("products"));
                assert_eq!(selected_table_idx, Some(2));
                assert_eq!(query_text, "SELECT * FROM products;");
                assert_eq!(page_text, "Page 1 of 2 (16 rows)");
            }
            "open-sample" => {
                assert_eq!(self.selected_table.as_deref(), Some("users"));
                assert_eq!(selected_table_idx, Some(0), "open-sample must reset table selection to 0");
                assert_eq!(query_text, "SELECT * FROM users;");
                assert!(status_text.contains("Opened sample database"));
            }
            "refresh" => {
                assert_eq!(self.selected_table.as_deref(), Some("orders"));
                assert_eq!(selected_table_idx, Some(3));
                assert_eq!(query_text, "SELECT * FROM orders;");
                assert!(status_text.contains("40 rows returned"));
            }
            "export-csv" => {
                assert!(status_text.contains("Exported 16 rows to"));
                assert!(!status_text.contains("returned in"), "export-csv must not retain query timing status");
            }
            "schema-details" => {
                let schema_text = text_of(ui, ids.schema_info);
                assert!(schema_text.contains("Table: order_items"));
                assert!(status_text.contains("Viewing schema details for table 'order_items' in schema pane"));
                assert_eq!(text_of(ui, ids.btn_mode_details), "● Schema Details");
                assert_eq!(text_of(ui, ids.btn_mode_diagram), "ER Diagram");
            }
            "er-diagram" => {
                // The diagram is a canvas scene, not text in the schema pane.
                assert!(!ui.is_visible(ids.schema_info));
                assert!(ui.is_visible(ids.er_canvas));
                let scene = ui
                    .widget(ids.er_canvas)
                    .and_then(|spec| spec.canvas_scene.clone())
                    .expect("ER canvas carries a scene");
                let texts: Vec<&str> = scene
                    .primitives
                    .iter()
                    .filter_map(|p| match p {
                        native_gui::CanvasPrimitive::Text { text, .. } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                for name in [
                    "users",
                    "categories",
                    "products",
                    "orders",
                    "order_items",
                    "[tricky identifiers & logs]",
                    "category_id",
                    "user_id",
                    "order_id",
                    "product_id",
                ] {
                    assert!(texts.contains(&name), "ER canvas shows {name}");
                }
                let lines = scene
                    .primitives
                    .iter()
                    .filter(|p| matches!(p, native_gui::CanvasPrimitive::Line { .. }))
                    .count();
                assert!(lines >= 4, "every foreign key draws a connector");
                assert!(status_text.contains("(6 tables, 4 relations)"));
                assert!(status_text.contains("Viewing whole-database ER diagram in schema pane"));
                assert_eq!(text_of(ui, ids.btn_mode_details), "Schema Details");
                assert_eq!(text_of(ui, ids.btn_mode_diagram), "● ER Diagram");
            }
            "select-all" => {
                assert_eq!(self.selected_table.as_deref(), Some("orders"));
                assert_eq!(query_text, "SELECT * FROM orders;");
            }
            "pragma-info" => {
                assert_eq!(self.selected_table.as_deref(), Some("products"));
                assert_eq!(selected_table_idx, Some(2));
                assert_eq!(query_text, "PRAGMA table_info(products);");
                assert!(status_text.contains("6 rows returned"));
            }
            "run-query" => {
                assert_eq!(query_text, showcase_sqlite::CUSTOM_QUERY);
                assert!(status_text.contains("8 rows returned"));
            }
            "clear-query" => {
                assert!(query_text.is_empty(), "clear-query must empty the query input");
            }
            "cancel-query" => {
                assert!(status_text.contains("cancelled"));
                assert!(!status_text.contains("returned in"), "cancel-query must not retain query timing status");
            }
            "sample-join" => {
                assert!(query_text.contains("orders.user_id = users.id"));
                assert!(status_text.contains("40 rows returned"));
            }
            "sample-tricky" => {
                assert!(query_text.contains("[tricky identifiers & logs]"));
                assert!(status_text.contains("4 rows returned"));
                assert_eq!(page_text, "Page 1 of 1 (4 rows)");
            }
            "next-page" => {
                assert_eq!(self.selected_table.as_deref(), Some("order_items"));
                assert_eq!(selected_table_idx, Some(4));
                assert!(page_text.starts_with("Page 2 of 8"));
                assert!(!status_text.contains("cancelled"), "next-page must not retain cancelled status");
            }
            "last-page" => {
                assert_eq!(self.selected_table.as_deref(), Some("order_items"));
                assert_eq!(selected_table_idx, Some(4));
                assert!(page_text.starts_with("Page 8 of 8"));
                assert!(!status_text.contains("cancelled"), "last-page must not retain cancelled status");
            }
            "previous-page" => {
                assert_eq!(self.selected_table.as_deref(), Some("order_items"));
                assert_eq!(selected_table_idx, Some(4));
                assert!(page_text.starts_with("Page 7 of 8"));
                assert!(!status_text.contains("cancelled"), "previous-page must not retain cancelled status");
            }
            "first-page" => {
                assert_eq!(self.selected_table.as_deref(), Some("order_items"));
                assert_eq!(selected_table_idx, Some(4));
                assert!(page_text.starts_with("Page 1 of 8"));
            }
            "page-size" => {
                assert_eq!(self.selected_table.as_deref(), Some("users"));
                assert_eq!(selected_table_idx, Some(0));
                assert_eq!(page_text, "Page 1 of 1 (24 rows)");
            }
            "sort-column" => {
                assert_eq!(self.selected_table.as_deref(), Some("products"));
                let spec = ui.widget(ids.results_grid).expect("grid exists");
                let grid_rows = &spec.data_grid_rows;
                assert!(grid_rows[0][4].contains('▲') || grid_rows[0][4].contains('▼'), "price header must have sort indicator");
            }
            "about" => {
                assert!(status_text.contains("SQLite Explorer —"));
                assert!(!status_text.contains("returned in"), "about must not retain query timing status");
            }
            _ => {}
        }
    }
}

impl Harness for CsvEditorApp {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self> {
        let mut app = CsvEditorApp::new();
        App::<MockBackend>::build(&mut app, ui)?;
        Ok(app)
    }
    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()> {
        App::<MockBackend>::update(self, ui, event).map(|_| ())
    }
    fn tour() -> Tour<Self> {
        showcase_csv::tour()
    }
    fn menu_twin(&self, item: MenuItemId) -> Option<WidgetId> {
        match self.menu_event(item) {
            Some(UiEvent::Clicked { widget_id }) => Some(widget_id),
            _ => None,
        }
    }
    fn assert_step(&self, ui: &MockUi, step_id: &str) {
        let ids = self.widget_ids().expect("csv widget ids");
        let status_text = text_of(ui, ids.status);
        let filter_text = text_of(ui, ids.filter_input);
        let inspector_text = text_of(ui, ids.inspector);

        match step_id {
            "open-preview" => {
                assert!(status_text.contains("Preview: "));
            }
            "confirm-import" => {
                assert!(status_text.contains("Indexed"));
                assert_eq!(self.page_start(), 0);
            }
            "next-page" => {
                assert!(status_text.contains("Indexed"));
                assert!(self.page_start() > 0, "next-page must advance beyond page 0");
            }
            "previous-page" => {
                assert!(status_text.contains("Indexed"));
                assert_eq!(self.page_start(), 0, "previous-page must return to page 0");
            }
            "select-cell" => {
                assert!(status_text.contains("column 2 selected"));
                assert!(!inspector_text.is_empty(), "select-cell must load value into inspector");
            }
            "filter" => {
                assert_eq!(filter_text, "Germany", "filter input must be 'Germany', not 'uu'");
                assert!(status_text.contains("Filter 'Germany': 13 matching record(s)"));
            }
            "reset-view" => {
                assert!(filter_text.is_empty(), "reset-view must clear filter field");
                assert!(status_text.contains("Reset view"));
            }
            "sort" => {
                assert!(status_text.contains("Sorted 120 records by column 5"));
            }
            "validate" => {
                assert!(status_text.contains("4 data check issue(s) on column 6"));
            }
            "apply-cell" => {
                assert!(status_text.contains("Updated record"));
            }
            "undo" => {
                assert!(status_text.contains("Undid 1 cell changes"));
            }
            "redo" => {
                assert!(status_text.contains("Redid 1 cell changes"));
            }
            "copy" => {
                assert!(status_text.contains("Copied"));
            }
            "paste" => {
                assert!(status_text.contains("Pasted 1 cells"));
            }
            "export" => {
                assert!(status_text.contains("Exported 13 visible record(s)"));
            }
            _ => {}
        }
    }
}

struct Run<A> {
    ui: MockUi,
    app: A,
    events: Vec<UiEvent>,
}

fn run_step<A: Harness>(step: &Step<A>) -> Run<A> {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = A::fresh(&mut ui).expect("fresh build");
    let events = showcase::replay(&mut app, &mut ui, step, A::dispatch)
        .unwrap_or_else(|error| panic!("step '{}' failed to replay: {error}", step.id));
    Run { ui, app, events }
}

fn text_of(ui: &MockUi, id: WidgetId) -> String {
    ui.widget(id)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
}

fn check_expectations<A: Harness>() {
    let tour = A::tour();
    let mut seen = BTreeSet::new();
    assert!(!tour.steps.is_empty(), "{}: empty tour", tour.app);
    for step in &tour.steps {
        assert!(
            seen.insert(step.id),
            "{}: duplicate step id '{}'",
            tour.app,
            step.id
        );
        assert!(
            step.id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{}: step id '{}' must be kebab-case (it names a PNG)",
            tour.app,
            step.id
        );
        let run = run_step(step);
        // Only the starting-state step may dispatch nothing.
        assert!(
            !run.events.is_empty() || step.id == "overview",
            "{}/{}: dispatched nothing",
            tour.app,
            step.id
        );
        if let Some(expect) = &step.expect {
            let widget = (expect.widget)(&run.app).expect("expect widget exists");
            let text = text_of(&run.ui, widget);
            assert!(
                text.contains(expect.contains),
                "{}/{}: expected '{}' in {:?}",
                tour.app,
                step.id,
                expect.contains,
                text
            );
        }
        run.app.assert_step(&run.ui, step.id);
    }
}

/// Every menu item and every Button / FileChooserDialog must be exercised by
/// some step, be a toolbar twin, or carry a written exclusion.
fn check_coverage<A: Harness>() {
    let tour = A::tour();
    let mut menus = HashSet::<MenuItemId>::new();
    let mut clicks = HashSet::<WidgetId>::new();
    for step in &tour.steps {
        for event in run_step(step).events {
            match event {
                UiEvent::MenuItemSelected { item_id, .. } => {
                    menus.insert(item_id);
                }
                UiEvent::Clicked { widget_id } | UiEvent::SelectionChanged { widget_id, .. } => {
                    clicks.insert(widget_id);
                }
                _ => {}
            }
        }
    }

    let mut ui = Ui::new(MockBackend::default());
    let app = A::fresh(&mut ui).expect("fresh build");
    let excluded = |label: &str| tour.exclusions.iter().any(|e| e.label == label);
    let twin = |label: &str| tour.twins.iter().any(|(button, _)| *button == label);
    let slots: HashSet<MenuItemId> = ui.backend().menu_submenu_slots.values().copied().collect();

    let mut missing = Vec::new();
    for (item, label) in &ui.backend().menu_item_text {
        let covered_twin = app.menu_twin(*item).is_some_and(|id| clicks.contains(&id));
        if !slots.contains(item) && !menus.contains(item) && !covered_twin && !excluded(label) {
            missing.push(format!("menu item '{label}'"));
        }
    }
    for spec in ui.e2e_widget_specs() {
        if !matches!(
            spec.kind,
            WidgetKind::Button | WidgetKind::FileChooserDialog
        ) {
            continue;
        }
        let label = spec.text.clone().unwrap_or_default();
        if !clicks.contains(&spec.id) && !twin(&label) && !excluded(&label) {
            missing.push(format!("{:?} '{label}'", spec.kind));
        }
    }
    missing.sort();
    assert!(
        missing.is_empty(),
        "{}: actions with no showcase step, twin, or exclusion: {missing:#?}",
        tour.app
    );
}

/// Replaces `{:.2?}` durations (`1.23ms`, `45.00µs`) so timing noise does
/// not make two equivalent runs differ.
fn normalize(text: &str) -> String {
    text.split(' ')
        .map(|token| {
            let timed = token.starts_with(|c: char| c.is_ascii_digit())
                && token.contains('.')
                && ["ns", "µs", "ms", "s"]
                    .iter()
                    .any(|unit| token.ends_with(unit));
            if timed {
                "<t>"
            } else {
                token
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn visible_state(ui: &MockUi) -> Vec<String> {
    let mut specs: Vec<_> = ui.e2e_widget_specs().collect();
    specs.sort_by_key(|spec| spec.id.0);
    specs
        .into_iter()
        .map(|spec| {
            format!(
                "{:?} {:?} {:?} {:?} {:?}",
                spec.id,
                spec.text.as_deref().map(normalize),
                spec.data_grid_rows,
                spec.list_rows,
                spec.data_list_items
            )
        })
        .collect()
}

/// A toolbar twin must leave the app in the same visible state as the menu.
fn check_twins<A: Harness>() {
    let tour = A::tour();
    for (label, step_id) in &tour.twins {
        let step = tour.step(step_id).unwrap_or_else(|| {
            panic!(
                "{}: twin '{label}' names unknown step '{step_id}'",
                tour.app
            )
        });
        let via_menu = run_step(step);

        let mut ui = Ui::new(MockBackend::default());
        let mut app = A::fresh(&mut ui).expect("fresh build");
        let button = ui
            .e2e_widget_specs()
            .find(|spec| spec.kind == WidgetKind::Button && spec.text.as_deref() == Some(*label))
            .map(|spec| spec.id)
            .unwrap_or_else(|| panic!("{}: no button labelled '{label}'", tour.app));
        let mut inputs = (step.script)(&app);
        let last = inputs
            .iter()
            .rposition(|input| matches!(input, Input::Menu(..)))
            .unwrap_or_else(|| panic!("{}/{step_id}: twin step has no menu pick", tour.app));
        inputs[last] = Input::Click(button);
        showcase::replay_inputs(&mut app, &mut ui, inputs, A::dispatch).expect("twin replay");
        assert_eq!(
            visible_state(&ui),
            visible_state(&via_menu.ui),
            "{}: button '{label}' diverges from menu step '{step_id}'",
            tour.app
        );
    }
}

#[test]
fn sqlite_explorer_tour_replays_with_expected_results() {
    check_expectations::<SqliteExplorerApp>();
}

#[test]
fn sqlite_explorer_tour_covers_every_action() {
    check_coverage::<SqliteExplorerApp>();
}

#[test]
fn sqlite_explorer_toolbar_twins_match_menu_steps() {
    check_twins::<SqliteExplorerApp>();
}

#[test]
fn csv_workbench_tour_replays_with_expected_results() {
    check_expectations::<CsvEditorApp>();
}

#[test]
fn csv_workbench_tour_covers_every_action() {
    check_coverage::<CsvEditorApp>();
}

#[test]
fn csv_workbench_menu_twins_match_button_steps() {
    for step in &showcase_csv::tour().steps {
        let via_buttons = run_step(step);
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::fresh(&mut ui).expect("fresh build");
        let inputs = (step.script)(&app)
            .into_iter()
            .map(|input| match input {
                Input::Click(widget_id) => {
                    let (menu, item) = ui
                        .backend()
                        .menus
                        .iter()
                        .flat_map(|(menu, items)| items.iter().map(move |item| (*menu, *item)))
                        .find(|(_, item)| {
                            matches!(
                                app.menu_event(*item),
                                Some(UiEvent::Clicked { widget_id: target }) if target == widget_id
                            )
                        })
                        .expect("every CSV command button has a menu twin");
                    Input::Menu(menu, item)
                }
                other => other,
            })
            .collect();
        showcase::replay_inputs(&mut app, &mut ui, inputs, CsvEditorApp::dispatch)
            .expect("menu replay");
        assert_eq!(
            visible_state(&ui),
            visible_state(&via_buttons.ui),
            "CSV menu commands diverge in step '{}'",
            step.id
        );
    }
}

#[test]
fn showcase_sample_data_is_rich() {
    let db = showcase_sqlite::create_showcase_database();
    let total: usize = db.tables.values().map(|table| table.rows.len()).sum();
    assert!(
        db.tables.len() >= 5,
        "showcase DB needs several related tables"
    );
    assert!(total >= 150, "showcase DB has only {total} rows");
    // The paging step descriptions quote this count.
    assert_eq!(db.tables["order_items"].rows.len(), 79);

    let csv = std::fs::read_to_string(showcase_csv::sample_csv_path()).expect("sample csv");
    assert!(
        csv.lines().count() > 100,
        "sample CSV should span several grid pages"
    );
}

fn catalog_json() -> String {
    fn app_entry<A: Harness>() -> serde_json::Value {
        let tour = A::tour();
        serde_json::json!({
            "app": tour.app,
            "title": tour.title,
            "sample_data": tour.sample_data,
            "steps": tour.steps.iter().map(|step| serde_json::json!({
                "id": step.id,
                "title": step.title,
                "trigger": step.trigger,
                "description": step.description,
            })).collect::<Vec<_>>(),
        })
    }
    let catalog = serde_json::json!({
        "schema": 1,
        "generated_by": "apps/native-gui-examples/tests/showcase_tours.rs",
        "screenshot_path": "docs/screenshots/<platform>/showcase/<app>/<step>.png",
        "apps": [app_entry::<SqliteExplorerApp>(), app_entry::<CsvEditorApp>()],
    });
    serde_json::to_string_pretty(&catalog).expect("serialize") + "\n"
}

#[test]
fn showcase_catalog_matches_tours() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/screenshots/showcase.json");
    let expected = catalog_json();
    if std::env::var_os("NATIVE_GUI_SHOWCASE_BLESS").is_some() {
        std::fs::write(&path, &expected).expect("write catalog");
        return;
    }
    let actual = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        actual.replace("\r\n", "\n") == expected.replace("\r\n", "\n"),
        "docs/screenshots/showcase.json is stale; re-run with NATIVE_GUI_SHOWCASE_BLESS=1"
    );
}
