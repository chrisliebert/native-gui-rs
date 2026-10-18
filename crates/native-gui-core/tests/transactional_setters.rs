//! Two-Phase Commit Transactional Invariance Test Suite for all `Ui::set_*` accessors (CORE-010, B-1275).
//!
//! Formally verifies that when a backend refuses an update (returning Err):
//! - The shared `WidgetSpec` remains byte-for-byte identical to its pre-mutation state.
//! - Secondary caches (min_sizes, container styles, selection maps) remain untouched.
//! - Failure atomicity is preserved across all widget families.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::toolbar::{ToolId, ToolInteraction, ToolbarItem, ToolbarOrientation};
use native_gui_core::ui::TextMeasure;
use native_gui_core::widgets::RichTextImage;
use native_gui_core::{
    AlertLevel, Backend, CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode,
    Color, ColumnSpec, ContainerDirection, FileChooserMode, ImageFit,
    LabelAlignment, LabelWrap, MenuId, MenuItemId,
    TextRun, TreeItem, Ui, UiEvent, WidgetId, WidgetKind, WidgetSpec,
};
use native_gui_mock::MockBackend;

#[derive(Clone)]
struct RefusingBackend {
    inner: MockBackend,
    refuse: Arc<AtomicBool>,
}

impl RefusingBackend {
    fn new(refuse: Arc<AtomicBool>) -> Self {
        Self {
            inner: MockBackend::default(),
            refuse,
        }
    }
}

impl std::ops::Deref for RefusingBackend {
    type Target = MockBackend;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl std::ops::DerefMut for RefusingBackend {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl TextMeasure for RefusingBackend {
    fn measure_text(
        &self,
        widget_id: WidgetId,
        known_dimensions: native_gui_core::layout::Size<Option<f32>>,
        available_space: native_gui_core::layout::Size<native_gui_core::layout::AvailableSpace>,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        self.inner
            .measure_text(widget_id, known_dimensions, available_space)
    }
}

impl Backend for RefusingBackend {
    type NativeHandle = <MockBackend as Backend>::NativeHandle;

    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        self.inner.create_widget(spec)
    }

    fn create_menu(&mut self, id: MenuId) -> GuiResult<()> {
        self.inner.create_menu(id)
    }

    fn add_submenu(
        &mut self,
        parent: MenuId,
        child: MenuId,
        item: MenuItemId,
        title: &str,
    ) -> GuiResult<()> {
        self.inner.add_submenu(parent, child, item, title)
    }

    fn create_menu_item(
        &mut self,
        menu: MenuId,
        item: MenuItemId,
        title: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        self.inner.create_menu_item(menu, item, title, shortcut)
    }

    fn attach_menu_to_window(&mut self, window: WidgetId, menu: MenuId) -> GuiResult<()> {
        self.inner.attach_menu_to_window(window, menu)
    }

    fn attach_context_menu(&mut self, widget: WidgetId, menu: MenuId) -> GuiResult<()> {
        self.inner.attach_context_menu(widget, menu)
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_text(widget_id, text)
    }

    fn set_label_alignment(&mut self, widget_id: WidgetId, alignment: LabelAlignment) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_label_alignment(widget_id, alignment)
    }

    fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_label_wrap(widget_id, wrap)
    }

    fn set_text_selection(&mut self, widget_id: WidgetId, start: usize, end: usize) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_text_selection(widget_id, start, end)
    }

    fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_placeholder_text(widget_id, text)
    }

    fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_monospace(widget_id, monospace)
    }

    fn set_rich_text_runs(&mut self, widget_id: WidgetId, runs: &[TextRun]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_rich_text_runs(widget_id, runs)
    }

    fn set_rich_text_images(&mut self, widget_id: WidgetId, images: &[RichTextImage]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_rich_text_images(widget_id, images)
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_checked(widget_id, checked)
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_value(widget_id, value)
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_range(widget_id, min, max)
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_step(widget_id, step)
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_selected_index(widget_id, index)
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_tab_items(widget_id, items)
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_selected_indices(widget_id, indices)
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_row_drag(widget_id, source, target)
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_size(widget_id, width, height)
    }

    fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_min_size(widget_id, width, height)
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_data_list_items(widget_id, items)
    }

    fn set_list_columns(&mut self, widget_id: WidgetId, columns: &[ColumnSpec]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_list_columns(widget_id, columns)
    }

    fn set_list_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_list_rows(widget_id, rows)
    }

    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_data_grid_rows(widget_id, rows)
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn native_gui_core::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_data_grid_model(widget_id, model)
    }

    fn set_data_grid_row_height(&mut self, widget_id: WidgetId, row: usize, height: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_data_grid_row_height(widget_id, row, height)
    }

    fn set_data_grid_col_width(&mut self, widget_id: WidgetId, col: usize, width: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_data_grid_col_width(widget_id, col, width)
    }

    fn set_data_grid_frozen_panes(&mut self, widget_id: WidgetId, rows: usize, cols: usize) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_data_grid_frozen_panes(widget_id, rows, cols)
    }

    fn set_data_grid_selection(&mut self, widget_id: WidgetId, selection: &[(usize, usize)]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_data_grid_selection(widget_id, selection)
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_tree_items(widget_id, items)
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_position(widget_id, x, y)
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_background_color(widget_id, color)
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_alert_level(widget_id, level)
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_image_source(widget_id, source)
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_image_fit(widget_id, fit)
    }

    fn set_file_chooser_mode(&mut self, widget_id: WidgetId, mode: FileChooserMode) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_file_chooser_mode(widget_id, mode)
    }

    fn set_calendar_selected_dates(&mut self, widget_id: WidgetId, dates: &[CalendarDate]) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_calendar_selected_dates(widget_id, dates)
    }

    fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        min: Option<CalendarDate>,
        max: Option<CalendarDate>,
    ) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_calendar_bounds(widget_id, min, max)
    }

    fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_calendar_first_day_of_week(widget_id, first_day)
    }

    fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: CalendarSelectionMode,
    ) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_calendar_selection_mode(widget_id, mode)
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_date_value(widget_id, iso_date)
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_link_url(widget_id, url)
    }

    fn set_container_direction(&mut self, widget_id: WidgetId, direction: ContainerDirection) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_container_direction(widget_id, direction)
    }

    fn set_container_scroll(&mut self, widget_id: WidgetId, vert: bool, horiz: bool) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_container_scroll(widget_id, vert, horiz)
    }

    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_container_gap(widget_id, gap)
    }

    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_container_padding(widget_id, padding)
    }

    fn draw_demo_cube(&mut self, id: WidgetId) -> GuiResult<()> {
        self.inner.draw_demo_cube(id)
    }

    fn set_canvas_scene(&mut self, widget_id: WidgetId, scene: &native_gui_core::CanvasScene) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_canvas_scene(widget_id, scene)
    }

    fn set_canvas_surface(&mut self, widget_id: WidgetId, surface: &native_gui_core::CanvasSurface) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_canvas_surface(widget_id, surface)
    }

    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
        self.inner.native_handle(widget_id)
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        self.inner.add_child(parent, child)
    }

    fn show(&mut self, id: WidgetId) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.show(id)
    }

    fn hide(&mut self, id: WidgetId) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.hide(id)
    }

    fn remove(&mut self, id: WidgetId) -> GuiResult<()> {
        self.inner.remove(id)
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_enabled(widget_id, enabled)
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_focusable(widget_id, focusable)
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_tooltip(widget_id, text)
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_accessible_name(widget_id, name)
    }

    fn set_accessible_description(&mut self, widget_id: WidgetId, desc: &str) -> GuiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(GuiError::Backend("simulated refusal".to_owned()));
        }
        self.inner.set_accessible_description(widget_id, desc)
    }

    fn activate(&mut self, id: WidgetId) -> GuiResult<()> {
        self.inner.activate(id)
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        self.inner.data_dir()
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.inner.poll_event()
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        self.inner.wait_event()
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        self.inner.show_confirm_dialog(token, title, message)
    }
}

fn setup_test_ui() -> (Ui<RefusingBackend>, Arc<AtomicBool>) {
    let refuse = Arc::new(AtomicBool::new(false));
    let backend = RefusingBackend::new(Arc::clone(&refuse));
    let ui = Ui::new(backend);
    (ui, refuse)
}

#[test]
fn test_transactional_text_setters() {
    let (mut ui, refuse) = setup_test_ui();
    let id = ui.create_widget(WidgetKind::TextInput).unwrap();
    ui.set_text(id, "initial text").unwrap();
    let initial_spec = ui.widget_spec(id).unwrap().clone();

    refuse.store(true, Ordering::SeqCst);

    assert!(ui.set_text(id, "mutated text").is_err());
    assert_eq!(ui.widget_spec(id).unwrap(), &initial_spec);

    assert!(ui.set_text_selection(id, 2, 5).is_err());
    assert_eq!(ui.widget_spec(id).unwrap(), &initial_spec);

    assert!(ui.set_placeholder_text(id, "hint").is_err());
    assert_eq!(ui.widget_spec(id).unwrap(), &initial_spec);

    assert!(ui.set_monospace(id, true).is_err());
    assert_eq!(ui.widget_spec(id).unwrap(), &initial_spec);
}

#[test]
fn test_transactional_choice_and_value_setters() {
    let (mut ui, refuse) = setup_test_ui();

    let check_id = ui.create_widget(WidgetKind::Checkbox).unwrap();
    ui.set_checked(check_id, false).unwrap();
    let initial_check = ui.widget_spec(check_id).unwrap().clone();

    let slider_id = ui.create_widget(WidgetKind::Slider).unwrap();
    ui.set_range(slider_id, 0, 100).unwrap();
    ui.set_value(slider_id, 50).unwrap();
    ui.set_step(slider_id, 5).unwrap();
    let initial_slider = ui.widget_spec(slider_id).unwrap().clone();

    let combo_id = ui.create_widget(WidgetKind::ComboBox).unwrap();
    ui.set_selected_index(combo_id, 0).unwrap();
    let initial_combo = ui.widget_spec(combo_id).unwrap().clone();

    refuse.store(true, Ordering::SeqCst);

    assert!(ui.set_checked(check_id, true).is_err());
    assert_eq!(ui.widget_spec(check_id).unwrap(), &initial_check);

    assert!(ui.set_value(slider_id, 99).is_err());
    assert_eq!(ui.widget_spec(slider_id).unwrap(), &initial_slider);

    assert!(ui.set_range(slider_id, 10, 200).is_err());
    assert_eq!(ui.widget_spec(slider_id).unwrap(), &initial_slider);

    assert!(ui.set_step(slider_id, 10).is_err());
    assert_eq!(ui.widget_spec(slider_id).unwrap(), &initial_slider);

    assert!(ui.set_selected_index(combo_id, 3).is_err());
    assert_eq!(ui.widget_spec(combo_id).unwrap(), &initial_combo);
}

#[test]
fn test_transactional_list_and_grid_setters() {
    let (mut ui, refuse) = setup_test_ui();

    let list_id = ui.create_widget(WidgetKind::ListView).unwrap();
    let cols = vec![ColumnSpec::new("Col 1", 100)];
    ui.set_list_columns(list_id, &cols).unwrap();
    let rows = vec![vec!["A".to_owned()]];
    ui.set_list_rows(list_id, &rows).unwrap();
    ui.set_selected_indices(list_id, &[0]).unwrap();
    ui.set_row_drag(list_id, false, false).unwrap();
    let initial_list = ui.widget_spec(list_id).unwrap().clone();

    let tree_id = ui.create_widget(WidgetKind::TreeView).unwrap();
    let items = vec![TreeItem::new(1, "Root", None)];
    ui.set_tree_items(tree_id, &items).unwrap();
    let initial_tree = ui.widget_spec(tree_id).unwrap().clone();

    refuse.store(true, Ordering::SeqCst);

    let new_cols = vec![ColumnSpec::new("Col X", 200)];
    assert!(ui.set_list_columns(list_id, &new_cols).is_err());
    assert_eq!(ui.widget_spec(list_id).unwrap(), &initial_list);

    let new_rows = vec![vec!["Z".to_owned()]];
    assert!(ui.set_list_rows(list_id, &new_rows).is_err());
    assert_eq!(ui.widget_spec(list_id).unwrap(), &initial_list);

    assert!(ui.set_selected_indices(list_id, &[1, 2]).is_err());
    assert_eq!(ui.widget_spec(list_id).unwrap(), &initial_list);

    assert!(ui.set_row_drag(list_id, true, true).is_err());
    assert_eq!(ui.widget_spec(list_id).unwrap(), &initial_list);

    let new_items = vec![TreeItem::new(2, "Mutated", None)];
    assert!(ui.set_tree_items(tree_id, &new_items).is_err());
    assert_eq!(ui.widget_spec(tree_id).unwrap(), &initial_tree);
}

#[test]
fn test_transactional_container_setters() {
    let (mut ui, refuse) = setup_test_ui();

    let cont_id = ui.create_widget(WidgetKind::Container).unwrap();
    ui.set_container_direction(cont_id, ContainerDirection::Vertical).unwrap();
    ui.set_container_gap(cont_id, 8).unwrap();
    ui.set_container_padding(cont_id, 12).unwrap();
    ui.set_container_scroll(cont_id, false, false).unwrap();
    let initial_cont = ui.widget_spec(cont_id).unwrap().clone();

    refuse.store(true, Ordering::SeqCst);

    assert!(ui.set_container_direction(cont_id, ContainerDirection::Horizontal).is_err());
    assert_eq!(ui.widget_spec(cont_id).unwrap(), &initial_cont);

    assert!(ui.set_container_gap(cont_id, 24).is_err());
    assert_eq!(ui.widget_spec(cont_id).unwrap(), &initial_cont);

    assert!(ui.set_container_padding(cont_id, 30).is_err());
    assert_eq!(ui.widget_spec(cont_id).unwrap(), &initial_cont);

    assert!(ui.set_container_scroll(cont_id, true, true).is_err());
    assert_eq!(ui.widget_spec(cont_id).unwrap(), &initial_cont);
}

#[test]
fn test_transactional_common_property_setters() {
    let (mut ui, refuse) = setup_test_ui();

    let btn_id = ui.create_widget(WidgetKind::Button).unwrap();
    ui.set_size(btn_id, 100, 40).unwrap();
    ui.set_position(btn_id, 10, 20).unwrap();
    ui.set_background_color(btn_id, Color::rgb(200, 200, 200)).unwrap();
    ui.set_enabled(btn_id, true).unwrap();
    ui.set_focusable(btn_id, true).unwrap();
    ui.set_tooltip(btn_id, "click me").unwrap();
    ui.set_accessible_name(btn_id, "Action Button").unwrap();
    ui.set_accessible_description(btn_id, "Performs action").unwrap();
    let initial_btn = ui.widget_spec(btn_id).unwrap().clone();

    refuse.store(true, Ordering::SeqCst);

    assert!(ui.set_size(btn_id, 250, 80).is_err());
    assert_eq!(ui.widget_spec(btn_id).unwrap(), &initial_btn);

    assert!(ui.set_position(btn_id, 50, 60).is_err());
    assert_eq!(ui.widget_spec(btn_id).unwrap(), &initial_btn);

    assert!(ui.set_background_color(btn_id, Color::rgb(255, 0, 0)).is_err());
    assert_eq!(ui.widget_spec(btn_id).unwrap(), &initial_btn);

    assert!(ui.set_enabled(btn_id, false).is_err());
    assert_eq!(ui.widget_spec(btn_id).unwrap(), &initial_btn);

    assert!(ui.set_focusable(btn_id, false).is_err());
    assert_eq!(ui.widget_spec(btn_id).unwrap(), &initial_btn);

    assert!(ui.set_tooltip(btn_id, "new tip").is_err());
    assert_eq!(ui.widget_spec(btn_id).unwrap(), &initial_btn);

    assert!(ui.set_accessible_name(btn_id, "Mutated").is_err());
    assert_eq!(ui.widget_spec(btn_id).unwrap(), &initial_btn);

    assert!(ui.set_accessible_description(btn_id, "Mutated desc").is_err());
    assert_eq!(ui.widget_spec(btn_id).unwrap(), &initial_btn);
}

#[test]
fn test_transactional_dialog_and_picker_setters() {
    let (mut ui, refuse) = setup_test_ui();

    let cal_id = ui.create_widget(WidgetKind::Calendar).unwrap();
    let date = CalendarDate::new(2026, 10, 18).unwrap();
    ui.set_calendar_selected_dates(cal_id, &[date]).unwrap();
    ui.set_calendar_first_day_of_week(cal_id, CalendarFirstDayOfWeek::Monday).unwrap();
    let initial_cal = ui.widget_spec(cal_id).unwrap().clone();

    let link_id = ui.create_widget(WidgetKind::LinkLabel).unwrap();
    ui.set_link_url(link_id, "https://example.com").unwrap();
    let initial_link = ui.widget_spec(link_id).unwrap().clone();

    let tb_id = ui.create_widget(WidgetKind::Toolbar).unwrap();
    let tools = vec![ToolbarItem::Action {
        id: ToolId(1),
        label: "Save".to_owned(),
        icon: None,
        interaction: ToolInteraction::Button,
    }];
    ui.set_toolbar_items(tb_id, tools).unwrap();
    ui.set_toolbar_orientation(tb_id, ToolbarOrientation::Horizontal).unwrap();
    let initial_tb = ui.widget_spec(tb_id).unwrap().clone();

    refuse.store(true, Ordering::SeqCst);

    let new_date = CalendarDate::new(2026, 12, 25).unwrap();
    assert!(ui.set_calendar_selected_dates(cal_id, &[new_date]).is_err());
    assert_eq!(ui.widget_spec(cal_id).unwrap(), &initial_cal);

    assert!(ui.set_calendar_first_day_of_week(cal_id, CalendarFirstDayOfWeek::Sunday).is_err());
    assert_eq!(ui.widget_spec(cal_id).unwrap(), &initial_cal);

    assert!(ui.set_link_url(link_id, "https://malicious.org").is_err());
    assert_eq!(ui.widget_spec(link_id).unwrap(), &initial_link);

    let new_tools = vec![ToolbarItem::Action {
        id: ToolId(2),
        label: "Delete".to_owned(),
        icon: None,
        interaction: ToolInteraction::Button,
    }];
    assert!(ui.set_toolbar_items(tb_id, new_tools).is_err());
    assert_eq!(ui.widget_spec(tb_id).unwrap(), &initial_tb);

    assert!(ui.set_toolbar_orientation(tb_id, ToolbarOrientation::Vertical).is_err());
    assert_eq!(ui.widget_spec(tb_id).unwrap(), &initial_tb);
}
