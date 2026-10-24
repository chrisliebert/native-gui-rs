//! Idle memory footprint of Mock widget trees.
//!
//! Backlog B-326 (DEFENSE-001), target (d): single window, 100-widget and
//! 1K-widget trees (plus 10K). This target is a plain `harness = false`
//! binary: `cargo bench --bench memory_footprint` prints a live-byte table
//! measured through a counting global allocator, which is deterministic and
//! needs no timing runs.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

/// System allocator wrapper that tracks live bytes.
struct CountingAllocator;

static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);

// SAFETY: CountingAllocator forwards all allocations to the standard System allocator, tracking live bytes in atomic counters without modifying allocated memory.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            LIVE_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
        LIVE_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let out = System.realloc(ptr, layout, new_size);
        if !out.is_null() {
            if new_size >= layout.size() {
                LIVE_BYTES.fetch_add(new_size - layout.size(), Ordering::Relaxed);
            } else {
                LIVE_BYTES.fetch_sub(layout.size() - new_size, Ordering::Relaxed);
            }
        }
        out
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn live() -> usize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

/// Build a tree, report the live-byte delta while it is held, then drop it.
fn sample(label: &str, build: impl FnOnce() -> common::Tree) -> (usize, usize) {
    let before = live();
    let tree = build();
    let held = live().saturating_sub(before);
    println!(
        "{label:<24} widgets={:<6} live_bytes={held:>9}",
        tree.widgets
    );
    let widgets = tree.widgets;
    drop(tree);
    (widgets, held)
}

fn main() {
    println!("memory_footprint: live allocated bytes while a tree is held (MockBackend)");
    println!("allocator: system wrapper with a live-byte counter\n");

    let baseline = live();
    let (_, minimal) = sample("minimal_window", common::minimal_tree);
    let (_, flat_100) = sample("flat_100", || common::flat_tree(100));
    let (_, flat_1k) = sample("flat_1k", || common::flat_tree(1_000));
    let (_, flat_10k) = sample("flat_10k", || common::flat_tree(10_000));
    let (_, nested) = sample("nested_4x4", || common::nested_tree(4, 4));

    println!();
    println!("baseline live bytes (before first tree): {baseline}");
    println!("flat-tree marginal bytes per widget (over the minimal window):");
    for (label, count, bytes) in [
        ("flat_100", 100usize, flat_100),
        ("flat_1k", 1_000, flat_1k),
        ("flat_10k", 10_000, flat_10k),
    ] {
        let marginal = bytes.saturating_sub(minimal) / count.max(1);
        println!("  {label:>8}: {marginal:>4} bytes/widget");
    }
    println!("nested_4x4 live bytes: {nested}");
    // Keep the values referenced so nothing is optimized away.
    black_box(&(baseline, minimal, flat_100, flat_1k, flat_10k, nested));
}

/// Minimal `black_box` so the bench does not depend on criterion.
fn black_box<T>(value: &T) -> &T {
    std::hint::black_box(value)
}
