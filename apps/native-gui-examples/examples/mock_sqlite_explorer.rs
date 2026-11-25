//! Headless walkthrough and verification for SQLite Explorer (B-711).
//!
//! Tests:
//! - Table schema loading (columns, data types, nullability, PKs, FKs, PRAGMAs)
//! - SQL query execution (projections, tricky identifiers, Unicode, NULL/BLOB, WHERE, ORDER BY, LIMIT/OFFSET)
//! - Joins across tables using foreign keys
//! - Strict read-only mutation refusal (INSERT, UPDATE, DELETE, DROP, ALTER) with verified unchanged database bytes
//! - Tabular result grid with responsive pagination and column sorting
//! - Bounded query execution with result caps and cancellation token interruption
//! - Whole-database ER diagram drawn on a canvas, plus Mermaid text
//! - Headless UI walkthrough exercising `SqliteExplorerApp` with `MockBackend`

#[path = "common/sqlite_explorer.rs"]
mod sqlite_explorer;

use native_gui::backend::mock::MockBackend;
use native_gui::{CanvasPrimitive, GuiResult, IconRole, Ui, UiEvent};
use sqlite_explorer::{
    create_sample_database, create_sqlite3_fixture_file, execute_query, split_statements,
    PaginationState, SchemaViewMode, SqlError, SqlValue, SqliteExplorerApp,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static FIXTURE_COUNTER: AtomicU64 = AtomicU64::new(1);

fn temp_fixture_path() -> PathBuf {
    let id = FIXTURE_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "native-gui-sqlite-fixture-{}-{id}.db",
        std::process::id()
    ))
}

fn test_schema_loading() {
    let db = create_sample_database();

    // Check table list
    assert_eq!(
        db.table_names(),
        &[
            "users".to_string(),
            "products".to_string(),
            "orders".to_string(),
            "order_items".to_string(),
            "[tricky identifiers & logs]".to_string()
        ]
    );

    // Check users table schema
    let users = db.get_table("users").expect("users table exists");
    assert_eq!(users.columns.len(), 6);
    assert!(users.columns[0].is_pk);
    assert!(users.columns[0].not_null);
    assert_eq!(users.columns[0].name, "id");
    assert_eq!(users.columns[0].data_type, "INTEGER");

    assert!(!users.columns[1].is_pk);
    assert!(users.columns[1].not_null);
    assert_eq!(users.columns[1].name, "username");

    // Check orders foreign key
    let orders = db.get_table("orders").expect("orders table exists");
    assert_eq!(orders.foreign_keys.len(), 1);
    assert_eq!(orders.foreign_keys[0].from_col, "user_id");
    assert_eq!(orders.foreign_keys[0].to_table, "users");
    assert_eq!(orders.foreign_keys[0].to_col, "id");

    // Test PRAGMA table_info
    let pragma_info = execute_query(&db, "PRAGMA table_info(users);", None, None)
        .expect("PRAGMA table_info succeeds");
    assert_eq!(
        pragma_info.columns,
        vec!["cid", "name", "type", "notnull", "dflt_value", "pk"]
    );
    assert_eq!(pragma_info.rows.len(), 6);
    assert_eq!(pragma_info.rows[0][1], SqlValue::Text("id".into()));
    assert_eq!(pragma_info.rows[0][5], SqlValue::Integer(1)); // pk = 1

    // Test PRAGMA foreign_key_list
    let pragma_fk = execute_query(&db, "PRAGMA foreign_key_list(orders);", None, None)
        .expect("PRAGMA foreign_key_list succeeds");
    assert_eq!(pragma_fk.rows.len(), 1);
    assert_eq!(pragma_fk.rows[0][2], SqlValue::Text("users".into()));
    assert_eq!(pragma_fk.rows[0][3], SqlValue::Text("user_id".into()));

    // Test PRAGMA database_list
    let pragma_db = execute_query(&db, "PRAGMA database_list;", None, None)
        .expect("PRAGMA database_list succeeds");
    assert_eq!(pragma_db.rows.len(), 1);
    assert_eq!(
        pragma_db.rows[0][1],
        SqlValue::Text("eCommerce Sample DB".into())
    );
}

fn test_sql_query_execution() {
    let db = create_sample_database();

    // 1. Basic SELECT *
    let res = execute_query(&db, "SELECT * FROM users;", None, None).expect("SELECT * succeeds");
    assert_eq!(res.columns.len(), 6);
    assert_eq!(res.rows.len(), 5);

    // 2. Column projection & count(*)
    let res = execute_query(&db, "SELECT id, username, email FROM users;", None, None)
        .expect("projection succeeds");
    assert_eq!(res.columns, vec!["id", "username", "email"]);
    assert_eq!(res.rows.len(), 5);

    let res_count =
        execute_query(&db, "SELECT count(*) FROM users;", None, None).expect("count(*) succeeds");
    assert_eq!(res_count.rows[0][0], SqlValue::Integer(5));
    assert_eq!(res_count.total_matched_rows, 1);

    // 3. Tricky identifiers (quotes, brackets, backticks, spaces, symbols)
    let res_tricky = execute_query(
        &db,
        "SELECT id, [order tag], \"log message\", `price (€)` FROM [tricky identifiers & logs];",
        None,
        None,
    )
    .expect("tricky identifiers query succeeds");
    assert_eq!(
        res_tricky.columns,
        vec!["id", "[order tag]", "\"log message\"", "`price (€)`"]
    );
    assert_eq!(res_tricky.rows.len(), 2);
    assert_eq!(
        res_tricky.rows[0][1],
        SqlValue::Text("priority-express".into())
    );
    assert_eq!(res_tricky.rows[1][3], SqlValue::Real(5.0));

    // 4. Unicode, Emoji, Accents, NULL, and BLOB
    let res_users = execute_query(
        &db,
        "SELECT username, email, avatar FROM users;",
        None,
        None,
    )
    .expect("user query succeeds");
    // Row 2: Tanaka (Japanese Unicode)
    assert_eq!(
        res_users.rows[2][0],
        SqlValue::Text("田中太郎 (Tanaka)".into())
    );
    // Row 3: Marie Curie (Emoji) and NULL email
    assert_eq!(
        res_users.rows[3][0],
        SqlValue::Text("Marie Curie ⚛️".into())
    );
    assert_eq!(res_users.rows[3][1], SqlValue::Null);
    assert_eq!(res_users.rows[3][1].display_string(), "NULL");
    // Row 4: José García (Accented) and BLOB avatar
    assert_eq!(res_users.rows[4][0], SqlValue::Text("José García".into()));
    assert_eq!(
        res_users.rows[4][2],
        SqlValue::Blob(vec![0xDE, 0xAD, 0xBE, 0xEF])
    );
    assert_eq!(res_users.rows[4][2].display_string(), "X'DEADBEEF'");

    // 5. WHERE filtering (operators =, !=, >, <, LIKE, IS NULL, IS NOT NULL, AND, OR)
    let res_filter = execute_query(
        &db,
        "SELECT name, price FROM products WHERE price > 100.0;",
        None,
        None,
    )
    .expect("price filter query succeeds");
    assert_eq!(res_filter.rows.len(), 3); // 129.99, 449.00, 299.95

    let res_like = execute_query(
        &db,
        "SELECT name FROM products WHERE name LIKE '%Keyboard%';",
        None,
        None,
    )
    .expect("LIKE query succeeds");
    assert_eq!(res_like.rows.len(), 1);
    assert_eq!(
        res_like.rows[0][0],
        SqlValue::Text("Mechanical Keyboard".into())
    );

    let res_null = execute_query(
        &db,
        "SELECT username FROM users WHERE email IS NULL;",
        None,
        None,
    )
    .expect("IS NULL query succeeds");
    assert_eq!(res_null.rows.len(), 1);
    assert_eq!(res_null.rows[0][0], SqlValue::Text("Marie Curie ⚛️".into()));

    let res_not_null = execute_query(
        &db,
        "SELECT username FROM users WHERE email IS NOT NULL;",
        None,
        None,
    )
    .expect("IS NOT NULL query succeeds");
    assert_eq!(res_not_null.rows.len(), 4);

    let res_compound = execute_query(
        &db,
        "SELECT name FROM products WHERE price < 50.0 AND stock_qty > 50;",
        None,
        None,
    )
    .expect("compound filter query succeeds");
    assert_eq!(res_compound.rows.len(), 3); // USB-C Cable, Desk Pad, Laptop Stand

    // 6. ORDER BY and LIMIT / OFFSET
    let res_order = execute_query(
        &db,
        "SELECT name, price FROM products ORDER BY price DESC LIMIT 3;",
        None,
        None,
    )
    .expect("ORDER BY query succeeds");
    assert_eq!(res_order.rows.len(), 3);
    assert_eq!(
        res_order.rows[0][0],
        SqlValue::Text("4K Ultra Monitor".into())
    );
    assert_eq!(res_order.rows[0][1], SqlValue::Real(449.00));

    let res_offset = execute_query(
        &db,
        "SELECT name, price FROM products ORDER BY price DESC LIMIT 2 OFFSET 1;",
        None,
        None,
    )
    .expect("OFFSET query succeeds");
    assert_eq!(res_offset.rows.len(), 2);
    assert_eq!(
        res_offset.rows[0][0],
        SqlValue::Text("Noise Cancelling Headphones".into())
    );

    // 7. Errors: table not found and column not found
    let err_table = execute_query(&db, "SELECT * FROM missing_table;", None, None);
    assert!(matches!(err_table, Err(SqlError::TableNotFound(_))));

    let err_col = execute_query(&db, "SELECT non_existent_col FROM users;", None, None);
    assert!(matches!(err_col, Err(SqlError::ColumnNotFound(_))));
}

fn test_joins() {
    let db = create_sample_database();

    let res = execute_query(
        &db,
        "SELECT orders.id, users.username, orders.total_amount, orders.status FROM orders JOIN users ON orders.user_id = users.id;",
        None,
        None,
    )
    .expect("JOIN query succeeds");

    assert_eq!(
        res.columns,
        vec!["id", "username", "total_amount", "status"]
    );
    assert_eq!(res.rows.len(), 8);

    // Check specific joined rows
    // Order 101 belongs to user 1 ("alice_wonderland")
    assert_eq!(res.rows[0][0], SqlValue::Integer(101));
    assert_eq!(res.rows[0][1], SqlValue::Text("alice_wonderland".into()));
    assert_eq!(res.rows[0][3], SqlValue::Text("Completed".into()));

    // Order 103 belongs to user 2 ("bob_builder")
    assert_eq!(res.rows[2][0], SqlValue::Integer(103));
    assert_eq!(res.rows[2][1], SqlValue::Text("bob_builder".into()));
    assert_eq!(res.rows[2][3], SqlValue::Text("Processing".into()));
}

fn test_read_only_mutation_refusal_and_unchanged_bytes() {
    let fixture_path = temp_fixture_path();
    let initial_bytes =
        create_sqlite3_fixture_file(&fixture_path).expect("create sqlite fixture file");

    let mut db = create_sample_database();
    db.file_path = Some(fixture_path.clone());
    db.file_bytes = Some(initial_bytes.clone());

    let mutation_statements = [
        "INSERT INTO users (username) VALUES ('malicious_actor');",
        "UPDATE users SET role = 'superuser' WHERE id = 1;",
        "DELETE FROM users WHERE id = 2;",
        "DROP TABLE users;",
        "ALTER TABLE users ADD COLUMN injected_col TEXT;",
        "CREATE TABLE backdoor (id INTEGER PRIMARY KEY);",
        "REPLACE INTO users (id, username) VALUES (1, 'replaced');",
        "TRUNCATE TABLE users;",
        "VACUUM;",
        "ATTACH DATABASE 'evil.db' AS evil;",
        "DETACH DATABASE evil;",
    ];

    for stmt in mutation_statements {
        let result = execute_query(&db, stmt, None, None);
        match result {
            Err(SqlError::ReadOnlyViolation(msg)) => {
                assert!(
                    msg.contains("forbidden in read-only mode"),
                    "expected read-only violation error message, got: {msg}"
                );
            }
            other => panic!(
                "Statement '{stmt}' should be refused with ReadOnlyViolation, got: {other:?}"
            ),
        }
    }

    // Verify on disk: database file bytes are 100% unchanged!
    let bytes_after = fs::read(&fixture_path).expect("read fixture file");
    assert_eq!(
        bytes_after, initial_bytes,
        "database file on disk must remain strictly identical (0 bytes altered)"
    );
    assert!(
        db.verify_file_unchanged(),
        "database verify_file_unchanged() must report true"
    );

    // Clean up temp fixture
    let _ = fs::remove_file(&fixture_path);
}

fn test_pagination_and_sorting() {
    let db = create_sample_database();
    let qr = execute_query(&db, "SELECT * FROM order_items;", None, None)
        .expect("order_items query succeeds");
    assert_eq!(qr.rows.len(), 25);

    let mut pag = PaginationState::new(10);
    assert_eq!(pag.total_pages(25), 3);
    assert_eq!(pag.page, 0);

    // Page 0: 10 items
    let rows_p0 = pag.format_grid_rows(&qr);
    assert_eq!(rows_p0.len(), 11); // 1 header + 10 data rows
    assert_eq!(rows_p0[1][0], "1");
    assert_eq!(rows_p0[10][0], "10");

    // Page 1: 10 items
    pag.next_page(25);
    assert_eq!(pag.page, 1);
    let rows_p1 = pag.format_grid_rows(&qr);
    assert_eq!(rows_p1.len(), 11);
    assert_eq!(rows_p1[1][0], "11");
    assert_eq!(rows_p1[10][0], "20");

    // Page 2: 5 items
    pag.next_page(25);
    assert_eq!(pag.page, 2);
    let rows_p2 = pag.format_grid_rows(&qr);
    assert_eq!(rows_p2.len(), 6); // 1 header + 5 data rows
    assert_eq!(rows_p2[1][0], "21");
    assert_eq!(rows_p2[5][0], "25");

    // Last page clamp
    pag.next_page(25);
    assert_eq!(pag.page, 2);

    // Prev page
    pag.prev_page();
    assert_eq!(pag.page, 1);

    // First page
    pag.first_page();
    assert_eq!(pag.page, 0);

    // Last page
    pag.last_page(25);
    assert_eq!(pag.page, 2);

    // Cycle page size
    pag.cycle_page_size();
    assert_eq!(pag.page_size, 25);
    assert_eq!(pag.page, 0);
    let rows_all = pag.format_grid_rows(&qr);
    assert_eq!(rows_all.len(), 26); // 1 header + 25 rows

    // Column sorting
    let mut sort_pag = PaginationState::new(25);
    sort_pag.toggle_sort(4); // unit_price ascending
    assert_eq!(sort_pag.sort_column, Some(4));
    assert!(sort_pag.sort_ascending);
    let sorted_asc = sort_pag.format_grid_rows(&qr);
    assert!(sorted_asc[0][4].contains('▲'));

    sort_pag.toggle_sort(4); // unit_price descending
    assert!(!sort_pag.sort_ascending);
    let sorted_desc = sort_pag.format_grid_rows(&qr);
    assert!(sorted_desc[0][4].contains('▼'));
}

fn test_bounded_execution_and_cancellation() {
    let db = create_sample_database();

    // 1. Result cap
    let capped_res = execute_query(&db, "SELECT * FROM order_items;", None, Some(8))
        .expect("capped query succeeds");
    assert_eq!(capped_res.rows.len(), 8);
    assert_eq!(capped_res.total_matched_rows, 25);
    assert!(capped_res.is_capped);

    // 2. Cancellation token
    let cancel_token = AtomicBool::new(true);
    let cancel_res = execute_query(&db, "SELECT * FROM order_items;", Some(&cancel_token), None);
    assert!(matches!(cancel_res, Err(SqlError::Cancelled)));
}

fn test_schema_diagram_generation() {
    let db = create_sample_database();

    // Canvas ER diagram: every table as a card title, every FK as a line.
    let scene = db.generate_schema_diagram_scene(Some("orders"));
    assert!(scene.validate().is_ok());
    let texts: Vec<&str> = scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            CanvasPrimitive::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for table in db.table_names() {
        assert!(texts.contains(&table.as_str()), "card for {table}");
    }
    assert!(texts.contains(&"user_id"));
    assert!(texts.contains(&"ER Diagram"));
    assert!(texts
        .iter()
        .all(|t| !t.contains("DATABASE SCHEMA ER DIAGRAM") && !t.contains('┌')));
    let lines = scene
        .primitives
        .iter()
        .filter(|p| matches!(p, CanvasPrimitive::Line { .. }))
        .count();
    assert!(lines >= db.total_foreign_keys());

    // Mermaid ER diagram
    let mermaid = db.generate_mermaid_diagram();
    assert!(mermaid.starts_with("erDiagram\n"));
    assert!(mermaid.contains("users {"));
    assert!(mermaid.contains("orders {"));
    assert!(mermaid.contains("users ||--o{ orders : references"));

    // Table schema summary
    let summary = db.table_schema_summary("orders");
    assert!(summary.contains("Table: orders"));
    assert!(summary.contains("PRIMARY KEY"));
    assert!(summary.contains("user_id -> users(id)"));
}

fn test_mock_ui_walkthrough() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = SqliteExplorerApp::new();

    let window = app.build(&mut ui)?;
    let ids = app
        .widget_ids()
        .expect("explorer widget IDs should be stored");

    assert_eq!(window, ids.window);
    assert_eq!(ui.backend().shown, vec![window]);

    // Check widget count
    assert!(
        ui.widget_count() >= 20,
        "explorer UI builds split pane, list, buttons, text areas, data grid, and status label"
    );

    // ARTPROV action icons (B-1149).
    assert_eq!(
        ui.widget(ids.btn_run).and_then(|w| w.icon),
        Some(IconRole::Play)
    );
    assert_eq!(
        ui.widget(ids.btn_cancel).and_then(|w| w.icon),
        Some(IconRole::Stop)
    );
    assert_eq!(
        ui.widget(ids.btn_clear).and_then(|w| w.icon),
        Some(IconRole::Delete)
    );
    assert_eq!(
        ui.widget(ids.btn_first_page).and_then(|w| w.icon),
        Some(IconRole::NavigateBack)
    );
    assert_eq!(
        ui.widget(ids.btn_prev_page).and_then(|w| w.icon),
        Some(IconRole::NavigateBack)
    );
    assert_eq!(
        ui.widget(ids.btn_next_page).and_then(|w| w.icon),
        Some(IconRole::NavigateForward)
    );
    assert_eq!(
        ui.widget(ids.btn_last_page).and_then(|w| w.icon),
        Some(IconRole::NavigateForward)
    );
    assert_eq!(
        ui.widget(ids.btn_page_size).and_then(|w| w.icon),
        Some(IconRole::Refresh)
    );
    assert_eq!(
        ui.widget(ids.btn_quick_select).and_then(|w| w.icon),
        Some(IconRole::Search)
    );
    assert_eq!(
        ui.widget(ids.btn_quick_pragma).and_then(|w| w.icon),
        Some(IconRole::Information)
    );
    assert_eq!(
        ui.widget(ids.btn_mode_details).and_then(|w| w.icon),
        Some(IconRole::File)
    );
    assert_eq!(
        ui.widget(ids.btn_mode_diagram).and_then(|w| w.icon),
        Some(IconRole::InsertTable)
    );

    // Compute layout
    ui.set_layout_root(window)?;
    ui.compute_layout(
        window,
        sqlite_explorer::WINDOW_WIDTH as f32,
        sqlite_explorer::WINDOW_HEIGHT as f32,
    )?;

    // Initial state: users table selected, initial query ran
    let grid_rows = ui
        .widget(ids.results_grid)
        .map(|spec| spec.data_grid_rows.len())
        .unwrap_or(0);
    assert_eq!(grid_rows, 6); // 1 header + 5 users

    let status_text = ui
        .widget(ids.status_label)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert!(status_text.contains("5 rows returned"));

    // B-1144 / B-1581: data grid columns keep their planned desired widths so
    // content (including timestamps and emails) is not clipped or ellipsized.
    assert_eq!(
        ui.backend()
            .data_grid_col_widths
            .get(&(ids.results_grid, 0)),
        Some(&50)
    );
    assert_eq!(
        ui.backend()
            .data_grid_col_widths
            .get(&(ids.results_grid, 1)),
        Some(&172)
    );
    assert_eq!(
        ui.backend()
            .data_grid_col_widths
            .get(&(ids.results_grid, 2)),
        Some(&220)
    );
    assert_eq!(
        ui.backend()
            .data_grid_col_widths
            .get(&(ids.results_grid, 3)),
        Some(&82)
    );
    assert_eq!(
        ui.backend()
            .data_grid_col_widths
            .get(&(ids.results_grid, 4)),
        Some(&120)
    ); // avatar
    assert_eq!(
        ui.backend()
            .data_grid_col_widths
            .get(&(ids.results_grid, 5)),
        Some(&180)
    ); // created_at
    let total_cols_w: i32 = (0..6)
        .map(|c| {
            ui.backend()
                .data_grid_col_widths
                .get(&(ids.results_grid, c))
                .copied()
                .unwrap_or(0)
        })
        .sum();
    assert_eq!(total_cols_w, 824);

    let grid_geom = ui
        .layout_rect(ids.results_grid)
        .expect("results grid layout geometry");
    assert!(
        grid_geom.width >= 640.0,
        "results grid width must be at least 640px, got {}",
        grid_geom.width
    );

    // 1. Simulate table selection change in table list (select products)
    app.handle_event(
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: ids.table_list,
            selected: Some("products".into()),
            index: Some(1),
        },
    )?;
    assert_eq!(app.selected_table, Some("products".into()));
    assert_eq!(app.current_query, "SELECT * FROM products;");

    let products_grid_rows = ui
        .widget(ids.results_grid)
        .map(|spec| spec.data_grid_rows.len())
        .unwrap_or(0);
    assert_eq!(products_grid_rows, 9); // 1 header + 8 products

    // 2. Toggle schema diagram view
    app.handle_event(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.btn_mode_diagram,
        },
    )?;
    assert_eq!(app.schema_mode, SchemaViewMode::Diagram);
    // The diagram is drawn on the canvas; the text pane steps aside.
    assert!(!ui.is_visible(ids.schema_info));
    assert!(ui.is_visible(ids.er_canvas));
    let scene = ui
        .widget(ids.er_canvas)
        .and_then(|spec| spec.canvas_scene.clone())
        .expect("ER canvas has a scene");
    assert!(scene
        .primitives
        .iter()
        .any(|p| matches!(p, CanvasPrimitive::Text { text, .. } if text == "order_items")));
    let status_diagram = ui
        .widget(ids.status_label)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert!(status_diagram.contains("Viewing whole-database ER diagram in schema pane"));
    assert_eq!(
        ui.widget(ids.btn_mode_diagram).and_then(|w| w.text.clone()),
        Some("● ER Diagram".to_string())
    );
    assert_eq!(
        ui.widget(ids.btn_mode_details).and_then(|w| w.text.clone()),
        Some("Schema Details".to_string())
    );

    // 3. Switch back to details view
    app.handle_event(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.btn_mode_details,
        },
    )?;
    assert_eq!(app.schema_mode, SchemaViewMode::Details);
    assert!(ui.is_visible(ids.schema_info));
    assert!(!ui.is_visible(ids.er_canvas));
    let details_text = ui
        .widget(ids.schema_info)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert!(details_text.contains("Table: products"));
    let status_details = ui
        .widget(ids.status_label)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert!(status_details.contains("Viewing schema details for table 'products' in schema pane"));
    assert_eq!(
        ui.widget(ids.btn_mode_details).and_then(|w| w.text.clone()),
        Some("● Schema Details".to_string())
    );
    assert_eq!(
        ui.widget(ids.btn_mode_diagram).and_then(|w| w.text.clone()),
        Some("ER Diagram".to_string())
    );

    // 4. Sample Join query button
    app.handle_event(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.btn_sample_join,
        },
    )?;
    let join_grid_rows = ui
        .widget(ids.results_grid)
        .map(|spec| spec.data_grid_rows.len())
        .unwrap_or(0);
    assert_eq!(join_grid_rows, 9); // 1 header + 8 joined orders

    // 5. Tricky IDs query button
    app.handle_event(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.btn_sample_tricky,
        },
    )?;
    let tricky_grid_rows = ui
        .widget(ids.results_grid)
        .map(|spec| spec.data_grid_rows.len())
        .unwrap_or(0);
    assert_eq!(tricky_grid_rows, 3); // 1 header + 2 tricky rows

    // 6. Pagination buttons (order_items)
    app.handle_event(
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: ids.table_list,
            selected: Some("order_items".into()),
            index: Some(3),
        },
    )?;
    assert_eq!(app.pagination.page, 0);

    // Click Next Page
    app.handle_event(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.btn_next_page,
        },
    )?;
    assert_eq!(app.pagination.page, 1);
    let page_lbl = ui
        .widget(ids.lbl_page_info)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert!(page_lbl.contains("Page 2 of 3"));

    // Click Prev Page
    app.handle_event(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.btn_prev_page,
        },
    )?;
    assert_eq!(app.pagination.page, 0);

    // 7. Grid header cell click for sorting
    app.handle_event(
        &mut ui,
        UiEvent::GridCellClicked {
            widget_id: ids.results_grid,
            row: 0,
            col: 4, // sort by unit_price
        },
    )?;
    assert_eq!(app.pagination.sort_column, Some(4));
    assert!(app.pagination.sort_ascending);

    // 8. Attempt forbidden mutation in UI
    ui.set_text(ids.query_input, "DROP TABLE users;")?;
    app.handle_event(
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.btn_run,
        },
    )?;
    let err_status = ui
        .widget(ids.status_label)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert!(
        err_status.contains("Read-only violation"),
        "status bar must reflect read-only violation"
    );

    // 9. B-1472: Typing SELECT COUNT(*) FROM orders; and submitting via Enter
    ui.set_text(ids.query_input, "SELECT COUNT(*) FROM orders;")?;
    app.handle_event(
        &mut ui,
        UiEvent::TextSubmitted {
            widget_id: ids.query_input,
            text: "SELECT COUNT(*) FROM orders;".to_string(),
        },
    )?;
    let count_status = ui
        .widget(ids.status_label)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert!(
        count_status.contains("1 row returned"),
        "status must report '1 row returned', got: {count_status}"
    );
    assert!(
        !count_status.contains("0.00ns"),
        "duration must not format as 0.00ns, got: {count_status}"
    );
    let grid_data = app.pagination.format_grid_rows(&app.query_result);
    assert_eq!(grid_data.len(), 2, "must have header and 1 data row");
    assert_eq!(grid_data[1][0], "8", "COUNT(*) must display 8");

    println!(
        "mock_sqlite_explorer PASS — schema navigation, queries, joins, read-only refusal, pagination, sorting, and UI walkthrough; {} widgets",
        ui.widget_count()
    );

    Ok(())
}

fn test_b1472_count_star_semicolon_and_multiple_statements() {
    let db = create_sample_database();

    // 1. SELECT COUNT(*) FROM orders; returns 1 row with value 8 and total_matched_rows == 1
    let qr = execute_query(&db, "SELECT COUNT(*) FROM orders;", None, None)
        .expect("COUNT(*) on orders succeeds");
    assert_eq!(qr.columns, vec!["count(*)"]);
    assert_eq!(qr.rows.len(), 1);
    assert_eq!(qr.total_matched_rows, 1);
    assert_eq!(qr.rows[0][0], SqlValue::Integer(8));

    // 2. COUNT(*) with alias
    let qr_alias = execute_query(&db, "SELECT COUNT(*) AS total FROM orders;", None, None)
        .expect("COUNT(*) with alias succeeds");
    assert_eq!(qr_alias.columns, vec!["total"]);
    assert_eq!(qr_alias.rows.len(), 1);
    assert_eq!(qr_alias.total_matched_rows, 1);
    assert_eq!(qr_alias.rows[0][0], SqlValue::Integer(8));

    // 3. Semicolons inside string literals are NOT statement separators
    let stmts = split_statements("SELECT * FROM users WHERE username = 'admin;root';");
    assert_eq!(stmts.len(), 1);
    assert_eq!(
        stmts[0],
        "SELECT * FROM users WHERE username = 'admin;root'"
    );

    // 4. Multiple statements are rejected with readable syntax error
    let err_mult = execute_query(
        &db,
        "SELECT * FROM users; SELECT * FROM orders;",
        None,
        None,
    );
    match err_mult {
        Err(SqlError::SyntaxError(msg)) => {
            assert!(msg.contains("Only one statement can run at a time"));
        }
        other => panic!(
            "expected SyntaxError for multiple statements, got: {:?}",
            other
        ),
    }

    // 5. Text after semicolon (e.g. ELECT COUNT(*) FROM orders) is rejected
    let err_trailing = execute_query(
        &db,
        "SELECT * FROM users;ELECT COUNT(*) FROM orders",
        None,
        None,
    );
    match err_trailing {
        Err(SqlError::SyntaxError(msg)) => {
            assert!(msg.contains("Only one statement can run at a time"));
        }
        other => panic!(
            "expected SyntaxError for trailing statement, got: {:?}",
            other
        ),
    }

    // 6. Mutation in second statement rejected
    let err_drop = execute_query(&db, "SELECT * FROM users; DROP TABLE users;", None, None);
    assert!(err_drop.is_err());
}

fn main() -> GuiResult<()> {
    test_schema_loading();
    println!("  [OK] Table schema loading and PRAGMA introspection");

    test_sql_query_execution();
    println!("  [OK] SQL query execution, expressions, Unicode, and tricky identifiers");

    test_b1472_count_star_semicolon_and_multiple_statements();
    println!(
        "  [OK] B-1472 COUNT(*) scalar aggregate, statement split, and multi-statement rejection"
    );

    test_joins();
    println!("  [OK] Join query execution across tables");

    test_read_only_mutation_refusal_and_unchanged_bytes();
    println!("  [OK] Strict read-only mutation refusal with byte-verified immutable database");

    test_pagination_and_sorting();
    println!("  [OK] Tabular result grid with pagination and column sorting");

    test_bounded_execution_and_cancellation();
    println!("  [OK] Bounded query execution with result caps and cancellation");

    test_schema_diagram_generation();
    println!("  [OK] Schema diagram generation (canvas scene and Mermaid)");

    test_mock_ui_walkthrough()?;
    println!("  [OK] Headless UI walkthrough on MockBackend");

    println!("All mock_sqlite_explorer tests passed successfully!");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_all_sqlite_explorer_checks() {
        main().unwrap();
    }
}
