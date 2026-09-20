//! Bounded, pure event-log model for the showcase shell.
//!
//! The log is the visible proof that event families reach one composed
//! application: every dispatched [`UiEvent`] is formatted into a short line,
//! the newest [`LOG_CAPACITY`] entries are kept, and logging can be paused
//! (the toolbar's "Follow events" tool) so interactive noise stops
//! displacing earlier entries.

use native_gui_rs::{UiEvent, WidgetId};

/// Newest entries kept by [`EventLog`].
pub const LOG_CAPACITY: usize = 200;
/// Rows handed to the log list widget (keeps the list cheap to refresh).
pub const LOG_ROWS: usize = 40;
/// Longest text snippet kept from a text-carrying payload.
const TEXT_SNIPPET: usize = 28;

/// Rolling window of formatted events.
#[derive(Debug, Default, Clone)]
pub struct EventLog {
    entries: Vec<String>,
    total: u64,
    paused: bool,
}

impl EventLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Records one event unless the log is paused; returns the new line.
    pub fn record(&mut self, event: &UiEvent) -> Option<String> {
        if self.paused {
            return None;
        }
        Some(self.record_line(describe(event)))
    }

    /// Records a free-form line (used by demo buttons and the walkthrough).
    pub fn record_line(&mut self, line: String) -> String {
        self.total += 1;
        self.entries.push(line.clone());
        while self.entries.len() > LOG_CAPACITY {
            self.entries.remove(0);
        }
        line
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.total = 0;
    }

    /// Newest [`LOG_ROWS`] entries (oldest first) for the list widget.
    pub fn rows(&self) -> Vec<String> {
        if self.entries.is_empty() {
            return vec!["(no events yet)".to_owned()];
        }
        let start = self.entries.len().saturating_sub(LOG_ROWS);
        self.entries[start..].to_vec()
    }

    /// One-line summary for the status bar.
    pub fn summary(&self) -> String {
        format!("events: {} ({} kept)", self.total, self.entries.len())
    }
}

fn tag(widget_id: WidgetId) -> String {
    format!("#{}", widget_id.0)
}

fn snippet(text: &str) -> String {
    let mut out: String = text.chars().take(TEXT_SNIPPET).collect();
    if text.chars().count() > TEXT_SNIPPET {
        out.push('…');
    }
    out
}

/// Formats one event as a compact single line.
///
/// Field shapes are bound where the contract is stable (clicked/toggled/
/// value/selection/menu/toolbar/picker events); the remaining families keep a
/// stable kind label so the log never hides an event.
pub fn describe(event: &UiEvent) -> String {
    match event {
        UiEvent::Clicked { widget_id } => format!("Clicked {}", tag(*widget_id)),
        UiEvent::Toggled { widget_id, checked } => {
            format!("Toggled {} = {}", tag(*widget_id), checked)
        }
        UiEvent::TextChanged { widget_id, text } => {
            format!("TextChanged {} \"{}\"", tag(*widget_id), snippet(text))
        }
        UiEvent::TextSubmitted { widget_id, .. } => {
            format!("TextSubmitted {}", tag(*widget_id))
        }
        UiEvent::ValueChanged { widget_id, value } => {
            format!("ValueChanged {} = {}", tag(*widget_id), value)
        }
        UiEvent::ProgressChanged { widget_id, value } => {
            format!("ProgressChanged {} = {:.2}", tag(*widget_id), value)
        }
        UiEvent::DateChanged {
            widget_id,
            iso_date,
        } => {
            format!("DateChanged {} = {}", tag(*widget_id), iso_date)
        }
        UiEvent::LinkActivated { url, .. } => format!("LinkActivated {url}"),
        UiEvent::SelectionChanged {
            widget_id,
            selected,
            index,
        } => match (selected, index) {
            (Some(label), _) => format!(
                "SelectionChanged {} = \"{}\"",
                tag(*widget_id),
                snippet(label)
            ),
            (None, Some(index)) => format!("SelectionChanged {} = #{}", tag(*widget_id), index),
            (None, None) => format!("SelectionChanged {} = (cleared)", tag(*widget_id)),
        },
        UiEvent::MultiSelectionChanged { widget_id, .. } => {
            format!("MultiSelectionChanged {}", tag(*widget_id))
        }
        UiEvent::MenuItemSelected { menu_id, item_id } => {
            format!("MenuItemSelected menu={} item={}", menu_id.0, item_id.0)
        }
        UiEvent::MenuItemToggled {
            menu_id,
            item_id,
            checked,
        } => format!(
            "MenuItemToggled menu={} item={} = {checked}",
            menu_id.0, item_id.0
        ),
        UiEvent::DialogResponse { confirmed, .. } => {
            format!("DialogResponse confirmed={confirmed}")
        }
        UiEvent::ColorChanged { widget_id, color } => format!(
            "ColorChanged {} = #{:02x}{:02x}{:02x}",
            tag(*widget_id),
            color.r,
            color.g,
            color.b
        ),
        UiEvent::ColorSelected { widget_id, color } => match color {
            Some(color) => format!(
                "ColorSelected {} = #{:02x}{:02x}{:02x}",
                tag(*widget_id),
                color.r,
                color.g,
                color.b
            ),
            None => "ColorSelected (cancelled)".to_owned(),
        },
        UiEvent::FontChanged {
            widget_id,
            descriptor,
        } => format!(
            "FontChanged {} = {} {:.1}pt",
            tag(*widget_id),
            descriptor.family,
            descriptor.size_pt
        ),
        UiEvent::FontSelected {
            widget_id,
            selection,
        } => match selection {
            Some((font, _effects)) => format!(
                "FontSelected {} = {} {:.1}pt",
                tag(*widget_id),
                font.family,
                font.size_pt
            ),
            None => "FontSelected (cancelled)".to_owned(),
        },
        UiEvent::HelpRequested { widget_id } => format!("HelpRequested {}", tag(*widget_id)),
        UiEvent::ToolActivated { tool_id, .. } => format!("ToolActivated tool={}", tool_id.0),
        UiEvent::ToolToggled {
            tool_id, checked, ..
        } => format!("ToolToggled tool={} = {}", tool_id.0, checked),
        UiEvent::ToolDropdown { tool_id, .. } => format!("ToolDropdown tool={}", tool_id.0),
        UiEvent::ToolHovered { tool_id, .. } => match tool_id {
            Some(tool_id) => format!("ToolHovered tool={}", tool_id.0),
            None => "ToolHovered (left)".to_owned(),
        },
        UiEvent::ToolContext { tool_id, .. } => format!("ToolContext tool={}", tool_id.0),
        UiEvent::GridCellClicked { .. } => "GridCellClicked".to_owned(),
        UiEvent::GridSelectionChanged { .. } => "GridSelectionChanged".to_owned(),
        UiEvent::GridCellEditingStarted { .. } => "GridCellEditingStarted".to_owned(),
        UiEvent::GridCellEditingFinished { .. } => "GridCellEditingFinished".to_owned(),
        UiEvent::Activated { widget_id, .. } => format!("Activated {}", tag(*widget_id)),
        UiEvent::DragStarted { widget_id, .. } => format!("DragStarted {}", tag(*widget_id)),
        UiEvent::Dropped { widget_id, .. } => format!("Dropped {}", tag(*widget_id)),
        UiEvent::FilesDropped { widget_id, .. } => format!("FilesDropped {}", tag(*widget_id)),
        UiEvent::WindowResized { width, height, .. } => {
            format!("WindowResized {width}x{height}")
        }
        UiEvent::CloseRequested { widget_id } => format!("CloseRequested {}", tag(*widget_id)),
        UiEvent::WindowClosed { widget_id } => format!("WindowClosed {}", tag(*widget_id)),
        UiEvent::PointerDown { widget_id, .. } => format!("PointerDown {}", tag(*widget_id)),
        UiEvent::PointerMove { widget_id, .. } => format!("PointerMove {}", tag(*widget_id)),
        UiEvent::PointerUp { widget_id, .. } => format!("PointerUp {}", tag(*widget_id)),
        UiEvent::KeyDown { widget_id, .. } => format!("KeyDown {}", tag(*widget_id)),
        UiEvent::KeyUp { widget_id, .. } => format!("KeyUp {}", tag(*widget_id)),
        UiEvent::Char { widget_id, .. } => format!("Char {}", tag(*widget_id)),
        UiEvent::CompositionChanged { widget_id, .. } => {
            format!("CompositionChanged {}", tag(*widget_id))
        }
        UiEvent::FocusChanged { widget_id, .. } => format!("FocusChanged {}", tag(*widget_id)),
        UiEvent::ThemeChanged { .. } => "ThemeChanged".to_owned(),
        UiEvent::DisplayChanged { .. } => "DisplayChanged".to_owned(),
        UiEvent::TasksPending => "TasksPending".to_owned(),
        UiEvent::Task(_) => "Task event".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_rs::{MenuId, MenuItemId};

    fn clicked(id: u64) -> UiEvent {
        UiEvent::Clicked {
            widget_id: WidgetId(id),
        }
    }

    #[test]
    fn describe_formats_core_event_families() {
        assert_eq!(describe(&clicked(7)), "Clicked #7");
        assert_eq!(
            describe(&UiEvent::Toggled {
                widget_id: WidgetId(2),
                checked: false,
            }),
            "Toggled #2 = false"
        );
        assert_eq!(
            describe(&UiEvent::SelectionChanged {
                widget_id: WidgetId(3),
                selected: Some("Controls".to_owned()),
                index: Some(1),
            }),
            "SelectionChanged #3 = \"Controls\""
        );
        assert_eq!(
            describe(&UiEvent::MenuItemSelected {
                menu_id: MenuId(1),
                item_id: MenuItemId(9),
            }),
            "MenuItemSelected menu=1 item=9"
        );
        assert_eq!(
            describe(&UiEvent::MenuItemToggled {
                menu_id: MenuId(1),
                item_id: MenuItemId(9),
                checked: true,
            }),
            "MenuItemToggled menu=1 item=9 = true"
        );
    }

    #[test]
    fn log_keeps_newest_entries_and_counts_total() {
        let mut log = EventLog::new();
        for n in 0..(LOG_CAPACITY + 5) {
            log.record_line(format!("line {n}"));
        }
        assert_eq!(log.len(), LOG_CAPACITY);
        assert_eq!(log.total(), (LOG_CAPACITY + 5) as u64);
        assert_eq!(log.entries().first().map(String::as_str), Some("line 5"));
        assert_eq!(log.summary(), "events: 205 (200 kept)");
    }

    #[test]
    fn paused_log_records_nothing_but_resumes() {
        let mut log = EventLog::new();
        log.set_paused(true);
        assert_eq!(log.record(&clicked(1)), None);
        assert!(log.is_empty());
        log.set_paused(false);
        assert_eq!(log.record(&clicked(1)).as_deref(), Some("Clicked #1"));
    }

    #[test]
    fn rows_show_placeholder_and_tail() {
        let mut log = EventLog::new();
        assert_eq!(log.rows(), vec!["(no events yet)".to_owned()]);
        for n in 0..(LOG_ROWS + 3) {
            log.record_line(format!("row {n}"));
        }
        let rows = log.rows();
        assert_eq!(rows.len(), LOG_ROWS);
        assert_eq!(rows.first().map(String::as_str), Some("row 3"));
        log.clear();
        assert_eq!(log.total(), 0);
        assert_eq!(log.rows(), vec!["(no events yet)".to_owned()]);
    }
}
