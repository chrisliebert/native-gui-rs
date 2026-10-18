//! W2 Data Table Browser computation core (BENCH-004 / BENCH-012 / BENCH-015).
//!
//! Provides the canonical dataset generator, TableState model, TableAction enum,
//! deterministic 2,104-action W2 trace generator, and export sentinels matching
//! contract-v1 and tests/benchmarks/test_w2l_contract.py.

use crate::hash::{fnv1a_64, sha256_hex};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fmt;

pub const DEFAULT_ROWS: usize = 10_000;
pub const DEFAULT_COLUMNS: usize = 8;
pub const VIEWPORT_ROWS: usize = 40;
pub const W2_SEED: u64 = 770;
pub const W2_SCROLL_ACTIONS: usize = 1000;
pub const W2_JUMP_ACTIONS: usize = 1000;
pub const W2_EDIT_ACTIONS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableError(pub &'static str);

impl fmt::Display for TableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for TableError {}

/// 64-bit mixer matching benchmark_contracts.rs and contract-v1.json.
pub fn mix_64(seed: u64, row: u64, col: u64) -> u64 {
    (seed ^ row.wrapping_mul(6364136223846793005))
        .wrapping_add(col.wrapping_mul(1442695040888963407))
}

/// Compute cell(row, col) per BENCH-001/1.0.0 and 1.1.0 contract.
pub fn w2_cell(row: usize, col: usize) -> Value {
    match col % 4 {
        0 => json!(mix_64(W2_SEED, row as u64, col as u64) % 1000),
        1 => {
            let padding = if row % 10 == 0 { 256 } else { 8 };
            json!(format!("r{row}/c{col}/café/雪/{}", "x".repeat(padding)))
        }
        2 => json!((row + col) % 2 == 0),
        _ => json!((row / 7) % 100),
    }
}

/// Canonical row encoding `[id, [cells]]\n` in UTF-8 bytes.
pub fn w2_row_bytes(row: usize, columns: usize) -> Vec<u8> {
    let values: Vec<_> = (0..columns).map(|col| w2_cell(row, col)).collect();
    let mut bytes = serde_json::to_vec(&json!([row, values])).expect("JSON serialize row");
    bytes.push(b'\n');
    bytes
}

/// Compute sequential scroll top index per contract W2.
pub fn w2_scroll_top(i: usize, total_rows: usize) -> usize {
    if total_rows <= VIEWPORT_ROWS {
        return 0;
    }
    ((i * (total_rows - VIEWPORT_ROWS)) / (W2_SCROLL_ACTIONS - 1)).min(total_rows - VIEWPORT_ROWS)
}

/// Compute random-access jump top index per contract W2.
pub fn w2_jump_top(i: usize, total_rows: usize) -> usize {
    if total_rows <= VIEWPORT_ROWS {
        return 0;
    }
    match i {
        0 => 0,
        1 => (total_rows - VIEWPORT_ROWS) / 2,
        2 => total_rows - VIEWPORT_ROWS,
        _ => (mix_64(W2_SEED, i as u64, 0) as usize) % (total_rows - (VIEWPORT_ROWS - 1)),
    }
}

/// Compute horizontal band start per W2-L contract.
pub fn w2l_band_start(i: usize, columns: usize) -> usize {
    8 * (i % (columns / 8))
}

/// Edited row index for edit `i` per contract W2-L.
pub fn w2l_edit_row(i: usize, rows: usize) -> usize {
    (i * 7919) % rows
}

/// Updated row index for update `j` per contract W2-L.
pub fn w2l_update_row(j: usize, rows: usize) -> usize {
    (j * 7919) % rows
}

/// Baseline W2-L unedited full-grid export bytes for ground-truth checks.
pub fn w2l_export_bytes(rows: usize, columns: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in 0..rows {
        bytes.extend_from_slice(&w2_row_bytes(row, columns));
    }
    bytes
}

/// Representation of a single table row with row ID and cell values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub id: usize,
    pub cells: Vec<Value>,
}

impl TableRow {
    pub fn new(id: usize, cells: Vec<Value>) -> Self {
        Self { id, cells }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = serde_json::to_vec(&(&self.id, &self.cells)).expect("serialize TableRow");
        bytes.push(b'\n');
        bytes
    }
}

impl Serialize for TableRow {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        (&self.id, &self.cells).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for TableRow {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let (id, cells) = <(usize, Vec<Value>)>::deserialize(deserializer)?;
        Ok(TableRow { id, cells })
    }
}

/// Semantic table action representing user or runner interactions with the table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableAction {
    ScrollTo { row: usize },
    JumpBottom,
    JumpTop,
    Sort { column: usize },
    Filter { text: String },
    Select { row: usize },
    Edit { row: usize, col: usize, value: String },
    Export,
}

impl TableAction {
    pub fn from_record(record: &Value) -> Result<Self, TableError> {
        let fields = record
            .as_array()
            .ok_or(TableError("action must be a JSON array"))?;
        let name = fields
            .first()
            .and_then(Value::as_str)
            .ok_or(TableError("action must start with a string name"))?;
        let id = |val: &Value| {
            val.as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or(TableError("index must be a nonnegative integer"))
        };

        match (name, fields.as_slice()) {
            ("scroll", [_, row]) => Ok(Self::ScrollTo { row: id(row)? }),
            ("jump", [_, row]) => {
                let r = id(row)?;
                if r == 0 {
                    Ok(Self::JumpTop)
                } else {
                    Ok(Self::ScrollTo { row: r })
                }
            }
            ("jump_top", [_]) => Ok(Self::JumpTop),
            ("jump_bottom", [_]) => Ok(Self::JumpBottom),
            ("sort", [_, col]) => {
                let column = id(col).unwrap_or(3);
                Ok(Self::Sort { column })
            }
            ("filter", [_, text]) => Ok(Self::Filter {
                text: text
                    .as_str()
                    .map(|s| s.to_owned())
                    .or_else(|| text.as_i64().map(|n| n.to_string()))
                    .unwrap_or_default(),
            }),
            ("select", [_, row]) => Ok(Self::Select { row: id(row)? }),
            ("edit", [_, row, col, val]) => Ok(Self::Edit {
                row: id(row)?,
                col: id(col)?,
                value: val
                    .as_str()
                    .ok_or(TableError("edit value must be string"))?
                    .to_owned(),
            }),
            ("export", ..) => Ok(Self::Export),
            _ => Err(TableError("unknown table action or invalid shape")),
        }
    }
}

/// State model for the W2 data table browser workload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableState {
    pub total_rows: usize,
    pub columns: usize,
    pub rows: Vec<TableRow>,
    pub filtered_rows: Vec<TableRow>,
    pub selected_row: Option<TableRow>,
    pub inspected_value: Option<Vec<Value>>,
    pub viewport: Vec<TableRow>,
    pub viewport_top: usize,
    pub export_data: Vec<TableRow>,
    pub export_visible: String,
    pub export_digest: String,
}

impl Default for TableState {
    fn default() -> Self {
        Self::new(DEFAULT_ROWS, DEFAULT_COLUMNS)
    }
}

impl TableState {
    pub fn new(total_rows: usize, columns: usize) -> Self {
        let rows: Vec<TableRow> = (0..total_rows)
            .map(|r| {
                let cells: Vec<Value> = (0..columns).map(|c| w2_cell(r, c)).collect();
                TableRow::new(r, cells)
            })
            .collect();
        let filtered_rows = rows.clone();
        let initial_viewport: Vec<TableRow> = filtered_rows
            .iter()
            .take(VIEWPORT_ROWS.min(filtered_rows.len()))
            .cloned()
            .collect();

        Self {
            total_rows,
            columns,
            rows,
            filtered_rows,
            selected_row: None,
            inspected_value: None,
            viewport: initial_viewport,
            viewport_top: 0,
            export_data: Vec::new(),
            export_visible: String::new(),
            export_digest: String::new(),
        }
    }

    /// Apply filter predicate (default matches "r mod 10==0").
    pub fn apply_filter(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed == "r mod 10==0" || trimmed == "10" {
            self.filtered_rows = self.rows.iter().filter(|r| r.id % 10 == 0).cloned().collect();
        } else if trimmed == "0" || trimmed == "0 rows" {
            self.filtered_rows.clear();
        } else if trimmed == "1" || trimmed.is_empty() {
            self.filtered_rows = self.rows.clone();
        } else if let Ok(divisor) = trimmed.parse::<usize>() {
            if divisor > 0 {
                self.filtered_rows = self
                    .rows
                    .iter()
                    .filter(|r| r.id % divisor == 0)
                    .cloned()
                    .collect();
            } else {
                self.filtered_rows.clear();
            }
        } else {
            // General text match against any string cell
            self.filtered_rows = self
                .rows
                .iter()
                .filter(|r| {
                    r.cells.iter().any(|c| {
                        c.as_str()
                            .map(|s| s.contains(trimmed))
                            .unwrap_or(false)
                    })
                })
                .cloned()
                .collect();
        }
        self.set_viewport(0, VIEWPORT_ROWS);
    }

    /// Sort filtered rows by column. Column 3 triggers standard contract sort:
    /// primary column 3 asc, secondary column 0 desc, tertiary row id asc.
    pub fn apply_sort(&mut self, column: usize) {
        if column == 3 || column == 0 {
            self.filtered_rows.sort_by(|a, b| {
                let a3 = a.cells.get(3).and_then(Value::as_i64).unwrap_or(0);
                let b3 = b.cells.get(3).and_then(Value::as_i64).unwrap_or(0);
                let cmp3 = a3.cmp(&b3);
                if cmp3 != std::cmp::Ordering::Equal {
                    return cmp3;
                }
                let a0 = a.cells.get(0).and_then(Value::as_i64).unwrap_or(0);
                let b0 = b.cells.get(0).and_then(Value::as_i64).unwrap_or(0);
                let cmp0 = b0.cmp(&a0); // descending
                if cmp0 != std::cmp::Ordering::Equal {
                    return cmp0;
                }
                a.id.cmp(&b.id)
            });
        } else {
            self.filtered_rows.sort_by(|a, b| {
                let av = a.cells.get(column).and_then(Value::as_i64).unwrap_or(0);
                let bv = b.cells.get(column).and_then(Value::as_i64).unwrap_or(0);
                av.cmp(&bv).then_with(|| a.id.cmp(&b.id))
            });
        }
        self.set_viewport(0, VIEWPORT_ROWS);
    }

    /// Set visible viewport top index and row count.
    pub fn set_viewport(&mut self, top_index: usize, count: usize) {
        if self.filtered_rows.is_empty() {
            self.viewport.clear();
            self.viewport_top = 0;
            return;
        }
        let max_top = self.filtered_rows.len().saturating_sub(count);
        let actual_top = top_index.min(max_top);
        let actual_count = count.min(self.filtered_rows.len() - actual_top);
        self.viewport_top = actual_top;
        self.viewport = self.filtered_rows[actual_top..actual_top + actual_count].to_vec();
    }

    /// Select a row at given position in the filtered view.
    pub fn select_row(&mut self, position: usize) {
        if position < self.filtered_rows.len() {
            let row = self.filtered_rows[position].clone();
            self.inspected_value = Some(row.cells.clone());
            self.selected_row = Some(row);
        }
    }

    /// Edit a specific cell in the filtered row view.
    pub fn edit_cell(&mut self, position: usize, col: usize, value: impl Into<String>) {
        if position < self.filtered_rows.len() && col < self.columns {
            self.filtered_rows[position].cells[col] = json!(value.into());
        }
    }

    /// Export all matching rows and calculate SHA-256 digest and visible sentinel.
    pub fn export(&mut self) -> Vec<u8> {
        self.export_data = self.filtered_rows.clone();
        let mut bytes = Vec::with_capacity(self.export_data.len() * 128);
        for row in &self.export_data {
            bytes.extend_from_slice(&row.to_bytes());
        }
        self.export_digest = sha256_hex(&bytes);
        self.export_visible = format!("Exported {}", self.filtered_rows.len());
        bytes
    }

    /// Apply a single TableAction to mutate the table state.
    pub fn apply(&mut self, action: TableAction) -> Result<(), TableError> {
        match action {
            TableAction::ScrollTo { row } => {
                self.set_viewport(row, VIEWPORT_ROWS);
            }
            TableAction::JumpTop => {
                self.set_viewport(0, VIEWPORT_ROWS);
            }
            TableAction::JumpBottom => {
                let max_top = self.filtered_rows.len().saturating_sub(VIEWPORT_ROWS);
                self.set_viewport(max_top, VIEWPORT_ROWS);
            }
            TableAction::Sort { column } => {
                self.apply_sort(column);
            }
            TableAction::Filter { text } => {
                self.apply_filter(&text);
            }
            TableAction::Select { row } => {
                self.select_row(row);
            }
            TableAction::Edit { row, col, value } => {
                if col >= self.columns {
                    return Err(TableError("column index out of bounds"));
                }
                self.edit_cell(row, col, value);
            }
            TableAction::Export => {
                self.export();
            }
        }
        Ok(())
    }
}

/// Generate the frozen 2,104-action W2 table trace sequence.
pub fn generate_w2_trace() -> Vec<TableAction> {
    generate_w2_trace_for(DEFAULT_ROWS, DEFAULT_COLUMNS)
}

/// Generate W2 table actions for arbitrary row/column configurations.
pub fn generate_w2_trace_for(rows: usize, _columns: usize) -> Vec<TableAction> {
    let m_count = rows / 10;
    let mut trace = Vec::with_capacity(2 + W2_SCROLL_ACTIONS + W2_JUMP_ACTIONS + 1 + W2_EDIT_ACTIONS + 1);

    trace.push(TableAction::Filter {
        text: "r mod 10==0".to_string(),
    });
    trace.push(TableAction::Sort { column: 3 });

    for i in 0..W2_SCROLL_ACTIONS {
        trace.push(TableAction::ScrollTo {
            row: w2_scroll_top(i, m_count),
        });
    }

    for i in 0..W2_JUMP_ACTIONS {
        if i == 0 {
            trace.push(TableAction::JumpTop);
        } else if i == 2 {
            trace.push(TableAction::JumpBottom);
        } else {
            trace.push(TableAction::ScrollTo {
                row: w2_jump_top(i, m_count),
            });
        }
    }

    trace.push(TableAction::Select { row: m_count / 2 });

    for i in 0..W2_EDIT_ACTIONS.min(m_count) {
        trace.push(TableAction::Edit {
            row: i,
            col: 1,
            value: format!("edit{i}"),
        });
    }

    trace.push(TableAction::Export);
    assert_eq!(trace.len(), 2104);
    trace
}

/// Independent ground-truth oracle for W2 data table verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct W2Oracle {
    pub match_count: usize,
    pub ordered_ids: Vec<usize>,
    pub export_digest: String,
    pub export_visible: String,
    pub export_fingerprint: String,
    pub export_bytes_len: usize,
}

pub fn w2_oracle(rows: usize, columns: usize) -> W2Oracle {
    let mut ids: Vec<usize> = (0..rows).filter(|r| r % 10 == 0).collect();
    ids.sort_by(|&a, &b| {
        let a3 = (a / 7) % 100;
        let b3 = (b / 7) % 100;
        let cmp3 = a3.cmp(&b3);
        if cmp3 != std::cmp::Ordering::Equal {
            return cmp3;
        }
        let a0 = mix_64(W2_SEED, a as u64, 0) % 1000;
        let b0 = mix_64(W2_SEED, b as u64, 0) % 1000;
        let cmp0 = b0.cmp(&a0);
        if cmp0 != std::cmp::Ordering::Equal {
            return cmp0;
        }
        a.cmp(&b)
    });

    let m_count = ids.len();
    let mut export_bytes = Vec::new();
    for (i, &r) in ids.iter().enumerate() {
        let mut cells: Vec<Value> = (0..columns).map(|c| w2_cell(r, c)).collect();
        if i < 100.min(m_count) {
            cells[1] = json!(format!("edit{i}"));
        }
        let row_val = json!([r, cells]);
        let mut line = serde_json::to_vec(&row_val).expect("serialize row");
        line.push(b'\n');
        export_bytes.extend_from_slice(&line);
    }

    let export_digest = sha256_hex(&export_bytes);
    let fp = fnv1a_64(&export_bytes);
    let export_fingerprint = format!("{fp:016x}");

    W2Oracle {
        match_count: m_count,
        ordered_ids: ids,
        export_digest,
        export_visible: format!("Exported {m_count}"),
        export_fingerprint,
        export_bytes_len: export_bytes.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_cells_match_benchmark_contracts() {
        assert_eq!(w2_cell(0, 0), json!(770));
        assert_eq!(w2_cell(1, 0), json!(239));
        assert_eq!(w2_cell(7, 3), json!(1));
        assert_eq!(w2_cell(999999, 31), json!(57));

        let row1_bytes = w2_row_bytes(1, 4);
        assert_eq!(
            std::str::from_utf8(&row1_bytes).unwrap(),
            "[1,[239,\"r1/c1/café/雪/xxxxxxxx\",false,0]]\n"
        );
    }

    #[test]
    fn table_state_initial_invariants() {
        let state = TableState::default();
        assert_eq!(state.total_rows, 10_000);
        assert_eq!(state.columns, 8);
        assert_eq!(state.rows.len(), 10_000);
        assert_eq!(state.filtered_rows.len(), 10_000);
        assert_eq!(state.viewport.len(), 40);
        assert_eq!(state.viewport[0].id, 0);
    }

    #[test]
    fn w2_filter_sort_navigation_and_export_lifecycle() {
        let mut state = TableState::default();

        // 1. Filter
        state.apply(TableAction::Filter {
            text: "r mod 10==0".into(),
        }).unwrap();
        assert_eq!(state.filtered_rows.len(), 1000);

        // 2. Sort
        state.apply(TableAction::Sort { column: 3 }).unwrap();
        let oracle = w2_oracle(10_000, 8);
        let current_ids: Vec<usize> = state.filtered_rows.iter().map(|r| r.id).collect();
        assert_eq!(current_ids, oracle.ordered_ids);

        // 3. Scrolls and jumps
        state.apply(TableAction::ScrollTo { row: 500 }).unwrap();
        assert_eq!(state.viewport_top, 500);
        assert_eq!(state.viewport.len(), 40);

        state.apply(TableAction::JumpTop).unwrap();
        assert_eq!(state.viewport_top, 0);

        state.apply(TableAction::JumpBottom).unwrap();
        assert_eq!(state.viewport_top, 960);

        // 4. Select
        state.apply(TableAction::Select { row: 500 }).unwrap();
        assert!(state.selected_row.is_some());
        assert_eq!(state.selected_row.as_ref().unwrap().id, oracle.ordered_ids[500]);

        // 5. 100 Edits
        for i in 0..100 {
            state.apply(TableAction::Edit {
                row: i,
                col: 1,
                value: format!("edit{i}"),
            }).unwrap();
        }

        // 6. Export
        state.apply(TableAction::Export).unwrap();
        assert_eq!(state.export_visible, "Exported 1000");
        assert_eq!(state.export_digest, oracle.export_digest);
        assert_eq!(
            state.export_digest,
            "49525025d80cc463ecacbe4d76eeb4355d4017f046b23f35aaa639b0d0dea026"
        );
    }

    #[test]
    fn w2_trace_replay_matches_oracle_verbatim() {
        let trace = generate_w2_trace();
        assert_eq!(trace.len(), 2104);

        let mut state = TableState::default();
        for action in trace {
            state.apply(action).expect("valid action execution");
        }

        let oracle = w2_oracle(10_000, 8);
        assert_eq!(state.export_visible, "Exported 1000");
        assert_eq!(state.export_digest, oracle.export_digest);
        assert_eq!(
            state.export_digest,
            "49525025d80cc463ecacbe4d76eeb4355d4017f046b23f35aaa639b0d0dea026"
        );
    }

    #[test]
    fn w2l_contract_ground_truth_export_fixtures() {
        let export = w2l_export_bytes(10_000, 8);
        assert_eq!(export.len(), 1428266);
        assert_eq!(
            sha256_hex(&export),
            "575a4f294f8d2a0d6a1a5af45241494b211207f2f47414119c34406cc3ef576d"
        );
        let fp = fnv1a_64(&export);
        assert_eq!(format!("{fp:016x}"), "644e8476c198f1e6");
    }
}
