use std::time::Duration;

use crate::{GuiError, GuiResult};

/// Stable identifier for one timer allocated by a `Ui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TimerId(pub u64);

/// Timing policy for a one-shot or repeating timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerSpec {
    /// Delay from start until the first deadline.
    pub first_delay: Duration,
    /// `None` makes a one-shot timer; a non-zero duration repeats it.
    pub interval: Option<Duration>,
    /// Coalesce missed intervals into one event; `missed` counts additional
    /// deadlines skipped beyond the notification delivered.
    pub coalesce: bool,
}

impl Default for TimerSpec {
    fn default() -> Self {
        Self {
            first_delay: Duration::ZERO,
            interval: None,
            coalesce: true,
        }
    }
}

impl TimerSpec {
    /// Rejects zero-length repeating intervals, which could otherwise fire
    /// forever without advancing the clock.
    pub fn validate(self) -> GuiResult<()> {
        if self.interval == Some(Duration::ZERO) {
            return Err(GuiError::Backend(
                "Repeating timers require a non-zero interval".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Whether a widget-scoped timer stops on remove or on both hide and remove.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TimerStopPolicy {
    #[default]
    Remove,
    RemoveOrHide,
}

/// One timer notification, measured from its original start time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerFire {
    pub timer: TimerId,
    pub elapsed: Duration,
    /// Additional elapsed deadlines coalesced into this notification.
    pub missed: u32,
}

/// Timer operations a backend has implemented with evidence.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimerCapabilities {
    /// One-shot and repeating timers are available.
    pub timers: bool,
    /// Timers can be bound to widget hide/remove lifecycle.
    pub widget_timers: bool,
}

impl TimerCapabilities {
    /// Returns a capability set with every flag disabled.
    pub const fn none() -> Self {
        Self {
            timers: false,
            widget_timers: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockBackend;
    use crate::{Ui, UiEvent, WidgetId, WidgetKind};

    fn timer(first_ms: u64, interval_ms: Option<u64>, coalesce: bool) -> TimerSpec {
        TimerSpec {
            first_delay: Duration::from_millis(first_ms),
            interval: interval_ms.map(Duration::from_millis),
            coalesce,
        }
    }

    #[test]
    fn mock_timers_never_fire_early_and_report_anchor_elapsed_time() {
        let mut ui = Ui::new(MockBackend::default());
        let timer = ui.start_timer(timer(10, None, true)).unwrap();
        ui.backend_mut()
            .advance_time(Duration::from_millis(9))
            .unwrap();
        assert_eq!(ui.backend().now(), Duration::from_millis(9));
        assert_eq!(ui.poll_event().unwrap(), None);

        ui.backend_mut()
            .advance_time(Duration::from_millis(1))
            .unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::TimerFired {
                timer,
                elapsed: Duration::from_millis(10),
                missed: 0,
            })
        );
        assert_eq!(
            ui.cancel_timer(timer).unwrap_err(),
            GuiError::Backend(format!("Timer not found: {}", timer.0))
        );
    }

    #[test]
    fn coalesced_intervals_count_skipped_deadlines_and_noncoalesced_fires_each() {
        let mut ui = Ui::new(MockBackend::default());
        let coalesced = ui.start_timer(timer(10, Some(10), true)).unwrap();
        ui.backend_mut()
            .advance_time(Duration::from_millis(35))
            .unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::TimerFired {
                timer: coalesced,
                elapsed: Duration::from_millis(35),
                missed: 2,
            })
        );
        ui.backend_mut()
            .advance_time(Duration::from_millis(5))
            .unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::TimerFired {
                timer: coalesced,
                elapsed: Duration::from_millis(40),
                missed: 0,
            })
        );
        ui.cancel_timer(coalesced).unwrap();

        let every_deadline = ui.start_timer(timer(10, Some(10), false)).unwrap();
        ui.backend_mut()
            .advance_time(Duration::from_millis(35))
            .unwrap();
        for elapsed in [35, 35, 35] {
            assert_eq!(
                ui.poll_event().unwrap(),
                Some(UiEvent::TimerFired {
                    timer: every_deadline,
                    elapsed: Duration::from_millis(elapsed),
                    missed: 0,
                })
            );
        }
        ui.cancel_timer(every_deadline).unwrap();
    }

    #[test]
    fn due_timer_order_is_deadline_then_timer_id() {
        let mut ui = Ui::new(MockBackend::default());
        let later = ui.start_timer(timer(20, None, true)).unwrap();
        let first_tie = ui.start_timer(timer(10, None, true)).unwrap();
        let second_tie = ui.start_timer(timer(10, None, true)).unwrap();
        ui.backend_mut()
            .advance_time(Duration::from_millis(20))
            .unwrap();

        for (timer, elapsed) in [(first_tie, 20), (second_tie, 20), (later, 20)] {
            assert_eq!(
                ui.poll_event().unwrap(),
                Some(UiEvent::TimerFired {
                    timer,
                    elapsed: Duration::from_millis(elapsed),
                    missed: 0,
                })
            );
        }
        assert_eq!(ui.poll_event().unwrap(), None);
    }

    #[test]
    fn cancel_and_widget_hide_remove_purge_pending_fires() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("timed")).unwrap();
        let cancelled = ui.start_timer(timer(10, None, true)).unwrap();
        ui.cancel_timer(cancelled).unwrap();
        assert_eq!(
            ui.cancel_timer(cancelled).unwrap_err(),
            GuiError::Backend(format!("Timer not found: {}", cancelled.0))
        );

        let remove_or_hide = ui
            .start_widget_timer(widget, timer(10, None, true), TimerStopPolicy::RemoveOrHide)
            .unwrap();
        let remove_only = ui
            .start_widget_timer(widget, timer(10, None, true), TimerStopPolicy::Remove)
            .unwrap();
        ui.hide(widget).unwrap();
        ui.backend_mut()
            .advance_time(Duration::from_millis(10))
            .unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::TimerFired {
                timer: remove_only,
                elapsed: Duration::from_millis(10),
                missed: 0,
            })
        );
        assert_eq!(ui.poll_event().unwrap(), None);
        assert_eq!(
            ui.cancel_timer(remove_or_hide).unwrap_err(),
            GuiError::Backend(format!("Timer not found: {}", remove_or_hide.0))
        );
        ui.cancel_timer(remove_only).unwrap_err();

        let remove_on_teardown = ui
            .start_widget_timer(widget, timer(20, None, true), TimerStopPolicy::Remove)
            .unwrap();
        ui.remove(widget).unwrap();
        ui.backend_mut()
            .advance_time(Duration::from_millis(20))
            .unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);
        assert_eq!(
            ui.cancel_timer(remove_on_teardown).unwrap_err(),
            GuiError::Backend(format!("Timer not found: {}", remove_on_teardown.0))
        );

        let pending_widget = ui.create(WidgetKind::Button, Some("pending")).unwrap();
        let pending = ui
            .start_widget_timer(
                pending_widget,
                timer(5, None, true),
                TimerStopPolicy::RemoveOrHide,
            )
            .unwrap();
        ui.backend_mut()
            .advance_time(Duration::from_millis(5))
            .unwrap();
        ui.remove(pending_widget).unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);
        assert_eq!(
            ui.cancel_timer(pending).unwrap_err(),
            GuiError::Backend(format!("Timer not found: {}", pending.0))
        );
    }

    #[test]
    fn wait_event_auto_advances_only_when_queues_are_empty() {
        let mut ui = Ui::new(MockBackend::default());
        let timer = ui.start_timer(timer(5, None, true)).unwrap();
        ui.backend_mut().push_event(UiEvent::Clicked {
            widget_id: WidgetId(99),
        });
        assert_eq!(
            ui.wait_event().unwrap(),
            UiEvent::Clicked {
                widget_id: WidgetId(99)
            }
        );
        assert_eq!(ui.backend().now(), Duration::ZERO);
        assert_eq!(
            ui.wait_event().unwrap(),
            UiEvent::TimerFired {
                timer,
                elapsed: Duration::from_millis(5),
                missed: 0,
            }
        );
        assert_eq!(ui.backend().now(), Duration::from_millis(5));
    }

    #[test]
    fn modal_wait_auto_advances_virtual_time_without_sleeping() {
        let mut ui = Ui::new(MockBackend::default());
        let timer = ui.start_timer(timer(7, None, true)).unwrap();
        ui.backend_mut().begin_modal_loop();
        ui.backend_mut().script_modal_event(UiEvent::Clicked {
            widget_id: WidgetId(99),
        });
        assert_eq!(
            ui.wait_event().unwrap(),
            UiEvent::Clicked {
                widget_id: WidgetId(99)
            }
        );
        assert_eq!(ui.backend().now(), Duration::ZERO);
        assert_eq!(
            ui.wait_event().unwrap(),
            UiEvent::TimerFired {
                timer,
                elapsed: Duration::from_millis(7),
                missed: 0,
            }
        );
        assert_eq!(ui.backend().modal_loops[0].delivered, 2);
        assert!(ui.backend_mut().end_modal_loop().is_empty());
    }

    #[test]
    fn timer_spec_and_native_capability_gates_are_explicit() {
        let mut ui = Ui::new(MockBackend::default());
        let widget = ui.create(WidgetKind::Button, Some("timed")).unwrap();
        assert!(
            ui.start_timer(timer(1, Some(0), true))
                .unwrap_err()
                .to_string()
                .contains("non-zero interval")
        );

        ui.backend_mut()
            .set_timer_capabilities(TimerCapabilities::none());
        assert_eq!(
            ui.start_timer(timer(1, None, true)).unwrap_err(),
            GuiError::UnsupportedCapability("ui_timer".to_owned())
        );
        assert_eq!(
            ui.start_widget_timer(widget, timer(1, None, true), TimerStopPolicy::Remove)
                .unwrap_err(),
            GuiError::UnsupportedCapability("ui_timer".to_owned())
        );
        assert_eq!(
            ui.cancel_timer(TimerId(u64::MAX)).unwrap_err(),
            GuiError::Backend(format!("Timer not found: {}", u64::MAX))
        );

        let capabilities = TimerCapabilities {
            timers: true,
            widget_timers: false,
        };
        ui.backend_mut().set_timer_capabilities(capabilities);
        assert_eq!(
            ui.start_widget_timer(widget, timer(1, None, true), TimerStopPolicy::Remove)
                .unwrap_err(),
            GuiError::UnsupportedCapability("widget_timer".to_owned())
        );
    }
}
