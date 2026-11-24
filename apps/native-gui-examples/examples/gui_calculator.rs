//! Desktop calculator demonstration.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1676).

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

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::cell::Cell;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::cell::RefCell;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::collections::HashMap;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::rc::Rc;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::declarative::{Button as DeclButton, Container, DeclarativeUi, Label, Window};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::Color;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{Backend, Theme, ThemeMode, ThemeOverride, Ui, UiEvent, WidgetId};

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
#[path = "common/calculator_core.rs"]
mod calculator_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn button_color(label: &str, mode: ThemeMode) -> Color {
    match (label, mode) {
        ("Clear", ThemeMode::Light) => Color::rgb(224, 57, 57),
        ("Clear", ThemeMode::Dark) => Color::rgb(0xB0, 0x3A, 0x3A),
        ("=" | "＝", ThemeMode::Light) => Color::rgb(63, 145, 222),
        ("=" | "＝", ThemeMode::Dark) => Color::rgb(0x3A, 0x78, 0xC2),
        ("÷" | "×" | "−" | "+" | "(" | ")" | "%" | "x²" | "√", ThemeMode::Light) => {
            Color::rgb(214, 214, 214)
        }
        ("÷" | "×" | "−" | "+" | "(" | ")" | "%" | "x²" | "√", ThemeMode::Dark) => {
            Color::rgb(0x3A, 0x3A, 0x3A)
        }
        (_, ThemeMode::Light) => Color::rgb(205, 205, 205),
        (_, ThemeMode::Dark) => Color::rgb(0x33, 0x33, 0x33),
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn add_button_row(
    ui: &mut Ui<platform_backend::NativeBackend>,
    parent: WidgetId,
    buttons: &[(&str, &str, i32)],
    button_map: &mut HashMap<WidgetId, String>,
    theme: &Theme,
) {
    let gap = theme.spacing.sm as f32;
    let mut row_node = Container::horizontal()
        .min_size(388.0, 36.0)
        .gap(gap, gap)
        .flex_grow(1.0);
    let row_id = ui.render(&mut row_node).expect("row should render");
    ui.attach(parent, row_id).expect("row should attach");
    let _ = ui.set_min_size(row_id, 388, 36);

    for &(label, token, width) in buttons {
        let mut btn_id = WidgetId(0);
        let mut btn_node = DeclButton::new(label)
            .bind_id(&mut btn_id)
            .flex_grow(width as f32) // Use width as a flex weight
            .bg_color(button_color(label, theme.mode));

        ui.render(&mut btn_node).expect("button should render");
        ui.attach(row_id, btn_id).expect("button should attach");
        let _ = ui.set_min_size(btn_id, width, 36);
        button_map.insert(btn_id, token.to_owned());
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let tour = showcase_forms::calculator_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return;
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        let _ = platform_backend::run_app(
            "NativeGuiRsCalculator",
            "Calculator",
            showcase::Showcased::from_env(showcase_forms::ShowcaseCalculatorApp::new(), tour),
        );
        return;
    }

    let backend = platform_backend::make_backend("NativeGuiRsCalculator").expect("create backend");
    let mut ui = Ui::new(backend);

    // DX-010 demo-styling contract: app-style examples adopt the built-in
    // theme at startup and derive insets and faces from the theme scale, so
    // one composition reads natively (dark background, consistent rhythm) on
    // every backend and stays reproducible for captures.
    ui.set_theme_mode(ThemeMode::Dark)
        .expect("apply dark theme");
    let theme = ui.theme().clone();
    let spacing = theme.spacing;
    let bg = theme.colors.background;
    let face = theme.colors.surface;

    let mut window_id = WidgetId(0);
    let mut display_id = WidgetId(0);
    let mut status_id = WidgetId(0);
    let mut keypad_id = WidgetId(0);

    let mut app = Window::new("Calculator")
        .size(420.0, 520.0)
        .bind_id(&mut window_id)
        .bg_color(bg)
        .child(
            Container::vertical()
                .size(388.0, 348.0)
                .percent_size(1.0, 1.0)
                .padding(spacing.lg as f32)
                .gap(spacing.md as f32, spacing.md as f32)
                .bg_color(bg)
                .child(
                    Label::new("0")
                        .bind_id(&mut display_id)
                        .min_size(388.0, 48.0)
                        .flex_grow(0.22)
                        .bg_color(face),
                )
                .child(
                    // Status line: transient menu feedback lives here, never
                    // in the calculator display (B-036).
                    Container::horizontal()
                        .min_size(388.0, 20.0)
                        .flex_grow(0.08)
                        .bg_color(bg)
                        .child(
                            Label::new("")
                                .bind_id(&mut status_id)
                                .min_size(388.0, 20.0)
                                .flex_grow(1.0)
                                .bg_color(face),
                        ),
                )
                .child(
                    Container::vertical()
                        .bind_id(&mut keypad_id)
                        .min_size(388.0, 168.0)
                        .flex_grow(0.7)
                        .gap(spacing.md as f32, spacing.md as f32)
                        .bg_color(bg),
                ),
        );

    ui.render(&mut app)
        .expect("failed to render declarative UI");

    let _ = ui.set_min_size(display_id, 388, 48);
    let _ = ui.set_min_size(status_id, 388, 20);
    let _ = ui.set_min_size(keypad_id, 388, 288);

    // Heading typography from the theme scale (portable `FontSize`
    // override; per-widget padding stays out - typed Win32/Cocoa refusal).
    ui.set_theme_override(
        display_id,
        ThemeOverride::FontSize(theme.typography.title_size),
    )
    .expect("display typography");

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
        &theme,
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
        &theme,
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
        &theme,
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
        &theme,
    );

    add_button_row(
        &mut ui,
        keypad_id,
        &[
            ("M+", "M+", 42),
            ("M−", "M-", 42),
            ("MR", "MR", 42),
            ("MC", "MC", 42),
        ],
        &mut button_map,
        &theme,
    );
    let tape_id = ui
        .create(native_gui::WidgetKind::TextArea, Some(""))
        .expect("tape");
    ui.attach(keypad_id, tape_id).expect("attach tape");
    let _ = ui.set_accessible_name(tape_id, "Calculation history tape");
    let _ = ui.set_min_size(tape_id, 388, 80);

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

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window_id, move || {
        should_exit_close.set(true);
    })
    .expect("register close callback");

    ui.set_size(window_id, 420, 520).unwrap();
    ui.compute_layout(window_id, 420.0, 520.0).unwrap();
    ui.show(window_id).expect("show window");
    // Library-managed resize: `dispatch_events` recomputes the layout whenever
    // the window is resized. No manual resize plumbing.
    ui.set_layout_root(window_id).expect("register layout root");

    let calculator_state = Rc::new(RefCell::new(calculator_core::Calculator::new()));
    let pending_display = Rc::new(RefCell::new(None::<String>));
    let mut copy_requested = false;
    let mut paste_requested = false;
    let mut scientific_mode = true;
    let mut window_size: (i32, i32) = (420, 520);

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_CALCULATOR_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !should_exit.get() {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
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
                        pending_status = Some("Calculator — Native GUI demo (v0.1.1)".to_owned());
                    } else if item_id == mi_standard {
                        mode_toggle = Some(false);
                    } else if item_id == mi_scientific {
                        mode_toggle = Some(true);
                    }
                }
                UiEvent::WindowResized { width, height, .. } if width > 0 && height > 0 => {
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
            }
            pending_status = Some(if scientific {
                "Scientific mode".to_owned()
            } else {
                "Standard mode".to_owned()
            });
        }

        if copy_requested {
            pending_status = Some(
                if ui
                    .backend_mut()
                    .set_clipboard_text(&calculator_state.borrow().display())
                    .is_ok()
                {
                    "Copied".to_owned()
                } else {
                    "Copy failed".to_owned()
                },
            );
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

        copy_requested = false;
        paste_requested = false;
        let _ = ui.set_text(tape_id, &calculator_state.borrow().history().join("\n"));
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
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
