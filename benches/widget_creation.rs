//! Widget creation and mutation throughput on the Mock backend.
//!
//! Backlog B-326 (DEFENSE-001), target (a): trees of 100 / 1K / 10K nodes.
//! Also measures a single `set_text` mutation on an existing 10,000-node tree,
//! which maps directly to the PRD section 8.3 budget "individual widget graph
//! mutations complete in under 100 us on Mock with 10,000 nodes".

mod common;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use native_gui_rs::WidgetKind;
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
                .set_background_color(black_box(label), native_gui_rs::Color::rgb(20, 40, 60))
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

criterion_group!(
    benches,
    bench_creation,
    bench_mutation,
    bench_layout_after_mutation
);
criterion_main!(benches);
