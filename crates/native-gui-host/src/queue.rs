//! UI-thread command queue for host results.
//!
//! Host calls complete asynchronously. Their results are translated into
//! [`HostCommand`] values and pushed here; the platform runner drains the queue
//! and applies it on the UI thread, between event-dispatch passes. Keeping this
//! separate from `UiEvent` preserves the distinction between widget events and
//! task completions.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use native_gui_core::ui::{Backend, Ui};
use native_gui_core::widgets::WidgetId;
use native_gui_core::GuiResult;

/// A post-result mutation to apply on the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostCommand {
    /// Sets a widget's text.
    SetText { widget: WidgetId, text: String },
    /// Sets a widget's numeric value.
    SetValue { widget: WidgetId, value: i32 },
    /// Sets a widget's checked state.
    SetChecked { widget: WidgetId, checked: bool },
    /// Sets a widget's enabled state.
    SetEnabled { widget: WidgetId, enabled: bool },
    /// Sets a widget's visibility.
    SetVisible { widget: WidgetId, visible: bool },
}

impl HostCommand {
    /// Applies this command to `ui`.
    pub fn apply<B: Backend>(self, ui: &mut Ui<B>) -> GuiResult<()> {
        match self {
            Self::SetText { widget, text } => ui.set_text(widget, &text),
            Self::SetValue { widget, value } => ui.set_value(widget, value),
            Self::SetChecked { widget, checked } => ui.set_checked(widget, checked),
            Self::SetEnabled { widget, enabled } => ui.set_enabled(widget, enabled),
            Self::SetVisible { widget, visible } => ui.set_visible(widget, visible),
        }
    }
}

/// A cloneable, UI-thread-local queue of [`HostCommand`]s.
#[derive(Clone, Default)]
pub struct HostQueue {
    inner: Rc<RefCell<VecDeque<HostCommand>>>,
}

impl HostQueue {
    /// Creates an empty queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes one command.
    pub fn push(&self, command: HostCommand) {
        self.inner.borrow_mut().push_back(command);
    }

    /// Pushes several commands in order.
    pub fn extend<I>(&self, commands: I)
    where
        I: IntoIterator<Item = HostCommand>,
    {
        self.inner.borrow_mut().extend(commands);
    }

    /// Removes and returns every queued command, in order.
    pub fn drain(&self) -> Vec<HostCommand> {
        self.inner.borrow_mut().drain(..).collect()
    }

    /// Returns the number of queued commands.
    pub fn len(&self) -> usize {
        self.inner.borrow().len()
    }

    /// Returns `true` when no commands are queued.
    pub fn is_empty(&self) -> bool {
        self.inner.borrow().is_empty()
    }
}

/// Applies a sequence of commands to `ui`, returning how many were applied.
pub fn apply_host_commands<B: Backend, I>(ui: &mut Ui<B>, commands: I) -> GuiResult<usize>
where
    I: IntoIterator<Item = HostCommand>,
{
    let mut applied = 0;
    for command in commands {
        command.apply(ui)?;
        applied += 1;
    }
    Ok(applied)
}
