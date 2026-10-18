//! Cooperative frame runner that applies host commands between event passes.

use std::rc::Rc;

use native_gui_core::events::UiEvent;
use native_gui_core::ui::{Backend, LoopFlow, Ui};
use native_gui_core::GuiResult;

use crate::{apply_host_commands, AppHost, HostCommand, HostContext, HostQueue, HostSpawn};

/// The result of one cooperative frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameOutcome {
    /// Events dispatched from the backend this frame.
    pub dispatched: usize,
    /// Host commands applied this frame.
    pub applied: usize,
    /// Whether the handler requested [`LoopFlow::Exit`].
    pub exited: bool,
}

/// Drives one `Ui` with an [`AppHost`] on a cooperative (non-blocking) cadence.
///
/// Each [`HostRunner::tick`] drains backend events through
/// [`Ui::dispatch_events_with`] — so `pre_dispatch`, layout flushes, async
/// command draining, and registered callbacks all run — then applies any
/// [`HostCommand`]s queued by host futures. The host never runs inside the
/// widget tree mutation and never blocks the UI thread.
///
/// Browser hosts call `tick` from `requestAnimationFrame`; tests call it
/// directly with an inline spawner and a ready host.
pub struct HostRunner<B: Backend, F> {
    ui: Ui<B>,
    context: HostContext,
    queue: HostQueue,
    update_fn: F,
    exited: bool,
}

impl<B: Backend, F> HostRunner<B, F>
where
    F: FnMut(&mut Ui<B>, UiEvent, &HostContext) -> LoopFlow,
{
    /// Creates a runner for hosts whose futures are ready (`LocalHost`,
    /// `MockHost`).
    pub fn new(ui: Ui<B>, host: Rc<dyn AppHost>, update_fn: F) -> Self {
        let queue = HostQueue::new();
        let context = HostContext::inline(host, queue.clone());
        Self {
            ui,
            context,
            queue,
            update_fn,
            exited: false,
        }
    }

    /// Creates a runner with an explicit platform spawner.
    pub fn with_spawner(ui: Ui<B>, host: Rc<dyn AppHost>, spawn: HostSpawn, update_fn: F) -> Self {
        let queue = HostQueue::new();
        let context = HostContext::new(host, queue.clone(), spawn);
        Self {
            ui,
            context,
            queue,
            update_fn,
            exited: false,
        }
    }

    /// Returns the owned UI.
    pub fn ui(&self) -> &Ui<B> {
        &self.ui
    }

    /// Returns the owned UI mutably.
    pub fn ui_mut(&mut self) -> &mut Ui<B> {
        &mut self.ui
    }

    /// Returns the host context handed to the update function.
    pub fn context(&self) -> &HostContext {
        &self.context
    }

    /// Returns the queue host futures write to.
    pub fn queue(&self) -> &HostQueue {
        &self.queue
    }

    /// Returns `true` once the update function requested exit.
    pub fn exited(&self) -> bool {
        self.exited
    }

    /// Runs one event-dispatch + command-application pass.
    ///
    /// Events produced by host commands are delivered on the next tick; that is
    /// deliberate, so a network completion cannot re-enter the dispatch pass
    /// that is currently applying it.
    pub fn tick(&mut self) -> GuiResult<FrameOutcome> {
        let Self {
            ui,
            context,
            queue,
            update_fn,
            exited,
        } = self;

        let mut stop = false;
        let dispatched = ui.dispatch_events_with(|ui, event| {
            if update_fn(ui, event, context) == LoopFlow::Exit {
                stop = true;
                Ok(LoopFlow::Exit)
            } else {
                Ok(LoopFlow::Continue)
            }
        })?;

        let commands: Vec<HostCommand> = queue.drain();
        let applied = apply_host_commands(ui, commands)?;
        if stop {
            *exited = true;
        }

        Ok(FrameOutcome {
            dispatched,
            applied,
            exited: stop,
        })
    }
}
