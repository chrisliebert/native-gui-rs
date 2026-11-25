//! Integration tests for the Mock backend's scripted modal-loop driver
//! (`MockUiExt::run_modal_loop`, TEST-006 / B-520) and its retained
//! data-grid virtual model (B-871).
//!
//! B-890: these tests previously lived in `native-gui-mock`'s `#[cfg(test)] mod
//! tests` inside `src/lib.rs`. Because `native-gui-core` `#[path]`-includes that
//! file as its `test_support` shim (B-880), the unit-test build compiled and
//! ran them a second time under `native-gui-core`'s crate identity. This file is an
//! ordinary integration test that links `native-gui-mock` as a normal dependency, so
//! the shim no longer drags any test module into `native-gui-core`'s build. The test
//! bodies are unchanged.

#[cfg(feature = "widgets-data")]
use native_gui_core::widgets::DataGridModel;
use native_gui_core::{LoopFlow, Ui, UiEvent, WidgetId, WidgetKind};
use native_gui_mock::{MockBackend, MockUiExt, ModalLoopOutcome};

#[cfg(feature = "widgets-data")]
use std::sync::Arc;

mod tests {
    use super::*;

    fn submitted(tag: &str, field: WidgetId) -> UiEvent {
        UiEvent::TextSubmitted {
            widget_id: field,
            text: tag.to_owned(),
        }
    }

    fn response(token: u64) -> UiEvent {
        UiEvent::DialogResponse {
            token,
            confirmed: true,
        }
    }

    fn is_response(event: &UiEvent, token: u64) -> bool {
        matches!(event, UiEvent::DialogResponse { token: seen, .. } if *seen == token)
    }

    fn label(event: &UiEvent) -> String {
        match event {
            UiEvent::TextSubmitted { text, .. } => text.clone(),
            UiEvent::DialogResponse { token, .. } => format!("response:{token}"),
            other => format!("other:{other:?}"),
        }
    }

    #[test]
    fn run_modal_loop_dispatches_reentrantly_and_parks_the_outer_queue() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Modal")).unwrap();
        let field = ui.create(WidgetKind::Button, None).unwrap();
        ui.attach(window, field).unwrap();

        // One event is already queued on the flat pump when the modal
        // operation starts.
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: window });

        let mut seen: Vec<String> = Vec::new();
        let mut depths: Vec<usize> = Vec::new();
        let outcome = ui
            .run_modal_loop(
                vec![
                    submitted("modal-1", field),
                    submitted("modal-2", field),
                    response(7),
                ],
                |event| is_response(event, 7),
                |ui, event| {
                    depths.push(ui.backend().modal_loop_depth());
                    seen.push(label(&event));
                    if label(&event) == "modal-2" {
                        // Raised while the modal runs: stays parked with the
                        // pre-modal click instead of interrupting the pump.
                        ui.backend_mut()
                            .push_event(UiEvent::Clicked { widget_id: window });
                    }
                    Ok(LoopFlow::Continue)
                },
            )
            .expect("modal run");

        assert_eq!(outcome, ModalLoopOutcome::Completed { dispatched: 3 });
        assert_eq!(seen, ["modal-1", "modal-2", "response:7"]);
        assert_eq!(
            depths,
            [1, 1, 1],
            "every script event ran inside the open pump"
        );
        assert!(!ui.backend().modal_loop_open(), "the frame closed");
        assert_eq!(
            ui.backend().events.len(),
            2,
            "the nested pump never touched the outer queue"
        );

        // Post-modal drain: the parked events arrive in their original order.
        let mut clicks = 0;
        ui.dispatch_events_with(|_ui, event| {
            assert!(matches!(event, UiEvent::Clicked { .. }));
            clicks += 1;
            Ok(LoopFlow::Continue)
        })
        .unwrap();
        assert_eq!(
            clicks, 2,
            "both parked clicks drained after the loop closed"
        );
        assert!(ui.backend().events.is_empty());
    }

    #[test]
    fn run_modal_loop_reports_a_missing_terminator_as_a_deadlock() {
        let mut ui = Ui::new(MockBackend::default());
        let field = ui.create(WidgetKind::Button, None).unwrap();

        let outcome = ui
            .run_modal_loop(
                vec![submitted("only", field)],
                |event| is_response(event, 7),
                |_ui, _event| Ok(LoopFlow::Continue),
            )
            .expect("modal run");

        assert_eq!(outcome, ModalLoopOutcome::Deadlocked { dispatched: 1 });
        assert!(
            !ui.backend().modal_loop_open(),
            "the frame closes on the deadlock path"
        );
        // The deterministic report replaces a parked pump: flat polling is
        // empty again and the test continues instead of hanging.
        assert_eq!(ui.poll_event().unwrap(), None);
    }

    #[test]
    fn nested_modal_loops_finish_the_inner_pump_before_the_outer_resumes() {
        let mut ui = Ui::new(MockBackend::default());
        let field = ui.create(WidgetKind::Button, None).unwrap();

        let mut seen: Vec<String> = Vec::new();
        let mut depths: Vec<usize> = Vec::new();
        let outcome = ui
            .run_modal_loop(
                vec![
                    submitted("outer-1", field),
                    submitted("outer-2", field),
                    response(1),
                ],
                |event| is_response(event, 1),
                |ui, event| {
                    depths.push(ui.backend().modal_loop_depth());
                    seen.push(label(&event));
                    if label(&event) == "outer-1" {
                        // A second modal operation raised from inside the
                        // first one: the dialog-inside-a-drag case.
                        let inner = ui
                            .run_modal_loop(
                                vec![submitted("inner-1", field), response(2)],
                                |event| is_response(event, 2),
                                |ui, event| {
                                    depths.push(ui.backend().modal_loop_depth());
                                    seen.push(label(&event));
                                    Ok(LoopFlow::Continue)
                                },
                            )
                            .expect("inner modal run");
                        assert_eq!(inner, ModalLoopOutcome::Completed { dispatched: 2 });
                    }
                    Ok(LoopFlow::Continue)
                },
            )
            .expect("outer modal run");

        assert_eq!(outcome, ModalLoopOutcome::Completed { dispatched: 3 });
        assert_eq!(
            seen,
            ["outer-1", "inner-1", "response:2", "outer-2", "response:1"],
            "the inner pump drains fully before the outer pump resumes"
        );
        assert_eq!(depths, [1, 2, 2, 1, 1], "nesting depth per dispatch");
        assert!(!ui.backend().modal_loop_open(), "both frames closed");
    }

    #[test]
    fn a_deadlocked_inner_loop_does_not_wedge_the_outer_pump() {
        let mut ui = Ui::new(MockBackend::default());
        let field = ui.create(WidgetKind::Button, None).unwrap();

        let mut seen: Vec<String> = Vec::new();
        let outcome = ui
            .run_modal_loop(
                vec![submitted("start", field), response(9)],
                |event| is_response(event, 9),
                |ui, event| {
                    seen.push(label(&event));
                    if label(&event) == "start" {
                        // The inner operation scripts no terminator: its pump
                        // reports a deadlock instead of parking, and the
                        // outer operation still finishes.
                        let inner = ui
                            .run_modal_loop(
                                vec![submitted("stuck", field)],
                                |event| is_response(event, 99),
                                |_ui, event| {
                                    seen.push(label(&event));
                                    Ok(LoopFlow::Continue)
                                },
                            )
                            .expect("inner modal run");
                        assert_eq!(inner, ModalLoopOutcome::Deadlocked { dispatched: 1 });
                    }
                    Ok(LoopFlow::Continue)
                },
            )
            .expect("outer modal run");

        assert_eq!(outcome, ModalLoopOutcome::Completed { dispatched: 2 });
        assert_eq!(
            seen,
            ["start", "stuck", "response:9"],
            "the outer pump survived the inner deadlock"
        );
        assert_eq!(ui.backend().modal_loop_depth(), 0, "both frames closed");
    }

    #[test]
    fn flat_event_flow_is_unchanged_outside_modal_loops() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Flat")).unwrap();

        assert_eq!(ui.backend().modal_loop_depth(), 0);
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: window });
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: window });
        let clicked = UiEvent::Clicked { widget_id: window };
        assert_eq!(ui.poll_event().unwrap(), Some(clicked.clone()));
        assert_eq!(ui.poll_event().unwrap(), Some(clicked.clone()));
        assert_eq!(ui.poll_event().unwrap(), None, "the queue drained FIFO");

        // Injection without a running loop is refused, not queued, and
        // closing a frame that was never opened is a no-op.
        assert!(!ui.backend_mut().script_modal_event(clicked));
        assert!(ui.backend_mut().end_modal_loop().is_empty());
        assert!(ui.backend().events.is_empty());
    }

    /// A tiny virtual model used to prove the Mock retains it (B-871):
    /// 3 rows x 2 columns, with `value_at` encoding its coordinates.
    #[cfg(feature = "widgets-data")]
    struct CountingDataGridModel;

    #[cfg(feature = "widgets-data")]
    impl DataGridModel for CountingDataGridModel {
        fn row_count(&self) -> usize {
            3
        }

        fn col_count(&self) -> usize {
            2
        }

        fn value_at(&self, row: usize, col: usize) -> String {
            format!("{row}:{col}")
        }
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn set_data_grid_model_is_retained_and_materialises_no_rows() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Grid")).unwrap();
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.attach(window, grid).unwrap();
        ui.show(window).unwrap();

        ui.set_data_grid_model(grid, Box::new(CountingDataGridModel))
            .expect("virtual model accepted");

        // The model itself is retained and its shape is readable back.
        let backend = ui.backend();
        let model = backend.data_grid_model(grid).expect("retained model");
        assert_eq!(model.row_count(), 3);
        assert_eq!(model.col_count(), 2);
        assert_eq!(model.value_at(1, 1), "1:1");
        assert_eq!(backend.data_grid_model_row_count(grid), Some(3));
        assert_eq!(backend.data_grid_model_col_count(grid), Some(2));

        // Nothing was materialised: the legacy row matrix stays empty and no
        // row write is accounted, so the model never took the rows path.
        assert!(
            backend.created[&grid].data_grid_rows.is_empty(),
            "a virtual model must not populate WidgetSpec::data_grid_rows"
        );
        assert_eq!(backend.row_writes.get(&grid).copied().unwrap_or(0), 0);

        // Widgets without a model report `None` rather than a default shape.
        assert!(backend.data_grid_model(window).is_none());
        assert_eq!(backend.data_grid_model_row_count(window), None);
        assert_eq!(backend.data_grid_model_col_count(window), None);
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn set_data_grid_rows_still_shares_one_allocation_and_counts_writes() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Grid")).unwrap();
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.attach(window, grid).unwrap();
        ui.show(window).unwrap();

        let rows = vec![vec!["A1".to_owned()], vec!["A2".to_owned()]];
        ui.set_data_grid_rows(grid, &rows).expect("rows accepted");

        // B-870 stays intact: one allocation is shared and accounted.
        let spec_rows = &ui.widget(grid).expect("manager spec").data_grid_rows;
        let backend_rows = &ui.backend().created[&grid].data_grid_rows;
        assert!(Arc::ptr_eq(spec_rows, backend_rows));
        assert_eq!(spec_rows.as_ref(), &rows);
        assert_eq!(ui.backend().row_writes.get(&grid).copied(), Some(1));

        // The rows path does not fabricate a virtual model.
        assert!(ui.backend().data_grid_model(grid).is_none());
    }
}
