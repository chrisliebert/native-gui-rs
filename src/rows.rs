//! Keyed collection updates for row-based widgets (DX-009, B-523).
//!
//! `set_data_list_items`/`set_data_grid_rows` replace whole contents, so every
//! model change is a full reload: selection and scroll reset, and apps keep
//! parallel row-to-identity vectors by hand. This module is the shared
//! vocabulary for *keyed* updates, ported from the reviewed design
//! (`docs/widget-expansion-roadmap.md`, "Keyed collection updates (DX-009)")
//! and its oracle prototype (`examples/rowset_prototype.rs`):
//!
//! - [`RowKey`] is application-owned identity: the model never mints or reuses
//!   a key (the same contract as `ToolId`).
//! - [`RowSet`] is one keyed row: identity plus the cells the widget renders.
//! - [`RowDelta`] classifies what an apply changed; an all-zero delta means the
//!   widget was not touched at all.
//! - [`diff`] is the pure classification function every lane shares, so the
//!   semantics are identical on Mock and native backends.
//!
//! Selection rules live in the `Ui::set_rows_keyed` implementation: the widget
//! keeps the *selected key*, not the index, so a surviving key follows its row
//! through inserts, removals, and reorders, and a removed key clears the
//! selection with an explicit event instead of a silent reset.

use std::collections::{HashMap, HashSet};
use std::fmt;

/// Application-owned row identity.
///
/// Stable for the row's lifetime; the library never mints, reuses, or mutates
/// a key. Keys must be unique within one `set_rows_keyed` call.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RowKey(pub u64);

/// One keyed row: identity plus the cells the widget renders.
///
/// `DataList`/`ListView` render `cells[0]` (see [`RowSet::text`]); `DataGrid`
/// renders all cells row-major. Cells replace, not merge.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RowSet {
    /// Application-owned identity (DX-009).
    pub key: RowKey,
    /// Cell values for this row (1 for list widgets, N for `DataGrid`).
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

/// What an apply changed.
///
/// Each row of the new set is counted exactly once: `inserted` when its key is
/// new, `updated` when its cells differ (a moved-and-edited row counts as
/// updated), `moved` when the cells are identical but the index changed, and
/// `unchanged` otherwise; `removed` counts old keys missing from the new set.
/// An all-zero delta ([`RowDelta::is_noop`]) means keys, order, and cells are
/// all identical, and `set_rows_keyed` performs no backend write at all.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct RowDelta {
    /// Keys present in the new set only.
    pub inserted: usize,
    /// Same key, different cells.
    pub updated: usize,
    /// Keys present in the old set only.
    pub removed: usize,
    /// Same key, same cells, different index.
    pub moved: usize,
    /// Same key, same index, same cells.
    pub unchanged: usize,
}

impl RowDelta {
    /// True when keys, order, and cells are all identical to the previous set.
    pub fn is_noop(&self) -> bool {
        self.inserted == 0 && self.updated == 0 && self.removed == 0 && self.moved == 0
    }
}

/// Which DX-009 keyed-row capabilities a lane implements natively (B-528).
///
/// The shared `Ui::set_rows_keyed` semantic layer (diff, selection-follow,
/// events) works on every backend; this report says what the *lane underneath*
/// does natively, so an application can tell an in-place patch from a whole-set
/// reload, a native selection clear from a shared-model-only one, and a real
/// scroll re-anchor from a skipped one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct KeyedRowCapabilities {
    /// The lane overrides `Backend::update_rows_keyed` and patches its rows in
    /// place instead of reloading the whole set through the portable default.
    pub keyed_apply: bool,
    /// The lane implements native `Backend::clear_selection`.
    pub clear_selection: bool,
    /// The lane can report and restore the scroll anchor (capability id
    /// `scroll_anchor`): `Backend::visible_anchor` answers with a real index
    /// and `Backend::scroll_to_row` moves the viewport.
    pub scroll_anchor: bool,
}

impl KeyedRowCapabilities {
    /// The empty report: the shared semantic layer only.
    pub fn none() -> Self {
        Self::default()
    }

    /// True when every keyed-row capability is available.
    pub fn all() -> Self {
        Self {
            keyed_apply: true,
            clear_selection: true,
            scroll_anchor: true,
        }
    }
}

/// Rejection reasons for a keyed apply (typed and non-destructive).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiffError {
    /// The submitted rows contain the same key twice.
    DuplicateKey(RowKey),
}

impl DiffError {
    /// The offending key, for error reporting.
    pub fn key(&self) -> RowKey {
        match self {
            DiffError::DuplicateKey(key) => *key,
        }
    }
}

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiffError::DuplicateKey(key) => write!(f, "duplicate row key {}", key.0),
        }
    }
}

impl std::error::Error for DiffError {}

/// Classifies `new_rows` against `old_rows` without touching either.
///
/// Returns [`DiffError::DuplicateKey`] when `new_rows` repeats a key; callers
/// must reject the call and leave the previous rows and selection untouched.
pub fn diff(old_rows: &[RowSet], new_rows: &[RowSet]) -> Result<RowDelta, DiffError> {
    let mut seen: HashSet<u64> = HashSet::new();
    for row in new_rows {
        if !seen.insert(row.key.0) {
            return Err(DiffError::DuplicateKey(row.key));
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

/// The key currently selected, given a `selected_index` into `rows`.
pub(crate) fn selected_key(rows: &[RowSet], index: Option<usize>) -> Option<RowKey> {
    index.and_then(|index| rows.get(index)).map(|row| row.key)
}

/// Index a key currently occupies, if any (DX-009 selection-follow).
pub(crate) fn index_of(rows: &[RowSet], key: RowKey) -> Option<usize> {
    rows.iter().position(|row| row.key == key)
}

/// Remaps selected *indices* through a keyed apply: surviving keys keep their
/// membership, removed keys drop out, and the result is sorted ascending by the
/// key's new index.
pub(crate) fn remap_indices(
    old_rows: &[RowSet],
    new_rows: &[RowSet],
    indices: &[usize],
) -> Vec<usize> {
    let mut keys: Vec<RowKey> = indices
        .iter()
        .filter_map(|index| old_rows.get(*index))
        .map(|row| row.key)
        .collect();
    keys.sort_by_key(|key| key.0);
    keys.dedup();
    let mut remapped: Vec<usize> = keys
        .iter()
        .filter_map(|key| index_of(new_rows, *key))
        .collect();
    remapped.sort_unstable();
    remapped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(spec: &[(u64, &[&str])]) -> Vec<RowSet> {
        spec.iter()
            .map(|(key, cells)| RowSet::new(*key, cells))
            .collect()
    }

    fn expect_delta(
        inserted: usize,
        updated: usize,
        removed: usize,
        moved: usize,
        unchanged: usize,
    ) -> RowDelta {
        RowDelta {
            inserted,
            updated,
            removed,
            moved,
            unchanged,
        }
    }

    #[test]
    fn first_apply_reports_inserts() {
        let delta = diff(&[], &rows(&[(1, &["a"]), (2, &["b"]), (3, &["c"])])).unwrap();
        assert_eq!(delta, expect_delta(3, 0, 0, 0, 0));
        assert!(!delta.is_noop());
    }

    #[test]
    fn identical_rows_are_a_noop() {
        let old = rows(&[(1, &["a", "x"]), (2, &["b", "y"])]);
        let delta = diff(&old, &old).unwrap();
        assert_eq!(
            delta,
            RowDelta {
                inserted: 0,
                updated: 0,
                removed: 0,
                moved: 0,
                unchanged: 2
            }
        );
        assert!(delta.is_noop());
    }

    #[test]
    fn insert_edit_and_move_classify_separately() {
        let old = rows(&[
            (1, &["Backlog item", "todo"]),
            (2, &["In progress", "doing"]),
            (3, &["Done", "done"]),
        ]);
        let new = rows(&[
            (4, &["Review", "todo"]),
            (2, &["In progress", "doing (edited)"]),
            (1, &["Backlog item", "todo"]),
            (3, &["Done", "done"]),
        ]);
        let delta = diff(&old, &new).unwrap();
        assert_eq!(delta, expect_delta(1, 1, 0, 2, 0));
    }

    #[test]
    fn removal_counts_and_clears_nothing_by_itself() {
        let old = rows(&[(1, &["a"]), (2, &["b"]), (3, &["c"])]);
        let new = rows(&[(3, &["c"]), (1, &["a"])]);
        let delta = diff(&old, &new).unwrap();
        assert_eq!(delta, expect_delta(0, 0, 1, 2, 0));
    }

    #[test]
    fn duplicate_keys_are_rejected() {
        let old = rows(&[(1, &["a"])]);
        let err = diff(&old, &rows(&[(7, &["A"]), (7, &["B"])])).unwrap_err();
        assert_eq!(err, DiffError::DuplicateKey(RowKey(7)));
        assert_eq!(err.to_string(), "duplicate row key 7");
    }

    #[test]
    fn selection_helpers_follow_keys() {
        let old = rows(&[(1, &["a"]), (2, &["b"]), (3, &["c"])]);
        assert_eq!(selected_key(&old, Some(1)), Some(RowKey(2)));
        assert_eq!(selected_key(&old, None), None);
        assert_eq!(selected_key(&old, Some(9)), None);

        let new = rows(&[(3, &["c"]), (2, &["b"]), (1, &["a"])]);
        assert_eq!(index_of(&new, RowKey(2)), Some(1));
        assert_eq!(index_of(&new, RowKey(4)), None);
    }

    #[test]
    fn multi_select_membership_survives_reorder_and_drops_removed_keys() {
        let old = rows(&[(1, &["a"]), (2, &["b"]), (3, &["c"]), (4, &["d"])]);
        // select rows 0, 2, 3 -> keys 1, 3, 4; key 2 is removed, key 4 moves to the front
        let new = rows(&[(4, &["d"]), (1, &["a"]), (3, &["c"])]);
        assert_eq!(remap_indices(&old, &new, &[0, 2, 3]), vec![0, 1, 2]);
        // duplicate index input dedupes
        assert_eq!(remap_indices(&old, &new, &[0, 0, 2]), vec![1, 2]);
        // everything removed
        assert_eq!(remap_indices(&old, &[], &[0, 1]), Vec::<usize>::new());
    }

    #[test]
    fn cells_replace_verbatim_and_text_is_first_cell() {
        let row = RowSet::new(5, &["Name", "Size", "Modified"]);
        assert_eq!(row.text(), "Name");
        assert_eq!(row.cells.len(), 3);
        assert_eq!(RowSet::new(6, &[]).text(), "");
    }
}
