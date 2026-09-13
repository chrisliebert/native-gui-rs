//! Native paint application shell (PA-101b / B-273).
//!
//! MS Paint-style editor built on the shared API: a toolbar with tools, brush
//! size and a palette; a `Canvas` that displays the document through
//! `Ui::set_canvas_surface`; pointer painting mapped to image pixels; menus,
//! shortcuts, and a status line. The pixel engine lives in
//! `examples/common/paint_core.rs` (PA-100); design: `docs/prd-paint-app.md`.
//!
//! Smoke self-demo (used by verification and CI):
//! - `NGRS_PAINT_SELF_DEMO=<image>` opens the image and draws a red diagonal.
//! - `NGRS_PAINT_SELF_SAVE=<out.(png|jpg)>` saves the edited document.
//! - `NGRS_PAINT_AUTOCLOSE_MS=<ms>` closes the window automatically.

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
#[path = "common/paint_core.rs"]
mod paint_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::path::Path;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::time::{Duration, Instant};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{
    Backend, CanvasSurface, Color, ContainerDirection, MenuItemId, Ui, UiEvent, WidgetId,
    WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use paint_core::{PaintDocument, PaintTool, StrokeOutcome};

/// Fixed palette swatches (name for accessibility, fill color).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
const PALETTE: &[(&str, Color)] = &[
    ("Black", Color::rgb(0, 0, 0)),
    ("White", Color::rgb(255, 255, 255)),
    ("Gray", Color::rgb(128, 128, 128)),
    ("Dark red", Color::rgb(120, 20, 20)),
    ("Red", Color::rgb(220, 30, 30)),
    ("Orange", Color::rgb(245, 130, 32)),
    ("Yellow", Color::rgb(250, 220, 60)),
    ("Green", Color::rgb(60, 170, 70)),
    ("Teal", Color::rgb(30, 150, 150)),
    ("Light blue", Color::rgb(170, 200, 240)),
    ("Blue", Color::rgb(40, 80, 200)),
    ("Dark blue", Color::rgb(20, 40, 90)),
    ("Purple", Color::rgb(120, 60, 180)),
    ("Pink", Color::rgb(240, 130, 180)),
    ("Brown", Color::rgb(150, 90, 50)),
    ("Light green", Color::rgb(180, 230, 180)),
];

/// Menu item handles captured at creation; compared in the event loop.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
struct MenuItems {
    new: MenuItemId,
    open: MenuItemId,
    save: MenuItemId,
    undo: MenuItemId,
    redo: MenuItemId,
    clear: MenuItemId,
    about: MenuItemId,
}

/// Publishes the document's pixels as the canvas surface.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn apply_surface<B: Backend>(
    ui: &mut Ui<B>,
    canvas: WidgetId,
    doc: &PaintDocument,
) -> Result<(), String> {
    let surface =
        CanvasSurface::from_rgba(doc.width(), doc.height(), doc.image().pixels().to_vec())
            .map_err(|error| error.to_string())?;
    ui.set_canvas_surface(canvas, &surface)
        .map_err(|error| error.to_string())
}

/// Window title and status line for the current document state.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn chrome_texts(doc: &PaintDocument) -> (String, String) {
    let name = doc
        .path()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("Untitled");
    let mark = if doc.dirty() { " *" } else { "" };
    let state = if doc.dirty() { "modified" } else { "saved" };
    (
        format!("Paint — {name}{mark}"),
        format!(
            "{}×{} · {} · {name} · {state}",
            doc.width(),
            doc.height(),
            doc.tool().label()
        ),
    )
}

/// Saves by extension so a JPEG source round-trips as JPEG (alpha flattened).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn save_document(doc: &mut PaintDocument, path: &Path) -> Result<(), String> {
    let is_jpeg = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg")
        })
        .unwrap_or(false);
    if is_jpeg {
        doc.save_jpeg(path, 90).map_err(|error| error.to_string())
    } else {
        doc.save_png(path).map_err(|error| error.to_string())
    }
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
fn main() {
    native_main();
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
fn main() {
    native_main();
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn native_main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsPaint").expect("backend should be created");
    let mut ui = Ui::new(backend);
    let mut doc = PaintDocument::new(800, 600).expect("document should be created");
    doc.set_brush_size(3);

    // Window and root column.
    let window = ui
        .create(WidgetKind::Window, Some("Paint"))
        .expect("window should be created");
    ui.set_size(window, 1120, 780).expect("window size");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root direction");
    ui.attach(window, root).expect("attach root");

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
    let item_exit = ui.add_menu_item(file_menu, "Exit").expect("exit item");
    let edit_menu = ui.add_submenu(menu_bar, "Edit").expect("edit menu");
    let item_undo = ui
        .add_menu_item_with_shortcut(edit_menu, "Undo", Some("Ctrl+Z"))
        .expect("undo item");
    let item_redo = ui
        .add_menu_item_with_shortcut(edit_menu, "Redo", Some("Ctrl+Y"))
        .expect("redo item");
    let item_clear = ui.add_menu_item(edit_menu, "Clear").expect("clear item");
    let help_menu = ui.add_submenu(menu_bar, "Help").expect("help menu");
    let item_about = ui
        .add_menu_item(help_menu, "About Paint")
        .expect("about item");
    ui.attach_menu_to_window(window, menu_bar)
        .expect("attach menu bar");
    let menu_items = MenuItems {
        new: item_new,
        open: item_open,
        save: item_save,
        undo: item_undo,
        redo: item_redo,
        clear: item_clear,
        about: item_about,
    };

    // Toolbar: tools, brush size, palette, open chooser.
    let toolbar = ui
        .create(WidgetKind::Container, None)
        .expect("toolbar should be created");
    ui.set_container_direction(toolbar, ContainerDirection::Horizontal)
        .expect("toolbar direction");
    ui.set_size(toolbar, 1100, 40).expect("toolbar size");
    ui.attach(root, toolbar).expect("attach toolbar");

    let mut tool_buttons: Vec<(WidgetId, PaintTool)> = Vec::new();
    for tool in PaintTool::all() {
        let button = ui
            .create(WidgetKind::Button, Some(tool.label()))
            .expect("tool button");
        ui.set_size(button, 76, 30).expect("tool button size");
        ui.set_tooltip(button, &format!("{} tool", tool.label()))
            .ok();
        ui.attach(toolbar, button).expect("attach tool button");
        tool_buttons.push((button, tool));
    }

    let size_label = ui
        .create(WidgetKind::Label, Some("Size"))
        .expect("size label");
    ui.set_size(size_label, 40, 30).expect("size label size");
    ui.attach(toolbar, size_label).expect("attach size label");
    let size_spin = ui.create(WidgetKind::SpinBox, None).expect("size spin");
    ui.set_range(size_spin, 1, 32).expect("size range");
    ui.set_value(size_spin, 3).expect("size value");
    ui.set_size(size_spin, 64, 30).expect("size spin size");
    ui.attach(toolbar, size_spin).expect("attach size spin");

    let mut palette_buttons: Vec<(WidgetId, Color)> = Vec::new();
    for (name, color) in PALETTE {
        let swatch = ui
            .create(WidgetKind::Button, Some(""))
            .expect("palette swatch");
        ui.set_size(swatch, 26, 26).expect("swatch size");
        ui.set_background_color(swatch, *color)
            .expect("swatch color");
        let _ = ui.set_accessible_name(swatch, name);
        ui.attach(toolbar, swatch).expect("attach swatch");
        palette_buttons.push((swatch, *color));
    }

    let open_chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Open Image…"))
        .expect("file chooser");
    ui.set_size(open_chooser, 130, 30).expect("chooser size");
    ui.attach(toolbar, open_chooser).expect("attach chooser");

    // Scrollable document area with the canvas.
    let scroll = ui
        .create(WidgetKind::Container, None)
        .expect("scroll container");
    ui.set_container_scroll(scroll, true, true)
        .expect("scroll policy");
    ui.set_size(scroll, 1100, 670).expect("scroll size");
    ui.attach(root, scroll).expect("attach scroll");
    let canvas = ui
        .create(WidgetKind::Canvas, None)
        .expect("canvas should be created");
    ui.set_size(canvas, 800, 600).expect("canvas size");
    ui.attach(scroll, canvas).expect("attach canvas");
    let _ = ui.set_accessible_name(canvas, "Drawing canvas");

    let status = ui
        .create(WidgetKind::Label, Some(""))
        .expect("status label");
    ui.set_size(status, 1100, 24).expect("status size");
    ui.attach(root, status).expect("attach status");

    ui.set_layout_root(window).expect("layout root");

    let sync_chrome = |ui: &mut Ui<platform_backend::NativeBackend>, doc: &PaintDocument| {
        let (title, status_text) = chrome_texts(doc);
        let _ = ui.set_text(window, &title);
        let _ = ui.set_text(status, &status_text);
    };

    let report_surface_error = |ui: &mut Ui<platform_backend::NativeBackend>, error: String| {
        let _ = ui.set_text(status, &format!("Canvas display unavailable: {error}"));
    };

    // Self-demo for smoke runs: open, edit, and optionally save.
    if let Ok(path) = std::env::var("NGRS_PAINT_SELF_DEMO") {
        match PaintDocument::open(Path::new(&path)) {
            Ok(loaded) => {
                doc = loaded;
                let _ = ui.set_size(canvas, doc.width() as i32, doc.height() as i32);
            }
            Err(error) => eprintln!("[gui_paint] self-demo open failed: {error}"),
        }
        doc.set_primary([220, 30, 30, 255]);
        doc.set_tool(PaintTool::Line);
        doc.begin_stroke(8, 8);
        doc.stroke_to(doc.width() as i32 - 8, doc.height() as i32 - 8);
        doc.end_stroke();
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
    if let Ok(out) = std::env::var("NGRS_PAINT_SELF_SAVE") {
        match save_document(&mut doc, Path::new(&out)) {
            Ok(()) => println!("[gui_paint] self-demo saved {out}"),
            Err(error) => println!("[gui_paint] self-demo save failed: {error}"),
        }
    }
    sync_chrome(&mut ui, &doc);

    ui.show(window).expect("show should succeed");

    let autoclose = std::env::var("NGRS_PAINT_AUTOCLOSE_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    let started = Instant::now();
    let mut running = true;
    let mut last_pointer = (0i32, 0i32);

    while running {
        while let Ok(Some(event)) = ui.poll_event() {
            match event {
                UiEvent::Clicked { widget_id } => {
                    if let Some((_, tool)) = tool_buttons.iter().find(|(id, _)| *id == widget_id) {
                        doc.set_tool(*tool);
                    } else if let Some((_, color)) =
                        palette_buttons.iter().find(|(id, _)| *id == widget_id)
                    {
                        doc.set_primary([color.r, color.g, color.b, 255]);
                    }
                    sync_chrome(&mut ui, &doc);
                }
                UiEvent::ValueChanged { widget_id, value } if widget_id == size_spin => {
                    doc.set_brush_size(value.max(1) as u32);
                    sync_chrome(&mut ui, &doc);
                }
                UiEvent::PointerDown {
                    widget_id,
                    x,
                    y,
                    button,
                } if widget_id == canvas && button == 1 => {
                    let (image_x, image_y) = (x.max(0.0) as i32, y.max(0.0) as i32);
                    last_pointer = (image_x, image_y);
                    match doc.begin_stroke(image_x, image_y) {
                        StrokeOutcome::Picked(_) | StrokeOutcome::Committed => {
                            if let Err(error) = apply_surface(&mut ui, canvas, &doc) {
                                report_surface_error(&mut ui, error);
                            }
                        }
                        StrokeOutcome::Started | StrokeOutcome::Busy | StrokeOutcome::NoOp => {}
                    }
                }
                UiEvent::PointerMove { widget_id, x, y } if widget_id == canvas => {
                    let (image_x, image_y) = (x.max(0.0) as i32, y.max(0.0) as i32);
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
                        let (_, status_text) = chrome_texts(&doc);
                        let _ = ui
                            .set_text(status, &format!("{status_text} · pos {image_x},{image_y}"));
                    }
                }
                UiEvent::PointerUp { widget_id, .. } if widget_id == canvas => {
                    if doc.stroke_active() {
                        doc.end_stroke();
                        if let Err(error) = apply_surface(&mut ui, canvas, &doc) {
                            report_surface_error(&mut ui, error);
                        }
                        sync_chrome(&mut ui, &doc);
                    }
                }
                UiEvent::KeyDown {
                    widget_id,
                    key,
                    ctrl,
                    shift: _,
                    alt: _,
                } if widget_id == canvas => {
                    let normalized = key.to_lowercase();
                    if ctrl {
                        match normalized.as_str() {
                            "z" => {
                                doc.undo();
                                let _ = apply_surface(&mut ui, canvas, &doc);
                                sync_chrome(&mut ui, &doc);
                            }
                            "y" => {
                                doc.redo();
                                let _ = apply_surface(&mut ui, canvas, &doc);
                                sync_chrome(&mut ui, &doc);
                            }
                            _ => {}
                        }
                    } else {
                        let tool = match normalized.as_str() {
                            "p" => Some(PaintTool::Pencil),
                            "e" => Some(PaintTool::Eraser),
                            "l" => Some(PaintTool::Line),
                            "r" => Some(PaintTool::Rectangle),
                            "o" => Some(PaintTool::Ellipse),
                            "f" => Some(PaintTool::FloodFill),
                            "i" => Some(PaintTool::Eyedropper),
                            _ => None,
                        };
                        if let Some(tool) = tool {
                            doc.set_tool(tool);
                        } else if normalized == "[" || normalized == "bracketleft" {
                            doc.set_brush_size(doc.brush_size().saturating_sub(1).max(1));
                            let _ = ui.set_value(size_spin, doc.brush_size() as i32);
                        } else if normalized == "]" || normalized == "bracketright" {
                            doc.set_brush_size(doc.brush_size() + 1);
                            let _ = ui.set_value(size_spin, doc.brush_size() as i32);
                        }
                        sync_chrome(&mut ui, &doc);
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    ..
                } if widget_id == open_chooser => {
                    if let Some(path) = selected {
                        match PaintDocument::open(Path::new(&path)) {
                            Ok(loaded) => {
                                doc = loaded;
                                let _ =
                                    ui.set_size(canvas, doc.width() as i32, doc.height() as i32);
                                let _ = apply_surface(&mut ui, canvas, &doc);
                            }
                            Err(error) => {
                                let _ = ui.set_text(status, &format!("Open failed: {error}"));
                            }
                        }
                        sync_chrome(&mut ui, &doc);
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } if item_id == item_exit => {
                    let _ = ui.remove(window);
                    running = false;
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
                    );
                }
                UiEvent::WindowClosed { widget_id } if widget_id == window => {
                    running = false;
                }
                _ => {}
            }
        }

        if let Some(limit) = autoclose {
            if started.elapsed() >= Duration::from_millis(limit) {
                running = false;
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }

    println!("[gui_paint] event loop finished");
}

/// Applies one menu command; kept as a free function so the event loop stays
/// readable and the `Ui` borrow stays scoped.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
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
) {
    let MenuItems {
        new: item_new,
        open: item_open,
        save: item_save,
        undo: item_undo,
        redo: item_redo,
        clear: item_clear,
        about: item_about,
    } = *menu_items;
    if item_id == item_open {
        let _ = ui.activate(open_chooser);
        return;
    }
    if item_id == item_new {
        if let Ok(fresh) = PaintDocument::new(800, 600) {
            *doc = fresh;
            let _ = ui.set_size(canvas, 800, 600);
            let _ = apply_surface(ui, canvas, doc);
        }
    } else if item_id == item_save {
        let path = doc
            .path()
            .map(|path| path.to_path_buf())
            .unwrap_or_else(|| {
                let dir = ui.app_data_dir().unwrap_or_else(|_| std::env::temp_dir());
                dir.join("native-gui-rs").join("paint").join("untitled.png")
            });
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match save_document(doc, &path) {
            Ok(()) => println!("[gui_paint] saved {}", path.display()),
            Err(error) => {
                let _ = ui.set_text(status, &format!("Save failed: {error}"));
                return;
            }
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
            "Paint — native MS Paint-style editor on native-gui-rs (PA-101b)",
        );
        return;
    }
    let (title, status_text) = chrome_texts(doc);
    let _ = ui.set_text(window, &title);
    let _ = ui.set_text(status, &status_text);
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires Linux with --features gtk-backend or Windows with --features windows-backend"
    );
}
