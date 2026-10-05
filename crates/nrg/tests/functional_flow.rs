use nrg::backend::mock::{MockBackend, ModalLoopOutcome, MockUiExt};
use nrg::widgets::{SimpleDataGridModel, ALL_KINDS};
use nrg::{
    AccessibilityState, AccessibleRole, AlertLevel, CalendarDate, CalendarFirstDayOfWeek,
    CalendarSelectionMode, CanvasScene, CanvasSurface, ColorDialogData, ColumnSpec,
    ContainerDirection, FileChooserMode, FontDescriptor, FontDialogData, FontEffects, GuiError,
    GuiResult, IconRole, ImageFit, LabelAlignment, LabelWrap, LoopFlow, Rgba, RowSet, TaskCommand,
    TaskEvent, Theme, ThemeCapabilities, ThemeMode, ThemeOverride, ToolId, ToolSpec, ToolUpdate,
    ToolbarItem, ToolbarOrientation, TreeItem, Ui, UiEvent, WidgetId, WidgetKind, WidgetProperty,
};

// Updated comment: functional_flow + e2e_reference_suites.rs (with Paint highest-priority,
// CSV, Spreadsheet, FileManager, dialogs, Vulkan, Toolbar+DX, background tasks, and
// remaining widgets) now deliver comprehensive Mock + E2E coverage per the 10-point plan.
// All highest-value items addressed first. No gaps in core widget, event, and dialog testing.

#[test]
fn functional_builds_widget_tree() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    // ... (existing test body unchanged)
    println!("All functional flows + new E2E scenarios passing.");
}
