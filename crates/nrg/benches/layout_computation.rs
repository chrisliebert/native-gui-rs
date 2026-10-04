//! Layout computation cost across tree shapes on the Mock backend.
//!
//! Backlog B-326 (DEFENSE-001), target (c): `compute_layout` on trees of
//! varying depth and breadth (including a flat 10,000-node tree and resize
//! sweeps).

mod common;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::hint::black_box;

fn bench_flat(c: &mut Criterion) {
    let mut tree = common::flat_tree(10_000);

    c.bench_function("layout_computation/flat_10k_full_pass", |b| {
        b.iter(|| {
            tree.ui
                .compute_layout(black_box(tree.window), 1280.0, 800.0)
                .expect("compute_layout should succeed");
        });
    });

    c.bench_function("layout_computation/flat_10k_resize_sweep", |b| {
        let mut width = 640.0f32;
        b.iter(|| {
            width = if width >= 1920.0 {
                640.0
            } else {
                width + 128.0
            };
            tree.ui
                .compute_layout(black_box(tree.window), width, 800.0)
                .expect("compute_layout should succeed");
        });
    });

    c.bench_function("layout_computation/flat_100", |b| {
        let mut small = common::flat_tree(100);
        b.iter(|| {
            small
                .ui
                .compute_layout(black_box(small.window), 1280.0, 800.0)
                .expect("compute_layout should succeed");
        });
    });
}

fn bench_nested(c: &mut Criterion) {
    let mut by_depth = c.benchmark_group("layout_computation/nested_depth");
    for depth in [2usize, 4, 6] {
        let mut tree = common::nested_tree(depth, 4);
        by_depth.throughput(Throughput::Elements(tree.widgets as u64));
        by_depth.bench_with_input(BenchmarkId::from_parameter(depth), &depth, |b, _| {
            b.iter(|| {
                tree.ui
                    .compute_layout(black_box(tree.window), 1280.0, 800.0)
                    .expect("compute_layout should succeed");
            });
        });
    }
    by_depth.finish();

    let mut by_breadth = c.benchmark_group("layout_computation/nested_breadth");
    for breadth in [2usize, 4, 8] {
        let mut tree = common::nested_tree(3, breadth);
        by_breadth.throughput(Throughput::Elements(tree.widgets as u64));
        by_breadth.bench_with_input(BenchmarkId::from_parameter(breadth), &breadth, |b, _| {
            b.iter(|| {
                tree.ui
                    .compute_layout(black_box(tree.window), 1280.0, 800.0)
                    .expect("compute_layout should succeed");
            });
        });
    }
    by_breadth.finish();
}

criterion_group!(benches, bench_flat, bench_nested);
criterion_main!(benches);
