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

    // Warm the root cache, then assert that an unchanged pass is served from
    // it. PERF-008 (B-1242): before the value-guarded Window normalization
    // this was always a miss, so the "full pass" lane below measured a solve
    // on every iteration whether or not anything changed.
    tree.ui
        .compute_layout(tree.window, 1280.0, 800.0)
        .expect("warm pass");
    let hits = tree.ui.layout_tree.metrics().cache_hits;
    tree.ui
        .compute_layout(tree.window, 1280.0, 800.0)
        .expect("cached pass");
    assert_eq!(
        tree.ui.layout_tree.metrics().cache_hits,
        hits + 1,
        "an unchanged layout pass must hit the root cache"
    );

    // Alternate the width so every iteration is a real solve + full
    // write-back, not a cache hit.
    let mut width = 1280.0f32;
    c.bench_function("layout_computation/flat_10k_full_pass", |b| {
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

    // The unchanged-tree pass that applications get when they re-run layout
    // defensively: root cache hit plus no write-back.
    tree.ui
        .compute_layout(tree.window, 1280.0, 800.0)
        .expect("restore cached size");
    c.bench_function("layout_computation/flat_10k_cached_pass", |b| {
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
        // Alternate the width so this stays a real solve, not a cache hit.
        let mut width = 1280.0f32;
        b.iter(|| {
            width = if width >= 1920.0 {
                640.0
            } else {
                width + 128.0
            };
            small
                .ui
                .compute_layout(black_box(small.window), width, 800.0)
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
            // Alternate the width so a solve happens on every iteration.
            let mut width = 1280.0f32;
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
    }
    by_depth.finish();

    let mut by_breadth = c.benchmark_group("layout_computation/nested_breadth");
    for breadth in [2usize, 4, 8] {
        let mut tree = common::nested_tree(3, breadth);
        by_breadth.throughput(Throughput::Elements(tree.widgets as u64));
        by_breadth.bench_with_input(BenchmarkId::from_parameter(breadth), &breadth, |b, _| {
            // Alternate the width so a solve happens on every iteration.
            let mut width = 1280.0f32;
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
    }
    by_breadth.finish();
}

criterion_group!(benches, bench_flat, bench_nested);
criterion_main!(benches);
