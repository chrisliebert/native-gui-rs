//! Keyed row update benchmarks on Mock backend (PERF-016, B-1249).
//!
//! Measures no-op, one-cell edit, one-insert, and one-remove on a 5,000 x 8 DataGrid.

use criterion::{criterion_group, criterion_main, Criterion};
use native_gui::backend::mock::MockBackend;
use native_gui::{RowSet, Ui, WidgetKind};
use std::hint::black_box;

fn make_5k_rows() -> Vec<RowSet> {
    (0..5000)
        .map(|i| {
            let cells: Vec<String> = (0..8).map(|c| format!("cell_{i}_{c}")).collect();
            RowSet {
                key: native_gui::RowKey(i as u64),
                cells,
            }
        })
        .collect()
}

fn bench_keyed_rows(c: &mut Criterion) {
    let mut group = c.benchmark_group("keyed_rows/5k_grid");
    group.sample_size(20);

    let baseline = make_5k_rows();

    group.bench_function("no_op", |b| {
        let mut ui = Ui::new(MockBackend::default());
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.set_rows_keyed(grid, &baseline).unwrap();

        b.iter(|| {
            let delta = ui.set_rows_keyed(grid, &baseline).unwrap();
            black_box(delta);
        });
    });

    group.bench_function("one_cell_edit", |b| {
        let mut ui = Ui::new(MockBackend::default());
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.set_rows_keyed(grid, &baseline).unwrap();

        let mut edited = baseline.clone();
        edited[2500].cells[3] = "edited_cell".to_string();

        b.iter(|| {
            let delta = ui.set_rows_keyed(grid, &edited).unwrap();
            black_box(delta);
            let delta2 = ui.set_rows_keyed(grid, &baseline).unwrap();
            black_box(delta2);
        });
    });

    group.bench_function("one_insert", |b| {
        let mut ui = Ui::new(MockBackend::default());
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.set_rows_keyed(grid, &baseline).unwrap();

        let mut inserted = baseline.clone();
        let new_row = RowSet {
            key: native_gui::RowKey(999999),
            cells: (0..8).map(|c| format!("new_{c}")).collect(),
        };
        inserted.insert(2500, new_row);

        b.iter(|| {
            let delta = ui.set_rows_keyed(grid, &inserted).unwrap();
            black_box(delta);
            let delta2 = ui.set_rows_keyed(grid, &baseline).unwrap();
            black_box(delta2);
        });
    });

    group.bench_function("one_remove", |b| {
        let mut ui = Ui::new(MockBackend::default());
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.set_rows_keyed(grid, &baseline).unwrap();

        let mut removed = baseline.clone();
        removed.remove(2500);

        b.iter(|| {
            let delta = ui.set_rows_keyed(grid, &removed).unwrap();
            black_box(delta);
            let delta2 = ui.set_rows_keyed(grid, &baseline).unwrap();
            black_box(delta2);
        });
    });

    group.finish();
}

criterion_group!(benches, bench_keyed_rows);
criterion_main!(benches);
