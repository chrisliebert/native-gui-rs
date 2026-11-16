//! Exhaustive two-phase commit transactional invariance test suite for all `Ui::set_*` accessors (CORE-010 / B-1275).
//!
//! Architectural invariant (formalized after BUG-001, BUG-007, BUG-008):
//! Every public setter in `Ui` must preserve the exact pre-mutation state on `WidgetSpec`
//! (and internal maps) whenever the backend refuses the operation.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use native_gui_core::artprov::IconRole;
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::events::{AccessibleNotification, UiEvent};
use native_gui_core::layout::{AvailableSpace, Size};
use native_gui_core::menus::{MenuId, MenuItemId};
use native_gui_core::pickers::{ColorDialogData, FontDialogData};
use native_gui_core::theme::{Theme, ThemeMode, ThemeOverride};
use native_gui_core::toolbar::{ToolId, ToolbarItem, ToolbarOrientation};
use native_gui_core::ui::TextMeasure;
use native_gui_core::widgets::{
    AlertLevel, CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, CanvasScene, Color,
    ColumnSpec, ContainerDirection, DataGridModel, FileChooserMode, ImageFit, TextRun, TreeItem,
    WidgetId, WidgetKind, WidgetSpec,
};
use native_gui_core::{Backend, Ui};
use native_gui_mock::MockBackend;

#[derive(Debug, Default)]
struct RefusingBackend {
    inner: MockBackend,
    refused: HashSet<String>,
}

impl RefusingBackend {
    fn refuse(&mut self, method: &str) {
        self.refused.insert(method.to_string());
    }

    #[allow(dead_code)]
    fn allow(&mut self, method: &str) {
        self.refused.remove(method);
    }

    fn check(&self, method: &str) -> GuiResult<()> {
        if self.refused.contains(method) {
            Err(GuiError::Backend(format!("{method} refused by backend")))
        } else {
            Ok(())
        }
    }
}

impl TextMeasure for RefusingBackend {
    fn measure_text(
        &self,
        widget_id: WidgetId,
        known_dimensions: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
    ) -> Option<Size<f32>> {
        self.inner
            .measure_text(widget_id, known_dimensions, available_space)
    }
}

impl Backend for RefusingBackend {
    type NativeHandle = <MockBackend as Backend>::NativeHandle;

    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        self.check("create_widget")?;
        self.inner.create_widget(spec)
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        self.check("add_child")?;
        self.inner.add_child(parent, child)
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.check("show")?;
        self.inner.show(widget_id)
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.check("hide")?;
        self.inner.hide(widget_id)
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.check("remove")?;
        self.inner.remove(widget_id)
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        self.check("create_menu")?;
        self.inner.create_menu(menu_id)
    }

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        slot_id: MenuItemId,
        text: &str,
    ) -> GuiResult<()> {
        self.check("add_submenu")?;
        self.inner.add_submenu(parent_id, submenu_id, slot_id, text)
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        self.check("create_menu_item")?;
        self.inner
            .create_menu_item(menu_id, item_id, text, shortcut)
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        self.check("attach_menu_to_window")?;
        self.inner.attach_menu_to_window(window_id, menu_id)
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        self.check("attach_context_menu")?;
        self.inner.attach_context_menu(widget_id, menu_id)
    }

    fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        self.inner.natural_size(widget_id)
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.inner.poll_event()
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        self.inner.wait_event()
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        self.inner.data_dir()
    }

    fn post_accessible_notification(
        &mut self,
        widget_id: WidgetId,
        notification: AccessibleNotification,
    ) -> GuiResult<()> {
        self.check("post_accessible_notification")?;
        self.inner
            .post_accessible_notification(widget_id, notification)
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        self.check("set_text")?;
        self.inner.set_text(widget_id, text)
    }

    fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        self.check("set_placeholder_text")?;
        self.inner.set_placeholder_text(widget_id, text)
    }

    fn set_text_selection(
        &mut self,
        widget_id: WidgetId,
        start: usize,
        end: usize,
    ) -> GuiResult<()> {
        self.check("set_text_selection")?;
        self.inner.set_text_selection(widget_id, start, end)
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        self.check("set_checked")?;
        self.inner.set_checked(widget_id, checked)
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        self.check("set_value")?;
        self.inner.set_value(widget_id, value)
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        self.check("set_range")?;
        self.inner.set_range(widget_id, min, max)
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        self.check("set_step")?;
        self.inner.set_step(widget_id, step)
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        self.check("set_selected_index")?;
        self.inner.set_selected_index(widget_id, index)
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        self.check("set_tab_items")?;
        self.inner.set_tab_items(widget_id, items)
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        self.check("set_selected_indices")?;
        self.inner.set_selected_indices(widget_id, indices)
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        self.check("set_date_value")?;
        self.inner.set_date_value(widget_id, iso_date)
    }

    fn set_calendar_selected_dates(
        &mut self,
        widget_id: WidgetId,
        dates: &[CalendarDate],
    ) -> GuiResult<()> {
        self.check("set_calendar_selected_dates")?;
        self.inner.set_calendar_selected_dates(widget_id, dates)
    }

    fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        min_date: Option<CalendarDate>,
        max_date: Option<CalendarDate>,
    ) -> GuiResult<()> {
        self.check("set_calendar_bounds")?;
        self.inner
            .set_calendar_bounds(widget_id, min_date, max_date)
    }

    fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        self.check("set_calendar_first_day_of_week")?;
        self.inner
            .set_calendar_first_day_of_week(widget_id, first_day)
    }

    fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: CalendarSelectionMode,
    ) -> GuiResult<()> {
        self.check("set_calendar_selection_mode")?;
        self.inner.set_calendar_selection_mode(widget_id, mode)
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        self.check("set_link_url")?;
        self.inner.set_link_url(widget_id, url)
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        self.check("set_image_source")?;
        self.inner.set_image_source(widget_id, source)
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        self.check("set_image_fit")?;
        self.inner.set_image_fit(widget_id, fit)
    }

    fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        self.check("set_file_chooser_mode")?;
        self.inner.set_file_chooser_mode(widget_id, mode)
    }

    fn set_icon(&mut self, widget_id: WidgetId, icon: Option<IconRole>) -> GuiResult<()> {
        self.check("set_icon")?;
        self.inner.set_icon(widget_id, icon)
    }

    fn set_toolbar_items(&mut self, widget_id: WidgetId, items: &[ToolbarItem]) -> GuiResult<()> {
        self.check("set_toolbar_items")?;
        self.inner.set_toolbar_items(widget_id, items)
    }

    fn set_toolbar_orientation(
        &mut self,
        widget_id: WidgetId,
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        self.check("set_toolbar_orientation")?;
        self.inner.set_toolbar_orientation(widget_id, orientation)
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        self.check("set_container_direction")?;
        self.inner.set_container_direction(widget_id, direction)
    }

    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        self.check("set_container_gap")?;
        self.inner.set_container_gap(widget_id, gap)
    }

    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        self.check("set_container_padding")?;
        self.inner.set_container_padding(widget_id, padding)
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        self.check("set_container_scroll")?;
        self.inner
            .set_container_scroll(widget_id, vertical, horizontal)
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        self.check("set_enabled")?;
        self.inner.set_enabled(widget_id, enabled)
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        self.check("set_focusable")?;
        self.inner.set_focusable(widget_id, focusable)
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        self.check("set_size")?;
        self.inner.set_size(widget_id, width, height)
    }

    fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        self.check("set_min_size")?;
        self.inner.set_min_size(widget_id, width, height)
    }

    fn set_theme(&mut self, theme: &Theme) -> GuiResult<()> {
        self.check("set_theme")?;
        self.inner.set_theme(theme)
    }

    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        self.check("set_theme_override")?;
        self.inner.set_theme_override(widget_id, theme_override)
    }

    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.check("clear_theme_overrides")?;
        self.inner.clear_theme_overrides(widget_id)
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        self.check("set_accessible_name")?;
        self.inner.set_accessible_name(widget_id, name)
    }

    fn set_accessible_description(
        &mut self,
        widget_id: WidgetId,
        description: &str,
    ) -> GuiResult<()> {
        self.check("set_accessible_description")?;
        self.inner
            .set_accessible_description(widget_id, description)
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        self.check("set_position")?;
        self.inner.set_position(widget_id, x, y)
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        self.check("set_background_color")?;
        self.inner.set_background_color(widget_id, color)
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        self.check("set_alert_level")?;
        self.inner.set_alert_level(widget_id, level)
    }

    fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        self.check("set_monospace")?;
        self.inner.set_monospace(widget_id, monospace)
    }

    fn set_rich_text_runs(&mut self, widget_id: WidgetId, runs: &[TextRun]) -> GuiResult<()> {
        self.check("set_rich_text_runs")?;
        self.inner.set_rich_text_runs(widget_id, runs)
    }

    fn set_color_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &ColorDialogData,
    ) -> GuiResult<()> {
        self.check("set_color_dialog_data")?;
        self.inner.set_color_dialog_data(widget_id, data)
    }

    fn set_font_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &FontDialogData,
    ) -> GuiResult<()> {
        self.check("set_font_dialog_data")?;
        self.inner.set_font_dialog_data(widget_id, data)
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        self.check("set_row_drag")?;
        self.inner.set_row_drag(widget_id, source, target)
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        self.check("set_data_list_items")?;
        self.inner.set_data_list_items(widget_id, items)
    }

    fn apply_row_delta(
        &mut self,
        widget_id: WidgetId,
        ops: &[native_gui_core::widgets::RowOp],
    ) -> GuiResult<()> {
        self.check("apply_row_delta")?;
        self.inner.apply_row_delta(widget_id, ops)
    }

    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        self.check("set_data_grid_rows")?;
        self.inner.set_data_grid_rows(widget_id, rows)
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn DataGridModel>,
    ) -> GuiResult<()> {
        self.check("set_data_grid_model")?;
        self.inner.set_data_grid_model(widget_id, model)
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()> {
        self.check("set_data_grid_row_height")?;
        self.inner.set_data_grid_row_height(widget_id, row, height)
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        self.check("set_data_grid_col_width")?;
        self.inner.set_data_grid_col_width(widget_id, col, width)
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        rows: usize,
        cols: usize,
    ) -> GuiResult<()> {
        self.check("set_data_grid_frozen_panes")?;
        self.inner.set_data_grid_frozen_panes(widget_id, rows, cols)
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        self.check("set_data_grid_selection")?;
        self.inner.set_data_grid_selection(widget_id, selection)
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.check("draw_demo_cube")?;
        self.inner.draw_demo_cube(widget_id)
    }

    fn set_canvas_scene(&mut self, widget_id: WidgetId, scene: &CanvasScene) -> GuiResult<()> {
        self.check("set_canvas_scene")?;
        self.inner.set_canvas_scene(widget_id, scene)
    }

    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
        self.inner.native_handle(widget_id)
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.check("activate")?;
        self.inner.activate(widget_id)
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        self.check("set_tooltip")?;
        self.inner.set_tooltip(widget_id, text)
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        self.check("show_confirm_dialog")?;
        self.inner.show_confirm_dialog(token, title, message)
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
        self.check("set_tree_items")?;
        self.inner.set_tree_items(widget_id, items)
    }

    fn set_list_columns(&mut self, widget_id: WidgetId, columns: &[ColumnSpec]) -> GuiResult<()> {
        self.check("set_list_columns")?;
        self.inner.set_list_columns(widget_id, columns)
    }

    fn set_list_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        self.check("set_list_rows")?;
        self.inner.set_list_rows(widget_id, rows)
    }
}

// ---------------------------------------------------------------------------
// 1. Text & Placeholder Setters
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_text() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui
        .create(WidgetKind::TextInput, Some("initial text"))
        .unwrap();
    assert_eq!(
        ui.widget(id).unwrap().text,
        Some("initial text".to_string())
    );

    ui.backend_mut().refuse("set_text");
    let res = ui.set_text(id, "mutated text");
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().text,
        Some("initial text".to_string())
    );
}

#[test]
fn test_tx_set_placeholder_text() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::TextInput, None).unwrap();
    ui.set_placeholder_text(id, "initial hint").unwrap();
    assert_eq!(
        ui.widget(id).unwrap().placeholder_text,
        Some("initial hint".to_string())
    );

    ui.backend_mut().refuse("set_placeholder_text");
    let res = ui.set_placeholder_text(id, "mutated hint");
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().placeholder_text,
        Some("initial hint".to_string())
    );
}

#[test]
fn test_tx_set_text_selection() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui
        .create(WidgetKind::TextInput, Some("0123456789"))
        .unwrap();
    ui.set_text_selection(id, 1, 3).unwrap();
    assert_eq!(ui.widget(id).unwrap().text_selection, Some((1, 3)));

    ui.backend_mut().refuse("set_text_selection");
    let res = ui.set_text_selection(id, 4, 8);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().text_selection, Some((1, 3)));
}

// ---------------------------------------------------------------------------
// 2. Choice & Value Setters
// ---------------------------------------------------------------------------

#[test]
#[cfg(feature = "widgets-choice")]
fn test_tx_set_checked() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Checkbox, Some("agree")).unwrap();
    ui.set_checked(id, true).unwrap();
    assert_eq!(ui.widget(id).unwrap().checked, Some(true));

    ui.backend_mut().refuse("set_checked");
    let res = ui.set_checked(id, false);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().checked, Some(true));
}

#[test]
#[cfg(feature = "widgets-range")]
fn test_tx_set_value() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Slider, None).unwrap();
    ui.set_value(id, 42).unwrap();
    assert_eq!(ui.widget(id).unwrap().value, Some(42));

    ui.backend_mut().refuse("set_value");
    let res = ui.set_value(id, 99);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().value, Some(42));
}

#[test]
#[cfg(feature = "widgets-range")]
fn test_tx_set_range() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Slider, None).unwrap();
    ui.set_range(id, 10, 100).unwrap();
    assert_eq!(ui.widget(id).unwrap().range, Some((10, 100)));

    ui.backend_mut().refuse("set_range");
    let res = ui.set_range(id, 0, 50);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().range, Some((10, 100)));
}

#[test]
#[cfg(feature = "widgets-range")]
fn test_tx_set_step() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Slider, None).unwrap();
    ui.set_step(id, 5).unwrap();
    assert_eq!(ui.widget(id).unwrap().step, Some(5));

    ui.backend_mut().refuse("set_step");
    let res = ui.set_step(id, 10);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().step, Some(5));
}

#[test]
#[cfg(feature = "widgets-containers")]
fn test_tx_set_selected_index() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Tabs, None).unwrap();
    ui.set_selected_index(id, 1).unwrap();
    assert_eq!(ui.widget(id).unwrap().selected_index, Some(1));

    ui.backend_mut().refuse("set_selected_index");
    let res = ui.set_selected_index(id, 3);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().selected_index, Some(1));
}

#[test]
#[cfg(feature = "widgets-containers")]
fn test_tx_set_tab_items() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Tabs, None).unwrap();
    let initial_tabs = vec!["Tab 1".to_string(), "Tab 2".to_string()];
    ui.set_tab_items(id, &initial_tabs).unwrap();
    assert_eq!(ui.widget(id).unwrap().tab_items, initial_tabs);

    ui.backend_mut().refuse("set_tab_items");
    let new_tabs = vec!["Mutated Tab".to_string()];
    let res = ui.set_tab_items(id, &new_tabs);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().tab_items, initial_tabs);
}

#[test]
fn test_tx_set_selected_indices() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::DataList, None).unwrap();
    ui.set_selected_indices(id, &[0, 2]).unwrap();
    assert_eq!(ui.widget(id).unwrap().selected_indices, vec![0, 2]);

    ui.backend_mut().refuse("set_selected_indices");
    let res = ui.set_selected_indices(id, &[1, 3, 4]);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().selected_indices, vec![0, 2]);
}

// ---------------------------------------------------------------------------
// 3. Date & Calendar Setters
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_date_value() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::DatePicker, None).unwrap();
    ui.set_date_value(id, "2026-01-15").unwrap();
    assert_eq!(
        ui.widget(id).unwrap().date_value,
        Some("2026-01-15".to_string())
    );

    ui.backend_mut().refuse("set_date_value");
    let res = ui.set_date_value(id, "2026-12-31");
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().date_value,
        Some("2026-01-15".to_string())
    );
}

#[test]
fn test_tx_set_calendar_selected_dates() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Calendar, None).unwrap();
    let initial_dates = vec![CalendarDate::new(2026, 3, 15)];
    ui.set_calendar_selected_dates(id, &initial_dates).unwrap();
    assert_eq!(
        ui.widget(id).unwrap().calendar_selected_dates,
        initial_dates
    );

    ui.backend_mut().refuse("set_calendar_selected_dates");
    let res = ui.set_calendar_selected_dates(id, &[CalendarDate::new(2026, 4, 1)]);
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().calendar_selected_dates,
        initial_dates
    );
}

#[test]
fn test_tx_set_calendar_bounds() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Calendar, None).unwrap();
    let min1 = Some(CalendarDate::new(2026, 1, 1));
    let max1 = Some(CalendarDate::new(2026, 6, 30));
    ui.set_calendar_bounds(id, min1, max1).unwrap();
    assert_eq!(ui.widget(id).unwrap().calendar_min_date, min1);
    assert_eq!(ui.widget(id).unwrap().calendar_max_date, max1);

    ui.backend_mut().refuse("set_calendar_bounds");
    let res = ui.set_calendar_bounds(
        id,
        Some(CalendarDate::new(2026, 2, 1)),
        Some(CalendarDate::new(2026, 5, 1)),
    );
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().calendar_min_date, min1);
    assert_eq!(ui.widget(id).unwrap().calendar_max_date, max1);
}

#[test]
fn test_tx_set_calendar_first_day_of_week() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Calendar, None).unwrap();
    ui.set_calendar_first_day_of_week(id, CalendarFirstDayOfWeek::Monday)
        .unwrap();
    assert_eq!(
        ui.widget(id).unwrap().calendar_first_day_of_week,
        CalendarFirstDayOfWeek::Monday
    );

    ui.backend_mut().refuse("set_calendar_first_day_of_week");
    let res = ui.set_calendar_first_day_of_week(id, CalendarFirstDayOfWeek::Sunday);
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().calendar_first_day_of_week,
        CalendarFirstDayOfWeek::Monday
    );
}

// ---------------------------------------------------------------------------
// 4. Link & Image Setters
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_link_url() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::LinkLabel, Some("Link")).unwrap();
    ui.set_link_url(id, "https://initial.org").unwrap();
    assert_eq!(
        ui.widget(id).unwrap().link_url,
        Some("https://initial.org".to_string())
    );

    ui.backend_mut().refuse("set_link_url");
    let res = ui.set_link_url(id, "https://mutated.org");
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().link_url,
        Some("https://initial.org".to_string())
    );
}

#[test]
fn test_tx_set_image_source() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Image, None).unwrap();
    ui.set_image_source(id, "orig.png").unwrap();
    assert_eq!(
        ui.widget(id).unwrap().image_source,
        Some("orig.png".to_string())
    );

    ui.backend_mut().refuse("set_image_source");
    let res = ui.set_image_source(id, "next.png");
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().image_source,
        Some("orig.png".to_string())
    );
}

#[test]
fn test_tx_set_image_fit() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Image, None).unwrap();
    ui.set_image_fit(id, ImageFit::Contain).unwrap();
    assert_eq!(ui.widget(id).unwrap().image_fit, ImageFit::Contain);

    ui.backend_mut().refuse("set_image_fit");
    let res = ui.set_image_fit(id, ImageFit::Cover);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().image_fit, ImageFit::Contain);
}

// ---------------------------------------------------------------------------
// 5. File Chooser, Icon, & Toolbar Setters
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_file_chooser_mode() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::FileChooserDialog, None).unwrap();
    ui.set_file_chooser_mode(id, FileChooserMode::OpenFile)
        .unwrap();
    assert_eq!(
        ui.widget(id).unwrap().file_chooser_mode,
        FileChooserMode::OpenFile
    );

    ui.backend_mut().refuse("set_file_chooser_mode");
    let res = ui.set_file_chooser_mode(id, FileChooserMode::SaveFile);
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().file_chooser_mode,
        FileChooserMode::OpenFile
    );
}

#[test]
fn test_tx_set_icon() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Button, Some("Btn")).unwrap();
    ui.set_icon(id, Some(IconRole::New)).unwrap();
    assert_eq!(ui.widget(id).unwrap().icon, Some(IconRole::New));

    ui.backend_mut().refuse("set_icon");
    let res = ui.set_icon(id, Some(IconRole::Open));
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().icon, Some(IconRole::New));
}

#[test]
fn test_tx_set_toolbar_items() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Toolbar, None).unwrap();
    let initial_items = vec![ToolbarItem::tool(ToolId(1), "Item 1")];
    ui.set_toolbar_items(id, initial_items.clone()).unwrap();
    assert_eq!(ui.widget(id).unwrap().toolbar_items, initial_items);

    ui.backend_mut().refuse("set_toolbar_items");
    let new_items = vec![ToolbarItem::tool(ToolId(2), "Item 2")];
    let res = ui.set_toolbar_items(id, new_items);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().toolbar_items, initial_items);
}

#[test]
fn test_tx_set_toolbar_orientation() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Toolbar, None).unwrap();
    ui.set_toolbar_orientation(id, ToolbarOrientation::Horizontal)
        .unwrap();
    assert_eq!(
        ui.widget(id).unwrap().toolbar_orientation,
        ToolbarOrientation::Horizontal
    );

    ui.backend_mut().refuse("set_toolbar_orientation");
    let res = ui.set_toolbar_orientation(id, ToolbarOrientation::Vertical);
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().toolbar_orientation,
        ToolbarOrientation::Horizontal
    );
}

// ---------------------------------------------------------------------------
// 6. Container Setters
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_container_direction() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(id, ContainerDirection::Horizontal)
        .unwrap();
    assert_eq!(
        ui.widget(id).unwrap().container_direction,
        Some(ContainerDirection::Horizontal)
    );

    ui.backend_mut().refuse("set_container_direction");
    let res = ui.set_container_direction(id, ContainerDirection::Vertical);
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().container_direction,
        Some(ContainerDirection::Horizontal)
    );
}

#[test]
fn test_tx_set_container_gap() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_gap(id, 12).unwrap();
    assert_eq!(ui.widget(id).unwrap().container_gap, Some(12));

    ui.backend_mut().refuse("set_container_gap");
    let res = ui.set_container_gap(id, 24);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().container_gap, Some(12));
}

#[test]
fn test_tx_set_container_padding() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_padding(id, 8).unwrap();
    assert_eq!(ui.widget(id).unwrap().container_padding, Some(8));

    ui.backend_mut().refuse("set_container_padding");
    let res = ui.set_container_padding(id, 16);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().container_padding, Some(8));
}

#[test]
fn test_tx_set_container_scroll() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_scroll(id, true, false).unwrap();
    let spec = ui.widget(id).unwrap();
    assert!(spec.container_scroll_vertical);
    assert!(!spec.container_scroll_horizontal);

    ui.backend_mut().refuse("set_container_scroll");
    let res = ui.set_container_scroll(id, false, true);
    assert!(res.is_err());
    let spec = ui.widget(id).unwrap();
    assert!(spec.container_scroll_vertical);
    assert!(!spec.container_scroll_horizontal);
}

// ---------------------------------------------------------------------------
// 7. General Widget State: Enabled, Focusable, Size, MinSize
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_enabled() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Button, Some("B")).unwrap();
    ui.set_enabled(id, true).unwrap();
    assert_eq!(ui.widget(id).unwrap().enabled, Some(true));

    ui.backend_mut().refuse("set_enabled");
    let res = ui.set_enabled(id, false);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().enabled, Some(true));
}

#[test]
fn test_tx_set_focusable() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Button, Some("B")).unwrap();
    ui.set_focusable(id, true).unwrap();
    assert_eq!(ui.widget(id).unwrap().focusable, Some(true));

    ui.backend_mut().refuse("set_focusable");
    let res = ui.set_focusable(id, false);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().focusable, Some(true));
}

#[test]
fn test_tx_set_size() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Button, Some("B")).unwrap();
    ui.set_size(id, 100, 40).unwrap();
    assert_eq!(ui.widget(id).unwrap().size, Some((100, 40)));

    ui.backend_mut().refuse("set_size");
    let res = ui.set_size(id, 200, 80);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().size, Some((100, 40)));
}

#[test]
fn test_tx_set_min_size() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_min_size(id, 50, 60).unwrap();
    assert_eq!(ui.min_size(id).unwrap(), (50, 60));

    ui.backend_mut().refuse("set_min_size");
    let res = ui.set_min_size(id, 120, 140);
    assert!(res.is_err());
    assert_eq!(ui.min_size(id).unwrap(), (50, 60));
}

// ---------------------------------------------------------------------------
// 8. Theme & Theme Override Setters
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_theme() {
    let mut ui = Ui::new(RefusingBackend::default());
    let orig_theme = ui.theme().clone();
    let alt_theme = Theme::for_mode(ThemeMode::Dark);

    ui.backend_mut().refuse("set_theme");
    let res = ui.set_theme(alt_theme);
    assert!(res.is_err());
    assert_eq!(ui.theme().mode, orig_theme.mode);
}

#[test]
fn test_tx_set_theme_mode() {
    let mut ui = Ui::new(RefusingBackend::default());
    assert_eq!(ui.theme_mode(), ThemeMode::Light);

    ui.backend_mut().refuse("set_theme");
    let res = ui.set_theme_mode(ThemeMode::Dark);
    assert!(res.is_err());
    assert_eq!(ui.theme_mode(), ThemeMode::Light);
}

#[test]
fn test_tx_set_theme_override() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Button, Some("B")).unwrap();
    let initial_ovr = ThemeOverride::Padding(4);
    ui.set_theme_override(id, initial_ovr).unwrap();
    assert_eq!(ui.theme_overrides(id), &[initial_ovr]);

    ui.backend_mut().refuse("set_theme_override");
    let res = ui.set_theme_override(id, ThemeOverride::Padding(12));
    assert!(res.is_err());
    assert_eq!(ui.theme_overrides(id), &[initial_ovr]);
}

#[test]
fn test_tx_clear_theme_overrides() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Button, Some("B")).unwrap();
    let initial_ovr = ThemeOverride::Padding(4);
    ui.set_theme_override(id, initial_ovr).unwrap();
    assert_eq!(ui.theme_overrides(id), &[initial_ovr]);

    ui.backend_mut().refuse("clear_theme_overrides");
    let res = ui.clear_theme_overrides(id);
    assert!(res.is_err());
    assert_eq!(ui.theme_overrides(id), &[initial_ovr]);
}

// ---------------------------------------------------------------------------
// 9. Accessibility Setters
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_accessible_name() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Button, Some("B")).unwrap();
    ui.set_accessible_name(id, "Initial Name").unwrap();
    assert_eq!(
        ui.widget(id).unwrap().accessibility.name,
        Some("Initial Name".to_string())
    );

    ui.backend_mut().refuse("set_accessible_name");
    let res = ui.set_accessible_name(id, "Mutated Name");
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().accessibility.name,
        Some("Initial Name".to_string())
    );
}

#[test]
fn test_tx_set_accessible_description() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Button, Some("B")).unwrap();
    ui.set_accessible_description(id, "Initial Description")
        .unwrap();
    assert_eq!(
        ui.widget(id).unwrap().accessibility.description,
        Some("Initial Description".to_string())
    );

    ui.backend_mut().refuse("set_accessible_description");
    let res = ui.set_accessible_description(id, "Mutated Description");
    assert!(res.is_err());
    assert_eq!(
        ui.widget(id).unwrap().accessibility.description,
        Some("Initial Description".to_string())
    );
}

// ---------------------------------------------------------------------------
// 10. Additional Widget Property Invariance Tests
// ---------------------------------------------------------------------------

#[test]
fn test_tx_set_position() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Window, Some("W")).unwrap();
    ui.set_position(id, 10, 20).unwrap();
    assert_eq!(ui.widget(id).unwrap().position, Some((10, 20)));

    ui.backend_mut().refuse("set_position");
    let res = ui.set_position(id, 80, 90);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().position, Some((10, 20)));
}

#[test]
fn test_tx_set_background_color() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::Container, None).unwrap();
    let col1 = Color::rgb(255, 0, 0);
    ui.set_background_color(id, col1).unwrap();
    assert_eq!(ui.widget(id).unwrap().background_color, Some(col1));

    ui.backend_mut().refuse("set_background_color");
    let res = ui.set_background_color(id, Color::rgb(0, 255, 0));
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().background_color, Some(col1));
}

#[test]
#[cfg(feature = "widgets-containers")]
fn test_tx_set_alert_level() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::AlertDialog, None).unwrap();
    ui.set_alert_level(id, AlertLevel::Info).unwrap();
    assert_eq!(ui.widget(id).unwrap().alert_level, Some(AlertLevel::Info));

    ui.backend_mut().refuse("set_alert_level");
    let res = ui.set_alert_level(id, AlertLevel::Error);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().alert_level, Some(AlertLevel::Info));
}

#[test]
fn test_tx_set_monospace() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::TextArea, None).unwrap();
    ui.set_monospace(id, true).unwrap();
    assert!(ui.widget(id).unwrap().monospace);

    ui.backend_mut().refuse("set_monospace");
    let res = ui.set_monospace(id, false);
    assert!(res.is_err());
    assert!(ui.widget(id).unwrap().monospace);
}

#[test]
fn test_tx_set_tree_items() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::TreeView, None).unwrap();
    let initial_items = vec![TreeItem::new("Root")];
    ui.set_tree_items(id, &initial_items).unwrap();
    assert_eq!(ui.widget(id).unwrap().tree_items, initial_items);

    ui.backend_mut().refuse("set_tree_items");
    let new_items = vec![TreeItem::new("Mutated")];
    let res = ui.set_tree_items(id, &new_items);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().tree_items, initial_items);
}

#[test]
fn test_tx_set_list_columns_and_rows() {
    let mut ui = Ui::new(RefusingBackend::default());
    let id = ui.create(WidgetKind::ListView, None).unwrap();
    let initial_cols = vec![ColumnSpec::new("Col 1")];
    ui.set_list_columns(id, &initial_cols).unwrap();
    assert_eq!(ui.widget(id).unwrap().list_columns, initial_cols);

    ui.backend_mut().refuse("set_list_columns");
    let new_cols = vec![ColumnSpec::new("Mutated Col")];
    let res = ui.set_list_columns(id, &new_cols);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().list_columns, initial_cols);

    let initial_rows = vec![vec!["Row 1".to_string()]];
    ui.set_list_rows(id, &initial_rows).unwrap();
    assert_eq!(ui.widget(id).unwrap().list_rows, initial_rows);

    ui.backend_mut().refuse("set_list_rows");
    let new_rows = vec![vec!["Mutated Row".to_string()]];
    let res = ui.set_list_rows(id, &new_rows);
    assert!(res.is_err());
    assert_eq!(ui.widget(id).unwrap().list_rows, initial_rows);
}

#[test]
fn test_tx_set_rows_keyed_apply_row_delta_failure_rolls_back_cleanly() {
    let mut ui = Ui::new(RefusingBackend::default());
    let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
    let initial_rows = vec![
        native_gui_core::RowSet::new(1, &["A1", "B1"]),
        native_gui_core::RowSet::new(2, &["A2", "B2"]),
    ];
    ui.set_rows_keyed(grid, &initial_rows)
        .expect("initial rows set");

    let updated_rows = vec![
        native_gui_core::RowSet::new(1, &["A1_modified", "B1"]),
        native_gui_core::RowSet::new(2, &["A2", "B2"]),
    ];

    ui.backend_mut().refuse("apply_row_delta");
    let res = ui.set_rows_keyed(grid, &updated_rows);
    assert!(res.is_err());

    // Spec rows and state must remain untouched
    let spec = ui.widget(grid).unwrap();
    assert_eq!(
        spec.data_grid_rows.as_ref(),
        &vec![
            vec!["A1".to_string(), "B1".to_string()],
            vec!["A2".to_string(), "B2".to_string()],
        ]
    );
}
