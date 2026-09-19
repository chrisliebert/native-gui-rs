//! Page builders for the showcase shell.
//!
//! One builder per [`PageId`](super::PageId): each returns the widget ids the
//! shell needs to drive the page. Pages are absolute-positioned inside the
//! content container, matching the controls-lab layout style, and every page
//! must build headlessly on the Mock backend.

use native_gui_rs::{
    Backend, Color, ColorDialogData, ContainerDirection, FileChooserMode, FontDialogData,
    GuiResult, Ui, WidgetId, WidgetKind,
};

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

/// All page ids, in [`PageId::ALL`] order.
#[derive(Debug, Clone, Copy)]
pub struct PageIds {
    pub overview: OverviewIds,
    pub controls: ControlsIds,
    pub dialogs: DialogsIds,
}

impl PageIds {
    /// The page container for `page`.
    pub fn container(&self, page: PageId) -> WidgetId {
        match page {
            PageId::Overview => self.overview.container,
            PageId::Controls => self.controls.container,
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
    label(
        ui,
        container,
        "native-gui-rs Showcase",
        10,
        10,
        880,
        26,
    )?;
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
