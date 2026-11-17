//! Win32 native timer implementation (CAP-010, B-1049).

use std::collections::HashMap;
use std::time::Instant;

use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::{TimerId, TimerSpec, TimerStopPolicy, UiEvent, WidgetId};

/// Internal record of one active Win32 native timer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Win32Timer {
    pub spec: TimerSpec,
    pub started_at: Instant,
    pub deadline: Instant,
    pub widget_scope: Option<(WidgetId, TimerStopPolicy)>,
}

/// Win32 timer engine managing timer scheduling, deadlines, and Win32 `SetTimer`/`KillTimer` dispatch.
#[derive(Debug, Default)]
pub(crate) struct TimerEngine {
    timers: HashMap<TimerId, Win32Timer>,
    pending_timer_scopes: HashMap<TimerId, (WidgetId, TimerStopPolicy)>,
    os_timer_id: Option<usize>,
}

impl Drop for TimerEngine {
    fn drop(&mut self) {
        if let Some(timer_id) = self.os_timer_id.take() {
            // SAFETY: KillTimer with None cleans up the thread timer owned by this engine without retaining pointers.
            unsafe {
                let _ = KillTimer(None, timer_id);
            }
        }
    }
}

impl TimerEngine {
    /// Creates a new, empty timer engine.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Returns true if the timer id is active.
    pub(crate) fn has_timer(&self, timer: TimerId) -> bool {
        self.timers.contains_key(&timer)
    }

    /// Returns the number of active timers.
    pub(crate) fn timer_count(&self) -> usize {
        self.timers.len()
    }

    /// Returns true if there are any active timers or pending timer scopes.
    pub(crate) fn has_active_or_pending_timers(&self) -> bool {
        !self.timers.is_empty() || !self.pending_timer_scopes.is_empty()
    }

    /// Returns the deadline for the given timer id, if active.
    pub(crate) fn timer_deadline(&self, timer: TimerId) -> Option<Instant> {
        self.timers.get(&timer).map(|t| t.deadline)
    }

    /// Starts a standalone one-shot or repeating timer.
    pub(crate) fn start_timer(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        spec.validate()?;
        if self.timers.contains_key(&timer) {
            return Err(GuiError::Backend(format!(
                "Timer already exists: {}",
                timer.0
            )));
        }
        let now = Instant::now();
        let deadline = now
            .checked_add(spec.first_delay)
            .ok_or_else(|| GuiError::Backend("Timer deadline overflow".to_owned()))?;
        self.timers.insert(
            timer,
            Win32Timer {
                spec,
                started_at: now,
                deadline,
                widget_scope: None,
            },
        );
        self.rearm_os_timer();
        Ok(())
    }

    /// Starts a timer bound to a widget lifecycle.
    pub(crate) fn start_widget_timer(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        spec.validate()?;
        if self.timers.contains_key(&timer) {
            return Err(GuiError::Backend(format!(
                "Timer already exists: {}",
                timer.0
            )));
        }
        let now = Instant::now();
        let deadline = now
            .checked_add(spec.first_delay)
            .ok_or_else(|| GuiError::Backend("Timer deadline overflow".to_owned()))?;
        self.timers.insert(
            timer,
            Win32Timer {
                spec,
                started_at: now,
                deadline,
                widget_scope: Some((widget_id, stop_policy)),
            },
        );
        self.rearm_os_timer();
        Ok(())
    }

    /// Cancels a live timer id.
    pub(crate) fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        self.pending_timer_scopes.remove(&timer);
        if self.timers.remove(&timer).is_none() {
            return Err(GuiError::Backend(format!("Timer not found: {}", timer.0)));
        }
        self.rearm_os_timer();
        Ok(())
    }

    /// Cancels timers matching the predicate and returns their IDs.
    pub(crate) fn cancel_widget_timers<F>(&mut self, mut predicate: F) -> Vec<TimerId>
    where
        F: FnMut(WidgetId, TimerStopPolicy) -> bool,
    {
        let mut to_remove: Vec<TimerId> = self
            .timers
            .iter()
            .filter_map(|(&id, timer)| {
                let (scope, policy) = timer.widget_scope?;
                predicate(scope, policy).then_some(id)
            })
            .collect();
        for &id in &to_remove {
            self.timers.remove(&id);
        }
        let pending_to_remove: Vec<TimerId> = self
            .pending_timer_scopes
            .iter()
            .filter_map(|(&id, &(scope, policy))| predicate(scope, policy).then_some(id))
            .collect();
        for &id in &pending_to_remove {
            self.pending_timer_scopes.remove(&id);
            if !to_remove.contains(&id) {
                to_remove.push(id);
            }
        }
        if !to_remove.is_empty() {
            self.rearm_os_timer();
        }
        to_remove
    }

    /// Rearms the OS-level thread timer for the next earliest deadline.
    pub(crate) fn rearm_os_timer(&mut self) {
        if let Some(timer_id) = self.os_timer_id.take() {
            // SAFETY: KillTimer takes None for thread timers and the timer_id returned by SetTimer; no pointers are passed.
            unsafe {
                let _ = KillTimer(None, timer_id);
            }
        }

        let Some(earliest) = self.timers.values().map(|t| t.deadline).min() else {
            return;
        };

        let now = Instant::now();
        let delay_ms = if earliest <= now {
            1
        } else {
            let diff = earliest.duration_since(now).as_millis();
            (diff as u32).clamp(1, u32::MAX)
        };

        // SAFETY: SetTimer with None creates a thread timer on the calling thread's message queue; no pointers are passed or retained.
        let new_id = unsafe { SetTimer(None, 0, delay_ms, None) };
        if new_id != 0 {
            self.os_timer_id = Some(new_id);
        }
    }

    /// Services all due timers, advancing deadlines and generating sorted `UiEvent::TimerFired` events.
    pub(crate) fn service_due_timers(&mut self) -> GuiResult<Vec<UiEvent>> {
        let now = Instant::now();
        let due: Vec<(TimerId, Win32Timer)> = self
            .timers
            .iter()
            .filter_map(|(&id, &timer)| (timer.deadline <= now).then_some((id, timer)))
            .collect();
        if due.is_empty() {
            return Ok(Vec::new());
        }

        let mut deliveries = Vec::new();
        let mut completed = Vec::new();
        let mut rescheduled = Vec::new();

        for (id, timer) in due {
            if let Some(scope) = timer.widget_scope {
                self.pending_timer_scopes.insert(id, scope);
            }
            let elapsed = now.saturating_duration_since(timer.started_at);
            let Some(interval) = timer.spec.interval else {
                // One-shot timer
                deliveries.push((
                    timer.deadline,
                    id,
                    UiEvent::TimerFired {
                        timer: id,
                        elapsed,
                        missed: 0,
                    },
                ));
                completed.push(id);
                continue;
            };

            if interval.is_zero() {
                completed.push(id);
                continue;
            }

            let overdue = now.saturating_duration_since(timer.deadline);
            let due_count = (overdue.as_nanos() / interval.as_nanos()) as u64 + 1;

            if timer.spec.coalesce {
                let missed = (due_count - 1) as u32;
                let steps = u32::try_from(due_count).unwrap_or(u32::MAX);
                if let Some(next_deadline) =
                    timer.deadline.checked_add(interval.saturating_mul(steps))
                {
                    rescheduled.push((id, next_deadline));
                } else {
                    completed.push(id);
                }
                deliveries.push((
                    timer.deadline,
                    id,
                    UiEvent::TimerFired {
                        timer: id,
                        elapsed,
                        missed,
                    },
                ));
            } else {
                const MAX_UNCOALESCED_FIRES: u64 = 10_000;
                let count = due_count.min(MAX_UNCOALESCED_FIRES);
                for i in 0..count {
                    let deadline = timer.deadline + interval.saturating_mul(i as u32);
                    deliveries.push((
                        deadline,
                        id,
                        UiEvent::TimerFired {
                            timer: id,
                            elapsed,
                            missed: 0,
                        },
                    ));
                }
                let steps = u32::try_from(due_count).unwrap_or(u32::MAX);
                if let Some(next_deadline) =
                    timer.deadline.checked_add(interval.saturating_mul(steps))
                {
                    rescheduled.push((id, next_deadline));
                } else {
                    completed.push(id);
                }
            }
        }

        // Deliveries are sorted by deadline ascending, then TimerId ascending.
        deliveries
            .sort_by(|(d_a, id_a, _), (d_b, id_b, _)| d_a.cmp(d_b).then_with(|| id_a.cmp(id_b)));

        for id in completed {
            self.timers.remove(&id);
        }
        for (id, next_deadline) in rescheduled {
            if let Some(timer) = self.timers.get_mut(&id) {
                timer.deadline = next_deadline;
            }
        }

        self.rearm_os_timer();

        Ok(deliveries.into_iter().map(|(_, _, ev)| ev).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Win32Backend;
    use native_gui_core::{Backend, Ui, WidgetKind, WidgetSpec};
    use std::sync::Mutex;
    use std::thread::sleep;
    use std::time::Duration;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn test_lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn make_spec(first_ms: u64, interval_ms: Option<u64>, coalesce: bool) -> TimerSpec {
        TimerSpec {
            first_delay: Duration::from_millis(first_ms),
            interval: interval_ms.map(Duration::from_millis),
            coalesce,
        }
    }

    fn make_window(id: u64) -> WidgetSpec {
        WidgetSpec::new(WidgetId(id), WidgetKind::Window)
    }

    #[test]
    fn timer_engine_start_oneshot_fire_and_auto_remove() {
        let mut engine = TimerEngine::new();
        let id = TimerId(1);
        engine.start_timer(id, make_spec(5, None, true)).unwrap();
        assert!(engine.has_timer(id));
        assert_eq!(engine.timer_count(), 1);

        // Before deadline, nothing due
        let events = engine.service_due_timers().unwrap();
        assert!(events.is_empty());

        // Wait past deadline
        sleep(Duration::from_millis(15));
        let events = engine.service_due_timers().unwrap();
        assert_eq!(events.len(), 1);
        match &events[0] {
            UiEvent::TimerFired {
                timer,
                elapsed,
                missed,
            } => {
                assert_eq!(*timer, id);
                assert!(*elapsed >= Duration::from_millis(5));
                assert_eq!(*missed, 0);
            }
            other => panic!("expected TimerFired, got {other:?}"),
        }

        // One-shot timer auto-removed
        assert!(!engine.has_timer(id));
        assert_eq!(engine.timer_count(), 0);

        // Second check delivers nothing
        let events2 = engine.service_due_timers().unwrap();
        assert!(events2.is_empty());

        // Cancelling already completed timer fails
        assert!(engine.cancel_timer(id).is_err());
    }

    #[test]
    fn timer_engine_repeating_coalescing() {
        let mut engine = TimerEngine::new();
        let id = TimerId(10);
        engine.start_timer(id, make_spec(5, Some(5), true)).unwrap();

        // Sleep to cover multiple intervals
        sleep(Duration::from_millis(25));
        let events = engine.service_due_timers().unwrap();
        assert_eq!(events.len(), 1);
        match &events[0] {
            UiEvent::TimerFired {
                timer,
                elapsed,
                missed,
            } => {
                assert_eq!(*timer, id);
                assert!(*elapsed >= Duration::from_millis(20));
                assert!(*missed >= 1, "missed should be at least 1, got {missed}");
            }
            other => panic!("expected TimerFired, got {other:?}"),
        }

        // Repeating timer is still alive
        assert!(engine.has_timer(id));
        engine.cancel_timer(id).unwrap();
        assert!(!engine.has_timer(id));
    }

    #[test]
    fn timer_engine_repeating_uncoalesced() {
        let mut engine = TimerEngine::new();
        let id = TimerId(20);
        engine
            .start_timer(id, make_spec(5, Some(5), false))
            .unwrap();

        sleep(Duration::from_millis(25));
        let events = engine.service_due_timers().unwrap();
        assert!(
            events.len() >= 2,
            "uncoalesced timer should deliver multiple events, got {}",
            events.len()
        );
        for ev in &events {
            match ev {
                UiEvent::TimerFired { timer, missed, .. } => {
                    assert_eq!(*timer, id);
                    assert_eq!(*missed, 0);
                }
                other => panic!("expected TimerFired, got {other:?}"),
            }
        }
        engine.cancel_timer(id).unwrap();
    }

    #[test]
    fn timer_engine_ordering_deadline_then_id() {
        let mut engine = TimerEngine::new();
        let later = TimerId(3);
        let first_tie = TimerId(1);
        let second_tie = TimerId(2);

        let now = Instant::now();
        // Insert with exact same deadline for ties
        engine.timers.insert(
            second_tie,
            Win32Timer {
                spec: make_spec(10, None, true),
                started_at: now,
                deadline: now + Duration::from_millis(10),
                widget_scope: None,
            },
        );
        engine.timers.insert(
            first_tie,
            Win32Timer {
                spec: make_spec(10, None, true),
                started_at: now,
                deadline: now + Duration::from_millis(10),
                widget_scope: None,
            },
        );
        engine.timers.insert(
            later,
            Win32Timer {
                spec: make_spec(30, None, true),
                started_at: now,
                deadline: now + Duration::from_millis(30),
                widget_scope: None,
            },
        );

        sleep(Duration::from_millis(40));
        let events = engine.service_due_timers().unwrap();
        assert_eq!(events.len(), 3);

        let fired_ids: Vec<TimerId> = events
            .iter()
            .map(|ev| match ev {
                UiEvent::TimerFired { timer, .. } => *timer,
                _ => panic!("expected TimerFired"),
            })
            .collect();
        assert_eq!(fired_ids, vec![first_tie, second_tie, later]);
    }

    #[test]
    fn timer_spec_validation_rejects_zero_interval() {
        let mut engine = TimerEngine::new();
        let err = engine
            .start_timer(TimerId(1), make_spec(10, Some(0), true))
            .unwrap_err();
        assert!(err.to_string().contains("non-zero interval"));
    }

    #[test]
    fn timer_duplicate_id_rejected() {
        let mut engine = TimerEngine::new();
        let id = TimerId(100);
        engine.start_timer(id, make_spec(10, None, true)).unwrap();
        let err = engine
            .start_timer(id, make_spec(10, None, true))
            .unwrap_err();
        assert!(err.to_string().contains("already exists"));
        engine.cancel_timer(id).unwrap();
    }

    #[test]
    fn win32_backend_start_cancel_and_unknown_refusal() {
        let _guard = test_lock();
        let mut backend = Win32Backend::new("NativeGuiTimerRefusalTest").expect("create backend");
        let timer = TimerId(501);
        backend
            .start_timer(timer, make_spec(50, None, true))
            .expect("start timer");
        assert!(backend.has_timer(timer));

        // Cancel succeeds
        backend.cancel_timer(timer).expect("cancel timer");
        assert!(!backend.has_timer(timer));

        // Unknown / already-cancelled timer returns typed Backend error
        let err = backend.cancel_timer(timer).unwrap_err();
        assert_eq!(
            err,
            GuiError::Backend(format!("Timer not found: {}", timer.0))
        );

        let err_missing = backend.cancel_timer(TimerId(99999)).unwrap_err();
        assert_eq!(
            err_missing,
            GuiError::Backend("Timer not found: 99999".to_string())
        );
    }

    #[test]
    fn win32_backend_poll_event_delivers_timer_fired() {
        let _guard = test_lock();
        let mut backend = Win32Backend::new("NativeGuiTimerPollTest").expect("create backend");
        let timer = TimerId(601);
        backend
            .start_timer(timer, make_spec(5, None, true))
            .expect("start timer");

        sleep(Duration::from_millis(15));
        let event = backend.poll_event().expect("poll event");
        assert!(event.is_some());
        match event.unwrap() {
            UiEvent::TimerFired {
                timer: fired_id,
                elapsed,
                missed,
            } => {
                assert_eq!(fired_id, timer);
                assert!(elapsed >= Duration::from_millis(5));
                assert_eq!(missed, 0);
            }
            other => panic!("expected TimerFired, got {other:?}"),
        }
    }

    #[test]
    fn win32_backend_widget_timer_lifecycle_hide_and_remove() {
        let _guard = test_lock();
        let mut backend =
            Win32Backend::new("NativeGuiTimerWidgetLifecycle").expect("create backend");
        let widget = WidgetId(700);
        backend
            .create_widget(&make_window(700))
            .expect("create window");

        let t_remove_or_hide = TimerId(701);
        let t_remove_only = TimerId(702);

        backend
            .start_widget_timer(
                t_remove_or_hide,
                widget,
                make_spec(50, None, true),
                TimerStopPolicy::RemoveOrHide,
            )
            .expect("start RemoveOrHide timer");
        backend
            .start_widget_timer(
                t_remove_only,
                widget,
                make_spec(50, None, true),
                TimerStopPolicy::Remove,
            )
            .expect("start Remove timer");

        assert!(backend.has_timer(t_remove_or_hide));
        assert!(backend.has_timer(t_remove_only));

        // Hiding the widget stops RemoveOrHide but preserves Remove
        backend.hide(widget).expect("hide widget");
        assert!(!backend.has_timer(t_remove_or_hide));
        assert!(backend.has_timer(t_remove_only));

        let err = backend.cancel_timer(t_remove_or_hide).unwrap_err();
        assert_eq!(
            err,
            GuiError::Backend(format!("Timer not found: {}", t_remove_or_hide.0))
        );

        // Removing the widget stops Remove timer
        backend.remove(widget).expect("remove widget");
        assert!(!backend.has_timer(t_remove_only));
        let err2 = backend.cancel_timer(t_remove_only).unwrap_err();
        assert_eq!(
            err2,
            GuiError::Backend(format!("Timer not found: {}", t_remove_only.0))
        );
    }

    #[test]
    fn win32_backend_hide_and_remove_purge_pending_fired_events() {
        let _guard = test_lock();
        let mut backend = Win32Backend::new("NativeGuiTimerPurgeTest").expect("create backend");
        let widget = WidgetId(800);
        backend
            .create_widget(&make_window(800))
            .expect("create window");

        let timer = TimerId(801);
        backend
            .start_widget_timer(
                timer,
                widget,
                make_spec(5, None, true),
                TimerStopPolicy::RemoveOrHide,
            )
            .expect("start widget timer");

        sleep(Duration::from_millis(15));
        // Service due timers to populate pending_events
        backend.service_due_timers().expect("service timers");

        // Now hide the widget before polling; the pending event must be purged!
        backend.hide(widget).expect("hide widget");
        assert_eq!(backend.poll_event().expect("poll event"), None);
    }

    #[test]
    fn win32_backend_timer_capabilities_disabled_override() {
        let _guard = test_lock();
        std::env::set_var("NATIVE_GUI_DISABLE_TIMERS", "1");

        let mut backend = Win32Backend::new("NativeGuiTimerDisabledTest").expect("create backend");
        let caps = backend.timer_capabilities();
        assert!(!caps.timers);
        assert!(!caps.widget_timers);

        let err = backend
            .start_timer(TimerId(901), make_spec(10, None, true))
            .unwrap_err();
        assert_eq!(err, GuiError::UnsupportedCapability("ui_timer".to_owned()));

        let widget = WidgetId(900);
        backend
            .create_widget(&make_window(900))
            .expect("create window");
        let err_widget = backend
            .start_widget_timer(
                TimerId(902),
                widget,
                make_spec(10, None, true),
                TimerStopPolicy::Remove,
            )
            .unwrap_err();
        assert_eq!(
            err_widget,
            GuiError::UnsupportedCapability("ui_timer".to_owned())
        );

        // Cancel timer on unknown timer still returns "Timer not found"
        let err_cancel = backend.cancel_timer(TimerId(901)).unwrap_err();
        assert_eq!(
            err_cancel,
            GuiError::Backend("Timer not found: 901".to_string())
        );

        std::env::remove_var("NATIVE_GUI_DISABLE_TIMERS");

        let enabled_caps = backend.timer_capabilities();
        assert!(enabled_caps.timers);
        assert!(enabled_caps.widget_timers);
    }

    #[test]
    fn win32_ui_contract_integration() {
        let _guard = test_lock();
        let backend = Win32Backend::new("NativeGuiTimerUiContract").expect("create backend");
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).unwrap();
        let button = ui.create(WidgetKind::Button, Some("btn")).unwrap();
        ui.attach(window, button).unwrap();

        let timer = ui
            .start_widget_timer(
                button,
                make_spec(5, None, true),
                TimerStopPolicy::RemoveOrHide,
            )
            .unwrap();

        sleep(Duration::from_millis(15));
        let event = ui.poll_event().unwrap();
        assert!(event.is_some());
        match event.unwrap() {
            UiEvent::TimerFired {
                timer: fired_id,
                missed,
                ..
            } => {
                assert_eq!(fired_id, timer);
                assert_eq!(missed, 0);
            }
            other => panic!("expected TimerFired, got {other:?}"),
        }

        // Already fired one-shot timer cannot be cancelled again
        assert!(ui.cancel_timer(timer).is_err());
    }
}
