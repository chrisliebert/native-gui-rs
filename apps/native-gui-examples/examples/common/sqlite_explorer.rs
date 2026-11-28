//! Backend-agnostic SQLite explorer model and UI shell.
//!
//! Provides:
//! - Pure-Rust read-only SQLite schema inspection and query engine
//! - Schema details: tables, columns, types, nullability, PKs, and foreign keys
//! - Whole-database ER diagram drawn on a `Canvas` (table cards and FK
//!   connectors), plus Mermaid text export
//! - SQL query execution with strict read-only enforcement (mutations refused)
//! - Bounded query results with cancellation token support
//! - Paginated tabular result grid with sortable columns
//! - Full UI shell built with `WidgetKind::SplitPane`, `ListView`, `TextArea`,
//!   `DataGrid`, buttons, and status bar.

use native_gui::toolbar::{ToolDisplay, ToolId, ToolSpec, ToolbarItem};
use native_gui::{
    Backend, CanvasPrimitive, CanvasRect, CanvasScene, Color, ContainerDirection, GuiResult,
    IconRole, MenuId, MenuItemId, Ui, UiEvent, WidgetId, WidgetKind,
};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// SQL data values supported by the explorer.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl SqlValue {
    /// Formats the SQL value into a display string for grids and labels.
    pub fn display_string(&self) -> String {
        match self {
            SqlValue::Null => "NULL".to_string(),
            SqlValue::Integer(i) => i.to_string(),
            SqlValue::Real(r) => {
                if r.fract() == 0.0 {
                    format!("{r:.1}")
                } else {
                    format!("{r:.2}")
                }
            }
            SqlValue::Text(t) => t.clone(),
            SqlValue::Blob(b) => {
                if b.len() <= 8 {
                    let hex: String = b.iter().map(|byte| format!("{byte:02X}")).collect();
                    format!("X'{hex}'")
                } else {
                    format!("[BLOB {} B]", b.len())
                }
            }
        }
    }

    /// Type name as reported by SQLite.
    #[allow(dead_code)]
    pub fn type_name(&self) -> &'static str {
        match self {
            SqlValue::Null => "NULL",
            SqlValue::Integer(_) => "INTEGER",
            SqlValue::Real(_) => "REAL",
            SqlValue::Text(_) => "TEXT",
            SqlValue::Blob(_) => "BLOB",
        }
    }
}

impl std::cmp::PartialOrd for SqlValue {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::cmp::Eq for SqlValue {}

impl std::cmp::Ord for SqlValue {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        match (self, other) {
            (SqlValue::Null, SqlValue::Null) => Ordering::Equal,
            (SqlValue::Null, _) => Ordering::Less,
            (_, SqlValue::Null) => Ordering::Greater,

            (SqlValue::Integer(a), SqlValue::Integer(b)) => a.cmp(b),
            (SqlValue::Real(a), SqlValue::Real(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
            (SqlValue::Integer(a), SqlValue::Real(b)) => {
                (*a as f64).partial_cmp(b).unwrap_or(Ordering::Equal)
            }
            (SqlValue::Real(a), SqlValue::Integer(b)) => {
                a.partial_cmp(&(*b as f64)).unwrap_or(Ordering::Equal)
            }

            (SqlValue::Integer(_) | SqlValue::Real(_), _) => Ordering::Less,
            (_, SqlValue::Integer(_) | SqlValue::Real(_)) => Ordering::Greater,

            (SqlValue::Text(a), SqlValue::Text(b)) => a.cmp(b),
            (SqlValue::Text(_), _) => Ordering::Less,
            (_, SqlValue::Text(_)) => Ordering::Greater,

            (SqlValue::Blob(a), SqlValue::Blob(b)) => a.cmp(b),
        }
    }
}

/// Metadata describing a table column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnDef {
    pub name: String,
    pub data_type: String,
    pub not_null: bool,
    pub is_pk: bool,
    pub default_value: Option<String>,
}

impl ColumnDef {
    pub fn new(name: impl Into<String>, data_type: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            data_type: data_type.into(),
            not_null: false,
            is_pk: false,
            default_value: None,
        }
    }

    pub fn pk(mut self) -> Self {
        self.is_pk = true;
        self.not_null = true;
        self
    }

    pub fn not_null(mut self) -> Self {
        self.not_null = true;
        self
    }

    pub fn default_val(mut self, val: impl Into<String>) -> Self {
        self.default_value = Some(val.into());
        self
    }
}

/// Metadata describing a foreign key relationship.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignKeyDef {
    pub from_col: String,
    pub to_table: String,
    pub to_col: String,
}

/// A table schema and its dataset.
#[derive(Debug, Clone)]
pub struct TableSchema {
    pub name: String,
    pub columns: Vec<ColumnDef>,
    pub foreign_keys: Vec<ForeignKeyDef>,
    pub rows: Vec<Vec<SqlValue>>,
}

impl TableSchema {
    pub fn new(name: impl Into<String>, columns: Vec<ColumnDef>) -> Self {
        Self {
            name: name.into(),
            columns,
            foreign_keys: Vec::new(),
            rows: Vec::new(),
        }
    }

    pub fn with_foreign_key(mut self, from_col: &str, to_table: &str, to_col: &str) -> Self {
        self.foreign_keys.push(ForeignKeyDef {
            from_col: from_col.to_string(),
            to_table: to_table.to_string(),
            to_col: to_col.to_string(),
        });
        self
    }

    pub fn add_row(&mut self, row: Vec<SqlValue>) {
        self.rows.push(row);
    }

    pub fn find_col_index(&self, name: &str) -> Option<usize> {
        let clean = unquote_identifier(name).to_lowercase();
        self.columns
            .iter()
            .position(|c| c.name.to_lowercase() == clean)
    }
}

/// Read-only SQLite database container and query executor.
#[derive(Debug, Clone)]
pub struct Database {
    pub name: String,
    pub file_path: Option<PathBuf>,
    #[allow(dead_code)]
    pub file_bytes: Option<Vec<u8>>,
    pub tables: HashMap<String, TableSchema>,
    pub table_order: Vec<String>,
}

impl Database {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            file_path: None,
            file_bytes: None,
            tables: HashMap::new(),
            table_order: Vec::new(),
        }
    }

    /// Import a bounded read-only snapshot using the optional sqlite3 command-line
    /// tool. This keeps the example free of an embedded database engine. Query
    /// execution continues to use this demo's existing SELECT subset.
    pub fn open_read_only(path: &Path) -> Result<Self, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = path;
            Err("SQLite file import is desktop-only".into())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
            let meta = fs::metadata(&path).map_err(|e| e.to_string())?;
            if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
                return Err("SQLite snapshot requires a file no larger than 64 MiB".into());
            }
            let before = fs::read(&path).map_err(|e| e.to_string())?;
            if !before.starts_with(b"SQLite format 3\0") {
                return Err("Not a SQLite 3 database".into());
            }
            let query = |sql: &str| -> Result<Vec<serde_json::Value>, String> {
                let output = std::process::Command::new("sqlite3")
                    .arg("-readonly")
                    .arg("-batch")
                    .arg("-json")
                    .arg(&path)
                    .arg(sql)
                    .output()
                    .map_err(|e| {
                        format!("SQLite import requires the optional sqlite3 CLI on PATH: {e}")
                    })?;
                if !output.status.success() {
                    return Err(String::from_utf8_lossy(&output.stderr).into_owned());
                }
                if output.stdout.is_empty() {
                    return Ok(Vec::new());
                }
                serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
            };
            let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            let mut db = Self::new(path.file_name().unwrap_or_default().to_string_lossy());
            for row in query("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name LIMIT 101")? {
                if db.tables.len() >= 100 { return Err("SQLite snapshot is limited to 100 tables".into()); }
                let name = row["name"].as_str().ok_or("Missing table name")?;
                let mut columns = Vec::new();
                for c in query(&format!("PRAGMA table_info({})", quote(name)))? {
                    columns.push(ColumnDef {
                        name: c["name"].as_str().ok_or("Missing column name")?.into(),
                        data_type: c["type"].as_str().unwrap_or("").into(),
                        not_null: c["notnull"].as_i64().unwrap_or(0) != 0,
                        is_pk: c["pk"].as_i64().unwrap_or(0) != 0,
                        default_value: c["dflt_value"].as_str().map(str::to_owned),
                    });
                }
                if columns.is_empty() || columns.len() > 128 { return Err("Unsupported column count (1–128 required)".into()); }
                let expressions = columns.iter().map(|c| {
                    let q = quote(&c.name);
                    format!("json_array(typeof({q}), CASE WHEN typeof({q})='blob' THEN hex({q}) ELSE {q} END)")
                }).collect::<Vec<_>>().join(",");
                let rows = query(&format!("SELECT json_array({expressions}) AS cells FROM {} LIMIT 10001", quote(name)))?;
                if rows.len() > 10000 { return Err("SQLite snapshot is limited to 10,000 rows per table".into()); }
                let mut table = TableSchema::new(name, columns);
                for row in rows {
                    let cells: Vec<Vec<serde_json::Value>> = serde_json::from_str(row["cells"].as_str().ok_or("Missing cells")?).map_err(|e| e.to_string())?;
                    let mut values = Vec::new();
                    for cell in cells {
                        let pair = cell.as_slice();
                        let [kind, value] = pair else { return Err("Invalid SQLite cell".into()); };
                        values.push(match kind.as_str() {
                            Some("null") => SqlValue::Null,
                            Some("integer") => SqlValue::Integer(value.as_i64().ok_or("Invalid integer")?),
                            Some("real") => SqlValue::Real(value.as_f64().ok_or("Invalid real")?),
                            Some("text") => SqlValue::Text(value.as_str().ok_or("Invalid text")?.into()),
                            Some("blob") => {
                                let hex = value.as_str().ok_or("Invalid blob")?;
                                let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i+2], 16).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
                                SqlValue::Blob(bytes)
                            }
                            _ => return Err("Unsupported SQLite type".into()),
                        });
                    }
                    table.add_row(values);
                }
                for fk in query(&format!("PRAGMA foreign_key_list({})", quote(name)))? {
                    table.foreign_keys.push(ForeignKeyDef {
                        from_col: fk["from"].as_str().unwrap_or("").into(),
                        to_table: fk["table"].as_str().unwrap_or("").into(),
                        to_col: fk["to"].as_str().unwrap_or("").into(),
                    });
                }
                db.add_table(table);
            }
            if fs::read(&path).map_err(|e| e.to_string())? != before {
                return Err("Database changed while reading; try again".into());
            }
            db.file_path = Some(path);
            db.file_bytes = Some(before);
            Ok(db)
        }
    }

    pub fn add_table(&mut self, table: TableSchema) {
        let name = table.name.clone();
        if !self.table_order.contains(&name) {
            self.table_order.push(name.clone());
        }
        self.tables.insert(name.to_lowercase(), table);
    }

    pub fn get_table(&self, name: &str) -> Option<&TableSchema> {
        let raw = name.to_lowercase();
        if let Some(t) = self.tables.get(&raw) {
            return Some(t);
        }
        let clean = unquote_identifier(name).to_lowercase();
        self.tables.get(&clean)
    }

    #[allow(dead_code)]
    pub fn table_names(&self) -> &[String] {
        &self.table_order
    }

    pub fn total_row_count(&self) -> usize {
        self.tables.values().map(|t| t.rows.len()).sum()
    }

    /// Total count of foreign-key relationships defined across all tables.
    pub fn total_foreign_keys(&self) -> usize {
        self.tables.values().map(|t| t.foreign_keys.len()).sum()
    }

    /// Verifies that the backing file on disk (if any) remains completely untouched.
    #[allow(dead_code)]
    pub fn verify_file_unchanged(&self) -> bool {
        if let (Some(path), Some(expected_bytes)) = (&self.file_path, &self.file_bytes) {
            if let Ok(current_bytes) = fs::read(path) {
                return current_bytes == *expected_bytes;
            }
            return false;
        }
        true
    }

    /// Formats detailed schema text for a specific table.
    pub fn table_schema_summary(&self, table_name: &str) -> String {
        let Some(table) = self.get_table(table_name) else {
            return format!("Table '{table_name}' not found");
        };

        let mut out = String::new();
        out.push_str(&format!("Table: {}\n", table.name));
        out.push_str(&format!("Columns ({}):\n", table.columns.len()));
        for (i, col) in table.columns.iter().enumerate() {
            let mut attrs = Vec::new();
            if col.is_pk {
                attrs.push("PRIMARY KEY");
            }
            if col.not_null {
                attrs.push("NOT NULL");
            }
            if let Some(dflt) = &col.default_value {
                attrs.push(dflt.as_str());
            }
            let attr_str = if attrs.is_empty() {
                String::new()
            } else {
                format!(" ({})", attrs.join(", "))
            };
            out.push_str(&format!(
                "  [{i}] {} : {}{}\n",
                col.name, col.data_type, attr_str
            ));
        }

        if !table.foreign_keys.is_empty() {
            out.push_str("Foreign Keys:\n");
            for fk in &table.foreign_keys {
                out.push_str(&format!(
                    "  {} -> {}({})\n",
                    fk.from_col, fk.to_table, fk.to_col
                ));
            }
        }

        // Find incoming foreign keys referencing this table
        let mut incoming = Vec::new();
        for other in self.tables.values() {
            for fk in &other.foreign_keys {
                if fk.to_table.to_lowercase() == table.name.to_lowercase() {
                    incoming.push(format!("{}.{} -> {}", other.name, fk.from_col, fk.to_col));
                }
            }
        }
        if !incoming.is_empty() {
            out.push_str("Referenced By:\n");
            for inc in incoming {
                out.push_str(&format!("  {inc}\n"));
            }
        }

        out.push_str(&format!("Row count: {}\n", table.rows.len()));
        out
    }

    /// Draws the whole-database entity-relationship diagram as a canvas scene.
    ///
    /// Every table in `table_order` becomes a card (coloured header, one line
    /// per column with PK/FK badges and the column type) and every foreign key
    /// becomes an orthogonal connector routed through the gutters between
    /// cards, ending in an arrowhead at the referenced key. The layout is
    /// computed from the schema, not from the sample's table names: cards sit
    /// in topological FK levels with a column count based on the table count.
    /// The scene's logical size follows the laid-out bounds, avoiding clipping.
    /// `selected_table` gets a stronger outline.
    pub fn generate_schema_diagram_scene(&self, selected_table: Option<&str>) -> CanvasScene {
        let layout = ErDiagramLayout::compute(self);
        let mut scene = CanvasScene::new(layout.width as f32, layout.height as f32);
        let prims = &mut scene.primitives;

        // Backdrop and title.
        prims.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 0,
                y: 0,
                width: layout.width,
                height: layout.height,
            },
            fill: Some(ER_BACKGROUND),
            stroke: Some(ER_BACKGROUND_STROKE),
            stroke_width: 1,
        });
        let fk_total = self.total_foreign_keys();
        prims.push(CanvasPrimitive::Text {
            pos: (ER_GUTTER, ER_TITLE_TOP),
            text: "ER Diagram".to_string(),
            color: ER_TITLE,
            size: 16,
        });
        prims.push(CanvasPrimitive::Text {
            pos: (ER_GUTTER, ER_SUBTITLE_TOP),
            text: format!(
                "{} · {} tables · {} relationships",
                self.name,
                layout.cards.len(),
                fk_total
            ),
            color: ER_SUBTITLE,
            size: 10,
        });

        // Connectors first so cards paint over any line end that touches them.
        for points in &layout.routes {
            for pair in points.windows(2) {
                prims.push(CanvasPrimitive::Line {
                    from: pair[0],
                    to: pair[1],
                    color: ER_CONNECTOR,
                    width: 2,
                });
            }
        }

        let selected = selected_table.map(str::to_lowercase);
        for (index, card) in layout.cards.iter().enumerate() {
            let Some(table) = self.tables.get(&card.key) else {
                continue;
            };
            let is_selected = selected.as_deref() == Some(card.key.as_str());
            let accent = ER_HEADER_PALETTE[index % ER_HEADER_PALETTE.len()];
            let card_rect = CanvasRect {
                x: card.x,
                y: card.y,
                width: card.width,
                height: card.height,
            };
            // Soft drop shadow, body, header bar, then the outline.
            prims.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    x: card.x + 3,
                    y: card.y + 3,
                    ..card_rect
                },
                fill: Some(ER_SHADOW),
                stroke: None,
                stroke_width: 0,
            });
            prims.push(CanvasPrimitive::Rect {
                rect: card_rect,
                fill: Some(ER_CARD_BODY),
                stroke: None,
                stroke_width: 0,
            });
            prims.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    height: ER_HEADER_HEIGHT,
                    ..card_rect
                },
                fill: Some(accent),
                stroke: None,
                stroke_width: 0,
            });
            prims.push(CanvasPrimitive::Rect {
                rect: card_rect,
                fill: None,
                stroke: Some(if is_selected {
                    ER_SELECTED_STROKE
                } else {
                    ER_CARD_STROKE
                }),
                stroke_width: if is_selected { 3 } else { 1 },
            });
            prims.push(CanvasPrimitive::Text {
                pos: (card.x + ER_CARD_PAD, card.y + ER_TEXT_INSET_HEADER),
                text: table.name.clone(),
                color: ER_HEADER_TEXT,
                size: ER_HEADER_FONT,
            });

            for (row, col) in table.columns.iter().enumerate() {
                let row_top = card.y + ER_HEADER_HEIGHT + row as i32 * ER_ROW_HEIGHT;
                if row % 2 == 1 {
                    prims.push(CanvasPrimitive::Rect {
                        rect: CanvasRect {
                            x: card.x + 1,
                            y: row_top,
                            width: card.width - 2,
                            height: ER_ROW_HEIGHT,
                        },
                        fill: Some(ER_ROW_STRIPE),
                        stroke: None,
                        stroke_width: 0,
                    });
                }
                let is_fk = table
                    .foreign_keys
                    .iter()
                    .any(|fk| fk.from_col.eq_ignore_ascii_case(&col.name));
                let text_y = row_top + ER_TEXT_INSET_ROW;
                let (badge, badge_color) = if col.is_pk {
                    (Some("PK"), ER_PK)
                } else if is_fk {
                    (Some("FK"), ER_FK)
                } else {
                    (None, ER_COLUMN_TEXT)
                };
                if let Some(badge) = badge {
                    prims.push(CanvasPrimitive::Text {
                        pos: (card.x + ER_CARD_PAD, text_y),
                        text: badge.to_string(),
                        color: badge_color,
                        size: ER_BADGE_FONT,
                    });
                }
                prims.push(CanvasPrimitive::Text {
                    pos: (card.x + ER_CARD_PAD + ER_BADGE_WIDTH, text_y),
                    text: col.name.clone(),
                    color: if badge.is_some() {
                        badge_color
                    } else {
                        ER_COLUMN_TEXT
                    },
                    size: ER_COLUMN_FONT,
                });
                let type_width = er_text_width(&col.data_type, ER_TYPE_FONT);
                prims.push(CanvasPrimitive::Text {
                    pos: (card.x + card.width - ER_CARD_PAD - type_width, text_y),
                    text: col.data_type.clone(),
                    color: ER_TYPE_TEXT,
                    size: ER_TYPE_FONT,
                });
            }
        }

        // Arrowheads last so they sit on top of the referenced card's edge.
        for points in &layout.routes {
            let (Some(&tip), Some(&before)) = (points.last(), points.get(points.len() - 2)) else {
                continue;
            };
            let dir = if before.0 <= tip.0 { -1 } else { 1 };
            for dy in [-5, 5] {
                prims.push(CanvasPrimitive::Line {
                    from: (tip.0 + dir * 8, tip.1 + dy),
                    to: tip,
                    color: ER_CONNECTOR,
                    width: 2,
                });
            }
            // Crow's-foot "many" mark on the child (FK) end.
            let start = points[0];
            let next = points[1];
            let out = if next.0 >= start.0 { 1 } else { -1 };
            for dy in [-5, 5] {
                prims.push(CanvasPrimitive::Line {
                    from: (start.0 + out * 8, start.1),
                    to: (start.0, start.1 + dy),
                    color: ER_CONNECTOR,
                    width: 1,
                });
            }
        }

        scene
    }

    /// Generates Mermaid ER diagram text.
    #[allow(dead_code)]
    pub fn generate_mermaid_diagram(&self) -> String {
        let mut out = String::from("erDiagram\n");
        for name in &self.table_order {
            if let Some(table) = self.tables.get(&name.to_lowercase()) {
                let safe_name = table
                    .name
                    .replace(' ', "_")
                    .replace(['[', ']', '"', '`'], "");
                out.push_str(&format!("    {safe_name} {{\n"));
                for col in &table.columns {
                    let safe_col = col.name.replace(' ', "_").replace(['[', ']', '"', '`'], "");
                    let pk_str = if col.is_pk { " PK" } else { "" };
                    out.push_str(&format!(
                        "        {} {}{}\n",
                        col.data_type, safe_col, pk_str
                    ));
                }
                out.push_str("    }\n");
                for fk in &table.foreign_keys {
                    let safe_target = fk
                        .to_table
                        .replace(' ', "_")
                        .replace(['[', ']', '"', '`'], "");
                    out.push_str(&format!(
                        "    {safe_target} ||--o{{ {safe_name} : references\n"
                    ));
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Canvas ER diagram layout (B-1372 follow-up: whole schema, no ASCII stack).
// ---------------------------------------------------------------------------

/// Outer margin; also the routing gutter for same-column connectors.
const ER_GUTTER: i32 = 28;
/// Gap between card columns, where most connectors run side by side.
const ER_COL_GAP: i32 = 48;
/// Gap between card rows (routing gutter for connectors that change row).
const ER_ROW_GAP: i32 = 30;
const ER_TITLE_HEIGHT: i32 = 46;
const ER_HEADER_HEIGHT: i32 = 24;
const ER_ROW_HEIGHT: i32 = 20;
const ER_CARD_PAD: i32 = 8;
const ER_BADGE_WIDTH: i32 = 20;
const ER_MIN_CARD_WIDTH: i32 = 140;
const ER_HEADER_FONT: u8 = 11;
const ER_COLUMN_FONT: u8 = 10;
const ER_TYPE_FONT: u8 = 9;
const ER_BADGE_FONT: u8 = 8;
/// Top of the text inside a header / row band. A canvas text position is
/// the top-left of the text box on every backend (GTK and Web used to treat
/// it as the baseline, which put the r6b Linux card titles at the top edge
/// of their header bars), so these centre the glyphs in the band.
const ER_TEXT_INSET_HEADER: i32 = 6;
const ER_TEXT_INSET_ROW: i32 = 4;
/// Top of the diagram title and its subtitle line. The title is 16 px tall,
/// so the subtitle starts below its descenders (r6b Windows: they touched).
const ER_TITLE_TOP: i32 = 10;
const ER_SUBTITLE_TOP: i32 = 32;
/// Spacing between parallel connectors that share a gutter.
const ER_LANE_STEP: i32 = 6;

const ER_BACKGROUND: Color = Color::rgb(0xF1, 0xF4, 0xF8);
const ER_BACKGROUND_STROKE: Color = Color::rgb(0xD5, 0xDC, 0xE5);
const ER_TITLE: Color = Color::rgb(0x1F, 0x2A, 0x37);
const ER_SUBTITLE: Color = Color::rgb(0x5B, 0x67, 0x78);
const ER_SHADOW: Color = Color::rgb(0xD9, 0xDF, 0xE7);
const ER_CARD_BODY: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const ER_ROW_STRIPE: Color = Color::rgb(0xF6, 0xF8, 0xFB);
const ER_CARD_STROKE: Color = Color::rgb(0xB8, 0xC2, 0xCF);
const ER_SELECTED_STROKE: Color = Color::rgb(0xE0, 0x8A, 0x1E);
const ER_HEADER_TEXT: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const ER_COLUMN_TEXT: Color = Color::rgb(0x2B, 0x33, 0x40);
const ER_TYPE_TEXT: Color = Color::rgb(0x8A, 0x94, 0xA3);
const ER_PK: Color = Color::rgb(0xB7, 0x79, 0x1F);
const ER_FK: Color = Color::rgb(0x2E, 0x6F, 0xB5);
const ER_CONNECTOR: Color = Color::rgb(0x5C, 0x7C, 0xA3);
/// Muted header colours, cycled so neighbouring tables stay distinguishable.
const ER_HEADER_PALETTE: [Color; 6] = [
    Color::rgb(0x3E, 0x6A, 0x9E),
    Color::rgb(0x3C, 0x8C, 0x7C),
    Color::rgb(0x8A, 0x5C, 0x9E),
    Color::rgb(0xB0, 0x6A, 0x3B),
    Color::rgb(0x5A, 0x7D, 0x3A),
    Color::rgb(0x9E, 0x4B, 0x5E),
];

/// Approximate rendered width of `text` at a font size (no text metrics are
/// available while building a scene, so this errs on the wide side).
fn er_text_width(text: &str, size: u8) -> i32 {
    let per_char = f32::from(size) * 0.62;
    (text.chars().count() as f32 * per_char).ceil() as i32
}

/// One table card placed on the diagram grid.
#[derive(Debug, Clone)]
struct ErCard {
    /// Lower-cased table key into `Database::tables`.
    key: String,
    row: usize,
    col: usize,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// One foreign-key edge between two placed cards.
#[derive(Debug, Clone, Copy)]
struct ErEdge {
    child: usize,
    child_row: usize,
    parent: usize,
    parent_row: usize,
}

/// Computed grid layout for [`Database::generate_schema_diagram_scene`].
#[derive(Debug, Clone)]
struct ErDiagramLayout {
    cards: Vec<ErCard>,
    edges: Vec<ErEdge>,
    routes: Vec<Vec<(i32, i32)>>,
    col_x: Vec<i32>,
    col_width: Vec<i32>,
    row_y: Vec<i32>,
    row_height: Vec<i32>,
    width: i32,
    height: i32,
}

impl ErDiagramLayout {
    /// Grid columns for a schema of `tables` tables: one column for tiny
    /// schemas, two for typical ones (the sample's six tables fit as 2×3 in
    /// the widened schema pane), three once it gets large.
    fn columns_for(tables: usize) -> usize {
        match tables {
            0..=2 => tables.max(1),
            3..=8 => 2,
            _ => 3,
        }
    }

    fn compute(db: &Database) -> Self {
        let keys: Vec<String> = db
            .table_order
            .iter()
            .map(|name| name.to_lowercase())
            .filter(|key| db.tables.contains_key(key))
            .collect();
        let cols = Self::columns_for(keys.len());
        // Stable topological levels: only already placed parents influence a
        // level. A cycle is broken at its first remaining node, without losing
        // any of its edges. Isolates are packed after the connected graph.
        let parents: Vec<Vec<usize>> = keys
            .iter()
            .map(|key| {
                db.tables[key]
                    .foreign_keys
                    .iter()
                    .filter_map(|fk| {
                        keys.iter()
                            .position(|key| key.eq_ignore_ascii_case(&fk.to_table))
                    })
                    .collect()
            })
            .collect();
        let connected: Vec<bool> = (0..keys.len())
            .map(|i| !parents[i].is_empty() || parents.iter().any(|p| p.contains(&i)))
            .collect();
        let mut cells = vec![None; keys.len()];
        let mut remaining: Vec<usize> = (0..keys.len()).filter(|&i| connected[i]).collect();
        let mut grid_row: usize = 0;
        while !remaining.is_empty() {
            let mut level: Vec<usize> = remaining
                .iter()
                .copied()
                .filter(|&i| parents[i].iter().all(|&p| cells[p].is_some()))
                .collect();
            if level.is_empty() {
                level.push(remaining[0]);
            }
            let barycenter = |i: usize| {
                let columns: Vec<usize> = parents[i]
                    .iter()
                    .filter_map(|&p| cells[p].map(|(_, col)| col))
                    .collect();
                if columns.is_empty() {
                    i as f64
                } else {
                    columns.iter().sum::<usize>() as f64 / columns.len() as f64
                }
            };
            let centers: Vec<f64> = (0..keys.len()).map(barycenter).collect();
            level.sort_by(|&a, &b| centers[a].total_cmp(&centers[b]).then(a.cmp(&b)));
            for chunk in level.chunks(cols) {
                let mut free: Vec<usize> = (0..cols).collect();
                for &i in chunk {
                    let preferred = centers[i];
                    let slot = *free
                        .iter()
                        .min_by(|&&a, &&b| {
                            (a as f64 - preferred)
                                .abs()
                                .total_cmp(&(b as f64 - preferred).abs())
                                .then(a.cmp(&b))
                        })
                        .unwrap();
                    cells[i] = Some((grid_row, slot));
                    free.retain(|&col| col != slot);
                }
                grid_row += 1;
            }
            remaining.retain(|i| !level.contains(i));
        }
        let mut next_cell = 0;
        for i in 0..keys.len() {
            if !connected[i] {
                // Do not put isolates ahead of a graph level; fill holes in its
                // last row first, then append rows as needed.
                next_cell = next_cell.max(grid_row.saturating_sub(1) * cols);
                while cells
                    .iter()
                    .flatten()
                    .any(|&(r, c)| r * cols + c == next_cell)
                {
                    next_cell += 1;
                }
                cells[i] = Some((next_cell / cols, next_cell % cols));
            }
        }
        let rows = cells
            .iter()
            .flatten()
            .map(|&(r, _)| r + 1)
            .max()
            .unwrap_or(1);

        let mut cards: Vec<ErCard> = keys
            .iter()
            .enumerate()
            .map(|(index, key)| {
                let table = &db.tables[key];
                let header = er_text_width(&table.name, ER_HEADER_FONT) + 2 * ER_CARD_PAD;
                let body = table
                    .columns
                    .iter()
                    .map(|c| {
                        ER_CARD_PAD
                            + ER_BADGE_WIDTH
                            + er_text_width(&c.name, ER_COLUMN_FONT)
                            + 14
                            + er_text_width(&c.data_type, ER_TYPE_FONT)
                            + ER_CARD_PAD
                    })
                    .max()
                    .unwrap_or(0);
                ErCard {
                    key: key.clone(),
                    row: cells[index].unwrap().0,
                    col: cells[index].unwrap().1,
                    x: 0,
                    y: 0,
                    width: header.max(body).max(ER_MIN_CARD_WIDTH),
                    height: ER_HEADER_HEIGHT
                        + table.columns.len().max(1) as i32 * ER_ROW_HEIGHT
                        + 4,
                }
            })
            .collect();

        let mut col_width = vec![0; cols];
        let mut row_height = vec![0; rows];
        for card in &cards {
            col_width[card.col] = col_width[card.col].max(card.width);
            row_height[card.row] = row_height[card.row].max(card.height);
        }
        let mut col_x = Vec::with_capacity(cols);
        let mut x = ER_GUTTER;
        for w in &col_width {
            col_x.push(x);
            x += w + ER_COL_GAP;
        }
        let width = x - ER_COL_GAP + ER_GUTTER;
        let mut row_y = Vec::with_capacity(rows);
        let mut y = ER_TITLE_HEIGHT + ER_ROW_GAP;
        for h in &row_height {
            row_y.push(y);
            y += h + ER_ROW_GAP;
        }
        let height = y;
        for card in &mut cards {
            card.x = col_x[card.col];
            card.y = row_y[card.row];
            // Cards in a column share its width so connectors line up.
            card.width = col_width[card.col];
        }

        let index_of: HashMap<&str, usize> = cards
            .iter()
            .enumerate()
            .map(|(i, c)| (c.key.as_str(), i))
            .collect();
        let mut edges = Vec::new();
        for (child, card) in cards.iter().enumerate() {
            let table = &db.tables[&card.key];
            for fk in &table.foreign_keys {
                let parent_key = fk.to_table.to_lowercase();
                let Some(&parent) = index_of.get(parent_key.as_str()) else {
                    continue;
                };
                let child_row = table.find_col_index(&fk.from_col).unwrap_or(0);
                let parent_row = db.tables[&parent_key]
                    .find_col_index(&fk.to_col)
                    .unwrap_or(0);
                edges.push(ErEdge {
                    child,
                    child_row,
                    parent,
                    parent_row,
                });
            }
        }

        let mut layout = Self {
            cards,
            edges,
            routes: Vec::new(),
            col_x,
            col_width,
            row_y,
            row_height,
            width,
            height,
        };
        layout.routes = layout.route_edges();
        layout
    }

    /// Centre x of the vertical gutter left of grid column `g`
    /// (`g == cols` is the right margin).
    fn gutter_x(&self, g: usize) -> i32 {
        if g == 0 {
            ER_GUTTER / 2
        } else if g == self.col_x.len() {
            self.col_x[g - 1] + self.col_width[g - 1] + ER_GUTTER / 2
        } else {
            self.col_x[g - 1] + self.col_width[g - 1] + ER_COL_GAP / 2
        }
    }

    /// Centre y of the horizontal gutter above grid row `r`
    /// (`r == rows` is the bottom margin).
    fn gutter_y(&self, r: usize) -> i32 {
        if r == 0 {
            self.row_y[0] - ER_ROW_GAP / 2
        } else {
            self.row_y[r - 1] + self.row_height[r - 1] + ER_ROW_GAP / 2
        }
    }

    fn row_center(card: &ErCard, row: usize) -> i32 {
        card.y + ER_HEADER_HEIGHT + row as i32 * ER_ROW_HEIGHT + ER_ROW_HEIGHT / 2
    }

    /// Routes are computed together, deepest children first. Each relationship
    /// owns its complete path: neither shared trunks nor crossings are treated
    /// as a valid shortcut. Try both ports and row gutters, not just lane offsets
    /// in a single gutter (alternating ports cannot be untangled that way).
    fn route_edges(&self) -> Vec<Vec<(i32, i32)>> {
        let mut order: Vec<usize> = (0..self.edges.len()).collect();
        order.sort_by_key(|&i| {
            let e = &self.edges[i];
            (
                std::cmp::Reverse(self.cards[e.child].row),
                self.cards[e.child].col != self.cards[e.parent].col,
                i,
            )
        });
        let mut routes: Vec<Vec<(i32, i32)>> = vec![Vec::new(); self.edges.len()];
        for i in order {
            let edge = &self.edges[i];
            let child = &self.cards[edge.child];
            let parent = &self.cards[edge.parent];
            let mut best = None;
            for child_right in [false, true] {
                for parent_right in [false, true] {
                    let cg = child.col + usize::from(child_right);
                    let pg = parent.col + usize::from(parent_right);
                    let start = (
                        child.x + if child_right { child.width } else { 0 },
                        self.port_y(i, false),
                    );
                    let end = (
                        parent.x + if parent_right { parent.width } else { 0 },
                        self.port_y(i, true),
                    );
                    for co in [0, -1, 1, -2, 2] {
                        for po in [0, -1, 1, -2, 2] {
                            let lane = |g, offset| self.gutter_x(g) + offset * ER_LANE_STEP / 2;
                            let cx = lane(cg, co);
                            let px = lane(pg, po);
                            // None is a straight vertical lane; other candidates
                            // change sides in an empty horizontal row gutter.
                            for row in std::iter::once(None).chain(
                                (0..=self.row_y.len())
                                    .flat_map(|r| [0, -1, 1].map(|offset| Some((r, offset)))),
                            ) {
                                let mut path = vec![start, (cx, start.1)];
                                if let Some((row, offset)) = row {
                                    let y = self.gutter_y(row) + offset * ER_LANE_STEP;
                                    path.extend([(cx, y), (px, y), (px, end.1)]);
                                } else if cx == px {
                                    path.push((px, end.1));
                                } else {
                                    continue;
                                }
                                path.push(end);
                                path.dedup();
                                // Reject a folded-back or self-intersecting
                                // candidate (including a zero-length self FK).
                                if path.windows(3).any(|p| {
                                    (p[1].0 - p[0].0) * (p[2].0 - p[1].0)
                                        + (p[1].1 - p[0].1) * (p[2].1 - p[1].1)
                                        < 0
                                }) || path.windows(2).enumerate().any(|(j, a)| {
                                    path.windows(2)
                                        .skip(j + 2)
                                        .any(|b| Self::segments_conflict(a[0], a[1], b[0], b[1]))
                                }) {
                                    continue;
                                }
                                if path.windows(2).any(|s| {
                                    self.cards
                                        .iter()
                                        .any(|card| Self::crosses_card(s[0], s[1], card))
                                }) {
                                    continue;
                                }
                                let conflicts = routes
                                    .iter()
                                    .flat_map(|p| p.windows(2))
                                    .map(|a| {
                                        path.windows(2)
                                            .filter(|b| {
                                                Self::segments_conflict(a[0], a[1], b[0], b[1])
                                            })
                                            .count()
                                    })
                                    .sum::<usize>();
                                let length: i32 = path
                                    .windows(2)
                                    .map(|p| (p[0].0 - p[1].0).abs() + (p[0].1 - p[1].1).abs())
                                    .sum();
                                // Prefer the outside for same-column edges. If
                                // two ports interleave, allow one short detour
                                // around the card rather than an X in the margin.
                                let preferred_right = child.col + 1 == self.col_x.len();
                                let side_cost = if child.col == parent.col {
                                    i32::from(child_right != preferred_right) * 20
                                        + i32::from(parent_right != preferred_right) * 1000
                                } else {
                                    0
                                };
                                let score = (conflicts, length + side_cost + path.len() as i32 * 4);
                                if best.as_ref().is_none_or(|(old, _)| score < *old) {
                                    best = Some((score, path));
                                }
                            }
                        }
                    }
                }
            }
            // Non-planar schemas cannot have a crossing-free embedding. Retain
            // every FK, choosing the least-conflicting card-safe path instead.
            routes[i] = best.expect("outer gutters provide a card-safe route").1;
        }
        routes
    }

    fn crosses_card(a: (i32, i32), b: (i32, i32), c: &ErCard) -> bool {
        if a.0 == b.0 {
            a.0 > c.x && a.0 < c.x + c.width && a.1.min(b.1) < c.y + c.height && a.1.max(b.1) > c.y
        } else {
            a.1 > c.y && a.1 < c.y + c.height && a.0.min(b.0) < c.x + c.width && a.0.max(b.0) > c.x
        }
    }

    /// Includes touching and collinear overlap, not only proper X crossings.
    fn segments_conflict(a: (i32, i32), b: (i32, i32), c: (i32, i32), d: (i32, i32)) -> bool {
        let overlaps =
            |a: i32, b: i32, c: i32, d: i32| a.min(b) <= c.max(d) && c.min(d) <= a.max(b);
        if a.0 == b.0 && c.0 == d.0 {
            a.0 == c.0 && overlaps(a.1, b.1, c.1, d.1)
        } else if a.1 == b.1 && c.1 == d.1 {
            a.1 == c.1 && overlaps(a.0, b.0, c.0, d.0)
        } else if a.0 == b.0 {
            overlaps(a.1, b.1, c.1, c.1) && overlaps(c.0, d.0, a.0, a.0)
        } else {
            Self::segments_conflict(c, d, a, b)
        }
    }

    /// Separate ports within a key's row when several FKs reference it, rather
    /// than letting their final horizontal segments merge into a shared trunk.
    fn port_y(&self, index: usize, parent: bool) -> i32 {
        let endpoint = |e: &ErEdge| {
            if parent {
                (e.parent, e.parent_row)
            } else {
                (e.child, e.child_row)
            }
        };
        let (card, row) = endpoint(&self.edges[index]);
        let peers: Vec<usize> = (0..self.edges.len())
            .filter(|&i| endpoint(&self.edges[i]) == (card, row))
            .collect();
        let rank = peers.iter().position(|&i| i == index).unwrap() as i32;
        let offset = if peers.len() > 1 {
            -4 + rank * 8 / (peers.len() - 1) as i32
        } else {
            0
        };
        Self::row_center(&self.cards[card], row) + offset
    }
}

/// Errors returned by the query engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlError {
    ReadOnlyViolation(String),
    SyntaxError(String),
    TableNotFound(String),
    ColumnNotFound(String),
    #[allow(dead_code)]
    ExecutionError(String),
    Cancelled,
}

impl std::fmt::Display for SqlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SqlError::ReadOnlyViolation(msg) => write!(f, "Read-only violation: {msg}"),
            SqlError::SyntaxError(msg) => write!(f, "SQL syntax error: {msg}"),
            SqlError::TableNotFound(table) => write!(f, "Table '{table}' not found"),
            SqlError::ColumnNotFound(col) => write!(f, "Column '{col}' not found"),
            SqlError::ExecutionError(msg) => write!(f, "Execution error: {msg}"),
            SqlError::Cancelled => write!(f, "Query execution was cancelled"),
        }
    }
}

impl std::error::Error for SqlError {}

/// Result of executing a read-only query.
#[derive(Debug, Clone)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<SqlValue>>,
    pub execution_duration: Duration,
    pub total_matched_rows: usize,
    pub is_capped: bool,
}

impl QueryResult {
    pub fn empty() -> Self {
        Self {
            columns: Vec::new(),
            rows: Vec::new(),
            execution_duration: Duration::ZERO,
            total_matched_rows: 0,
            is_capped: false,
        }
    }
}

/// Strips enclosing quotes, backticks, or square brackets from tricky SQL identifiers.
pub fn unquote_identifier(name: &str) -> &str {
    let s = name.trim();
    if (s.starts_with('"') && s.ends_with('"'))
        || (s.starts_with('`') && s.ends_with('`'))
        || (s.starts_with('\'') && s.ends_with('\''))
        || (s.starts_with('[') && s.ends_with(']'))
    {
        if s.len() >= 2 {
            &s[1..s.len() - 1]
        } else {
            s
        }
    } else {
        s
    }
}

/// Splits SQL text by semicolons that occur outside of single quotes, double quotes,
/// backticks, or square brackets (B-1472).
pub fn split_statements(sql: &str) -> Vec<&str> {
    let mut stmts = Vec::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut in_bracket = false;
    let mut start = 0;

    for (idx, ch) in sql.char_indices() {
        match ch {
            '\'' if !in_double && !in_backtick && !in_bracket => in_single = !in_single,
            '"' if !in_single && !in_backtick && !in_bracket => in_double = !in_double,
            '`' if !in_single && !in_double && !in_bracket => in_backtick = !in_backtick,
            '[' if !in_single && !in_double && !in_backtick => in_bracket = true,
            ']' if in_bracket => in_bracket = false,
            ';' if !in_single && !in_double && !in_backtick && !in_bracket => {
                let stmt = sql[start..idx].trim();
                if !stmt.is_empty() {
                    stmts.push(stmt);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start < sql.len() {
        let stmt = sql[start..].trim();
        if !stmt.is_empty() {
            stmts.push(stmt);
        }
    }
    stmts
}

/// Checks whether a single SQL statement starts with a forbidden mutating keyword.
fn check_single_statement_mutation(stmt: &str) -> Result<(), SqlError> {
    let trimmed = stmt.trim();
    let first_word = trimmed
        .split(|c: char| c.is_whitespace() || c == ';' || c == '(')
        .next()
        .unwrap_or("")
        .to_uppercase();

    match first_word.as_str() {
        "INSERT" | "UPDATE" | "DELETE" | "DROP" | "ALTER" | "CREATE" | "REPLACE" | "TRUNCATE"
        | "VACUUM" | "ATTACH" | "DETACH" | "BEGIN" | "COMMIT" | "ROLLBACK" | "REINDEX" => {
            Err(SqlError::ReadOnlyViolation(format!(
                "Mutation statement '{first_word}' is forbidden in read-only mode"
            )))
        }
        _ => Ok(()),
    }
}

/// Checks whether any statement in a query starts with a forbidden mutating keyword (B-1472).
pub fn check_mutation_forbidden(sql: &str) -> Result<(), SqlError> {
    let statements = split_statements(sql);
    if statements.is_empty() {
        return check_single_statement_mutation(sql);
    }
    for stmt in statements {
        check_single_statement_mutation(stmt)?;
    }
    Ok(())
}

/// The query time screenshot mode reports, so a captured status line reads
/// the same on every run.
pub const SCREENSHOT_EXECUTION_DURATION: Duration = Duration::from_micros(85);

/// The duration a query reports: its measured time, or
/// [`SCREENSHOT_EXECUTION_DURATION`] under `NATIVE_GUI_SCREENSHOT_MODE`.
fn reported_execution_duration(start_time: Instant) -> Duration {
    execution_duration_for(
        std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some(),
        start_time.elapsed(),
    )
}

fn execution_duration_for(screenshot_mode: bool, measured: Duration) -> Duration {
    if screenshot_mode {
        SCREENSHOT_EXECUTION_DURATION
    } else {
        measured
    }
}

/// Formats execution duration human-readably, avoiding misleading 0.00ns display (B-1472).
pub fn format_execution_duration(d: Duration) -> String {
    let effective = d.max(Duration::from_micros(1));
    format!("{:.2?}", effective)
}

/// Executes a SQL query against the database with bounded output and optional cancellation.
pub fn execute_query(
    db: &Database,
    sql: &str,
    cancel_token: Option<&AtomicBool>,
    result_cap: Option<usize>,
) -> Result<QueryResult, SqlError> {
    let start_time = Instant::now();

    // Check cancellation
    if let Some(token) = cancel_token {
        if token.load(Ordering::Relaxed) {
            return Err(SqlError::Cancelled);
        }
    }

    // Enforce read-only constraint on all statements in the input (B-1472)
    check_mutation_forbidden(sql)?;

    let statements = split_statements(sql);
    if statements.is_empty() {
        return Ok(QueryResult::empty());
    }

    // Refuse multiple non-empty statements: only one statement can run at a time (B-1472)
    if statements.len() > 1 {
        return Err(SqlError::SyntaxError(
            "Only one statement can run at a time".into(),
        ));
    }

    let trimmed = statements[0];
    let upper = trimmed.to_uppercase();

    // 1. Handle PRAGMA commands
    if upper.starts_with("PRAGMA") {
        return execute_pragma(db, trimmed, start_time);
    }

    // 2. Handle SELECT statements
    if upper.starts_with("SELECT") {
        return execute_select(db, trimmed, cancel_token, result_cap, start_time);
    }

    Err(SqlError::SyntaxError(format!(
        "Unsupported SQL statement: '{}'",
        trimmed
    )))
}

fn execute_pragma(db: &Database, sql: &str, start_time: Instant) -> Result<QueryResult, SqlError> {
    let rest = sql[6..].trim(); // after "PRAGMA"
    let upper_rest = rest.to_uppercase();

    if upper_rest.starts_with("DATABASE_LIST") {
        let columns = vec!["seq".into(), "name".into(), "file".into()];
        let rows = vec![vec![
            SqlValue::Integer(0),
            SqlValue::Text(db.name.clone()),
            SqlValue::Text(
                db.file_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| ":memory:".into()),
            ),
        ]];
        return Ok(QueryResult {
            columns,
            rows,
            execution_duration: reported_execution_duration(start_time),
            total_matched_rows: 1,
            is_capped: false,
        });
    }

    if upper_rest.starts_with("TABLE_INFO") {
        let table_arg = extract_pragma_argument(rest)?;
        let Some(table) = db.get_table(&table_arg) else {
            return Err(SqlError::TableNotFound(table_arg));
        };
        let columns = vec![
            "cid".into(),
            "name".into(),
            "type".into(),
            "notnull".into(),
            "dflt_value".into(),
            "pk".into(),
        ];
        let mut rows = Vec::new();
        for (i, col) in table.columns.iter().enumerate() {
            rows.push(vec![
                SqlValue::Integer(i as i64),
                SqlValue::Text(col.name.clone()),
                SqlValue::Text(col.data_type.clone()),
                SqlValue::Integer(if col.not_null { 1 } else { 0 }),
                match &col.default_value {
                    Some(v) => SqlValue::Text(v.clone()),
                    None => SqlValue::Null,
                },
                SqlValue::Integer(if col.is_pk { 1 } else { 0 }),
            ]);
        }
        let total = rows.len();
        return Ok(QueryResult {
            columns,
            rows,
            execution_duration: reported_execution_duration(start_time),
            total_matched_rows: total,
            is_capped: false,
        });
    }

    if upper_rest.starts_with("FOREIGN_KEY_LIST") {
        let table_arg = extract_pragma_argument(rest)?;
        let Some(table) = db.get_table(&table_arg) else {
            return Err(SqlError::TableNotFound(table_arg));
        };
        let columns = vec![
            "id".into(),
            "seq".into(),
            "table".into(),
            "from".into(),
            "to".into(),
            "on_update".into(),
            "on_delete".into(),
            "match".into(),
        ];
        let mut rows = Vec::new();
        for (i, fk) in table.foreign_keys.iter().enumerate() {
            rows.push(vec![
                SqlValue::Integer(i as i64),
                SqlValue::Integer(0),
                SqlValue::Text(fk.to_table.clone()),
                SqlValue::Text(fk.from_col.clone()),
                SqlValue::Text(fk.to_col.clone()),
                SqlValue::Text("NO ACTION".into()),
                SqlValue::Text("NO ACTION".into()),
                SqlValue::Text("NONE".into()),
            ]);
        }
        let total = rows.len();
        return Ok(QueryResult {
            columns,
            rows,
            execution_duration: reported_execution_duration(start_time),
            total_matched_rows: total,
            is_capped: false,
        });
    }

    Err(SqlError::SyntaxError(format!(
        "Unsupported PRAGMA: '{sql}'"
    )))
}

fn extract_pragma_argument(pragma_expr: &str) -> Result<String, SqlError> {
    if let Some(open) = pragma_expr.find('(') {
        if let Some(close) = pragma_expr.rfind(')') {
            let arg = &pragma_expr[open + 1..close].trim();
            return Ok(unquote_identifier(arg).to_string());
        }
    }
    // Also support "PRAGMA table_info = name"
    if let Some(eq) = pragma_expr.find('=') {
        let arg = &pragma_expr[eq + 1..].trim();
        return Ok(unquote_identifier(arg).to_string());
    }
    Err(SqlError::SyntaxError(format!(
        "Missing argument in '{pragma_expr}'"
    )))
}

/// Select query components.
struct SelectStatement {
    columns: Vec<String>,
    from_table: String,
    join: Option<JoinClause>,
    where_clause: Option<String>,
    order_by: Option<(String, bool)>, // (col_name, ascending)
    limit: Option<usize>,
    offset: Option<usize>,
}

struct JoinClause {
    target_table: String,
    left_col: String,
    right_col: String,
}

fn parse_select(sql: &str) -> Result<SelectStatement, SqlError> {
    let tokens = tokenize_sql(sql);
    let mut i = 0;

    if tokens.get(i).map(|s| s.to_uppercase()) != Some("SELECT".into()) {
        return Err(SqlError::SyntaxError("Expected SELECT".into()));
    }
    i += 1;

    // Optional DISTINCT
    if tokens.get(i).map(|s| s.to_uppercase()) == Some("DISTINCT".into()) {
        i += 1;
    }

    // Parse columns until FROM
    let mut columns = Vec::new();
    let mut col_buf = String::new();
    while i < tokens.len() && tokens[i].to_uppercase() != "FROM" {
        if tokens[i] == "," {
            if !col_buf.trim().is_empty() {
                columns.push(col_buf.trim().to_string());
                col_buf.clear();
            }
        } else {
            let tok = &tokens[i];
            if tok == "(" || tok == ")" || col_buf.ends_with('(') {
                col_buf.push_str(tok);
            } else {
                if !col_buf.is_empty() {
                    col_buf.push(' ');
                }
                col_buf.push_str(tok);
            }
        }
        i += 1;
    }
    if !col_buf.trim().is_empty() {
        columns.push(col_buf.trim().to_string());
    }
    if columns.is_empty() {
        return Err(SqlError::SyntaxError(
            "No columns specified in SELECT".into(),
        ));
    }

    if tokens.get(i).map(|s| s.to_uppercase()) != Some("FROM".into()) {
        return Err(SqlError::SyntaxError("Expected FROM clause".into()));
    }
    i += 1;

    if i >= tokens.len() {
        return Err(SqlError::SyntaxError(
            "Expected table name after FROM".into(),
        ));
    }
    let from_table = tokens[i].clone();
    i += 1;

    // Optional JOIN
    let mut join = None;
    if i < tokens.len()
        && (tokens[i].to_uppercase() == "JOIN"
            || (tokens[i].to_uppercase() == "INNER"
                && tokens.get(i + 1).map(|s| s.to_uppercase()) == Some("JOIN".into()))
            || (tokens[i].to_uppercase() == "LEFT"
                && tokens.get(i + 1).map(|s| s.to_uppercase()) == Some("JOIN".into())))
    {
        if tokens[i].to_uppercase() == "INNER" || tokens[i].to_uppercase() == "LEFT" {
            i += 2;
        } else {
            i += 1;
        }
        if i >= tokens.len() {
            return Err(SqlError::SyntaxError(
                "Expected table name after JOIN".into(),
            ));
        }
        let target_table = tokens[i].clone();
        i += 1;

        if tokens.get(i).map(|s| s.to_uppercase()) != Some("ON".into()) {
            return Err(SqlError::SyntaxError("Expected ON after JOIN table".into()));
        }
        i += 1;

        // Condition e.g. "orders.user_id = users.id"
        let mut cond_tokens = Vec::new();
        while i < tokens.len()
            && !["WHERE", "ORDER", "LIMIT"].contains(&tokens[i].to_uppercase().as_str())
        {
            cond_tokens.push(tokens[i].clone());
            i += 1;
        }
        let cond_str = cond_tokens.join(" ");
        if let Some(eq_idx) = cond_str.find('=') {
            let left = cond_str[..eq_idx].trim().to_string();
            let right = cond_str[eq_idx + 1..].trim().to_string();
            join = Some(JoinClause {
                target_table,
                left_col: left,
                right_col: right,
            });
        }
    }

    // Optional WHERE
    let mut where_clause = None;
    if i < tokens.len() && tokens[i].to_uppercase() == "WHERE" {
        i += 1;
        let mut where_tokens = Vec::new();
        while i < tokens.len() && !["ORDER", "LIMIT"].contains(&tokens[i].to_uppercase().as_str()) {
            where_tokens.push(tokens[i].clone());
            i += 1;
        }
        where_clause = Some(where_tokens.join(" "));
    }

    // Optional ORDER BY
    let mut order_by = None;
    if i < tokens.len()
        && tokens[i].to_uppercase() == "ORDER"
        && tokens.get(i + 1).map(|s| s.to_uppercase()) == Some("BY".into())
    {
        i += 2;
        if i < tokens.len() {
            let col = tokens[i].clone();
            i += 1;
            let mut asc = true;
            if i < tokens.len() && tokens[i].to_uppercase() == "DESC" {
                asc = false;
                i += 1;
            } else if i < tokens.len() && tokens[i].to_uppercase() == "ASC" {
                asc = true;
                i += 1;
            }
            order_by = Some((col, asc));
        }
    }

    // Optional LIMIT / OFFSET
    let mut limit = None;
    let mut offset = None;
    if i < tokens.len() && tokens[i].to_uppercase() == "LIMIT" {
        i += 1;
        if i < tokens.len() {
            if let Ok(n) = tokens[i].parse::<usize>() {
                limit = Some(n);
                i += 1;
            }
        }
        if i < tokens.len() && tokens[i].to_uppercase() == "OFFSET" {
            i += 1;
            if i < tokens.len() {
                if let Ok(n) = tokens[i].parse::<usize>() {
                    offset = Some(n);
                    i += 1;
                }
            }
        }
    }

    // Reject trailing unparsed tokens (B-1472)
    while i < tokens.len() && tokens[i] == ";" {
        i += 1;
    }
    if i < tokens.len() {
        return Err(SqlError::SyntaxError(format!(
            "Unexpected token '{}' after statement",
            tokens[i]
        )));
    }

    Ok(SelectStatement {
        columns,
        from_table,
        join,
        where_clause,
        order_by,
        limit,
        offset,
    })
}

fn tokenize_sql(sql: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = sql.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }

        // Bracketed identifier [col with space]
        if ch == '[' {
            let start = i;
            while i < chars.len() && chars[i] != ']' {
                i += 1;
            }
            if i < chars.len() {
                i += 1; // consume ']'
            }
            tokens.push(chars[start..i].iter().collect());
            continue;
        }

        // Quoted string or identifier "..." or `...` or '...'
        if ch == '"' || ch == '`' || ch == '\'' {
            let quote = ch;
            let start = i;
            i += 1;
            while i < chars.len() && chars[i] != quote {
                i += 1;
            }
            if i < chars.len() {
                i += 1; // consume closing quote
            }
            tokens.push(chars[start..i].iter().collect());
            continue;
        }

        // Single-character punctuation
        if ch == ',' || ch == '(' || ch == ')' || ch == ';' {
            tokens.push(ch.to_string());
            i += 1;
            continue;
        }

        // Multi-char operators: <=, >=, !=, <>
        if (ch == '<' || ch == '>' || ch == '!') && i + 1 < chars.len() {
            let next = chars[i + 1];
            if (ch == '<' && (next == '=' || next == '>'))
                || (ch == '>' && next == '=')
                || (ch == '!' && next == '=')
            {
                tokens.push(format!("{ch}{next}"));
                i += 2;
                continue;
            }
        }

        if ch == '=' || ch == '<' || ch == '>' {
            tokens.push(ch.to_string());
            i += 1;
            continue;
        }

        // Word or number
        let start = i;
        while i < chars.len()
            && !chars[i].is_whitespace()
            && ![
                '[', ']', '"', '`', '\'', ',', '(', ')', ';', '=', '<', '>', '!',
            ]
            .contains(&chars[i])
        {
            i += 1;
        }
        tokens.push(chars[start..i].iter().collect());
    }

    tokens
}

struct JoinedCol {
    table_name: String,
    col_name: String,
    #[allow(dead_code)]
    col_type: String,
    #[allow(dead_code)]
    source_table_index: usize, // 0 = main, 1 = join
    #[allow(dead_code)]
    source_col_index: usize,
}

fn execute_select(
    db: &Database,
    sql: &str,
    cancel_token: Option<&AtomicBool>,
    result_cap: Option<usize>,
    start_time: Instant,
) -> Result<QueryResult, SqlError> {
    let stmt = parse_select(sql)?;

    let Some(main_table) = db.get_table(&stmt.from_table) else {
        return Err(SqlError::TableNotFound(stmt.from_table));
    };

    // Construct unified row pool (handling JOIN if present)
    let mut schema_cols = Vec::new();
    for (idx, c) in main_table.columns.iter().enumerate() {
        schema_cols.push(JoinedCol {
            table_name: main_table.name.clone(),
            col_name: c.name.clone(),
            col_type: c.data_type.clone(),
            source_table_index: 0,
            source_col_index: idx,
        });
    }

    let join_table = if let Some(j) = &stmt.join {
        let t = db
            .get_table(&j.target_table)
            .ok_or_else(|| SqlError::TableNotFound(j.target_table.clone()))?;
        for (idx, c) in t.columns.iter().enumerate() {
            schema_cols.push(JoinedCol {
                table_name: t.name.clone(),
                col_name: c.name.clone(),
                col_type: c.data_type.clone(),
                source_table_index: 1,
                source_col_index: idx,
            });
        }
        Some(t)
    } else {
        None
    };

    // Combine rows according to join condition
    let mut combined_rows: Vec<Vec<SqlValue>> = Vec::new();
    if let (Some(join_t), Some(join_clause)) = (join_table, &stmt.join) {
        // Resolve join columns
        let left_parts: Vec<&str> = join_clause.left_col.split('.').collect();
        let right_parts: Vec<&str> = join_clause.right_col.split('.').collect();

        let (main_join_col, target_join_col) = if left_parts.first().map(|s| s.to_lowercase())
            == Some(main_table.name.to_lowercase())
        {
            (
                unquote_identifier(left_parts.get(1).unwrap_or(&left_parts[0])),
                unquote_identifier(right_parts.get(1).unwrap_or(&right_parts[0])),
            )
        } else {
            (
                unquote_identifier(right_parts.get(1).unwrap_or(&right_parts[0])),
                unquote_identifier(left_parts.get(1).unwrap_or(&left_parts[0])),
            )
        };

        let main_join_idx = main_table
            .find_col_index(main_join_col)
            .ok_or_else(|| SqlError::ColumnNotFound(main_join_col.to_string()))?;
        let target_join_idx = join_t
            .find_col_index(target_join_col)
            .ok_or_else(|| SqlError::ColumnNotFound(target_join_col.to_string()))?;

        for r1 in &main_table.rows {
            let val1 = &r1[main_join_idx];
            for r2 in &join_t.rows {
                let val2 = &r2[target_join_idx];
                if val1 == val2 && val1 != &SqlValue::Null {
                    let mut combined = r1.clone();
                    combined.extend(r2.clone());
                    combined_rows.push(combined);
                }
            }
        }
    } else {
        combined_rows = main_table.rows.clone();
    }

    // Apply WHERE clause filtering
    if let Some(where_expr) = &stmt.where_clause {
        let mut filtered = Vec::new();
        for row in combined_rows {
            if let Some(token) = cancel_token {
                if token.load(Ordering::Relaxed) {
                    return Err(SqlError::Cancelled);
                }
            }
            if evaluate_where(&row, &schema_cols, where_expr)? {
                filtered.push(row);
            }
        }
        combined_rows = filtered;
    }

    let total_matched = combined_rows.len();

    // Apply ORDER BY
    if let Some((order_col, asc)) = &stmt.order_by {
        let clean_order = unquote_identifier(order_col);
        let col_idx = find_joined_col_index(&schema_cols, clean_order)
            .ok_or_else(|| SqlError::ColumnNotFound(order_col.clone()))?;

        combined_rows.sort_by(|a, b| {
            let ord = a[col_idx].cmp(&b[col_idx]);
            if *asc {
                ord
            } else {
                ord.reverse()
            }
        });
    }

    // Apply OFFSET and LIMIT
    if let Some(off) = stmt.offset {
        if off < combined_rows.len() {
            combined_rows = combined_rows[off..].to_vec();
        } else {
            combined_rows.clear();
        }
    }
    if let Some(lim) = stmt.limit {
        if combined_rows.len() > lim {
            combined_rows.truncate(lim);
        }
    }

    // Check query result cap
    let mut is_capped = false;
    if let Some(cap) = result_cap {
        if combined_rows.len() > cap {
            combined_rows.truncate(cap);
            is_capped = true;
        }
    }

    // Project output columns
    let (output_cols, output_rows) = project_columns(&stmt.columns, &schema_cols, &combined_rows)?;

    let is_count_aggregate =
        stmt.columns.len() == 1 && parse_count_aggregate(&stmt.columns[0]).is_some();
    let total_matched = if is_count_aggregate {
        output_rows.len()
    } else {
        total_matched
    };

    Ok(QueryResult {
        columns: output_cols,
        rows: output_rows,
        execution_duration: reported_execution_duration(start_time),
        total_matched_rows: total_matched,
        is_capped,
    })
}

fn find_joined_col_index(cols: &[JoinedCol], name: &str) -> Option<usize> {
    let raw = name.to_lowercase();
    let clean = unquote_identifier(name).to_lowercase();
    if clean.contains('.') {
        let parts: Vec<&str> = clean.split('.').collect();
        if parts.len() == 2 {
            let table = parts[0];
            let col = parts[1];
            return cols.iter().position(|c| {
                let t_match = c.table_name.to_lowercase() == table
                    || unquote_identifier(&c.table_name).to_lowercase() == table;
                let c_match = c.col_name.to_lowercase() == col
                    || unquote_identifier(&c.col_name).to_lowercase() == col;
                t_match && c_match
            });
        }
    }
    cols.iter().position(|c| {
        let c_raw = c.col_name.to_lowercase();
        let c_clean = unquote_identifier(&c.col_name).to_lowercase();
        c_raw == raw || c_raw == clean || c_clean == clean || c_clean == raw
    })
}

fn evaluate_where(
    row: &[SqlValue],
    cols: &[JoinedCol],
    where_expr: &str,
) -> Result<bool, SqlError> {
    // Support OR splits
    let or_parts: Vec<&str> = where_expr.split(" OR ").collect();
    if or_parts.len() > 1 {
        for part in or_parts {
            if evaluate_where(row, cols, part)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }

    // Support AND splits
    let and_parts: Vec<&str> = where_expr.split(" AND ").collect();
    for part in and_parts {
        if !evaluate_single_condition(row, cols, part.trim())? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn evaluate_single_condition(
    row: &[SqlValue],
    cols: &[JoinedCol],
    cond: &str,
) -> Result<bool, SqlError> {
    let upper = cond.to_uppercase();

    // IS NULL / IS NOT NULL
    if upper.contains(" IS NOT NULL") {
        let col_name = cond[..upper.find(" IS NOT NULL").unwrap()].trim();
        let col_idx = find_joined_col_index(cols, col_name)
            .ok_or_else(|| SqlError::ColumnNotFound(col_name.to_string()))?;
        return Ok(row[col_idx] != SqlValue::Null);
    }
    if upper.contains(" IS NULL") {
        let col_name = cond[..upper.find(" IS NULL").unwrap()].trim();
        let col_idx = find_joined_col_index(cols, col_name)
            .ok_or_else(|| SqlError::ColumnNotFound(col_name.to_string()))?;
        return Ok(row[col_idx] == SqlValue::Null);
    }

    // LIKE
    if let Some(pos) = upper.find(" LIKE ") {
        let col_name = cond[..pos].trim();
        let pattern_raw = cond[pos + 6..].trim();
        let pattern = unquote_identifier(pattern_raw);
        let col_idx = find_joined_col_index(cols, col_name)
            .ok_or_else(|| SqlError::ColumnNotFound(col_name.to_string()))?;
        let text = row[col_idx].display_string();
        return Ok(match_like(&text, pattern));
    }

    // Operators: <=, >=, !=, <>, =, <, >
    let ops = ["<=", ">=", "!=", "<>", "=", "<", ">"];
    for op in ops {
        if let Some(pos) = cond.find(op) {
            let col_name = cond[..pos].trim();
            let val_raw = cond[pos + op.len()..].trim();
            let col_idx = find_joined_col_index(cols, col_name)
                .ok_or_else(|| SqlError::ColumnNotFound(col_name.to_string()))?;
            let row_val = &row[col_idx];
            let target_val = parse_literal(val_raw);

            let ord = row_val.cmp(&target_val);
            return Ok(match op {
                "=" => ord.is_eq(),
                "!=" | "<>" => !ord.is_eq(),
                "<" => ord.is_lt(),
                "<=" => ord.is_le(),
                ">" => ord.is_gt(),
                ">=" => ord.is_ge(),
                _ => false,
            });
        }
    }

    Err(SqlError::SyntaxError(format!(
        "Unrecognized WHERE condition: '{cond}'"
    )))
}

fn parse_literal(raw: &str) -> SqlValue {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("NULL") {
        return SqlValue::Null;
    }
    if (s.starts_with('\'') && s.ends_with('\'')) || (s.starts_with('"') && s.ends_with('"')) {
        return SqlValue::Text(unquote_identifier(s).to_string());
    }
    if let Ok(i) = s.parse::<i64>() {
        return SqlValue::Integer(i);
    }
    if let Ok(f) = s.parse::<f64>() {
        return SqlValue::Real(f);
    }
    SqlValue::Text(s.to_string())
}

fn match_like(text: &str, pattern: &str) -> bool {
    let t_lower = text.to_lowercase();
    let p_lower = pattern.to_lowercase();
    if p_lower == "%" {
        return true;
    }
    if p_lower.starts_with('%') && p_lower.ends_with('%') && p_lower.len() >= 2 {
        let sub = &p_lower[1..p_lower.len() - 1];
        return t_lower.contains(sub);
    }
    if let Some(sub) = p_lower.strip_prefix('%') {
        return t_lower.ends_with(sub);
    }
    if p_lower.ends_with('%') {
        let sub = &p_lower[..p_lower.len() - 1];
        return t_lower.starts_with(sub);
    }
    t_lower == p_lower
}

/// Parses a COUNT aggregate expression, returning (canonical_name, display_name) if matched (B-1472).
pub fn parse_count_aggregate(expr: &str) -> Option<(String, String)> {
    let trimmed = expr.trim();
    let upper = trimmed.to_uppercase();
    if upper.starts_with("COUNT(") {
        if let Some(close_paren) = upper.find(')') {
            let inside = upper[6..close_paren].trim();
            if inside == "*" || inside == "1" || !inside.is_empty() {
                let rest = trimmed[close_paren + 1..].trim();
                let col_name = if rest.is_empty() {
                    "count(*)".to_string()
                } else {
                    let parts: Vec<&str> = rest.split_whitespace().collect();
                    if parts.len() >= 2 && parts[0].eq_ignore_ascii_case("AS") {
                        unquote_identifier(parts[1]).to_string()
                    } else if !parts.is_empty() {
                        let name = if parts[0].eq_ignore_ascii_case("AS") {
                            parts.get(1).copied().unwrap_or(parts[0])
                        } else {
                            parts[0]
                        };
                        unquote_identifier(name).to_string()
                    } else {
                        "count(*)".to_string()
                    }
                };
                return Some(("count(*)".to_string(), col_name));
            }
        }
    }
    None
}

fn project_columns(
    selected_cols: &[String],
    schema_cols: &[JoinedCol],
    rows: &[Vec<SqlValue>],
) -> Result<(Vec<String>, Vec<Vec<SqlValue>>), SqlError> {
    if selected_cols.len() == 1 && selected_cols[0] == "*" {
        let names = schema_cols.iter().map(|c| c.col_name.clone()).collect();
        return Ok((names, rows.to_vec()));
    }

    // Check count aggregate query (B-1472)
    if selected_cols.len() == 1 {
        if let Some((_canonical, display_name)) = parse_count_aggregate(&selected_cols[0]) {
            return Ok((
                vec![display_name],
                vec![vec![SqlValue::Integer(rows.len() as i64)]],
            ));
        }
    }

    let mut col_indices = Vec::new();
    let mut out_names = Vec::new();

    for col_expr in selected_cols {
        let parts: Vec<&str> = col_expr.split_whitespace().collect();
        let (expr, alias) = if parts.len() >= 3 && parts[1].eq_ignore_ascii_case("AS") {
            (parts[0], Some(parts[2]))
        } else {
            (col_expr.as_str(), None)
        };

        let clean_expr = unquote_identifier(expr);
        let idx = find_joined_col_index(schema_cols, clean_expr)
            .ok_or_else(|| SqlError::ColumnNotFound(expr.to_string()))?;
        col_indices.push(idx);

        let name = match alias {
            Some(a) => unquote_identifier(a).to_string(),
            None => schema_cols[idx].col_name.clone(),
        };
        out_names.push(name);
    }

    let mut projected_rows = Vec::new();
    for row in rows {
        let mut proj = Vec::new();
        for &idx in &col_indices {
            proj.push(row[idx].clone());
        }
        projected_rows.push(proj);
    }

    Ok((out_names, projected_rows))
}

/// Pagination and sorting state for the result grid.
#[derive(Debug, Clone)]
pub struct PaginationState {
    pub page: usize,
    pub page_size: usize,
    pub sort_column: Option<usize>,
    pub sort_ascending: bool,
}

impl Default for PaginationState {
    fn default() -> Self {
        Self {
            page: 0,
            page_size: 10,
            sort_column: None,
            sort_ascending: true,
        }
    }
}

impl PaginationState {
    #[allow(dead_code)]
    pub fn new(page_size: usize) -> Self {
        Self {
            page: 0,
            page_size,
            sort_column: None,
            sort_ascending: true,
        }
    }

    pub fn total_pages(&self, total_rows: usize) -> usize {
        if total_rows == 0 {
            1
        } else {
            total_rows.div_ceil(self.page_size)
        }
    }

    pub fn next_page(&mut self, total_rows: usize) {
        let max = self.total_pages(total_rows);
        if self.page + 1 < max {
            self.page += 1;
        }
    }

    pub fn prev_page(&mut self) {
        if self.page > 0 {
            self.page -= 1;
        }
    }

    pub fn first_page(&mut self) {
        self.page = 0;
    }

    pub fn last_page(&mut self, total_rows: usize) {
        let max = self.total_pages(total_rows);
        self.page = max.saturating_sub(1);
    }

    pub fn cycle_page_size(&mut self) {
        self.page_size = match self.page_size {
            10 => 25,
            25 => 50,
            50 => 10,
            _ => 10,
        };
        self.page = 0;
    }

    pub fn toggle_sort(&mut self, col: usize) {
        if self.sort_column == Some(col) {
            self.sort_ascending = !self.sort_ascending;
        } else {
            self.sort_column = Some(col);
            self.sort_ascending = true;
        }
        self.page = 0;
    }

    /// Result rows in display order (the active sort applied), independent of
    /// the current page. Shared by the grid and the CSV export.
    pub fn ordered_row_indices(&self, query_result: &QueryResult) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..query_result.rows.len()).collect();
        if let Some(sort_col) = self.sort_column {
            if sort_col < query_result.columns.len() {
                indices.sort_by(|&a, &b| {
                    let ord = query_result.rows[a][sort_col].cmp(&query_result.rows[b][sort_col]);
                    if self.sort_ascending {
                        ord
                    } else {
                        ord.reverse()
                    }
                });
            }
        }
        indices
    }

    /// Prepares tabular data formatted as `&[Vec<String>]` for `Ui::set_data_grid_rows`.
    pub fn format_grid_rows(&self, query_result: &QueryResult) -> Vec<Vec<String>> {
        if query_result.columns.is_empty() {
            return vec![vec!["No results".to_string()]];
        }

        // Header row with sort markers
        let mut headers = Vec::new();
        for (i, col) in query_result.columns.iter().enumerate() {
            if self.sort_column == Some(i) {
                let marker = if self.sort_ascending { " ▲" } else { " ▼" };
                headers.push(format!("{col}{marker}"));
            } else {
                headers.push(col.clone());
            }
        }

        let indices = self.ordered_row_indices(query_result);

        // Paginate rows
        let start = self.page * self.page_size;
        let end = (start + self.page_size).min(indices.len());

        let mut output = Vec::new();
        output.push(headers);

        if start < indices.len() {
            for &row_idx in &indices[start..end] {
                let row_str: Vec<String> = query_result.rows[row_idx]
                    .iter()
                    .map(|v| v.display_string())
                    .collect();
                output.push(row_str);
            }
        }

        output
    }
}

/// Default window size. Slightly larger than the original 1024×700 so the
/// widened ER-diagram pane fits the whole sample schema next to the query
/// grid.
pub const WINDOW_WIDTH: i32 = 1100;
pub const WINDOW_HEIGHT: i32 = 760;
/// Schema pane sizing in Details mode (restored when leaving the diagram).
const LEFT_PANE_MIN_WIDTH: i32 = 340;
/// Table list height: six rows plus the list frame on every desktop lane.
const TABLE_LIST_HEIGHT: i32 = 160;
const LEFT_PANE_FLEX: f32 = 0.36;
/// Schema pane sizing while the ER diagram is shown.
const LEFT_PANE_DIAGRAM_FLEX: f32 = 0.5;
const LEFT_PANE_DIAGRAM_MAX_WIDTH: i32 = 500;
/// Room for a scrollbar beside the canvas.
const ER_SCROLL_ALLOWANCE: i32 = 18;

/// Explorer UI layout widgets.
#[derive(Debug, Clone, Copy)]
pub struct ExplorerWidgetIds {
    #[allow(dead_code)]
    pub window: WidgetId,
    #[allow(dead_code)]
    pub split_pane: WidgetId,
    /// Database name/table/row summary in the top header.
    pub db_info: WidgetId,
    pub table_list: WidgetId,
    /// "Tables in Database:" caption above the table list.
    pub schema_title: WidgetId,
    pub schema_info: WidgetId,
    /// Left schema pane; widened while the ER diagram is shown.
    pub left_pane: WidgetId,
    /// Scrollable host for the ER diagram canvas (hidden in Details mode).
    pub er_scroll: WidgetId,
    /// Canvas that draws the whole-database ER diagram.
    pub er_canvas: WidgetId,
    pub btn_mode_details: WidgetId,
    pub btn_mode_diagram: WidgetId,
    pub btn_quick_select: WidgetId,
    pub btn_quick_pragma: WidgetId,
    pub query_input: WidgetId,
    pub btn_run: WidgetId,
    pub btn_cancel: WidgetId,
    pub btn_clear: WidgetId,
    pub btn_sample_join: WidgetId,
    pub btn_sample_tricky: WidgetId,
    pub btn_first_page: WidgetId,
    pub btn_prev_page: WidgetId,
    pub lbl_page_info: WidgetId,
    pub btn_next_page: WidgetId,
    pub btn_last_page: WidgetId,
    pub btn_page_size: WidgetId,
    pub results_grid: WidgetId,
    pub status_label: WidgetId,
    #[allow(dead_code)]
    pub toolbar: WidgetId,
}

/// Explorer view modes for the left schema pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaViewMode {
    Details,
    Diagram,
}

/// Menu bar identifiers for the explorer shell (B-990).
///
/// The menu is built by the shared app, so every backend inherits the same
/// bar, and the headless `mock_sqlite_explorer` path gets it too.
#[derive(Debug, Clone, Copy)]
pub struct ExplorerMenuIds {
    #[allow(dead_code)]
    pub bar: MenuId,
    #[allow(dead_code)]
    pub file: MenuId,
    #[allow(dead_code)]
    pub view: MenuId,
    #[allow(dead_code)]
    pub query: MenuId,
    #[allow(dead_code)]
    pub navigate: MenuId,
    #[allow(dead_code)]
    pub help: MenuId,
    pub item_open_sample: MenuItemId,
    pub item_refresh: MenuItemId,
    pub item_export: MenuItemId,
    pub item_schema_details: MenuItemId,
    pub item_er_diagram: MenuItemId,
    pub item_select_all: MenuItemId,
    pub item_pragma_info: MenuItemId,
    pub item_run: MenuItemId,
    pub item_clear: MenuItemId,
    pub item_cancel: MenuItemId,
    pub item_sample_join: MenuItemId,
    pub item_sample_tricky: MenuItemId,
    pub item_first_page: MenuItemId,
    pub item_prev_page: MenuItemId,
    pub item_next_page: MenuItemId,
    pub item_last_page: MenuItemId,
    pub item_page_size: MenuItemId,
    pub item_about: MenuItemId,
}

pub const TOOL_OPEN_SAMPLE: ToolId = ToolId(1);
pub const TOOL_REFRESH: ToolId = ToolId(2);
pub const TOOL_EXPORT: ToolId = ToolId(3);
pub const TOOL_RUN: ToolId = ToolId(4);
pub const TOOL_CANCEL: ToolId = ToolId(5);
pub const TOOL_CLEAR: ToolId = ToolId(6);
pub const TOOL_DETAILS: ToolId = ToolId(7);
pub const TOOL_DIAGRAM: ToolId = ToolId(8);
pub const TOOL_SAMPLE_JOIN: ToolId = ToolId(9);
pub const TOOL_SAMPLE_TRICKY: ToolId = ToolId(10);

/// One explorer command, reachable from a toolbar button and a menu item
/// alike. Both entry points dispatch through `run_action`, so the two
/// surfaces can never drift apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ExplorerAction {
    OpenSampleDatabase,
    RefreshData,
    ExportResults,
    SchemaDetails,
    ErDiagram,
    SelectAll,
    PragmaInfo,
    RunQuery,
    ClearQuery,
    CancelQuery,
    SampleJoin,
    SampleTricky,
    FirstPage,
    PreviousPage,
    NextPage,
    LastPage,
    CyclePageSize,
    About,
}

/// Maps a toolbar widget to its command.
fn widget_action(ids: ExplorerWidgetIds, widget_id: WidgetId) -> Option<ExplorerAction> {
    Some(if widget_id == ids.btn_run {
        ExplorerAction::RunQuery
    } else if widget_id == ids.btn_cancel {
        ExplorerAction::CancelQuery
    } else if widget_id == ids.btn_clear {
        ExplorerAction::ClearQuery
    } else if widget_id == ids.btn_quick_select {
        ExplorerAction::SelectAll
    } else if widget_id == ids.btn_quick_pragma {
        ExplorerAction::PragmaInfo
    } else if widget_id == ids.btn_mode_details {
        ExplorerAction::SchemaDetails
    } else if widget_id == ids.btn_mode_diagram {
        ExplorerAction::ErDiagram
    } else if widget_id == ids.btn_sample_join {
        ExplorerAction::SampleJoin
    } else if widget_id == ids.btn_sample_tricky {
        ExplorerAction::SampleTricky
    } else if widget_id == ids.btn_first_page {
        ExplorerAction::FirstPage
    } else if widget_id == ids.btn_prev_page {
        ExplorerAction::PreviousPage
    } else if widget_id == ids.btn_next_page {
        ExplorerAction::NextPage
    } else if widget_id == ids.btn_last_page {
        ExplorerAction::LastPage
    } else if widget_id == ids.btn_page_size {
        ExplorerAction::CyclePageSize
    } else {
        return None;
    })
}

/// The complete interactive SQLite explorer application state.
pub struct SqliteExplorerApp {
    pub db: Database,
    pub selected_table: Option<String>,
    pub current_query: String,
    pub query_result: QueryResult,
    pub pagination: PaginationState,
    pub schema_mode: SchemaViewMode,
    pub cancel_token: Arc<AtomicBool>,
    pub ids: Option<ExplorerWidgetIds>,
    pub menu_ids: Option<ExplorerMenuIds>,
    pub status_message: String,
    pub last_export_path: Option<PathBuf>,
    /// Dataset reloaded by File › Open Sample Database.
    pub sample_loader: fn() -> Database,
    recent_paths: Vec<PathBuf>,
    recent_list: Option<WidgetId>,
    recent_store: Option<PathBuf>,
}

/// Pure, unit-testable budget-planning algorithm for SQLite grid column widths (B-1144, B-1432).
///
/// Allocates column widths so that results fit within `available_px` without clipping or container
/// overflow where possible, while honoring per-column minimums and expanding readable columns
/// when budget permits.
pub fn plan_grid_column_widths(
    columns: &[String],
    rows: &[Vec<String>],
    available_px: i32,
) -> Vec<i32> {
    if columns.is_empty() {
        return Vec::new();
    }

    struct ColPlan {
        min: i32,
        desired: i32,
    }

    let plans: Vec<ColPlan> = columns
        .iter()
        .enumerate()
        .map(|(col_idx, col_name)| {
            let col_lower = col_name.to_lowercase();
            let max_chars = rows
                .iter()
                .map(|r| r.get(col_idx).map(|s| s.chars().count()).unwrap_or(0))
                .max()
                .unwrap_or(col_name.chars().count())
                .max(col_name.chars().count());

            let char_px = (max_chars as i32) * 9 + 28;

            let (min, max, base_desired) = match col_lower.as_str() {
                "id" | "cid" | "pk" => (50, 70, 50),
                "username" | "name" | "title" => (130, 180, 130),
                "email" => (165, 280, 220),
                "role" | "status" | "type" => (75, 110, 80),
                "avatar" | "blob" | "image" => (95, 120, 95),
                "created_at" | "updated_at" | "date" | "timestamp" => (135, 180, 175),
                _ => (60, 280, char_px.clamp(60, 240)),
            };

            let desired = char_px.clamp(min, max).max(base_desired);
            ColPlan { min, desired }
        })
        .collect();

    let sum_desired: i32 = plans.iter().map(|p| p.desired).sum();
    let sum_min: i32 = plans.iter().map(|p| p.min).sum();

    // Always keep the planned (desired) widths. Shrinking to the viewport
    // flushed the last column into the window edge and hid a horizontal
    // scrollbar (X15). Lanes that can scroll will; a slightly wider grid is
    // better than a clipped timestamp.
    let _ = (available_px, sum_desired, sum_min);
    plans.iter().map(|p| p.desired).collect()
}

#[path = "user_path.rs"]
#[allow(clippy::duplicate_mod)]
mod user_path;

/// Maximum displayed path characters in `status_label` so single-line export
/// confirmations stay inside `right_pane` (~683 px at `WINDOW_WIDTH = 1100`)
/// without right-edge clipping (B-1727).
const MAX_EXPORT_STATUS_PATH_CHARS: usize = 72;

fn display_user_path(path: &std::path::Path) -> String {
    compact_status_path(
        &user_path::abbreviate_user_path(path),
        MAX_EXPORT_STATUS_PATH_CHARS,
    )
}

fn compact_status_path(displayed: &str, max_chars: usize) -> String {
    let total = displayed.chars().count();
    if total <= max_chars || max_chars < 10 {
        return displayed.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let head = keep / 3;
    let tail = keep.saturating_sub(head);
    let start: String = displayed.chars().take(head).collect();
    let end: String = displayed.chars().skip(total.saturating_sub(tail)).collect();
    format!("{start}…{end}")
}

impl SqliteExplorerApp {
    #[allow(dead_code)]
    pub fn new() -> Self {
        let db = create_sample_database();
        let first_table = db.table_order.first().cloned();
        Self {
            sample_loader: create_sample_database,
            recent_paths: Vec::new(),
            recent_list: None,
            recent_store: None,
            db,
            selected_table: first_table,
            current_query: "SELECT * FROM users;".to_string(),
            query_result: QueryResult::empty(),
            pagination: PaginationState::default(),
            schema_mode: SchemaViewMode::Details,
            cancel_token: Arc::new(AtomicBool::new(false)),
            ids: None,
            menu_ids: None,
            status_message: "Ready · Read-only database browser".to_string(),
            last_export_path: None,
        }
    }

    #[allow(dead_code)]
    pub fn with_database(db: Database) -> Self {
        let first_table = db.table_order.first().cloned();
        let query = match &first_table {
            Some(t) => format!("SELECT * FROM {t};"),
            None => String::new(),
        };
        Self {
            sample_loader: create_sample_database,
            recent_paths: Vec::new(),
            recent_list: None,
            recent_store: None,
            db,
            selected_table: first_table,
            current_query: query,
            query_result: QueryResult::empty(),
            pagination: PaginationState::default(),
            schema_mode: SchemaViewMode::Details,
            cancel_token: Arc::new(AtomicBool::new(false)),
            ids: None,
            menu_ids: None,
            status_message: "Ready · Read-only database browser".to_string(),
            last_export_path: None,
        }
    }

    /// Starts on `loader`'s dataset and reloads it from File › Open Sample
    /// Database (the native binary uses the richer showcase dataset).
    #[allow(dead_code)]
    pub fn with_sample(loader: fn() -> Database) -> Self {
        let mut app = Self::with_database(loader());
        app.sample_loader = loader;
        app
    }

    #[allow(dead_code)]
    pub fn widget_ids(&self) -> Option<ExplorerWidgetIds> {
        self.ids
    }

    #[allow(dead_code)]
    pub fn menu_ids(&self) -> Option<ExplorerMenuIds> {
        self.menu_ids
    }

    /// Default set of toolbar items for the native SQLite Explorer toolbar.
    pub fn default_toolbar_items() -> Vec<ToolbarItem> {
        vec![
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_OPEN_SAMPLE, "Open")
                    .with_icon(IconRole::Open)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Open sample database"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_REFRESH, "Refresh")
                    .with_icon(IconRole::Refresh)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Refresh database"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_EXPORT, "Export")
                    .with_icon(IconRole::Save)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Export query results to CSV"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_RUN, "Run")
                    .with_icon(IconRole::Play)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Run SQL query (F5 / Ctrl+Enter)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_CANCEL, "Cancel")
                    .with_icon(IconRole::Stop)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Cancel query execution"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_CLEAR, "Clear")
                    .with_icon(IconRole::Delete)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Clear SQL query"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_DETAILS, "Schema")
                    .with_icon(IconRole::File)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("View table schema details"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_DIAGRAM, "ER Diagram")
                    .with_icon(IconRole::InsertTable)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("View ER relationship diagram"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_SAMPLE_JOIN, "Sample Join")
                    .with_icon(IconRole::Search)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Load sample JOIN query"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_SAMPLE_TRICKY, "Tricky IDs")
                    .with_icon(IconRole::Information)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Load sample tricky identifiers query"),
            ),
        ]
    }

    /// Builds the UI layout using `Ui<B>`.
    pub fn build<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("SQLite Explorer (Read-Only)"))?;
        ui.set_size(window, WINDOW_WIDTH, WINDOW_HEIGHT)?;

        match ui.set_file_drop_target(window, true) {
            Ok(()) | Err(native_gui::GuiError::UnsupportedCapability(_)) => {}
            Err(e) => return Err(e),
        }
        if self.recent_store.is_none() {
            self.recent_store = Some(
                ui.app_data_dir()?
                    .join("native-gui/sqlite-explorer/recent.json"),
            );
        }
        if let Some(path) = &self.recent_store {
            if let Ok(text) = fs::read_to_string(path) {
                self.recent_paths = serde_json::from_str::<Vec<PathBuf>>(&text).unwrap_or_default();
                self.recent_paths.truncate(10);
            }
        }
        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.attach(window, root)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.set_container_padding(root, 12)?;
        ui.set_container_gap(root, 8)?;

        let toolbar = ui.create_with(WidgetKind::Toolbar, |spec| {
            spec.text = Some("SQLite Explorer Toolbar".to_owned());
            spec.toolbar_items = Self::default_toolbar_items();
        })?;
        ui.attach(root, toolbar)?;

        // Top Header
        let header = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(header, ContainerDirection::Horizontal)?;
        ui.attach(root, header)?;
        ui.set_min_size(header, 0, 36)?;

        let title_lbl = ui.create(
            WidgetKind::Label,
            Some("  SQLite Explorer — Read-Only Database Browser  |  "),
        )?;
        ui.attach(header, title_lbl)?;

        let db_stats = self.db_stats_text();
        let db_info = ui.create(WidgetKind::Label, Some(&db_stats))?;
        ui.attach(header, db_info)?;

        // Application menu bar: the same commands as the toolbar, so every
        // backend shows a menu (B-990).
        self.build_menu(ui, window)?;

        // Split Pane (Horizontal split: Left schema 35% ~385px, Right query & results 65% ~715px)
        let split_pane = ui.create_with(WidgetKind::SplitPane, |spec| {
            spec.split_ratio = Some(35);
        })?;
        ui.set_container_direction(split_pane, ContainerDirection::Horizontal)?;
        ui.attach(root, split_pane)?;
        ui.set_flex_grow(split_pane, 1.0)?;

        // --- Left Pane: Schema & Table navigation ---
        let left_pane = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(left_pane, ContainerDirection::Vertical)?;
        ui.set_container_gap(left_pane, 6)?;
        ui.attach(split_pane, left_pane)?;
        ui.set_min_size(left_pane, LEFT_PANE_MIN_WIDTH, 0)?;
        ui.set_flex_grow(left_pane, LEFT_PANE_FLEX)?;

        let schema_title = ui.create(WidgetKind::Label, Some("Tables in Database:"))?;
        ui.attach(left_pane, schema_title)?;

        let table_list = ui.create(WidgetKind::ListView, None)?;
        ui.attach(left_pane, table_list)?;
        ui.set_data_list_items(table_list, &self.db.table_order)?;
        let _ = ui.set_selected_index(table_list, 0);
        // Tall enough for all six sample tables on GTK's ~24 px rows; at
        // 115 px the sixth table ("tricky identifiers & logs") needed a
        // scroll to be seen (B-1399).
        ui.set_size(table_list, 330, TABLE_LIST_HEIGHT)?;
        ui.set_min_size(table_list, 330, TABLE_LIST_HEIGHT)?;

        let mode_buttons_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(mode_buttons_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(mode_buttons_row, 6)?;
        ui.set_min_size(mode_buttons_row, 0, 30)?;
        ui.attach(left_pane, mode_buttons_row)?;

        let btn_mode_details = ui.create(WidgetKind::Button, Some("Schema Details"))?;
        ui.attach(mode_buttons_row, btn_mode_details)?;
        ui.set_size(btn_mode_details, 140, 28)?;
        ui.set_icon(btn_mode_details, Some(IconRole::File))?;

        let btn_mode_diagram = ui.create(WidgetKind::Button, Some("ER Diagram"))?;
        ui.attach(mode_buttons_row, btn_mode_diagram)?;
        ui.set_size(btn_mode_diagram, 140, 28)?;
        ui.set_icon(btn_mode_diagram, Some(IconRole::InsertTable))?;

        let initial_schema_text = match &self.selected_table {
            Some(t) => self.db.table_schema_summary(t),
            None => "No tables available".to_string(),
        };
        let schema_info = ui.create(WidgetKind::TextArea, Some(&initial_schema_text))?;
        ui.attach(left_pane, schema_info)?;
        ui.set_monospace(schema_info, true)?;
        ui.set_min_size(schema_info, 330, 320)?;
        ui.set_flex_grow(schema_info, 1.0)?;

        // ER diagram: a canvas in the same slot, inside a scroll container so
        // a schema larger than the pane can still be panned. Hidden until
        // the user picks ER Diagram.
        let er_scroll = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(er_scroll, ContainerDirection::Vertical)?;
        ui.set_container_scroll(er_scroll, true, true)?;
        ui.set_background_color(er_scroll, ER_BACKGROUND)?;
        ui.set_flex_grow(er_scroll, 1.0)?;
        ui.attach(left_pane, er_scroll)?;
        let er_canvas = ui.create(WidgetKind::Canvas, None)?;
        ui.attach(er_scroll, er_canvas)?;
        let _ = ui.set_accessible_name(er_canvas, "Entity-relationship diagram");
        ui.set_visible(er_scroll, false)?;

        let left_quick_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(left_quick_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(left_quick_row, 6)?;
        ui.set_min_size(left_quick_row, 0, 30)?;
        ui.attach(left_pane, left_quick_row)?;

        let btn_quick_select = ui.create(WidgetKind::Button, Some("SELECT *"))?;
        ui.attach(left_quick_row, btn_quick_select)?;
        ui.set_size(btn_quick_select, 140, 28)?;
        ui.set_icon(btn_quick_select, Some(IconRole::Search))?;

        let btn_quick_pragma = ui.create(WidgetKind::Button, Some("PRAGMA info"))?;
        ui.attach(left_quick_row, btn_quick_pragma)?;
        ui.set_size(btn_quick_pragma, 140, 28)?;
        ui.set_icon(btn_quick_pragma, Some(IconRole::Information))?;

        // --- Right Pane: Query Editor & Tabular Results ---
        let right_pane = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(right_pane, ContainerDirection::Vertical)?;
        ui.set_container_gap(right_pane, 6)?;
        ui.attach(split_pane, right_pane)?;
        ui.set_min_size(right_pane, 580, 0)?;
        ui.set_flex_grow(right_pane, 0.64)?;

        let query_lbl = ui.create(WidgetKind::Label, Some("SQL Query (Read-Only):"))?;
        ui.attach(right_pane, query_lbl)?;

        let query_input = ui.create(WidgetKind::TextArea, Some(&self.current_query))?;
        ui.attach(right_pane, query_input)?;
        ui.set_monospace(query_input, true)?;
        ui.set_min_size(query_input, 520, 70)?;

        let query_bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(query_bar, ContainerDirection::Horizontal)?;
        ui.set_container_gap(query_bar, 6)?;
        ui.set_min_size(query_bar, 0, 32)?;
        ui.attach(right_pane, query_bar)?;

        let btn_run = ui.create(WidgetKind::Button, Some("Run Query"))?;
        ui.attach(query_bar, btn_run)?;
        ui.set_size(btn_run, 100, 28)?;
        ui.set_icon(btn_run, Some(IconRole::Play))?;

        let btn_cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
        ui.attach(query_bar, btn_cancel)?;
        ui.set_size(btn_cancel, 80, 28)?;
        ui.set_icon(btn_cancel, Some(IconRole::Stop))?;

        let btn_clear = ui.create(WidgetKind::Button, Some("Clear"))?;
        ui.attach(query_bar, btn_clear)?;
        ui.set_size(btn_clear, 80, 28)?;
        ui.set_icon(btn_clear, Some(IconRole::Delete))?;

        let btn_sample_join = ui.create(WidgetKind::Button, Some("Sample: Join"))?;
        ui.attach(query_bar, btn_sample_join)?;
        ui.set_size(btn_sample_join, 110, 28)?;

        let btn_sample_tricky = ui.create(WidgetKind::Button, Some("Tricky IDs"))?;
        ui.attach(query_bar, btn_sample_tricky)?;
        ui.set_size(btn_sample_tricky, 100, 28)?;

        // Pagination Bar
        let page_bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(page_bar, ContainerDirection::Horizontal)?;
        ui.set_container_gap(page_bar, 6)?;
        ui.set_min_size(page_bar, 0, 30)?;
        ui.attach(right_pane, page_bar)?;

        let btn_first_page = ui.create(WidgetKind::Button, Some("First"))?;
        ui.attach(page_bar, btn_first_page)?;
        ui.set_size(btn_first_page, 55, 26)?;
        ui.set_icon(btn_first_page, Some(IconRole::NavigateBack))?;

        let btn_prev_page = ui.create(WidgetKind::Button, Some("Prev"))?;
        ui.attach(page_bar, btn_prev_page)?;
        ui.set_size(btn_prev_page, 65, 26)?;
        ui.set_icon(btn_prev_page, Some(IconRole::NavigateBack))?;

        let lbl_page_info = ui.create(WidgetKind::Label, Some("Page 1 of 1 (0 rows)"))?;
        ui.attach(page_bar, lbl_page_info)?;
        ui.set_min_size(lbl_page_info, 180, 26)?;

        let btn_next_page = ui.create(WidgetKind::Button, Some("Next"))?;
        ui.attach(page_bar, btn_next_page)?;
        ui.set_size(btn_next_page, 65, 26)?;
        ui.set_icon(btn_next_page, Some(IconRole::NavigateForward))?;

        let btn_last_page = ui.create(WidgetKind::Button, Some("Last"))?;
        ui.attach(page_bar, btn_last_page)?;
        ui.set_size(btn_last_page, 55, 26)?;
        ui.set_icon(btn_last_page, Some(IconRole::NavigateForward))?;

        let btn_page_size = ui.create(WidgetKind::Button, Some("Size: 10"))?;
        ui.attach(page_bar, btn_page_size)?;
        ui.set_size(btn_page_size, 85, 26)?;
        ui.set_icon(btn_page_size, Some(IconRole::Refresh))?;

        // Tabular Results Grid
        let results_grid = ui.create(WidgetKind::DataGrid, None)?;
        ui.attach(right_pane, results_grid)?;
        ui.set_min_size(results_grid, 640, 300)?;
        ui.set_flex_grow(results_grid, 1.0)?;
        let _ = ui.set_data_grid_frozen_panes(results_grid, 1, 0);

        // Status bar
        let status_label = ui.create(WidgetKind::Label, Some(&self.status_message))?;
        ui.attach(right_pane, status_label)?;
        ui.set_min_size(status_label, 0, 24)?;

        let ids = ExplorerWidgetIds {
            window,
            split_pane,
            db_info,
            table_list,
            schema_title,
            schema_info,
            left_pane,
            er_scroll,
            er_canvas,
            btn_mode_details,
            btn_mode_diagram,
            btn_quick_select,
            btn_quick_pragma,
            query_input,
            btn_run,
            btn_cancel,
            btn_clear,
            btn_sample_join,
            btn_sample_tricky,
            btn_first_page,
            btn_prev_page,
            lbl_page_info,
            btn_next_page,
            btn_last_page,
            btn_page_size,
            results_grid,
            status_label,
            toolbar,
        };
        // Recent databases live in the header row, not as a bare full-width
        // bar under the split, and stay hidden until there is something to
        // reopen: an empty combo rendered as a stray "(None)" strip at the
        // bottom of the GTK window (B-1399).
        let recent_list = ui.create(WidgetKind::ComboBox, Some("Recent databases"))?;
        ui.set_accessible_name(recent_list, "Recent databases (select to open)")?;
        ui.set_min_size(recent_list, 160, 28)?;
        ui.attach(header, recent_list)?;
        self.recent_list = Some(recent_list);
        self.sync_recent_list(ui)?;
        self.ids = Some(ids);

        // Run initial query to populate results
        self.run_query_internal(ui)?;
        self.sync_menu_state(ui)?;

        ui.show(window)?;

        Ok(window)
    }

    /// Pushes the recent-database paths into the header combo and shows it
    /// only while there is at least one path to reopen (B-1399).
    fn sync_recent_list<B: Backend>(&self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(list) = self.recent_list else {
            return Ok(());
        };
        ui.set_items(
            list,
            &self
                .recent_paths
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>(),
        )?;
        ui.set_visible(list, !self.recent_paths.is_empty())
    }

    /// Builds the application menu bar and attaches it to the window.
    fn build_menu<B: Backend>(&mut self, ui: &mut Ui<B>, window: WidgetId) -> GuiResult<()> {
        let bar = ui.create_menu()?;

        let file_menu = ui.add_submenu(bar, "File")?;
        let item_open_sample = ui.add_menu_item(file_menu, "Open Sample Database")?;
        let item_refresh =
            ui.add_menu_item_with_shortcut(file_menu, "Refresh Data", Some("Ctrl+R"))?;
        let item_export =
            ui.add_menu_item_with_shortcut(file_menu, "Export Results as CSV…", Some("Ctrl+E"))?;

        let view_menu = ui.add_submenu(bar, "View")?;
        let item_schema_details = ui.add_menu_item(view_menu, "Schema Details")?;
        let item_er_diagram = ui.add_menu_item(view_menu, "ER Diagram")?;
        let item_select_all = ui.add_menu_item(view_menu, "SELECT *")?;
        let item_pragma_info = ui.add_menu_item(view_menu, "PRAGMA info")?;

        let query_menu = ui.add_submenu(bar, "Query")?;
        let item_run = ui.add_menu_item_with_shortcut(query_menu, "Run Query", Some("F5"))?;
        let item_clear = ui.add_menu_item_with_shortcut(query_menu, "Clear", Some("Ctrl+L"))?;
        let item_cancel = ui.add_menu_item_with_shortcut(query_menu, "Cancel", Some("Esc"))?;
        let item_sample_join = ui.add_menu_item(query_menu, "Sample: Join")?;
        let item_sample_tricky = ui.add_menu_item(query_menu, "Sample: Tricky IDs")?;

        let navigate_menu = ui.add_submenu(bar, "Navigate")?;
        let item_first_page = ui.add_menu_item(navigate_menu, "First Page")?;
        let item_prev_page = ui.add_menu_item(navigate_menu, "Previous Page")?;
        let item_next_page = ui.add_menu_item(navigate_menu, "Next Page")?;
        let item_last_page = ui.add_menu_item(navigate_menu, "Last Page")?;
        let item_page_size = ui.add_menu_item(navigate_menu, "Cycle Page Size")?;

        let help_menu = ui.add_submenu(bar, "Help")?;
        let item_about = ui.add_menu_item(help_menu, "About SQLite Explorer")?;

        ui.attach_menu_to_window(window, bar)?;
        // B-878 / B-1303: re-apply size after attaching menu so the client area
        // is not reduced by the menu bar height on Win32. Re-apply the same
        // default size `build` asked for: a hard-coded 1024x700 here undid the
        // 1100x760 default the canvas ER layout needs, so lanes that honour
        // this second call (Win32) clipped the right-hand controls (B-1399).
        ui.set_size(window, WINDOW_WIDTH, WINDOW_HEIGHT)?;

        self.menu_ids = Some(ExplorerMenuIds {
            bar,
            file: file_menu,
            view: view_menu,
            query: query_menu,
            navigate: navigate_menu,
            help: help_menu,
            item_open_sample,
            item_refresh,
            item_export,
            item_schema_details,
            item_er_diagram,
            item_select_all,
            item_pragma_info,
            item_run,
            item_clear,
            item_cancel,
            item_sample_join,
            item_sample_tricky,
            item_first_page,
            item_prev_page,
            item_next_page,
            item_last_page,
            item_page_size,
            item_about,
        });

        Ok(())
    }

    /// Handles a UI event and updates the explorer accordingly.
    pub fn handle_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        match event {
            UiEvent::FilesDropped { widget_id, paths } if widget_id == ids.window => {
                if paths.len() == 1 {
                    self.open_path(ui, Path::new(&paths[0]))?;
                } else {
                    ui.set_text(ids.status_label, "Drop one .db or .sqlite database")?;
                }
            }
            UiEvent::Activated {
                widget_id,
                index: Some(index),
            }
            | UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if Some(widget_id) == self.recent_list => {
                if let Some(path) = self.recent_paths.get(index).cloned() {
                    self.open_path(ui, &path)?;
                }
            }

            // Table selection in list view
            UiEvent::SelectionChanged {
                widget_id,
                selected,
                index,
            } if widget_id == ids.table_list => {
                let table_name = selected
                    .or_else(|| index.and_then(|idx| self.db.table_order.get(idx).cloned()));
                if let Some(t) = table_name {
                    // Only reload and reset query if the selected table actually changed (B-1356).
                    if self.selected_table.as_deref() != Some(t.as_str()) {
                        self.selected_table = Some(t.clone());
                        self.update_schema_view(ui)?;
                        self.current_query = format!("SELECT * FROM {t};");
                        ui.set_text(ids.query_input, &self.current_query)?;
                        self.pagination.first_page();
                        self.run_query_internal(ui)?;
                    }
                }
            }

            // Native toolbar tool activation
            UiEvent::ToolActivated { tool_id, .. } => {
                let action = match tool_id {
                    TOOL_OPEN_SAMPLE => Some(ExplorerAction::OpenSampleDatabase),
                    TOOL_REFRESH => Some(ExplorerAction::RefreshData),
                    TOOL_EXPORT => Some(ExplorerAction::ExportResults),
                    TOOL_RUN => Some(ExplorerAction::RunQuery),
                    TOOL_CANCEL => Some(ExplorerAction::CancelQuery),
                    TOOL_CLEAR => Some(ExplorerAction::ClearQuery),
                    TOOL_DETAILS => Some(ExplorerAction::SchemaDetails),
                    TOOL_DIAGRAM => Some(ExplorerAction::ErDiagram),
                    TOOL_SAMPLE_JOIN => Some(ExplorerAction::SampleJoin),
                    TOOL_SAMPLE_TRICKY => Some(ExplorerAction::SampleTricky),
                    _ => None,
                };
                if let Some(act) = action {
                    self.run_action(ui, act)?;
                }
            }

            // Toolbar buttons and menu items share one command table.
            UiEvent::Clicked { widget_id } => {
                if let Some(action) = widget_action(ids, widget_id) {
                    self.run_action(ui, action)?;
                }
            }

            // Menu commands run through the same handlers as the toolbar.
            UiEvent::MenuItemSelected { item_id, .. } => {
                if let Some(action) = self.menu_action(item_id) {
                    self.run_action(ui, action)?;
                }
            }

            // Clicking header row in DataGrid triggers column sorting
            UiEvent::GridCellClicked {
                widget_id,
                row,
                col,
            } if widget_id == ids.results_grid => {
                if row == 0 && col < self.query_result.columns.len() {
                    self.pagination.toggle_sort(col);
                    self.refresh_grid_view(ui)?;
                }
            }

            // Sync query text updates
            UiEvent::TextChanged { widget_id, text } if widget_id == ids.query_input => {
                self.current_query = text;
            }

            // Enter key runs the query from the query input (B-1472)
            UiEvent::TextSubmitted { widget_id, text } if widget_id == ids.query_input => {
                self.current_query = text;
                self.pagination.first_page();
                self.run_query_internal(ui)?;
            }

            _ => {}
        }

        self.sync_menu_state(ui)?;

        Ok(())
    }

    /// Maps a menu item to its command, using the ids recorded by `build_menu`.
    fn menu_action(&self, item_id: MenuItemId) -> Option<ExplorerAction> {
        let menu = self.menu_ids?;
        Some(if item_id == menu.item_open_sample {
            ExplorerAction::OpenSampleDatabase
        } else if item_id == menu.item_refresh {
            ExplorerAction::RefreshData
        } else if item_id == menu.item_export {
            ExplorerAction::ExportResults
        } else if item_id == menu.item_schema_details {
            ExplorerAction::SchemaDetails
        } else if item_id == menu.item_er_diagram {
            ExplorerAction::ErDiagram
        } else if item_id == menu.item_select_all {
            ExplorerAction::SelectAll
        } else if item_id == menu.item_pragma_info {
            ExplorerAction::PragmaInfo
        } else if item_id == menu.item_run {
            ExplorerAction::RunQuery
        } else if item_id == menu.item_clear {
            ExplorerAction::ClearQuery
        } else if item_id == menu.item_cancel {
            ExplorerAction::CancelQuery
        } else if item_id == menu.item_sample_join {
            ExplorerAction::SampleJoin
        } else if item_id == menu.item_sample_tricky {
            ExplorerAction::SampleTricky
        } else if item_id == menu.item_first_page {
            ExplorerAction::FirstPage
        } else if item_id == menu.item_prev_page {
            ExplorerAction::PreviousPage
        } else if item_id == menu.item_next_page {
            ExplorerAction::NextPage
        } else if item_id == menu.item_last_page {
            ExplorerAction::LastPage
        } else if item_id == menu.item_page_size {
            ExplorerAction::CyclePageSize
        } else if item_id == menu.item_about {
            ExplorerAction::About
        } else {
            return None;
        })
    }

    fn open_path<B: Backend>(&mut self, ui: &mut Ui<B>, path: &Path) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "db" | "sqlite" | "sqlite3") {
            ui.set_text(ids.status_label, "Drop a .db, .sqlite or .sqlite3 file")?;
            return Ok(());
        }
        match Database::open_read_only(path) {
            Err(e) => ui.set_text(
                ids.status_label,
                &format!("Open failed; current database retained: {e}"),
            )?,
            Ok(db) => {
                let path = db.file_path.clone().unwrap();
                self.db = db;
                self.selected_table = self.db.table_order.first().cloned();
                self.current_query = self
                    .selected_table
                    .as_ref()
                    .map(|t| format!("SELECT * FROM \"{}\";", t.replace('"', "\"\"")))
                    .unwrap_or_default();
                self.pagination = PaginationState::default();
                ui.set_data_list_items(ids.table_list, &self.db.table_order)?;
                ui.set_text(ids.db_info, &self.db_stats_text())?;
                ui.set_text(ids.query_input, &self.current_query)?;
                self.update_schema_view(ui)?;
                self.run_query_internal(ui)?;
                self.remember_database(path);
                self.sync_recent_list(ui)?;
                self.status_message =
                    "Opened read-only snapshot (demo SELECT subset; optional sqlite3 CLI)".into();
                if let Err(e) = self.save_recents() {
                    self.status_message
                        .push_str(&format!("; recents not saved: {e}"));
                }
                ui.set_text(ids.status_label, &self.status_message)?;
            }
        }
        Ok(())
    }

    fn remember_database(&mut self, path: PathBuf) {
        self.recent_paths.retain(|p| p != &path);
        self.recent_paths.insert(0, path);
        self.recent_paths.truncate(10);
    }

    fn save_recents(&self) -> Result<(), String> {
        let Some(path) = &self.recent_store else {
            return Ok(());
        };
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let temp = path.with_extension("json.tmp");
        fs::write(
            &temp,
            serde_json::to_vec(&self.recent_paths).map_err(|e| e.to_string())?,
        )
        .and_then(|()| fs::rename(temp, path))
        .map_err(|e| e.to_string())
    }

    /// Executes one explorer command, whether it came from a button or a menu.
    fn run_action<B: Backend>(&mut self, ui: &mut Ui<B>, action: ExplorerAction) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        match action {
            ExplorerAction::OpenSampleDatabase => {
                self.db = (self.sample_loader)();
                self.selected_table = self.db.table_order.first().cloned();
                ui.set_data_list_items(ids.table_list, &self.db.table_order)?;
                let _ = ui.set_selected_index(ids.table_list, 0);
                ui.set_text(ids.db_info, &self.db_stats_text())?;
                self.current_query = match &self.selected_table {
                    Some(t) => format!("SELECT * FROM {t};"),
                    None => String::new(),
                };
                ui.set_text(ids.query_input, &self.current_query)?;
                self.pagination = PaginationState::default();
                self.schema_mode = SchemaViewMode::Details;
                self.update_schema_view(ui)?;
                self.run_query_internal(ui)?;
                self.status_message = format!(
                    "Opened sample database '{}' ({} tables)",
                    self.db.name,
                    self.db.table_order.len()
                );
                ui.set_text(ids.status_label, &self.status_message)?;
            }
            ExplorerAction::RefreshData => {
                self.update_schema_view(ui)?;
                self.pagination.first_page();
                self.run_query_internal(ui)?;
            }
            ExplorerAction::ExportResults => {
                self.status_message = match self.export_results_csv() {
                    Ok((path, rows)) => {
                        let displayed = display_user_path(&path);
                        self.last_export_path = Some(path);
                        format!("Exported {rows} rows to {displayed}")
                    }
                    Err(err) => format!("Export failed: {err}"),
                };
                ui.set_text(ids.status_label, &self.status_message)?;
            }
            ExplorerAction::SchemaDetails => {
                self.schema_mode = SchemaViewMode::Details;
                self.update_schema_view(ui)?;
                self.status_message = match &self.selected_table {
                    Some(t) => format!("Viewing schema details for table '{t}' in schema pane"),
                    None => "Viewing schema details in schema pane".to_string(),
                };
                ui.set_text(ids.status_label, &self.status_message)?;
            }
            ExplorerAction::ErDiagram => {
                self.schema_mode = SchemaViewMode::Diagram;
                self.update_schema_view(ui)?;
                let rels = self.db.total_foreign_keys();
                self.status_message = format!(
                    "Viewing whole-database ER diagram in schema pane ({} tables, {rels} relations)",
                    self.db.table_order.len()
                );
                ui.set_text(ids.status_label, &self.status_message)?;
            }
            ExplorerAction::SelectAll => {
                if let Some(t) = &self.selected_table {
                    self.current_query = format!("SELECT * FROM {t};");
                    ui.set_text(ids.query_input, &self.current_query)?;
                    self.pagination.first_page();
                    self.run_query_internal(ui)?;
                }
            }
            ExplorerAction::PragmaInfo => {
                if let Some(t) = &self.selected_table {
                    self.current_query = format!("PRAGMA table_info({t});");
                    ui.set_text(ids.query_input, &self.current_query)?;
                    self.pagination.first_page();
                    self.run_query_internal(ui)?;
                }
            }
            ExplorerAction::RunQuery => {
                self.pagination.first_page();
                self.run_query_internal(ui)?;
            }
            ExplorerAction::ClearQuery => {
                self.current_query.clear();
                ui.set_text(ids.query_input, "")?;
            }
            ExplorerAction::CancelQuery => {
                self.cancel_token.store(true, Ordering::Relaxed);
                self.status_message = "Query cancelled by user".to_string();
                ui.set_text(ids.status_label, &self.status_message)?;
            }
            ExplorerAction::SampleJoin => {
                self.current_query = "SELECT orders.id, users.username, orders.total_amount, orders.status FROM orders JOIN users ON orders.user_id = users.id;".to_string();
                ui.set_text(ids.query_input, &self.current_query)?;
                self.pagination.first_page();
                self.run_query_internal(ui)?;
            }
            ExplorerAction::SampleTricky => {
                self.current_query = "SELECT id, [order tag], \"log message\", `price (€)` FROM [tricky identifiers & logs];".to_string();
                ui.set_text(ids.query_input, &self.current_query)?;
                self.pagination.first_page();
                self.run_query_internal(ui)?;
            }
            ExplorerAction::FirstPage => {
                self.pagination.first_page();
                self.refresh_grid_view(ui)?;
            }
            ExplorerAction::PreviousPage => {
                self.pagination.prev_page();
                self.refresh_grid_view(ui)?;
            }
            ExplorerAction::NextPage => {
                self.pagination.next_page(self.query_result.rows.len());
                self.refresh_grid_view(ui)?;
            }
            ExplorerAction::LastPage => {
                self.pagination.last_page(self.query_result.rows.len());
                self.refresh_grid_view(ui)?;
            }
            ExplorerAction::CyclePageSize => {
                self.pagination.cycle_page_size();
                ui.set_text(
                    ids.btn_page_size,
                    &format!("Size: {}", self.pagination.page_size),
                )?;
                self.refresh_grid_view(ui)?;
            }
            ExplorerAction::About => {
                self.status_message = format!(
                    "SQLite Explorer — read-only SQLite browser on Native GUI · {} ({} tables, {} rows)",
                    self.db.name,
                    self.db.table_order.len(),
                    self.db.total_row_count()
                );
                ui.set_text(ids.status_label, &self.status_message)?;
            }
        }

        Ok(())
    }

    fn db_stats_text(&self) -> String {
        format!(
            "DB: '{}' ({} tables, {} total rows)",
            self.db.name,
            self.db.table_order.len(),
            self.db.total_row_count()
        )
    }

    /// Greys out menu commands whose action is currently impossible, the same
    /// way the toolbar's affordances follow app state (B-990).
    fn sync_menu_state<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(menu) = self.menu_ids else {
            return Ok(());
        };

        let has_table = self.selected_table.is_some();
        let has_rows = !self.query_result.rows.is_empty();
        let page = self.pagination.page;
        let total_pages = self.pagination.total_pages(self.query_result.rows.len());

        // A lane without a menu surface (TUI/Web) returns the typed
        // unsupported error; refreshing affordances must not abort the app.
        // The sibling menu-driven examples degrade the same way (B-1216).
        let _ = ui.set_menu_item_enabled(menu.item_export, has_rows);
        let _ = ui.set_menu_item_enabled(menu.item_schema_details, has_table);
        let _ = ui.set_menu_item_enabled(menu.item_er_diagram, has_table);
        let _ = ui.set_menu_item_enabled(menu.item_select_all, has_table);
        let _ = ui.set_menu_item_enabled(menu.item_pragma_info, has_table);
        let _ = ui.set_menu_item_enabled(menu.item_first_page, page > 0);
        let _ = ui.set_menu_item_enabled(menu.item_prev_page, page > 0);
        let _ = ui.set_menu_item_enabled(menu.item_next_page, page + 1 < total_pages);
        let _ = ui.set_menu_item_enabled(menu.item_last_page, page + 1 < total_pages);

        Ok(())
    }
    /// Writes the current result set — every matched row, in display order —
    /// to a CSV file in the temporary directory and returns its path.
    fn export_results_csv(&self) -> Result<(PathBuf, usize), String> {
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer
            .write_record(&self.query_result.columns)
            .map_err(|err| err.to_string())?;

        let order = self.pagination.ordered_row_indices(&self.query_result);
        for &index in &order {
            let cells: Vec<String> = self.query_result.rows[index]
                .iter()
                .map(SqlValue::display_string)
                .collect();
            writer.write_record(&cells).map_err(|err| err.to_string())?;
        }

        let bytes = writer.into_inner().map_err(|err| err.to_string())?;
        static EXPORT_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let count = EXPORT_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "native-gui-sqlite-explorer-{}-{}.csv",
            std::process::id(),
            count
        ));
        fs::write(&path, &bytes).map_err(|err| err.to_string())?;
        Ok((path, order.len()))
    }

    fn update_schema_view<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        match self.schema_mode {
            SchemaViewMode::Details => {
                let _ = ui.set_text(ids.btn_mode_details, "● Schema Details");
                let _ = ui.set_text(ids.btn_mode_diagram, "ER Diagram");
                let text = match &self.selected_table {
                    Some(t) => self.db.table_schema_summary(t),
                    None => "No table selected".to_string(),
                };
                ui.set_text(ids.schema_info, &text)?;
                ui.set_visible(ids.er_scroll, false)?;
                ui.set_visible(ids.schema_title, true)?;
                ui.set_visible(ids.table_list, true)?;
                ui.set_visible(ids.schema_info, true)?;
                ui.set_min_size(ids.left_pane, LEFT_PANE_MIN_WIDTH, 0)?;
                ui.set_flex_grow(ids.left_pane, LEFT_PANE_FLEX)?;
            }
            SchemaViewMode::Diagram => {
                let _ = ui.set_text(ids.btn_mode_details, "Schema Details");
                let _ = ui.set_text(ids.btn_mode_diagram, "● ER Diagram");
                let scene = self
                    .db
                    .generate_schema_diagram_scene(self.selected_table.as_deref());
                let scene_w = scene.logical_width.ceil() as i32;
                let scene_h = scene.logical_height.ceil() as i32;
                // The canvas is exactly the scene's size so no lane clips it;
                // the scroll host pans when the schema outgrows the pane.
                ui.set_min_size(ids.er_canvas, scene_w, scene_h)?;
                ui.set_size(ids.er_canvas, scene_w, scene_h)?;
                ui.set_canvas_scene(ids.er_canvas, &scene)?;
                // The diagram shows every table, so the table list steps
                // aside and the pane widens to fit the card grid (B-1372).
                ui.set_visible(ids.schema_info, false)?;
                ui.set_visible(ids.schema_title, false)?;
                ui.set_visible(ids.table_list, false)?;
                ui.set_visible(ids.er_scroll, true)?;
                let wide = (scene_w + ER_SCROLL_ALLOWANCE)
                    .clamp(LEFT_PANE_MIN_WIDTH, LEFT_PANE_DIAGRAM_MAX_WIDTH);
                ui.set_min_size(ids.left_pane, wide, 0)?;
                ui.set_flex_grow(ids.left_pane, LEFT_PANE_DIAGRAM_FLEX)?;
            }
        }
        Ok(())
    }

    fn run_query_internal<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        // Reset cancel token before query
        self.cancel_token.store(false, Ordering::Relaxed);

        // Fetch query text from input widget if available
        if let Some(spec) = ui.widget(ids.query_input) {
            if let Some(txt) = &spec.text {
                self.current_query = txt.clone();
            }
        }

        let result = execute_query(
            &self.db,
            &self.current_query,
            Some(&self.cancel_token),
            Some(500), // Result cap
        );

        match result {
            Ok(qr) => {
                self.query_result = qr;
                let cap_str = if self.query_result.is_capped {
                    " [CAPPED AT 500]"
                } else {
                    ""
                };
                let row_str = if self.query_result.total_matched_rows == 1 {
                    "1 row returned".to_string()
                } else {
                    format!("{} rows returned", self.query_result.total_matched_rows)
                };
                let duration_str = format_execution_duration(self.query_result.execution_duration);
                self.status_message = format!(
                    "{} in {} · Read-only active{}",
                    row_str, duration_str, cap_str
                );
            }
            Err(err) => {
                self.query_result = QueryResult::empty();
                self.status_message = format!("Error: {err}");
            }
        }

        self.refresh_grid_view(ui)?;
        ui.set_text(ids.status_label, &self.status_message)?;
        Ok(())
    }

    fn refresh_grid_view<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        let rows = self.pagination.format_grid_rows(&self.query_result);
        ui.set_data_grid_rows(ids.results_grid, &rows)?;

        // Apply column widths so all columns fit without clipping or ellipsis (B-1144, B-1432).
        let available_px = ui
            .layout_rect(ids.results_grid)
            .ok()
            .map(|r| (r.width as i32) - 16)
            .filter(|&w| w > 200)
            .unwrap_or(650);
        let widths = plan_grid_column_widths(&self.query_result.columns, &rows, available_px);
        for (col_idx, width) in widths.into_iter().enumerate() {
            let _ = ui.set_data_grid_col_width(ids.results_grid, col_idx, width);
        }

        let total_rows = self.query_result.rows.len();
        let total_pages = self.pagination.total_pages(total_rows);
        let current_page = self.pagination.page + 1;
        let page_text = format!("Page {current_page} of {total_pages} ({total_rows} rows)");
        ui.set_text(ids.lbl_page_info, &page_text)?;

        Ok(())
    }
}

/// Creates a temporary SQLite 3 file fixture with valid header and initial page.
#[allow(dead_code)]
pub fn create_sqlite3_fixture_file(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut header = vec![0u8; 4096];
    // 0..16: "SQLite format 3\0"
    header[..16].copy_from_slice(b"SQLite format 3\0");
    // 16..18: page size 4096 (0x1000 big endian)
    header[16] = 0x10;
    header[17] = 0x00;
    // 18: write version (1)
    header[18] = 0x01;
    // 19: read version (1)
    header[19] = 0x01;
    // 21..24: payload fractions (64, 32, 32)
    header[21] = 64;
    header[22] = 32;
    header[23] = 32;
    // 24..28: change counter
    header[27] = 0x01;
    // 28..32: size in pages
    header[31] = 0x01;
    // 40..44: schema cookie
    header[43] = 0x01;
    // 44..48: schema format (4)
    header[47] = 0x04;
    // 56..60: text encoding (1 = UTF-8)
    header[59] = 0x01;

    let mut file = fs::File::create(path)?;
    file.write_all(&header)?;
    file.flush()?;
    Ok(header)
}

/// Creates an in-memory sample database with rich eCommerce/CRM tables.
pub fn create_sample_database() -> Database {
    let mut db = Database::new("eCommerce Sample DB");

    // Table 1: users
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
    users.add_row(vec![
        SqlValue::Integer(1),
        SqlValue::Text("alice_wonderland".into()),
        SqlValue::Text("alice@example.com".into()),
        SqlValue::Text("admin".into()),
        SqlValue::Blob(vec![0x89, 0x50, 0x4E, 0x47]),
        SqlValue::Text("2026-01-10 09:30:00".into()),
    ]);
    users.add_row(vec![
        SqlValue::Integer(2),
        SqlValue::Text("bob_builder".into()),
        SqlValue::Text("bob@construction.org".into()),
        SqlValue::Text("member".into()),
        SqlValue::Null,
        SqlValue::Text("2026-01-12 11:15:00".into()),
    ]);
    users.add_row(vec![
        SqlValue::Integer(3),
        SqlValue::Text("田中太郎 (Tanaka)".into()), // Unicode characters
        SqlValue::Text("tanaka@tokyo.jp".into()),
        SqlValue::Text("member".into()),
        SqlValue::Blob(vec![0xFF, 0xD8, 0xFF]),
        SqlValue::Text("2026-01-15 14:00:00".into()),
    ]);
    users.add_row(vec![
        SqlValue::Integer(4),
        SqlValue::Text("Marie Curie ⚛️".into()), // Emoji
        SqlValue::Null,                          // NULL email
        SqlValue::Text("vip".into()),
        SqlValue::Null,
        SqlValue::Text("2026-02-01 08:00:00".into()),
    ]);
    users.add_row(vec![
        SqlValue::Integer(5),
        SqlValue::Text("José García".into()), // Accented characters
        SqlValue::Text("jose@empresa.es".into()),
        SqlValue::Text("member".into()),
        SqlValue::Blob(vec![0xDE, 0xAD, 0xBE, 0xEF]),
        SqlValue::Text("2026-02-14 16:45:00".into()),
    ]);
    db.add_table(users);

    // Table 2: products
    let mut products = TableSchema::new(
        "products",
        vec![
            ColumnDef::new("id", "INTEGER").pk(),
            ColumnDef::new("name", "TEXT").not_null(),
            ColumnDef::new("sku", "TEXT").not_null(),
            ColumnDef::new("price", "REAL"),
            ColumnDef::new("stock_qty", "INTEGER"),
        ],
    );
    let sample_products = [
        (1, "Mechanical Keyboard", "SKU-KB-101", 129.99, 45),
        (2, "Ergonomic Mouse", "SKU-MS-202", 59.50, 80),
        (3, "4K Ultra Monitor", "SKU-MN-303", 449.00, 15),
        (4, "USB-C Braided Cable", "SKU-CB-404", 14.99, 200),
        (5, "Noise Cancelling Headphones", "SKU-HP-505", 299.95, 30),
        (6, "Desk Pad XL", "SKU-DP-606", 24.50, 110),
        (7, "Webcam 1080p", "SKU-WC-707", 79.99, 50),
        (8, "Aluminium Laptop Stand", "SKU-ST-808", 45.00, 65),
    ];
    for (id, name, sku, price, qty) in sample_products {
        products.add_row(vec![
            SqlValue::Integer(id),
            SqlValue::Text(name.into()),
            SqlValue::Text(sku.into()),
            SqlValue::Real(price),
            SqlValue::Integer(qty),
        ]);
    }
    db.add_table(products);

    // Table 3: orders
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

    let sample_orders = [
        (101, 1, "2026-03-01", 144.98, "Completed"),
        (102, 1, "2026-03-05", 59.50, "Completed"),
        (103, 2, "2026-03-06", 449.00, "Processing"),
        (104, 3, "2026-03-08", 344.95, "Shipped"),
        (105, 4, "2026-03-10", 24.50, "Delivered"),
        (106, 5, "2026-03-11", 129.99, "Completed"),
        (107, 2, "2026-03-12", 79.99, "Pending"),
        (108, 3, "2026-03-14", 45.00, "Delivered"),
    ];
    for (id, uid, date, total, status) in sample_orders {
        orders.add_row(vec![
            SqlValue::Integer(id),
            SqlValue::Integer(uid),
            SqlValue::Text(date.into()),
            SqlValue::Real(total),
            SqlValue::Text(status.into()),
        ]);
    }
    db.add_table(orders);

    // Table 4: order_items (25 rows for testing pagination)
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

    for i in 1..=25 {
        order_items.add_row(vec![
            SqlValue::Integer(i),
            SqlValue::Integer(101 + (i % 8)),
            SqlValue::Integer(1 + (i % 8)),
            SqlValue::Integer(1 + (i % 4)),
            SqlValue::Real(19.99 + (i as f64 * 5.0)),
        ]);
    }
    db.add_table(order_items);

    // Table 5: table with tricky identifiers (spaces, quotes, brackets, Unicode)
    let mut tricky = TableSchema::new(
        "[tricky identifiers & logs]",
        vec![
            ColumnDef::new("id", "INTEGER").pk(),
            ColumnDef::new("[order tag]", "TEXT"),
            ColumnDef::new("\"log message\"", "TEXT"),
            ColumnDef::new("`price (€)`", "REAL"),
        ],
    );
    tricky.add_row(vec![
        SqlValue::Integer(1),
        SqlValue::Text("priority-express".into()),
        SqlValue::Text("Log: Customer requested morning delivery".into()),
        SqlValue::Real(12.50),
    ]);
    tricky.add_row(vec![
        SqlValue::Integer(2),
        SqlValue::Text("gift-wrapped 🎁".into()),
        SqlValue::Text("Log: Handled with delicate packaging".into()),
        SqlValue::Real(5.00),
    ]);
    db.add_table(tricky);

    db
}

#[cfg(test)]
mod tests {
    #[test]
    fn screenshot_mode_reports_a_fixed_query_duration() {
        let measured = Duration::from_micros(3);
        assert_eq!(
            execution_duration_for(true, measured),
            SCREENSHOT_EXECUTION_DURATION
        );
        assert_eq!(
            format_execution_duration(execution_duration_for(true, Duration::from_millis(9))),
            "85.00µs"
        );
        assert_eq!(execution_duration_for(false, measured), measured);
    }

    use super::*;
    use native_gui::backend::mock::MockBackend;
    use std::collections::HashSet;

    fn build_on_mock() -> (
        Ui<MockBackend>,
        SqliteExplorerApp,
        ExplorerWidgetIds,
        ExplorerMenuIds,
    ) {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SqliteExplorerApp::new();
        let window = app.build(&mut ui).expect("build explorer shell");
        ui.set_layout_root(window).expect("layout root");
        ui.compute_layout(window, 1024.0, 700.0)
            .expect("layout pass");
        let ids = app.widget_ids().expect("widget ids recorded");
        let menu = app.menu_ids().expect("menu ids recorded");
        (ui, app, ids, menu)
    }

    fn label_text(ui: &Ui<MockBackend>, id: WidgetId) -> String {
        ui.widget(id)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default()
    }

    /// Schema-only copy of the six-table showcase database (categories plus
    /// a products → categories FK), so the layout is checked at the size the
    /// screenshots use without depending on `showcase_sqlite`.
    fn six_table_fixture() -> Database {
        let base = create_sample_database();
        let mut db = Database::new("Six-table fixture");
        for name in &base.table_order {
            let mut table = base.get_table(name).unwrap().clone();
            if table.name == "products" {
                table
                    .columns
                    .insert(3, ColumnDef::new("category_id", "INTEGER"));
                table = table.with_foreign_key("category_id", "categories", "id");
                table.rows.clear();
            }
            db.add_table(table);
            if name == "users" {
                db.add_table(TableSchema::new(
                    "categories",
                    vec![
                        ColumnDef::new("id", "INTEGER").pk(),
                        ColumnDef::new("name", "TEXT").not_null(),
                        ColumnDef::new("description", "TEXT"),
                    ],
                ));
            }
        }
        db
    }

    fn er_scene(ui: &Ui<MockBackend>, ids: ExplorerWidgetIds) -> Option<CanvasScene> {
        ui.widget(ids.er_canvas)
            .and_then(|spec| spec.canvas_scene.clone())
    }

    fn scene_texts(scene: &CanvasScene) -> Vec<String> {
        scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                CanvasPrimitive::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn scene_lines(scene: &CanvasScene) -> Vec<((i32, i32), (i32, i32))> {
        scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                CanvasPrimitive::Line { from, to, .. } => Some((*from, *to)),
                _ => None,
            })
            .collect()
    }

    fn card_rects(scene: &CanvasScene) -> Vec<CanvasRect> {
        // Card outlines are the stroked, unfilled rects.
        scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                CanvasPrimitive::Rect {
                    rect,
                    fill: None,
                    stroke: Some(_),
                    ..
                } => Some(*rect),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn er_relationships_are_independent_and_uncrossed() {
        for db in [create_sample_database(), six_table_fixture()] {
            let layout = ErDiagramLayout::compute(&db);
            for (i, path) in layout.routes.iter().enumerate() {
                assert!(
                    path.len() >= 4,
                    "each FK has an independent orthogonal route"
                );
                for segment in path.windows(2) {
                    assert!(segment[0].0 == segment[1].0 || segment[0].1 == segment[1].1);
                    assert!(layout
                        .cards
                        .iter()
                        .all(|c| !ErDiagramLayout::crosses_card(segment[0], segment[1], c)));
                    for other in &layout.routes[i + 1..] {
                        for b in other.windows(2) {
                            assert!(
                                !ErDiagramLayout::segments_conflict(
                                    segment[0], segment[1], b[0], b[1]
                                ),
                                "relationships touch, cross or share a trunk: {path:?} / {other:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn er_levels_follow_foreign_keys_not_input_order() {
        let db = six_table_fixture();
        let layout = ErDiagramLayout::compute(&db);
        for (name, row, col) in [
            ("users", 0, 0),
            ("categories", 0, 1),
            ("orders", 1, 0),
            ("products", 1, 1),
            ("order_items", 2, 0),
            ("[tricky identifiers & logs]", 2, 1),
        ] {
            let card = layout.cards.iter().find(|c| c.key == name).unwrap();
            assert_eq!((card.row, card.col), (row, col), "{name}");
        }
        // Renaming every node leaves the graph placement unchanged.
        let mut renamed = Database::new("renamed");
        for (i, key) in db.table_order.iter().enumerate() {
            let mut table = db.get_table(key).unwrap().clone();
            table.name = format!("node_{i}");
            for fk in &mut table.foreign_keys {
                let parent = db
                    .table_order
                    .iter()
                    .position(|name| name.eq_ignore_ascii_case(&fk.to_table))
                    .unwrap();
                fk.to_table = format!("node_{parent}");
            }
            renamed.add_table(table);
        }
        let other = ErDiagramLayout::compute(&renamed);
        assert_eq!(
            layout
                .cards
                .iter()
                .map(|c| (c.row, c.col))
                .collect::<Vec<_>>(),
            other
                .cards
                .iter()
                .map(|c| (c.row, c.col))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn er_layout_handles_tiny_wide_cyclic_and_disconnected_schemas() {
        for count in [0, 1, 2, 9, 12] {
            for cyclic in [false, true] {
                let mut db = Database::new("arbitrary");
                for i in 0..count {
                    let mut table = TableSchema::new(
                        format!("t{i}"),
                        vec![
                            ColumnDef::new("id", "INTEGER").pk(),
                            ColumnDef::new("parent", "INTEGER"),
                        ],
                    );
                    if cyclic {
                        table = table.with_foreign_key(
                            "parent",
                            &format!("t{}", (i + 1) % count),
                            "id",
                        );
                    }
                    db.add_table(table);
                }
                let layout = ErDiagramLayout::compute(&db);
                assert_eq!(layout.cards.len(), count);
                assert_eq!(layout.routes.len(), db.total_foreign_keys());
                for path in &layout.routes {
                    assert!(!path.is_empty());
                    for segment in path.windows(2) {
                        assert!(layout
                            .cards
                            .iter()
                            .all(|c| !ErDiagramLayout::crosses_card(segment[0], segment[1], c)));
                    }
                }
                assert!(db.generate_schema_diagram_scene(None).validate().is_ok());
            }
        }
    }

    #[test]
    fn er_multiple_references_have_distinct_ports_and_self_edges_are_loops() {
        let mut db = Database::new("ports");
        db.add_table(TableSchema::new(
            "root",
            vec![ColumnDef::new("id", "INTEGER").pk()],
        ));
        db.add_table(
            TableSchema::new(
                "child",
                vec![
                    ColumnDef::new("id", "INTEGER").pk(),
                    ColumnDef::new("first", "INTEGER"),
                    ColumnDef::new("second", "INTEGER"),
                ],
            )
            .with_foreign_key("first", "root", "id")
            .with_foreign_key("second", "root", "id"),
        );
        let layout = ErDiagramLayout::compute(&db);
        assert_ne!(layout.routes[0].last(), layout.routes[1].last());
        for a in layout.routes[0].windows(2) {
            for b in layout.routes[1].windows(2) {
                assert!(!ErDiagramLayout::segments_conflict(a[0], a[1], b[0], b[1]));
            }
        }
        let mut self_db = Database::new("self");
        self_db.add_table(
            TableSchema::new("node", vec![ColumnDef::new("id", "INTEGER").pk()])
                .with_foreign_key("id", "node", "id"),
        );
        let layout = ErDiagramLayout::compute(&self_db);
        let path = &layout.routes[0];
        assert!(
            path.len() >= 6,
            "a same-row self FK must go around the card, not double back"
        );
        for a in path.windows(2) {
            assert!(!ErDiagramLayout::crosses_card(a[0], a[1], &layout.cards[0]));
        }
    }

    #[test]
    fn er_scene_draws_every_table_and_relationship() {
        for db in [create_sample_database(), six_table_fixture()] {
            let scene = db.generate_schema_diagram_scene(None);
            assert!(scene.validate().is_ok());
            let texts = scene_texts(&scene);
            for table in &db.table_order {
                assert!(texts.contains(table), "scene names table {table}");
                for col in &db.get_table(table).unwrap().columns {
                    assert!(
                        texts.contains(&col.name),
                        "scene lists {table}.{}",
                        col.name
                    );
                }
            }
            assert!(texts
                .iter()
                .all(|t| !t.contains("DATABASE SCHEMA ER DIAGRAM")
                    && !t.chars().any(|c| ('\u{2500}'..='\u{257F}').contains(&c))));
            // Every FK is a polyline of 3 or 5 segments plus a 2-line arrowhead
            // and a 2-line crow's foot, so at least 7 lines per relationship.
            let fks = db.total_foreign_keys();
            assert!(fks > 0);
            assert!(scene_lines(&scene).len() >= fks * 7);
            assert_eq!(card_rects(&scene).len(), db.table_order.len());
        }
    }

    #[test]
    fn er_scene_fits_its_logical_bounds_without_overlap() {
        let db = six_table_fixture();
        let scene = db.generate_schema_diagram_scene(Some("orders"));
        let (w, h) = (scene.logical_width as i32, scene.logical_height as i32);
        assert!(w > 0 && h > 0);
        let cards = card_rects(&scene);
        assert_eq!(cards.len(), 6, "six-table showcase schema");
        for r in &cards {
            assert!(r.x > 0 && r.y > 0 && r.x + r.width < w && r.y + r.height < h);
        }
        for (i, a) in cards.iter().enumerate() {
            for b in &cards[i + 1..] {
                let disjoint = a.x + a.width <= b.x
                    || b.x + b.width <= a.x
                    || a.y + a.height <= b.y
                    || b.y + b.height <= a.y;
                assert!(disjoint, "cards overlap: {a:?} {b:?}");
            }
        }
        for (from, to) in scene_lines(&scene) {
            for (x, y) in [from, to] {
                assert!(
                    (0..=w).contains(&x) && (0..=h).contains(&y),
                    "line inside scene"
                );
            }
        }
        // Connector segments never pass through a card's interior.
        for (from, to) in scene_lines(&scene) {
            for r in &cards {
                let inside_x = |x: i32| x > r.x + 1 && x < r.x + r.width - 1;
                let inside_y = |y: i32| y > r.y + 1 && y < r.y + r.height - 1;
                if from.0 == to.0 {
                    let (lo, hi) = (from.1.min(to.1), from.1.max(to.1));
                    assert!(!(inside_x(from.0) && lo < r.y + r.height - 1 && hi > r.y + 1));
                } else if from.1 == to.1 {
                    let (lo, hi) = (from.0.min(to.0), from.0.max(to.0));
                    assert!(!(inside_y(from.1) && lo < r.x + r.width - 1 && hi > r.x + 1));
                }
            }
        }
        // The selected table is outlined more strongly than the rest.
        let widths: Vec<u8> = scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                CanvasPrimitive::Rect {
                    fill: None,
                    stroke: Some(_),
                    stroke_width,
                    ..
                } => Some(*stroke_width),
                _ => None,
            })
            .collect();
        assert_eq!(widths.iter().filter(|w| **w > 1).count(), 1);
        let layout = ErDiagramLayout::compute(&db);
        let selected = layout.cards.iter().find(|c| c.key == "orders").unwrap();
        assert!(scene.primitives.iter().any(|p| matches!(p,
            CanvasPrimitive::Rect { rect, fill: None, stroke_width: 3, .. }
                if rect.x == selected.x && rect.y == selected.y)));
        assert!(db
            .generate_schema_diagram_scene(None)
            .primitives
            .iter()
            .all(|p| !matches!(
                p,
                CanvasPrimitive::Rect {
                    fill: None,
                    stroke_width: 3,
                    ..
                }
            )));
    }

    #[test]
    fn er_diagram_mode_swaps_text_for_canvas_and_back() {
        let (mut ui, mut app, ids, _menu) = build_on_mock();
        assert!(ui.is_visible(ids.schema_info));
        assert!(!ui.is_visible(ids.er_canvas));
        assert_eq!(ui.min_size(ids.left_pane).unwrap(), (340, 0));

        app.handle_event(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.btn_mode_diagram,
            },
        )
        .unwrap();
        assert!(!ui.is_visible(ids.schema_info));
        assert!(ui.is_visible(ids.er_canvas));
        let scene = er_scene(&ui, ids).expect("scene set");
        assert_eq!(
            ui.min_size(ids.er_canvas).unwrap(),
            (scene.logical_width as i32, scene.logical_height as i32)
        );
        assert!(ui.min_size(ids.left_pane).unwrap().0 > 340, "pane widens");
        assert_eq!(
            ui.widget(ids.er_canvas)
                .and_then(|w| w.accessibility.name.clone())
                .as_deref(),
            Some("Entity-relationship diagram")
        );
        let status = label_text(&ui, ids.status_label);
        assert!(status.contains("(5 tables, 3 relations)"), "{status}");

        app.handle_event(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.btn_mode_details,
            },
        )
        .unwrap();
        assert!(ui.is_visible(ids.schema_info));
        assert!(ui.is_visible(ids.table_list));
        assert!(!ui.is_visible(ids.er_canvas));
        assert_eq!(ui.min_size(ids.left_pane).unwrap(), (340, 0));
        assert!(label_text(&ui, ids.schema_info).contains("Table: users"));
    }

    #[test]
    fn er_diagram_fits_the_widened_pane_in_the_default_window() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SqliteExplorerApp::with_sample(six_table_fixture);
        let window = app.build(&mut ui).expect("build");
        let ids = app.widget_ids().unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.btn_mode_diagram,
            },
        )
        .unwrap();
        ui.set_layout_root(window).unwrap();
        ui.compute_layout(window, WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32)
            .unwrap();
        let host = ui.layout_rect(ids.er_scroll).unwrap();
        let scene = er_scene(&ui, ids).unwrap();
        eprintln!(
            "er host {host:?} scene {}x{}",
            scene.logical_width, scene.logical_height
        );
        assert!(host.width >= scene.logical_width, "{host:?}");
        assert!(host.height >= scene.logical_height, "{host:?}");
        let grid = ui.layout_rect(ids.results_grid).unwrap();
        assert!(grid.width >= 560.0, "query grid keeps its room: {grid:?}");
    }

    fn item_text(ui: &Ui<MockBackend>, item: MenuItemId) -> String {
        ui.backend()
            .menu_item_text
            .get(&item)
            .cloned()
            .unwrap_or_default()
    }

    fn item_shortcut(ui: &Ui<MockBackend>, item: MenuItemId) -> Option<String> {
        ui.backend().menu_shortcuts.get(&item).cloned()
    }

    fn enabled(ui: &Ui<MockBackend>, item: MenuItemId) -> Option<bool> {
        ui.backend().menu_item_enabled.get(&item).copied()
    }

    fn menu_items(menu: ExplorerMenuIds) -> [MenuItemId; 18] {
        [
            menu.item_open_sample,
            menu.item_refresh,
            menu.item_export,
            menu.item_schema_details,
            menu.item_er_diagram,
            menu.item_select_all,
            menu.item_pragma_info,
            menu.item_run,
            menu.item_clear,
            menu.item_cancel,
            menu.item_sample_join,
            menu.item_sample_tricky,
            menu.item_first_page,
            menu.item_prev_page,
            menu.item_next_page,
            menu.item_last_page,
            menu.item_page_size,
            menu.item_about,
        ]
    }

    #[test]
    fn menu_bar_has_the_intended_structure() {
        let (ui, _app, _ids, menu) = build_on_mock();

        assert_eq!(
            ui.backend().menus.get(&menu.bar).map(Vec::len),
            Some(5),
            "five submenus hang off the bar"
        );
        assert_eq!(ui.backend().menus.get(&menu.file).map(Vec::len), Some(3));
        assert_eq!(ui.backend().menus.get(&menu.view).map(Vec::len), Some(4));
        assert_eq!(ui.backend().menus.get(&menu.query).map(Vec::len), Some(5));
        assert_eq!(
            ui.backend().menus.get(&menu.navigate).map(Vec::len),
            Some(5)
        );
        assert_eq!(ui.backend().menus.get(&menu.help).map(Vec::len), Some(1));

        assert_eq!(item_text(&ui, menu.item_refresh), "Refresh Data");
        assert_eq!(item_text(&ui, menu.item_export), "Export Results as CSV…");
        assert_eq!(item_text(&ui, menu.item_er_diagram), "ER Diagram");
        assert_eq!(item_text(&ui, menu.item_sample_join), "Sample: Join");
        assert_eq!(item_text(&ui, menu.item_prev_page), "Previous Page");
        assert_eq!(item_text(&ui, menu.item_about), "About SQLite Explorer");

        assert_eq!(item_shortcut(&ui, menu.item_run).as_deref(), Some("F5"));
        assert_eq!(
            item_shortcut(&ui, menu.item_refresh).as_deref(),
            Some("Ctrl+R")
        );
        assert_eq!(
            item_shortcut(&ui, menu.item_export).as_deref(),
            Some("Ctrl+E")
        );
        assert_eq!(
            item_shortcut(&ui, menu.item_clear).as_deref(),
            Some("Ctrl+L")
        );
        assert_eq!(item_shortcut(&ui, menu.item_cancel).as_deref(), Some("Esc"));
        assert!(item_shortcut(&ui, menu.item_about).is_none());
    }

    #[test]
    fn menu_items_are_wired_to_distinct_commands() {
        let (_ui, app, _ids, menu) = build_on_mock();

        let mut actions = HashSet::new();
        for item in menu_items(menu) {
            let action = app.menu_action(item).expect("menu item is wired");
            assert!(actions.insert(action), "two menu items share one command");
        }
        assert_eq!(actions.len(), 18);
        assert!(app.menu_action(MenuItemId(9_999)).is_none());
    }

    #[test]
    fn menu_commands_drive_the_toolbar_handlers() {
        let (mut ui, mut app, ids, menu) = build_on_mock();

        // View → ER Diagram reaches the same pane the toolbar button does.
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_er_diagram,
            },
        )
        .unwrap();
        assert_eq!(app.schema_mode, SchemaViewMode::Diagram);
        let via_menu = er_scene(&ui, ids).expect("menu draws the ER canvas");
        assert!(scene_texts(&via_menu).contains(&"ER Diagram".to_string()));

        app.handle_event(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.btn_mode_details,
            },
        )
        .unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.btn_mode_diagram,
            },
        )
        .unwrap();
        assert_eq!(
            er_scene(&ui, ids),
            Some(via_menu),
            "menu and toolbar render the same ER canvas scene"
        );

        // Query → Sample: Join loads the same query as the toolbar button.
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_sample_join,
            },
        )
        .unwrap();
        let menu_query = app.current_query.clone();
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_clear,
            },
        )
        .unwrap();
        assert!(app.current_query.is_empty());
        assert_eq!(label_text(&ui, ids.query_input), "");

        app.handle_event(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.btn_sample_join,
            },
        )
        .unwrap();
        assert_eq!(app.current_query, menu_query);

        // Query → Run keeps the read-only guard.
        ui.set_text(ids.query_input, "DROP TABLE users;").unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_run,
            },
        )
        .unwrap();
        assert!(label_text(&ui, ids.status_label).contains("Read-only violation"));

        // File → Open Sample Database restores the shipped sample.
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_open_sample,
            },
        )
        .unwrap();
        assert_eq!(app.selected_table.as_deref(), Some("users"));
        assert!(label_text(&ui, ids.status_label).contains("Opened sample database"));
        assert!(label_text(&ui, ids.db_info).contains("eCommerce Sample DB"));

        // Help → About reports the live database.
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_about,
            },
        )
        .unwrap();
        assert!(label_text(&ui, ids.status_label).contains("SQLite Explorer — read-only"));
    }

    #[test]
    fn menu_item_state_follows_app_state() {
        let (mut ui, mut app, ids, menu) = build_on_mock();

        // users: five rows, one page — nothing to navigate to.
        assert_eq!(enabled(&ui, menu.item_first_page), Some(false));
        assert_eq!(enabled(&ui, menu.item_prev_page), Some(false));
        assert_eq!(enabled(&ui, menu.item_next_page), Some(false));
        assert_eq!(enabled(&ui, menu.item_last_page), Some(false));
        assert_eq!(enabled(&ui, menu.item_export), Some(true));
        assert_eq!(enabled(&ui, menu.item_schema_details), Some(true));

        // order_items: three pages of ten.
        app.handle_event(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.table_list,
                selected: Some("order_items".into()),
                index: Some(3),
            },
        )
        .unwrap();
        assert_eq!(enabled(&ui, menu.item_next_page), Some(true));
        assert_eq!(enabled(&ui, menu.item_last_page), Some(true));

        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_next_page,
            },
        )
        .unwrap();
        assert_eq!(app.pagination.page, 1);
        assert_eq!(enabled(&ui, menu.item_first_page), Some(true));
        assert_eq!(enabled(&ui, menu.item_prev_page), Some(true));

        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_last_page,
            },
        )
        .unwrap();
        assert_eq!(app.pagination.page, 2);
        assert_eq!(enabled(&ui, menu.item_next_page), Some(false));
        assert_eq!(enabled(&ui, menu.item_last_page), Some(false));
        assert_eq!(enabled(&ui, menu.item_first_page), Some(true));

        // A query that matches nothing greys out the export.
        ui.set_text(ids.query_input, "SELECT id FROM users WHERE id > 999;")
            .unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_run,
            },
        )
        .unwrap();
        assert!(app.query_result.rows.is_empty());
        assert_eq!(enabled(&ui, menu.item_export), Some(false));
    }

    #[test]
    fn table_commands_grey_out_without_a_table() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SqliteExplorerApp::with_database(Database::new("Empty Database"));
        let window = app.build(&mut ui).expect("build empty explorer");
        ui.compute_layout(window, 1024.0, 700.0).unwrap();
        let menu = app.menu_ids().expect("menu ids recorded");

        assert!(app.selected_table.is_none());
        assert_eq!(enabled(&ui, menu.item_schema_details), Some(false));
        assert_eq!(enabled(&ui, menu.item_er_diagram), Some(false));
        assert_eq!(enabled(&ui, menu.item_select_all), Some(false));
        assert_eq!(enabled(&ui, menu.item_pragma_info), Some(false));
        assert_eq!(enabled(&ui, menu.item_export), Some(false));
        assert_ne!(enabled(&ui, menu.item_run), Some(false));
        assert_ne!(enabled(&ui, menu.item_open_sample), Some(false));

        // File → Open Sample Database brings the shipped sample back.
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_open_sample,
            },
        )
        .unwrap();
        assert_eq!(app.selected_table.as_deref(), Some("users"));
        assert_eq!(enabled(&ui, menu.item_schema_details), Some(true));
        assert_eq!(enabled(&ui, menu.item_export), Some(true));
    }

    #[test]
    fn export_writes_the_result_set_in_display_order() {
        let (mut ui, mut app, ids, menu) = build_on_mock();

        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_export,
            },
        )
        .unwrap();
        let status = label_text(&ui, ids.status_label);
        assert!(status.starts_with("Exported 5 rows to "));
        let path = app.last_export_path.clone().expect("export path recorded");

        let ascending = fs::read_to_string(&path).expect("export file exists");
        let lines: Vec<&str> = ascending.lines().collect();
        assert_eq!(lines.len(), 6, "header plus the five users");
        assert_eq!(lines[0], "id,username,email,role,avatar,created_at");
        assert!(lines[1].starts_with("1,alice_wonderland,"));
        assert!(ascending.contains("X'89504E47'"));

        // Sorting by username reorders the export the same way it reorders the grid.
        app.handle_event(
            &mut ui,
            UiEvent::GridCellClicked {
                widget_id: ids.results_grid,
                row: 0,
                col: 1,
            },
        )
        .unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_export,
            },
        )
        .unwrap();
        let status2 = label_text(&ui, ids.status_label);
        assert!(status2.starts_with("Exported 5 rows to "));
        let path2 = app
            .last_export_path
            .clone()
            .expect("re-export path recorded");
        let sorted = fs::read_to_string(&path2).expect("re-export exists");
        assert_ne!(sorted, ascending, "export follows the active sort order");
        assert_eq!(sorted.lines().count(), 6);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&path2);
    }
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use std::collections::HashSet;
    use std::io::ErrorKind;
    use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sanitize_module(module: &str) -> String {
        module
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    }

    struct IsolatedTempDir(PathBuf);

    impl IsolatedTempDir {
        fn new(tag: &str, module: &str) -> Self {
            static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);
            let sanitized_module = sanitize_module(module);
            let base = std::env::temp_dir();
            let _ = fs::create_dir_all(&base);
            let pid = std::process::id();
            loop {
                let seq = TEMP_SEQ.fetch_add(1, AtomicOrdering::Relaxed);
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let path = base.join(format!(
                    "suite_sqlite_{tag}_{sanitized_module}_{pid}_{seq}_{nanos}"
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                    Err(err) => panic!("create isolated temp dir {}: {err}", path.display()),
                }
            }
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for IsolatedTempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct RemoveFileOnDrop(PathBuf);

    impl Drop for RemoveFileOnDrop {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn invalid_database_drop_keeps_current_er_canvas_and_result() {
        let dir = IsolatedTempDir::new("invalid", module_path!());
        let bad = dir.path().join("broken.db");
        fs::write(&bad, "not a database").unwrap();
        let mut app = SqliteExplorerApp::new();
        app.recent_store = Some(dir.path().join("recent.json"));
        let mut ui = Ui::new(MockBackend::default());
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();
        let rows = app.query_result.rows.clone();
        let name = app.db.name.clone();
        app.schema_mode = SchemaViewMode::Diagram;
        app.update_schema_view(&mut ui).unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::FilesDropped {
                widget_id: ids.window,
                paths: vec![bad.to_string_lossy().into()],
            },
        )
        .unwrap();
        assert_eq!(app.db.name, name);
        assert_eq!(app.query_result.rows, rows);
        assert_eq!(ui.widget(ids.er_canvas).unwrap().kind, WidgetKind::Canvas);
        assert!(ui
            .widget(ids.status_label)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("current database retained"));
        assert!(app.recent_paths.is_empty());
    }
    #[test]
    fn layout_keeps_default_size_all_tables_visible_and_no_empty_recent_bar() {
        // B-1399: the menu re-size must keep the 1100x760 default, the table
        // list must be tall enough for all six sample tables, and an empty
        // recent-databases combo must not render as a stray bar.
        let dir = IsolatedTempDir::new("no_recent", module_path!());
        let mut app = SqliteExplorerApp::new();
        app.recent_store = Some(dir.path().join("recent.json"));
        let mut ui = Ui::new(MockBackend::default());
        let window = app.build(&mut ui).unwrap();
        assert_eq!(
            ui.widget(window).unwrap().size,
            Some((WINDOW_WIDTH, WINDOW_HEIGHT))
        );
        let ids = app.ids.unwrap();
        // The showcase sample database has six tables (five plus "tricky
        // identifiers & logs"); the list must fit them without scrolling.
        let (_, list_h) = ui.widget(ids.table_list).unwrap().size.unwrap();
        assert!(
            list_h >= 6 * 24,
            "table list {list_h}px cannot show six rows"
        );
        let recent = app.recent_list.unwrap();
        assert!(app.recent_paths.is_empty());
        assert!(!ui.is_visible(recent), "an empty recent list stays hidden");
        app.remember_database(dir.path().join("example.db"));
        app.sync_recent_list(&mut ui).unwrap();
        assert!(
            ui.is_visible(recent),
            "a remembered database shows the combo"
        );
    }

    #[test]
    fn recent_databases_are_bounded_deduplicated_persisted_and_activated() {
        let dir = IsolatedTempDir::new("recent", module_path!());
        let store = dir.path().join("recent.json");
        let mut app = SqliteExplorerApp::new();
        app.recent_store = Some(store.clone());
        for i in 0..12 {
            app.remember_database(dir.path().join(format!("{i}.db")));
        }
        app.remember_database(dir.path().join("5.db"));
        assert_eq!(app.recent_paths.len(), 10);
        assert_eq!(app.recent_paths[0], dir.path().join("5.db"));
        app.save_recents().unwrap();
        let mut reloaded = SqliteExplorerApp::new();
        reloaded.recent_store = Some(store);
        let mut ui = Ui::new(MockBackend::default());
        reloaded.build(&mut ui).unwrap();
        assert_eq!(reloaded.recent_paths, app.recent_paths);
        reloaded
            .handle_event(
                &mut ui,
                UiEvent::Activated {
                    widget_id: reloaded.recent_list.unwrap(),
                    index: Some(0),
                },
            )
            .unwrap();
        assert!(ui
            .widget(reloaded.ids.unwrap().status_label)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("Open failed"));
    }
    #[test]
    #[ignore = "requires the optional sqlite3 executable on PATH"]
    fn real_sqlite_drop_preserves_bytes_foreign_keys_and_csv_export() {
        let dir = IsolatedTempDir::new("real", module_path!());
        let path = dir.path().join("fixture é.db");
        let output = std::process::Command::new("sqlite3").arg(&path).arg(
            "CREATE TABLE parent(id INTEGER PRIMARY KEY, name TEXT); CREATE TABLE child(id INTEGER, parent_id INTEGER REFERENCES parent(id)); INSERT INTO parent VALUES (1, 'a,b'); INSERT INTO child VALUES (2,1);"
        ).output().unwrap();
        assert!(output.status.success());
        let before = fs::read(&path).unwrap();
        let mut app = SqliteExplorerApp::new();
        app.recent_store = Some(dir.path().join("recent.json"));
        let mut ui = Ui::new(MockBackend::default());
        app.build(&mut ui).unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::FilesDropped {
                widget_id: app.ids.unwrap().window,
                paths: vec![path.to_string_lossy().into()],
            },
        )
        .unwrap();
        assert_eq!(app.db.total_foreign_keys(), 1);
        assert_eq!(app.db.total_row_count(), 2);
        assert_eq!(app.recent_paths, vec![fs::canonicalize(&path).unwrap()]);
        assert_eq!(fs::read(&path).unwrap(), before);
        let (csv, rows) = app.export_results_csv().unwrap();
        let _csv_guard = RemoveFileOnDrop(csv.clone());
        assert_eq!(rows, 1);
        assert!(!fs::read(&csv).unwrap().is_empty());
        fs::remove_file(&csv).unwrap();
    }

    /// B-1726 regression: consecutive/concurrent callers and twin `#[path]`
    /// module mounts must get distinct temp directories and clean them up on drop.
    #[test]
    fn isolated_temp_dir_isolates_concurrent_and_twin_module_dirs_b1726() {
        let module_tag = sanitize_module(module_path!());
        let paths: Vec<PathBuf> = {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    std::thread::spawn(|| {
                        (0..4)
                            .map(|_| {
                                let dir = IsolatedTempDir::new("b1726", module_path!());
                                assert!(dir.path().is_dir(), "temp dir must exist on disk");
                                dir
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();

            let mut guards = Vec::new();
            let mut seen = HashSet::new();
            for handle in handles {
                for dir in handle.join().expect("thread join") {
                    let name = dir
                        .path()
                        .file_name()
                        .and_then(|n| n.to_str())
                        .expect("utf-8 temp dir name");
                    assert!(
                        name.contains(&module_tag),
                        "temp dir name {name} must carry module tag {module_tag}"
                    );
                    assert!(
                        seen.insert(dir.path().to_path_buf()),
                        "duplicate temp dir allocated: {}",
                        dir.path().display()
                    );
                    guards.push(dir);
                }
            }

            let twin_a = IsolatedTempDir::new(
                "b1726",
                "gui_sqlite_explorer::sqlite_explorer::polish_tests",
            );
            let twin_b =
                IsolatedTempDir::new("b1726", "showcase_tours::sqlite_explorer::polish_tests");
            assert_ne!(twin_a.path(), twin_b.path());
            assert!(seen.insert(twin_a.path().to_path_buf()));
            assert!(seen.insert(twin_b.path().to_path_buf()));
            guards.push(twin_a);
            guards.push(twin_b);
            seen.into_iter().collect()
        };

        for path in paths {
            assert!(
                !path.exists(),
                "RAII drop must remove isolated temp dir {}",
                path.display()
            );
        }
    }

    #[test]
    fn pagination_labels_and_column_widths_contract() {
        let mut app = SqliteExplorerApp::new();
        let mut ui = Ui::new(MockBackend::default());
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();

        // 1. Pagination buttons must not have redundant arrow characters (B-1432).
        let text_of = |id| {
            ui.widget(id)
                .and_then(|w| w.text.clone())
                .unwrap_or_default()
        };
        assert_eq!(text_of(ids.btn_first_page), "First");
        assert_eq!(text_of(ids.btn_prev_page), "Prev");
        assert_eq!(text_of(ids.btn_next_page), "Next");
        assert_eq!(text_of(ids.btn_last_page), "Last");

        // 2. Result grid column widths for email and timestamp must accommodate content.
        app.query_result = QueryResult {
            columns: vec!["id".into(), "email".into(), "created_at".into()],
            rows: vec![vec![
                SqlValue::Integer(1),
                SqlValue::Text("margaret.peacock@northwind.com".into()),
                SqlValue::Text("2026-11-10 22:30:00".into()),
            ]],
            execution_duration: std::time::Duration::from_millis(5),
            total_matched_rows: 1,
            is_capped: false,
        };
        app.refresh_grid_view(&mut ui).unwrap();

        let email_width = ui
            .backend()
            .data_grid_col_widths
            .get(&(ids.results_grid, 1))
            .copied()
            .unwrap_or(0);
        assert!(
            email_width >= 220,
            "email column width {email_width} must be >= 220px to prevent clipping"
        );

        let created_at_width = ui
            .backend()
            .data_grid_col_widths
            .get(&(ids.results_grid, 2))
            .copied()
            .unwrap_or(0);
        assert!(
            created_at_width >= 175,
            "created_at column width {created_at_width} must be >= 175px to prevent timestamp ellipsis"
        );
    }

    #[test]
    fn export_status_message_fits_right_pane_budget_without_clipping_b1727() {
        let long_unix_tmp = "/var/folders/r8/hz64hn_s24nd34cb9qsp0_p80000gp/T/native-gui-sqlite-explorer-89621-1.csv";
        let abbreviated =
            user_path::abbreviate_user_path_with(Path::new(long_unix_tmp), |key| match key {
                "TMPDIR" => Some("/var/folders/r8/hz64hn_s24nd34cb9qsp0_p80000gp/T/".into()),
                "HOME" => Some("/Users/chris".into()),
                _ => None,
            });
        assert_eq!(
            abbreviated,
            "$TMPDIR/native-gui-sqlite-explorer-89621-1.csv"
        );
        let compacted = compact_status_path(&abbreviated, MAX_EXPORT_STATUS_PATH_CHARS);
        assert_eq!(compacted, abbreviated);
        assert!(
            compacted.chars().count() <= MAX_EXPORT_STATUS_PATH_CHARS,
            "abbreviated export path must fit {MAX_EXPORT_STATUS_PATH_CHARS} chars, got {compacted}"
        );

        let extra_long = "/opt/deep/nested/sandbox/cache/output/workspaces/team-alpha/exports/native-gui-sqlite-explorer-89621-1.csv";
        let middle_elided = compact_status_path(extra_long, MAX_EXPORT_STATUS_PATH_CHARS);
        assert!(middle_elided.chars().count() <= MAX_EXPORT_STATUS_PATH_CHARS);
        assert!(middle_elided.ends_with(".csv"), "{middle_elided}");
        assert!(middle_elided.contains('…'), "{middle_elided}");

        let mut app = SqliteExplorerApp::new();
        let mut ui = Ui::new(MockBackend::default());
        let window = app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();
        let menu = app.menu_ids().unwrap();
        ui.set_layout_root(window).unwrap();
        ui.compute_layout(window, WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32)
            .unwrap();

        app.handle_event(
            &mut ui,
            UiEvent::MenuItemSelected {
                menu_id: menu.bar,
                item_id: menu.item_export,
            },
        )
        .unwrap();
        let status = ui
            .widget(ids.status_label)
            .and_then(|w| w.text.clone())
            .unwrap_or_default();
        assert!(status.starts_with("Exported "));
        assert!(status.ends_with(".csv"), "status lost extension: {status}");
        let suffix_len = status.split(" to ").nth(1).map_or(0, |s| s.chars().count());
        assert!(
            suffix_len <= MAX_EXPORT_STATUS_PATH_CHARS,
            "export path '{status}' exceeds {MAX_EXPORT_STATUS_PATH_CHARS}-char budget"
        );
        let status_rect = ui.layout_rect(ids.status_label).unwrap();
        assert!(
            status_rect.width >= 580.0,
            "right_pane status bar too narrow: {status_rect:?}"
        );
        if let Some(exported) = app.last_export_path.take() {
            let _ = fs::remove_file(exported);
        }
    }
}
