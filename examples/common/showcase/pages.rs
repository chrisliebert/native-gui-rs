//! Page builders for the showcase shell.
//!
//! One builder per [`PageId`](super::PageId): each returns the widget ids the
//! shell needs to drive the page. Pages are absolute-positioned inside the
//! content container, matching the controls-lab layout style, and every page
//! must build headlessly on the Mock backend.

use native_gui_rs::{
    Backend, Color, ColorDialogData, ContainerDirection, FileChooserMode, FontDialogData,
    GuiResult, IconRole, IconSize, ThemeMode, Ui, WidgetId, WidgetKind,
};

use native_gui_rs::artprov::render_stock_icon;

use super::{PageId, ShowcaseState};

/// Rect inside the content container where each page container lives.
pub const PAGE_RECT: (i32, i32, i32, i32) = (10, 10, 908, 500);

/// Overview page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct OverviewIds {
    pub container: WidgetId,
    pub controls_button: WidgetId,
    pub dialogs_button: WidgetId,
    pub ping_button: WidgetId,
}

/// Controls page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct ControlsIds {
    pub container: WidgetId,
    pub counter_button: WidgetId,
    pub checkbox: WidgetId,
    pub radio_a: WidgetId,
    pub radio_b: WidgetId,
    pub combo: WidgetId,
    pub slider: WidgetId,
    pub spin: WidgetId,
    pub date: WidgetId,
    pub link: WidgetId,
    pub summary: WidgetId,
    pub values: WidgetId,
    pub progress: WidgetId,
    pub last_event: WidgetId,
}

/// Dialogs page widget ids.
///
/// `color_dialog` / `font_dialog` are `Option` because the native chooser
/// mappings are still pending (B-095 / B-097): lanes without them get a
/// placeholder label instead of a failed build.
#[derive(Debug, Clone, Copy)]
pub struct DialogsIds {
    pub container: WidgetId,
    pub open_chooser: WidgetId,
    pub folder_chooser: WidgetId,
    pub open_label: WidgetId,
    pub folder_label: WidgetId,
    pub alert: WidgetId,
    pub alert_level: WidgetId,
    pub color_dialog: Option<WidgetId>,
    pub color_label: WidgetId,
    pub font_dialog: Option<WidgetId>,
    pub font_label: WidgetId,
}

/// Data page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct DataIds {
    pub container: WidgetId,
    pub filter: WidgetId,
    pub entries: WidgetId,
    pub copy_button: WidgetId,
    pub paste_button: WidgetId,
    pub grid: WidgetId,
    pub list_view: WidgetId,
    pub tree: WidgetId,
    pub note: WidgetId,
}

/// Layout page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct LayoutIds {
    pub container: WidgetId,
    pub vertical_box: WidgetId,
    pub horizontal_box: WidgetId,
    pub scroll_box: WidgetId,
    pub split: WidgetId,
    pub toggle_button: WidgetId,
    pub split_status: WidgetId,
}

/// Canvas page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct CanvasIds {
    pub container: WidgetId,
    pub canvas: WidgetId,
    pub ink_button: WidgetId,
    pub blue_button: WidgetId,
    pub red_button: WidgetId,
    pub erase_button: WidgetId,
    pub undo_button: WidgetId,
    pub redo_button: WidgetId,
    pub clear_button: WidgetId,
    pub status: WidgetId,
}

/// Async page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct AsyncIds {
    pub container: WidgetId,
    pub jobs_list: WidgetId,
    pub start_button: WidgetId,
    pub cancel_button: WidgetId,
    pub status: WidgetId,
    pub progress: WidgetId,
    pub log_list: WidgetId,
}

/// Input & Focus page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct InputIds {
    pub container: WidgetId,
    pub name: WidgetId,
    pub email: WidgetId,
    pub notes: WidgetId,
    pub disabled: WidgetId,
    pub non_focusable: WidgetId,
    pub focus_label: WidgetId,
    pub key_label: WidgetId,
    pub preedit_label: WidgetId,
}

/// Look & Feel page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct LookIds {
    pub container: WidgetId,
    pub light_button: WidgetId,
    pub dark_button: WidgetId,
    pub note: WidgetId,
    pub swatch: WidgetId,
    pub slate_button: WidgetId,
    pub amber_button: WidgetId,
    pub rose_button: WidgetId,
}

/// A11y & i18n page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct A11yIds {
    pub container: WidgetId,
    pub sample_button: WidgetId,
    pub locales: WidgetId,
    pub samples: [WidgetId; 5],
    pub displays: WidgetId,
}

/// Declarative page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct DeclarativeIds {
    pub container: WidgetId,
    pub value_label: WidgetId,
    pub minus_button: WidgetId,
    pub plus_button: WidgetId,
    pub reset_button: WidgetId,
}

/// GPU page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct GpuIds {
    pub container: WidgetId,
    pub canvas: WidgetId,
    pub draw_button: WidgetId,
    pub handle: WidgetId,
    pub status: WidgetId,
}

/// Evidence page widget ids.
#[derive(Debug, Clone, Copy)]
pub struct EvidenceIds {
    pub container: WidgetId,
}

/// All page ids, in [`PageId::ALL`] order.
#[derive(Debug, Clone, Copy)]
pub struct PageIds {
    pub overview: OverviewIds,
    pub controls: ControlsIds,
    pub data: DataIds,
    pub layout: LayoutIds,
    pub canvas: CanvasIds,
    pub async_page: AsyncIds,
    pub input: InputIds,
    pub look: LookIds,
    pub a11y: A11yIds,
    pub declarative: DeclarativeIds,
    pub gpu: GpuIds,
    pub evidence: EvidenceIds,
    pub dialogs: DialogsIds,
}

impl PageIds {
    /// The page container for `page`.
    pub fn container(&self, page: PageId) -> WidgetId {
        match page {
            PageId::Overview => self.overview.container,
            PageId::Controls => self.controls.container,
            PageId::Data => self.data.container,
            PageId::Layout => self.layout.container,
            PageId::Canvas => self.canvas.container,
            PageId::Async => self.async_page.container,
            PageId::Input => self.input.container,
            PageId::Look => self.look.container,
            PageId::A11y => self.a11y.container,
            PageId::Declarative => self.declarative.container,
            PageId::Gpu => self.gpu.container,
            PageId::Evidence => self.evidence.container,
            PageId::Dialogs => self.dialogs.container,
        }
    }
}

/// Builds every page into `content`.
pub fn build_all<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<PageIds> {
    Ok(PageIds {
        overview: build_overview(ui, content)?,
        controls: build_controls(ui, content, state)?,
        data: build_data(ui, content, state)?,
        layout: build_layout(ui, content, state)?,
        canvas: build_canvas(ui, content, state)?,
        async_page: build_async(ui, content, state)?,
        input: build_input(ui, content, state)?,
        look: build_look(ui, content, state)?,
        a11y: build_a11y(ui, content, state)?,
        declarative: build_declarative(ui, content, state)?,
        gpu: build_gpu(ui, content, state)?,
        evidence: build_evidence(ui, content)?,
        dialogs: build_dialogs(ui, content, state)?,
    })
}

fn page_container<B: Backend>(ui: &mut Ui<B>, content: WidgetId) -> GuiResult<WidgetId> {
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.attach(content, container)?;
    ui.set_position(container, PAGE_RECT.0, PAGE_RECT.1)?;
    ui.set_size(container, PAGE_RECT.2, PAGE_RECT.3)?;
    Ok(container)
}

fn label<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    text: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> GuiResult<WidgetId> {
    let widget = ui.create(WidgetKind::Label, Some(text))?;
    ui.attach(parent, widget)?;
    ui.set_position(widget, x, y)?;
    ui.set_size(widget, width, height)?;
    Ok(widget)
}

fn button<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    text: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> GuiResult<WidgetId> {
    let widget = ui.create(WidgetKind::Button, Some(text))?;
    ui.attach(parent, widget)?;
    ui.set_position(widget, x, y)?;
    ui.set_size(widget, width, height)?;
    Ok(widget)
}

/// Creates a widget whose kind may not exist on every lane (the native
/// colour/font chooser mappings are pending), returning `None` when the
/// backend refuses the kind so the caller can show an honest placeholder.
fn optional_widget(
    ui: &mut Ui<impl Backend>,
    parent: WidgetId,
    kind: WidgetKind,
    text: &str,
    rect: (i32, i32, i32, i32),
) -> GuiResult<Option<WidgetId>> {
    let widget = match ui.create(kind, Some(text)) {
        Ok(widget) => widget,
        Err(_) => return Ok(None),
    };
    ui.attach(parent, widget)?;
    ui.set_position(widget, rect.0, rect.1)?;
    ui.set_size(widget, rect.2, rect.3)?;
    Ok(Some(widget))
}

fn build_overview<B: Backend>(ui: &mut Ui<B>, content: WidgetId) -> GuiResult<OverviewIds> {
    let container = page_container(ui, content)?;
    label(ui, container, "native-gui-rs Showcase", 10, 10, 880, 26)?;
    label(
        ui,
        container,
        "One composed application: every page is built from the shared Ui API and mirrored by the mock_showcase walkthrough.",
        10,
        44,
        880,
        22,
    )?;
    label(
        ui,
        container,
        "Controls page - buttons, choice controls, slider, spin box, combo box, date picker, link label.",
        10,
        84,
        880,
        22,
    )?;
    label(
        ui,
        container,
        "Dialogs page - file chooser (open + folder), alert levels, colour picker, font picker.",
        10,
        110,
        880,
        22,
    )?;
    label(
        ui,
        container,
        "Event log (below) records every UiEvent that reaches the shell, newest last.",
        10,
        136,
        880,
        22,
    )?;
    label(
        ui,
        container,
        "Headless twin: cargo run --example mock_showcase - same tree, no display.",
        10,
        162,
        880,
        22,
    )?;
    let controls_button = button(ui, container, "Open Controls page", 10, 210, 200, 34)?;
    let dialogs_button = button(ui, container, "Open Dialogs page", 220, 210, 200, 34)?;
    let ping_button = button(ui, container, "Log a demo event", 430, 210, 200, 34)?;
    ui.set_accessible_name(ping_button, "Log a demo event")?;
    ui.set_tooltip(ping_button, "Appends a line to the event log")?;
    ui.set_accessible_description(ping_button, "Shows the shell event log in action")?;
    label(
        ui,
        container,
        "This first cut ships Overview, Controls, and Dialogs; the remaining pages land in later waves (docs/showcase-app-design.md).",
        10,
        270,
        880,
        22,
    )?;
    Ok(OverviewIds {
        container,
        controls_button,
        dialogs_button,
        ping_button,
    })
}

fn build_controls<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<ControlsIds> {
    let container = page_container(ui, content)?;

    let counter_button = button(
        ui,
        container,
        &format!("Clicked {} times", state.counter),
        10,
        10,
        220,
        34,
    )?;
    ui.set_tooltip(counter_button, "Increments the counter and logs the event")?;

    let checkbox = ui.create(WidgetKind::Checkbox, Some("Checkbox"))?;
    ui.attach(container, checkbox)?;
    ui.set_position(checkbox, 10, 56)?;
    ui.set_size(checkbox, 220, 24)?;
    ui.set_checked(checkbox, state.checked)?;

    let radio_a = ui.create(WidgetKind::RadioButton, Some("Option A"))?;
    ui.attach(container, radio_a)?;
    ui.set_position(radio_a, 10, 88)?;
    ui.set_size(radio_a, 220, 24)?;

    let radio_b = ui.create(WidgetKind::RadioButton, Some("Option B"))?;
    ui.attach(container, radio_b)?;
    ui.set_position(radio_b, 10, 118)?;
    ui.set_size(radio_b, 220, 24)?;
    ui.set_checked(radio_b, state.radio_b)?;

    let combo = ui.create(WidgetKind::ComboBox, Some("Option A|Option B|Option C"))?;
    ui.attach(container, combo)?;
    ui.set_position(combo, 10, 152)?;
    ui.set_size(combo, 220, 28)?;
    ui.set_selected_index(combo, state.combo_index)?;

    let slider = ui.create(WidgetKind::Slider, Some("Slider"))?;
    ui.attach(container, slider)?;
    ui.set_position(slider, 10, 192)?;
    ui.set_size(slider, 220, 24)?;
    ui.set_range(slider, 0, 100)?;
    ui.set_value(slider, state.slider)?;

    let spin = ui.create(WidgetKind::SpinBox, Some("SpinBox"))?;
    ui.attach(container, spin)?;
    ui.set_position(spin, 10, 224)?;
    ui.set_size(spin, 220, 28)?;
    ui.set_range(spin, 0, 100)?;
    ui.set_step(spin, 5)?;
    ui.set_value(spin, state.spin)?;

    let date = ui.create(WidgetKind::DatePicker, Some("Date"))?;
    ui.attach(container, date)?;
    ui.set_position(date, 10, 260)?;
    ui.set_size(date, 220, 28)?;
    ui.set_date_value(date, &state.date_iso)?;

    let link = ui.create(WidgetKind::LinkLabel, Some("Showcase design doc"))?;
    ui.attach(container, link)?;
    ui.set_position(link, 10, 296)?;
    ui.set_size(link, 220, 22)?;
    ui.set_link_url(link, "https://example.com/showcase")?;

    let separator = ui.create(WidgetKind::Separator, None)?;
    ui.attach(container, separator)?;
    ui.set_position(separator, 10, 330)?;
    ui.set_size(separator, 420, 8)?;

    let summary = label(ui, container, &state.controls_summary(), 460, 10, 430, 22)?;
    let values = label(ui, container, &state.value_summary(), 460, 36, 430, 22)?;
    let progress = ui.create(WidgetKind::ProgressBar, Some("Progress"))?;
    ui.attach(container, progress)?;
    ui.set_position(progress, 460, 68)?;
    ui.set_size(progress, 430, 20)?;
    ui.set_value(progress, state.slider)?;
    let last_event = label(ui, container, "last event: (none)", 460, 100, 430, 22)?;
    label(
        ui,
        container,
        "Slider, spin box and progress bar share one value; every event below reaches the shell log.",
        460,
        140,
        430,
        44,
    )?;

    Ok(ControlsIds {
        container,
        counter_button,
        checkbox,
        radio_a,
        radio_b,
        combo,
        slider,
        spin,
        date,
        link,
        summary,
        values,
        progress,
        last_event,
    })
}

fn build_data<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<DataIds> {
    let container = page_container(ui, content)?;

    let filter = ui.create(WidgetKind::TextInput, Some(&state.data_filter))?;
    ui.attach(container, filter)?;
    ui.set_position(filter, 10, 10)?;
    ui.set_size(filter, 300, 28)?;
    ui.set_tooltip(filter, "Filter rows by name, owner, or status")?;

    let entries = ui.create(WidgetKind::DataList, None)?;
    ui.attach(container, entries)?;
    ui.set_position(entries, 10, 48)?;
    ui.set_size(entries, 300, 200)?;
    ui.set_data_list_items(entries, &state.data_list_rows())?;

    let copy_button = button(ui, container, "Copy rows", 10, 258, 140, 32)?;
    let paste_button = button(ui, container, "Paste rows", 158, 258, 140, 32)?;

    let note = label(ui, container, &state.data_note, 10, 300, 300, 22)?;
    label(
        ui,
        container,
        "The DataList filters live; copy/paste round-trips the rows through the shared clipboard API.",
        10,
        330,
        300,
        44,
    )?;

    let grid = ui.create(WidgetKind::DataGrid, None)?;
    ui.attach(container, grid)?;
    ui.set_position(grid, 330, 10)?;
    ui.set_size(grid, 560, 190)?;
    ui.set_data_grid_rows(grid, &state.data_grid_rows())?;
    ui.set_tooltip(grid, "Double-click a cell to edit; commits are logged")?;

    let list_view = ui.create(WidgetKind::ListView, None)?;
    ui.attach(container, list_view)?;
    ui.set_position(list_view, 330, 210)?;
    ui.set_size(list_view, 270, 190)?;
    ui.set_data_list_items(list_view, &state.data_list_rows())?;

    let tree = ui.create(WidgetKind::TreeView, None)?;
    ui.attach(container, tree)?;
    ui.set_position(tree, 610, 210)?;
    ui.set_size(tree, 280, 190)?;
    ui.set_tree_items(tree, &state.tree_items())?;

    label(
        ui,
        container,
        "DataGrid inline edits increment the counter; ListView shares the row API with DataList; TreeView carries the hierarchy.",
        330,
        410,
        560,
        22,
    )?;

    Ok(DataIds {
        container,
        filter,
        entries,
        copy_button,
        paste_button,
        grid,
        list_view,
        tree,
        note,
    })
}

fn build_layout<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<LayoutIds> {
    let container = page_container(ui, content)?;

    let vertical_box = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(vertical_box, ContainerDirection::Vertical)?;
    ui.attach(container, vertical_box)?;
    ui.set_position(vertical_box, 10, 10)?;
    ui.set_size(vertical_box, 280, 280)?;
    ui.set_background_color(vertical_box, Color::rgb(0xf1, 0xf5, 0xf9))?;
    for (index, text) in ["vertical", "stack", "of labels"].iter().enumerate() {
        let child = label(ui, vertical_box, text, 10, 10 + index as i32 * 30, 240, 22)?;
        let _ = child;
    }

    let horizontal_box = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(horizontal_box, ContainerDirection::Horizontal)?;
    ui.attach(container, horizontal_box)?;
    ui.set_position(horizontal_box, 10, 310)?;
    ui.set_size(horizontal_box, 280, 120)?;
    ui.set_background_color(horizontal_box, Color::rgb(0xf1, 0xf5, 0xf9))?;
    for (index, text) in ["one", "two", "three"].iter().enumerate() {
        let child = label(ui, horizontal_box, text, 10 + index as i32 * 90, 10, 80, 22)?;
        let _ = child;
    }

    let scroll_box = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(scroll_box, ContainerDirection::Vertical)?;
    ui.set_container_scroll(scroll_box, true, false)?;
    ui.attach(container, scroll_box)?;
    ui.set_position(scroll_box, 310, 10)?;
    ui.set_size(scroll_box, 280, 200)?;
    for index in 0..12 {
        let child = label(
            ui,
            scroll_box,
            &format!("scroll row {index}"),
            10,
            10 + index * 28,
            240,
            22,
        )?;
        let _ = child;
    }

    let split = ui.create(WidgetKind::SplitPane, None)?;
    let direction = if state.split_horizontal {
        ContainerDirection::Horizontal
    } else {
        ContainerDirection::Vertical
    };
    ui.set_container_direction(split, direction)?;
    ui.attach(container, split)?;
    ui.set_position(split, 610, 10)?;
    ui.set_size(split, 280, 300)?;
    let left = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(left, ContainerDirection::Vertical)?;
    ui.attach(split, left)?;
    label(ui, left, "left pane", 10, 10, 120, 22)?;
    let right = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(right, ContainerDirection::Vertical)?;
    ui.attach(split, right)?;
    label(ui, right, "right pane", 10, 10, 120, 22)?;

    let toggle_button = button(ui, container, "Toggle split direction", 610, 330, 200, 32)?;
    let split_status = label(
        ui,
        container,
        &format!(
            "split: {}",
            if state.split_horizontal {
                "horizontal"
            } else {
                "vertical"
            }
        ),
        610,
        370,
        280,
        22,
    )?;
    label(
        ui,
        container,
        "Containers carry direction and scroll contracts; the split pane reports its orientation instead of assuming one.",
        310,
        440,
        580,
        22,
    )?;

    Ok(LayoutIds {
        container,
        vertical_box,
        horizontal_box,
        scroll_box,
        split,
        toggle_button,
        split_status,
    })
}

fn build_canvas<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<CanvasIds> {
    let container = page_container(ui, content)?;

    let canvas = ui.create(WidgetKind::Canvas, None)?;
    ui.attach(container, canvas)?;
    ui.set_position(canvas, 10, 10)?;
    ui.set_size(canvas, 420, 240)?;
    ui.set_canvas_surface(canvas, &state.sketch.surface())?;

    let ink_button = button(ui, container, "Ink", 450, 10, 90, 28)?;
    let blue_button = button(ui, container, "Blue", 548, 10, 90, 28)?;
    let red_button = button(ui, container, "Red", 646, 10, 90, 28)?;
    let erase_button = button(ui, container, "Erase", 744, 10, 90, 28)?;
    let undo_button = button(ui, container, "Undo", 450, 50, 90, 28)?;
    let redo_button = button(ui, container, "Redo", 548, 50, 90, 28)?;
    let clear_button = button(ui, container, "Clear", 646, 50, 90, 28)?;

    let status = label(ui, container, &state.canvas_summary(), 450, 90, 440, 22)?;
    label(
        ui,
        container,
        "Drag on the surface to draw; strokes hit the retained surface through PointerDown/Move/Up and the history is bounded.",
        450,
        124,
        440,
        44,
    )?;
    label(
        ui,
        container,
        "Erase paints background white; undo/redo step the retained frames.",
        450,
        176,
        440,
        22,
    )?;

    Ok(CanvasIds {
        container,
        canvas,
        ink_button,
        blue_button,
        red_button,
        erase_button,
        undo_button,
        redo_button,
        clear_button,
        status,
    })
}

fn build_async<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<AsyncIds> {
    let container = page_container(ui, content)?;

    let jobs = super::background_jobs::default_jobs();
    let job_names: Vec<String> = jobs.iter().map(|job| job.name.clone()).collect();
    let jobs_list = ui.create(WidgetKind::DataList, None)?;
    ui.attach(container, jobs_list)?;
    ui.set_position(jobs_list, 10, 10)?;
    ui.set_size(jobs_list, 300, 120)?;
    ui.set_data_list_items(jobs_list, &job_names)?;

    let start_button = button(ui, container, "Start job", 10, 140, 140, 32)?;
    let cancel_button = button(ui, container, "Cancel", 158, 140, 140, 32)?;
    ui.set_enabled(cancel_button, state.jobs.active)?;
    ui.set_enabled(start_button, !state.jobs.active)?;

    let status = label(ui, container, "idle", 10, 182, 400, 22)?;
    let progress = ui.create(WidgetKind::ProgressBar, Some("Job progress"))?;
    ui.attach(container, progress)?;
    ui.set_position(progress, 10, 210)?;
    ui.set_size(progress, 400, 20)?;
    ui.set_value(progress, 0)?;

    let log_list = ui.create(WidgetKind::DataList, None)?;
    ui.attach(container, log_list)?;
    ui.set_position(log_list, 430, 10)?;
    ui.set_size(log_list, 470, 220)?;
    ui.set_data_list_items(log_list, &state.jobs.log)?;

    label(
        ui,
        container,
        "The worker only touches the UiProxy; the UI thread stays responsive and cancels cooperatively.",
        10,
        250,
        880,
        22,
    )?;

    Ok(AsyncIds {
        container,
        jobs_list,
        start_button,
        cancel_button,
        status,
        progress,
        log_list,
    })
}

fn build_input<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<InputIds> {
    let container = page_container(ui, content)?;

    let name = ui.create(WidgetKind::TextInput, Some("name (tab 1)"))?;
    let email = ui.create(WidgetKind::TextInput, Some("email (tab 2)"))?;
    let notes = ui.create(WidgetKind::TextInput, Some("notes (tab 3)"))?;
    let disabled = ui.create(WidgetKind::TextInput, Some("disabled (skipped)"))?;
    let non_focusable = ui.create(WidgetKind::TextInput, Some("non-focusable (skipped)"))?;
    for (index, widget) in [name, email, notes, disabled, non_focusable]
        .into_iter()
        .enumerate()
    {
        ui.attach(container, widget)?;
        ui.set_position(widget, 10, 10 + index as i32 * 38)?;
        ui.set_size(widget, 280, 28)?;
    }
    ui.set_enabled(disabled, false)?;
    ui.set_focusable(non_focusable, false)?;

    let focus_label = label(ui, container, &state.input_focus, 310, 10, 590, 22)?;
    let key_label = label(ui, container, &state.input_key, 310, 40, 590, 22)?;
    let preedit_label = label(ui, container, &state.input_preedit, 310, 70, 590, 22)?;
    label(
        ui,
        container,
        "Tab traversal follows creation order and skips the disabled and non-focusable fields; focus changes and",
        310,
        110,
        590,
        22,
    )?;
    label(
        ui,
        container,
        "the KeyDown -> Char -> KeyUp stream (plus IME composition) are reported live above.",
        310,
        136,
        590,
        22,
    )?;

    Ok(InputIds {
        container,
        name,
        email,
        notes,
        disabled,
        non_focusable,
        focus_label,
        key_label,
        preedit_label,
    })
}

fn build_look<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<LookIds> {
    let container = page_container(ui, content)?;

    let light_button = button(ui, container, "Light theme", 10, 10, 130, 32)?;
    let dark_button = button(ui, container, "Dark theme", 150, 10, 130, 32)?;
    let note = label(ui, container, &state.look_note, 10, 52, 500, 22)?;

    let swatch = label(ui, container, "background colour sample", 10, 92, 300, 48)?;
    let slate_button = button(ui, container, "Slate", 320, 92, 100, 28)?;
    let amber_button = button(ui, container, "Amber", 428, 92, 100, 28)?;
    let rose_button = button(ui, container, "Rose", 536, 92, 100, 28)?;

    // Stock art: the provider renders into an RGBA buffer; the Image widget
    // consumes a BMP written beside the app's scratch space.
    let icon_base = std::env::temp_dir().join("showcase-artprov");
    let mut icons: [Option<WidgetId>; 2] = [None, None];
    if std::fs::create_dir_all(&icon_base).is_ok() {
        for (index, role) in [IconRole::New, IconRole::Open].into_iter().enumerate() {
            let icon = render_stock_icon(role, IconSize::Small, ThemeMode::Light, 1);
            let path = icon_base.join(format!("{}.bmp", role.as_str()));
            if std::fs::write(&path, icon.to_bmp(Color::rgb(0xff, 0xff, 0xff))).is_err() {
                continue;
            }
            if let Ok(image) = ui.create(WidgetKind::Image, None) {
                ui.attach(container, image)?;
                ui.set_position(image, 10 + index as i32 * 80, 170)?;
                ui.set_size(image, 64, 64)?;
                if ui.set_image_source(image, &path.to_string_lossy()).is_ok() {
                    icons[index] = Some(image);
                }
            }
        }
    }

    label(
        ui,
        container,
        if icons.iter().all(Option::is_some) {
            "Stock icons: New and Open rendered by the art provider at the small size (light mode)."
        } else {
            "Stock icons could not be written to the scratch directory on this lane."
        },
        10,
        250,
        700,
        22,
    )?;
    label(
        ui,
        container,
        "Theme mode is applied through Ui::set_theme_mode and the lane's real answer is reported above; background colours are per-widget.",
        10,
        280,
        880,
        22,
    )?;

    Ok(LookIds {
        container,
        light_button,
        dark_button,
        note,
        swatch,
        slate_button,
        amber_button,
        rose_button,
    })
}

fn build_a11y<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<A11yIds> {
    let container = page_container(ui, content)?;

    let sample_button = button(ui, container, "Accessible action", 10, 10, 200, 34)?;
    ui.set_accessible_name(sample_button, "Showcase accessible action")?;
    ui.set_accessible_description(
        sample_button,
        "Demonstrates accessible name and description on a real control",
    )?;

    let locale_rows: Vec<String> = super::i18n::LOCALES
        .iter()
        .map(|(_, label)| (*label).to_owned())
        .collect();
    let locales = ui.create(WidgetKind::DataList, None)?;
    ui.attach(container, locales)?;
    ui.set_position(locales, 10, 60)?;
    ui.set_size(locales, 220, 110)?;
    ui.set_data_list_items(locales, &locale_rows)?;
    ui.set_selected_index(locales, state.locale_index)?;

    let texts = super::i18n::samples(state.locale_index);
    let mut samples = [sample_button; 5];
    for (index, (key, text)) in texts.iter().enumerate() {
        let row = label(
            ui,
            container,
            &format!("{key}: {text}"),
            250,
            10 + index as i32 * 26,
            640,
            22,
        )?;
        samples[index] = row;
    }

    let displays_text = match ui.displays() {
        Ok(displays) => {
            let summary: Vec<String> = displays
                .iter()
                .map(|display| {
                    format!(
                        "{} {}x{} @ {:.2}x{}",
                        display.name,
                        display.bounds.right(),
                        display.bounds.bottom(),
                        display.scale_factor,
                        if display.primary { " (primary)" } else { "" }
                    )
                })
                .collect();
            format!("displays: {}", summary.join(" | "))
        }
        Err(error) => format!("displays: not reported here ({error})"),
    };
    let displays = label(ui, container, &displays_text, 250, 150, 640, 22)?;

    label(
        ui,
        container,
        "The locale list switches the catalog live (plural + number formatting + RTL answer);",
        10,
        190,
        220,
        22,
    )?;
    label(
        ui,
        container,
        "the accessibility samples carry names and descriptions on the real controls.",
        10,
        212,
        220,
        22,
    )?;

    Ok(A11yIds {
        container,
        sample_button,
        locales,
        samples,
        displays,
    })
}

fn build_declarative<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<DeclarativeIds> {
    let container = page_container(ui, content)?;

    let value_label = label(
        ui,
        container,
        &format!("signal value: {}", state.signal.get()),
        10,
        10,
        300,
        30,
    )?;
    let minus_button = button(ui, container, "-", 10, 60, 60, 32)?;
    let plus_button = button(ui, container, "+", 80, 60, 60, 32)?;
    let reset_button = button(ui, container, "Reset", 150, 60, 90, 32)?;
    label(
        ui,
        container,
        "The label reads a shared Signal<i32>; every button mutates the signal and re-reads it.",
        10,
        110,
        880,
        22,
    )?;
    label(
        ui,
        container,
        "The full ui!/Signal declarative tree (reactive bindings and layout root) is the deep example gui_declarative_demo.",
        10,
        136,
        880,
        22,
    )?;

    Ok(DeclarativeIds {
        container,
        value_label,
        minus_button,
        plus_button,
        reset_button,
    })
}

fn build_gpu<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<GpuIds> {
    let container = page_container(ui, content)?;

    let canvas = ui.create(WidgetKind::VulkanCanvas, None)?;
    ui.attach(container, canvas)?;
    ui.set_position(canvas, 10, 10)?;
    ui.set_size(canvas, 420, 240)?;

    let handle_text = match ui.vulkan_canvas_handle(canvas) {
        Ok(native_gui_rs::VulkanCanvasHandle::Win32 { .. }) => {
            "handle: Win32 (HWND + HINSTANCE)".to_owned()
        }
        Ok(native_gui_rs::VulkanCanvasHandle::Wayland { .. }) => {
            "handle: Wayland (wl_surface + display)".to_owned()
        }
        Ok(native_gui_rs::VulkanCanvasHandle::X11 { .. }) => {
            "handle: X11 (Window + Display)".to_owned()
        }
        Ok(native_gui_rs::VulkanCanvasHandle::Mock { .. }) => {
            "handle: Mock (no native surface)".to_owned()
        }
        Err(error) => format!("handle: not reported here ({error})"),
    };
    let handle = label(ui, container, &handle_text, 450, 10, 440, 22)?;
    let draw_button = button(ui, container, "Draw demo cube", 450, 48, 180, 32)?;
    let status = label(ui, container, &state.gpu_note, 450, 92, 440, 22)?;
    label(
        ui,
        container,
        "The animated Vulkan cube is the vulkan-demo feature lane (gui_widget_vulkan_canvas); this page reports the host handle and",
        450,
        124,
        440,
        22,
    )?;
    label(
        ui,
        container,
        "the lane's real answer for Ui::draw_demo_cube instead of assuming GPU support.",
        450,
        150,
        440,
        22,
    )?;

    Ok(GpuIds {
        container,
        canvas,
        draw_button,
        handle,
        status,
    })
}

fn build_evidence<B: Backend>(ui: &mut Ui<B>, content: WidgetId) -> GuiResult<EvidenceIds> {
    let container = page_container(ui, content)?;
    label(
        ui,
        container,
        "Evidence for this application",
        10,
        10,
        880,
        26,
    )?;
    for (index, line) in [
        "mock_showcase — headless walkthrough over this same tree (PASS/FAIL summary; run: cargo run --example mock_showcase).",
        "cargo check --examples (default features) and --features gtk-backend — the compile contract for every lane.",
        "Native smoke: NGRS_SHOWCASE_AUTOCLOSE_MS=2500 NGRS_SHOWCASE_PAGE=<slug> on a display lane.",
        "docs/testing-matrix.md — the canonical app row and focused checks; docs/claim-evidence-ledger.md for claim rows.",
        "Screenshots live in docs/screenshot-gallery.md once the capture lanes run (B-506).",
    ]
    .iter()
    .enumerate()
    {
        let row = label(ui, container, line, 10, 50 + index as i32 * 26, 880, 22)?;
        let _ = row;
    }
    Ok(EvidenceIds { container })
}

fn build_dialogs<B: Backend>(
    ui: &mut Ui<B>,
    content: WidgetId,
    state: &ShowcaseState,
) -> GuiResult<DialogsIds> {
    let container = page_container(ui, content)?;

    let open_chooser = ui.create(WidgetKind::FileChooserDialog, Some("Open file…"))?;
    ui.attach(container, open_chooser)?;
    ui.set_position(open_chooser, 10, 10)?;
    ui.set_size(open_chooser, 220, 34)?;
    ui.set_file_chooser_mode(open_chooser, FileChooserMode::OpenFile)?;
    ui.set_tooltip(open_chooser, "Native open-file dialog on GTK and Win32")?;
    let open_label = label(ui, container, "No file selected", 250, 16, 640, 22)?;

    let folder_chooser = ui.create(WidgetKind::FileChooserDialog, Some("Choose folder…"))?;
    ui.attach(container, folder_chooser)?;
    ui.set_position(folder_chooser, 10, 54)?;
    ui.set_size(folder_chooser, 220, 34)?;
    ui.set_file_chooser_mode(folder_chooser, FileChooserMode::PickFolder)?;
    let folder_label = label(ui, container, "No folder selected", 250, 60, 640, 22)?;

    let alert_level = ui.create(WidgetKind::ComboBox, Some("Info|Warning|Error"))?;
    ui.attach(container, alert_level)?;
    ui.set_position(alert_level, 10, 100)?;
    ui.set_size(alert_level, 110, 28)?;
    ui.set_selected_index(alert_level, state.alert_level)?;
    let alert = ui.create(WidgetKind::AlertDialog, Some("Show alert"))?;
    ui.attach(container, alert)?;
    ui.set_position(alert, 130, 100)?;
    ui.set_size(alert, 200, 34)?;
    ui.set_alert_level(alert, state.alert_level())?;
    ui.set_tooltip(alert, "Severity follows the combo box")?;

    let color_dialog = optional_widget(
        ui,
        container,
        WidgetKind::ColorDialog,
        "Pick colour…",
        (10, 146, 220, 34),
    )?;
    if let Some(color_dialog) = color_dialog {
        ui.set_color_dialog_data(color_dialog, ColorDialogData::new(state.color))?;
    }
    let color_text = if color_dialog.is_some() {
        state.dialogs_color_text()
    } else {
        "colour picker: not available on this backend yet (B-095)".to_owned()
    };
    let color_label = label(ui, container, &color_text, 250, 152, 640, 22)?;
    if color_dialog.is_some() {
        ui.set_background_color(
            color_label,
            Color::rgb(state.color.r, state.color.g, state.color.b),
        )?;
    }

    let font_dialog = optional_widget(
        ui,
        container,
        WidgetKind::FontDialog,
        "Pick font…",
        (10, 190, 220, 34),
    )?;
    if let Some(font_dialog) = font_dialog {
        ui.set_font_dialog_data(font_dialog, FontDialogData::new(state.font.clone()))?;
    }
    let font_text = if font_dialog.is_some() {
        state.dialogs_font_text()
    } else {
        "font picker: not available on this backend yet (B-097)".to_owned()
    };
    let font_label = label(ui, container, &font_text, 250, 196, 640, 22)?;

    label(
        ui,
        container,
        "Native lanes open platform dialogs; the Mock lane injects deterministic SelectionChanged / Color* / Font* events for the walkthrough.",
        10,
        240,
        880,
        22,
    )?;
    label(
        ui,
        container,
        "Colour and font picker native mappings are pending (B-095 / B-097): the shared data and events work everywhere, the native choosers arrive with those rows.",
        10,
        266,
        880,
        44,
    )?;

    Ok(DialogsIds {
        container,
        open_chooser,
        folder_chooser,
        open_label,
        folder_label,
        alert,
        alert_level,
        color_dialog,
        color_label,
        font_dialog,
        font_label,
    })
}
