//! Event polling and dispatch latency on the Mock backend.
//!
//! Backlog B-326 (DEFENSE-001), target (b): `poll_event` / `wait_event`
//! dispatch latency per cycle. Maps to the PRD section 8.3 budget
//! "`poll_event` dispatch completes in under 1 ms".

mod common;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use native_gui_rs::UiEvent;
use std::hint::black_box;

fn click(widget_id: native_gui_rs::WidgetId) -> UiEvent {
    UiEvent::Clicked { widget_id }
}

fn bench_poll(c: &mut Criterion) {
    c.bench_function("event_dispatch/poll_empty_queue", |b| {
        let mut tree = common::minimal_tree();
        b.iter(|| {
            let event = tree.ui.poll_event().expect("poll should succeed");
            assert!(event.is_none());
            black_box(event);
        });
    });

    c.bench_function("event_dispatch/poll_one_queued_event", |b| {
        let mut tree = common::minimal_tree();
        let target = tree.container;
        b.iter(|| {
            tree.ui.backend_mut().push_event(click(target));
            let event = tree.ui.poll_event().expect("poll should succeed");
            assert!(event.is_some());
            black_box(event);
        });
    });

    c.bench_function("event_dispatch/wait_one_queued_event", |b| {
        let mut tree = common::minimal_tree();
        let target = tree.container;
        b.iter(|| {
            tree.ui.backend_mut().push_event(click(target));
            let event = tree.ui.wait_event().expect("wait should succeed");
            black_box(event);
        });
    });
}

fn bench_dispatch(c: &mut Criterion) {
    let mut group = c.benchmark_group("event_dispatch/batch");
    for count in [1usize, 100, 1_000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(BenchmarkId::from_parameter(count), &count, |b, &count| {
            let mut tree = common::minimal_tree();
            let target = tree.container;
            b.iter(|| {
                {
                    let backend = tree.ui.backend_mut();
                    for _ in 0..count {
                        backend.push_event(click(target));
                    }
                }
                let dispatched = tree.ui.dispatch_events(|_| {}).expect("dispatch succeeds");
                assert_eq!(dispatched, count);
                black_box(dispatched);
            });
        });
    }
    group.finish();
}

criterion_group!(benches, bench_poll, bench_dispatch);
criterion_main!(benches);
