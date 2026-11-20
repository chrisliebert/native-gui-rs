//! SQLite Explorer action tour and showcase dataset (B-1038).
//!
//! The dataset is a small but coherent retail database: orders reference
//! real users, line items reference real products at their catalogue price,
//! and every table spans several result pages. Every screenshot therefore
//! shows believable, populated data. The compact `create_sample_database`
//! stays the unit-test fixture.

use crate::showcase::{Expect, Input, Step, Tour};
use crate::sqlite_explorer::{ColumnDef, Database, SqlValue, SqliteExplorerApp, TableSchema};

/// Builds the showcase dataset the native binary opens by default.
pub fn create_showcase_database() -> Database {
    let mut db = Database::new("Northwind Outfitters (sample)");

    let mut users = TableSchema::new(
        "users",
        vec![
            ColumnDef::new("id", "INTEGER").pk(),
            ColumnDef::new("username", "TEXT").not_null(),
            ColumnDef::new("email", "TEXT"),
            ColumnDef::new("role", "TEXT").default_val("customer"),
            ColumnDef::new("avatar", "BLOB"),
            ColumnDef::new("created_at", "TEXT"),
        ],
    );
    let people: [(&str, Option<&str>, &str); 24] = [
        ("Alice Johnson", Some("alice.johnson@example.com"), "admin"),
        ("Bob Martinez", Some("bob.martinez@example.com"), "member"),
        ("田中 太郎", Some("taro.tanaka@example.jp"), "member"),
        ("Marie Curie", None, "vip"),
        ("José García", Some("jose.garcia@example.es"), "member"),
        ("Priya Natarajan", Some("priya.n@example.in"), "vip"),
        ("Liam O'Connor", Some("liam.oconnor@example.ie"), "member"),
        ("Sofia Rossi", Some("sofia.rossi@example.it"), "member"),
        ("Chen Wei", Some("chen.wei@example.cn"), "support"),
        (
            "Fatima Al-Sayed",
            Some("fatima.alsayed@example.ae"),
            "member",
        ),
        ("Noah Williams", Some("noah.w@example.com"), "member"),
        ("Emma Schmidt", Some("emma.schmidt@example.de"), "vip"),
        ("Lucas Silva", Some("lucas.silva@example.br"), "member"),
        ("Olivia Brown", None, "member"),
        ("Mateo Fernández", Some("mateo.f@example.mx"), "member"),
        ("Aiko Suzuki", Some("aiko.suzuki@example.jp"), "support"),
        ("Ethan Clarke", Some("ethan.clarke@example.co.uk"), "member"),
        ("Zoë Dubois", Some("zoe.dubois@example.fr"), "vip"),
        ("Oliver Novak", Some("oliver.novak@example.cz"), "member"),
        ("Amara Okafor", Some("amara.okafor@example.ng"), "member"),
        ("Henrik Larsen", Some("henrik.larsen@example.dk"), "member"),
        (
            "Isabella Costa",
            Some("isabella.costa@example.pt"),
            "member",
        ),
        ("Kenji Watanabe", Some("kenji.w@example.jp"), "member"),
        ("Grace Kim", Some("grace.kim@example.kr"), "admin"),
    ];
    for (index, (name, email, role)) in people.iter().enumerate() {
        let id = index as i64 + 1;
        users.add_row(vec![
            SqlValue::Integer(id),
            SqlValue::Text((*name).into()),
            email.map_or(SqlValue::Null, |e| SqlValue::Text(e.into())),
            SqlValue::Text((*role).into()),
            if index % 3 == 0 {
                SqlValue::Blob(vec![0x89, 0x50, 0x4E, 0x47, id as u8])
            } else {
                SqlValue::Null
            },
            SqlValue::Text(format!(
                "2026-{:02}-{:02} {:02}:{:02}:00",
                1 + index / 8,
                1 + (index * 3) % 28,
                8 + index % 10,
                (index * 7) % 60
            )),
        ]);
    }
    db.add_table(users);

    let mut categories = TableSchema::new(
        "categories",
        vec![
            ColumnDef::new("id", "INTEGER").pk(),
            ColumnDef::new("name", "TEXT").not_null(),
            ColumnDef::new("description", "TEXT"),
        ],
    );
    let category_rows = [
        (1, "Peripherals", "Keyboards, mice and input devices"),
        (2, "Displays", "Monitors and display accessories"),
        (3, "Audio", "Headphones, speakers and microphones"),
        (4, "Workspace", "Desk furniture and organisers"),
        (5, "Cables & Power", "Cables, chargers and hubs"),
    ];
    for (id, name, description) in category_rows {
        categories.add_row(vec![
            SqlValue::Integer(id),
            SqlValue::Text(name.into()),
            SqlValue::Text(description.into()),
        ]);
    }
    db.add_table(categories);

    let mut products = TableSchema::new(
        "products",
        vec![
            ColumnDef::new("id", "INTEGER").pk(),
            ColumnDef::new("name", "TEXT").not_null(),
            ColumnDef::new("sku", "TEXT").not_null(),
            ColumnDef::new("category_id", "INTEGER"),
            ColumnDef::new("price", "REAL"),
            ColumnDef::new("stock_qty", "INTEGER"),
        ],
    )
    .with_foreign_key("category_id", "categories", "id");
    let product_rows: [(&str, &str, i64, f64, i64); 16] = [
        ("Mechanical Keyboard", "KB-101", 1, 129.99, 45),
        ("Ergonomic Mouse", "MS-202", 1, 59.50, 80),
        ("Wireless Trackpad", "TP-203", 1, 89.00, 34),
        ("27\" 4K Monitor", "MN-303", 2, 449.00, 15),
        ("Monitor Arm", "MA-304", 2, 119.00, 22),
        ("Noise Cancelling Headphones", "HP-505", 3, 299.95, 30),
        ("USB Condenser Microphone", "MC-506", 3, 149.00, 18),
        ("Bookshelf Speakers", "SP-507", 3, 179.00, 12),
        ("Standing Desk Frame", "DK-601", 4, 389.00, 9),
        ("Desk Pad XL", "DP-606", 4, 24.50, 110),
        ("Aluminium Laptop Stand", "ST-808", 4, 45.00, 65),
        ("Cable Tray", "CT-809", 4, 29.00, 73),
        ("USB-C Braided Cable", "CB-404", 5, 14.99, 200),
        ("65W GaN Charger", "CH-405", 5, 49.00, 95),
        ("Thunderbolt Dock", "DC-406", 5, 229.00, 0),
        ("Webcam 1080p", "WC-707", 1, 79.99, 50),
    ];
    for (index, (name, sku, category, price, qty)) in product_rows.iter().enumerate() {
        products.add_row(vec![
            SqlValue::Integer(index as i64 + 1),
            SqlValue::Text((*name).into()),
            SqlValue::Text(format!("SKU-{sku}")),
            SqlValue::Integer(*category),
            SqlValue::Real(*price),
            SqlValue::Integer(*qty),
        ]);
    }
    db.add_table(products);

    let mut orders = TableSchema::new(
        "orders",
        vec![
            ColumnDef::new("id", "INTEGER").pk(),
            ColumnDef::new("user_id", "INTEGER").not_null(),
            ColumnDef::new("order_date", "TEXT"),
            ColumnDef::new("total_amount", "REAL"),
            ColumnDef::new("status", "TEXT"),
        ],
    )
    .with_foreign_key("user_id", "users", "id");

    let mut order_items = TableSchema::new(
        "order_items",
        vec![
            ColumnDef::new("id", "INTEGER").pk(),
            ColumnDef::new("order_id", "INTEGER").not_null(),
            ColumnDef::new("product_id", "INTEGER").not_null(),
            ColumnDef::new("quantity", "INTEGER"),
            ColumnDef::new("unit_price", "REAL"),
        ],
    )
    .with_foreign_key("order_id", "orders", "id")
    .with_foreign_key("product_id", "products", "id");

    let statuses = [
        "Delivered",
        "Shipped",
        "Processing",
        "Delivered",
        "Pending",
        "Cancelled",
        "Delivered",
    ];
    let mut item_id = 0i64;
    for index in 0..40usize {
        let order_id = 1001 + index as i64;
        let user_id = 1 + ((index * 7) % people.len()) as i64;
        let mut total = 0.0;
        for line in 0..(index % 3 + 1) {
            item_id += 1;
            let product = (index * 5 + line * 3) % product_rows.len();
            let quantity = 1 + ((index + line) % 3) as i64;
            let price = product_rows[product].3;
            total += price * quantity as f64;
            order_items.add_row(vec![
                SqlValue::Integer(item_id),
                SqlValue::Integer(order_id),
                SqlValue::Integer(product as i64 + 1),
                SqlValue::Integer(quantity),
                SqlValue::Real(price),
            ]);
        }
        orders.add_row(vec![
            SqlValue::Integer(order_id),
            SqlValue::Integer(user_id),
            SqlValue::Text(format!(
                "2026-{:02}-{:02}",
                3 + index / 14,
                1 + (index * 2) % 28
            )),
            SqlValue::Real((total * 100.0).round() / 100.0),
            SqlValue::Text(statuses[index % statuses.len()].into()),
        ]);
    }
    db.add_table(orders);
    db.add_table(order_items);

    let mut tricky = TableSchema::new(
        "[tricky identifiers & logs]",
        vec![
            ColumnDef::new("id", "INTEGER").pk(),
            ColumnDef::new("[order tag]", "TEXT"),
            ColumnDef::new("\"log message\"", "TEXT"),
            ColumnDef::new("`price (€)`", "REAL"),
        ],
    );
    let tricky_rows = [
        (
            "priority-express",
            "Customer requested morning delivery",
            12.50,
        ),
        ("gift-wrapped 🎁", "Handled with delicate packaging", 5.00),
        (
            "back-order",
            "Waiting on supplier restock (ETA 5 days)",
            0.00,
        ),
        (
            "łódź-warehouse",
            "Routed via the Łódź fulfilment centre",
            7.25,
        ),
    ];
    for (index, (tag, message, price)) in tricky_rows.iter().enumerate() {
        tricky.add_row(vec![
            SqlValue::Integer(index as i64 + 1),
            SqlValue::Text((*tag).into()),
            SqlValue::Text(format!("Log: {message}")),
            SqlValue::Real(*price),
        ]);
    }
    db.add_table(tricky);

    db
}

fn ids(app: &SqliteExplorerApp) -> crate::sqlite_explorer::ExplorerWidgetIds {
    app.widget_ids()
        .expect("explorer is built before a step runs")
}

fn menu(app: &SqliteExplorerApp) -> crate::sqlite_explorer::ExplorerMenuIds {
    app.menu_ids()
        .expect("explorer menu is built before a step runs")
}

fn pick_table(app: &SqliteExplorerApp, name: &str) -> Input {
    let index = app
        .db
        .table_order
        .iter()
        .position(|table| table == name)
        .expect("showcase table exists");
    Input::Select(ids(app).table_list, index, Some(name.to_owned()))
}

fn status(app: &SqliteExplorerApp) -> Option<native_gui::WidgetId> {
    app.widget_ids().map(|ids| ids.status_label)
}

fn schema(app: &SqliteExplorerApp) -> Option<native_gui::WidgetId> {
    app.widget_ids().map(|ids| ids.schema_info)
}

fn query(app: &SqliteExplorerApp) -> Option<native_gui::WidgetId> {
    app.widget_ids().map(|ids| ids.query_input)
}

fn page(app: &SqliteExplorerApp) -> Option<native_gui::WidgetId> {
    app.widget_ids().map(|ids| ids.lbl_page_info)
}

fn header(app: &SqliteExplorerApp) -> Option<native_gui::WidgetId> {
    app.widget_ids().map(|ids| ids.db_info)
}

/// A custom query that shows filtering and ordering on real catalogue data.
pub const CUSTOM_QUERY: &str =
    "SELECT name, sku, price, stock_qty FROM products WHERE price > 100 ORDER BY price DESC;";

/// The SQLite Explorer tour: one step per menu command, plus table browsing
/// and column sorting.
pub fn tour() -> Tour<SqliteExplorerApp> {
    Tour {
        app: "gui_sqlite_explorer",
        title: "SQLite Explorer",
        sample_data: "Northwind Outfitters, a six-table retail database: 24 customers, 5 categories, \
16 products, 40 orders with 79 priced line items, and a table with hostile identifiers. Orders \
reference real users and line items use catalogue prices, so joins and sorts return coherent results.",
        steps: vec![
            Step {
                id: "overview",
                title: "Database overview",
                trigger: "Query › Sample: Join",
                description: "A sample orders-and-users join, so this shot is not the same as the first-launch users table.",
                script: |app| vec![Input::Click(ids(app).btn_sample_join)],
                expect: Some(Expect { widget: query, contains: "JOIN" }),
            },
            Step {
                id: "browse-table",
                title: "Browse a table",
                trigger: "Tables list › products",
                description: "Picking a table shows its schema and runs SELECT * on it.",
                script: |app| vec![pick_table(app, "products")],
                expect: Some(Expect { widget: query, contains: "SELECT * FROM products" }),
            },
            Step {
                id: "open-sample",
                title: "Open sample database",
                trigger: "File › Open Sample Database",
                description: "Reloads the bundled sample database and returns to the first table.",
                script: |app| vec![pick_table(app, "orders"), Input::Menu(menu(app).file, menu(app).item_open_sample)],
                expect: Some(Expect { widget: status, contains: "Opened sample database" }),
            },
            Step {
                id: "refresh",
                title: "Refresh data",
                trigger: "File › Refresh Data (Ctrl+R)",
                description: "Re-reads the schema and re-runs the current query from the first page.",
                script: |app| vec![pick_table(app, "orders"), Input::Menu(menu(app).file, menu(app).item_refresh)],
                expect: Some(Expect { widget: status, contains: "40 rows returned" }),
            },
            Step {
                id: "export-csv",
                title: "Export results as CSV",
                trigger: "File › Export Results as CSV… (Ctrl+E)",
                description: "Writes every matched row, in display order, to a CSV file and reports the path.",
                script: |app| vec![pick_table(app, "products"), Input::Menu(menu(app).file, menu(app).item_export)],
                expect: Some(Expect { widget: status, contains: "Exported 16 rows" }),
            },
            Step {
                id: "schema-details",
                title: "Schema details",
                trigger: "View › Schema Details",
                description: "Column names, types, keys, and foreign keys for the selected table.",
                script: |app| vec![
                    pick_table(app, "order_items"),
                    Input::Menu(menu(app).view, menu(app).item_er_diagram),
                    Input::Menu(menu(app).view, menu(app).item_schema_details),
                ],
                expect: Some(Expect { widget: schema, contains: "Table: order_items" }),
            },
            Step {
                id: "er-diagram",
                title: "ER diagram",
                trigger: "View › ER Diagram",
                description: "The entity-relationship diagram of the whole database, with primary keys and foreign-key links.",
                script: |app| vec![Input::Menu(menu(app).view, menu(app).item_er_diagram)],
                expect: Some(Expect { widget: status, contains: "whole-database ER diagram" }),
            },
            Step {
                id: "select-all",
                title: "SELECT * on the selected table",
                trigger: "View › SELECT *",
                description: "Replaces the query with SELECT * for the selected table and runs it.",
                script: |app| vec![
                    pick_table(app, "orders"),
                    Input::Type(ids(app).query_input, "SELECT id, status FROM orders;".into()),
                    Input::Menu(menu(app).view, menu(app).item_select_all),
                ],
                expect: Some(Expect { widget: query, contains: "SELECT * FROM orders;" }),
            },
            Step {
                id: "pragma-info",
                title: "PRAGMA table_info",
                trigger: "View › PRAGMA info",
                description: "SQLite's column metadata for the selected table, as a result set.",
                script: |app| vec![pick_table(app, "products"), Input::Menu(menu(app).view, menu(app).item_pragma_info)],
                expect: Some(Expect { widget: query, contains: "PRAGMA table_info(products);" }),
            },
            Step {
                id: "run-query",
                title: "Run a custom query",
                trigger: "Query › Run Query (F5)",
                description: "A filtered, ordered SELECT typed into the editor and executed read-only.",
                script: |app| vec![
                    Input::Type(ids(app).query_input, CUSTOM_QUERY.into()),
                    Input::Menu(menu(app).query, menu(app).item_run),
                ],
                expect: Some(Expect { widget: status, contains: "8 rows returned" }),
            },
            Step {
                id: "clear-query",
                title: "Clear the query editor",
                trigger: "Query › Clear (Ctrl+L)",
                description: "Empties the query editor and keeps the previous results on screen.",
                script: |app| vec![Input::Menu(menu(app).query, menu(app).item_clear)],
                expect: None,
            },
            Step {
                id: "cancel-query",
                title: "Cancel a query",
                trigger: "Query › Cancel (Esc)",
                description: "Signals the running query to stop; the status bar confirms the cancellation.",
                script: |app| vec![Input::Menu(menu(app).query, menu(app).item_cancel)],
                expect: Some(Expect { widget: status, contains: "cancelled" }),
            },
            Step {
                id: "sample-join",
                title: "Sample join",
                trigger: "Query › Sample: Join",
                description: "Orders joined to the customers who placed them.",
                script: |app| vec![Input::Menu(menu(app).query, menu(app).item_sample_join)],
                expect: Some(Expect { widget: status, contains: "40 rows returned" }),
            },
            Step {
                id: "sample-tricky",
                title: "Tricky identifiers",
                trigger: "Query › Sample: Tricky IDs",
                description: "Bracketed, quoted, and back-ticked identifiers with Unicode data, quoted correctly.",
                script: |app| vec![Input::Menu(menu(app).query, menu(app).item_sample_tricky)],
                expect: Some(Expect { widget: status, contains: "4 rows returned" }),
            },
            Step {
                id: "next-page",
                title: "Next page",
                trigger: "Navigate › Next Page",
                description: "Page two of the 79 order line items.",
                script: |app| vec![pick_table(app, "order_items"), Input::Menu(menu(app).navigate, menu(app).item_next_page)],
                expect: Some(Expect { widget: page, contains: "Page 2 of 8" }),
            },
            Step {
                id: "last-page",
                title: "Last page",
                trigger: "Navigate › Last Page",
                description: "Jumps to the final, partially filled page.",
                script: |app| vec![pick_table(app, "order_items"), Input::Menu(menu(app).navigate, menu(app).item_last_page)],
                expect: Some(Expect { widget: page, contains: "Page 8 of 8" }),
            },
            Step {
                id: "previous-page",
                title: "Previous page",
                trigger: "Navigate › Previous Page",
                description: "Steps back one page from the end.",
                script: |app| vec![
                    pick_table(app, "order_items"),
                    Input::Menu(menu(app).navigate, menu(app).item_last_page),
                    Input::Menu(menu(app).navigate, menu(app).item_prev_page),
                ],
                expect: Some(Expect { widget: page, contains: "Page 7 of 8" }),
            },
            Step {
                id: "first-page",
                title: "First page",
                trigger: "Navigate › First Page",
                description: "Returns to the first page from deep in the result set.",
                script: |app| vec![
                    pick_table(app, "order_items"),
                    Input::Menu(menu(app).navigate, menu(app).item_last_page),
                    Input::Menu(menu(app).navigate, menu(app).item_first_page),
                ],
                expect: Some(Expect { widget: page, contains: "Page 1 of 8" }),
            },
            Step {
                id: "page-size",
                title: "Cycle page size",
                trigger: "Navigate › Cycle Page Size",
                description: "Switches from 10 to 25 rows per page.",
                script: |app| vec![pick_table(app, "users"), Input::Menu(menu(app).navigate, menu(app).item_page_size)],
                expect: Some(Expect { widget: page, contains: "Page 1 of 1 (24 rows)" }),
            },
            Step {
                id: "sort-column",
                title: "Sort by a column",
                trigger: "Click a results column header",
                description: "Clicking the price header sorts the catalogue by price.",
                script: |app| vec![pick_table(app, "products"), Input::GridCell(ids(app).results_grid, 0, 4)],
                expect: None,
            },
            Step {
                id: "about",
                title: "About",
                trigger: "Help › About SQLite Explorer",
                description: "Product and database summary in the status bar.",
                script: |app| vec![Input::Menu(menu(app).help, menu(app).item_about)],
                expect: Some(Expect { widget: status, contains: "SQLite Explorer —" }),
            },
        ],
        exclusions: Vec::new(),
        twins: vec![
    ("Schema Details", "schema-details"),
    ("ER Diagram", "er-diagram"),
    ("SELECT *", "select-all"),
    ("PRAGMA info", "pragma-info"),
    ("Run Query", "run-query"),
    ("Clear", "clear-query"),
    ("Cancel", "cancel-query"),
    ("Sample: Join", "sample-join"),
    ("Tricky IDs", "sample-tricky"),
    ("First", "first-page"),
    ("Prev", "previous-page"),
    ("Next", "next-page"),
    ("Last", "last-page"),
    ("Size: 10", "page-size"),
        ],
    }
}
