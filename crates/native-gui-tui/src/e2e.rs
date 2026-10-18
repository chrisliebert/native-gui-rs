//! Deterministic settle seam for the TUI e2e and capture lanes (B-1202).
//!
//! The TUI lane has no compositor, so "settled" cannot mean "the OS finished
//! painting". It means the harness finished its own deterministic work: every
//! queued event reached the application handler, layout has no pending
//! invalidation, and two consecutive render passes produced byte-identical
//! cell grids. [`settle`] is the single implementation of that loop; the
//! scenario suite and the gallery runner both call it so they can never
//! disagree about readiness.
//!
//! Nothing here opens a TTY or needs `DISPLAY`; the whole module is
//! dependency-free and runs on every host.

use std::time::{Duration, Instant};

use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::{LoopFlow, Ui, UiEvent, WidgetId, WidgetKind};

use crate::grid::{CellGrid, CELL_HEIGHT_PX, CELL_WIDTH_PX};
use crate::TuiBackend;

/// Bounds applied to one [`settle`] call.
///
/// The defaults match the B-1201 design: 64 events, 8 render passes and a
/// 1000 ms wall-clock safety bound. Exhausting any bound is a typed
/// `e2e.timeout` error, never a partial frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettleBudget {
    /// Maximum application/backend events the drain may deliver.
    pub max_events: usize,
    /// Maximum render passes the stabilisation loop may run.
    pub max_render_passes: usize,
    /// Wall-clock safety bound for the whole settle.
    pub max_duration: Duration,
}

impl SettleBudget {
    /// Creates an explicit budget.
    pub const fn new(max_events: usize, max_render_passes: usize, max_duration: Duration) -> Self {
        Self {
            max_events,
            max_render_passes,
            max_duration,
        }
    }
}

impl Default for SettleBudget {
    fn default() -> Self {
        Self::new(64, 8, Duration::from_millis(1000))
    }
}

/// What one successful [`settle`] observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettleReport {
    /// Events delivered to the application handler.
    pub events_dispatched: usize,
    /// Render passes consumed before two consecutive frames matched.
    pub render_passes: usize,
    /// Backend frame sequence after the final render pass.
    pub frame_seq: u64,
}

/// Recomputes pending layout at the backend's fixed viewport size.
///
/// [`Ui::compute_layout_if_dirty`] only knows a root's size after one explicit
/// `compute_layout` call. A fresh headless backend has never resized a window,
/// so settle adopts the first window as the layout root and lays it out at
/// `cols*8 x rows*16` before giving up. This keeps the gallery runner from
/// timing out on a UI that simply never saw a resize.
fn flush_layout(ui: &mut Ui<TuiBackend>) {
    ui.compute_layout_if_dirty();
    if !ui.has_dirty_layout() {
        return;
    }

    let size = {
        let backend = ui.backend();
        (
            backend.cols() as f32 * CELL_WIDTH_PX as f32,
            backend.rows() as f32 * CELL_HEIGHT_PX as f32,
        )
    };
    let mut roots: Vec<WidgetId> = ui.layout_roots().iter().copied().collect();
    if roots.is_empty() {
        let adopted = ui
            .e2e_widget_specs()
            .find(|spec| spec.kind == WidgetKind::Window)
            .map(|spec| spec.id);
        if let Some(window) = adopted {
            let _ = ui.set_layout_root(window);
            roots.push(window);
        }
    }
    for root in roots {
        let _ = ui.compute_layout(root, size.0, size.1);
    }
}

fn settle_timeout(stage: &str, budget: &SettleBudget) -> GuiError {
    GuiError::Backend(format!(
        "e2e.timeout: tui settle exhausted {stage} budget \
         ({} events, {} render passes, {} ms)",
        budget.max_events,
        budget.max_render_passes,
        budget.max_duration.as_millis()
    ))
}

/// Drains events and renders until the TUI frame is deterministic.
///
/// The loop is synchronous by design: it calls [`Ui::e2e_dispatch_one`] until
/// the queue is empty, flushes pending layout, then renders until two
/// consecutive [`CellGrid`]s are equal with no dirty layout. Only then does it
/// call [`TuiBackend::mark_settled`].
///
/// An [`LoopFlow::Exit`] from the handler stops the drain, matching the shared
/// runner contract. The application handler still gets every event that was
/// already queued before the exit.
pub fn settle<H>(
    ui: &mut Ui<TuiBackend>,
    handler: &mut H,
    budget: SettleBudget,
) -> GuiResult<SettleReport>
where
    H: FnMut(&mut Ui<TuiBackend>, UiEvent) -> GuiResult<LoopFlow>,
{
    let started = Instant::now();

    let mut events_dispatched = 0usize;
    loop {
        if started.elapsed() >= budget.max_duration {
            return Err(settle_timeout("wall-clock", &budget));
        }
        let dispatched = ui.e2e_dispatch_one(handler)?;
        let Some(flow) = dispatched else {
            break;
        };
        // The probe above had to deliver an event before we learned it existed.
        // Count it first, then refuse to continue past the configured budget:
        // the caller still gets a typed timeout and no settled frame.
        if events_dispatched >= budget.max_events {
            return Err(settle_timeout("event", &budget));
        }
        events_dispatched += 1;
        if flow == LoopFlow::Exit {
            break;
        }
    }

    let mut previous: Option<CellGrid> = None;
    let mut render_passes = 0usize;
    loop {
        if started.elapsed() >= budget.max_duration {
            return Err(settle_timeout("wall-clock", &budget));
        }
        if render_passes >= budget.max_render_passes {
            return Err(settle_timeout("render", &budget));
        }

        flush_layout(ui);
        let rendered = ui.backend_mut().render().clone();
        render_passes += 1;

        let stable = !ui.has_dirty_layout() && previous.as_ref() == Some(&rendered);
        if stable {
            break;
        }
        previous = Some(rendered);
    }

    let backend = ui.backend_mut();
    backend.mark_settled();
    Ok(SettleReport {
        events_dispatched,
        render_passes,
        frame_seq: backend.frame_seq(),
    })
}

/// Sanitises a scenario name into one safe artifact directory component.
///
/// Only ASCII alphanumerics, `-` and `_` survive; every other character
/// (including `/`, `\`, `:` and `.`) becomes `_`, runs collapse, leading and
/// trailing underscores are trimmed, and the result is capped at 64 bytes.
/// An empty or fully replaced name becomes `scenario`. A caller can therefore
/// never escape the configured artifact root.
pub fn sanitize_artifact_name(name: &str) -> String {
    const MAX_LEN: usize = 64;
    let mut out = String::with_capacity(name.len().min(MAX_LEN));
    let mut last_underscore = false;
    for ch in name.chars() {
        if out.len() >= MAX_LEN {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
            last_underscore = ch == '_';
        } else if !last_underscore {
            out.push('_');
            last_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "scenario".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WidgetKind;
    use native_gui_core::widgets::WidgetId;
    use native_gui_core::Backend;

    fn window_ui() -> (Ui<TuiBackend>, WidgetId) {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("settle"))
            .expect("window");
        ui.show(window).expect("show");
        (ui, window)
    }

    #[test]
    fn settle_marks_a_stable_empty_frame() {
        let (mut ui, _window) = window_ui();
        let mut events = Vec::new();
        let report = settle(
            &mut ui,
            &mut |_ui, event| {
                events.push(event);
                Ok(LoopFlow::Continue)
            },
            SettleBudget::default(),
        )
        .expect("empty UI settles");

        assert_eq!(report.events_dispatched, 0);
        assert_eq!(report.render_passes, 2, "stability needs two passes");
        assert_eq!(report.frame_seq, 2);
        assert!(ui.backend().is_settled());
        assert!(events.is_empty());
    }

    #[test]
    fn settle_delivers_the_single_queued_action_once() {
        let (mut ui, window) = window_ui();
        let button = ui.create(WidgetKind::Button, Some("Run")).expect("button");
        ui.attach(window, button).expect("attach");
        ui.backend_mut().e2e_click(button).expect("queue click");

        let mut events = Vec::new();
        let report = settle(
            &mut ui,
            &mut |_ui, event| {
                events.push(event);
                Ok(LoopFlow::Continue)
            },
            SettleBudget::default(),
        )
        .expect("click settles");

        assert_eq!(report.events_dispatched, 1);
        assert_eq!(
            events,
            vec![UiEvent::Clicked { widget_id: button }],
            "exactly one activation event"
        );
        assert!(ui.backend().is_settled());
    }

    #[test]
    fn settle_exhaustion_is_a_typed_timeout_without_a_settled_frame() {
        let (mut ui, window) = window_ui();
        let button = ui.create(WidgetKind::Button, Some("Run")).expect("button");
        ui.attach(window, button).expect("attach");
        ui.backend_mut().e2e_click(button).expect("queue click");

        let error = settle(
            &mut ui,
            &mut |_ui, _event| Ok(LoopFlow::Continue),
            SettleBudget::new(0, 8, Duration::from_millis(1000)),
        )
        .expect_err("event budget zero must time out");

        assert!(
            matches!(&error, GuiError::Backend(message) if message.starts_with("e2e.timeout:")),
            "typed timeout, got {error}"
        );
        assert!(
            !ui.backend().is_settled(),
            "a failed settle must not publish a settled frame"
        );
    }

    #[test]
    fn render_budget_exhaustion_is_a_typed_timeout() {
        let (mut ui, _window) = window_ui();
        let error = settle(
            &mut ui,
            &mut |_ui, _event| Ok(LoopFlow::Continue),
            SettleBudget::new(64, 1, Duration::from_millis(1000)),
        )
        .expect_err("one render pass cannot prove stability");

        assert!(matches!(
            &error,
            GuiError::Backend(message) if message.starts_with("e2e.timeout:")
        ));
        assert!(!ui.backend().is_settled());
    }

    #[test]
    fn artifact_names_are_single_components() {
        assert_eq!(
            sanitize_artifact_name("../../escape/../bad name"),
            "escape_bad_name"
        );
        assert_eq!(sanitize_artifact_name("tui:capture"), "tui_capture");
        assert_eq!(sanitize_artifact_name("..."), "scenario");
        assert_eq!(sanitize_artifact_name(""), "scenario");
        assert!(!sanitize_artifact_name("a/b").contains('/'));
        assert!(sanitize_artifact_name(&"x".repeat(200)).len() <= 64);
    }

    #[test]
    fn the_settle_marker_names_the_lane_and_viewport() {
        let backend = TuiBackend::default();
        assert_eq!(
            backend.capture_ready_marker("gui_widget_button"),
            "NATIVE_GUI_CAPTURE_READY gui_widget_button 80x24"
        );
    }
}
