#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::cell::{Cell, RefCell};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::rc::Rc;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::declarative::{Button, Container, DeclarativeUi, FileChooserDialog, TextArea, Window};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{Color, Ui, UiEvent, WidgetId};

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
#[path = "common/notepad_core.rs"]
mod notepad_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsNotepad").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut window_id = WidgetId(0);
    let mut open_btn = WidgetId(0);
    let mut save_btn = WidgetId(0);
    let mut text_area = WidgetId(0);

    let mut app = Window::new("Notepad Clone")
        .bind_id(&mut window_id)
        .bg_color(Color::rgb(240, 240, 240))
        .child(
            Container::vertical()
                .percent_size(1.0, 1.0)
                .bg_color(Color::rgb(240, 240, 240))
                .child(
                    Container::horizontal()
                        .padding(8.0)
                        .gap(8.0, 8.0)
                        .bg_color(Color::rgb(220, 220, 220))
                        .child(
                            FileChooserDialog::new("Open File...")
                                .bind_id(&mut open_btn)
                                .size(120.0, 32.0)
                        )
                        .child(
                            Button::new("Save")
                                .bind_id(&mut save_btn)
                                .size(100.0, 32.0)
                        )
                )
                .child(
                    TextArea::new("")
                        .bind_id(&mut text_area)
                        .flex_grow(1.0)
                )
        );

    ui.render(&mut app).expect("failed to render declarative UI");

    // Add a basic menu bar as well
    let menu_id = ui.create_menu().expect("create menu");
    
    let file_menu = ui.add_submenu(menu_id, "File").expect("add File submenu");
    let mi_new = ui.add_menu_item(file_menu, "New").expect("add New");
    let mi_open = ui.add_menu_item(file_menu, "Open").expect("add Open");
    let mi_save = ui.add_menu_item(file_menu, "Save").expect("add Save");
    let mi_exit = ui.add_menu_item(file_menu, "Exit").expect("add Exit");

    let edit_menu = ui.add_submenu(menu_id, "Edit").expect("add Edit submenu");
    let mi_copy = ui.add_menu_item(edit_menu, "Copy").expect("add Copy");
    let mi_paste = ui.add_menu_item(edit_menu, "Paste").expect("add Paste");

    ui.attach_menu_to_window(window_id, menu_id).expect("attach menu");

    ui.set_size(window_id, 600, 480).unwrap();
    ui.compute_layout(window_id, 600.0, 480.0).unwrap();
    ui.show(window_id).expect("show window");
    // Library-managed resize: `dispatch_events` recomputes the layout whenever
    // the window is resized. No manual resize plumbing.
    ui.set_layout_root(window_id).expect("register layout root");

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window_id, move || {
        should_exit_close.set(true);
    })
    .expect("register close callback");

    let doc: Rc<RefCell<notepad_core::Document>> = Rc::new(RefCell::new(notepad_core::Document::new()));

    while !should_exit.get() {
        let mut load_file = None;
        let mut save_file = false;
        let mut new_document = false;
        let mut open_chooser = false;
        let mut copy_request = false;
        let mut paste_request = false;

        ui.dispatch_events(|event| {
            match event {
                UiEvent::WindowResized { .. } => {
                    // Handled by the library: the registered layout root is
                    // recomputed automatically on resize.
                }
                UiEvent::TextChanged { widget_id, text } => {
                    if widget_id == text_area {
                        doc.borrow_mut().set_text(text);
                    }
                }
                UiEvent::SelectionChanged { widget_id, selected, index: _ } => {
                    if widget_id == open_btn {
                        if let Some(path) = selected {
                            load_file = Some(path);
                        }
                    }
                }
                UiEvent::Clicked { widget_id } => {
                    if widget_id == save_btn {
                        save_file = true;
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_new {
                        new_document = true;
                    } else if item_id == mi_open {
                        // Reuses the toolbar's file-chooser flow.
                        open_chooser = true;
                    } else if item_id == mi_save {
                        save_file = true;
                    } else if item_id == mi_exit {
                        should_exit.set(true);
                    } else if item_id == mi_copy {
                        copy_request = true;
                    } else if item_id == mi_paste {
                        paste_request = true;
                    }
                }
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        if new_document {
            doc.borrow_mut().new_document();
            let _ = ui.set_text(text_area, "");
        }

        if open_chooser {
            let _ = ui.activate(open_btn);
        }

        if copy_request {
            let _ = ui.copy_to_clipboard(text_area);
        }

        if paste_request {
            let _ = ui.paste_from_clipboard(text_area);
            if let Some(text) = ui.widget(text_area).and_then(|spec| spec.text.clone()) {
                doc.borrow_mut().set_text(text);
            }
        }

        if let Some(path) = load_file {
            let result = doc.borrow_mut().open(std::path::Path::new(&path));
            let content = match result {
                Ok(()) => {
                    println!("Loaded file: {}", path);
                    doc.borrow().text().to_owned()
                }
                Err(err) => {
                    eprintln!("Failed to read file: {err}");
                    continue; // keep the current document untouched
                }
            };
            let _ = ui.set_text(text_area, &content);
        }

        if save_file {
            match doc.borrow_mut().save() {
                Ok(Some(path)) => println!("Saved to {}", path.display()),
                Ok(None) => println!("No file currently open to save to."),
                Err(err) => eprintln!("Failed to save file: {err}"),
            }
        }

        if !should_exit.get() {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend or Windows with --features windows-backend");
}

