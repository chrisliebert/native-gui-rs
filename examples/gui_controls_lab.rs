//! Native controls lab: a searchable, categorized browser of the portable
//! widget set with a live preview, inspector controls, and an event log.
//!
//! The shared model lives in `examples/common/controls_lab.rs`; the headless
//! counterpart is `examples/mock_controls_lab.rs`.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/controls_lab.rs"]
mod controls_lab;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use controls_lab::{Category, LabState};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{ContainerDirection, Ui, UiEvent, WidgetId, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsControlsLab").expect("create backend");
    let mut ui = Ui::new(backend);
    let mut lab = LabState::new();

    let window = ui
        .create(WidgetKind::Window, Some("Controls Lab"))
        .expect("window should be created");
    ui.set_size(window, 900, 620).expect("size window");

    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root should be vertical");
    ui.attach(window, root).expect("attach root");

    // Filter row.
    let search = ui
        .create(WidgetKind::TextInput, Some(""))
        .expect("search input should be created");
    ui.attach(root, search).expect("attach search");
    ui.set_position(search, 20, 20).expect("position search");
    ui.set_size(search, 860, 28).expect("size search");
    ui.set_tooltip(
        search,
        "Type to filter the catalog (name, category, or description)",
    )
    .expect("tooltip search");

    // Category list: "All" + every category.
    let categories = ui
        .create(WidgetKind::DataList, None)
        .expect("category list should be created");
    ui.attach(root, categories).expect("attach categories");
    let mut category_rows = vec!["All".to_owned()];
    category_rows.extend(
        Category::ALL
            .iter()
            .map(|category| category.label().to_owned()),
    );
    ui.set_data_list_items(categories, &category_rows)
        .expect("category rows should be set");
    ui.set_position(categories, 20, 60)
        .expect("position categories");
    ui.set_size(categories, 200, 180).expect("size categories");

    // Entry list.
    let entries = ui
        .create(WidgetKind::DataList, None)
        .expect("entry list should be created");
    ui.attach(root, entries).expect("attach entries");
    ui.set_position(entries, 240, 60).expect("position entries");
    ui.set_size(entries, 400, 180).expect("size entries");
    refresh_entries(&mut ui, entries, &lab);

    // Preview area.
    let preview_container = ui
        .create(WidgetKind::Container, None)
        .expect("preview container should be created");
    ui.attach(root, preview_container)
        .expect("attach preview container");
    ui.set_position(preview_container, 20, 260)
        .expect("position preview container");
    ui.set_size(preview_container, 620, 200)
        .expect("size preview container");
    let mut preview: Option<WidgetId> = None;

    // Inspector controls.
    let text_input = ui
        .create(WidgetKind::TextInput, Some(lab.text()))
        .expect("text input should be created");
    ui.attach(root, text_input).expect("attach text input");
    ui.set_position(text_input, 660, 60)
        .expect("position text input");
    ui.set_size(text_input, 220, 28).expect("size text input");
    ui.set_tooltip(text_input, "Preview text (Ui::set_text)")
        .expect("tooltip text input");

    let value_slider = ui
        .create(WidgetKind::Slider, None)
        .expect("value slider should be created");
    ui.attach(root, value_slider).expect("attach value slider");
    ui.set_position(value_slider, 660, 100)
        .expect("position value slider");
    ui.set_size(value_slider, 220, 24)
        .expect("size value slider");
    ui.set_range(value_slider, 0, 100)
        .expect("range value slider");
    ui.set_value(value_slider, lab.value())
        .expect("set slider value");
    ui.set_tooltip(value_slider, "Preview value (Ui::set_value)")
        .expect("tooltip value slider");

    let enabled_toggle = ui
        .create(WidgetKind::Checkbox, Some("Enabled"))
        .expect("enabled toggle should be created");
    ui.attach(root, enabled_toggle)
        .expect("attach enabled toggle");
    ui.set_position(enabled_toggle, 660, 140)
        .expect("position enabled toggle");
    ui.set_size(enabled_toggle, 220, 24)
        .expect("size enabled toggle");
    ui.set_checked(enabled_toggle, lab.enabled())
        .expect("set enabled toggle");

    let hidden_toggle = ui
        .create(WidgetKind::Checkbox, Some("Hidden"))
        .expect("hidden toggle should be created");
    ui.attach(root, hidden_toggle)
        .expect("attach hidden toggle");
    ui.set_position(hidden_toggle, 660, 170)
        .expect("position hidden toggle");
    ui.set_size(hidden_toggle, 220, 24)
        .expect("size hidden toggle");
    ui.set_checked(hidden_toggle, !lab.visible())
        .expect("set hidden toggle");

    let reset_button = ui
        .create(WidgetKind::Button, Some("Reset preview"))
        .expect("reset button should be created");
    ui.attach(root, reset_button).expect("attach reset button");
    ui.set_position(reset_button, 660, 210)
        .expect("position reset button");
    ui.set_size(reset_button, 220, 32)
        .expect("size reset button");
    ui.set_tooltip(reset_button, "Restore default preview values")
        .expect("tooltip reset button");

    // Status + event log.
    let status = ui
        .create(WidgetKind::Label, Some(&lab.status_line()))
        .expect("status label should be created");
    ui.attach(root, status).expect("attach status");
    ui.set_position(status, 20, 470).expect("position status");
    ui.set_size(status, 860, 20).expect("size status");

    let log_label = ui
        .create(WidgetKind::Label, Some("Events: (none yet)"))
        .expect("log label should be created");
    ui.attach(root, log_label).expect("attach log label");
    ui.set_position(log_label, 20, 500)
        .expect("position log label");
    ui.set_size(log_label, 860, 80).expect("size log label");

    ui.show(window).expect("show window");

    loop {
        let event = match ui.wait_event() {
            Ok(event) => event,
            Err(err) => {
                eprintln!("event loop error: {err}");
                break;
            }
        };

        match event {
            UiEvent::WindowClosed { .. } => break,
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == categories => {
                let category = if index == 0 {
                    None
                } else {
                    Category::ALL.get(index - 1).copied()
                };
                lab.set_category(category);
                refresh_entries(&mut ui, entries, &lab);
                log_event(&mut ui, log_label, &mut lab, &event);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == entries => {
                lab.select_row(index);
                rebuild_preview(&mut ui, preview_container, &mut preview, &lab);
                ui.set_text(status, &lab.status_line())
                    .expect("status update should succeed");
                log_event(&mut ui, log_label, &mut lab, &event);
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == search => {
                lab.set_query(text);
                refresh_entries(&mut ui, entries, &lab);
                log_event(&mut ui, log_label, &mut lab, &event);
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == text_input => {
                lab.set_text(text);
                if let Some(preview) = preview {
                    let _ = ui.set_text(preview, text);
                }
                log_event(&mut ui, log_label, &mut lab, &event);
            }
            UiEvent::ValueChanged { widget_id, value } if widget_id == value_slider => {
                lab.set_value(value);
                if let Some(preview) = preview {
                    let _ = ui.set_value(preview, value);
                }
                log_event(&mut ui, log_label, &mut lab, &event);
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == enabled_toggle => {
                lab.set_enabled(checked);
                ui.set_checked(enabled_toggle, checked)
                    .expect("toggle update should succeed");
                if let Some(preview) = preview {
                    let _ = ui.set_enabled(preview, checked);
                }
                log_event(&mut ui, log_label, &mut lab, &event);
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == hidden_toggle => {
                lab.set_visible(!checked);
                if let Some(preview) = preview {
                    if checked {
                        let _ = ui.hide(preview);
                    } else {
                        let _ = ui.show(preview);
                    }
                }
                log_event(&mut ui, log_label, &mut lab, &event);
            }
            UiEvent::Clicked { widget_id } if widget_id == reset_button => {
                lab.reset();
                ui.set_text(text_input, lab.text())
                    .expect("text reset should succeed");
                ui.set_value(value_slider, lab.value())
                    .expect("slider reset should succeed");
                ui.set_checked(enabled_toggle, lab.enabled())
                    .expect("enabled reset should succeed");
                ui.set_checked(hidden_toggle, !lab.visible())
                    .expect("hidden reset should succeed");
                rebuild_preview(&mut ui, preview_container, &mut preview, &lab);
                log_event(&mut ui, log_label, &mut lab, &event);
            }
            other => {
                log_event(&mut ui, log_label, &mut lab, &other);
            }
        }
    }
}

/// Rebuilds the entry rows from the lab's current filter.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn refresh_entries(
    ui: &mut Ui<platform_backend::NativeBackend>,
    entries: WidgetId,
    lab: &LabState,
) {
    let rows = lab.visible_rows();
    if let Err(err) = ui.set_data_list_items(entries, &rows) {
        eprintln!("entry refresh failed: {err}");
    }
}

/// Recreates the preview widget for the selected catalog entry.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn rebuild_preview(
    ui: &mut Ui<platform_backend::NativeBackend>,
    preview_container: WidgetId,
    preview: &mut Option<WidgetId>,
    lab: &LabState,
) {
    if let Some(current) = preview.take() {
        let _ = ui.remove(current);
    }

    let Some(entry) = lab.selected_entry() else {
        return;
    };

    let created = ui.create(entry.kind, Some(lab.text()));
    let widget = match created {
        Ok(widget) => widget,
        Err(err) => {
            eprintln!("{} is not creatable on this backend: {err}", entry.name);
            return;
        }
    };

    ui.attach(preview_container, widget)
        .expect("preview should attach");
    ui.set_position(widget, 10, 10).expect("position preview");
    ui.set_size(widget, 320, 140).expect("size preview");
    let _ = ui.set_value(widget, lab.value());
    let _ = ui.set_checked(widget, lab.checked());
    let _ = ui.set_enabled(widget, lab.enabled());
    if !lab.visible() {
        let _ = ui.hide(widget);
    }
    *preview = Some(widget);
}

/// Appends an event to the lab log and refreshes the log label.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn log_event(
    ui: &mut Ui<platform_backend::NativeBackend>,
    log_label: WidgetId,
    lab: &mut LabState,
    event: &UiEvent,
) {
    if !lab.record_event(event) {
        return;
    }
    let summary = if lab.log().is_empty() {
        "Events: (none yet)".to_owned()
    } else {
        format!("Events: {}", lab.log().join("  |  "))
    };
    if let Err(err) = ui.set_text(log_label, &summary) {
        eprintln!("log update failed: {err}");
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend or Windows with --features windows-backend");
}
