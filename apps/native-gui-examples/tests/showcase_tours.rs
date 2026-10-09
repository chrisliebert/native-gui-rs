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
