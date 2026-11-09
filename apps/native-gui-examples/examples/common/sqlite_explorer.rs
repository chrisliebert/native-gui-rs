//! Backend-agnostic SQLite explorer model and UI shell.
//!
//! Provides:
//! - Pure-Rust read-only SQLite schema inspection and query engine
//! - Schema details: tables, columns, types, nullability, PKs, and foreign keys
//! - Schema diagram preview (ASCII ER diagram and Mermaid format)
//! - SQL query execution with strict read-only enforcement (mutations refused)
//! - Bounded query results with cancellation token support
//! - Paginated tabular result grid with sortable columns
//! - Full UI shell built with `WidgetKind::SplitPane`, `ListView`, `TextArea`,
//!   `DataGrid`, buttons, and status bar.

use native_gui::toolbar::{ToolDisplay, ToolId, ToolSpec, ToolbarItem};
use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, MenuId, MenuItemId, Ui, UiEvent, WidgetId,
    WidgetKind,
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

    /// Generates an ASCII ER diagram of the database schema (B-1372).
    pub fn generate_schema_diagram(&self) -> String {
        let mut out = String::new();
        out.push_str("=== DATABASE SCHEMA ER DIAGRAM ===\n\n");

        let box_width = 42;
        for name in &self.table_order {
            if let Some(table) = self.tables.get(&name.to_lowercase()) {
                let pk_col = table
                    .columns
                    .iter()
                    .find(|c| c.is_pk)
                    .map(|c| c.name.as_str())
                    .unwrap_or("none");
                let header = format!(" {} [PK: {}] ", table.name, pk_col);
                out.push_str(&format!("┌{:─^width$}┐\n", header, width = box_width));

                let col_names: Vec<&str> = table
                    .columns
                    .iter()
                    .filter(|c| !c.is_pk)
                    .map(|c| c.name.as_str())
                    .collect();

                let mut col_line = String::new();
                for (i, cname) in col_names.iter().enumerate() {
                    let sep = if i + 1 < col_names.len() { ", " } else { "" };
                    let item = format!("{cname}{sep}");
                    if !col_line.is_empty()
                        && col_line.chars().count() + item.chars().count() > box_width - 4
                    {
                        let pad = (box_width - 2).saturating_sub(col_line.chars().count());
                        out.push_str(&format!("│ {col_line}{:width$}│\n", "", width = pad));
                        col_line.clear();
                    }
                    col_line.push_str(&item);
                }
                if !col_line.is_empty() {
                    let pad = (box_width - 2).saturating_sub(col_line.chars().count());
                    out.push_str(&format!("│ {col_line}{:width$}│\n", "", width = pad));
                }

                out.push_str(&format!("└{:─^width$}┘\n", "", width = box_width));

                if !table.foreign_keys.is_empty() {
                    for fk in &table.foreign_keys {
                        out.push_str(&format!("  │ (FK: {})\n", fk.from_col));
                        out.push_str(&format!("  └───> {}({})\n", fk.to_table, fk.to_col));
                    }
                }
                out.push('\n');
            }
        }
        out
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

/// Checks whether a query starts with a forbidden mutating statement keyword.
pub fn check_mutation_forbidden(sql: &str) -> Result<(), SqlError> {
    let trimmed = sql.trim();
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

    // Enforce read-only constraint
    check_mutation_forbidden(sql)?;

    let trimmed = sql.trim().trim_end_matches(';').trim();
    if trimmed.is_empty() {
        return Ok(QueryResult::empty());
    }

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
            execution_duration: start_time.elapsed(),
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
            execution_duration: start_time.elapsed(),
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
            execution_duration: start_time.elapsed(),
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
                }
            }
        }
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

    Ok(QueryResult {
        columns: output_cols,
        rows: output_rows,
        execution_duration: start_time.elapsed(),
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

fn project_columns(
    selected_cols: &[String],
    schema_cols: &[JoinedCol],
    rows: &[Vec<SqlValue>],
) -> Result<(Vec<String>, Vec<Vec<SqlValue>>), SqlError> {
    if selected_cols.len() == 1 && selected_cols[0] == "*" {
        let names = schema_cols.iter().map(|c| c.col_name.clone()).collect();
        return Ok((names, rows.to_vec()));
    }

    // Check count(*)
    let norm_count = selected_cols[0].replace(' ', "").to_uppercase();
    if selected_cols.len() == 1 && norm_count == "COUNT(*)" {
        return Ok((
            vec!["count(*)".to_string()],
            vec![vec![SqlValue::Integer(rows.len() as i64)]],
        ));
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
    pub schema_info: WidgetId,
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
    /// Dataset reloaded by File › Open Sample Database.
    pub sample_loader: fn() -> Database,
    recent_paths: Vec<PathBuf>,
    recent_list: Option<WidgetId>,
    recent_store: Option<PathBuf>,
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
        ui.set_size(window, 1024, 700)?;

        match ui.set_file_drop_target(window, true) {
            Ok(()) | Err(native_gui::GuiError::UnsupportedCapability(_)) => {}
            Err(e) => return Err(e),
        }
        self.recent_store = Some(
            ui.app_data_dir()?
                .join("native-gui/sqlite-explorer/recent.json"),
        );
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

        // Split Pane (Horizontal split: Left schema, Right query & results)
        let split_pane = ui.create(WidgetKind::SplitPane, None)?;
        ui.set_container_direction(split_pane, ContainerDirection::Horizontal)?;
        ui.attach(root, split_pane)?;
        ui.set_flex_grow(split_pane, 1.0)?;

        // --- Left Pane: Schema & Table navigation ---
        let left_pane = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(left_pane, ContainerDirection::Vertical)?;
        ui.set_container_gap(left_pane, 6)?;
        ui.attach(split_pane, left_pane)?;
        ui.set_min_size(left_pane, 340, 0)?;
        ui.set_flex_grow(left_pane, 0.36)?;

        let schema_title = ui.create(WidgetKind::Label, Some("Tables in Database:"))?;
        ui.attach(left_pane, schema_title)?;

        let table_list = ui.create(WidgetKind::ListView, None)?;
        ui.attach(left_pane, table_list)?;
        ui.set_data_list_items(table_list, &self.db.table_order)?;
        let _ = ui.set_selected_index(table_list, 0);
        ui.set_size(table_list, 330, 115)?;
        ui.set_min_size(table_list, 330, 115)?;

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

        let btn_first_page = ui.create(WidgetKind::Button, Some("<<"))?;
        ui.attach(page_bar, btn_first_page)?;
        ui.set_size(btn_first_page, 40, 26)?;
        ui.set_icon(btn_first_page, Some(IconRole::NavigateBack))?;

        let btn_prev_page = ui.create(WidgetKind::Button, Some("< Prev"))?;
        ui.attach(page_bar, btn_prev_page)?;
        ui.set_size(btn_prev_page, 70, 26)?;
        ui.set_icon(btn_prev_page, Some(IconRole::NavigateBack))?;

        let lbl_page_info = ui.create(WidgetKind::Label, Some("Page 1 of 1 (0 rows)"))?;
        ui.attach(page_bar, lbl_page_info)?;
        ui.set_min_size(lbl_page_info, 180, 26)?;

        let btn_next_page = ui.create(WidgetKind::Button, Some("Next >"))?;
        ui.attach(page_bar, btn_next_page)?;
        ui.set_size(btn_next_page, 70, 26)?;
        ui.set_icon(btn_next_page, Some(IconRole::NavigateForward))?;

        let btn_last_page = ui.create(WidgetKind::Button, Some(">>"))?;
        ui.attach(page_bar, btn_last_page)?;
        ui.set_size(btn_last_page, 40, 26)?;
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
            schema_info,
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
        let recent_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(recent_list, "Recent databases (activate to open)")?;
        ui.set_min_size(recent_list, 160, 64)?;
        ui.attach(root, recent_list)?;
        ui.set_data_list_items(
            recent_list,
            &self
                .recent_paths
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>(),
        )?;
        self.recent_list = Some(recent_list);
        self.ids = Some(ids);

        // Run initial query to populate results
        self.run_query_internal(ui)?;
        self.sync_menu_state(ui)?;

        ui.show(window)?;

        Ok(window)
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
        // is not reduced by the menu bar height on Win32.
        ui.set_size(window, 1024, 700)?;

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
                self.recent_paths.retain(|p| p != &path);
                self.recent_paths.insert(0, path);
                self.recent_paths.truncate(10);
                if let Some(list) = self.recent_list {
                    ui.set_data_list_items(
                        list,
                        &self
                            .recent_paths
                            .iter()
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>(),
                    )?;
                }
                self.status_message =
                    "Opened read-only snapshot (demo SELECT subset; optional sqlite3 CLI)".into();
                if let Some(path) = &self.recent_store {
                    let result = (|| -> Result<(), String> {
                        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                        let temp = path.with_extension("json.tmp");
                        fs::write(
                            &temp,
                            serde_json::to_vec(&self.recent_paths).map_err(|e| e.to_string())?,
                        )
                        .and_then(|()| fs::rename(temp, path))
                        .map_err(|e| e.to_string())
                    })();
                    if let Err(e) = result {
                        self.status_message
                            .push_str(&format!("; recents not saved: {e}"));
                    }
                }
                ui.set_text(ids.status_label, &self.status_message)?;
            }
        }
        Ok(())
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
                        format!("Exported {rows} rows to {}", path.display())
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
        let text = match self.schema_mode {
            SchemaViewMode::Details => {
                let _ = ui.set_text(ids.btn_mode_details, "● Schema Details");
                let _ = ui.set_text(ids.btn_mode_diagram, "ER Diagram");
                match &self.selected_table {
                    Some(t) => self.db.table_schema_summary(t),
                    None => "No table selected".to_string(),
                }
            }
            SchemaViewMode::Diagram => {
                let _ = ui.set_text(ids.btn_mode_details, "Schema Details");
                let _ = ui.set_text(ids.btn_mode_diagram, "● ER Diagram");
                self.db.generate_schema_diagram()
            }
        };
        ui.set_text(ids.schema_info, &text)?;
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
                self.status_message = format!(
                    "{} rows returned in {:.2?} · Read-only active{}",
                    self.query_result.total_matched_rows,
                    self.query_result.execution_duration,
                    cap_str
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

        // Apply column widths so all columns fit without clipping (B-1144).
        for (col_idx, col_name) in self.query_result.columns.iter().enumerate() {
            let col_lower = col_name.to_lowercase();
            let width = match col_lower.as_str() {
                "id" | "cid" | "pk" => 50,
                "username" | "name" | "title" => 130,
                "email" => 165,
                "role" | "status" | "type" => 75,
                "avatar" | "blob" | "image" => 95,
                "created_at" | "updated_at" | "date" | "timestamp" => 135,
                _ => {
                    let max_len = rows
                        .iter()
                        .map(|r| r.get(col_idx).map(|s| s.len()).unwrap_or(0))
                        .max()
                        .unwrap_or(col_name.len())
                        .max(col_name.len());
                    ((max_len as i32) * 8 + 20).clamp(50, 240)
                }
            };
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
        let via_menu = label_text(&ui, ids.schema_info);
        assert!(via_menu.contains("DATABASE SCHEMA ER DIAGRAM"));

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
            label_text(&ui, ids.schema_info),
            via_menu,
            "menu and toolbar render the same schema view"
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
        let path = status
            .strip_prefix("Exported 5 rows to ")
            .expect("status reports the export path")
            .to_string();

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
        let path2 = status2
            .strip_prefix("Exported 5 rows to ")
            .expect("status reports the export path")
            .to_string();
        let sorted = fs::read_to_string(&path2).expect("re-export exists");
        assert_ne!(sorted, ascending, "export follows the active sort order");
        assert_eq!(sorted.lines().count(), 6);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&path2);
    }
}
