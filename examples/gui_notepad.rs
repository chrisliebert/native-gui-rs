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
use std::fs;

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
    let _ = ui.add_menu_item(file_menu, "New").expect("add New");
    let _ = ui.add_menu_item(file_menu, "Open").expect("add Open");
    let _ = ui.add_menu_item(file_menu, "Save").expect("add Save");
    let _ = ui.add_menu_item(file_menu, "Exit").expect("add Exit");

    let edit_menu = ui.add_submenu(menu_id, "Edit").expect("add Edit submenu");
    let _ = ui.add_menu_item(edit_menu, "Copy").expect("add Copy");
    let _ = ui.add_menu_item(edit_menu, "Paste").expect("add Paste");

    ui.attach_menu_to_window(window_id, menu_id).expect("attach menu");

    ui.set_size(window_id, 600, 480).unwrap();
    ui.compute_layout(window_id, 600.0, 480.0).unwrap();
    ui.show(window_id).expect("show window");

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window_id, move || {
        should_exit_close.set(true);
    })
    .expect("register close callback");

    let current_file: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let current_text: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));

    while !should_exit.get() {
        let mut resize_pending = None;
        let mut load_file = None;
        let mut save_file = false;

        ui.dispatch_events(|event| {
            match event {
                UiEvent::WindowResized { widget_id, width, height } => {
                    if widget_id == window_id {
                        resize_pending = Some((width, height));
                    }
                }
                UiEvent::TextChanged { widget_id, text } => {
                    if widget_id == text_area {
                        *current_text.borrow_mut() = text;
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
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        if let Some((w, h)) = resize_pending {
            ui.compute_layout(window_id, w as f32, h as f32).unwrap();
        }

        if let Some(path) = load_file {
            match fs::read_to_string(&path) {
                Ok(content) => {
                    let _ = ui.set_text(text_area, &content);
                    *current_text.borrow_mut() = content;
                    *current_file.borrow_mut() = Some(path.clone());
                    println!("Loaded file: {}", path);
                }
                Err(e) => {
                    eprintln!("Failed to read file: {}", e);
                }
            }
        }

        if save_file {
            let path_opt = current_file.borrow().clone();
            if let Some(path) = path_opt {
                let content = current_text.borrow().clone();
                match fs::write(&path, &content) {
                    Ok(_) => println!("Saved to {}", path),
                    Err(e) => eprintln!("Failed to save file: {}", e),
                }
            } else {
                println!("No file currently open to save to.");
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

