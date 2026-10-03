//! Backend-agnostic model for the stock-art/icon-provider example pair
//! (CAP-004d).
//!
//! Both `gui_artprov` and `mock_artprov` drive this module. It builds a demo
//! window that resolves every role through the portable provider, shows the
//! small/large DPI variants at 2x, switches light/dark themes, and probes the
//! lane's native stock-art tier, reporting the typed capability error
//! verbatim when a lane has no system art.
//!
//! Resolved rasters are written as 24-bit BMPs under the platform app-data
//! directory and displayed through `Image` widgets — the shared provider's
//! `StockIcon::to_bmp` bridge — so the native entries show the pixels the
//! provider actually produced, never a hand-drawn placeholder.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use native_gui_rs::{
    Backend, ContainerDirection, GuiError, GuiResult, IconRole, IconSize, StockIcon, ThemeMode, Ui,
    UiEvent, WidgetId, WidgetKind,
};

/// Sibling temp path used for atomic commits: `<file name>.tmp`, so the
/// rename that publishes the file stays in the same directory
/// (PERSIST-002, B-516).
fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tmp");
    PathBuf::from(name)
}

/// Atomically writes `bytes` to `path`: a sibling `.tmp` file is written
/// first and renamed over the target, so a failure or panic mid-write can
/// never corrupt an existing file (PERSIST-002, B-516). The temp file is
/// cleaned up on every failure path.
fn write_bmp_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temporary = temp_sibling(path);
    if let Err(error) = std::fs::write(&temporary, bytes) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    match std::fs::rename(&temporary, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = std::fs::remove_file(&temporary);
            Err(error)
        }
    }
}

/// DPI scale used for the preview rasters: small resolves to 32 px and large
/// to 64 px, so the capture shows real scale-factor output instead of a
/// stretched bitmap.
pub const PREVIEW_SCALE: u32 = 2;

/// Roles shown as preview rows (small + large DPI variants each).
pub const PREVIEW_ROLES: [(IconRole, &str); 10] = [
    (IconRole::New, "New document"),
    (IconRole::Open, "Open"),
    (IconRole::Save, "Save"),
    (IconRole::Delete, "Delete"),
    (IconRole::Search, "Search"),
    (IconRole::Preferences, "Preferences"),
    (IconRole::Warning, "Warning"),
    (IconRole::Error, "Error"),
    (IconRole::NavigateBack, "Navigate back"),
    (IconRole::NavigateForward, "Navigate forward"),
];

/// Roles probed through the lane's native tier, in probe order: the roles
/// Win32 resolves through shell stock icons plus `Question` (the legacy
/// resource path) and the two batch-2 navigation roles.
pub const NATIVE_ROLES: [IconRole; 10] = [
    IconRole::Application,
    IconRole::Folder,
    IconRole::File,
    IconRole::Delete,
    IconRole::Search,
    IconRole::Preferences,
    IconRole::Information,
    IconRole::Warning,
    IconRole::Error,
    IconRole::Question,
];

/// One preview row: a role with its small/large variant widgets.
#[derive(Debug, Clone, Copy)]
pub struct PreviewRow {
    pub role: IconRole,
    pub label: WidgetId,
    pub small: WidgetId,
    pub large: WidgetId,
    pub caption: WidgetId,
}

/// One native-tier probe row.
#[derive(Debug, Clone, Copy)]
pub struct NativeRow {
    pub role: IconRole,
    pub label: WidgetId,
    pub image: WidgetId,
    pub status: WidgetId,
}

/// Widgets created by [`ArtprovDemo::build`].
#[derive(Debug, Clone)]
pub struct ArtprovWidgets {
    pub window: WidgetId,
    pub heading: WidgetId,
    pub subtitle: WidgetId,
    pub light_button: WidgetId,
    pub dark_button: WidgetId,
    pub mode_label: WidgetId,
    pub previews: Vec<PreviewRow>,
    pub native_heading: WidgetId,
    pub native: Vec<NativeRow>,
    pub status: WidgetId,
}

/// Stock-art walkthrough state shared by the native and headless entries.
pub struct ArtprovDemo {
    pub widgets: ArtprovWidgets,
    /// Theme mode the previews were last resolved for.
    pub resolved_mode: ThemeMode,
    /// Directory the preview BMPs are written to.
    pub art_dir: PathBuf,
    /// Portable rasters resolved by the last render (role/size/scale/mode).
    pub resolved: Vec<StockIcon>,
    /// One status line per native probe, in probe order.
    pub native_lines: Vec<String>,
    /// Files written by the last render.
    pub written: Vec<PathBuf>,
    /// Widget updates applied by the last render (0 when nothing changed).
    pub last_updates: usize,
    dirty: bool,
}

impl ArtprovDemo {
    /// Builds the demo window on `ui` and returns its state.
    pub fn build<B: Backend>(ui: &mut Ui<B>) -> GuiResult<Self> {
        let window = ui.create(
            WidgetKind::Window,
            Some("Stock art & icon provider — role / DPI / theme resolution (CAP-004d)"),
        )?;
        ui.set_size(window, 1120, 820)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_scroll(root, true, false)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.attach(window, root)?;

        let art_dir = ui.app_data_dir()?.join("native-gui-rs").join("artprov");
        std::fs::create_dir_all(&art_dir)
            .map_err(|error| GuiError::Backend(format!("cannot create art dir: {error}")))?;

        let heading = ui.create(
            WidgetKind::Label,
            Some(&format!(
                "Portable stock art: {} roles x 2 DPI variants x light/dark themes",
                IconRole::ALL.len()
            )),
        )?;
        ui.attach(root, heading)?;
        ui.set_position(heading, 20, 16)?;
        ui.set_min_size(heading, 1080, 22)?;

        let subtitle = ui.create(
            WidgetKind::Label,
            Some(
                "Previews are the provider's own rasters (small 32 px / large 64 px raster at 2x), written as BMP and shown through Image widgets.",
            ),
        )?;
        ui.attach(root, subtitle)?;
        ui.set_position(subtitle, 20, 40)?;
        ui.set_min_size(subtitle, 1080, 20)?;

        let light_button = ui.create(WidgetKind::Button, Some("Light theme"))?;
        ui.attach(root, light_button)?;
        ui.set_position(light_button, 20, 68)?;
        ui.set_min_size(light_button, 120, 30)?;
        ui.set_tooltip(
            light_button,
            "Re-resolve every preview with the light palette",
        )?;

        let dark_button = ui.create(WidgetKind::Button, Some("Dark theme"))?;
        ui.attach(root, dark_button)?;
        ui.set_position(dark_button, 150, 68)?;
        ui.set_min_size(dark_button, 120, 30)?;
        ui.set_tooltip(
            dark_button,
            "Re-resolve every preview with the dark palette",
        )?;

        let mode_label = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(root, mode_label)?;
        ui.set_position(mode_label, 290, 74)?;
        ui.set_min_size(mode_label, 810, 20)?;

        let mut previews = Vec::with_capacity(PREVIEW_ROLES.len());
        for (index, (role, title)) in PREVIEW_ROLES.iter().enumerate() {
            let x = 20 + (index as i32 % 2) * 480;
            let y = 106 + (index as i32 / 2) * 96;

            let label = ui.create(
                WidgetKind::Label,
                Some(&format!("{title}  ({})", role.as_str())),
            )?;
            ui.attach(root, label)?;
            ui.set_position(label, x, y)?;
            ui.set_min_size(label, 300, 18)?;

            let small = ui.create(WidgetKind::Image, None)?;
            ui.attach(root, small)?;
            ui.set_position(small, x, y + 22)?;
            ui.set_size(small, 32, 32)?;
            ui.set_tooltip(small, "Small variant at 2x (32 px raster)")?;

            let large = ui.create(WidgetKind::Image, None)?;
            ui.attach(root, large)?;
            ui.set_position(large, x + 44, y + 22)?;
            ui.set_size(large, 64, 64)?;
            ui.set_tooltip(large, "Large variant at 2x (64 px raster)")?;

            let caption = ui.create(WidgetKind::Label, Some(""))?;
            ui.attach(root, caption)?;
            ui.set_position(caption, x + 122, y + 38)?;
            ui.set_min_size(caption, 330, 20)?;

            previews.push(PreviewRow {
                role: *role,
                label,
                small,
                large,
                caption,
            });
        }

        let native_heading = ui.create(
            WidgetKind::Label,
            Some("Native tier: OS stock art where the lane provides it, typed UnsupportedCapability otherwise"),
        )?;
        ui.attach(root, native_heading)?;
        ui.set_position(native_heading, 20, 584)?;
        ui.set_min_size(native_heading, 1080, 18)?;

        let mut native = Vec::with_capacity(NATIVE_ROLES.len());
        for (index, role) in NATIVE_ROLES.iter().enumerate() {
            // Two probe columns so the extended role set fits the window.
            let x = 20 + (index % 2) as i32 * 540;
            let y = 608 + (index / 2) as i32 * 34;

            let label = ui.create(
                WidgetKind::Label,
                Some(&format!("{} (large)", role.as_str())),
            )?;
            ui.attach(root, label)?;
            ui.set_position(label, x, y)?;
            ui.set_min_size(label, 132, 20)?;

            let image = ui.create(WidgetKind::Image, None)?;
            ui.attach(root, image)?;
            ui.set_position(image, x + 136, y - 6)?;
            ui.set_size(image, 32, 32)?;

            let status = ui.create(WidgetKind::TextArea, Some(""))?;
            ui.attach(root, status)?;
            ui.set_position(status, x + 174, y)?;
            ui.set_min_size(status, 350, 20)?;

            native.push(NativeRow {
                role: *role,
                label,
                image,
                status,
            });
        }

        let status = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(root, status)?;
        ui.set_position(status, 20, 772)?;
        ui.set_min_size(status, 1080, 20)?;
        ui.set_layout_root(window)?;

        Ok(Self {
            widgets: ArtprovWidgets {
                window,
                heading,
                subtitle,
                light_button,
                dark_button,
                mode_label,
                previews,
                native_heading,
                native,
                status,
            },
            resolved_mode: ui.theme_mode(),
            art_dir,
            resolved: Vec::new(),
            native_lines: Vec::new(),
            written: Vec::new(),
            last_updates: 0,
            dirty: true,
        })
    }

    /// Switches the demo theme through the shared `Ui` API.
    pub fn set_mode<B: Backend>(&mut self, ui: &mut Ui<B>, mode: ThemeMode) -> GuiResult<()> {
        ui.set_theme_mode(mode)?;
        self.dirty = true;
        Ok(())
    }

    /// Applies a UI event to the demo state (returns `true` when it used it).
    pub fn on_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: &UiEvent) -> GuiResult<bool> {
        if let UiEvent::Clicked { widget_id } = event {
            if *widget_id == self.widgets.light_button {
                self.set_mode(ui, ThemeMode::Light)?;
                return Ok(true);
            }
            if *widget_id == self.widgets.dark_button {
                self.set_mode(ui, ThemeMode::Dark)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Resolves the previews for the active theme and repaints the widgets.
    ///
    /// Mutation-driven: a render without changes writes no files and touches
    /// no widgets, so the event loop can call it every frame (mirrors the
    /// todo-board contract).
    pub fn render<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<usize> {
        let mode = ui.theme_mode();
        if !self.dirty && mode == self.resolved_mode {
            self.last_updates = 0;
            return Ok(0);
        }

        let background = ui.theme().colors.surface;
        let mut updates = 0;

        self.resolved.clear();
        self.written.clear();
        let mut preview_updates = Vec::new();
        let preview_rows = self.widgets.previews.clone();
        for row in &preview_rows {
            let small = ui.stock_icon_at_scale(row.role, IconSize::Small, PREVIEW_SCALE);
            let large = ui.stock_icon_at_scale(row.role, IconSize::Large, PREVIEW_SCALE);
            let small_path = self.write_icon(&small, background, "portable")?;
            let large_path = self.write_icon(&large, background, "portable")?;
            preview_updates.push((row.small, small_path, row.large, large_path, row.caption));
            self.resolved.push(small);
            self.resolved.push(large);
        }

        for (small, small_path, large, large_path, caption) in preview_updates {
            ui.set_image_source(small, &path_string(&small_path))?;
            ui.set_image_source(large, &path_string(&large_path))?;
            ui.set_text(
                caption,
                &format!(
                    "small {} px / large {} px at {}x ({})",
                    IconSize::Small.pixels() * PREVIEW_SCALE,
                    IconSize::Large.pixels() * PREVIEW_SCALE,
                    PREVIEW_SCALE,
                    mode.as_str()
                ),
            )?;
            updates += 3;
        }

        self.native_lines.clear();
        let mut native_updates = Vec::new();
        let native_rows = self.widgets.native.clone();
        for row in &native_rows {
            let (line, path) = match ui.native_stock_icon(row.role, IconSize::Large) {
                Ok(icon) => {
                    let path = self.write_icon(&icon, background, "native")?;
                    (
                        format!(
                            "native · {}×{} px raster · {} · source={}",
                            icon.width,
                            icon.height,
                            icon.role.as_str(),
                            icon.source.as_str()
                        ),
                        Some(path),
                    )
                }
                Err(GuiError::UnsupportedCapability(message)) => {
                    (format!("UnsupportedCapability: {message}"), None)
                }
                Err(other) => (format!("error: {other}"), None),
            };
            self.native_lines.push(line);
            native_updates.push((row.image, row.status, path));
        }

        for (index, (image, status, path)) in native_updates.iter().enumerate() {
            match path {
                Some(path) => {
                    ui.set_image_source(*image, &path_string(path))?;
                    ui.show(*image)?;
                }
                None => {
                    ui.hide(*image)?;
                }
            }
            let line = self.native_lines.get(index).cloned().unwrap_or_default();
            ui.set_text(*status, &line)?;
            updates += 2;
        }

        let capabilities = ui.art_capabilities();
        ui.set_text(
            self.widgets.mode_label,
            &format!(
                "Active theme: {} · previews re-resolve per mode; native tier: {}",
                mode.as_str(),
                if capabilities.native_icons {
                    "system art available"
                } else {
                    "no native art (portable renderer only)"
                }
            ),
        )?;
        ui.set_text(
            self.widgets.status,
            &format!(
                "{} roles · {} DPI variants · 2 themes · {} portable rasters written · native: icons={} dpi={} theme={}",
                IconRole::ALL.len(),
                IconSize::ALL.len(),
                self.resolved.len(),
                capabilities.native_icons,
                capabilities.dpi_variants,
                capabilities.theme_aware
            ),
        )?;
        updates += 2;

        self.resolved_mode = mode;
        self.dirty = false;
        self.last_updates = updates;
        Ok(updates)
    }

    /// Writes one resolved raster as a BMP; returns the file path.
    fn write_icon(
        &mut self,
        icon: &StockIcon,
        background: native_gui_rs::Color,
        tier: &str,
    ) -> GuiResult<PathBuf> {
        let path = self.art_dir.join(format!(
            "{tier}_{}_{}_{}_{}x.bmp",
            icon.role.as_str(),
            icon.size.as_str(),
            icon.mode.as_str(),
            icon.scale
        ));
        write_bmp_atomic(&path, &icon.to_bmp(background))
            .map_err(|error| GuiError::Backend(format!("cannot write {path:?}: {error}")))?;
        self.written.push(path.clone());
        Ok(path)
    }
}

/// `Ui::set_image_source` takes a `&str`; the provider always writes UTF-8
/// paths under the app-data directory.
fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("ngrs_artprov_{nanos}_{name}"))
    }

    /// PERSIST-002 (B-516): a failed write must leave the pre-existing file
    /// intact and must not leave the partial temp file behind.
    #[test]
    fn atomic_write_preserves_the_existing_file_on_failure() {
        let path = temp_path("icon.bmp");
        std::fs::write(&path, b"old bytes").unwrap();

        // Block the atomic temp slot with a directory so the write fails
        // before the rename could touch the target.
        let temporary = temp_sibling(&path);
        std::fs::create_dir(&temporary).unwrap();
        assert!(write_bmp_atomic(&path, b"new bytes").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old bytes");

        std::fs::remove_dir(&temporary).unwrap();
        write_bmp_atomic(&path, b"new bytes").expect("unblocked write");
        assert_eq!(std::fs::read(&path).unwrap(), b"new bytes");
        assert!(
            !temporary.exists(),
            "no temp file survives a successful write"
        );
        let _ = std::fs::remove_file(&path);
    }
}
