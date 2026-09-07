#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::cell::Cell;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::collections::HashMap;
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
use std::cell::RefCell;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::declarative::{Button as DeclButton, Container, DeclarativeUi, Label, Window};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::Color;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{Ui, UiEvent, WidgetId};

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
#[derive(Default)]
struct CalculatorState {
    display: String,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
impl CalculatorState {
    fn press(&mut self, token: &str) {
        if token == "C" {
            self.display.clear();
        } else {
            self.display.push_str(token);
        }
    }
    fn display_text(&self) -> String {
        if self.display.is_empty() {
            "0".to_owned()
        } else {
            self.display.clone()
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn button_color(label: &str) -> Color {
    match label {
        "Clear" => Color::rgb(224, 57, 57),
        "=" | "＝" => Color::rgb(63, 145, 222),
        "÷" | "×" | "−" | "+" | "(" | ")" | "%" | "x²" | "√" => Color::rgb(214, 214, 214),
        _ => Color::rgb(205, 205, 205),
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn add_button_row(
    ui: &mut Ui<platform_backend::NativeBackend>,
    parent: WidgetId,
    buttons: &[(&str, &str, i32)],
    button_map: &mut HashMap<WidgetId, String>,
) {
    let mut row_node = Container::horizontal().gap(6.0, 6.0).flex_grow(1.0);
    let row_id = ui.render(&mut row_node).expect("row should render");
    ui.attach(parent, row_id).expect("row should attach");

    for &(label, token, width) in buttons {
        let mut btn_id = WidgetId(0);
        let mut btn_node = DeclButton::new(label)
            .bind_id(&mut btn_id)
            .flex_grow(width as f32) // Use width as a flex weight
            .bg_color(button_color(label));
        
        ui.render(&mut btn_node).expect("button should render");
        ui.attach(row_id, btn_id).expect("button should attach");
        button_map.insert(btn_id, token.to_owned());
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsCalculator").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut window_id = WidgetId(0);
    let mut display_id = WidgetId(0);
    let mut keypad_id = WidgetId(0);

    let mut app = Window::new("Calculator")
        .bind_id(&mut window_id)
        .bg_color(Color::rgb(231, 231, 231))
        .child(
            Container::vertical()
                .percent_size(1.0, 1.0)
                .padding(12.0)
                .gap(12.0, 12.0)
                .bg_color(Color::rgb(231, 231, 231))
                .child(
                    Label::new("0")
                        .bind_id(&mut display_id)
                        .flex_grow(0.2)
                        .bg_color(Color::rgb(244, 244, 244))
                )
                .child(
                    Container::vertical()
                        .bind_id(&mut keypad_id)
                        .flex_grow(0.8)
                        .gap(6.0, 6.0)
                        .bg_color(Color::rgb(231, 231, 231))
                )
        );

    ui.render(&mut app).expect("failed to render declarative UI");

    let mut button_map = HashMap::new();
    add_button_row(&mut ui, keypad_id, &[("7", "7", 42), ("8", "8", 42), ("9", "9", 42), ("÷", "/", 42), ("Undo", "UNDO", 42), ("Clear", "C", 42)], &mut button_map);
    add_button_row(&mut ui, keypad_id, &[("4", "4", 42), ("5", "5", 42), ("6", "6", 42), ("×", "*", 42), ("(", "(", 42), (")", ")", 42)], &mut button_map);
    add_button_row(&mut ui, keypad_id, &[("1", "1", 42), ("2", "2", 42), ("3", "3", 42), ("−", "-", 42), ("x²", "SQR", 42), ("√", "SQRT", 42)], &mut button_map);
    add_button_row(&mut ui, keypad_id, &[("0", "0", 42), (".", ".", 42), ("%", "%", 42), ("+", "+", 42), ("＝", "=", 90)], &mut button_map);

    let menu_id = ui.create_menu().expect("create menu");
    
    let view_menu = ui.add_submenu(menu_id, "View").expect("add View");
    let mi_standard = ui.add_menu_item(view_menu, "Standard").expect("add Standard");
    let mi_scientific = ui.add_menu_item(view_menu, "Scientific").expect("add Scientific");

    let edit_menu = ui.add_submenu(menu_id, "Edit").expect("add Edit");
    let mi_copy = ui.add_menu_item(edit_menu, "Copy").expect("add Copy");
    let mi_paste = ui.add_menu_item(edit_menu, "Paste").expect("add Paste");

    let help_menu = ui.add_submenu(menu_id, "Help").expect("add Help");
    let mi_about = ui.add_menu_item(help_menu, "About").expect("add About");

    ui.attach_menu_to_window(window_id, menu_id).expect("attach menu");

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window_id, move || {
        should_exit_close.set(true);
    }).expect("register close callback");

    ui.set_size(window_id, 318, 322).unwrap();
    ui.compute_layout(window_id, 318.0, 322.0).unwrap();
    ui.show(window_id).expect("show window");

    let calculator_state = Rc::new(RefCell::new(CalculatorState::default()));
    let pending_display = Rc::new(RefCell::new(None::<String>));
    let mut my_clipboard = String::new();

    while !should_exit.get() {
        let state_for_loop = Rc::clone(&calculator_state);
        let pending_display_for_loop = Rc::clone(&pending_display);
        let mut resize_pending = None;
        let mut show_about = false;

        ui.dispatch_events(|event| {
            match event {
                UiEvent::Clicked { widget_id } => {
                    if let Some(token) = button_map.get(&widget_id) {
                        let mut state = state_for_loop.borrow_mut();
                        state.press(token);
                        let text = state.display_text();
                        *pending_display_for_loop.borrow_mut() = Some(text);
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_copy {
                        my_clipboard = state_for_loop.borrow().display_text();
                        *pending_display_for_loop.borrow_mut() = Some("Copied!".to_owned());
                    } else if item_id == mi_paste {
                        if !my_clipboard.is_empty() {
                            let mut state = state_for_loop.borrow_mut();
                            state.display = my_clipboard.clone();
                            *pending_display_for_loop.borrow_mut() = Some(state.display_text());
                        } else {
                            *pending_display_for_loop.borrow_mut() = Some("Empty Paste!".to_owned());
                        }
                    } else if item_id == mi_about {
                        *pending_display_for_loop.borrow_mut() = Some("Calc v1.0".to_owned());
                    } else if item_id == mi_standard {
                        let mut state = state_for_loop.borrow_mut();
                        state.display.clear();
                        *pending_display_for_loop.borrow_mut() = Some(state.display_text());
                    } else if item_id == mi_scientific {
                        *pending_display_for_loop.borrow_mut() = Some("Scientific Mode".to_owned());
                    }
                }
                UiEvent::WindowResized { widget_id, width, height } => {
                    if widget_id == window_id {
                        resize_pending = Some((width, height));
                    }
                }
                _ => {}
            }
        }).expect("dispatch should succeed");

        if let Some((w, h)) = resize_pending {
            ui.compute_layout(window_id, w as f32, h as f32).unwrap();
        }

        if let Some(text) = pending_display.borrow_mut().take() {
            let _ = ui.set_text(display_id, &text);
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
