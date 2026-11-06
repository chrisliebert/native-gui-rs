//! Formal Verification: Differential & Property Bisimulation Suite for Row-Delta Operations (B-1278).
//!
//! Asserts observational bisimulation between full tabular replacement and incremental delta operations
//! across `RowSet`, cell matrices (`Vec<Vec<String>>`), and text item vectors (`Vec<String>`).

use native_gui_core::widgets::{
    apply_row_ops_to_cells, apply_row_ops_to_items, apply_row_ops_to_rows, diff_row_ops, diff_rows,
    RowKey, RowOp, RowSet,
};

/// Deterministic, zero-dependency linear congruential generator for reproducible fuzz testing.
struct LcgRng {
    state: u64,
}

impl LcgRng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.state
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() % bound as u64) as usize
        }
    }

    fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.next_usize(i + 1);
            slice.swap(i, j);
        }
    }
}

fn make_row(key: u64, val: &str) -> RowSet {
    RowSet {
        key: RowKey(key),
        cells: vec![format!("col0_{val}"), format!("col1_{val}")],
    }
}

fn rows_to_cells(rows: &[RowSet]) -> Vec<Vec<String>> {
    rows.iter().map(|r| r.cells.clone()).collect()
}

fn rows_to_items(rows: &[RowSet]) -> Vec<String> {
    rows.iter().map(RowSet::text).collect()
}

#[test]
fn test_bisimulation_noop_delta() {
    let rows = vec![
        make_row(1, "alpha"),
        make_row(2, "beta"),
        make_row(3, "gamma"),
    ];
    let delta = diff_rows(&rows, &rows).expect("diff_rows should succeed");
    assert!(delta.is_noop());
    assert_eq!(delta.inserted, 0);
    assert_eq!(delta.removed, 0);
    assert_eq!(delta.updated, 0);
    assert_eq!(delta.moved, 0);
}

#[test]
fn test_bisimulation_initial_population_fallback() {
    let initial: Vec<RowSet> = vec![];
    let target = vec![make_row(1, "first")];
    let delta = diff_rows(&initial, &target).expect("diff_rows should succeed");
    assert_eq!(delta.inserted, 1);
    // diff_row_ops intentionally returns None on empty initial set (initial population uses full replacement)
    assert!(diff_row_ops(&initial, &target, &delta).is_none());
}

#[test]
fn test_bisimulation_single_insert_property() {
    for n in 1..=30 {
        let initial: Vec<RowSet> = (0..n)
            .map(|i| make_row(i as u64 + 10, &format!("v{i}")))
            .collect();
        for pos in 0..=n {
            let mut target = initial.clone();
            let new_row = make_row(999, "inserted");
            target.insert(pos, new_row.clone());

            let delta = diff_rows(&initial, &target).expect("diff_rows should succeed");
            assert_eq!(delta.inserted, 1);
            assert_eq!(delta.removed, 0);

            let ops = diff_row_ops(&initial, &target, &delta)
                .expect("diff_row_ops should produce Insert");
            assert_eq!(ops.len(), 1);
            match &ops[0] {
                RowOp::Insert { index, row } => {
                    assert_eq!(*index, pos);
                    assert_eq!(row.key, RowKey(999));
                }
                other => panic!("expected RowOp::Insert, got {:?}", other),
            }

            // Bisimulation assertion 1: RowSet folding
            let mut folded_rows = initial.clone();
            apply_row_ops_to_rows(&mut folded_rows, &ops);
            assert_eq!(
                folded_rows, target,
                "RowSet bisimulation failed on insert at pos {pos} for len {n}"
            );

            // Bisimulation assertion 2: Cell matrix folding
            let mut folded_cells = rows_to_cells(&initial);
            apply_row_ops_to_cells(&mut folded_cells, &ops);
            assert_eq!(
                folded_cells,
                rows_to_cells(&target),
                "Cell matrix bisimulation failed on insert at pos {pos}"
            );

            // Bisimulation assertion 3: Item vector folding
            let mut folded_items = rows_to_items(&initial);
            apply_row_ops_to_items(&mut folded_items, &ops);
            assert_eq!(
                folded_items,
                rows_to_items(&target),
                "Item vector bisimulation failed on insert at pos {pos}"
            );
        }
    }
}

#[test]
fn test_bisimulation_single_remove_property() {
    for n in 1..=30 {
        let initial: Vec<RowSet> = (0..n)
            .map(|i| make_row(i as u64 + 10, &format!("v{i}")))
            .collect();
        for pos in 0..n {
            let mut target = initial.clone();
            let removed_key = target.remove(pos).key;

            let delta = diff_rows(&initial, &target).expect("diff_rows should succeed");
            assert_eq!(delta.removed, 1);
            assert_eq!(delta.inserted, 0);

            let ops = diff_row_ops(&initial, &target, &delta)
                .expect("diff_row_ops should produce Remove");
            assert_eq!(ops.len(), 1);
            match &ops[0] {
                RowOp::Remove { index, key } => {
                    assert_eq!(*index, pos);
                    assert_eq!(*key, removed_key);
                }
                other => panic!("expected RowOp::Remove, got {:?}", other),
            }

            // Bisimulation assertions
            let mut folded_rows = initial.clone();
            apply_row_ops_to_rows(&mut folded_rows, &ops);
            assert_eq!(
                folded_rows, target,
                "RowSet bisimulation failed on remove at pos {pos} for len {n}"
            );

            let mut folded_cells = rows_to_cells(&initial);
            apply_row_ops_to_cells(&mut folded_cells, &ops);
            assert_eq!(folded_cells, rows_to_cells(&target));

            let mut folded_items = rows_to_items(&initial);
            apply_row_ops_to_items(&mut folded_items, &ops);
            assert_eq!(folded_items, rows_to_items(&target));
        }
    }
}

#[test]
fn test_bisimulation_single_update_property() {
    for n in 1..=30 {
        let initial: Vec<RowSet> = (0..n)
            .map(|i| make_row(i as u64 + 10, &format!("v{i}")))
            .collect();
        for pos in 0..n {
            let mut target = initial.clone();
            target[pos].cells[0] = "mutated_cell".to_string();

            let delta = diff_rows(&initial, &target).expect("diff_rows should succeed");
            assert_eq!(delta.updated, 1);

            let ops = diff_row_ops(&initial, &target, &delta)
                .expect("diff_row_ops should produce Update");
            assert_eq!(ops.len(), 1);
            match &ops[0] {
                RowOp::Update { index, row } => {
                    assert_eq!(*index, pos);
                    assert_eq!(row.cells[0], "mutated_cell");
                }
                other => panic!("expected RowOp::Update, got {:?}", other),
            }

            let mut folded_rows = initial.clone();
            apply_row_ops_to_rows(&mut folded_rows, &ops);
            assert_eq!(folded_rows, target);

            let mut folded_cells = rows_to_cells(&initial);
            apply_row_ops_to_cells(&mut folded_cells, &ops);
            assert_eq!(folded_cells, rows_to_cells(&target));

            let mut folded_items = rows_to_items(&initial);
            apply_row_ops_to_items(&mut folded_items, &ops);
            assert_eq!(folded_items, rows_to_items(&target));
        }
    }
}

#[test]
fn test_bisimulation_single_move_property() {
    for n in 2..=20 {
        let initial: Vec<RowSet> = (0..n)
            .map(|i| make_row(i as u64 + 10, &format!("v{i}")))
            .collect();
        for from in 0..n {
            for to in 0..n {
                if from == to {
                    continue;
                }
                let mut target = initial.clone();
                let moved_item = target.remove(from);
                target.insert(to, moved_item);

                let delta = diff_rows(&initial, &target).expect("diff_rows should succeed");
                let ops = diff_row_ops(&initial, &target, &delta)
                    .expect("diff_row_ops should produce Move or Reorder");

                let mut folded_rows = initial.clone();
                apply_row_ops_to_rows(&mut folded_rows, &ops);
                assert_eq!(
                    folded_rows, target,
                    "RowSet move bisimulation failed moving {from} -> {to} in length {n}"
                );

                let mut folded_cells = rows_to_cells(&initial);
                apply_row_ops_to_cells(&mut folded_cells, &ops);
                assert_eq!(folded_cells, rows_to_cells(&target));

                let mut folded_items = rows_to_items(&initial);
                apply_row_ops_to_items(&mut folded_items, &ops);
                assert_eq!(folded_items, rows_to_items(&target));
            }
        }
    }
}

#[test]
fn test_bisimulation_arbitrary_permutation_reorder() {
    let mut rng = LcgRng::new(0xCAFE_BABE_1234_5678);
    for n in 2..=15 {
        let initial: Vec<RowSet> = (0..n)
            .map(|i| make_row(i as u64 + 1, &format!("item_{i}")))
            .collect();
        for _ in 0..20 {
            let mut target = initial.clone();
            rng.shuffle(&mut target);

            let delta = diff_rows(&initial, &target).expect("diff_rows should succeed");
            if delta.is_noop() {
                continue;
            }

            let ops = diff_row_ops(&initial, &target, &delta).expect("permutation must yield ops");
            let mut folded_rows = initial.clone();
            apply_row_ops_to_rows(&mut folded_rows, &ops);
            assert_eq!(
                folded_rows, target,
                "Reorder bisimulation failed for permutation of len {n}"
            );

            let mut folded_cells = rows_to_cells(&initial);
            apply_row_ops_to_cells(&mut folded_cells, &ops);
            assert_eq!(folded_cells, rows_to_cells(&target));

            let mut folded_items = rows_to_items(&initial);
            apply_row_ops_to_items(&mut folded_items, &ops);
            assert_eq!(folded_items, rows_to_items(&target));
        }
    }
}

#[test]
fn test_bisimulation_10000_random_permutations_fuzz() {
    let mut rng = LcgRng::new(0x9876_5432_10FE_DCBA);
    let mut validated_incremental_cases = 0;
    let mut fallback_cases = 0;

    for iteration in 0..10_000 {
        let len = rng.next_usize(12) + 1; // 1..=12 rows
        let initial: Vec<RowSet> = (0..len)
            .map(|i| make_row((i * 10 + 1) as u64, &format!("row_{iteration}_{i}")))
            .collect();

        let mutation_type = rng.next_usize(6);
        let mut target = initial.clone();

        match mutation_type {
            0 => {
                // Insert
                let pos = rng.next_usize(target.len() + 1);
                let new_key = 50000 + iteration as u64;
                target.insert(pos, make_row(new_key, "inserted_fuzz"));
            }
            1 => {
                // Remove
                if !target.is_empty() {
                    let pos = rng.next_usize(target.len());
                    target.remove(pos);
                }
            }
            2 => {
                // Single update
                if !target.is_empty() {
                    let pos = rng.next_usize(target.len());
                    target[pos].cells[0] = format!("fuzz_update_{iteration}");
                }
            }
            3 => {
                // Single move
                if target.len() >= 2 {
                    let from = rng.next_usize(target.len());
                    let to = rng.next_usize(target.len());
                    if from != to {
                        let item = target.remove(from);
                        target.insert(to, item);
                    }
                }
            }
            4 => {
                // Shuffle permutation
                rng.shuffle(&mut target);
            }
            5 => {
                // Multi-mutation (may trigger fallback None)
                if target.len() >= 2 {
                    let pos1 = rng.next_usize(target.len());
                    target.remove(pos1);
                    let pos2 = rng.next_usize(target.len() + 1);
                    target.insert(pos2, make_row(70000 + iteration as u64, "multi"));
                }
            }
            _ => unreachable!(),
        }

        let delta = match diff_rows(&initial, &target) {
            Ok(d) => d,
            Err(_) => continue,
        };

        if delta.is_noop() {
            continue;
        }

        match diff_row_ops(&initial, &target, &delta) {
            Some(ops) => {
                // Incremental path must be sound
                let mut folded_rows = initial.clone();
                apply_row_ops_to_rows(&mut folded_rows, &ops);
                assert_eq!(
                    folded_rows, target,
                    "Fuzz bisimulation failed on iteration {iteration} (mutation {mutation_type})"
                );

                let mut folded_cells = rows_to_cells(&initial);
                apply_row_ops_to_cells(&mut folded_cells, &ops);
                assert_eq!(folded_cells, rows_to_cells(&target));

                let mut folded_items = rows_to_items(&initial);
                apply_row_ops_to_items(&mut folded_items, &ops);
                assert_eq!(folded_items, rows_to_items(&target));

                validated_incremental_cases += 1;
            }
            None => {
                // Fallback path: Ui::set_rows_keyed falls back to full replacement
                fallback_cases += 1;
            }
        }
    }

    assert!(
        validated_incremental_cases >= 5000,
        "Expected at least 5000 validated incremental cases, got {validated_incremental_cases}"
    );
    assert!(
        fallback_cases > 0,
        "Expected multi-mutation to exercise fallback cases, got {fallback_cases}"
    );
}
