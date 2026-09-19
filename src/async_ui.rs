//! Sendable UI-thread command proxy for background work (ASYNC-001 / B-149).
//!
//! Background threads never borrow or mutate [`crate::Ui`]. Instead they hold
//! a cloneable, `Send` [`UiProxy`] and post [`TaskCommand`] values into a
//! bounded channel. The UI thread drains that channel inside its event
//! functions (`wait_event`, `poll_event`, `dispatch_events`,
//! `run_until_closed`), applies widget mutations through the same `set_*`
//! paths as direct calls, and surfaces task lifecycle notifications as
//! [`crate::UiEvent::Task`] values.
//!
//! ```
//! use native_gui_rs::backend::mock::MockBackend;
//! use native_gui_rs::{Ui, UiEvent, WidgetKind};
//!
//! let mut ui = Ui::new(MockBackend::default());
//! let label = ui.create(WidgetKind::Label, Some("idle"))?;
//! let proxy = ui.task_proxy();
//!
//! let token = proxy.start_task();
//! let worker_proxy = proxy.clone();
//! std::thread::spawn(move || {
//!     // Do the slow work here, then publish the result.
//!     let _ = worker_proxy.set_text(label, "done");
//!     let _ = worker_proxy.finish(&token);
//! });
//!
//! // The UI thread applies queued commands while it waits for events.
//! while let Ok(event) = ui.wait_event() {
//!     if matches!(event, UiEvent::Task(_)) {
//!         break;
//!     }
//! }
//! assert_eq!(ui.widget(label).and_then(|spec| spec.text.as_deref()), Some("done"));
//! # Ok::<(), native_gui_rs::GuiError>(())
//! ```
//!
//! Guarantees:
//! - commands are applied in FIFO post order;
//! - the queue is bounded (see [`DEFAULT_TASK_QUEUE_CAPACITY`]) and overflow
//!   is reported as [`TaskSendError::Full`] instead of blocking or growing
//!   without bound;
//! - once the owning [`crate::Ui`] is dropped, posts fail with
//!   [`TaskSendError::Closed`], so stale workers stop deterministically;
//! - commands that target removed widgets are rejected (counted in
//!   [`TaskDrainReport::rejected`]) and never panic.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::Arc;

use crate::widgets::WidgetId;

/// Default capacity of the UI command channel created by
/// [`crate::Ui::task_proxy`].
///
/// The bound keeps a runaway worker from growing the queue without limit; a
/// full queue is reported to the worker as [`TaskSendError::Full`] so it can
/// back off or drop intermediate progress updates.
pub const DEFAULT_TASK_QUEUE_CAPACITY: usize = 256;

/// Identifier for one background operation started through
/// [`UiProxy::start_task`].
///
/// IDs are allocated by the proxy (unique per proxy, starting at 1) and are
/// stable for the whole operation, matching the "operation IDs" contract
/// shared with the mobile UI-thread proxy design (B-138).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaskId(pub u64);

impl fmt::Display for TaskId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "task-{}", self.0)
    }
}

/// A command posted from a worker thread to the UI thread.
///
/// Widget commands mutate a widget exactly like the matching
/// [`crate::Ui::set_*`] call; lifecycle commands produce
/// [`crate::UiEvent::Task`] notifications instead of touching natives.
#[derive(Debug, Clone, PartialEq)]
pub enum TaskCommand {
    /// Replaces rows in a DataList/ListView widget.
    SetDataListItems {
        widget_id: WidgetId,
        items: Vec<String>,
    },
    /// Replaces rows in a DataGrid widget.
    SetDataGridRows {
        widget_id: WidgetId,
        rows: Vec<Vec<String>>,
    },
    /// Updates text content for a widget.
    SetText { widget_id: WidgetId, text: String },
    /// Sets numeric value for Slider/SpinBox/ProgressBar widgets.
    SetValue { widget_id: WidgetId, value: i32 },
    /// Sets checked state for check-capable widgets.
    SetChecked { widget_id: WidgetId, checked: bool },
    /// Enables or disables a widget.
    SetEnabled { widget_id: WidgetId, enabled: bool },
    /// Shows or hides a widget.
    SetVisible { widget_id: WidgetId, visible: bool },
    /// Reports intermediate progress for a task (0.0–100.0 by convention).
    Progress { task: TaskId, value: f64 },
    /// Reports that a task finished; posted once per task (duplicates are
    /// delivered as-is so the UI layer can decide how strict to be).
    Finished { task: TaskId },
    /// Reports that a task failed with a human-readable message.
    Failed { task: TaskId, message: String },
}

/// Lifecycle notification for one background task, delivered to the UI
/// thread as [`crate::UiEvent::Task`].
#[derive(Debug, Clone, PartialEq)]
pub enum TaskEvent {
    /// Intermediate progress reported through [`UiProxy::progress`].
    Progress { task: TaskId, value: f64 },
    /// The task finished (completed or cancelled — the app decides which).
    Finished { task: TaskId },
    /// The task failed; `message` is app-defined (e.g. an I/O error).
    Failed { task: TaskId, message: String },
}

/// Why a [`UiProxy`] post was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskSendError {
    /// The bounded queue is full; retry later or drop intermediate updates.
    Full,
    /// The owning [`crate::Ui`] is gone; the worker should stop.
    Closed,
}

impl fmt::Display for TaskSendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TaskSendError::Full => write!(f, "background task queue is full"),
            TaskSendError::Closed => write!(f, "UI thread command channel is closed"),
        }
    }
}

impl std::error::Error for TaskSendError {}

/// Outcome of one [`crate::Ui::drain_task_commands`] call.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TaskDrainReport {
    /// Commands applied successfully (including lifecycle notifications).
    pub applied: usize,
    /// Commands rejected because their target widget is gone or the backend
    /// refused the mutation. Rejections never panic and never stop the drain.
    pub rejected: usize,
}

impl TaskDrainReport {
    /// Total number of commands processed by the drain.
    pub fn total(&self) -> usize {
        self.applied + self.rejected
    }
}

/// Cancellation handle shared between the UI thread and one worker.
///
/// The UI thread keeps a clone and calls [`TaskToken::cancel`]; the worker
/// keeps another clone and polls [`TaskToken::is_cancelled`] between chunks
/// of work. Cancellation is cooperative: the worker decides where it is safe
/// to stop and then posts its final [`TaskCommand::Finished`].
#[derive(Debug, Clone)]
pub struct TaskToken {
    id: TaskId,
    cancelled: Arc<AtomicBool>,
}

impl TaskToken {
    /// The identifier of the task this token belongs to.
    pub fn id(&self) -> TaskId {
        self.id
    }

    /// Requests cancellation. Safe to call from any thread; idempotent.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Returns `true` once [`TaskToken::cancel`] was called.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Cloneable, `Send + Sync` handle used by background threads to post
/// [`TaskCommand`]s to the UI thread.
///
/// Obtained from [`crate::Ui::task_proxy`]. Clones share one bounded queue
/// and one task-ID counter. Every successful post invokes the backend's wake
/// hook (when the backend has one) so a blocked `wait_event` returns promptly
/// and the UI thread can drain the queue.
#[derive(Clone)]
pub struct UiProxy {
    inner: Arc<UiProxyInner>,
}

struct UiProxyInner {
    sender: SyncSender<TaskCommand>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    next_task: AtomicU64,
    capacity: usize,
}

impl fmt::Debug for UiProxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiProxy")
            .field("capacity", &self.inner.capacity)
            .field("has_wake_hook", &self.inner.wake.is_some())
            .finish()
    }
}

impl UiProxy {
    /// Creates a proxy plus the receiving end owned by the UI thread.
    ///
    /// `wake` is the backend's event-loop wake hook ([`crate::Backend::wake_handle`]);
    /// `capacity` is clamped to at least 1.
    pub(crate) fn new(
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
        capacity: usize,
    ) -> (Self, Receiver<TaskCommand>) {
        let capacity = capacity.max(1);
        let (sender, receiver) = sync_channel(capacity);
        let proxy = Self {
            inner: Arc::new(UiProxyInner {
                sender,
                wake,
                next_task: AtomicU64::new(1),
                capacity,
            }),
        };
        (proxy, receiver)
    }

    /// Posts a command to the UI thread.
    ///
    /// Returns [`TaskSendError::Full`] when the bounded queue is full and
    /// [`TaskSendError::Closed`] after the owning `Ui` was dropped.
    pub fn post(&self, command: TaskCommand) -> Result<(), TaskSendError> {
        match self.inner.sender.try_send(command) {
            Ok(()) => {
                if let Some(wake) = &self.inner.wake {
                    wake();
                }
                Ok(())
            }
            Err(TrySendError::Full(_)) => Err(TaskSendError::Full),
            Err(TrySendError::Disconnected(_)) => Err(TaskSendError::Closed),
        }
    }

    /// Starts a new background operation and returns its cancellation token.
    ///
    /// IDs are unique per proxy; clone a token to the worker and keep one
    /// clone on the UI thread for [`TaskToken::cancel`].
    pub fn start_task(&self) -> TaskToken {
        let id = TaskId(self.inner.next_task.fetch_add(1, Ordering::SeqCst));
        TaskToken {
            id,
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The bounded capacity of this proxy's command queue.
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    /// Posts [`TaskCommand::SetText`].
    pub fn set_text(
        &self,
        widget_id: WidgetId,
        text: impl Into<String>,
    ) -> Result<(), TaskSendError> {
        self.post(TaskCommand::SetText {
            widget_id,
            text: text.into(),
        })
    }

    /// Posts a collection replacement for a list widget.
    pub fn set_data_list_items(
        &self,
        widget_id: WidgetId,
        items: impl IntoIterator<Item = String>,
    ) -> Result<(), TaskSendError> {
        self.post(TaskCommand::SetDataListItems {
            widget_id,
            items: items.into_iter().collect(),
        })
    }

    /// Posts a row-major collection replacement for a data grid.
    pub fn set_data_grid_rows(
        &self,
        widget_id: WidgetId,
        rows: impl IntoIterator<Item = Vec<String>>,
    ) -> Result<(), TaskSendError> {
        self.post(TaskCommand::SetDataGridRows {
            widget_id,
            rows: rows.into_iter().collect(),
        })
    }

    /// Posts [`TaskCommand::SetValue`].
    pub fn set_value(&self, widget_id: WidgetId, value: i32) -> Result<(), TaskSendError> {
        self.post(TaskCommand::SetValue { widget_id, value })
    }

    /// Posts [`TaskCommand::SetChecked`].
    pub fn set_checked(&self, widget_id: WidgetId, checked: bool) -> Result<(), TaskSendError> {
        self.post(TaskCommand::SetChecked { widget_id, checked })
    }

    /// Posts [`TaskCommand::SetEnabled`].
    pub fn set_enabled(&self, widget_id: WidgetId, enabled: bool) -> Result<(), TaskSendError> {
        self.post(TaskCommand::SetEnabled { widget_id, enabled })
    }

    /// Posts [`TaskCommand::SetVisible`].
    pub fn set_visible(&self, widget_id: WidgetId, visible: bool) -> Result<(), TaskSendError> {
        self.post(TaskCommand::SetVisible { widget_id, visible })
    }

    /// Posts [`TaskCommand::Progress`] for the given task.
    pub fn progress(&self, token: &TaskToken, value: f64) -> Result<(), TaskSendError> {
        self.post(TaskCommand::Progress {
            task: token.id(),
            value,
        })
    }

    /// Posts [`TaskCommand::Finished`] for the given task.
    pub fn finish(&self, token: &TaskToken) -> Result<(), TaskSendError> {
        self.post(TaskCommand::Finished { task: token.id() })
    }

    /// Posts [`TaskCommand::Failed`] for the given task.
    pub fn fail(&self, token: &TaskToken, message: impl Into<String>) -> Result<(), TaskSendError> {
        self.post(TaskCommand::Failed {
            task: token.id(),
            message: message.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proxy(capacity: usize) -> (UiProxy, Receiver<TaskCommand>) {
        UiProxy::new(None, capacity)
    }

    #[test]
    fn task_ids_are_unique_and_monotonic() {
        let (proxy, _receiver) = proxy(4);
        let first = proxy.start_task();
        let second = proxy.start_task();
        let clone = proxy.clone();
        let third = clone.start_task();

        assert_eq!(first.id(), TaskId(1));
        assert_eq!(second.id(), TaskId(2));
        assert_eq!(third.id(), TaskId(3));
        // Clones share the ID counter.
        assert_ne!(first.id(), third.id());
    }

    #[test]
    fn cancellation_flag_is_visible_across_clones() {
        let (proxy, _receiver) = proxy(4);
        let ui_side = proxy.start_task();
        let worker_side = ui_side.clone();

        assert!(!worker_side.is_cancelled());
        ui_side.cancel();
        assert!(worker_side.is_cancelled());
        // Idempotent.
        ui_side.cancel();
        assert!(worker_side.is_cancelled());
    }

    #[test]
    fn posts_fail_closed_after_receiver_drops() {
        let (proxy, receiver) = proxy(4);
        drop(receiver);
        assert_eq!(
            proxy.post(TaskCommand::Finished { task: TaskId(1) }),
            Err(TaskSendError::Closed)
        );
        assert_eq!(
            proxy.finish(&TaskToken {
                id: TaskId(1),
                cancelled: Arc::new(AtomicBool::new(false))
            }),
            Err(TaskSendError::Closed)
        );
    }

    #[test]
    fn queue_bound_rejects_then_recovers() {
        let (proxy, receiver) = proxy(3);
        assert_eq!(proxy.capacity(), 3);

        for _ in 0..3 {
            assert_eq!(proxy.set_value(WidgetId(1), 1), Ok(()));
        }
        assert_eq!(proxy.set_value(WidgetId(1), 1), Err(TaskSendError::Full));

        // Draining one slot lets the next post through again.
        let _ = receiver.try_recv().expect("queued command");
        assert_eq!(proxy.set_value(WidgetId(1), 2), Ok(()));
    }

    #[test]
    fn commands_are_received_in_fifo_order() {
        let (proxy, receiver) = proxy(8);
        let token = proxy.start_task();

        proxy.set_text(WidgetId(1), "first").expect("post");
        proxy.progress(&token, 50.0).expect("post");
        proxy.set_text(WidgetId(1), "second").expect("post");

        assert_eq!(
            receiver.try_recv().expect("cmd"),
            TaskCommand::SetText {
                widget_id: WidgetId(1),
                text: "first".to_owned()
            }
        );
        assert_eq!(
            receiver.try_recv().expect("cmd"),
            TaskCommand::Progress {
                task: token.id(),
                value: 50.0
            }
        );
        assert_eq!(
            receiver.try_recv().expect("cmd"),
            TaskCommand::SetText {
                widget_id: WidgetId(1),
                text: "second".to_owned()
            }
        );
    }

    #[test]
    fn lifecycle_helpers_carry_the_task_id() {
        let (proxy, receiver) = proxy(4);
        let token = proxy.start_task();

        proxy.finish(&token).expect("post");
        proxy.fail(&token, "boom").expect("post");

        assert_eq!(
            receiver.try_recv().expect("cmd"),
            TaskCommand::Finished { task: token.id() }
        );
        assert_eq!(
            receiver.try_recv().expect("cmd"),
            TaskCommand::Failed {
                task: token.id(),
                message: "boom".to_owned()
            }
        );
    }

    #[test]
    fn proxy_and_token_are_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<UiProxy>();
        assert_send_sync::<TaskToken>();
        assert_send_sync::<TaskSendError>();
    }

    #[test]
    fn drain_report_totals_add_up() {
        let report = TaskDrainReport {
            applied: 3,
            rejected: 2,
        };
        assert_eq!(report.total(), 5);
    }
}
