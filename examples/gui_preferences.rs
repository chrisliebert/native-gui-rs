//! Native preferences dialog: tabbed settings with a collapsible advanced
//! section, defaults/reset, per-field validation, dirty tracking, and
//! versioned persistence under `Ui::app_data_dir()`.
//!
//! The shared model lives in `examples/common/preferences_core.rs`; the
//! headless counterpart is `examples/mock_preferences.rs`.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/preferences_core.rs"]
mod preferences_core;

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
use native_gui_rs::{ContainerDirection, Ui, UiEvent, WidgetId, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use preferences_core::{LogLevel, Preferences, Theme};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::path::Path;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
type LabUi = Ui<platform_backend::NativeBackend>;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsPreferences").expect("create backend");
    let mut ui = Ui::new(backend);
    let mut prefs = Preferences::new();

    let data_dir = ui.app_data_dir().unwrap_or_else(|_| std::env::temp_dir());
    let path = Preferences::default_path(&data_dir);
    if let Err(err) = prefs.load_from(&path) {
        prefs.message = format!("Preferences file could not be read: {err}");
    }

    let window = ui
        .create(WidgetKind::Window, Some("Preferences"))
        .expect("window should be created");
    ui.set_size(window, 640, 520).expect("size window");

    let tabs = ui
        .create(WidgetKind::Tabs, None)
        .expect("tabs should be created");
    ui.attach(window, tabs).expect("attach tabs");
    ui.set_position(tabs, 20, 20).expect("position tabs");
    ui.set_size(tabs, 600, 330).expect("size tabs");

    // --- General page -------------------------------------------------------
    let general = ui
        .create(WidgetKind::Container, None)
        .expect("general page should be created");
    ui.attach(tabs, general).expect("attach general page");

    let restore = ui
        .create(WidgetKind::Checkbox, Some("Restore last session"))
        .expect("restore checkbox should be created");
    ui.attach(general, restore)
        .expect("attach restore checkbox");
    ui.set_position(restore, 20, 20)
        .expect("position restore checkbox");
    ui.set_size(restore, 260, 24)
        .expect("size restore checkbox");

    let updates = ui
        .create(WidgetKind::Checkbox, Some("Check for updates"))
        .expect("updates checkbox should be created");
    ui.attach(general, updates)
        .expect("attach updates checkbox");
    ui.set_position(updates, 20, 50)
        .expect("position updates checkbox");
    ui.set_size(updates, 260, 24)
        .expect("size updates checkbox");

    let theme_label = ui
        .create(WidgetKind::Label, Some("Theme"))
        .expect("theme label should be created");
    ui.attach(general, theme_label).expect("attach theme label");
    ui.set_position(theme_label, 20, 90)
        .expect("position theme label");
    ui.set_size(theme_label, 200, 20).expect("size theme label");

    let theme_list = ui
        .create(WidgetKind::DataList, None)
        .expect("theme list should be created");
    ui.attach(general, theme_list).expect("attach theme list");
    ui.set_position(theme_list, 20, 115)
        .expect("position theme list");
    ui.set_size(theme_list, 220, 90).expect("size theme list");
    let theme_rows: Vec<String> = Theme::ALL
        .iter()
        .map(|theme| theme.label().to_owned())
        .collect();
    ui.set_data_list_items(theme_list, &theme_rows)
        .expect("theme rows should be set");

    // --- Editor page --------------------------------------------------------
    let editor = ui
        .create(WidgetKind::Container, None)
        .expect("editor page should be created");
    ui.attach(tabs, editor).expect("attach editor page");

    let font_label = ui
        .create(WidgetKind::Label, Some("Font size (pt)"))
        .expect("font label should be created");
    ui.attach(editor, font_label).expect("attach font label");
    ui.set_position(font_label, 20, 20)
        .expect("position font label");
    ui.set_size(font_label, 200, 20).expect("size font label");

    let font_spin = ui
        .create(WidgetKind::SpinBox, None)
        .expect("font spin box should be created");
    ui.attach(editor, font_spin).expect("attach font spin box");
    ui.set_position(font_spin, 20, 45)
        .expect("position font spin box");
    ui.set_size(font_spin, 120, 28).expect("size font spin box");
    ui.set_range(font_spin, 8, 32).expect("font range");
    ui.set_step(font_spin, 1).expect("font step");

    let wrap = ui
        .create(WidgetKind::Checkbox, Some("Wrap long lines"))
        .expect("wrap checkbox should be created");
    ui.attach(editor, wrap).expect("attach wrap checkbox");
    ui.set_position(wrap, 20, 90)
        .expect("position wrap checkbox");
    ui.set_size(wrap, 260, 24).expect("size wrap checkbox");

    let recent_label = ui
        .create(WidgetKind::Label, Some("Recent files shown"))
        .expect("recent label should be created");
    ui.attach(editor, recent_label)
        .expect("attach recent label");
    ui.set_position(recent_label, 20, 130)
        .expect("position recent label");
    ui.set_size(recent_label, 200, 20)
        .expect("size recent label");

    let recent_spin = ui
        .create(WidgetKind::SpinBox, None)
        .expect("recent spin box should be created");
    ui.attach(editor, recent_spin)
        .expect("attach recent spin box");
    ui.set_position(recent_spin, 20, 155)
        .expect("position recent spin box");
    ui.set_size(recent_spin, 120, 28)
        .expect("size recent spin box");
    ui.set_range(recent_spin, 0, 20).expect("recent range");
    ui.set_step(recent_spin, 1).expect("recent step");

    // --- Advanced page (collapsible section) --------------------------------
    let advanced = ui
        .create(WidgetKind::Container, None)
        .expect("advanced page should be created");
    ui.attach(tabs, advanced).expect("attach advanced page");

    let expand = ui
        .create(WidgetKind::Checkbox, Some("Show advanced settings"))
        .expect("expand checkbox should be created");
    ui.attach(advanced, expand).expect("attach expand checkbox");
    ui.set_position(expand, 20, 20)
        .expect("position expand checkbox");
    ui.set_size(expand, 300, 24).expect("size expand checkbox");

    let advanced_box = ui
        .create(WidgetKind::Container, None)
        .expect("advanced box should be created");
    ui.attach(advanced, advanced_box)
        .expect("attach advanced box");
    ui.set_container_direction(advanced_box, ContainerDirection::Vertical)
        .expect("advanced box should be vertical");
    ui.set_position(advanced_box, 20, 55)
        .expect("position advanced box");
    ui.set_size(advanced_box, 480, 200)
        .expect("size advanced box");

    let logging = ui
        .create(WidgetKind::Checkbox, Some("Enable advanced logging"))
        .expect("logging checkbox should be created");
    ui.attach(advanced_box, logging)
        .expect("attach logging checkbox");
    ui.set_position(logging, 10, 10)
        .expect("position logging checkbox");
    ui.set_size(logging, 320, 24)
        .expect("size logging checkbox");

    let level_label = ui
        .create(WidgetKind::Label, Some("Log level"))
        .expect("level label should be created");
    ui.attach(advanced_box, level_label)
        .expect("attach level label");
    ui.set_position(level_label, 10, 50)
        .expect("position level label");
    ui.set_size(level_label, 200, 20).expect("size level label");

    let level_list = ui
        .create(WidgetKind::DataList, None)
        .expect("level list should be created");
    ui.attach(advanced_box, level_list)
        .expect("attach level list");
    ui.set_position(level_list, 10, 75)
        .expect("position level list");
    ui.set_size(level_list, 200, 110).expect("size level list");
    let level_rows: Vec<String> = LogLevel::ALL
        .iter()
        .map(|level| level.label().to_owned())
        .collect();
    ui.set_data_list_items(level_list, &level_rows)
        .expect("level rows should be set");

    // --- Footer -------------------------------------------------------------
    let save_button = ui
        .create(WidgetKind::Button, Some("Save"))
        .expect("save button should be created");
    ui.attach(window, save_button).expect("attach save button");
    ui.set_position(save_button, 20, 365)
        .expect("position save button");
    ui.set_size(save_button, 120, 32).expect("size save button");
    ui.set_tooltip(save_button, "Write preferences.json")
        .expect("tooltip save");

    let reset_button = ui
        .create(WidgetKind::Button, Some("Reset defaults"))
        .expect("reset button should be created");
    ui.attach(window, reset_button)
        .expect("attach reset button");
    ui.set_position(reset_button, 150, 365)
        .expect("position reset button");
    ui.set_size(reset_button, 150, 32)
        .expect("size reset button");

    let revert_button = ui
        .create(WidgetKind::Button, Some("Revert"))
        .expect("revert button should be created");
    ui.attach(window, revert_button)
        .expect("attach revert button");
    ui.set_position(revert_button, 310, 365)
        .expect("position revert button");
    ui.set_size(revert_button, 120, 32)
        .expect("size revert button");

    let status = ui
        .create(WidgetKind::Label, Some(""))
        .expect("status label should be created");
    ui.attach(window, status).expect("attach status");
    ui.set_position(status, 20, 410).expect("position status");
    ui.set_size(status, 600, 20).expect("size status");

    let message = ui
        .create(WidgetKind::Label, Some(""))
        .expect("message label should be created");
    ui.attach(window, message).expect("attach message");
    ui.set_position(message, 20, 435).expect("position message");
    ui.set_size(message, 600, 60).expect("size message");

    // Initial synchronization + visibility of the collapsible section.
    sync_controls(
        &mut ui,
        Controls {
            restore,
            updates,
            theme_list,
            font_spin,
            wrap,
            recent_spin,
            logging,
            level_list,
        },
        &prefs,
    );
    apply_advanced_visibility(&mut ui, advanced_box, prefs.advanced_expanded());
    refresh_chrome(&mut ui, window, status, message, &prefs, &path);

    ui.show(window).expect("show window");

    loop {
        let event = match ui.wait_event() {
            Ok(event) => event,
            Err(err) => {
                eprintln!("event loop error: {err}");
                break;
            }
        };

        let mut handled = true;
        match event {
            UiEvent::WindowClosed { .. } => break,
            UiEvent::Toggled { widget_id, checked } if widget_id == restore => {
                prefs.set_restore_session(checked)
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == updates => {
                prefs.set_check_updates(checked)
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == wrap => {
                prefs.set_word_wrap(checked)
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == logging => {
                prefs.set_advanced_logging(checked)
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == expand => {
                if checked != prefs.advanced_expanded() {
                    prefs.toggle_advanced();
                }
                apply_advanced_visibility(&mut ui, advanced_box, checked);
            }
            UiEvent::ValueChanged { widget_id, value } if widget_id == font_spin => {
                let _ = prefs.set_font_size(value.clamp(0, 999) as u32);
            }
            UiEvent::ValueChanged { widget_id, value } if widget_id == recent_spin => {
                let _ = prefs.set_recent_files(value.clamp(0, 999) as u32);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == theme_list => {
                if let Some(theme) = Theme::ALL.get(index) {
                    prefs.set_theme(*theme);
                }
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == level_list => {
                if let Some(level) = LogLevel::ALL.get(index) {
                    prefs.set_log_level(*level);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == save_button => {
                if let Err(err) = prefs.save_to(&path) {
                    prefs.message = format!("Save failed: {err}");
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == reset_button => {
                prefs.reset_defaults();
                sync_controls(
                    &mut ui,
                    Controls {
                        restore,
                        updates,
                        theme_list,
                        font_spin,
                        wrap,
                        recent_spin,
                        logging,
                        level_list,
                    },
                    &prefs,
                );
            }
            UiEvent::Clicked { widget_id } if widget_id == revert_button => {
                prefs.revert();
                sync_controls(
                    &mut ui,
                    Controls {
                        restore,
                        updates,
                        theme_list,
                        font_spin,
                        wrap,
                        recent_spin,
                        logging,
                        level_list,
                    },
                    &prefs,
                );
            }
            _ => handled = false,
        }

        if handled {
            refresh_chrome(&mut ui, window, status, message, &prefs, &path);
        }
    }
}

/// Widget ids synchronized from the settings model.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[derive(Clone, Copy)]
struct Controls {
    restore: WidgetId,
    updates: WidgetId,
    theme_list: WidgetId,
    font_spin: WidgetId,
    wrap: WidgetId,
    recent_spin: WidgetId,
    logging: WidgetId,
    level_list: WidgetId,
}

/// Pushes the current settings into the controls.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn sync_controls(ui: &mut LabUi, controls: Controls, prefs: &Preferences) {
    let settings = prefs.settings();
    let _ = ui.set_checked(controls.restore, settings.restore_session);
    let _ = ui.set_checked(controls.updates, settings.check_updates);
    let _ = ui.set_selected_index(
        controls.theme_list,
        Theme::ALL
            .iter()
            .position(|theme| *theme == settings.theme)
            .unwrap_or(0),
    );
    let _ = ui.set_value(controls.font_spin, settings.font_size as i32);
    let _ = ui.set_checked(controls.wrap, settings.word_wrap);
    let _ = ui.set_value(controls.recent_spin, settings.recent_files as i32);
    let _ = ui.set_checked(controls.logging, settings.advanced_logging);
    let _ = ui.set_selected_index(
        controls.level_list,
        LogLevel::ALL
            .iter()
            .position(|level| *level == settings.log_level)
            .unwrap_or(0),
    );
}

/// Shows or hides the collapsible advanced section.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn apply_advanced_visibility(ui: &mut LabUi, advanced_box: WidgetId, expanded: bool) {
    if expanded {
        let _ = ui.show(advanced_box);
    } else {
        let _ = ui.hide(advanced_box);
    }
}

/// Refreshes the window title, status line, and message label.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn refresh_chrome(
    ui: &mut LabUi,
    window: WidgetId,
    status: WidgetId,
    message: WidgetId,
    prefs: &Preferences,
    path: &Path,
) {
    let title = if prefs.is_dirty() {
        "Preferences *"
    } else {
        "Preferences"
    };
    let _ = ui.set_text(window, title);

    let status_line = if prefs.is_dirty() {
        format!("Unsaved changes — file: {}", path.display())
    } else {
        format!("File: {}", path.display())
    };
    let _ = ui.set_text(status, &status_line);
    let _ = ui.set_text(message, &prefs.message);
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend or Windows with --features windows-backend");
}
