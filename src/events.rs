use crate::WidgetId;
use crate::{MenuId, MenuItemId};

use crate::async_ui::TaskEvent;

#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    Clicked {
        widget_id: WidgetId,
    },
    Toggled {
        widget_id: WidgetId,
        checked: bool,
    },
    TextChanged {
        widget_id: WidgetId,
        text: String,
    },
    SelectionChanged {
        widget_id: WidgetId,
        selected: Option<String>,
        /// Position of the selection within the widget (list/combo/tab),
        /// when the backend can report it. Prefer this over matching by
        /// `selected` text, which is not unique.
        index: Option<usize>,
    },
    /// Multi-select list/tree widgets report their selection set by row index.
    MultiSelectionChanged {
        widget_id: WidgetId,
        indices: Vec<usize>,
    },
    /// A grid cell was clicked (DataGrid).
    GridCellClicked {
        widget_id: WidgetId,
        row: usize,
        col: usize,
    },
    /// A range of cells was selected (DataGrid).
    GridSelectionChanged {
        widget_id: WidgetId,
        /// List of (row, col) tuples representing selected cells
        selected_ranges: Vec<(usize, usize)>,
    },
    /// In-place editing started on a cell.
    GridCellEditingStarted {
        widget_id: WidgetId,
        row: usize,
        col: usize,
    },
    /// In-place editing finished on a cell.
    GridCellEditingFinished {
        widget_id: WidgetId,
        row: usize,
        col: usize,
        new_value: String,
    },
    /// A row (list/tree widgets) or line (DataGrid) was activated via
    /// double-click; `index` is the row/line position when the backend can
    /// report it.
    Activated {
        widget_id: WidgetId,
        index: Option<usize>,
    },
    TextSubmitted {
        widget_id: WidgetId,
        text: String,
    },
    ValueChanged {
        widget_id: WidgetId,
        value: i32,
    },
    DateChanged {
        widget_id: WidgetId,
        iso_date: String,
    },
    LinkActivated {
        widget_id: WidgetId,
        url: String,
    },
    ProgressChanged {
        widget_id: WidgetId,
        value: f64,
    },
    MenuItemSelected {
        menu_id: MenuId,
        item_id: MenuItemId,
    },
    /// A programmatic confirm dialog (`Ui::show_confirm_dialog`) was answered;
    /// `token` matches the value returned when the dialog was shown and
    /// `confirmed` is the Yes/No outcome.
    DialogResponse {
        token: u64,
        confirmed: bool,
    },
    /// A row drag began on a drag-enabled widget carrying the dragged row
    /// indices (usually the current selection).
    DragStarted {
        widget_id: WidgetId,
        indices: Vec<usize>,
    },
    /// Rows were dropped onto `target_index` of the receiving widget; the
    /// app performs the move through its core model and refreshes.
    Dropped {
        widget_id: WidgetId,
        target_index: usize,
        source_indices: Vec<usize>,
    },
    WindowResized {
        widget_id: WidgetId,
        width: i32,
        height: i32,
    },
    WindowClosed {
        widget_id: WidgetId,
    },
    /// Pointer input on a canvas widget.
    PointerDown {
        widget_id: WidgetId,
        x: f32,
        y: f32,
        button: u8,
    },
    PointerMove {
        widget_id: WidgetId,
        x: f32,
        y: f32,
    },
    PointerUp {
        widget_id: WidgetId,
        x: f32,
        y: f32,
        button: u8,
    },
    /// Keyboard input on a canvas widget.
    KeyDown {
        widget_id: WidgetId,
        key: String,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    KeyUp {
        widget_id: WidgetId,
        key: String,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    /// Internal wake marker posted by a backend's event-loop wake hook when
    /// background commands are queued (see `Backend::wake_handle`). `Ui`
    /// consumes it while draining and never returns it to application code.
    TasksPending,
    /// Background-task lifecycle notification posted through a `UiProxy`.
    /// See `TaskEvent` for the per-task payloads.
    Task(TaskEvent),
}
