//! Mock-only prototype for DX-009 keyed collection updates (backlog B-263).
//!
//! **SUPERSEDED / RETIRED**: The DX-009 keyed collection update model is fully
//! implemented in core (`src/widgets.rs`, `src/ui.rs`) and native backends
//! (Win32 B-568, GTK B-569, Cocoa B-570) with live adoption in `gui_file_manager`
//! and `gui_photo_gallery` (B-571). This prototype is retained for historical
//! specification reference.
//!
//! The design lives in `docs/roadmaps/widget-expansion-roadmap.md` ("Keyed collection
//! updates (DX-009)"); this file was its executable specification, following the
//! `canvas_api_prototype` pattern.

use std::collections::{HashMap, HashSet};

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{GuiResult, Ui, WidgetId, WidgetKind};

/// Application-owned row identity. The model never mints or reuses one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RowKey(pub u64);

/// One keyed row: identity plus the cells the widget renders.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowSet {
    pub key: RowKey,
    pub cells: Vec<String>,
}

impl RowSet {
    /// Builds a row from a key and its cells.
    pub fn new(key: u64, cells: &[&str]) -> Self {
        Self {
            key: RowKey(key),
            cells: cells.iter().map(|cell| (*cell).to_owned()).collect(),
        }
    }

    /// Single-cell rendering used by `DataList`/`ListView`.
    pub fn text(&self) -> String {
        self.cells.first().cloned().unwrap_or_default()
    }
}

/// What an apply changed; an all-zero delta means the backend was not touched.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct RowDelta {
    pub inserted: usize,
    pub updated: usize,
    pub removed: usize,
    pub moved: usize,
    pub unchanged: usize,
}

impl RowDelta {
    /// True when keys, order, and cells are all identical to the previous set.
    pub fn is_noop(&self) -> bool {
        self.inserted == 0 && self.updated == 0 && self.removed == 0 && self.moved == 0
    }
}

/// Rejection reasons for a keyed apply (typed and non-destructive).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiffError {
    DuplicateKey(u64),
}

/// Classifies `new_rows` against `old_rows` without touching either.
///
/// Counts each new row once: `inserted` when the key is new, `updated` when
/// cells differ (a moved-and-edited row counts as updated), `moved` when the
/// cells are identical but the index changed, `unchanged` otherwise; `removed`
/// counts old keys missing from the new set.
pub fn diff(old_rows: &[RowSet], new_rows: &[RowSet]) -> Result<RowDelta, DiffError> {
    let mut seen: HashSet<u64> = HashSet::new();
    for row in new_rows {
        if !seen.insert(row.key.0) {
            return Err(DiffError::DuplicateKey(row.key.0));
        }
    }

    let old_index: HashMap<u64, usize> = old_rows
        .iter()
        .enumerate()
        .map(|(index, row)| (row.key.0, index))
        .collect();
    let new_index: HashMap<u64, usize> = new_rows
        .iter()
        .enumerate()
        .map(|(index, row)| (row.key.0, index))
        .collect();

    let mut delta = RowDelta::default();
    for (new_pos, row) in new_rows.iter().enumerate() {
        match old_index.get(&row.key.0) {
            None => delta.inserted += 1,
            Some(&old_pos) => {
                if old_rows[old_pos].cells != row.cells {
                    delta.updated += 1;
                } else if old_pos != new_pos {
                    delta.moved += 1;
                } else {
                    delta.unchanged += 1;
                }
            }
        }
    }
    delta.removed = old_rows
        .iter()
        .filter(|row| !new_index.contains_key(&row.key.0))
        .count();
    Ok(delta)
}

/// Rows plus the selected key — the reference behaviour every lane must match.
#[derive(Default)]
pub struct KeyedList {
    rows: Vec<RowSet>,
    selected: Option<RowKey>,
}

/// What an apply did: the delta plus the selection outcome the event carries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ApplyReport {
    pub delta: RowDelta,
    /// New index of the selected key, when it survived.
    pub selection_index: Option<usize>,
    /// True when this apply removed the selected key.
    pub selection_cleared: bool,
}

impl KeyedList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn rows(&self) -> &[RowSet] {
        &self.rows
    }

    pub fn selected(&self) -> Option<RowKey> {
        self.selected
    }

    /// Programmatic selection (an app maps a `SelectionChanged` index to a key).
    pub fn select(&mut self, key: Option<RowKey>) {
        self.selected = key;
    }

    /// Index the selected key currently occupies, if any.
    pub fn selection_index(&self) -> Option<usize> {
        self.selected
            .and_then(|key| self.rows.iter().position(|row| row.key == key))
    }

    /// Applies `new_rows`; duplicate keys reject the call without changing state.
    pub fn apply(&mut self, new_rows: Vec<RowSet>) -> Result<ApplyReport, DiffError> {
        let delta = diff(&self.rows, &new_rows)?;
        if delta.is_noop() {
            return Ok(ApplyReport {
                delta,
                selection_index: self.selection_index(),
                selection_cleared: false,
            });
        }
        self.rows = new_rows;
        let selection_index = self.selection_index();
        let selection_cleared = self.selected.is_some() && selection_index.is_none();
        if selection_cleared {
            self.selected = None;
        }
        Ok(ApplyReport {
            delta,
            selection_index,
            selection_cleared,
        })
    }
}

/// Applies the model to a Mock `DataList`, writing only when something changed.
///
/// Returns `true` when a widget setter actually ran. This is the DX-005
/// contract (no write for unchanged rows) extended with keyed selection
/// preservation. Clearing a removed selection has no shared setter yet; the
/// prototype reports it through `ApplyReport` and leaves the widget value
/// alone, which the design's open-points note tracks.
pub fn apply_to_data_list(
    ui: &mut Ui<MockBackend>,
    list: WidgetId,
    model: &KeyedList,
) -> GuiResult<bool> {
    let items: Vec<String> = model.rows().iter().map(RowSet::text).collect();
    let current: Vec<String> = ui
        .widget(list)
        .map(|spec| spec.data_list_items.clone())
        .unwrap_or_default();
    let mut wrote = false;
    if current != items {
        ui.set_data_list_items(list, &items)?;
        wrote = true;
    }
    let index = model.selection_index();
    if let Some(index) = index {
        if Some(index) != ui.widget(list).and_then(|spec| spec.selected_index) {
            ui.set_selected_index(list, index)?;
            wrote = true;
        }
    }
    Ok(wrote)
}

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

    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("RowSet prototype"))
        .expect("window");
    let list = ui.create(WidgetKind::DataList, None).expect("list");
    ui.attach(window, list).expect("attach list");

    let mut model = KeyedList::new();

    // 1. First apply writes the rows and reports them as inserts.
    let report = model
        .apply(vec![
            RowSet::new(1, &["Backlog item", "todo"]),
            RowSet::new(2, &["In progress", "doing"]),
            RowSet::new(3, &["Done", "done"]),
        ])
        .expect("apply");
    let wrote = apply_to_data_list(&mut ui, list, &model).expect("apply to list");
    harness.check(
        wrote && report.delta.inserted == 3 && !report.delta.is_noop(),
        "first apply inserts three rows and writes the list",
    );
    harness.check(
        ui.widget(list)
            .map(|spec| spec.data_list_items.clone())
            .unwrap_or_default()
            == vec!["Backlog item", "In progress", "Done"],
        "DataList shows the keyed rows",
    );

    // 2. Re-applying identical rows is free: no delta and no widget write.
    let same = model.rows().to_vec();
    let report = model.apply(same).expect("no-op apply");
    let wrote = apply_to_data_list(&mut ui, list, &model).expect("no-op write");
    harness.check(
        report.delta.is_noop() && !wrote,
        "identical rows produce an empty delta and zero widget writes",
    );

    // 3. Insert + edit + move in one apply; the selection follows its key.
    model.select(Some(RowKey(2)));
    apply_to_data_list(&mut ui, list, &model).expect("select row two");
    let report = model
        .apply(vec![
            RowSet::new(4, &["Review", "todo"]),
            RowSet::new(2, &["In progress", "doing (edited)"]),
            RowSet::new(1, &["Backlog item", "todo"]),
            RowSet::new(3, &["Done", "done"]),
        ])
        .expect("keyed update");
    apply_to_data_list(&mut ui, list, &model).expect("apply update");
    harness.check(
        report.delta
            == RowDelta {
                inserted: 1,
                updated: 1,
                removed: 0,
                moved: 2,
                unchanged: 0,
            },
        "delta classifies insert, edit, and move separately",
    );
    harness.check(
        report.selection_index == Some(1) && model.selected() == Some(RowKey(2)),
        "selection follows the key to its new index",
    );
    harness.check(
        ui.widget(list)
            .map(|spec| spec.data_list_items.clone())
            .unwrap_or_default()
            == vec!["Review", "In progress", "Backlog item", "Done"],
        "list text reflects the new order and cells",
    );

    // 4. Removing the selected key clears the selection (reported, not silent).
    let report = model
        .apply(vec![
            RowSet::new(4, &["Review", "todo"]),
            RowSet::new(1, &["Backlog item", "todo"]),
            RowSet::new(3, &["Done", "done"]),
        ])
        .expect("remove selected");
    harness.check(
        report.selection_cleared && model.selected().is_none(),
        "removing the selected key clears it and reports the clear",
    );

    // 5. Duplicate keys reject the call and leave the rows untouched.
    let before = model.rows().to_vec();
    let rejected = model.apply(vec![
        RowSet::new(7, &["A", "x"]),
        RowSet::new(7, &["B", "y"]),
    ]);
    harness.check(
        rejected == Err(DiffError::DuplicateKey(7)) && model.rows() == before.as_slice(),
        "duplicate keys reject the apply without touching the rows",
    );

    // 6. Reordering identical content counts as moves, never updates.
    let reordered = vec![
        RowSet::new(3, &["Done", "done"]),
        RowSet::new(4, &["Review", "todo"]),
        RowSet::new(1, &["Backlog item", "todo"]),
    ];
    let delta = diff(model.rows(), &reordered).expect("diff");
    harness.check(
        delta.moved == 3 && delta.updated == 0 && delta.unchanged == 0,
        "pure reordering counts as moves",
    );

    println!();
    if harness.failures == 0 {
        println!("rowset_prototype PASS — {} scenarios", harness.scenarios);
    } else {
        println!(
            "rowset_prototype FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(spec: &[(u64, &[&str])]) -> Vec<RowSet> {
        spec.iter()
            .map(|(key, cells)| RowSet::new(*key, cells))
            .collect()
    }

    #[test]
    fn diff_classifies_insert_update_move_keep_and_remove() {
        let old = rows(&[(1, &["a"]), (2, &["b"]), (3, &["c"])]);
        let new = rows(&[(4, &["d"]), (2, &["b2"]), (3, &["c"]), (1, &["a"])]);
        let delta = diff(&old, &new).expect("diff");
        assert_eq!(
            delta,
            RowDelta {
                inserted: 1,
                updated: 1,
                removed: 0,
                moved: 1,
                unchanged: 1,
            }
        );
    }

    #[test]
    fn diff_counts_removals_for_missing_keys() {
        let old = rows(&[(1, &["a"]), (2, &["b"]), (3, &["c"])]);
        let new = rows(&[(1, &["a"])]);
        let delta = diff(&old, &new).expect("diff");
        assert_eq!(delta.removed, 2);
        assert_eq!(delta.unchanged, 1);
    }

    #[test]
    fn diff_rejects_duplicate_keys() {
        let old = rows(&[(1, &["a"])]);
        let new = rows(&[(2, &["b"]), (2, &["c"])]);
        assert_eq!(diff(&old, &new), Err(DiffError::DuplicateKey(2)));
    }

    #[test]
    fn selection_follows_the_key_and_clears_when_removed() {
        let mut model = KeyedList::new();
        model
            .apply(rows(&[(1, &["a"]), (2, &["b"])]))
            .expect("apply");
        model.select(Some(RowKey(2)));
        assert_eq!(model.selection_index(), Some(1));

        let report = model
            .apply(rows(&[(2, &["b"]), (1, &["a"])]))
            .expect("reorder");
        assert_eq!(report.selection_index, Some(0));
        assert!(!report.selection_cleared);
        assert_eq!(model.selected(), Some(RowKey(2)));

        let report = model.apply(rows(&[(1, &["a"])])).expect("remove");
        assert!(report.selection_cleared);
        assert_eq!(model.selected(), None);
        assert_eq!(model.selection_index(), None);
    }

    #[test]
    fn identical_apply_is_free_and_keeps_selection() {
        let mut model = KeyedList::new();
        model
            .apply(rows(&[(1, &["a"]), (2, &["b"])]))
            .expect("apply");
        model.select(Some(RowKey(1)));
        let report = model
            .apply(rows(&[(1, &["a"]), (2, &["b"])]))
            .expect("no-op");
        assert!(report.delta.is_noop());
        assert_eq!(report.selection_index, Some(0));
        assert_eq!(model.selected(), Some(RowKey(1)));
    }

    #[test]
    fn rejected_apply_leaves_rows_and_selection_untouched() {
        let mut model = KeyedList::new();
        model.apply(rows(&[(1, &["a"])])).expect("apply");
        model.select(Some(RowKey(1)));
        let before = model.rows().to_vec();
        let rejected = model.apply(rows(&[(2, &["b"]), (2, &["c"])]));
        assert_eq!(rejected, Err(DiffError::DuplicateKey(2)));
        assert_eq!(model.rows(), before.as_slice());
        assert_eq!(model.selected(), Some(RowKey(1)));
    }
}
