//! Integration tests for the windowed lazy data-grid model (B-891) on the
//! Mock lane: misses + repaint signals, residency after delivery through the
//! drain handle, the paint-pass read pattern over a pinned visible band,
//! fail-closed cancellation when the model is replaced, and the B-870/B-871
//! invariants the windowed path must preserve.

use native_gui_core::widgets::{
    WindowedDataGridConfig, WindowedDataGridModel, WindowedDelivery, WindowedDeliveryRejection,
};
use native_gui_core::{Ui, WidgetKind};
use native_gui_mock::windowed_fixture::{MockRowProducer, RepaintCounter};
use native_gui_mock::MockBackend;

#[test]
fn ui_installed_windowed_model_misses_then_serves_through_the_drain_handle() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Lazy grid")).unwrap();
    let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
    ui.attach(window, grid).unwrap();
    ui.show(window).unwrap();

    let (mut producer, hook) = MockRowProducer::new();
    let repaints = RepaintCounter::new();
    let model = WindowedDataGridModel::new(
        8,
        2,
        WindowedDataGridConfig::new(4, 4096).with_placeholder("…"),
        hook,
        repaints.hook(),
    );
    let handle = model.handle();
    ui.set_data_grid_model(grid, Box::new(model))
        .expect("windowed model accepted");

    // The backend reads the model through the retained trait object; an
    // un-served row is a non-blocking miss with one repaint signal.
    {
        let retained = ui.backend().data_grid_model(grid).expect("retained model");
        assert_eq!(retained.value_at(3, 0), "…");
        assert!(!retained.is_row_resident(3), "a miss is not resident");
    }
    assert_eq!(repaints.count(), 1);
    assert_eq!(
        ui.backend().data_grid_model_is_row_resident(grid, 3),
        Some(false)
    );

    // The drain path applies the fetched row through the handle.
    producer.script_row(3, vec!["r3c0".to_owned(), "r3c1".to_owned()]);
    let served = producer.serve_pending(&handle);
    assert_eq!(served.len(), 1);
    assert_eq!(served[0].0, 3);
    assert_eq!(
        served[0].1,
        WindowedDelivery::Applied {
            evicted: Vec::new()
        }
    );

    let retained = ui.backend().data_grid_model(grid).expect("retained model");
    assert_eq!(retained.value_at(3, 1), "r3c1", "served row reads back");
    assert_eq!(
        ui.backend().data_grid_model_is_row_resident(grid, 3),
        Some(true)
    );
    assert_eq!(handle.hits(), 1);
    assert_eq!(repaints.count(), 1, "a hit does not re-signal");

    // B-870/B-871 invariants hold on the windowed path: no row matrix, no
    // row writes, and the model is retained as a model.
    assert!(
        ui.widget(grid)
            .expect("manager spec")
            .data_grid_rows
            .is_empty(),
        "a windowed model must not populate WidgetSpec::data_grid_rows"
    );
    assert_eq!(ui.backend().row_writes.get(&grid).copied().unwrap_or(0), 0);
    assert_eq!(ui.backend().data_grid_model_row_count(grid), Some(8));
    assert_eq!(ui.backend().data_grid_model_col_count(grid), Some(2));
}

#[test]
fn paint_pass_reads_only_the_pinned_visible_band_and_dedupes_requests() {
    let mut ui = Ui::new(MockBackend::default());
    let grid = ui.create(WidgetKind::DataGrid, None).unwrap();

    let (mut producer, hook) = MockRowProducer::new();
    let repaints = RepaintCounter::new();
    let model = WindowedDataGridModel::new(
        1000,
        2,
        WindowedDataGridConfig::new(6, 4096).with_placeholder("…"),
        hook,
        repaints.hook(),
    );
    let handle = model.handle();
    ui.set_data_grid_model(grid, Box::new(model))
        .expect("windowed model accepted");

    // One paint pass over rows 120..125: pin the band, read both columns of
    // every visible row, then release the band.
    handle.pin_visible_band(120, 5);
    {
        let retained = ui.backend().data_grid_model(grid).expect("retained model");
        for row in 120..125 {
            assert_eq!(retained.value_at(row, 0), "…");
            assert_eq!(retained.value_at(row, 1), "…");
        }
    }
    handle.clear_pinned_band();

    // Two reads per row, one request per row (deduped while in flight).
    assert_eq!(handle.misses(), 10);
    assert_eq!(handle.fetches_requested(), 5);
    assert_eq!(repaints.count(), 5);
    assert_eq!(
        producer.observed_requests().len(),
        0,
        "requests wait to be served"
    );

    producer.set_default_cells(|row| vec![format!("r{row}c0"), format!("r{row}c1")]);
    assert_eq!(producer.serve_pending(&handle).len(), 5);
    assert_eq!(handle.resident_row_count(), 5);

    // The second pass is fully resident: ten hits, no new requests.
    {
        let retained = ui.backend().data_grid_model(grid).expect("retained model");
        for row in 120..125 {
            assert_eq!(retained.value_at(row, 0), format!("r{row}c0"));
            assert_eq!(retained.value_at(row, 1), format!("r{row}c1"));
        }
    }
    assert_eq!(handle.hits(), 10);
    assert_eq!(handle.fetches_requested(), 5);
    assert_eq!(repaints.count(), 5);
    assert_eq!(handle.evictions(), 0);
    assert_eq!(
        producer.observed_requests().to_vec(),
        vec![120, 121, 122, 123, 124]
    );
}

#[test]
fn replacing_the_model_closes_the_old_request_channel_fail_closed() {
    let mut ui = Ui::new(MockBackend::default());
    let grid = ui.create(WidgetKind::DataGrid, None).unwrap();

    let (mut first_producer, first_hook) = MockRowProducer::new();
    let first_repaints = RepaintCounter::new();
    let first_model = WindowedDataGridModel::new(
        8,
        1,
        WindowedDataGridConfig::new(4, 4096),
        first_hook,
        first_repaints.hook(),
    );
    let first_handle = first_model.handle();
    ui.set_data_grid_model(grid, Box::new(first_model))
        .expect("first model accepted");

    // An in-flight fetch on the installed model...
    assert_eq!(
        ui.backend().data_grid_model(grid).unwrap().value_at(5, 0),
        "…"
    );
    assert!(first_handle.is_row_in_flight(5));
    assert_eq!(first_repaints.count(), 1);

    // ...is cancelled by the replacement: `set_data_grid_model` moves the
    // new model in and drops the old one (and with it its request hook).
    let (mut second_producer, second_hook) = MockRowProducer::new();
    let second_repaints = RepaintCounter::new();
    let second_model = WindowedDataGridModel::new(
        8,
        1,
        WindowedDataGridConfig::new(4, 4096),
        second_hook,
        second_repaints.hook(),
    );
    let second_handle = second_model.handle();
    ui.set_data_grid_model(grid, Box::new(second_model))
        .expect("replacement accepted");

    assert!(
        first_producer.sender_dropped(),
        "the old request channel must close"
    );
    assert_eq!(
        first_producer.observed_requests().to_vec(),
        vec![5],
        "the in-flight request drained at close"
    );
    assert_eq!(
        first_repaints.count(),
        1,
        "a dead model signals nothing more"
    );

    // The replacement is independent: its own request/apply path works.
    assert_eq!(
        ui.backend().data_grid_model(grid).unwrap().value_at(2, 0),
        "…"
    );
    assert_eq!(second_repaints.count(), 1);
    let served = second_producer.serve_pending(&second_handle);
    assert_eq!(served.len(), 1);
    assert_eq!(served[0].0, 2);
    assert_eq!(
        ui.backend().data_grid_model_is_row_resident(grid, 2),
        Some(true)
    );
    assert!(!second_handle.is_row_in_flight(2));
}

/// B-917 Mock evidence: a band pinned through the retained trait object (the
/// exact surface a backend paint pass brackets its reads with) refuses to
/// evict a row mid-pass, and releasing it through the same trait restores
/// normal LRU eviction.
#[test]
fn band_pinned_through_the_retained_trait_object_refuses_mid_pass_eviction() {
    let mut ui = Ui::new(MockBackend::default());
    let grid = ui.create(WidgetKind::DataGrid, None).unwrap();

    let (mut producer, hook) = MockRowProducer::new();
    let repaints = RepaintCounter::new();
    let model = WindowedDataGridModel::new(
        8,
        1,
        WindowedDataGridConfig::new(2, 4096),
        hook,
        repaints.hook(),
    );
    let handle = model.handle();
    ui.set_data_grid_model(grid, Box::new(model))
        .expect("windowed model accepted");

    let retained = ui.backend().data_grid_model(grid).expect("retained model");

    // Fill the two-row window through the backend-retained model.
    for row in 0..2 {
        assert_eq!(retained.value_at(row, 0), "…");
    }
    producer.set_default_cells(|row| vec![format!("r{row}")]);
    assert_eq!(producer.serve_pending(&handle).len(), 2);
    assert_eq!(handle.resident_row_count(), 2);

    // A backend paint pass pins its visible band on this same trait object;
    // a delivery that needs room is refused instead of evicting a row the
    // pass is about to read.
    retained.pin_visible_band(0, 2);
    assert_eq!(retained.value_at(2, 0), "…");
    assert_eq!(
        handle.deliver_row(2, vec!["r2".to_owned()]),
        WindowedDelivery::Rejected(WindowedDeliveryRejection::NoEvictableVictim)
    );
    assert_eq!(handle.resident_row_count(), 2, "the bound held");
    assert_eq!(handle.evictions(), 0);

    // Releasing the band through the trait ends the pass scope: the refused
    // row re-requests and then lands by evicting the LRU row normally.
    retained.clear_pinned_band();
    assert_eq!(retained.value_at(2, 0), "…");
    assert_eq!(
        handle.deliver_row(2, vec!["r2".to_owned()]),
        WindowedDelivery::Applied { evicted: vec![0] }
    );
    assert!(!handle.is_row_resident(0));
    assert!(handle.is_row_resident(2));
}
