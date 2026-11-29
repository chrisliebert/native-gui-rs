//! Native preferences dialog: tabbed settings with a collapsible advanced
//! section, defaults/reset, per-field validation, dirty tracking, and
//! versioned persistence under `Ui::app_data_dir()`.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1676).
//!
//! The shared model lives in `examples/common/preferences_core.rs`; the
//! headless counterpart is `examples/mock_preferences.rs`.

#![cfg_attr(
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )),
    allow(dead_code)
)]

#[path = "common/preferences_core.rs"]
mod preferences_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_forms.rs"]
mod showcase_forms;

use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, ThemeMode, Ui, UiEvent, WidgetId, WidgetKind,
};
use preferences_core::{LogLevel, Preferences, Theme};
use std::path::{Path, PathBuf};

/// Widget ids created by [`build_widgets`].
#[derive(Clone, Copy)]
struct Ids {
    window: WidgetId,
    restore: WidgetId,
    updates: WidgetId,
    theme_list: WidgetId,
    font_spin: WidgetId,
    wrap: WidgetId,
    recent_spin: WidgetId,
    expand: WidgetId,
    advanced_box: WidgetId,
    logging: WidgetId,
    level_list: WidgetId,
    save_button: WidgetId,
    reset_button: WidgetId,
    revert_button: WidgetId,
    status: WidgetId,
    message: WidgetId,
}

impl Ids {
    /// The subset synchronized from the settings model.
    fn controls(&self) -> Controls {
        Controls {
            restore: self.restore,
            updates: self.updates,
            theme_list: self.theme_list,
            font_spin: self.font_spin,
            wrap: self.wrap,
            recent_spin: self.recent_spin,
            logging: self.logging,
            level_list: self.level_list,
        }
    }
}

/// App state driven by [`app::run`].
struct PreferencesApp {
    prefs: Preferences,
    path: PathBuf,
    ids: Option<Ids>,
}

impl PreferencesApp {
    fn new() -> Self {
        Self {
            prefs: Preferences::new(),
            path: PathBuf::new(),
            ids: None,
        }
    }
}

/// Builds the widget tree; returns the ids the event loop works with.
fn build_widgets<B: Backend>(ui: &mut Ui<B>, prefs: &Preferences, path: &Path) -> GuiResult<Ids> {
    let window = ui
        .create(WidgetKind::Window, Some("Preferences"))
        .expect("window should be created");
    ui.set_size(window, 640, 540).expect("size window");

    let root = ui
        .create(WidgetKind::Container, None)
        .expect("create root container");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root direction");
    ui.set_container_padding(root, 20).expect("root padding");
    ui.set_container_gap(root, 10).expect("root gap");
    ui.attach(window, root).expect("attach root");
    ui.set_flex_grow(root, 1.0).expect("root grow");

    let tabs = ui
        .create(WidgetKind::Tabs, None)
        .expect("tabs should be created");
    ui.attach(root, tabs).expect("attach tabs");
    ui.set_min_size(tabs, 600, 300).expect("tabs minimum");
    ui.set_flex_grow(tabs, 1.0).expect("tabs grow");

    // --- General page -------------------------------------------------------
    let general = ui
        .create(WidgetKind::Container, None)
        .expect("general page should be created");
    ui.set_container_direction(general, ContainerDirection::Vertical)
        .expect("general direction");
    ui.set_container_padding(general, 10)
        .expect("general padding");
    ui.set_container_gap(general, 10).expect("general gap");
    ui.attach(tabs, general).expect("attach general page");
    ui.set_flex_grow(general, 1.0).expect("general grow");
    ui.set_min_size(general, 580, 260)
        .expect("general min size");

    let restore = ui
        .create(WidgetKind::Checkbox, Some("Restore last session"))
        .expect("restore checkbox should be created");
    ui.attach(general, restore)
        .expect("attach restore checkbox");
    ui.set_size(restore, 260, 24)
        .expect("size restore checkbox");

    let updates = ui
        .create(WidgetKind::Checkbox, Some("Check for updates"))
        .expect("updates checkbox should be created");
    ui.attach(general, updates)
        .expect("attach updates checkbox");
    ui.set_size(updates, 260, 24)
        .expect("size updates checkbox");

    let theme_label = ui
        .create(WidgetKind::Label, Some("Theme"))
        .expect("theme label should be created");
    ui.attach(general, theme_label).expect("attach theme label");
    ui.set_size(theme_label, 200, 20).expect("size theme label");

    let theme_list = ui
        .create(WidgetKind::DataList, None)
        .expect("theme list should be created");
    ui.set_accessible_name(theme_list, "Theme")
        .expect("name theme_list");
    ui.attach(general, theme_list).expect("attach theme list");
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
    ui.set_container_direction(editor, ContainerDirection::Vertical)
        .expect("editor direction");
    ui.set_container_padding(editor, 10)
        .expect("editor padding");
    ui.set_container_gap(editor, 10).expect("editor gap");
    ui.attach(tabs, editor).expect("attach editor page");
    ui.set_flex_grow(editor, 1.0).expect("editor grow");
    ui.set_min_size(editor, 580, 260).expect("editor min size");

    let font_label = ui
        .create(WidgetKind::Label, Some("Font size (pt)"))
        .expect("font label should be created");
    ui.attach(editor, font_label).expect("attach font label");
    ui.set_size(font_label, 200, 20).expect("size font label");

    let font_spin = ui
        .create(WidgetKind::SpinBox, None)
        .expect("font spin box should be created");
    ui.attach(editor, font_spin).expect("attach font spin box");
    ui.set_size(font_spin, 120, 28).expect("size font spin box");
    ui.set_range(font_spin, 8, 32).expect("font range");
    ui.set_step(font_spin, 1).expect("font step");

    let wrap = ui
        .create(WidgetKind::Checkbox, Some("Wrap long lines"))
        .expect("wrap checkbox should be created");
    ui.attach(editor, wrap).expect("attach wrap checkbox");
    ui.set_size(wrap, 260, 24).expect("size wrap checkbox");

    let recent_label = ui
        .create(WidgetKind::Label, Some("Recent files shown"))
        .expect("recent label should be created");
    ui.attach(editor, recent_label)
        .expect("attach recent label");
    ui.set_size(recent_label, 200, 20)
        .expect("size recent label");

    let recent_spin = ui
        .create(WidgetKind::SpinBox, None)
        .expect("recent spin box should be created");
    ui.attach(editor, recent_spin)
        .expect("attach recent spin box");
    ui.set_size(recent_spin, 120, 28)
        .expect("size recent spin box");
    ui.set_range(recent_spin, 0, 20).expect("recent range");
    ui.set_step(recent_spin, 1).expect("recent step");

    // --- Advanced page (collapsible section) --------------------------------
    let advanced = ui
        .create(WidgetKind::Container, None)
        .expect("advanced page should be created");
    ui.set_container_direction(advanced, ContainerDirection::Vertical)
        .expect("advanced direction");
    ui.set_container_padding(advanced, 10)
        .expect("advanced padding");
    ui.set_container_gap(advanced, 10).expect("advanced gap");
    ui.attach(tabs, advanced).expect("attach advanced page");
    ui.set_flex_grow(advanced, 1.0).expect("advanced grow");
    ui.set_min_size(advanced, 580, 260)
        .expect("advanced min size");

    // Page labels follow the attached pages in attach order (B-349).
    ui.set_tab_items(
        tabs,
        &[
            "General".to_owned(),
            "Editor".to_owned(),
            "Advanced".to_owned(),
        ],
    )
    .expect("set tab labels");
    // Open on General. GTK otherwise keeps the last attached page current.
    ui.set_selected_index(tabs, 0).expect("select general tab");

    let expand = ui
        .create(WidgetKind::Checkbox, Some("Show advanced settings"))
        .expect("expand checkbox should be created");
    ui.attach(advanced, expand).expect("attach expand checkbox");
    ui.set_size(expand, 300, 24).expect("size expand checkbox");

    let advanced_box = ui
        .create(WidgetKind::Container, None)
        .expect("advanced box should be created");
    ui.attach(advanced, advanced_box)
        .expect("attach advanced box");
    ui.set_container_direction(advanced_box, ContainerDirection::Vertical)
        .expect("advanced box should be vertical");
    ui.set_container_gap(advanced_box, 10)
        .expect("advanced box gap");
    ui.set_size(advanced_box, 480, 200)
        .expect("size advanced box");

    let logging = ui
        .create(WidgetKind::Checkbox, Some("Enable advanced logging"))
        .expect("logging checkbox should be created");
    ui.attach(advanced_box, logging)
        .expect("attach logging checkbox");
    ui.set_size(logging, 320, 24)
        .expect("size logging checkbox");

    let level_label = ui
        .create(WidgetKind::Label, Some("Log level"))
        .expect("level label should be created");
    ui.attach(advanced_box, level_label)
        .expect("attach level label");
    ui.set_size(level_label, 200, 20).expect("size level label");

    let level_list = ui
        .create(WidgetKind::DataList, None)
        .expect("level list should be created");
    ui.set_accessible_name(level_list, "Log level")
        .expect("name level_list");
    ui.attach(advanced_box, level_list)
        .expect("attach level list");
    ui.set_min_size(level_list, 200, 110)
        .expect("level list minimum");
    ui.set_flex_grow(level_list, 1.0).expect("level list grow");
    let level_rows: Vec<String> = LogLevel::ALL
        .iter()
        .map(|level| level.label().to_owned())
        .collect();
    ui.set_data_list_items(level_list, &level_rows)
        .expect("level rows should be set");

    // --- Footer -------------------------------------------------------------
    let footer_row = ui
        .create(WidgetKind::Container, None)
        .expect("create footer row");
    ui.set_container_direction(footer_row, ContainerDirection::Horizontal)
        .expect("footer row direction");
    ui.set_container_gap(footer_row, 10)
        .expect("footer row gap");
    ui.attach(root, footer_row).expect("attach footer row");

    let save_button = ui
        .create(WidgetKind::Button, Some("Save"))
        .expect("save button should be created");
    ui.attach(footer_row, save_button)
        .expect("attach save button");
    ui.set_size(save_button, 120, 32).expect("size save button");
    ui.set_tooltip(save_button, "Write preferences.json")
        .expect("tooltip save");
    // ARTPROV-UI-005 (B-586): the save action carries the stock save art.
    ui.set_icon(save_button, Some(IconRole::Save))
        .expect("save icon");

    let reset_button = ui
        .create(WidgetKind::Button, Some("Reset defaults"))
        .expect("reset button should be created");
    ui.attach(footer_row, reset_button)
        .expect("attach reset button");
    ui.set_size(reset_button, 150, 32)
        .expect("size reset button");
    ui.set_icon(reset_button, Some(IconRole::Refresh))
        .expect("reset icon");

    let revert_button = ui
        .create(WidgetKind::Button, Some("Revert"))
        .expect("revert button should be created");
    ui.attach(footer_row, revert_button)
        .expect("attach revert button");
    ui.set_size(revert_button, 120, 32)
        .expect("size revert button");
    ui.set_icon(revert_button, Some(IconRole::Undo))
        .expect("revert icon");

    let status = ui
        .create(WidgetKind::Label, Some(""))
        .expect("status label should be created");
    ui.attach(root, status).expect("attach status");
    ui.set_size(status, 600, 20).expect("size status");

    let message = ui
        .create(WidgetKind::Label, Some(""))
        .expect("message label should be created");
    ui.attach(root, message).expect("attach message");
    ui.set_min_size(message, 0, 60).expect("message minimum");

    // Initial synchronization + visibility of the collapsible section.
    sync_controls(
        ui,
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
        prefs,
    );
    apply_advanced_visibility(ui, advanced_box, prefs.advanced_expanded());
    refresh_shell(ui, window, status, message, prefs, path);
    ui.set_layout_root(window)?;

    Ok(Ids {
        window,
        restore,
        updates,
        theme_list,
        font_spin,
        wrap,
        recent_spin,
        expand,
        advanced_box,
        logging,
        level_list,
        save_button,
        reset_button,
        revert_button,
        status,
        message,
    })
}

/// Maps a settings `Theme` to the concrete `ThemeMode` for the current platform (CAP-004, B-1466).
fn resolve_theme_mode<B: Backend>(ui: &Ui<B>, theme: Theme) -> ThemeMode {
    match theme {
        Theme::Light => ThemeMode::Light,
        Theme::Dark => ThemeMode::Dark,
        Theme::System => ui.system_theme_mode().unwrap_or(ThemeMode::Light),
    }
}

/// Applies the selected theme to `ui` (CAP-004, B-1466).
///
/// If the backend rejects theme application (e.g. unsupported capability),
/// updates `prefs.message` with "Theme applies on supported platforms"
/// so the user is informed rather than silently doing nothing.
fn apply_theme<B: Backend>(ui: &mut Ui<B>, theme: Theme, prefs: &mut Preferences) {
    let mode = resolve_theme_mode(ui, theme);
    if let Err(_err) = ui.set_theme_mode(mode) {
        prefs.message = "Theme applies on supported platforms".to_owned();
    }
}

impl<B: Backend> App<B> for PreferencesApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let data_dir = ui.app_data_dir().unwrap_or_else(|_| std::env::temp_dir());
        self.path = Preferences::default_path(&data_dir);
        let load_err = self.prefs.load_from(&self.path).err();
        apply_theme(ui, self.prefs.settings().theme, &mut self.prefs);
        if let Some(err) = load_err {
            self.prefs.message = format!("Preferences file could not be read: {err}");
        }

        let ids = build_widgets(ui, &self.prefs, &self.path)?;
        self.ids = Some(ids);
        Ok(ids.window)
    }

    /// One event-loop step; `app::run` hands over `&mut Ui`, so the controls
    /// and shell refresh inline.
    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let ids = self.ids.expect("build() runs first");
        let path = &self.path;

        let mut handled = true;
        match event {
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.restore => {
                self.prefs.set_restore_session(checked)
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.updates => {
                self.prefs.set_check_updates(checked)
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.wrap => {
                self.prefs.set_word_wrap(checked)
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.logging => {
                self.prefs.set_advanced_logging(checked)
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.expand => {
                if checked != self.prefs.advanced_expanded() {
                    self.prefs.toggle_advanced();
                }
                apply_advanced_visibility(ui, ids.advanced_box, checked);
            }
            UiEvent::ValueChanged { widget_id, value } if widget_id == ids.font_spin => {
                let _ = self.prefs.set_font_size(value.clamp(0, 999) as u32);
            }
            UiEvent::ValueChanged { widget_id, value } if widget_id == ids.recent_spin => {
                let _ = self.prefs.set_recent_files(value.clamp(0, 999) as u32);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.theme_list => {
                if let Some(theme) = Theme::ALL.get(index) {
                    self.prefs.set_theme(*theme);
                    apply_theme(ui, *theme, &mut self.prefs);
                }
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.level_list => {
                if let Some(level) = LogLevel::ALL.get(index) {
                    self.prefs.set_log_level(*level);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.save_button => {
                if let Err(err) = self.prefs.save_to(path) {
                    self.prefs.message = format!("Save failed: {err}");
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reset_button => {
                self.prefs.reset_defaults();
                apply_theme(ui, self.prefs.settings().theme, &mut self.prefs);
                sync_controls(ui, ids.controls(), &self.prefs);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.revert_button => {
                self.prefs.revert();
                apply_theme(ui, self.prefs.settings().theme, &mut self.prefs);
                sync_controls(ui, ids.controls(), &self.prefs);
            }
            UiEvent::ThemeChanged { mode, .. } => {
                if self.prefs.settings().theme == Theme::System {
                    let _ = ui.set_theme_mode(mode);
                }
            }
            _ => handled = false,
        }

        if handled {
            refresh_shell(ui, ids.window, ids.status, ids.message, &self.prefs, path);
        }

        Ok(AppFlow::Continue)
    }
}

/// Widget ids synchronized from the settings model.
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
fn sync_controls<B: Backend>(ui: &mut Ui<B>, controls: Controls, prefs: &Preferences) {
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
fn apply_advanced_visibility<B: Backend>(ui: &mut Ui<B>, advanced_box: WidgetId, expanded: bool) {
    if expanded {
        let _ = ui.show(advanced_box);
    } else {
        let _ = ui.hide(advanced_box);
    }
}

fn display_user_path(path: &std::path::Path) -> String {
    preferences_core::abbreviate_user_path(path)
}

/// Refreshes the window title, status line, and message label.
fn refresh_shell<B: Backend>(
    ui: &mut Ui<B>,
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
        format!("Unsaved changes — file: {}", display_user_path(path))
    } else {
        format!("File: {}", display_user_path(path))
    };
    let _ = ui.set_text(status, &status_line);
    let _ = ui.set_text(message, &prefs.message);
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let tour = showcase_forms::preferences_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsPreferences",
            "Preferences",
            showcase::Showcased::from_env(showcase_forms::ShowcasePreferencesApp::new(), tour),
        );
    }
    platform_backend::run_app(
        "NativeGuiRsPreferences",
        "Preferences",
        PreferencesApp::new(),
    )
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() -> GuiResult<()> {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
    Ok(())
}
