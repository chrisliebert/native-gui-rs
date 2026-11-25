//! The shared Web/TUI SQLite scene pictures the desktop showcase database.
//!
//! The r6b book review found the TUI SQLite capture showing a four-table
//! "eCommerce Sample DB" while the Windows, macOS and Linux captures show the
//! six-table Northwind Outfitters showcase database. The shared scene cannot
//! link the example crate, so it carries the first-launch view as literals;
//! this test holds those literals to `create_showcase_database`.

#[path = "../examples/common/sqlite_explorer.rs"]
#[allow(dead_code)]
mod sqlite_explorer;

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_sqlite.rs"]
#[allow(dead_code)]
mod showcase_sqlite;

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};

/// Rows per result page on first launch (the desktop page size).
const PAGE_SIZE: usize = 10;

#[test]
fn shared_sqlite_scene_matches_the_desktop_showcase_database() {
    let db = showcase_sqlite::create_showcase_database();
    let users = db.get_table("users").expect("users table");

    let mut ui = Ui::new(MockBackend::default());
    native_gui_showcase::build_scene(&mut ui, "gui_sqlite_explorer").expect("scene");
    let specs: Vec<_> = ui.backend().created.values().cloned().collect();
    let texts: Vec<String> = specs.iter().filter_map(|spec| spec.text.clone()).collect();

    let header = format!(
        "DB: '{}' ({} tables, {} total rows)",
        db.name,
        db.table_order.len(),
        db.total_row_count()
    );
    assert!(
        texts.contains(&header),
        "header `{header}` missing from {texts:#?}"
    );

    let table_list = specs
        .iter()
        .find(|spec| spec.kind == WidgetKind::ListView)
        .expect("table list");
    assert_eq!(table_list.data_list_items, db.table_order);

    let schema = db.table_schema_summary("users");
    assert!(
        texts.iter().any(|text| text == schema.trim_end()),
        "schema summary `{schema}` missing"
    );

    let pages = users.rows.len().div_ceil(PAGE_SIZE);
    let page = format!("Page 1 of {pages} ({} rows)", users.rows.len());
    assert!(texts.contains(&page), "page label `{page}` missing");

    let grid = specs
        .iter()
        .find(|spec| spec.kind == WidgetKind::DataGrid)
        .expect("result grid");
    let mut expected: Vec<Vec<String>> = vec![users
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect()];
    expected.extend(users.rows.iter().take(PAGE_SIZE).map(|row| {
        row.iter()
            .map(sqlite_explorer::SqlValue::display_string)
            .collect()
    }));
    assert_eq!(grid.data_grid_rows.as_ref(), &expected);
}

/// The shared Example Browser scene's "N examples" header uses the catalog
/// size; the desktop browser counts the manifest minus itself.
#[test]
fn shared_catalog_size_matches_the_screenshot_manifest() {
    let manifest = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/screenshots/manifest.json"
    ))
    .expect("manifest");
    let json: serde_json::Value = serde_json::from_str(&manifest).expect("manifest json");
    let entries = json["entries"].as_array().expect("entries").len();
    assert_eq!(native_gui_showcase::CATALOG_EXAMPLES, entries);
}

#[test]
fn shared_sqlite_er_scene_parity_matches_desktop_database() {
    let db = showcase_sqlite::create_showcase_database();
    let desktop_scene = db.generate_schema_diagram_scene(None);
    assert_eq!(desktop_scene.logical_width, 457.0);
    assert_eq!(desktop_scene.logical_height, 590.0);

    let mut ui = Ui::new(MockBackend::default());
    native_gui_showcase::build_scene(&mut ui, "gui_sqlite_explorer/er-diagram")
        .expect("build er-diagram scene");

    let specs: Vec<_> = ui.backend().created.values().cloned().collect();
    let texts: Vec<String> = specs.iter().filter_map(|spec| spec.text.clone()).collect();

    assert!(texts.contains(&"● ER Diagram".to_string()));
    assert!(texts.contains(
        &"Viewing whole-database ER diagram in schema pane (6 tables, 4 relations)".to_string()
    ));

    let canvas = specs
        .iter()
        .find(|spec| spec.kind == WidgetKind::Canvas)
        .expect("ER canvas must be present");

    let scene = canvas
        .canvas_scene
        .as_ref()
        .expect("canvas scene must be populated");
    assert_eq!(scene.logical_width, desktop_scene.logical_width);
    assert_eq!(scene.logical_height, desktop_scene.logical_height);
    assert_eq!(scene.primitives.len(), desktop_scene.primitives.len());

    for table in &db.table_order {
        let has_table = scene.primitives.iter().any(|p| match p {
            native_gui::CanvasPrimitive::Text { text, .. } => text == table,
            _ => false,
        });
        assert!(has_table, "ER scene must contain table card `{table}`");
    }

    let fks = db.total_foreign_keys();
    assert_eq!(fks, 4);
    let line_count = scene
        .primitives
        .iter()
        .filter(|p| matches!(p, native_gui::CanvasPrimitive::Line { .. }))
        .count();
    assert!(
        line_count >= fks * 7,
        "expected >= 28 line segments for 4 relationships, found {line_count}"
    );
}
