//! The Example Browser application, generic over the backend.
//!
//! `gui_example_browser` runs it on the native backend; `mock_example_browser`
//! drives the same `App` on `MockBackend` with `dry_run` set, so launches are
//! recorded instead of spawning `cargo`.

#![allow(dead_code)]

use super::example_browser_core::{
    about_without_summary, host_backend_feature, is_meaningful_diagnostic, Catalog, Category,
    Filter, LaunchPlan, Platform,
};
use native_gui::app::{self, App, AppFlow};
use native_gui::declarative::{
    Button, Container, DeclarativeUi, Image, Label, ListView, TextInput, Window,
};
use native_gui::{
    Backend, Color, ColumnSpec, GuiError, GuiResult, IconRole, ImageFit, LabelWrap, TaskEvent,
    TaskId, Theme, ThemeMode, ThemeOverride, Ui, UiEvent, UiProxy, WidgetId,
};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// Brand palette (brand guidelines §5.1).
const INK: Color = Color::rgb(0x10, 0x18, 0x28);
const INK_DEEP: Color = Color::rgb(0x0B, 0x11, 0x1D);
const SURFACE: Color = Color::rgb(0x1A, 0x23, 0x34);
const SURFACE_RAISED: Color = Color::rgb(0x26, 0x31, 0x45);
const TEXT: Color = Color::rgb(0xF6, 0xF8, 0xFB);
const TEXT_MUTED: Color = Color::rgb(0x9A, 0xA4, 0xB5);
const PLATFORM_BLUE: Color = Color::rgb(0x0B, 0x6E, 0xFD);
const MOCK_GREEN: Color = Color::rgb(0x1F, 0xBE, 0x7C);
const RUST_ORANGE: Color = Color::rgb(0xCE, 0x42, 0x2B);
const RUST_LIGHT: Color = Color::rgb(0xDE, 0xA5, 0x84);

const WINDOW_W: f32 = 1220.0;
const WINDOW_H: f32 = 840.0;
const SIDEBAR_W: f32 = 360.0;
const HEADER_H: f32 = 88.0;
const STATUS_H: f32 = 36.0;
const GUTTER: f32 = 16.0;
const CARD_PAD: f32 = 20.0;
/// One line of body text. Win32 sizes `ThemeOverride::FontSize` in points
/// (13 pt is about 17 px) and places controls at exactly the size given, so
/// 26 px gives comfortable headroom for ascent, descent, and leading (B-1433).
const LINE_H: f32 = 26.0;
/// The detail title (title size + 4 pt).
const TITLE_LINE_H: f32 = 40.0;
/// Height of the screenshot preview frame. Budgeted so the card's fixed rows
/// (including an 8-line About pane at 13 pt Segoe UI) stay inside the
/// available inner height, preventing flex compression and descender clipping
/// (B-1426, B-1433, B-1745).
const PREVIEW_H: f32 = 145.0;
/// About pane height: enough for a short paragraph plus wrapped bullet items
/// without clipping the last line on Win32 (23 px line height × 8 lines = 184 px,
/// B-1577, B-1745).
const ABOUT_H: f32 = 192.0;
/// Header title/subtitle column. Wide enough for the platform list
/// ("native Win32 · GTK4 · Cocoa controls") at body size (X10).
const HEADER_TEXT_W: f32 = 880.0;
#[derive(Clone, Copy)]
pub struct Ids {
    pub window: WidgetId,
    pub title: WidgetId,
    pub subtitle: WidgetId,
    pub mark: WidgetId,
    pub badge: WidgetId,
    pub search: WidgetId,
    pub chips: [WidgetId; 4],
    pub list: WidgetId,
    pub count: WidgetId,
    pub detail_title: WidgetId,
    pub detail_meta: WidgetId,
    pub summary: WidgetId,
    pub screenshot: WidgetId,
    pub caption: WidgetId,
    pub about: WidgetId,
    pub widgets: WidgetId,
    pub launch: WidgetId,
    pub copy: WidgetId,
    pub source: WidgetId,
    pub docs: WidgetId,
    pub command: WidgetId,
    pub status: WidgetId,
}

impl Default for Ids {
    fn default() -> Self {
        const Z: WidgetId = WidgetId(0);
        Self {
            window: Z,
            title: Z,
            subtitle: Z,
            mark: Z,
            badge: Z,
            search: Z,
            chips: [Z; 4],
            list: Z,
            count: Z,
            detail_title: Z,
            detail_meta: Z,
            summary: Z,
            screenshot: Z,
            caption: Z,
            about: Z,
            widgets: Z,
            launch: Z,
            copy: Z,
            source: Z,
            docs: Z,
            command: Z,
            status: Z,
        }
    }
}

pub struct ExampleBrowser {
    root: PathBuf,
    pub catalog: Catalog,
    pub filter: Filter,
    /// Catalog indices currently listed, in row order.
    pub visible: Vec<usize>,
    pub selected: Option<usize>,
    pub ids: Ids,
    proxy: Option<UiProxy>,
    pub running: HashMap<TaskId, String>,
    /// Record launches/opens in `launched` instead of spawning processes.
    pub dry_run: bool,
    pub launched: Vec<String>,
    pub native_backend_override: Option<bool>,
}

impl ExampleBrowser {
    pub fn new(root: PathBuf) -> Self {
        let catalog = Catalog::load(&root);
        Self {
            root,
            catalog,
            filter: Filter::default(),
            visible: Vec::new(),
            selected: None,
            ids: Ids::default(),
            proxy: None,
            running: HashMap::new(),
            dry_run: false,
            launched: Vec::new(),
            native_backend_override: None,
        }
    }

    fn chip_category(index: usize) -> Option<Category> {
        index.checked_sub(1).map(|i| Category::ALL[i])
    }

    fn refresh_chips<B: Backend>(&self, ui: &mut Ui<B>) {
        for (index, chip) in self.ids.chips.iter().enumerate() {
            let active = Self::chip_category(index) == self.filter.category;
            let _ = ui.set_background_color(
                *chip,
                if active {
                    PLATFORM_BLUE
                } else {
                    SURFACE_RAISED
                },
            );
        }
    }

    fn refresh_list<B: Backend>(&mut self, ui: &mut Ui<B>) {
        let previous = self
            .selected
            .map(|index| self.catalog.entries[index].id.clone());
        self.visible = self.catalog.filtered(&self.filter);
        let rows: Vec<Vec<String>> = self
            .visible
            .iter()
            .map(|&index| {
                let entry = &self.catalog.entries[index];
                vec![entry.title.clone(), entry.category.singular().to_owned()]
            })
            .collect();
        let _ = ui.set_list_rows(self.ids.list, &rows);
        let _ = ui.set_text(
            self.ids.count,
            &format!(
                "Showing {} of {} examples",
                self.visible.len(),
                self.catalog.entries.len()
            ),
        );

        // Keep the current card when it survives the filter; otherwise show
        // the first match.
        let row = previous
            .and_then(|id| {
                self.visible
                    .iter()
                    .position(|&index| self.catalog.entries[index].id == id)
            })
            .or(if self.visible.is_empty() {
                None
            } else {
                Some(0)
            });
        if let Some(row) = row {
            let _ = ui.set_selected_index(self.ids.list, row);
        }
        self.select_row(ui, row);
    }

    pub fn select_row<B: Backend>(&mut self, ui: &mut Ui<B>, row: Option<usize>) {
        self.selected = row.and_then(|row| self.visible.get(row).copied());
        self.render_detail(ui);
    }

    fn render_detail<B: Backend>(&mut self, ui: &mut Ui<B>) {
        let ids = self.ids;
        let Some(entry) = self.selected.map(|index| &self.catalog.entries[index]) else {
            let _ = ui.set_text(ids.detail_title, "No matching examples");
            let _ = ui.set_text(ids.detail_meta, "");
            let _ = ui.set_text(
                ids.summary,
                "Try a different search term or choose another category.",
            );
            let _ = ui.set_text(ids.caption, "");
            let _ = ui.set_text(ids.about, "");
            let _ = ui.set_text(ids.widgets, "");
            let _ = ui.set_text(ids.command, "");
            let _ = ui.set_visible(ids.screenshot, false);
            for button in [ids.launch, ids.copy, ids.source, ids.docs] {
                let _ = ui.set_enabled(button, false);
            }
            return;
        };

        let _ = ui.set_text(ids.detail_title, &entry.title);
        let mut meta = vec![entry.category.singular().to_uppercase(), entry.id.clone()];
        meta.push(format!("{} lines", entry.source_lines));
        if let Some(mock) = &entry.mock_twin {
            meta.push(format!("headless twin: {mock}"));
        }
        let _ = ui.set_text(ids.detail_meta, &meta.join("   ·   "));
        let _ = ui.set_text(ids.summary, &entry.summary);

        let about = about_without_summary(&entry.summary, &entry.about);
        let _ = ui.set_text(ids.about, &about);

        let widgets = if entry.widgets.is_empty() {
            "Built with the declarative node API".to_owned()
        } else {
            format!("Widgets   {}", entry.widgets.join("  ·  "))
        };
        let _ = ui.set_text(ids.widgets, &widgets);

        match entry.screenshot(Platform::host()) {
            Some((shot, path)) => {
                let _ = ui.set_visible(ids.screenshot, true);
                let _ = ui.set_image_source(ids.screenshot, &path.to_string_lossy());
                let _ = ui.set_accessible_name(
                    ids.screenshot,
                    &format!("{} on {}", entry.title, shot.platform.label()),
                );
                let preview = if shot.platform == Platform::host() {
                    String::new()
                } else {
                    format!("   —   preview from {}", shot.platform.label())
                };
                let _ = ui.set_text(ids.caption, &format!("{}{preview}", entry.capture_line()));
            }
            None => {
                let _ = ui.set_visible(ids.screenshot, false);
                let _ = ui.set_text(ids.caption, &entry.capture_line());
            }
        }

        let plan = self.plan_for(self.selected.unwrap_or_default());
        let _ = ui.set_text(ids.command, &plan.command_line());
        self.refresh_launch_button(ui);
        let _ = ui.set_enabled(ids.copy, true);
        let _ = ui.set_enabled(ids.source, true);
        let _ = ui.set_enabled(ids.docs, entry.widget_doc.is_some());
    }

    pub fn has_launchable_backend(&self) -> bool {
        self.native_backend_override
            .unwrap_or_else(app::has_native_backend)
    }

    pub fn is_selected_running(&self) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        let title = &self.catalog.entries[index].title;
        self.running.values().any(|t| t == title)
    }

    pub fn can_launch(&self) -> bool {
        self.has_launchable_backend() && self.selected.is_some() && !self.is_selected_running()
    }

    pub fn refresh_launch_button<B: Backend>(&self, ui: &mut Ui<B>) {
        let can_launch = self.can_launch();
        let _ = ui.set_enabled(self.ids.launch, can_launch);
        if let Some(index) = self.selected {
            let entry = &self.catalog.entries[index];
            if self.running.values().any(|t| t == &entry.title) {
                let _ = ui.set_tooltip(
                    self.ids.launch,
                    &format!("{} is already running", entry.title),
                );
            } else if !self.has_launchable_backend() {
                let _ = ui.set_tooltip(
                    self.ids.launch,
                    "Headless build — rebuild with a backend feature to launch examples",
                );
            } else {
                let _ = ui.set_tooltip(self.ids.launch, "Build and run this example with cargo");
            }
        } else {
            let _ = ui.set_tooltip(self.ids.launch, "Build and run this example with cargo");
        }
    }

    fn plan_for(&self, index: usize) -> LaunchPlan {
        LaunchPlan::cargo(
            &self.root,
            &self.catalog.entries[index],
            host_backend_feature(),
            !cfg!(debug_assertions),
        )
    }

    fn set_status<B: Backend>(&self, ui: &mut Ui<B>, message: &str) {
        let running = if self.running.is_empty() {
            String::new()
        } else {
            format!("   ·   {} running", self.running.len())
        };
        let _ = ui.set_text(self.ids.status, &format!("{message}{running}"));
    }

    fn launch<B: Backend>(&mut self, ui: &mut Ui<B>) {
        if !self.can_launch() {
            if !self.has_launchable_backend() {
                self.set_status(
                    ui,
                    "Headless build — rebuild with a backend feature to launch examples.",
                );
            } else if self.is_selected_running() {
                if let Some(index) = self.selected {
                    let title = &self.catalog.entries[index].title;
                    self.set_status(ui, &format!("{title} is already running."));
                }
            }
            return;
        }
        let Some(index) = self.selected else {
            return;
        };
        let entry = &self.catalog.entries[index];
        let title = entry.title.clone();
        if self.dry_run {
            self.launched.push(self.plan_for(index).command_line());
            self.set_status(ui, &format!("▶  Launching {title} (dry run)"));
            return;
        }
        let Some(proxy) = self.proxy.clone() else {
            return;
        };
        let mut command = self.plan_for(index).command();
        command.stdin(Stdio::null()).stderr(Stdio::piped());
        match command.spawn() {
            Ok(mut child) => {
                let token = proxy.start_task();
                self.running.insert(token.id(), title.clone());
                self.refresh_launch_button(ui);
                let stderr = child.stderr.take();
                std::thread::spawn(move || {
                    // Echo the child's diagnostics (first-run builds, panics)
                    // and keep the last meaningful error for the status bar.
                    let mut last_line = String::new();
                    if let Some(stderr) = stderr {
                        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                            eprintln!("{line}");
                            if is_meaningful_diagnostic(&line) {
                                last_line = line;
                            }
                        }
                    }
                    let timeout = Duration::from_secs(5);
                    let _ = match child.wait() {
                        Ok(status) if status.success() => proxy.finish_lossless(&token, timeout),
                        Ok(status) => {
                            let code = status.code().map_or_else(
                                || "a signal".to_owned(),
                                |code| format!("code {code}"),
                            );
                            let detail = if last_line.is_empty() {
                                String::new()
                            } else {
                                format!(": {}", last_line.trim())
                            };
                            proxy.fail_lossless(
                                &token,
                                format!("exited with {code}{detail}"),
                                timeout,
                            )
                        }
                        Err(error) => proxy.fail_lossless(&token, error.to_string(), timeout),
                    };
                });
                self.set_status(
                    ui,
                    &format!("▶  Launching {title} — the first run builds it with cargo…"),
                );
            }
            Err(error) => {
                self.set_status(ui, &format!("Could not start cargo for {title}: {error}"));
            }
        }
    }

    fn open_path<B: Backend>(&mut self, ui: &mut Ui<B>, path: &Path, label: &str) {
        if self.dry_run {
            self.launched.push(format!("open {}", path.display()));
            self.set_status(ui, &format!("Opened {label} (dry run)"));
            return;
        }
        // B-1186: `open` has no wasm32 build (it spawns a host process). The
        // Web/TUI lanes still compile this shared app so their captures can
        // report an honest refusal instead of failing to build.
        #[cfg(not(target_arch = "wasm32"))]
        let message = match open::that_detached(path) {
            Ok(()) => format!("Opened {label}"),
            Err(error) => format!("Could not open {}: {error}", path.display()),
        };
        #[cfg(target_arch = "wasm32")]
        let message = {
            let _ = path;
            format!("Opening {label} is not available in the browser")
        };
        self.set_status(ui, &message);
    }
}

impl<B: Backend> App<B> for ExampleBrowser {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let mut theme = Theme::for_mode(ThemeMode::Dark);
        theme.colors.background = INK_DEEP;
        theme.colors.surface = SURFACE;
        theme.colors.text = TEXT;
        theme.colors.text_muted = TEXT_MUTED;
        theme.colors.accent = PLATFORM_BLUE;
        ui.set_theme(theme.clone())?;

        let mut ids = Ids::default();
        let [chip_all, chip_apps, chip_demos, chip_widgets] = &mut ids.chips;
        let content_w = WINDOW_W - SIDEBAR_W - GUTTER * 3.0;
        let inner_w = content_w - CARD_PAD * 2.0;
        let body_h = WINDOW_H - HEADER_H - STATUS_H - 3.0;
        let side_inner = SIDEBAR_W - 24.0;

        let backend_badge = match app::backend_name() {
            "gtk" => "  Linux · GTK4  ",
            "win32" => "  Windows · Win32  ",
            "cocoa" => "  macOS · Cocoa  ",
            _ => "  Headless · Mock  ",
        };
        let counts = format!(
            "{} available examples (of 76 catalog)   ·   one shared Rust API   ·   native Win32 · GTK4 · Cocoa controls",
            self.catalog.entries.len()
        );

        let mut pad_header = WidgetId(0);
        let mut pad_body = WidgetId(0);
        let mut pad_sidebar = WidgetId(0);
        let mut pad_card = WidgetId(0);
        let mut pad_frame = WidgetId(0);
        let mut pad_statusbar = WidgetId(0);
        let mut tree = Window::new("native-gui Example Browser")
            .size(WINDOW_W, WINDOW_H)
            .bind_id(&mut ids.window)
            .bg_color(INK_DEEP)
            .child(
                Container::vertical()
                    .percent_size(1.0, 1.0)
                    .bg_color(INK_DEEP)
                    .child(
                        Container::horizontal()
                            .size(WINDOW_W, HEADER_H)
                            .padding(14.0)
.bind_id(&mut pad_header)
                            .gap(14.0, 0.0)
                            .bg_color(INK)
                            .child(Image::new().size(60.0, 60.0).bind_id(&mut ids.mark))
                            .child(
                                Container::vertical()
                                    .size(HEADER_TEXT_W, 60.0)
                                    .gap(0.0, 2.0)
                                    .bg_color(INK)
                                    .child(
                                        Label::new("native-gui  Example Browser")
                                            .size(HEADER_TEXT_W, 32.0)
                                            .bind_id(&mut ids.title),
                                    )
                                    .child(
                                        Label::new(counts)
                                            .size(HEADER_TEXT_W, 26.0)
                                            .bind_id(&mut ids.subtitle),
                                    ),
                            )
                            .child(Container::horizontal().size(8.0, 60.0).flex_grow(1.0).bg_color(INK))
                            .child(
                                Label::new(backend_badge)
                                    .size(190.0, 34.0)
                                    .bg_color(RUST_ORANGE)
                                    .bind_id(&mut ids.badge),
                            ),
                    )
                    .child(Container::horizontal().size(WINDOW_W, 3.0).bg_color(RUST_ORANGE))
                    .child(
                        Container::horizontal()
                            .size(WINDOW_W, body_h)
                            .flex_grow(1.0)
                            .padding(GUTTER)
.bind_id(&mut pad_body)
                            .gap(GUTTER, GUTTER)
                            .bg_color(INK_DEEP)
                            .child(
                                Container::vertical()
                                    .size(SIDEBAR_W, body_h - GUTTER * 2.0)
                                    .padding(12.0)
.bind_id(&mut pad_sidebar)
                                    .gap(0.0, 10.0)
                                    .bg_color(SURFACE)
                                    .child(Label::new("Search").size(side_inner, LINE_H))
                                    .child(
                                        TextInput::new("")
                                            .size(side_inner, 32.0)
                                            .bind_id(&mut ids.search),
                                    )
                                    .child(
                                        Container::horizontal()
                                            .size(side_inner, 32.0)
                                            .gap(6.0, 0.0)
                                            .bg_color(SURFACE)
                                            .child(Button::new("All").size(78.0, 32.0).bind_id(chip_all))
                                            .child(Button::new("Apps").size(78.0, 32.0).bind_id(chip_apps))
                                            .child(Button::new("Demos").size(78.0, 32.0).bind_id(chip_demos))
                                            .child(
                                                Button::new("Widgets")
                                                    .size(80.0, 32.0)
                                                    .bind_id(chip_widgets),
                                            ),
                                    )
                                    .child(
                                        ListView::new()
                                            .size(side_inner, 420.0)
                                            .flex_grow(1.0)
                                            .bind_id(&mut ids.list),
                                    )
                                    .child(Label::new("").size(side_inner, LINE_H).bind_id(&mut ids.count)),
                            )
                            .child(
                                Container::vertical()
                                    .size(content_w, body_h - GUTTER * 2.0)
                                    .flex_grow(1.0)
                                    .padding(CARD_PAD)
.bind_id(&mut pad_card)
                                    .gap(0.0, 8.0)
                                    .bg_color(SURFACE)
                                    .child(Label::new("").size(inner_w, TITLE_LINE_H).bind_id(&mut ids.detail_title))
                                    .child(Label::new("").size(inner_w, LINE_H).bind_id(&mut ids.detail_meta))
                                    .child(Label::new("").size(inner_w, 54.0).bind_id(&mut ids.summary))
                                    .child(
                                        Container::vertical()
                                            .size(inner_w, PREVIEW_H)
                                            .flex_grow(1.0)
                                            .padding(8.0)
.bind_id(&mut pad_frame)
                                            .bg_color(INK_DEEP)
                                            .child(
                                                Image::new()
                                                    .size(inner_w - 16.0, PREVIEW_H - 16.0)
                                                    .flex_grow(1.0)
                                                    .bind_id(&mut ids.screenshot),
                                            ),
                                    )
                                    .child(Label::new("").size(inner_w, LINE_H).bind_id(&mut ids.caption))
                                    .child(Label::new("").size(inner_w, ABOUT_H).bind_id(&mut ids.about))
                                    .child(Label::new("").size(inner_w, 28.0).bind_id(&mut ids.widgets))
                                    .child(
                                        Container::horizontal()
                                            .size(inner_w, 38.0)
                                            .gap(10.0, 0.0)
                                            .bg_color(SURFACE)
                                            .child(
                                                Button::new("▶  Launch example")
                                                    .size(190.0, 38.0)
                                                    .bg_color(PLATFORM_BLUE)
                                                    .icon(IconRole::Play)
                                                    .bind_id(&mut ids.launch),
                                            )
                                            .child(
                                                Button::new("Copy command")
                                                    .size(170.0, 38.0)
                                                    .bg_color(SURFACE_RAISED)
                                                    .icon(IconRole::Copy)
                                                    .bind_id(&mut ids.copy),
                                            )
                                            .child(
                                                Button::new("View source")
                                                    .size(150.0, 38.0)
                                                    .bg_color(SURFACE_RAISED)
                                                    .icon(IconRole::File)
                                                    .bind_id(&mut ids.source),
                                            )
                                            .child(
                                                Button::new("Widget docs")
                                                    .size(150.0, 38.0)
                                                    .bg_color(SURFACE_RAISED)
                                                    .icon(IconRole::Help)
                                                    .bind_id(&mut ids.docs),
                                            ),
                                    )
                                    .child(Label::new("").size(inner_w, LINE_H).bind_id(&mut ids.command)),
                            ),
                    )
                    .child(
                        Container::horizontal()
                            .size(WINDOW_W, STATUS_H)
                            .padding(6.0)
.bind_id(&mut pad_statusbar)
                            .bg_color(INK)
                            .child(
                                Label::new("Select an example to read about it — launch it to try it live.")
                                    .size(WINDOW_W - 24.0, LINE_H)
                                    .flex_grow(1.0)
                                    .bind_id(&mut ids.status),
                            ),
                    ),
            );
        ui.render(&mut tree)?;
        for label in [ids.summary, ids.about, ids.widgets, ids.subtitle] {
            match ui.set_label_wrap(label, LabelWrap::WordChar) {
                Ok(()) => {}
                Err(GuiError::UnsupportedCapability(capability)) if capability == "label_wrap" => {}
                Err(error) => return Err(error),
            }
        }
        // Declarative `padding`/`gap` only shape the computed layout; also
        // hand them to the backend so flow-layout toolkits (GTK boxes)
        // render the same insets.
        for (container, padding, gap) in [
            (pad_header, 14, 14),
            (pad_body, GUTTER as i32, GUTTER as i32),
            (pad_sidebar, 12, 10),
            (pad_card, CARD_PAD as i32, 8),
            (pad_frame, 8, 0),
            (pad_statusbar, 6, 0),
        ] {
            ui.set_container_padding(container, padding)?;
            ui.set_container_gap(container, gap)?;
        }
        self.ids = ids;

        // Typography and brand accents.
        let title_size = theme.typography.title_size;
        let fonts = [
            (ids.title, title_size),
            (ids.detail_title, title_size + 4.0),
            (ids.badge, theme.typography.body_size),
        ];
        for (widget, size) in fonts {
            let _ = ui.set_theme_override(widget, ThemeOverride::FontSize(size));
        }
        for widget in [
            ids.subtitle,
            ids.count,
            ids.caption,
            ids.command,
            ids.status,
        ] {
            let _ = ui.set_theme_override(widget, ThemeOverride::Foreground(TEXT_MUTED));
        }
        let _ = ui.set_theme_override(ids.detail_meta, ThemeOverride::Foreground(RUST_LIGHT));
        let _ = ui.set_theme_override(ids.widgets, ThemeOverride::Foreground(MOCK_GREEN));
        let _ = ui.set_theme_override(ids.badge, ThemeOverride::Foreground(TEXT));

        let mark = self.root.join("examples/assets/native_gui_mark.png");
        let _ = ui.set_image_source(ids.mark, &mark.to_string_lossy());
        let _ = ui.set_image_fit(ids.mark, ImageFit::Contain);
        let _ = ui.set_image_fit(ids.screenshot, ImageFit::Contain);

        // A lane without the columned-list mapping (TUI/Web) returns the
        // typed unsupported error; the flat rows from `set_list_rows` still
        // render, so the header must not abort the app (B-1216).
        let _ = ui.set_list_columns(
            ids.list,
            &[
                ColumnSpec::new("Example").with_width(220),
                ColumnSpec::new("Kind").with_width(95),
            ],
        );
        let chip_labels = std::iter::once(format!("All {}", self.catalog.count(None))).chain(
            Category::ALL.iter().map(|category| {
                format!(
                    "{} {}",
                    category.plural(),
                    self.catalog.count(Some(*category))
                )
            }),
        );
        for (chip, label) in ids.chips.iter().zip(chip_labels) {
            let _ = ui.set_tooltip(*chip, &format!("Show {label} examples"));
        }
        let _ = ui.set_tooltip(
            ids.search,
            "Filter by name, description, or widget kind (Enter selects the first match)",
        );
        let _ = ui.set_accessible_name(ids.search, "Search examples");
        let _ = ui.set_tooltip(
            ids.list,
            "Select an example to view details; double-click or Enter to launch",
        );
        let _ = ui.set_tooltip(ids.launch, "Build and run this example with cargo");
        let _ = ui.set_accessible_name(ids.mark, "Native GUI logo");

        self.proxy = Some(ui.task_proxy());
        self.refresh_chips(ui);
        self.refresh_list(ui);
        if !app::has_native_backend() {
            self.set_status(
                ui,
                "Headless build — rebuild with a backend feature to launch examples.",
            );
        }

        ui.set_size(ids.window, WINDOW_W as i32, WINDOW_H as i32)?;
        ui.compute_layout(ids.window, WINDOW_W, WINDOW_H)?;
        ui.set_layout_root(ids.window)?;
        Ok(ids.window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let ids = self.ids;
        match event {
            UiEvent::TextChanged { widget_id, text } if widget_id == ids.search => {
                self.filter.query = text;
                self.refresh_list(ui);
            }
            UiEvent::TextSubmitted { widget_id, .. } if widget_id == ids.search => {
                if !self.visible.is_empty() {
                    let _ = ui.set_selected_index(self.ids.list, 0);
                    self.select_row(ui, Some(0));
                    let _ = ui.focus(self.ids.list);
                }
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(row),
                ..
            } if widget_id == ids.list => {
                if self.visible.get(row).copied() != self.selected {
                    self.select_row(ui, Some(row));
                }
            }
            UiEvent::Activated { widget_id, index } if widget_id == ids.list => {
                if let Some(row) = index {
                    if self.visible.get(row).copied() != self.selected {
                        self.select_row(ui, Some(row));
                    }
                }
                if self.can_launch() {
                    self.launch(ui);
                } else if !self.has_launchable_backend() {
                    self.set_status(
                        ui,
                        "Headless build — rebuild with a backend feature to launch examples.",
                    );
                } else if self.is_selected_running() {
                    if let Some(index) = self.selected {
                        let title = &self.catalog.entries[index].title;
                        self.set_status(ui, &format!("{title} is already running."));
                    }
                }
            }
            UiEvent::Clicked { widget_id } => {
                if let Some(chip) = ids.chips.iter().position(|chip| *chip == widget_id) {
                    self.filter.category = Self::chip_category(chip);
                    self.refresh_chips(ui);
                    self.refresh_list(ui);
                } else if widget_id == ids.launch {
                    self.launch(ui);
                } else if widget_id == ids.copy {
                    let message = match ui.copy_to_clipboard(ids.command) {
                        Ok(()) => "Copied the launch command to the clipboard",
                        Err(_) => "Clipboard is unavailable",
                    };
                    self.set_status(ui, message);
                } else if let Some(index) = self.selected {
                    let entry = &self.catalog.entries[index];
                    if widget_id == ids.source {
                        let path = entry.source_path(&self.root);
                        self.open_path(ui, &path, &format!("{}.rs", entry.id));
                    } else if widget_id == ids.docs {
                        if let Some(doc) = entry.widget_doc.clone() {
                            let file = doc.split('#').next().unwrap_or_default().to_owned();
                            let path = self.root.join("docs").join(&file);
                            self.open_path(ui, &path, &file);
                        }
                    }
                }
            }
            UiEvent::Task(TaskEvent::Finished { task }) => {
                if let Some(title) = self.running.remove(&task) {
                    self.set_status(ui, &format!("{title} closed."));
                    self.refresh_launch_button(ui);
                }
            }
            UiEvent::Task(TaskEvent::Failed { task, message }) => {
                if let Some(title) = self.running.remove(&task) {
                    self.set_status(ui, &format!("{title} {message}"));
                    self.refresh_launch_button(ui);
                }
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}
