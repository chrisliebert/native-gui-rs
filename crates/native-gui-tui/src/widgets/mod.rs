//! Per-kind cell-grid renderers.
//!
//! The foundational kinds live in `basic`; the rest of the
//! [`native_gui_core::WidgetKind`] catalog is split into separate family modules
//! so this file stays a thin dispatch table.

pub(crate) mod basic;
pub(crate) use basic::draw_label_with_wrap;
#[cfg(feature = "widgets-canvas")]
mod canvas;
mod choice;
mod containers;
mod data;
#[cfg(feature = "widgets-media")]
mod image;
pub(crate) mod menus;
#[cfg(feature = "widgets-pickers")]
pub(crate) mod pickers;
mod placeholder;
#[cfg(feature = "widgets-range")]
mod range;
#[cfg(feature = "widgets-text")]
mod text;

use native_gui_core::{WidgetKind, WidgetSpec};

use crate::render::{Painter, Rect};

/// Draws `spec` into `rect`.
pub(crate) fn draw(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    match spec.kind {
        WidgetKind::Window => painter.draw_window(spec, rect),
        WidgetKind::Container => basic::draw_container(painter, spec, rect),
        WidgetKind::Label => basic::draw_label(painter, spec, rect),
        WidgetKind::Button => basic::draw_button(painter, spec, rect),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::RadioButton => choice::draw_radio_button(painter, spec, rect),
        #[cfg(feature = "widgets-range")]
        WidgetKind::Slider => range::draw_slider(painter, spec, rect),
        #[cfg(feature = "widgets-range")]
        WidgetKind::SpinBox => range::draw_spin_box(painter, spec, rect),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::Separator => containers::draw_separator(painter, spec, rect),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::GroupBox => containers::draw_group_box(painter, spec, rect),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::Tabs => choice::draw_tabs(painter, spec, rect),
        #[cfg(feature = "widgets-media")]
        WidgetKind::Image => image::draw_image(painter, spec, rect),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::DatePicker => pickers::draw_date_picker(painter, spec, rect),
        #[cfg(feature = "widgets-text")]
        WidgetKind::LinkLabel => text::draw_link_label(painter, spec, rect),
        #[cfg(feature = "widgets-data")]
        WidgetKind::ListView => data::draw_list_view(painter, spec, rect),
        #[cfg(feature = "widgets-data")]
        WidgetKind::TreeView => data::draw_tree_view(painter, spec, rect),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::SplitPane => containers::draw_split_pane(painter, spec, rect),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::FileChooserDialog => pickers::draw_file_chooser(painter, spec, rect),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::AlertDialog => containers::draw_alert_dialog(painter, spec, rect),
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextInput => text::draw_text_input(painter, spec, rect),
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextArea => text::draw_text_area(painter, spec, rect),
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::VulkanCanvas => canvas::draw_vulkan_canvas(painter, spec, rect),
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::MetalCanvas => canvas::draw_metal_canvas(painter, spec, rect),
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::GpuCanvas => canvas::draw_gpu_canvas(painter, spec, rect),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::Checkbox => choice::draw_checkbox(painter, spec, rect),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::ComboBox => choice::draw_combo_box(painter, spec, rect),
        #[cfg(feature = "widgets-range")]
        WidgetKind::ProgressBar => range::draw_progress_bar(painter, spec, rect),
        #[cfg(feature = "widgets-data")]
        WidgetKind::DataList => data::draw_data_list(painter, spec, rect),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::MultiSelect => data::draw_data_list(painter, spec, rect),
        #[cfg(feature = "widgets-data")]
        WidgetKind::DataGrid => data::draw_data_grid(painter, spec, rect),
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::Canvas => canvas::draw_canvas(painter, spec, rect),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::ColorDialog => pickers::draw_color_dialog(painter, spec, rect),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::FontDialog => pickers::draw_font_dialog(painter, spec, rect),
        WidgetKind::Toolbar => containers::draw_toolbar(painter, spec, rect),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::Calendar => containers::draw_calendar(painter, spec, rect),
        #[cfg(feature = "widgets-text")]
        WidgetKind::RichText => text::draw_rich_text(painter, spec, rect),
        _ => basic::draw_placeholder(painter, spec, rect),
    }
}

/// Stable human-readable label for a widget kind.
///
/// The TUI uses these labels in placeholders and tests, so the spelling is
/// part of this lane's output contract.
pub(crate) fn kind_label(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Window => "Window",
        WidgetKind::Container => "Container",
        WidgetKind::Label => "Label",
        WidgetKind::Button => "Button",
        #[cfg(feature = "widgets-choice")]
        WidgetKind::RadioButton => "RadioButton",
        #[cfg(feature = "widgets-range")]
        WidgetKind::Slider => "Slider",
        #[cfg(feature = "widgets-range")]
        WidgetKind::SpinBox => "SpinBox",
        #[cfg(feature = "widgets-containers")]
        WidgetKind::Separator => "Separator",
        #[cfg(feature = "widgets-containers")]
        WidgetKind::GroupBox => "GroupBox",
        #[cfg(feature = "widgets-containers")]
        WidgetKind::Tabs => "Tabs",
        #[cfg(feature = "widgets-media")]
        WidgetKind::Image => "Image",
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::DatePicker => "DatePicker",
        #[cfg(feature = "widgets-text")]
        WidgetKind::LinkLabel => "LinkLabel",
        #[cfg(feature = "widgets-data")]
        WidgetKind::ListView => "ListView",
        #[cfg(feature = "widgets-data")]
        WidgetKind::TreeView => "TreeView",
        #[cfg(feature = "widgets-containers")]
        WidgetKind::SplitPane => "SplitPane",
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::FileChooserDialog => "FileChooserDialog",
        #[cfg(feature = "widgets-containers")]
        WidgetKind::AlertDialog => "AlertDialog",
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextInput => "TextInput",
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextArea => "TextArea",
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::VulkanCanvas => "VulkanCanvas",
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::MetalCanvas => "MetalCanvas",
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::GpuCanvas => "GpuCanvas",
        #[cfg(feature = "widgets-choice")]
        WidgetKind::Checkbox => "Checkbox",
        #[cfg(feature = "widgets-choice")]
        WidgetKind::ComboBox => "ComboBox",
        #[cfg(feature = "widgets-range")]
        WidgetKind::ProgressBar => "ProgressBar",
        #[cfg(feature = "widgets-data")]
        WidgetKind::DataList => "DataList",
        #[cfg(feature = "widgets-choice")]
        WidgetKind::MultiSelect => "MultiSelect",
        #[cfg(feature = "widgets-data")]
        WidgetKind::DataGrid => "DataGrid",
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::Canvas => "Canvas",
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::ColorDialog => "ColorDialog",
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::FontDialog => "FontDialog",
        WidgetKind::Toolbar => "Toolbar",
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::Calendar => "Calendar",
        #[cfg(feature = "widgets-text")]
        WidgetKind::RichText => "RichText",
        _ => "Unknown",
    }
}
