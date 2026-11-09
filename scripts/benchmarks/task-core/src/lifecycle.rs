//! W6: Lifecycle and Sustained Responsiveness workload model and independent oracle.
//!
//! Defined in BENCH-001/1.0.0 Section 3.5 (BENCH-011 / B-781).
//! Persistent parent retains the seed-773 identity and W2 10000x8 resident dataset.
//! 100 cycles: each opens a real secondary view, populates, acknowledges first
//! action, filters `r mod 10 == 0`, sorts (column 3 asc, column 0 desc, ID asc),
//! jumps to first/middle/last matching viewport, selects middle row, edits column 1
//! to `"cycle<i>"`, verifies reopened cell, exports 1000 rows.
//! Edits use a per-view overlay discarded on close: next cycle must see pristine seed data.

use crate::hash::sha256_hex;
use crate::table::{mix_64, TableRow};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt;

pub const W6_SEED: u64 = 773;
pub const W6_TOTAL_ROWS: usize = 10000;
pub const W6_COLUMNS: usize = 8;
pub const W6_CYCLES: usize = 100;
pub const W6_DRAIN_TIMEOUT_S: u64 = 10;
pub const W6_CYCLE_QUIESCE_S: u64 = 5;
pub const W6_FINAL_QUIESCE_S: u64 = 30;
pub const W6_BASELINE_QUIESCE_S: u64 = 30;
pub const W6_EXPORT_ROWS: usize = 1000;
pub const W6_MIDDLE_ROW_INDEX: usize = 500;
pub const W6_MIDDLE_ROW_ID: usize = 6640;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleError(pub &'static str);

impl fmt::Display for LifecycleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for LifecycleError {}

/// Compute cell value for W6 10000x8 dataset with seed 773.
pub fn w6_cell(row: usize, col: usize) -> Value {
    match col % 4 {
        0 => json!(mix_64(W6_SEED, row as u64, col as u64) % 1000),
        1 => {
            let padding = if row % 10 == 0 { 256 } else { 8 };
            json!(format!("r{row}/c{col}/café/雪/{}", "x".repeat(padding)))
        }
        2 => json!((row + col) % 2 == 0),
        _ => json!((row / 7) % 100),
    }
}

/// Compute canonical UTF-8 row bytes `[id, [cells]]\n`.
pub fn w6_row_bytes(row: usize, columns: usize) -> Vec<u8> {
    let cells: Vec<_> = (0..columns).map(|col| w6_cell(row, col)).collect();
    let mut bytes = serde_json::to_vec(&json!([row, cells])).expect("JSON serialize row");
    bytes.push(b'\n');
    bytes
}

/// Build the initial 10000-row resident dataset for W6.
pub fn w6_initial_dataset() -> Vec<TableRow> {
    (0..W6_TOTAL_ROWS)
        .map(|row| {
            let cells = (0..W6_COLUMNS).map(|col| w6_cell(row, col)).collect();
            TableRow::new(row, cells)
        })
        .collect()
}

/// Computes sorted matching row IDs for W6 `r mod 10 == 0` filter and
/// `(col3 asc, col0 desc, id asc)` sort order.
pub fn w6_sorted_matching_row_ids() -> Vec<usize> {
    let mut matching: Vec<usize> = (0..W6_TOTAL_ROWS).filter(|r| r % 10 == 0).collect();
    matching.sort_by(|&a, &b| {
        let a_c3 = (a / 7) % 100;
        let b_c3 = (b / 7) % 100;
        if a_c3 != b_c3 {
            return a_c3.cmp(&b_c3);
        }

        let a_c0 = mix_64(W6_SEED, a as u64, 0) % 1000;
        let b_c0 = mix_64(W6_SEED, b as u64, 0) % 1000;
        if a_c0 != b_c0 {
            // col0 descending
            return b_c0.cmp(&a_c0);
        }

        // id ascending
        a.cmp(&b)
    });
    matching
}

/// State for a single secondary view within a cycle.
#[derive(Debug, Clone)]
pub struct W6CycleView {
    pub cycle: usize,
    pub sorted_rows: Vec<usize>,
    pub overlays: BTreeMap<usize, String>,
    pub selected_row: Option<usize>,
    pub viewport_top: usize,
    pub export_digest: String,
    pub export_visible: String,
}

impl W6CycleView {
    pub fn open(cycle: usize) -> Self {
        let sorted_rows = w6_sorted_matching_row_ids();
        Self {
            cycle,
            sorted_rows,
            overlays: BTreeMap::new(),
            selected_row: None,
            viewport_top: 0,
            export_digest: String::new(),
            export_visible: String::new(),
        }
    }

    /// Navigate viewport through first (0), middle (500), and last (960) matching rows.
    pub fn perform_jumps(&mut self) -> [usize; 3] {
        let jumps = [0, 500, 960];
        self.viewport_top = jumps[2];
        jumps
    }

    /// Select the middle matching row (index 500, row ID 6640).
    pub fn select_middle_row(&mut self) -> usize {
        let row_id = self.sorted_rows[W6_MIDDLE_ROW_INDEX];
        self.selected_row = Some(row_id);
        row_id
    }

    /// Edit column 1 of middle matching row to `"cycle<i>"`.
    pub fn edit_middle_row(&mut self, value: String) {
        let row_id = self.sorted_rows[W6_MIDDLE_ROW_INDEX];
        self.overlays.insert(row_id, value);
    }

    /// Verify the reopened cell value in this view.
    pub fn verify_cell(&self, row_id: usize, col: usize) -> Option<Value> {
        if col == 1 {
            if let Some(val) = self.overlays.get(&row_id) {
                return Some(json!(val));
            }
        }
        if row_id < W6_TOTAL_ROWS && col < W6_COLUMNS {
            Some(w6_cell(row_id, col))
        } else {
            None
        }
    }

    /// Export 1000 rows in sorted matching order with active overlays applied.
    pub fn export(&mut self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(1000 * 300);
        for &row_id in &self.sorted_rows {
            let cells: Vec<Value> = (0..W6_COLUMNS)
                .map(|col| {
                    if col == 1 {
                        if let Some(val) = self.overlays.get(&row_id) {
                            return json!(val);
                        }
                    }
                    w6_cell(row_id, col)
                })
                .collect();
            let mut line = serde_json::to_vec(&json!([row_id, cells])).expect("JSON serialize row");
            line.push(b'\n');
            bytes.extend_from_slice(&line);
        }
        self.export_digest = sha256_hex(&bytes);
        self.export_visible = format!("Exported {}", self.sorted_rows.len());
        bytes
    }
}

/// Lifecycle tracking across all 100 cycles.
#[derive(Debug, Clone)]
pub struct W6LifecycleManager {
    pub parent_dataset_sha256: String,
    pub cycle_results: Vec<W6CycleSummary>,
    pub final_plateau_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct W6CycleSummary {
    pub cycle: usize,
    pub middle_row_id: usize,
    pub reopen_latency_ns: u64,
    pub export_digest: String,
    pub retained_memory_bytes: u64,
    pub surviving_child_processes: usize,
}

impl Default for W6LifecycleManager {
    fn default() -> Self {
        Self::new()
    }
}

impl W6LifecycleManager {
    pub fn new() -> Self {
        let mut bytes = Vec::with_capacity(W6_TOTAL_ROWS * 256);
        for row in 0..W6_TOTAL_ROWS {
            bytes.extend_from_slice(&w6_row_bytes(row, W6_COLUMNS));
        }
        let parent_dataset_sha256 = sha256_hex(&bytes);
        Self {
            parent_dataset_sha256,
            cycle_results: Vec::with_capacity(W6_CYCLES),
            final_plateau_bytes: 0,
        }
    }

    /// Run full deterministic cycle `cycle_idx` in memory and return cycle summary.
    pub fn execute_cycle(&mut self, cycle_idx: usize, reopen_latency_ns: u64) -> W6CycleSummary {
        let mut view = W6CycleView::open(cycle_idx);
        view.perform_jumps();
        let mid_id = view.select_middle_row();
        view.edit_middle_row(format!("cycle{cycle_idx}"));
        assert_eq!(
            view.verify_cell(mid_id, 1),
            Some(json!(format!("cycle{cycle_idx}")))
        );
        view.export();

        let summary = W6CycleSummary {
            cycle: cycle_idx,
            middle_row_id: mid_id,
            reopen_latency_ns,
            export_digest: view.export_digest.clone(),
            retained_memory_bytes: 0,
            surviving_child_processes: 0,
        };
        self.cycle_results.push(summary.clone());
        summary
    }
}

/// Ground-truth oracle for W6 lifecycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct W6Oracle {
    pub parent_dataset_sha256: String,
    pub baseline_export_sha256: String,
    pub middle_row_id: usize,
    pub cycle_0_export_sha256: String,
    pub cycle_1_export_sha256: String,
    pub cycle_99_export_sha256: String,
}

impl Default for W6Oracle {
    fn default() -> Self {
        Self::golden()
    }
}

impl W6Oracle {
    pub fn golden() -> Self {
        Self {
            parent_dataset_sha256:
                "c566faab4a16fa7bec9c7e32a552ec69f5790f8ef4b9f4abaff59b868eb341c8".to_string(),
            baseline_export_sha256:
                "b2cc9936d9b3efc085df6d30450c9b0af5bbe6134b6fb4519320a6fab2a6502b".to_string(),
            middle_row_id: W6_MIDDLE_ROW_ID,
            cycle_0_export_sha256:
                "533a02f9cec8cf84612398efc4c0d7cd709ec33b305a5ccd54539b5bf468209c".to_string(),
            cycle_1_export_sha256:
                "784890d922196f29b0b70ac4dd31f82f525f1ef407c5131a9a47b25ad32e3680".to_string(),
            cycle_99_export_sha256:
                "6aa7bb65628679af385420ee888531aa262d718b2e0e285f10927b758ed8f9f2".to_string(),
        }
    }

    /// Computes exact export digest for any cycle `0..100`.
    pub fn cycle_export_sha256(&self, cycle: usize) -> String {
        let mut view = W6CycleView::open(cycle);
        view.edit_middle_row(format!("cycle{cycle}"));
        view.export();
        view.export_digest
    }
}

pub fn w6_oracle() -> W6Oracle {
    W6Oracle::golden()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_matching_count_and_middle_id() {
        let sorted = w6_sorted_matching_row_ids();
        assert_eq!(sorted.len(), W6_EXPORT_ROWS);
        assert_eq!(sorted[W6_MIDDLE_ROW_INDEX], W6_MIDDLE_ROW_ID);
        assert_eq!(sorted[0], 0);
        assert_eq!(sorted[W6_EXPORT_ROWS - 1], 8390);
    }

    #[test]
    fn golden_oracle_digests_match_independent_computation() {
        let oracle = w6_oracle();

        // Check baseline (no edit)
        let mut base_view = W6CycleView::open(0);
        base_view.export();
        assert_eq!(base_view.export_digest, oracle.baseline_export_sha256);

        // Check cycle 0, 1, 99
        assert_eq!(oracle.cycle_export_sha256(0), oracle.cycle_0_export_sha256);
        assert_eq!(oracle.cycle_export_sha256(1), oracle.cycle_1_export_sha256);
        assert_eq!(oracle.cycle_export_sha256(99), oracle.cycle_99_export_sha256);

        // Check parent dataset digest
        let mgr = W6LifecycleManager::new();
        assert_eq!(mgr.parent_dataset_sha256, oracle.parent_dataset_sha256);
    }

    #[test]
    fn view_overlay_discard_between_cycles() {
        let mut mgr = W6LifecycleManager::new();
        let c0 = mgr.execute_cycle(0, 100_000);
        assert_eq!(c0.export_digest, w6_oracle().cycle_0_export_sha256);

        // Pristine secondary view for cycle 1 must not carry cycle 0 edits
        let c1 = mgr.execute_cycle(1, 105_000);
        assert_eq!(c1.export_digest, w6_oracle().cycle_1_export_sha256);
        assert_ne!(c0.export_digest, c1.export_digest);
    }
}
