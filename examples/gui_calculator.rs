#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::cell::Cell;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::cell::RefCell;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::collections::HashMap;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::rc::Rc;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::declarative::{Button as DeclButton, Container, DeclarativeUi, Label, Window};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::Color;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::{Ui, UiEvent, WidgetId};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/calculator_core.rs"]
mod calculator_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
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
    all(target_os = "macos", feature = "cocoa-backend"),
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
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsCalculator").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut window_id = WidgetId(0);
    let mut display_id = WidgetId(0);
    let mut status_id = WidgetId(0);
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
                        .flex_grow(0.22)
                        .bg_color(Color::rgb(244, 244, 244)),
                )
                .child(
                    // Status line: transient menu feedback lives here, never
                    // in the calculator display (B-036).
                    Container::horizontal()
                        .flex_grow(0.08)
                        .bg_color(Color::rgb(231, 231, 231))
                        .child(
                            Label::new("")
                                .bind_id(&mut status_id)
                                .flex_grow(1.0)
                                .bg_color(Color::rgb(244, 244, 244)),
                        ),
                )
                .child(
                    Container::vertical()
                        .bind_id(&mut keypad_id)
                        .flex_grow(0.7)
                        .gap(6.0, 6.0)
                        .bg_color(Color::rgb(231, 231, 231)),
                ),
        );

    ui.render(&mut app)
        .expect("failed to render declarative UI");

    let mut button_map = HashMap::new();
    add_button_row(
        &mut ui,
        keypad_id,
        &[
            ("7", "7", 42),
            ("8", "8", 42),
            ("9", "9", 42),
            ("÷", "/", 42),
            ("Undo", "UNDO", 42),
            ("Clear", "C", 42),
        ],
        &mut button_map,
    );
    add_button_row(
        &mut ui,
        keypad_id,
        &[
            ("4", "4", 42),
            ("5", "5", 42),
            ("6", "6", 42),
            ("×", "*", 42),
            ("(", "(", 42),
            (")", ")", 42),
        ],
        &mut button_map,
    );
    add_button_row(
        &mut ui,
        keypad_id,
        &[
            ("1", "1", 42),
            ("2", "2", 42),
            ("3", "3", 42),
            ("−", "-", 42),
            ("x²", "SQR", 42),
            ("√", "SQRT", 42),
        ],
        &mut button_map,
    );
    add_button_row(
        &mut ui,
        keypad_id,
        &[
            ("0", "0", 42),
            (".", ".", 42),
            ("%", "%", 42),
            ("+", "+", 42),
            ("＝", "=", 90),
        ],
        &mut button_map,
    );

    // Scientific keys are hidden in Standard mode (View menu, B-036).
    let scientific_ids: Vec<WidgetId> = button_map
        .iter()
        .filter(|(_, token)| matches!(token.as_str(), "(" | ")" | "%" | "SQR" | "SQRT"))
        .map(|(id, _)| *id)
        .collect();

    let menu_id = ui.create_menu().expect("create menu");

    let view_menu = ui.add_submenu(menu_id, "View").expect("add View");
    let mi_standard = ui
        .add_menu_item(view_menu, "Standard")
        .expect("add Standard");
    let mi_scientific = ui
        .add_menu_item(view_menu, "Scientific")
        .expect("add Scientific");

    let edit_menu = ui.add_submenu(menu_id, "Edit").expect("add Edit");
    let mi_copy = ui.add_menu_item(edit_menu, "Copy").expect("add Copy");
    let mi_paste = ui.add_menu_item(edit_menu, "Paste").expect("add Paste");

    let help_menu = ui.add_submenu(menu_id, "Help").expect("add Help");
    let mi_about = ui.add_menu_item(help_menu, "About").expect("add About");

    ui.attach_menu_to_window(window_id, menu_id)
        .expect("attach menu");

    // The View modes are one radio group (CAP-027): the checked row always
    // mirrors the active layout.
    ui.declare_menu_radio_group(&[mi_standard, mi_scientific])
        .expect("declare View mode group");
    let _ = ui.set_menu_item_checked(mi_scientific, true);

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window_id, move || {
        should_exit_close.set(true);
    })
    .expect("register close callback");

    ui.set_size(window_id, 318, 322).unwrap();
    ui.compute_layout(window_id, 318.0, 322.0).unwrap();
    ui.show(window_id).expect("show window");
    // Library-managed resize: `dispatch_events` recomputes the layout whenever
    // the window is resized. No manual resize plumbing.
    ui.set_layout_root(window_id).expect("register layout root");

    let calculator_state = Rc::new(RefCell::new(calculator_core::Calculator::new()));
    let pending_display = Rc::new(RefCell::new(None::<String>));
    let mut copy_requested = false;
    let mut paste_requested = false;
    let mut scientific_mode = true;
    let mut window_size: (i32, i32) = (318, 322);

    while !should_exit.get() {
        let state_for_loop = Rc::clone(&calculator_state);
        let pending_display_for_loop = Rc::clone(&pending_display);
        let mut mode_toggle: Option<bool> = None;
        let mut pending_status: Option<String> = None;

        ui.dispatch_events(|event| {
            match event {
                UiEvent::Clicked { widget_id } => {
                    if let Some(token) = button_map.get(&widget_id) {
                        let mut state = state_for_loop.borrow_mut();
                        state.press(token);
                        *pending_display_for_loop.borrow_mut() = Some(state.display());
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_copy {
                        copy_requested = true;
                    } else if item_id == mi_paste {
                        paste_requested = true;
                    } else if item_id == mi_about {
                        pending_status =
                            Some("Calculator — native-gui-rs demo (v0.1.1)".to_owned());
                    } else if item_id == mi_standard {
                        mode_toggle = Some(false);
                    } else if item_id == mi_scientific {
                        mode_toggle = Some(true);
                    }
                }
                UiEvent::WindowResized { width, height, .. } => {
                    // The layout itself is library-managed (`set_layout_root`);
                    // the size is tracked so mode toggles can relayout.
                    window_size = (width, height);
                }
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        if let Some(scientific) = mode_toggle {
            if scientific != scientific_mode {
                scientific_mode = scientific;
                for id in &scientific_ids {
                    if scientific {
                        let _ = ui.show(*id);
                    } else {
                        let _ = ui.hide(*id);
                    }
                }
                let _ = ui.compute_layout(window_id, window_size.0 as f32, window_size.1 as f32);
                let _ = ui.set_menu_item_checked(
                    if scientific {
                        mi_scientific
                    } else {
                        mi_standard
                    },
                    true,
                );
            }
            pending_status = Some(if scientific {
                "Scientific mode".to_owned()
            } else {
                "Standard mode".to_owned()
            });
        }

        if copy_requested {
            pending_status = Some(if ui.copy_to_clipboard(display_id).is_ok() {
                "Copied".to_owned()
            } else {
                "Copy failed".to_owned()
            });
        }

        if paste_requested {
            if ui.paste_from_clipboard(display_id).is_ok() {
                let pasted = ui
                    .widget(display_id)
                    .and_then(|spec| spec.text.clone())
                    .unwrap_or_default();
                if pasted.is_empty() {
                    pending_status = Some("Clipboard is empty".to_owned());
                } else {
                    let mut state = calculator_state.borrow_mut();
                    state.set_display(pasted);
                    *pending_display.borrow_mut() = Some(state.display());
                    pending_status = Some("Pasted".to_owned());
                }
            } else {
                pending_status = Some("Paste failed".to_owned());
            }
        }

        if let Some(status) = pending_status {
            let _ = ui.set_text(status_id, &status);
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
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
