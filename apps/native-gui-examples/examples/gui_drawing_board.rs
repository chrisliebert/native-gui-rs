//! Native paint application shell (PA-101b / B-273).
//!
//! MS Paint-style editor built on the shared API: a toolbar with tools, brush
//! size and a palette; a `Canvas` that displays the document through
//! `Ui::set_canvas_surface`; pointer painting mapped to image pixels; menus,
//! shortcuts, and a status line. The pixel engine lives in
//! `examples/common/paint_core.rs` (PA-100) and the command layer — shortcut
//! map, save decisions, shell text, refresh policy, close guard — in
//! `examples/common/paint_shell_core.rs` (PA-101e), so this shell stays a
//! thin renderer; design: `docs/prds/prd-paint-app.md`.
//!
//! Smoke self-demo (used by verification and CI):
//! - `NATIVE_GUI_PAINT_SELF_DEMO=<image>` opens the image and draws a red diagonal.
//! - `NATIVE_GUI_PAINT_SELF_SAVE=<out.(png|jpg)>` saves the edited document.
//! - `NATIVE_GUI_DRAWING_BOARD_AUTOCLOSE_MS=<ms>` closes the window automatically; the
//!   shared `NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS` fallback works too (B-442).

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

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
// Shared TUI helper has explicit cross-platform early returns.
#[allow(clippy::needless_return)]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/drawing_board_core.rs"]
mod paint_core;

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/drawing_board_shell_core.rs"]
mod paint_shell_core;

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
#[path = "common/showcase_editors.rs"]
mod showcase_editors;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn showcase_drawing_board_app() -> showcase_editors::DrawingBoardApp {
    showcase_editors::PaintApp {
        doc: showcase_editors::paint_core::PaintDocument::new(1, 1).expect("dummy doc"),
        window: WidgetId(0),
        canvas: WidgetId(0),
        status: WidgetId(0),
        size_spin: WidgetId(0),
        tool_buttons: Vec::new(),
        palette_buttons: Vec::new(),
        color_picker: WidgetId(0),
        open_chooser: WidgetId(0),
        save_as_window: WidgetId(0),
        save_as_input: WidgetId(0),
        save_as_save: WidgetId(0),
        save_as_cancel: WidgetId(0),
        item_new: MenuItemId(0),
        item_open: MenuItemId(0),
        item_save: MenuItemId(0),
        item_save_as: MenuItemId(0),
        item_undo: MenuItemId(0),
        item_redo: MenuItemId(0),
        item_clear: MenuItemId(0),
        item_about: MenuItemId(0),
        item_exit: MenuItemId(0),
        should_exit: false,
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
impl<B: Backend> native_gui::app::App<B> for showcase_editors::DrawingBoardApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let built = Self::build(ui, showcase_editors::sample_paint_document())?;
        *self = built;
        Ok(self.window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<native_gui::app::AppFlow> {
        self.handle_event(ui, event)?;
        if self.should_exit {
            Ok(native_gui::app::AppFlow::Exit)
        } else {
            Ok(native_gui::app::AppFlow::Continue)
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::path::Path;

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    Backend, Color, ContainerDirection, ContainerWrap, FileChooserMode, GuiResult, IconRole,
    MenuItemId, Ui, WidgetId, WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{CanvasSurface, ColorDialogData, Rgba, UiEvent};

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use paint_core::{PaintDocument, PaintTool};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use paint_shell_core::{CloseIntent, KeyAction};

/// Menu item handles captured at creation; compared in the event loop.
#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
struct MenuItems {
    new: MenuItemId,
    open: MenuItemId,
    save: MenuItemId,
    save_as: MenuItemId,
    undo: MenuItemId,
    redo: MenuItemId,
    clear: MenuItemId,
    about: MenuItemId,
    tools: Vec<(MenuItemId, PaintTool)>,
}

/// Widgets of the Save As prompt (GH-056). The window is created once and
/// shown/hidden on demand, the same portable lifecycle the file manager
/// dialog uses.
#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
struct SaveAsPrompt {
    window: WidgetId,
    input: WidgetId,
    message: WidgetId,
    save: WidgetId,
    cancel: WidgetId,
    /// Hidden native save chooser; the typed prompt is the fallback when a
    /// backend cannot open it.
    chooser: WidgetId,
}

/// Creates (but keeps hidden) the Save As prompt window.
#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn build_save_as_prompt<B: Backend>(
    ui: &mut Ui<B>,
    chooser_parent: WidgetId,
) -> GuiResult<SaveAsPrompt> {
    let window = ui.create(WidgetKind::Window, Some("Save As"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    let message = ui.create(WidgetKind::Label, Some("Save to (path or file name):"))?;
    let input = ui.create(WidgetKind::TextInput, None)?;
    let buttons = ui.create(WidgetKind::Container, None)?;
    let save = ui.create(WidgetKind::Button, Some("Save"))?;
    let cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
    let _ = ui.set_icon(save, Some(IconRole::Save));
    let _ = ui.set_icon(cancel, Some(IconRole::Close));
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.set_container_direction(buttons, ContainerDirection::Horizontal)?;
    ui.attach(window, container)?;
    ui.attach(container, message)?;
    ui.attach(container, input)?;
    ui.attach(container, buttons)?;
    ui.attach(buttons, save)?;
    ui.attach(buttons, cancel)?;
    ui.set_size(window, 460, 220)?;
    ui.add_layout_root(window)?;
    let _ = ui.compute_layout(window, 460.0, 220.0);
    let _ = ui.set_tooltip(input, "Target file name; .png or .jpg selects the format");
    let _ = ui.set_accessible_name(message, "Save As prompt");
    let _ = ui.set_accessible_name(input, "Save As file name");
    let chooser = ui.create(WidgetKind::FileChooserDialog, Some("Save As"))?;
    ui.set_file_chooser_mode(chooser, FileChooserMode::SaveFile)?;
    ui.attach(chooser_parent, chooser)?;
    ui.hide(chooser)?;
    ui.hide(window)?;
    Ok(SaveAsPrompt {
        window,
        input,
        message,
        save,
        cancel,
        chooser,
    })
}

/// Shows the prompt prefilled with the document's own path, or the
/// documented app-data fallback for untitled documents, so the suggested
/// target is directly usable (`Ctrl+Shift+S`).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn show_save_as_prompt<B: Backend>(
    ui: &mut Ui<B>,
    prompt: &SaveAsPrompt,
    doc: &PaintDocument,
) -> GuiResult<()> {
    let app_data_dir = ui.app_data_dir().ok();
    let prefill = match doc.path() {
        Some(path) => path.display().to_string(),
        None => paint_shell_core::save_path(doc, app_data_dir.as_deref())
            .display()
            .to_string(),
    };
    ui.set_text(prompt.input, &prefill)?;
    ui.show(prompt.window)
}

/// Opens the native save chooser, falling back to the typed prompt.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn request_save_as<B: Backend>(
    ui: &mut Ui<B>,
    prompt: &SaveAsPrompt,
    doc: &PaintDocument,
) -> GuiResult<()> {
    if ui.activate(prompt.chooser).is_ok() {
        return Ok(());
    }
    show_save_as_prompt(ui, prompt, doc)
}

/// Applies the prompt: a valid path saves and hides the prompt, an empty or
/// failing path keeps it open so the user can correct the name (GH-056).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn confirm_save_as<B: Backend>(
    ui: &mut Ui<B>,
    prompt: &SaveAsPrompt,
    status: WidgetId,
    window: WidgetId,
    doc: &mut PaintDocument,
    input: &str,
) {
    let outcome = paint_shell_core::save_as(doc, input);
    if matches!(&outcome, paint_shell_core::SaveAsOutcome::Saved { .. }) {
        let _ = ui.hide(prompt.window);
        let (title, _) = paint_shell_core::shell_texts(doc);
        let _ = ui.set_text(window, &title);
    }
    let _ = ui.set_text(status, &outcome.status_message());
}

/// `Ctrl+S` and the Save menu share this path (GH-056): save over the
/// opened file, or ask for a path when the document is untitled.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn perform_save<B: Backend>(
    ui: &mut Ui<B>,
    doc: &mut PaintDocument,
    window: WidgetId,
    status: WidgetId,
    prompt: &SaveAsPrompt,
) {
    match paint_shell_core::save_shortcut(doc) {
        Some(path) => {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match paint_shell_core::save_document(doc, &path) {
                Ok(()) => {
                    let (title, _) = paint_shell_core::shell_texts(doc);
                    let _ = ui.set_text(window, &title);
                    let _ = ui.set_text(
                        status,
                        &format!("Saved {}", paint_shell_core::suggested_save_name(doc)),
                    );
                }
                Err(error) => {
                    let _ = ui.set_text(status, &format!("Save failed: {error}"));
                }
            }
        }
        // An untitled document asks for a path instead of silently writing
        // to the app-data fallback (PRD section 5.5).
        None => {
            if let Err(error) = request_save_as(ui, prompt, doc) {
                let _ = ui.set_text(status, &format!("Save As unavailable: {error}"));
            }
        }
    }
}

/// `Ctrl+Shift+S` and the Save As menu item share this path: always ask.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn perform_save_as<B: Backend>(
    ui: &mut Ui<B>,
    prompt: &SaveAsPrompt,
    doc: &PaintDocument,
    status: WidgetId,
) {
    if let Err(error) = request_save_as(ui, prompt, doc) {
        let _ = ui.set_text(status, &format!("Save As unavailable: {error}"));
    }
}

/// Synchronizes the canvas widget size and minimum size to the document's dimensions.
#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn sync_canvas_dimensions<B: Backend>(ui: &mut Ui<B>, canvas: WidgetId, doc: &PaintDocument) {
    let (w, h) = (doc.width() as i32, doc.height() as i32);
    let _ = ui.set_size(canvas, w, h);
    let _ = ui.set_min_size(canvas, w, h);
}

/// Opens `path` as the document through the shared load path (File > Open
/// and image drops): on success the canvas is resized and repainted; a
/// decode failure keeps the current document and reports in the status bar.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn open_document<B: Backend>(
    ui: &mut Ui<B>,
    canvas: WidgetId,
    status: WidgetId,
    doc: &mut PaintDocument,
    path: &Path,
) -> bool {
    match PaintDocument::open(path) {
        Ok(loaded) => {
            *doc = loaded;
            sync_canvas_dimensions(ui, canvas, doc);
            let _ = apply_surface(ui, canvas, doc);
            true
        }
        Err(error) => {
            let _ = ui.set_text(status, &format!("Open failed: {error}"));
            false
        }
    }
}

/// Publishes the document's pixels as the canvas surface.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn apply_surface<B: Backend>(
    ui: &mut Ui<B>,
    canvas: WidgetId,
    doc: &PaintDocument,
) -> Result<(), String> {
    let surface = CanvasSurface::from_rgba(doc.width(), doc.height(), {
        let mut image = doc.composited_image();
        let bounds = doc
            .text_edit_bounds()
            .or_else(|| doc.selected_text().map(|t| t.bounds()))
            .or_else(|| doc.selection().rect());
        if let Some(r) = bounds {
            for x in r.x..r.right() {
                image.set_pixel(x, r.y, [0, 100, 255, 255]);
                image.set_pixel(x, r.bottom() - 1, [0, 100, 255, 255]);
            }
            for y in r.y..r.bottom() {
                image.set_pixel(r.x, y, [0, 100, 255, 255]);
                image.set_pixel(r.right() - 1, y, [0, 100, 255, 255]);
            }
        }
        // Display-only checkerboard: never encoded into the document/export.
        let mut pixels = image.pixels().to_vec();
        for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = index as u32 % doc.width();
            let y = index as u32 / doc.width();
            let bg = if (x / 8 + y / 8).is_multiple_of(2) {
                220u32
            } else {
                175u32
            };
            let alpha = pixel[3] as u32;
            for channel in &mut pixel[..3] {
                *channel = ((*channel as u32 * alpha + bg * (255 - alpha)) / 255) as u8;
            }
            pixel[3] = 255;
        }
        pixels
    })
    .map_err(|error| error.to_string())?;
    ui.set_canvas_surface(canvas, &surface)
        .map_err(|error| error.to_string())
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
fn main() {
    native_main();
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
fn main() {
    native_main();
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn main() {
    native_main();
}

// Web and TUI reuse the same builder. The TUI arm excludes the desktop
// backends so it cannot define a second `main` when both selectors are on.
#[cfg(any(
    all(target_arch = "wasm32", feature = "web-backend"),
    all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ),
))]
fn main() {
    native_main();
}

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
struct DrawingBoardShell {
    window: WidgetId,
    #[cfg_attr(not(test), allow(dead_code))]
    root: WidgetId,
    #[cfg_attr(not(test), allow(dead_code))]
    toolbar: WidgetId,
    #[cfg_attr(not(test), allow(dead_code))]
    palette_row: WidgetId,
    #[cfg_attr(not(test), allow(dead_code))]
    scroll: WidgetId,
    canvas: WidgetId,
    #[cfg_attr(not(test), allow(dead_code))]
    status_bar: WidgetId,
    status: WidgetId,
    menu_items: MenuItems,
    crop_item: MenuItemId,
    resize_item: MenuItemId,
    cw_item: MenuItemId,
    ccw_item: MenuItemId,
    half_item: MenuItemId,
    font_item: MenuItemId,
    transparent_item: MenuItemId,
    clear_alpha_item: MenuItemId,
    import_item: MenuItemId,
    export_item: MenuItemId,
    item_exit: MenuItemId,
    btn_new: WidgetId,
    btn_save: WidgetId,
    btn_undo: WidgetId,
    btn_redo: WidgetId,
    btn_clear: WidgetId,
    tool_buttons: Vec<(WidgetId, PaintTool)>,
    #[cfg_attr(not(test), allow(dead_code))]
    size_label: WidgetId,
    size_spin: WidgetId,
    #[cfg_attr(not(test), allow(dead_code))]
    opacity_label: WidgetId,
    opacity_spin: WidgetId,
    palette_buttons: Vec<(WidgetId, Color)>,
    current_swatch: WidgetId,
    color_picker: WidgetId,
    open_chooser: WidgetId,
    prompt: SaveAsPrompt,
    extra_prompt: SaveAsPrompt,
    import_chooser: WidgetId,
    font_dialog: Option<WidgetId>,
}

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn build_drawing_board_shell<B: Backend>(ui: &mut Ui<B>, doc: &PaintDocument) -> DrawingBoardShell {
    // Window and root column.
    // B-1462: Root column is strictly non-scrolling so window decorations (toolbar and status)
    // is never scrolled off-screen when interacting with the canvas.
    let window = ui
        .create(WidgetKind::Window, Some("Drawing Board"))
        .expect("window should be created");
    ui.set_size(window, 1280, 780).expect("window size");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root direction");
    ui.set_size(root, 1280, 780).expect("root size");
    ui.set_container_scroll(root, false, false)
        .expect("root non-scrolling");
    ui.attach(window, root).expect("attach root");
    ui.set_flex_grow(root, 1.0).expect("root grows");

    // Menu bar.
    let menu_bar = ui.create_menu().expect("menu bar");
    let file_menu = ui.add_submenu(menu_bar, "File").expect("file menu");
    let item_new = ui
        .add_menu_item_with_shortcut(file_menu, "New", Some("Ctrl+N"))
        .expect("new item");
    let item_open = ui
        .add_menu_item_with_shortcut(file_menu, "Open Image…", Some("Ctrl+O"))
        .expect("open item");
    let item_save = ui
        .add_menu_item_with_shortcut(file_menu, "Save", Some("Ctrl+S"))
        .expect("save item");
    let item_save_as = ui
        .add_menu_item_with_shortcut(file_menu, "Save As…", Some("Ctrl+Shift+S"))
        .expect("save as item");
    let item_exit = ui.add_menu_item(file_menu, "Exit").expect("exit item");
    let edit_menu = ui.add_submenu(menu_bar, "Edit").expect("edit menu");
    let item_undo = ui
        .add_menu_item_with_shortcut(edit_menu, "Undo", Some("Ctrl+Z"))
        .expect("undo item");
    let item_redo = ui
        .add_menu_item_with_shortcut(edit_menu, "Redo", Some("Ctrl+Y"))
        .expect("redo item");
    let item_clear = ui.add_menu_item(edit_menu, "Clear").expect("clear item");

    let tools_menu = ui.add_submenu(menu_bar, "Tools").expect("tools menu");
    let mut tool_menu_items = Vec::new();
    for tool in PaintTool::all() {
        let shortcut = match tool {
            PaintTool::Pencil => Some("Ctrl+1"),
            PaintTool::Line => Some("Ctrl+2"),
            PaintTool::Rectangle => Some("Ctrl+3"),
            PaintTool::Ellipse => Some("Ctrl+4"),
            PaintTool::Eraser => Some("Ctrl+5"),
            PaintTool::FloodFill => Some("Ctrl+6"),
            _ => None,
        };
        let item = ui
            .add_menu_item_with_shortcut(tools_menu, tool.label(), shortcut)
            .expect("tool item");
        tool_menu_items.push((item, tool));
    }

    let image_menu = ui.add_submenu(menu_bar, "Image").expect("image menu");
    let crop_item = ui
        .add_menu_item(image_menu, "Crop to selection")
        .expect("crop");
    let resize_item = ui.add_menu_item(image_menu, "Resize…").expect("resize");
    let cw_item = ui
        .add_menu_item(image_menu, "Rotate 90° clockwise")
        .expect("rotate");
    let ccw_item = ui
        .add_menu_item(image_menu, "Rotate 90° counterclockwise")
        .expect("rotate");
    let half_item = ui.add_menu_item(image_menu, "Rotate 180°").expect("rotate");
    let font_item = ui.add_menu_item(tools_menu, "Font…").expect("font");
    let transparent_item = ui
        .add_menu_item(file_menu, "New transparent canvas")
        .expect("transparent");
    let clear_alpha_item = ui
        .add_menu_item(image_menu, "Clear to transparent")
        .expect("clear alpha");
    let import_item = ui.add_menu_item(file_menu, "Import…").expect("import");
    let export_item = ui.add_menu_item(file_menu, "Export…").expect("export");
    let help_menu = ui.add_submenu(menu_bar, "Help").expect("help menu");
    let item_about = ui
        .add_menu_item(help_menu, "About Drawing Board")
        .expect("about item");
    ui.attach_menu_to_window(window, menu_bar)
        .expect("attach menu bar");
    let menu_items = MenuItems {
        new: item_new,
        open: item_open,
        save: item_save,
        save_as: item_save_as,
        undo: item_undo,
        redo: item_redo,
        clear: item_clear,
        about: item_about,
        tools: tool_menu_items,
    };

    // Toolbar: tools, brush size, open chooser.
    // B-1720: Enable wrapping so wider native controls (e.g. GTK4 Adwaita
    // buttons and horizontal GtkSpinButtons) flow onto a second line instead
    // of clipping "Open Image" past the right window edge at 1280 px.
    let toolbar = ui
        .create(WidgetKind::Container, None)
        .expect("toolbar should be created");
    ui.set_container_direction(toolbar, ContainerDirection::Horizontal)
        .expect("toolbar direction");
    ui.set_container_wrap(toolbar, ContainerWrap::Wrap)
        .expect("toolbar wrap");
    ui.set_container_gap(toolbar, 4).expect("toolbar gap");
    ui.set_min_size(toolbar, 0, 40).expect("toolbar size");
    ui.set_container_scroll(toolbar, false, false)
        .expect("toolbar non-scrolling");
    ui.attach(root, toolbar).expect("attach toolbar");

    // B-1335: pin floors so Win32 proportional shrink cannot clip icon+label
    // buttons ("Undo"/"Clear") or the Size caption ("Si…").
    let btn_new = ui
        .create(WidgetKind::Button, Some("New"))
        .expect("new button");
    ui.set_size(btn_new, 72, 30).expect("new size");
    ui.set_min_size(btn_new, 72, 30).expect("new min");
    ui.set_icon(btn_new, Some(IconRole::New)).expect("new icon");
    ui.attach(toolbar, btn_new).expect("attach new");

    let btn_save = ui
        .create(WidgetKind::Button, Some("Save"))
        .expect("save button");
    ui.set_size(btn_save, 80, 30).expect("save size");
    ui.set_min_size(btn_save, 80, 30).expect("save min");
    ui.set_icon(btn_save, Some(IconRole::Save))
        .expect("save icon");
    ui.attach(toolbar, btn_save).expect("attach save");

    let btn_undo = ui
        .create(WidgetKind::Button, Some("Undo"))
        .expect("undo button");
    ui.set_size(btn_undo, 88, 30).expect("undo size");
    ui.set_min_size(btn_undo, 88, 30).expect("undo min");
    ui.set_icon(btn_undo, Some(IconRole::Undo))
        .expect("undo icon");
    ui.attach(toolbar, btn_undo).expect("attach undo");

    let btn_redo = ui
        .create(WidgetKind::Button, Some("Redo"))
        .expect("redo button");
    ui.set_size(btn_redo, 88, 30).expect("redo size");
    ui.set_min_size(btn_redo, 88, 30).expect("redo min");
    ui.set_icon(btn_redo, Some(IconRole::Redo))
        .expect("redo icon");
    ui.attach(toolbar, btn_redo).expect("attach redo");

    let btn_clear = ui
        .create(WidgetKind::Button, Some("Clear"))
        .expect("clear button");
    ui.set_size(btn_clear, 88, 30).expect("clear size");
    ui.set_min_size(btn_clear, 88, 30).expect("clear min");
    ui.set_icon(btn_clear, Some(IconRole::Delete))
        .expect("clear icon");
    ui.attach(toolbar, btn_clear).expect("attach clear");

    // The palette gets its own row: 16 swatches plus the tool buttons, size
    // control, and chooser do not fit one 1100 px row, and overflowing flow
    // children shrink proportionally (which clipped the longest tool label).
    let palette_row = ui
        .create(WidgetKind::Container, None)
        .expect("palette row should be created");
    ui.set_container_direction(palette_row, ContainerDirection::Horizontal)
        .expect("palette row direction");
    ui.set_container_wrap(palette_row, ContainerWrap::Wrap)
        .expect("palette row wrap");
    ui.set_min_size(palette_row, 0, 32)
        .expect("palette row size");
    ui.set_container_scroll(palette_row, false, false)
        .expect("palette row non-scrolling");
    ui.attach(root, palette_row).expect("attach palette row");

    let mut tool_buttons: Vec<(WidgetId, PaintTool)> = Vec::new();
    for tool in PaintTool::all() {
        let button = ui
            .create(WidgetKind::Button, Some(tool.icon()))
            .expect("tool button");
        ui.set_size(button, 40, 30).expect("tool button size");
        ui.set_min_size(button, 40, 30).expect("tool button min");
        ui.set_tooltip(button, &format!("{} tool", tool.label()))
            .ok();
        ui.attach(toolbar, button).expect("attach tool button");
        tool_buttons.push((button, tool));
    }

    let size_label = ui
        .create(WidgetKind::Label, Some("Size"))
        .expect("size label");
    ui.set_size(size_label, 56, 30).expect("size label size");
    ui.set_min_size(size_label, 56, 30).expect("size label min");
    ui.attach(toolbar, size_label).expect("attach size label");
    let size_spin = ui.create(WidgetKind::SpinBox, None).expect("size spin");
    ui.set_range(size_spin, 1, 32).expect("size range");
    ui.set_value(size_spin, 3).expect("size value");
    ui.set_size(size_spin, 72, 30).expect("size spin size");
    ui.set_min_size(size_spin, 72, 30).expect("size spin min");
    ui.attach(toolbar, size_spin).expect("attach size spin");
    let opacity_label = ui
        .create(WidgetKind::Label, Some("Alpha:"))
        .expect("alpha label");
    let _ = ui.set_size(opacity_label, 48, 30);
    let _ = ui.set_min_size(opacity_label, 48, 30);
    let opacity_spin = ui.create(WidgetKind::SpinBox, None).expect("alpha spin");
    let _ = ui.set_range(opacity_spin, 0, 255);
    let _ = ui.set_value(opacity_spin, 255);
    let _ = ui.set_min_size(opacity_spin, 72, 30);
    let _ = ui.set_accessible_name(
        opacity_spin,
        "Primary color alpha (0 transparent, 255 opaque)",
    );
    let _ = ui.attach(toolbar, opacity_label);
    let _ = ui.attach(toolbar, opacity_spin);

    let mut palette_buttons: Vec<(WidgetId, Color)> = Vec::new();
    for (name, rgb) in paint_shell_core::PALETTE {
        let color = Color::rgb(rgb[0], rgb[1], rgb[2]);
        let swatch = ui
            .create(WidgetKind::Button, Some(""))
            .expect("palette swatch");
        ui.set_size(swatch, 26, 26).expect("swatch size");
        ui.set_background_color(swatch, color)
            .expect("swatch color");
        let _ = ui.set_accessible_name(swatch, name);
        ui.attach(palette_row, swatch).expect("attach swatch");
        palette_buttons.push((swatch, color));
    }

    // Active primary color preview swatch showing the actual selected color.
    let current_swatch = ui
        .create(WidgetKind::Button, Some(""))
        .expect("current color swatch");
    ui.set_size(current_swatch, 28, 28)
        .expect("current swatch size");
    ui.set_min_size(current_swatch, 28, 28)
        .expect("current swatch min");
    let init_p = doc.primary();
    let _ = ui.set_background_color(current_swatch, Color::rgb(init_p[0], init_p[1], init_p[2]));
    let _ = ui.set_tooltip(
        current_swatch,
        "Active primary color (click to open color picker dialog)",
    );
    let _ = ui.set_accessible_name(current_swatch, "Active primary color swatch");
    ui.attach(palette_row, current_swatch)
        .expect("attach current swatch");

    // Any other colour comes from the system colour panel (GtkColorDialog,
    // NSColorPanel, ChooseColor): a ColorDialog button after the swatches,
    // seeded with the current primary colour.
    let color_picker = ui
        .create(
            WidgetKind::ColorDialog,
            Some(paint_shell_core::MORE_COLORS_LABEL),
        )
        .expect("color picker");
    ui.set_size(color_picker, 128, 30)
        .expect("color picker size");
    ui.set_min_size(color_picker, 128, 30)
        .expect("color picker min");
    let _ = ui.set_tooltip(color_picker, "Choose any primary color");
    ui.attach(palette_row, color_picker)
        .expect("attach color picker");

    let open_chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Open Image"))
        .expect("file chooser");
    ui.set_size(open_chooser, 140, 30).expect("chooser size");
    ui.set_min_size(open_chooser, 140, 30).expect("chooser min");
    ui.set_icon(open_chooser, Some(IconRole::Open))
        .expect("open image icon");
    ui.attach(toolbar, open_chooser).expect("attach chooser");

    // Scrollable document area with the canvas.
    // B-1462: Only the inner document area scrolls. Toolbar and status remain outside
    // any scrolling container. The scroll container has a bounded minimum size
    // and flex_grow so the outer window never scrolls off the toolbar.
    let scroll = ui
        .create(WidgetKind::Container, None)
        .expect("scroll container");
    ui.set_container_scroll(scroll, true, true)
        .expect("scroll policy");
    ui.set_background_color(scroll, Color::rgb(0xEE, 0xEE, 0xEE))
        .expect("scroll background");
    ui.set_min_size(scroll, 200, 150).expect("scroll minimum");
    ui.set_flex_grow(scroll, 1.0).expect("scroll grows");
    ui.attach(root, scroll).expect("attach scroll");
    let canvas = ui
        .create(WidgetKind::Canvas, None)
        .expect("canvas should be created");
    sync_canvas_dimensions(ui, canvas, doc);
    ui.attach(scroll, canvas).expect("attach canvas");
    let _ = ui.set_accessible_name(canvas, "Drawing canvas");

    // B-1696: Wrap the status label in a dedicated non-scrolling horizontal
    // status bar container with horizontal/uniform padding so `"800x600 · ..."`
    // clears the bottom-left window edge/corner (`x >= 8`), while keeping
    // `scroll` full-bleed inside `root` and `status` outside any scrolling
    // container per B-1462.
    let status_bar = ui
        .create(WidgetKind::Container, None)
        .expect("status bar container");
    ui.set_container_direction(status_bar, ContainerDirection::Horizontal)
        .expect("status bar direction");
    ui.set_container_padding(status_bar, 8)
        .expect("status bar padding");
    ui.set_container_scroll(status_bar, false, false)
        .expect("status bar non-scrolling");
    ui.attach(root, status_bar).expect("attach status bar");

    let status = ui
        .create(WidgetKind::Label, Some(""))
        .expect("status label");
    ui.set_min_size(status, 0, 20).expect("status size");
    ui.set_flex_grow(status, 1.0).expect("status grows");
    ui.attach(status_bar, status).expect("attach status");

    // Save As prompt (GH-056): created once, shown by Ctrl+Shift+S / the
    // File menu, or by Ctrl+S while the document is untitled.
    let prompt = build_save_as_prompt(ui, toolbar).expect("save as prompt");
    // Portable typed fallback for dimensions and image paths; native pickers where supported.
    let extra_prompt = build_save_as_prompt(ui, toolbar).expect("image operation prompt");
    let _ = ui.set_text(extra_prompt.save, "Apply");
    let _ = ui.set_icon(extra_prompt.save, Some(IconRole::Play));
    let import_chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Import image"))
        .expect("import chooser");
    let _ = ui.set_file_chooser_mode(import_chooser, FileChooserMode::OpenFile);
    let _ = ui.attach(toolbar, import_chooser);
    let _ = ui.hide(import_chooser);
    let font_dialog = ui.create(WidgetKind::FontDialog, Some("Text font")).ok();
    if let Some(id) = font_dialog {
        let _ = ui.attach(window, id);
        let _ = ui.hide(id);
    }

    ui.set_layout_root(window).expect("layout root");

    DrawingBoardShell {
        window,
        root,
        toolbar,
        palette_row,
        scroll,
        canvas,
        status_bar,
        status,
        menu_items,
        crop_item,
        resize_item,
        cw_item,
        ccw_item,
        half_item,
        font_item,
        transparent_item,
        clear_alpha_item,
        import_item,
        export_item,
        item_exit,
        btn_new,
        btn_save,
        btn_undo,
        btn_redo,
        btn_clear,
        tool_buttons,
        size_label,
        size_spin,
        opacity_label,
        opacity_spin,
        palette_buttons,
        current_swatch,
        color_picker,
        open_chooser,
        prompt,
        extra_prompt,
        import_chooser,
        font_dialog,
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn native_main() {
    let tour = showcase_editors::drawing_board_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return;
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        let _ = platform_backend::run_app(
            "NativeGuiRsDrawingBoard",
            "Drawing Board",
            showcase::Showcased::from_env(showcase_drawing_board_app(), tour),
        );
        return;
    }

    let backend = platform_backend::make_backend("NativeGuiRsDrawingBoard")
        .expect("backend should be created");
    let mut ui = Ui::new(backend);
    let mut doc = PaintDocument::new(800, 600).expect("document should be created");
    doc.set_brush_size(3);

    let DrawingBoardShell {
        window,
        root: _,
        toolbar: _,
        palette_row: _,
        scroll: _,
        canvas,
        status_bar: _,
        status,
        menu_items,
        crop_item,
        resize_item,
        cw_item,
        ccw_item,
        half_item,
        font_item,
        transparent_item,
        clear_alpha_item,
        import_item,
        export_item,
        item_exit,
        btn_new,
        btn_save,
        btn_undo,
        btn_redo,
        btn_clear,
        tool_buttons,
        size_label: _,
        size_spin,
        opacity_label: _,
        opacity_spin,
        palette_buttons,
        current_swatch,
        color_picker,
        open_chooser,
        prompt,
        extra_prompt,
        import_chooser,
        font_dialog,
    } = build_drawing_board_shell(&mut ui, &doc);
    let mut extra_mode = 0u8;
    let mut extra_input = String::new();
    let mut text_drag: Option<(i32, i32)> = None;

    let mut save_as_input = String::new();

    // Primary colour the picker was last seeded with, so it re-seeds only
    // when a swatch, the eyedropper, or the picker itself changes it.
    let seeded_primary: std::cell::Cell<Option<[u8; 4]>> = std::cell::Cell::new(None);
    let sync_shell = |ui: &mut Ui<platform_backend::NativeBackend>, doc: &PaintDocument| {
        let primary = doc.primary();
        let _ = ui.set_background_color(
            current_swatch,
            Color::rgb(primary[0], primary[1], primary[2]),
        );
        if seeded_primary.get() != Some(primary) {
            let seed = ColorDialogData::new(Rgba::rgb(primary[0], primary[1], primary[2]));
            if ui.set_color_dialog_data(color_picker, seed).is_ok() {
                seeded_primary.set(Some(primary));
            }
        }
        let (title, status_text) = paint_shell_core::shell_texts(doc);
        let _ = ui.set_text(window, &title);
        let _ = ui.set_text(status, &status_text);
        // B-306: state-dependent menu items grey out instead of looking
        // actionable (typed unsupported on lanes without a mapping).
        let _ = ui.set_menu_item_enabled(menu_items.undo, doc.can_undo());
        let _ = ui.set_menu_item_enabled(menu_items.redo, doc.can_redo());
        let _ = ui.set_enabled(btn_undo, doc.can_undo());
        let _ = ui.set_enabled(btn_redo, doc.can_redo());
    };

    let report_surface_error = |ui: &mut Ui<platform_backend::NativeBackend>, error: String| {
        let _ = ui.set_text(status, &format!("Canvas display unavailable: {error}"));
    };

    // Self-demo for smoke runs: open, edit, and optionally save.
    if let Ok(path) = std::env::var("NATIVE_GUI_PAINT_SELF_DEMO") {
        match PaintDocument::open(Path::new(&path)) {
            Ok(loaded) => {
                doc = loaded;
                sync_canvas_dimensions(&mut ui, canvas, &doc);
            }
            Err(error) => eprintln!("[gui_paint] self-demo open failed: {error}"),
        }
        doc.set_primary([220, 30, 30, 255]);
        doc.set_tool(PaintTool::Line);
        doc.begin_stroke(8, 8);
        doc.stroke_to(doc.width() as i32 - 8, doc.height() as i32 - 8);
        let _ = doc.end_stroke();
    } else {
        // B-1152: Seed initial canvas with representative artwork showing multiple tools
        // (shapes, lines, brush strokes) and colors so screenshots and initial launches
        // show populated, meaningful content rather than a blank empty sheet.
        seed_representative_artwork(&mut doc);
    }
    match apply_surface(&mut ui, canvas, &doc) {
        Ok(()) => println!(
            "[gui_paint] canvas surface applied ({}×{})",
            doc.width(),
            doc.height()
        ),
        Err(error) => {
            println!("[gui_paint] canvas surface failed: {error}");
            report_surface_error(&mut ui, error);
        }
    }
    if let Ok(out) = std::env::var("NATIVE_GUI_PAINT_SELF_SAVE") {
        match paint_shell_core::save_document(&mut doc, Path::new(&out)) {
            Ok(()) => println!("[gui_paint] self-demo saved {out}"),
            Err(error) => println!("[gui_paint] self-demo save failed: {error}"),
        }
    }
    // Self-demo for the Save As prompt path (GH-056): shows the prompt with
    // its prefill, then submits the typed target so a smoke run covers the
    // whole prompt flow without user interaction.
    if let Ok(out) = std::env::var("NATIVE_GUI_PAINT_SELF_SAVE_AS") {
        if let Err(error) = show_save_as_prompt(&mut ui, &prompt, &doc) {
            println!("[gui_paint] self-demo save-as prompt failed: {error}");
        }
        confirm_save_as(&mut ui, &prompt, status, window, &mut doc, &out);
        println!("[gui_paint] self-demo save-as submitted {out}");
    }
    sync_shell(&mut ui, &doc);

    // GH-056: intercept close requests so unsaved changes get a confirmation;
    // lanes without interception keep closing directly (typed capability
    // error, no silent behavior change).
    if let Err(error) = ui.set_close_guard(window, true) {
        platform_backend::report_degraded(format!(
            "[gui_paint] close guard unavailable ({error}); closing discards unsaved changes"
        ));
    }
    let mut pending_close_token: Option<u64> = None;
    let mut pending_new_token: Option<u64> = None;
    let mut pending_new_canvas_token: Option<u64> = None;
    let mut pending_open_chooser_token: Option<u64> = None;
    let mut text_chars = paint_shell_core::TextCharFilter::default();
    // A dropped image waiting on the unsaved-changes confirmation.
    let mut pending_drop_open: Option<(u64, std::path::PathBuf)> = None;

    // Drop an image file (Explorer/Finder/Nautilus) onto the window or the
    // canvas to open it. Lanes without shell file drops refuse with a typed
    // error; the app keeps working through File > Open.
    for target in [window, canvas] {
        if let Err(error) = ui.set_file_drop_target(target, true) {
            platform_backend::report_degraded(format!(
                "[gui_paint] image drops unavailable ({error}); use File > Open"
            ));
            break;
        }
    }

    ui.show(window).expect("show should succeed");

    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    let mut running = true;
    let mut last_pointer = (0i32, 0i32);

    while running {
        while let Ok(Some(event)) = ui.poll_event() {
            match event {
                UiEvent::ValueChanged { widget_id, value } if widget_id == opacity_spin => {
                    let mut color = doc.primary();
                    color[3] = value.clamp(0, 255) as u8;
                    doc.set_primary(color);
                }
                UiEvent::MenuItemSelected { item_id, .. }
                    if item_id == transparent_item || item_id == clear_alpha_item =>
                {
                    if item_id == transparent_item {
                        if pending_new_token.is_some() || pending_close_token.is_some() {
                            continue;
                        }
                        if paint_shell_core::close_intent(&doc) == CloseIntent::Confirm {
                            match ui.show_confirm_dialog(
                                "Unsaved changes",
                                "Create a transparent canvas and discard the unsaved changes?",
                            ) {
                                Ok(token) => pending_new_token = Some(token),
                                Err(error) => {
                                    let _ = ui
                                        .set_text(status, &format!("New canvas blocked: {error}"));
                                }
                            }
                        } else {
                            let _ = paint_shell_core::new_transparent_canvas(&mut doc, false);
                        }
                    } else {
                        let _ = doc.clear_transparent();
                    }
                    let _ = apply_surface(&mut ui, canvas, &doc);
                    sync_shell(&mut ui, &doc);
                }
                UiEvent::FontSelected {
                    widget_id,
                    selection: Some((font, _)),
                } if Some(widget_id) == font_dialog => {
                    doc.apply_font(&font);
                    let _ = apply_surface(&mut ui, canvas, &doc);
                }
                UiEvent::TextChanged { widget_id, text } if widget_id == extra_prompt.input => {
                    extra_input = text;
                }
                UiEvent::TextSubmitted { widget_id, text } if widget_id == extra_prompt.input => {
                    match paint_shell_core::image_command(&mut doc, extra_mode, &text) {
                        Ok(()) => {
                            let _ = ui.hide(extra_prompt.window);
                            let _ = apply_surface(&mut ui, canvas, &doc);
                            sync_shell(&mut ui, &doc);
                        }
                        Err(e) => {
                            let _ = ui.set_text(status, &e.to_string());
                        }
                    }
                }
                UiEvent::Clicked { widget_id } if widget_id == extra_prompt.save => {
                    match paint_shell_core::image_command(&mut doc, extra_mode, &extra_input) {
                        Ok(()) => {
                            let _ = ui.hide(extra_prompt.window);
                            let _ = apply_surface(&mut ui, canvas, &doc);
                            sync_shell(&mut ui, &doc);
                        }
                        Err(e) => {
                            let _ = ui.set_text(status, &e.to_string());
                        }
                    }
                }
                UiEvent::Clicked { widget_id } if widget_id == extra_prompt.cancel => {
                    let _ = ui.hide(extra_prompt.window);
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    ..
                } if widget_id == import_chooser || widget_id == extra_prompt.chooser => {
                    if let Some(path) = selected {
                        let mode = if widget_id == import_chooser { 1 } else { 2 };
                        match paint_shell_core::image_command(&mut doc, mode, &path) {
                            Ok(()) => {
                                let _ = apply_surface(&mut ui, canvas, &doc);
                                sync_shell(&mut ui, &doc);
                            }
                            Err(e) => {
                                let _ = ui.set_text(status, &e.to_string());
                            }
                        }
                    } else {
                        let _ = ui.set_text(status, "Image operation cancelled");
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. }
                    if [
                        crop_item,
                        resize_item,
                        cw_item,
                        ccw_item,
                        half_item,
                        font_item,
                        import_item,
                        export_item,
                    ]
                    .contains(&item_id) =>
                {
                    if item_id == font_item {
                        if let Some(dialog) = font_dialog {
                            let typo = doc.current_text_typography();
                            let descriptor = native_gui::FontDescriptor::new(
                                &typo.font_family,
                                typo.font_size as f32,
                            )
                            .with_weight(if typo.bold {
                                native_gui::FontWeight::Bold
                            } else {
                                native_gui::FontWeight::Regular
                            })
                            .with_italic(typo.italic);
                            let result = ui
                                .set_font_dialog_data(
                                    dialog,
                                    native_gui::FontDialogData::new(descriptor),
                                )
                                .and_then(|()| ui.activate(dialog));
                            if let Err(e) = result {
                                let _ = ui.set_text(
                                    status,
                                    &format!("Font chooser unavailable: {e}; typography unchanged"),
                                );
                            }
                        } else {
                            let _ = ui
                                .set_text(status, "Font chooser unsupported; typography unchanged");
                        }
                    } else if item_id == resize_item
                        || item_id == import_item
                        || item_id == export_item
                    {
                        extra_mode = if item_id == resize_item {
                            0
                        } else if item_id == import_item {
                            1
                        } else {
                            2
                        };
                        let native = if extra_mode == 1 {
                            ui.activate(import_chooser).is_ok()
                        } else if extra_mode == 2 {
                            ui.activate(extra_prompt.chooser).is_ok()
                        } else {
                            false
                        };
                        if !native {
                            extra_input = if extra_mode == 0 {
                                format!("{}x{}", doc.width(), doc.height())
                            } else {
                                String::new()
                            };
                            let _ = ui.set_text(
                                extra_prompt.window,
                                if extra_mode == 0 {
                                    "Resize: width x height (1–8192)"
                                } else if extra_mode == 1 {
                                    "Import: image path"
                                } else {
                                    "Export: PNG/JPEG/GIF/BMP/WebP path (flattened copy)"
                                },
                            );
                            let _ = ui.set_text(
                                extra_prompt.message,
                                if extra_mode == 0 {
                                    "Width x height (1–8192 each):"
                                } else if extra_mode == 1 {
                                    "Source image path:"
                                } else {
                                    "Export path (.png, .jpg, .gif, .bmp, .webp):"
                                },
                            );
                            let _ = ui.set_text(extra_prompt.input, &extra_input);
                            let _ = ui.show(extra_prompt.window);
                        }
                    } else {
                        let result = if item_id == crop_item {
                            doc.crop().map(|_| ())
                        } else {
                            doc.rotate(if item_id == cw_item {
                                1
                            } else if item_id == half_item {
                                2
                            } else {
                                3
                            })
                        };
                        match result {
                            Ok(()) => {
                                let _ = apply_surface(&mut ui, canvas, &doc);
                                sync_shell(&mut ui, &doc);
                            }
                            Err(e) => {
                                let _ = ui.set_text(status, &e.to_string());
                            }
                        }
                    }
                }
                UiEvent::Clicked { widget_id } => {
                    if widget_id == prompt.save {
                        confirm_save_as(&mut ui, &prompt, status, window, &mut doc, &save_as_input);
                        continue;
                    }
                    if widget_id == prompt.cancel {
                        let _ = ui.hide(prompt.window);
                        let _ = ui.set_text(status, "Save As cancelled");
                        continue;
                    }
                    if widget_id == btn_new {
                        handle_menu(
                            &mut ui,
                            &mut doc,
                            canvas,
                            window,
                            status,
                            menu_items.new,
                            &menu_items,
                            open_chooser,
                            &prompt,
                            &mut pending_new_canvas_token,
                            &mut pending_open_chooser_token,
                        );
                        sync_shell(&mut ui, &doc);
                        continue;
                    }
                    if widget_id == btn_save {
                        handle_menu(
                            &mut ui,
                            &mut doc,
                            canvas,
                            window,
                            status,
                            menu_items.save,
                            &menu_items,
                            open_chooser,
                            &prompt,
                            &mut pending_new_canvas_token,
                            &mut pending_open_chooser_token,
                        );
                        sync_shell(&mut ui, &doc);
                        continue;
                    }
                    if widget_id == btn_undo {
                        handle_menu(
                            &mut ui,
                            &mut doc,
                            canvas,
                            window,
                            status,
                            menu_items.undo,
                            &menu_items,
                            open_chooser,
                            &prompt,
                            &mut pending_new_canvas_token,
                            &mut pending_open_chooser_token,
                        );
                        sync_shell(&mut ui, &doc);
                        continue;
                    }
                    if widget_id == btn_redo {
                        handle_menu(
                            &mut ui,
                            &mut doc,
                            canvas,
                            window,
                            status,
                            menu_items.redo,
                            &menu_items,
                            open_chooser,
                            &prompt,
                            &mut pending_new_canvas_token,
                            &mut pending_open_chooser_token,
                        );
                        sync_shell(&mut ui, &doc);
                        continue;
                    }
                    if widget_id == btn_clear {
                        handle_menu(
                            &mut ui,
                            &mut doc,
                            canvas,
                            window,
                            status,
                            menu_items.clear,
                            &menu_items,
                            open_chooser,
                            &prompt,
                            &mut pending_new_canvas_token,
                            &mut pending_open_chooser_token,
                        );
                        sync_shell(&mut ui, &doc);
                        continue;
                    }
                    if let Some((_, tool)) = tool_buttons.iter().find(|(id, _)| *id == widget_id) {
                        let _ = doc.commit_text_insertion();
                        doc.set_tool(*tool);
                        let _ = apply_surface(&mut ui, canvas, &doc);
                    } else if let Some((_, color)) =
                        palette_buttons.iter().find(|(id, _)| *id == widget_id)
                    {
                        doc.set_primary([color.r, color.g, color.b, doc.primary()[3]]);
                    } else if widget_id == current_swatch {
                        let _ = ui.activate(color_picker);
                    }
                    sync_shell(&mut ui, &doc);
                }
                UiEvent::ColorSelected { widget_id, color } if widget_id == color_picker => {
                    // Cancel (`None`) keeps the current primary colour.
                    let choice = color.map(|color| [color.r, color.g, color.b]);
                    if paint_shell_core::apply_color_choice(&mut doc, choice) {
                        sync_shell(&mut ui, &doc);
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    ..
                } if widget_id == prompt.chooser => match selected {
                    Some(path) => {
                        confirm_save_as(&mut ui, &prompt, status, window, &mut doc, &path);
                    }
                    None => {
                        let _ = ui.set_text(status, "Save As cancelled");
                    }
                },
                UiEvent::TextChanged { widget_id, text } if widget_id == prompt.input => {
                    save_as_input = text;
                }
                UiEvent::TextSubmitted { widget_id, text } if widget_id == prompt.input => {
                    save_as_input = text.clone();
                    confirm_save_as(&mut ui, &prompt, status, window, &mut doc, &text);
                }
                UiEvent::ValueChanged { widget_id, value } if widget_id == size_spin => {
                    doc.set_brush_size(value.max(1) as u32);
                    sync_shell(&mut ui, &doc);
                }
                UiEvent::PointerDown {
                    widget_id,
                    x,
                    y,
                    button,
                } if widget_id == canvas && button == 1 => {
                    let (image_x, image_y) = (x.max(0.0) as i32, y.max(0.0) as i32);
                    last_pointer = (image_x, image_y);
                    if matches!(doc.tool(), PaintTool::Text | PaintTool::Select) {
                        let _ = doc.commit_text_insertion();
                        if doc.select_text_at(image_x, image_y) {
                            doc.begin_text_drag();
                            text_drag = Some((image_x, image_y));
                            let _ = apply_surface(&mut ui, canvas, &doc);
                            continue;
                        }
                    }
                    let outcome = doc.begin_stroke(image_x, image_y);
                    if paint_shell_core::refresh_after_pointer_down(outcome) {
                        if let Err(error) = apply_surface(&mut ui, canvas, &doc) {
                            report_surface_error(&mut ui, error);
                        }
                    }
                }
                UiEvent::PointerMove { widget_id, x, y } if widget_id == canvas => {
                    let (image_x, image_y) = (x.max(0.0) as i32, y.max(0.0) as i32);
                    if let Some((px, py)) = text_drag {
                        doc.preview_text_drag(image_x - px, image_y - py);
                        text_drag = Some((image_x, image_y));
                        let _ = apply_surface(&mut ui, canvas, &doc);
                        continue;
                    }
                    if image_x != last_pointer.0 || image_y != last_pointer.1 {
                        last_pointer = (image_x, image_y);
                        if doc.stroke_active() {
                            // The engine keeps shape previews in the buffer, so
                            // refreshing the surface shows the live preview.
                            doc.stroke_to(image_x, image_y);
                            if let Err(error) = apply_surface(&mut ui, canvas, &doc) {
                                report_surface_error(&mut ui, error);
                            }
                        }
                        let _ = ui.set_text(
                            status,
                            &paint_shell_core::status_with_pointer(&doc, image_x, image_y),
                        );
                    }
                }
                UiEvent::PointerUp {
                    widget_id, x, y, ..
                } if widget_id == canvas => {
                    if let Some((sx, sy)) = text_drag.take() {
                        doc.preview_text_drag(x as i32 - sx, y as i32 - sy);
                        doc.finish_text_drag();
                        let _ = apply_surface(&mut ui, canvas, &doc);
                        sync_shell(&mut ui, &doc);
                        continue;
                    }
                    if doc.stroke_active() {
                        doc.end_stroke();
                        if let Err(error) = apply_surface(&mut ui, canvas, &doc) {
                            report_surface_error(&mut ui, error);
                        }
                        sync_shell(&mut ui, &doc);
                    }
                }
                UiEvent::Char { widget_id, text }
                    if widget_id == canvas && doc.text_insertion().is_active() =>
                {
                    let committed = text_chars.committed(&text);
                    doc.insert_text_str(&committed);
                    let _ = apply_surface(&mut ui, canvas, &doc);
                    sync_shell(&mut ui, &doc);
                }
                UiEvent::KeyDown {
                    widget_id,
                    key,
                    ctrl,
                    shift,
                    alt: _,
                } if widget_id == canvas => {
                    text_chars.key_down(ctrl);
                    // Printable input comes from Char (layout/IME commit), never KeyDown.
                    // Cocoa reports control characters; GTK/Win32 use symbolic names.
                    let text_key = key.to_ascii_lowercase();
                    let selected_command = matches!(
                        text_key.as_str(),
                        "enter"
                            | "return"
                            | "\r"
                            | "\n"
                            | "delete"
                            | "backspace"
                            | "\u{7f}"
                            | "\u{f728}"
                    );
                    if !ctrl
                        && (doc.text_insertion().is_active()
                            || (doc.selected_text().is_some() && selected_command))
                    {
                        if doc.text_insertion().is_active() {
                            match text_key.as_str() {
                                "enter" | "return" | "\r" | "\n" => {
                                    let _ = doc.commit_text_insertion();
                                }
                                "escape" | "esc" | "\u{1b}" => {
                                    doc.cancel_text_insertion();
                                }
                                "backspace" | "\u{7f}" => {
                                    doc.delete_text_backspace();
                                }
                                "delete" | "\u{f728}" => {
                                    doc.delete_text_delete();
                                }
                                "arrowleft" | "left" | "\u{f702}" => {
                                    doc.move_text_cursor(-1);
                                }
                                "arrowright" | "right" | "\u{f703}" => {
                                    doc.move_text_cursor(1);
                                }
                                _ => {}
                            }
                        } else {
                            match text_key.as_str() {
                                "enter" | "return" | "\r" | "\n" => {
                                    doc.edit_selected_text();
                                }
                                "delete" | "backspace" | "\u{7f}" | "\u{f728}" => {
                                    doc.delete_selected_text();
                                }
                                _ => {}
                            }
                        }
                        let _ = apply_surface(&mut ui, canvas, &doc);
                        sync_shell(&mut ui, &doc);
                        continue;
                    }
                    if let Some(save) = paint_shell_core::save_key_action(&key, ctrl, shift) {
                        // GH-056: the raw key path mirrors the menu accelerators
                        // so a canvas-focused window behaves identically.
                        match save {
                            paint_shell_core::SaveKey::Save => {
                                perform_save(&mut ui, &mut doc, window, status, &prompt);
                            }
                            paint_shell_core::SaveKey::SaveAs => {
                                perform_save_as(&mut ui, &prompt, &doc, status);
                            }
                        }
                    } else {
                        match paint_shell_core::key_action(&key, ctrl) {
                            Some(action @ (KeyAction::Undo | KeyAction::Redo)) => {
                                if action == KeyAction::Undo {
                                    doc.undo();
                                } else {
                                    doc.redo();
                                }
                                if paint_shell_core::refresh_after_key_action(action) {
                                    let _ = apply_surface(&mut ui, canvas, &doc);
                                }
                                sync_shell(&mut ui, &doc);
                            }
                            Some(KeyAction::SelectTool(tool)) => {
                                doc.set_tool(tool);
                                sync_shell(&mut ui, &doc);
                            }
                            Some(KeyAction::BrushSizeDelta(delta)) => {
                                let size = paint_shell_core::apply_brush_delta(&mut doc, delta);
                                let _ = ui.set_value(size_spin, size as i32);
                                sync_shell(&mut ui, &doc);
                            }
                            Some(KeyAction::CancelStroke) => {
                                // GH-059: Esc restores the pre-stroke pixels.
                                if doc.stroke_active() {
                                    doc.cancel_stroke();
                                    if paint_shell_core::refresh_after_key_action(
                                        KeyAction::CancelStroke,
                                    ) {
                                        let _ = apply_surface(&mut ui, canvas, &doc);
                                    }
                                }
                                sync_shell(&mut ui, &doc);
                            }
                            None => {}
                        }
                    }
                }
                UiEvent::KeyDown { widget_id, key, .. }
                    if widget_id == prompt.input || widget_id == prompt.window =>
                {
                    // GH-056: Escape, like the Cancel button, leaves the
                    // document untouched and reports the cancel.
                    if paint_shell_core::is_escape_key(&key) {
                        let _ = ui.hide(prompt.window);
                        let _ = ui.set_text(status, "Save As cancelled");
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    ..
                } if widget_id == open_chooser => match selected {
                    Some(path) => {
                        if open_document(&mut ui, canvas, status, &mut doc, Path::new(&path)) {
                            sync_shell(&mut ui, &doc);
                        }
                    }
                    // Chooser cancel must be visible and leave the document
                    // untouched (B-249 status feedback).
                    None => {
                        let _ = ui.set_text(status, "Open cancelled");
                    }
                },
                UiEvent::DialogResponse { token, confirmed }
                    if pending_new_token == Some(token) =>
                {
                    pending_new_token = None;
                    if confirmed && paint_shell_core::new_transparent_canvas(&mut doc, true).is_ok()
                    {
                        let _ = apply_surface(&mut ui, canvas, &doc);
                        sync_shell(&mut ui, &doc);
                    }
                }
                UiEvent::DialogResponse { token, confirmed }
                    if pending_new_canvas_token == Some(token) =>
                {
                    pending_new_canvas_token = None;
                    if confirmed {
                        if let Ok(fresh) = PaintDocument::new(800, 600) {
                            doc = fresh;
                            let _ = ui.set_min_size(canvas, 800, 600);
                            let _ = apply_surface(&mut ui, canvas, &doc);
                            sync_shell(&mut ui, &doc);
                        }
                    } else {
                        let _ = ui.set_text(status, "New canvas cancelled; unsaved changes kept");
                    }
                }
                UiEvent::DialogResponse { token, confirmed }
                    if pending_open_chooser_token == Some(token) =>
                {
                    pending_open_chooser_token = None;
                    if confirmed {
                        let _ = ui.activate(open_chooser);
                    } else {
                        let _ = ui.set_text(status, "Open cancelled; unsaved changes kept");
                    }
                }
                UiEvent::CloseRequested { widget_id } if widget_id == window => {
                    if pending_new_token.is_none() {
                        request_close(&mut ui, window, status, &doc, &mut pending_close_token);
                    }
                }
                UiEvent::FilesDropped { paths, .. } => {
                    if handle_drop(
                        &mut ui,
                        canvas,
                        status,
                        &mut doc,
                        &paths,
                        pending_close_token.is_some(),
                        &mut pending_drop_open,
                    ) {
                        sync_shell(&mut ui, &doc);
                    }
                }
                UiEvent::UrlsDropped { urls, .. } => {
                    // Only file URLs can open; web links get the notice.
                    if handle_drop(
                        &mut ui,
                        canvas,
                        status,
                        &mut doc,
                        &urls,
                        pending_close_token.is_some(),
                        &mut pending_drop_open,
                    ) {
                        sync_shell(&mut ui, &doc);
                    }
                }
                UiEvent::DialogResponse { token, confirmed }
                    if pending_drop_open.as_ref().map(|(pending, _)| *pending) == Some(token) =>
                {
                    if let Some((_, path)) = pending_drop_open.take() {
                        if confirmed {
                            if open_document(&mut ui, canvas, status, &mut doc, &path) {
                                sync_shell(&mut ui, &doc);
                            }
                        } else {
                            let _ = ui.set_text(status, "Open cancelled; unsaved changes kept");
                        }
                    }
                }
                UiEvent::DialogResponse { token, confirmed }
                    if pending_close_token == Some(token) =>
                {
                    pending_close_token = None;
                    if confirmed {
                        let _ = ui.set_close_guard(window, false);
                        let _ = ui.remove(window);
                        running = false;
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } if item_id == item_exit => {
                    if pending_new_token.is_none() {
                        request_close(&mut ui, window, status, &doc, &mut pending_close_token);
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    handle_menu(
                        &mut ui,
                        &mut doc,
                        canvas,
                        window,
                        status,
                        item_id,
                        &menu_items,
                        open_chooser,
                        &prompt,
                        &mut pending_new_canvas_token,
                        &mut pending_open_chooser_token,
                    );
                }
                UiEvent::WindowClosed { widget_id } if widget_id == window => {
                    if paint_shell_core::close_intent(&doc) == CloseIntent::Confirm {
                        eprintln!(
                            "[gui_paint] closing with unsaved changes (this lane has no close guard)"
                        );
                    }
                    running = false;
                }
                _ => {}
            }
        }

        if autoclose.expired() {
            autoclose.report();
            running = false;
        }
        std::thread::sleep(platform_backend::AUTOCLOSE_POLL_INTERVAL);
    }

    println!("[gui_paint] event loop finished");
}

/// Applies one menu command; kept as a free function so the event loop stays
/// readable and the `Ui` borrow stays scoped.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[allow(clippy::too_many_arguments)]
fn handle_menu(
    ui: &mut Ui<platform_backend::NativeBackend>,
    doc: &mut PaintDocument,
    canvas: WidgetId,
    window: WidgetId,
    status: WidgetId,
    item_id: MenuItemId,
    menu_items: &MenuItems,
    open_chooser: WidgetId,
    prompt: &SaveAsPrompt,
    pending_new_canvas_token: &mut Option<u64>,
    pending_open_chooser_token: &mut Option<u64>,
) {
    let MenuItems {
        new: item_new,
        open: item_open,
        save: item_save,
        save_as: item_save_as,
        undo: item_undo,
        redo: item_redo,
        clear: item_clear,
        about: item_about,
        ref tools,
    } = *menu_items;
    if let Some((_, tool)) = tools.iter().find(|(id, _)| *id == item_id) {
        doc.set_tool(*tool);
        let (title, status_text) = paint_shell_core::shell_texts(doc);
        let _ = ui.set_text(window, &title);
        let _ = ui.set_text(status, &status_text);
        return;
    }
    if item_id == item_open {
        if paint_shell_core::close_intent(doc) == CloseIntent::Confirm {
            match ui.show_confirm_dialog(
                "Unsaved changes",
                "Open another image and discard the unsaved changes?",
            ) {
                Ok(token) => *pending_open_chooser_token = Some(token),
                Err(error) => {
                    let _ = ui.set_text(status, &format!("Open blocked: {error}"));
                }
            }
            return;
        }
        let _ = ui.activate(open_chooser);
        return;
    }
    if item_id == item_save {
        perform_save(ui, doc, window, status, prompt);
        return;
    }
    if item_id == item_save_as {
        perform_save_as(ui, prompt, doc, status);
        return;
    }
    if item_id == item_new {
        if paint_shell_core::close_intent(doc) == CloseIntent::Confirm {
            match ui.show_confirm_dialog(
                "Unsaved changes",
                "Create a new canvas and discard the unsaved changes?",
            ) {
                Ok(token) => *pending_new_canvas_token = Some(token),
                Err(error) => {
                    let _ = ui.set_text(status, &format!("New canvas blocked: {error}"));
                }
            }
            return;
        }
        if let Ok(fresh) = PaintDocument::new(800, 600) {
            *doc = fresh;
            let _ = ui.set_min_size(canvas, 800, 600);
            let _ = apply_surface(ui, canvas, doc);
        }
    } else if item_id == item_undo {
        doc.undo();
        let _ = apply_surface(ui, canvas, doc);
    } else if item_id == item_redo {
        doc.redo();
        let _ = apply_surface(ui, canvas, doc);
    } else if item_id == item_clear {
        doc.clear();
        let _ = apply_surface(ui, canvas, doc);
    } else if item_id == item_about {
        let _ = ui.set_text(
            status,
            "Drawing Board — native drawing editor on Native GUI (PA-101b)",
        );
        return;
    }
    let (title, status_text) = paint_shell_core::shell_texts(doc);
    let _ = ui.set_text(window, &title);
    let _ = ui.set_text(status, &status_text);
}

/// GH-056: routes a close request through the unsaved-changes guard — clean
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn seed_representative_artwork(doc: &mut PaintDocument) {
    // 1. A blue filled rectangle representing a window / card
    doc.set_tool(PaintTool::Rectangle);
    doc.set_shape_filled(true);
    doc.set_primary([36, 114, 200, 255]);
    doc.begin_stroke(60, 60);
    doc.stroke_to(360, 260);
    let _ = doc.end_stroke();

    // 2. An inner light-blue rectangle
    doc.set_primary([200, 230, 255, 255]);
    doc.begin_stroke(80, 80);
    doc.stroke_to(340, 240);
    let _ = doc.end_stroke();

    // 3. A golden/yellow filled circle
    doc.set_tool(PaintTool::Ellipse);
    doc.set_shape_filled(true);
    doc.set_primary([245, 200, 40, 255]);
    doc.begin_stroke(440, 70);
    doc.stroke_to(560, 190);
    let _ = doc.end_stroke();

    // 4. Green landscape line
    doc.set_tool(PaintTool::Line);
    doc.set_brush_size(6);
    doc.set_primary([35, 170, 70, 255]);
    doc.begin_stroke(40, 380);
    doc.stroke_to(760, 380);
    let _ = doc.end_stroke();

    // 5. A red wavy stroke
    doc.set_tool(PaintTool::Pencil);
    doc.set_brush_size(4);
    doc.set_primary([220, 40, 40, 255]);
    doc.begin_stroke(100, 320);
    doc.stroke_to(180, 300);
    doc.stroke_to(260, 330);
    doc.stroke_to(340, 290);
    let _ = doc.end_stroke();

    // Reset tool and color for user interaction
    doc.set_tool(PaintTool::Line);
    doc.set_brush_size(3);
    doc.set_primary([0, 0, 0, 255]);
    doc.set_shape_filled(false);
}

/// Handles an image drop: unsupported drops get a status notice, a clean
/// document opens the first supported image directly, and a dirty one asks
/// first through the same unsaved-changes confirmation as closing (the
/// open waits in `pending` for the `DialogResponse`). Returns whether a
/// document was opened, so the caller refreshes the shell only then and
/// status notices stay visible.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[allow(clippy::too_many_arguments)]
fn handle_drop<B: Backend>(
    ui: &mut Ui<B>,
    canvas: WidgetId,
    status: WidgetId,
    doc: &mut PaintDocument,
    entries: &[String],
    close_pending: bool,
    pending: &mut Option<(u64, std::path::PathBuf)>,
) -> bool {
    let path = match paint_shell_core::drop_open_choice(entries) {
        paint_shell_core::DropOpen::Unsupported(message) => {
            let _ = ui.set_text(status, &message);
            return false;
        }
        paint_shell_core::DropOpen::Open(path) => path,
    };
    if close_pending || pending.is_some() {
        let _ = ui.set_text(
            status,
            "Answer the open prompt before dropping another image",
        );
        return false;
    }
    match paint_shell_core::close_intent(doc) {
        CloseIntent::Close => open_document(ui, canvas, status, doc, &path),
        CloseIntent::Confirm => {
            match ui.show_confirm_dialog(
                "Unsaved changes",
                &paint_shell_core::discard_for_open_message(&path),
            ) {
                Ok(token) => {
                    *pending = Some((token, path));
                    let _ = ui.set_text(status, "Unsaved changes: confirm to open the image");
                }
                Err(error) => {
                    // Never discard silently: without a prompt the drop is refused.
                    let _ = ui.set_text(status, &format!("Open blocked: {error}"));
                }
            }
            false
        }
    }
}

/// Closes the window, consulting the close guard (PA-105): clean
/// documents close immediately, dirty ones ask first (Yes approves the
/// close, No keeps the window open). Menu Exit and the window's X button
/// share this path.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn request_close<B: Backend>(
    ui: &mut Ui<B>,
    window: WidgetId,
    status: WidgetId,
    doc: &PaintDocument,
    pending: &mut Option<u64>,
) {
    if pending.is_some() {
        return;
    }
    match paint_shell_core::close_intent(doc) {
        CloseIntent::Close => {
            let _ = ui.set_close_guard(window, false);
            let _ = ui.remove(window);
        }
        CloseIntent::Confirm => match ui.show_confirm_dialog(
            "Unsaved changes",
            "Close Drawing Board and discard the unsaved changes?",
        ) {
            Ok(token) => *pending = Some(token),
            Err(error) => {
                let _ = ui.set_text(status, &format!("Close blocked: {error}"));
            }
        },
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;

    fn window_local_origin(ui: &Ui<MockBackend>, widget: WidgetId, window: WidgetId) -> (f32, f32) {
        let mut x = 0.0;
        let mut y = 0.0;
        let mut current = Some(widget);
        while let Some(id) = current {
            if id == window {
                break;
            }
            let rect = ui.layout_rect(id).expect("layout rect");
            x += rect.x;
            y += rect.y;
            current = ui.widget(id).and_then(|spec| spec.parent);
        }
        (x, y)
    }

    fn has_scrolling_ancestor(ui: &Ui<MockBackend>, widget: WidgetId) -> bool {
        let mut current = ui.widget(widget).and_then(|spec| spec.parent);
        while let Some(id) = current {
            let spec = ui.widget(id).expect("ancestor spec");
            if spec.container_scroll_vertical || spec.container_scroll_horizontal {
                return true;
            }
            current = spec.parent;
        }
        false
    }

    #[test]
    fn status_label_has_horizontal_inset_and_full_bleed_non_scrolling_shell() {
        let mut ui = Ui::new(MockBackend::default());
        let mut doc = PaintDocument::new(800, 600).expect("document");
        doc.set_brush_size(3);
        let shell = build_drawing_board_shell(&mut ui, &doc);
        // Auto-layout on show runs before text updates, so status must already grow cleanly.
        ui.show(shell.window).expect("show shell window");
        let (_, status_text) = paint_shell_core::shell_texts(&doc);
        ui.set_text(shell.status, &status_text)
            .expect("status text");
        ui.compute_layout(shell.window, 1280.0, 780.0)
            .expect("compute layout");

        let root_rect = ui.layout_rect(shell.root).expect("root rect");
        let scroll_rect = ui.layout_rect(shell.scroll).expect("scroll rect");
        let canvas_rect = ui.layout_rect(shell.canvas).expect("canvas rect");
        let status_bar_spec = ui.widget(shell.status_bar).expect("status bar spec");
        let status_bar_rect = ui.layout_rect(shell.status_bar).expect("status bar rect");
        let status_rect = ui.layout_rect(shell.status).expect("status rect");
        let (status_win_x, status_win_y) = window_local_origin(&ui, shell.status, shell.window);

        assert_eq!(
            status_bar_spec.container_direction,
            Some(ContainerDirection::Horizontal)
        );
        assert_eq!(status_bar_spec.container_padding, Some(8));
        assert_eq!(
            ui.widget(shell.status).and_then(|spec| spec.parent),
            Some(shell.status_bar),
            "B-1696: status label is hosted inside status_bar"
        );
        assert_eq!(
            status_bar_spec.parent,
            Some(shell.root),
            "B-1462: status_bar is attached directly to non-scrolling root"
        );
        assert_eq!(status_bar_rect.x, 0.0);
        assert_eq!(
            status_bar_rect.width, root_rect.width,
            "status_bar spans full root width"
        );
        assert!(
            status_rect.x >= 8.0 && status_win_x >= 8.0,
            "B-1696: status label must be inset from the left window edge (x >= 8), got parent_x={}, win_x={status_win_x}",
            status_rect.x
        );
        assert!(
            status_rect.x + status_rect.width <= status_bar_rect.width - 8.0,
            "B-1696: status label keeps trailing horizontal inset inside status_bar: status={status_rect:?}, bar={status_bar_rect:?}"
        );
        assert!(
            status_rect.width >= 1200.0 && status_rect.height >= 20.0,
            "status label should span the row with readable height, got {status_rect:?}"
        );
        assert!(
            !has_scrolling_ancestor(&ui, shell.status)
                && !has_scrolling_ancestor(&ui, shell.status_bar),
            "B-1462: status_bar and status label must remain outside any scrolling container"
        );
        assert!(
            !has_scrolling_ancestor(&ui, shell.toolbar)
                && !has_scrolling_ancestor(&ui, shell.palette_row),
            "B-1462: toolbar and palette_row must remain outside any scrolling container"
        );
        assert_eq!(scroll_rect.x, 0.0, "scroll viewport stays flush at x=0");
        assert_eq!(
            scroll_rect.width, root_rect.width,
            "scroll viewport stays full-bleed across root"
        );
        assert!(
            scroll_rect.height >= 600.0,
            "scroll viewport retains height for the 800x600 canvas, got {}",
            scroll_rect.height
        );
        assert_eq!(
            (canvas_rect.width, canvas_rect.height),
            (800.0, 600.0),
            "canvas keeps full 800x600 document bounds inside scroll"
        );
        assert!(
            status_win_y >= scroll_rect.y + scroll_rect.height,
            "status sits below the scroll viewport"
        );
    }

    fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        let (ax, ay, aw, ah) = a;
        let (bx, by, bw, bh) = b;
        ax < bx + bw - 0.5 && ax + aw > bx + 0.5 && ay < by + bh - 0.5 && ay + ah > by + 0.5
    }

    fn toolbar_widget_ids(shell: &DrawingBoardShell) -> Vec<(&'static str, WidgetId)> {
        let mut items = vec![
            ("btn_new", shell.btn_new),
            ("btn_save", shell.btn_save),
            ("btn_undo", shell.btn_undo),
            ("btn_redo", shell.btn_redo),
            ("btn_clear", shell.btn_clear),
        ];
        for (index, (id, _)) in shell.tool_buttons.iter().enumerate() {
            let name = match index {
                0 => "tool_0",
                1 => "tool_1",
                2 => "tool_2",
                3 => "tool_3",
                4 => "tool_4",
                5 => "tool_5",
                6 => "tool_6",
                7 => "tool_7",
                _ => "tool_8",
            };
            items.push((name, *id));
        }
        items.extend([
            ("size_label", shell.size_label),
            ("size_spin", shell.size_spin),
            ("opacity_label", shell.opacity_label),
            ("opacity_spin", shell.opacity_spin),
            ("open_chooser", shell.open_chooser),
        ]);
        items
    }

    #[test]
    fn toolbar_and_palette_fit_without_clipping_and_preserve_b1335_floors() {
        let mut ui = Ui::new(MockBackend::default());
        let mut doc = PaintDocument::new(800, 600).expect("document");
        doc.set_brush_size(3);
        let shell = build_drawing_board_shell(&mut ui, &doc);
        ui.show(shell.window).expect("show shell window");
        ui.compute_layout(shell.window, 1280.0, 780.0)
            .expect("compute layout 1280");

        let toolbar_spec = ui.widget(shell.toolbar).expect("toolbar spec");
        assert_eq!(
            toolbar_spec.container_wrap,
            Some(ContainerWrap::Wrap),
            "B-1720: toolbar must enable wrapping so wide native controls never clip Open Image"
        );
        let palette_spec = ui.widget(shell.palette_row).expect("palette spec");
        assert_eq!(
            palette_spec.container_wrap,
            Some(ContainerWrap::Wrap),
            "palette_row should also wrap cleanly on narrower viewports"
        );
        assert!(
            !has_scrolling_ancestor(&ui, shell.toolbar)
                && !has_scrolling_ancestor(&ui, shell.palette_row),
            "B-1462: chrome containers remain outside any scrolling container"
        );

        let root_rect = ui.layout_rect(shell.root).expect("root rect");
        let toolbar_rect = ui.layout_rect(shell.toolbar).expect("toolbar rect");
        let palette_rect = ui.layout_rect(shell.palette_row).expect("palette rect");
        let scroll_rect = ui.layout_rect(shell.scroll).expect("scroll rect");

        // B-1335 minimum width floors remain intact.
        for (name, id, min_w) in [
            ("btn_new", shell.btn_new, 72.0),
            ("btn_save", shell.btn_save, 80.0),
            ("btn_undo", shell.btn_undo, 88.0),
            ("btn_redo", shell.btn_redo, 88.0),
            ("btn_clear", shell.btn_clear, 88.0),
            ("size_label", shell.size_label, 56.0),
            ("size_spin", shell.size_spin, 72.0),
            ("open_chooser", shell.open_chooser, 140.0),
        ] {
            let rect = ui.layout_rect(id).expect(name);
            assert!(
                rect.width >= min_w,
                "B-1335: {name} width {} must preserve >= {min_w}",
                rect.width
            );
        }
        for (idx, (id, _)) in shell.tool_buttons.iter().enumerate() {
            let rect = ui.layout_rect(*id).expect("tool rect");
            assert!(
                rect.width >= 40.0,
                "B-1335: tool[{idx}] width {} must preserve >= 40.0",
                rect.width
            );
        }

        // At 1280x780, every toolbar and palette control fits inside root without overlap.
        let mut toolbar_boxes = Vec::new();
        for (name, id) in toolbar_widget_ids(&shell) {
            let r = ui.layout_rect(id).expect(name);
            let (wx, wy) = window_local_origin(&ui, id, shell.window);
            assert!(r.width > 0.0 && r.height >= 30.0, "{name} collapsed: {r:?}");
            assert!(
                wx >= 0.0 && wx + r.width <= root_rect.width + 0.5,
                "{name} overflows 1280px window: x={wx}, w={}, root_w={}",
                r.width,
                root_rect.width
            );
            assert!(
                wy >= toolbar_rect.y - 0.5
                    && wy + r.height <= toolbar_rect.y + toolbar_rect.height + 0.5,
                "{name} escapes toolbar height: wy={wy}, h={}, toolbar={toolbar_rect:?}",
                r.height
            );
            for (prev_name, prev_box) in &toolbar_boxes {
                assert!(
                    !rects_overlap(*prev_box, (wx, wy, r.width, r.height)),
                    "{prev_name} overlaps {name}"
                );
            }
            toolbar_boxes.push((name, (wx, wy, r.width, r.height)));
        }
        assert!(
            toolbar_rect.y + toolbar_rect.height <= palette_rect.y + 0.5,
            "toolbar overlaps palette_row: toolbar={toolbar_rect:?}, palette={palette_rect:?}"
        );
        assert!(
            scroll_rect.height >= 600.0,
            "canvas viewport keeps full 600px height at 1280x780, got {}",
            scroll_rect.height
        );

        // When available width is narrower than the single-line toolbar width (simulating
        // wider native Adwaita buttons/SpinButtons on GTK4), toolbar wraps open_chooser
        // onto a second line inside the viewport instead of clipping off the right edge.
        ui.set_size(shell.root, 1080, 780).expect("narrow root");
        ui.compute_layout(shell.window, 1080.0, 780.0)
            .expect("compute layout 1080");
        let narrow_root = ui.layout_rect(shell.root).expect("narrow root rect");
        let narrow_toolbar = ui.layout_rect(shell.toolbar).expect("narrow toolbar rect");
        let narrow_palette = ui
            .layout_rect(shell.palette_row)
            .expect("narrow palette rect");
        let narrow_scroll = ui.layout_rect(shell.scroll).expect("narrow scroll rect");
        let narrow_status_bar = ui
            .layout_rect(shell.status_bar)
            .expect("narrow status bar rect");
        let new_rect = ui.layout_rect(shell.btn_new).expect("btn_new narrow");
        let open_rect = ui
            .layout_rect(shell.open_chooser)
            .expect("open_chooser narrow");

        assert!(
            narrow_toolbar.height > 40.0,
            "wrapped toolbar must expand vertically past single row, got {}",
            narrow_toolbar.height
        );
        assert!(
            open_rect.y > new_rect.y,
            "B-1720: open_chooser must wrap below row 1 when row width is constrained (new={new_rect:?}, open={open_rect:?})"
        );
        assert!(
            open_rect.x >= 0.0 && open_rect.x + open_rect.width <= narrow_root.width + 0.5,
            "B-1720: wrapped open_chooser must fit within narrow root ({}), got {open_rect:?}",
            narrow_root.width
        );
        let mut narrow_boxes = Vec::new();
        for (name, id) in toolbar_widget_ids(&shell) {
            let r = ui.layout_rect(id).expect(name);
            let (wx, wy) = window_local_origin(&ui, id, shell.window);
            assert!(
                wx >= 0.0 && wx + r.width <= narrow_root.width + 0.5,
                "narrow {name} overflows width {}: wx={wx}, w={}",
                narrow_root.width,
                r.width
            );
            assert!(
                wy >= narrow_toolbar.y - 0.5
                    && wy + r.height <= narrow_toolbar.y + narrow_toolbar.height + 0.5,
                "narrow {name} escapes wrapped toolbar bounds: wy={wy}, h={}, toolbar={narrow_toolbar:?}",
                r.height
            );
            for (prev_name, prev_box) in &narrow_boxes {
                assert!(
                    !rects_overlap(*prev_box, (wx, wy, r.width, r.height)),
                    "narrow {prev_name} overlaps {name}"
                );
            }
            narrow_boxes.push((name, (wx, wy, r.width, r.height)));
        }
        assert!(
            narrow_toolbar.y + narrow_toolbar.height <= narrow_palette.y + 0.5,
            "wrapped toolbar overlaps palette_row"
        );
        assert!(
            narrow_palette.y + narrow_palette.height <= narrow_scroll.y + 0.5,
            "palette_row overlaps scroll viewport"
        );
        assert!(
            narrow_scroll.y + narrow_scroll.height <= narrow_status_bar.y + 0.5,
            "scroll viewport overlaps status_bar"
        );
    }

    #[cfg(all(target_os = "linux", feature = "gtk-backend"))]
    #[test]
    fn gtk_toolbar_and_open_chooser_fit_inside_window_without_clipping() {
        use gtk4::prelude::*;

        let backend = platform_backend::make_backend(&format!(
            "NativeGuiRsDrawingBoardGtkLayout{}",
            std::process::id()
        ))
        .expect("gtk backend");
        let mut ui = Ui::new(backend);
        let mut doc = PaintDocument::new(800, 600).expect("document");
        doc.set_brush_size(3);
        let shell = build_drawing_board_shell(&mut ui, &doc);
        let (_, status_text) = paint_shell_core::shell_texts(&doc);
        ui.set_text(shell.status, &status_text)
            .expect("status text");
        ui.show(shell.window).expect("show shell window");

        fn find_button_with_text(root: &gtk4::Widget, needle: &str) -> Option<gtk4::Widget> {
            if let Some(btn) = root.downcast_ref::<gtk4::Button>() {
                let mut text_match = btn.label().as_deref() == Some(needle);
                if !text_match {
                    let mut stack = vec![btn.clone().upcast::<gtk4::Widget>()];
                    while let Some(node) = stack.pop() {
                        if let Some(lbl) = node.downcast_ref::<gtk4::Label>() {
                            if lbl.text().as_str() == needle {
                                text_match = true;
                                break;
                            }
                        }
                        let mut c = node.first_child();
                        while let Some(child) = c {
                            stack.push(child.clone());
                            c = child.next_sibling();
                        }
                    }
                }
                if text_match {
                    return Some(root.clone());
                }
            }
            let mut c = root.first_child();
            while let Some(child) = c {
                if let Some(found) = find_button_with_text(&child, needle) {
                    return Some(found);
                }
                c = child.next_sibling();
            }
            None
        }

        fn find_label_containing(root: &gtk4::Widget, needle: &str) -> Option<gtk4::Widget> {
            if let Some(lbl) = root.downcast_ref::<gtk4::Label>() {
                if lbl.text().as_str().contains(needle) {
                    return Some(root.clone());
                }
            }
            let mut c = root.first_child();
            while let Some(child) = c {
                if let Some(found) = find_label_containing(&child, needle) {
                    return Some(found);
                }
                c = child.next_sibling();
            }
            None
        }

        let start = std::time::Instant::now();
        let mut win_opt: Option<gtk4::Window> = None;
        while start.elapsed() < std::time::Duration::from_secs(3) {
            let _ = ui.dispatch_events(|_| {});
            while gtk4::glib::MainContext::default().iteration(false) {}
            let toplevels = gtk4::Window::toplevels();
            for i in 0..toplevels.n_items() {
                if let Some(w) = toplevels.item(i).and_downcast::<gtk4::Window>() {
                    if w.title().as_deref() == Some("Drawing Board") && w.width() > 0 {
                        win_opt = Some(w);
                    }
                }
            }
            if let Some(ref w) = win_opt {
                if w.width() >= 1280 {
                    if let Some(root_child) = w.child() {
                        if let Some(btn) = find_button_with_text(&root_child, "Open Image") {
                            if btn
                                .compute_bounds(&root_child)
                                .is_some_and(|b| b.width() > 0.0 && b.height() > 0.0)
                            {
                                for _ in 0..6 {
                                    let _ = ui.dispatch_events(|_| {});
                                    while gtk4::glib::MainContext::default().iteration(false) {}
                                    std::thread::sleep(std::time::Duration::from_millis(10));
                                }
                                break;
                            }
                        }
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }

        let gtk_win = win_opt.expect("Drawing Board GTK window must realize");
        let content_root = gtk_win.child().expect("gtk window child");
        let content_w = content_root.width() as f32;
        let content_h = content_root.height() as f32;
        assert!(
            content_w >= 1280.0 && content_h >= 780.0,
            "unexpected GTK window content size: {content_w}x{content_h}"
        );

        fn parent_gtk_box(widget: &gtk4::Widget) -> Option<gtk4::Box> {
            let mut cur = widget.parent();
            while let Some(p) = cur {
                if let Ok(b) = p.clone().downcast::<gtk4::Box>() {
                    return Some(b);
                }
                cur = p.parent();
            }
            None
        }

        fn find_drawing_area(root: &gtk4::Widget) -> Option<gtk4::Widget> {
            if root.is::<gtk4::DrawingArea>() {
                return Some(root.clone());
            }
            let mut c = root.first_child();
            while let Some(child) = c {
                if let Some(found) = find_drawing_area(&child) {
                    return Some(found);
                }
                c = child.next_sibling();
            }
            None
        }

        fn visible_child_bounds(
            container: &gtk4::Box,
            relative_to: &gtk4::Widget,
        ) -> Vec<(f32, f32, f32, f32)> {
            let mut out = Vec::new();
            let mut c = container.first_child();
            while let Some(child) = c {
                if child.should_layout() && child.is_visible() {
                    let b = child
                        .compute_bounds(relative_to)
                        .expect("child compute_bounds");
                    out.push((b.x(), b.y(), b.width(), b.height()));
                }
                c = child.next_sibling();
            }
            out
        }

        let open_widget =
            find_button_with_text(&content_root, "Open Image").expect("Open Image button");
        let open_bounds = open_widget
            .compute_bounds(&content_root)
            .expect("open_chooser compute_bounds");
        assert!(
            open_bounds.width() >= 135.0 && open_bounds.height() >= 30.0,
            "B-1720: open_chooser collapsed on GTK4: {open_bounds:?}"
        );
        assert!(
            open_bounds.x() >= 0.0 && open_bounds.x() + open_bounds.width() <= content_w + 0.5,
            "B-1720: open_chooser ({open_bounds:?}) overflows GTK4 window width ({content_w})"
        );

        let toolbar_box = parent_gtk_box(&open_widget).expect("toolbar GtkBox");
        let toolbar_bounds = toolbar_box
            .compute_bounds(&content_root)
            .expect("toolbar compute_bounds");
        let toolbar_children = visible_child_bounds(&toolbar_box, &content_root);
        assert_eq!(
            toolbar_children.len(),
            19,
            "expected all 19 visible toolbar controls in toolbar GtkBox"
        );
        for (i, &(x, y, w, h)) in toolbar_children.iter().enumerate() {
            assert!(
                w >= 30.0 && h >= 20.0,
                "GTK4 toolbar child {i} has degenerate size {w}x{h}"
            );
            assert!(
                x >= 0.0 && x + w <= content_w + 0.5,
                "B-1720: GTK4 toolbar child {i} overflows window width ({content_w}): x={x}, w={w}"
            );
            assert!(
                y >= toolbar_bounds.y() - 0.5
                    && y + h <= toolbar_bounds.y() + toolbar_bounds.height() + 0.5,
                "GTK4 toolbar child {i} escapes toolbar vertical bounds: y={y}, h={h}, toolbar={toolbar_bounds:?}"
            );
            for (j, &other) in toolbar_children.iter().enumerate().take(i) {
                assert!(
                    !rects_overlap(other, (x, y, w, h)),
                    "GTK4 toolbar children {j} ({other:?}) and {i} ({x},{y},{w},{h}) overlap"
                );
            }
        }

        let more_colors = find_button_with_text(&content_root, paint_shell_core::MORE_COLORS_LABEL)
            .expect("More colors button");
        let palette_box = parent_gtk_box(&more_colors).expect("palette_row GtkBox");
        let palette_bounds = palette_box
            .compute_bounds(&content_root)
            .expect("palette compute_bounds");
        assert!(
            palette_bounds.y() >= toolbar_bounds.y() + toolbar_bounds.height() - 0.5,
            "palette_row overlaps wrapped toolbar: toolbar={toolbar_bounds:?}, palette={palette_bounds:?}"
        );
        let palette_children = visible_child_bounds(&palette_box, &content_root);
        assert_eq!(
            palette_children.len(),
            18,
            "expected 16 swatches + active swatch + More colors in palette_row"
        );
        for (i, &(x, y, w, h)) in palette_children.iter().enumerate() {
            assert!(w > 0.0 && h > 0.0, "palette child {i} collapsed");
            assert!(
                x >= 0.0 && x + w <= content_w + 0.5,
                "palette child {i} overflows window width {content_w}: x={x}, w={w}"
            );
            for (j, &other) in palette_children.iter().enumerate().take(i) {
                assert!(
                    !rects_overlap(other, (x, y, w, h)),
                    "palette children {j} and {i} overlap: {other:?} vs ({x},{y},{w},{h})"
                );
            }
        }

        let canvas_widget = find_drawing_area(&content_root).expect("canvas DrawingArea");
        let canvas_bounds = canvas_widget
            .compute_bounds(&content_root)
            .expect("canvas compute_bounds");
        assert!(
            canvas_bounds.y() >= palette_bounds.y() + palette_bounds.height() - 0.5,
            "canvas overlaps palette_row: palette={palette_bounds:?}, canvas={canvas_bounds:?}"
        );
        assert!(
            canvas_bounds.width() >= 800.0 && canvas_bounds.height() >= 600.0,
            "canvas lost 800x600 size: {canvas_bounds:?}"
        );

        let status_widget = find_label_containing(&content_root, "800×600").expect("status label");
        let status_bounds = status_widget
            .compute_bounds(&content_root)
            .expect("status compute_bounds");
        assert!(
            status_bounds.x() >= 8.0,
            "B-1696: GTK4 status label must keep x >= 8 inset, got {:?}",
            status_bounds
        );
        assert!(
            status_bounds.y() >= canvas_bounds.y() + canvas_bounds.height() - 0.5
                && status_bounds.y() + status_bounds.height() <= content_h + 0.5,
            "status bar must sit below canvas inside window height {content_h}: status={status_bounds:?}, canvas={canvas_bounds:?}"
        );

        let _ = ui.remove(shell.window);
    }
}
