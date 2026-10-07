use std::time::Duration;

use crate::timer::TimerId;
use crate::{GuiError, GuiResult, WidgetId};

/// Bounded cadence for coalesced motion progress updates.
pub const MOTION_TICK_CADENCE: Duration = Duration::from_millis(16);

/// Stable identifier for one motion allocated by a `Ui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MotionId(pub u64);

/// Linear progress timing for a motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionSpec {
    /// Positive duration from start to completion. Zero is rejected by
    /// [`MotionSpec::validate`]; addition to the backend clock must also fit
    /// in `Duration`, or starting the motion returns a deadline error.
    pub duration: Duration,
}

impl MotionSpec {
    /// Rejects zero-length motions.
    pub fn validate(self) -> GuiResult<()> {
        if self.duration.is_zero() {
            return Err(GuiError::Backend(
                "Motion duration must be non-zero".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Motion support implemented by a backend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MotionCapabilities {
    /// Motions can be driven by this backend's timer/event loop.
    pub motions: bool,
}

impl MotionCapabilities {
    /// Returns a capability set with all motion operations disabled.
    pub const fn none() -> Self {
        Self { motions: false }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ActiveMotion {
    pub(crate) timer: TimerId,
    pub(crate) widget_id: WidgetId,
    pub(crate) spec: MotionSpec,
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::test_support::MockBackend;
    use crate::{
        GuiError, MotionCapabilities, MotionId, MotionSpec, TimerSpec, Ui, UiEvent, WidgetKind,
        MOTION_TICK_CADENCE,
    };

    fn motion(duration_ms: u64) -> MotionSpec {
        MotionSpec {
            duration: Duration::from_millis(duration_ms),
        }
    }

    #[test]
    fn motion_progress_and_finish_follow_virtual_timer_deadlines() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("move")).unwrap();
        let motion = ui.start_motion(widget, motion(32)).unwrap();

        ui.backend_mut()
            .advance_time(MOTION_TICK_CADENCE - Duration::from_millis(1))
            .unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);

        ui.backend_mut()
            .advance_time(Duration::from_millis(1))
            .unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionTicked {
                motion,
                widget_id: widget,
                progress: 0.5,
            })
        );

        ui.backend_mut().advance_time(MOTION_TICK_CADENCE).unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionTicked {
                motion,
                widget_id: widget,
                progress: 1.0,
            })
        );
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionFinished {
                motion,
                widget_id: widget,
            })
        );
        assert_eq!(ui.poll_event().unwrap(), None);
        assert_eq!(
            ui.cancel_motion(motion),
            Err(GuiError::Backend("Motion not found: 1".to_owned()))
        );
    }

    #[test]
    fn motion_coalesces_elapsed_deadlines_and_finishes_once() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("coalesced")).unwrap();
        let motion = ui.start_motion(widget, motion(32)).unwrap();

        ui.backend_mut()
            .advance_time(Duration::from_millis(48))
            .unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionTicked {
                motion,
                widget_id: widget,
                progress: 1.0,
            })
        );
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionFinished {
                motion,
                widget_id: widget,
            })
        );
        assert_eq!(ui.poll_event().unwrap(), None);
    }

    #[test]
    fn cancellation_purges_queued_ticks_and_stops_future_progress() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("cancel")).unwrap();
        let motion = ui.start_motion(widget, motion(64)).unwrap();

        ui.backend_mut().advance_time(MOTION_TICK_CADENCE).unwrap();
        ui.cancel_motion(motion).unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);

        ui.backend_mut()
            .advance_time(Duration::from_secs(1))
            .unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);
    }

    #[test]
    fn removing_widget_cancels_motion_and_purges_queued_ticks() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("removed")).unwrap();
        let motion = ui.start_motion(widget, motion(64)).unwrap();

        ui.backend_mut().advance_time(MOTION_TICK_CADENCE).unwrap();
        ui.remove(widget).unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);
        assert_eq!(
            ui.cancel_motion(motion),
            Err(GuiError::Backend("Motion not found: 1".to_owned()))
        );
    }

    #[test]
    fn hiding_widget_does_not_stop_its_motion() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("hidden")).unwrap();
        let motion = ui.start_motion(widget, motion(32)).unwrap();
        ui.hide(widget).unwrap();
        ui.backend_mut().advance_time(MOTION_TICK_CADENCE).unwrap();

        assert!(matches!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionTicked {
                motion: event_motion,
                widget_id,
                progress,
            }) if event_motion == motion && widget_id == widget && progress == 0.5
        ));
    }

    #[test]
    fn native_refusal_zero_duration_and_timer_deadline_overflow_are_explicit() {
        let mut backend = MockBackend::default();
        backend.set_motion_capabilities(MotionCapabilities::none());
        let mut ui = Ui::new(backend);
        let widget = ui.create(WidgetKind::Button, Some("refused")).unwrap();

        assert_eq!(
            ui.start_motion(widget, motion(32)),
            Err(GuiError::UnsupportedCapability("ui_motion".to_owned()))
        );
        assert_eq!(
            ui.start_motion(widget, motion(0)),
            Err(GuiError::Backend(
                "Motion duration must be non-zero".to_owned()
            ))
        );

        ui.backend_mut()
            .set_motion_capabilities(MotionCapabilities { motions: true });
        ui.backend_mut().advance_time(Duration::MAX).unwrap();
        assert!(matches!(
            ui.start_motion(widget, motion(32)),
            Err(GuiError::Backend(message)) if message.contains("deadline overflow")
        ));
    }

    #[test]
    fn short_motions_finish_at_their_first_deadline() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("short")).unwrap();
        let motion = ui.start_motion(widget, motion(5)).unwrap();
        ui.backend_mut()
            .advance_time(Duration::from_millis(4))
            .unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);
        ui.backend_mut()
            .advance_time(Duration::from_millis(1))
            .unwrap();

        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionTicked {
                motion,
                widget_id: widget,
                progress: 1.0,
            })
        );
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionFinished {
                motion,
                widget_id: widget,
            })
        );
    }

    #[test]
    fn motion_ids_are_monotonic_and_timer_events_remain_distinct() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("ids")).unwrap();
        let timer = ui
            .start_timer(TimerSpec {
                first_delay: MOTION_TICK_CADENCE,
                interval: Some(MOTION_TICK_CADENCE),
                coalesce: true,
            })
            .unwrap();
        let first = ui.start_motion(widget, motion(64)).unwrap();
        ui.cancel_motion(first).unwrap();
        let second = ui.start_motion(widget, motion(64)).unwrap();
        assert_eq!(first, MotionId(1));
        assert_eq!(second, MotionId(2));

        ui.backend_mut().advance_time(MOTION_TICK_CADENCE).unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::TimerFired {
                timer,
                elapsed: MOTION_TICK_CADENCE,
                missed: 0,
            })
        );
        assert!(matches!(
            ui.poll_event().unwrap(),
            Some(UiEvent::MotionTicked {
                motion,
                widget_id,
                ..
            }) if motion == second && widget_id == widget
        ));
    }
}
