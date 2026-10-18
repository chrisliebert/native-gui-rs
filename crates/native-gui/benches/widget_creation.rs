//! Widget creation and mutation throughput on the Mock backend.
//!
//! Backlog B-326 (DEFENSE-001), target (a): trees of 100 / 1K / 10K nodes.
//! Also measures a single `set_text` mutation on an existing 10,000-node tree,
//! which maps directly to the PRD section 8.3 budget "individual widget graph
//! mutations complete in under 100 us on Mock with 10,000 nodes".

mod common;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use native_gui::WidgetKind;
use std::hint::black_box;

fn bench_creation(c: &mut Criterion) {
    c.bench_function("widget_creation/minimal_window", |b| {
        b.iter(|| black_box(common::minimal_tree()));
    });

    let mut group = c.benchmark_group("widget_creation/flat_tree");
    for count in [100usize, 1_000, 10_000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(BenchmarkId::from_parameter(count), &count, |b, &count| {
            b.iter(|| black_box(common::flat_tree(count)));
        });
    }
    group.finish();
}

fn bench_mutation(c: &mut Criterion) {
    let mut tree = common::flat_tree(10_000);
    // A label we can mutate repeatedly, attached to the same 10,000-node tree.
    let label = tree
        .ui
        .create(WidgetKind::Label, Some("mutation target"))
        .expect("label should be created");
    tree.ui
        .attach(tree.container, label)
        .expect("label should be attached");

    c.bench_function("mutation/set_text_on_10k_tree", |b| {
        let mut flip = false;
        b.iter(|| {
            flip = !flip;
            let text = if flip { "value a" } else { "value b" };
            tree.ui
                .set_text(black_box(label), text)
                .expect("set_text should succeed");
        });
    });

    c.bench_function("mutation/set_background_on_10k_tree", |b| {
        b.iter(|| {
            tree.ui
                .set_background_color(black_box(label), native_gui::Color::rgb(20, 40, 60))
                .expect("set_background_color should succeed");
        });
    });
}

fn bench_layout_after_mutation(c: &mut Criterion) {
    let mut tree = common::flat_tree(10_000);
    let label = tree
        .ui
        .create(WidgetKind::Label, Some("target"))
        .expect("label should be created");
    tree.ui
        .attach(tree.container, label)
        .expect("label should be attached");

    // Worst-case "mutate then relayout" cycle on a 10,000-node tree.
    c.bench_function("mutation/mutate_plus_compute_layout_10k", |b| {
        b.iter(|| {
            tree.ui
                .set_text(black_box(label), "updated")
                .expect("set_text should succeed");
            tree.ui
                .compute_layout(black_box(tree.window), 1280.0, 800.0)
                .expect("compute_layout should succeed");
        });
    });
}

fn bench_teardown(c: &mut Criterion) {
    let mut group = c.benchmark_group("teardown/flat_subtree");
    for count in [100usize, 1_000, 2_000, 5_000, 10_000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(BenchmarkId::from_parameter(count), &count, |b, &count| {
            b.iter_batched(
                || common::flat_tree(count),
                |mut tree| {
                    tree.ui
                        .remove(black_box(tree.container))
                        .expect("remove container should succeed");
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }
    group.finish();

    c.bench_function("teardown/single_leaf_from_10k_tree", |b| {
        b.iter_batched(
            || {
                let mut tree = common::flat_tree(10_000);
                let leaf = tree
                    .ui
                    .create(WidgetKind::Label, Some("target"))
                    .expect("leaf should be created");
                tree.ui.attach(tree.container, leaf).expect("leaf attached");
                (tree, leaf)
            },
            |(mut tree, leaf)| {
                tree.ui
                    .remove(black_box(leaf))
                    .expect("leaf removal should succeed");
            },
            criterion::BatchSize::SmallInput,
        );
    });
}

fn bench_keyed_rows(c: &mut Criterion) {
    let mut tree = common::minimal_tree();
    let grid = tree
        .ui
        .create(WidgetKind::DataGrid, None)
        .expect("data grid created");
    tree.ui.attach(tree.container, grid).expect("grid attached");

    // PERF-009: 5,000 rows x 8 cells DataGrid.
    let mut rows_a = Vec::with_capacity(5_000);
    let mut rows_b = Vec::with_capacity(5_000);
    for i in 0..5_000 {
        let c0 = format!("r{i}c0");
        let c1 = format!("r{i}c1");
        let c2 = format!("r{i}c2");
        let c3 = format!("r{i}c3");
        let c4 = format!("r{i}c4");
        let c5 = format!("r{i}c5");
        let c6 = format!("r{i}c6");
        let c7 = format!("r{i}c7");

        rows_a.push(native_gui::RowSet::new(
            i as u64,
            &[&c0, &c1, &c2, &c3, &c4, &c5, &c6, &c7],
        ));

        if i == 2500 {
            let c3_alt = format!("r{i}c3_alt");
            rows_b.push(native_gui::RowSet::new(
                i as u64,
                &[&c0, &c1, &c2, &c3_alt, &c4, &c5, &c6, &c7],
            ));
        } else {
            rows_b.push(native_gui::RowSet::new(
                i as u64,
                &[&c0, &c1, &c2, &c3, &c4, &c5, &c6, &c7],
            ));
        }
    }

    let initial_delta = tree
        .ui
        .set_rows_keyed(grid, &rows_a)
        .expect("initial rows set");
    assert_eq!(initial_delta.inserted, 5_000);

    // PERF-009 / PERF-013: Keyed rows no-op pass (same 5,000 rows x 8 cells)
    c.bench_function("keyed_rows/5k_grid_noop_apply", |b| {
        b.iter(|| {
            let delta = tree
                .ui
                .set_rows_keyed(black_box(grid), black_box(&rows_a))
                .expect("noop set_rows_keyed");
            assert!(delta.is_noop(), "applying identical rows must be no-op");
        });
    });

    // PERF-009 / PERF-013: Single-cell update on 5,000 rows x 8 cells
    let mut toggle = false;
    c.bench_function("keyed_rows/5k_grid_one_cell_update", |b| {
        b.iter(|| {
            toggle = !toggle;
            let active = if toggle { &rows_b } else { &rows_a };
            let delta = tree
                .ui
                .set_rows_keyed(black_box(grid), black_box(active))
                .expect("one-cell set_rows_keyed");
            assert_eq!(delta.updated, 1, "exactly one row should be updated");
        });
    });

    // Also benchmark DataList (single-column) with 5,000 items
    let list = tree
        .ui
        .create(WidgetKind::DataList, None)
        .expect("data list created");
    tree.ui.attach(tree.container, list).expect("list attached");

    let list_items_a: Vec<native_gui::RowSet> = (0..5_000)
        .map(|i| {
            let text = format!("item_{i}");
            native_gui::RowSet::new(i as u64, &[&text])
        })
        .collect();

    let list_items_b: Vec<native_gui::RowSet> = (0..5_000)
        .map(|i| {
            let text = if i == 2500 {
                format!("item_{i}_alt")
            } else {
                format!("item_{i}")
            };
            native_gui::RowSet::new(i as u64, &[&text])
        })
        .collect();

    let initial_list_delta = tree
        .ui
        .set_rows_keyed(list, &list_items_a)
        .expect("initial list rows");
    assert_eq!(initial_list_delta.inserted, 5_000);

    c.bench_function("keyed_rows/5k_datalist_noop_apply", |b| {
        b.iter(|| {
            let delta = tree
                .ui
                .set_rows_keyed(black_box(list), black_box(&list_items_a))
                .expect("noop datalist set_rows_keyed");
            assert!(delta.is_noop());
        });
    });

    let mut list_toggle = false;
    c.bench_function("keyed_rows/5k_datalist_one_item_update", |b| {
        b.iter(|| {
            list_toggle = !list_toggle;
            let active = if list_toggle {
                &list_items_b
            } else {
                &list_items_a
            };
            let delta = tree
                .ui
                .set_rows_keyed(black_box(list), black_box(active))
                .expect("one-item datalist set_rows_keyed");
            assert_eq!(delta.updated, 1);
        });
    });
}

criterion_group!(
    benches,
    bench_creation,
    bench_mutation,
    bench_layout_after_mutation,
    bench_teardown,
    bench_keyed_rows
);
criterion_main!(benches);
