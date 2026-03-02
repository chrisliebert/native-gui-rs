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
use std::cell::{Cell, RefCell};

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
use native_gui_rs::{ContainerDirection, Ui, UiEvent, WidgetId, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[derive(Default)]
struct CalculatorState {
    expression: String,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
impl CalculatorState {
    fn display_text(&self) -> String {
        if self.expression.is_empty() {
            "0".to_owned()
        } else {
            self.expression.clone()
        }
    }

    fn press(&mut self, token: &str) {
        let token = token.trim();
        match token {
            "C" => self.expression.clear(),
            "=" => {
                if self.expression.is_empty() {
                    return;
                }
                match evaluate_expression(&self.expression) {
                    Ok(result) => self.expression = format_number(result),
                    Err(_) => self.expression = "Error".to_owned(),
                }
            }
            "." => {
                if self.expression == "Error" {
                    self.expression.clear();
                }
                if self.expression.is_empty() || ends_with_operator(&self.expression) {
                    self.expression.push_str("0.");
                } else if !current_number_segment(&self.expression).contains('.') {
                    self.expression.push('.');
                }
            }
            "+" | "-" | "*" | "/" => {
                if self.expression == "Error" {
                    return;
                }
                if self.expression.is_empty() {
                    if token == "-" {
                        self.expression.push('-');
                    }
                    return;
                }
                if ends_with_operator(&self.expression) {
                    self.expression.pop();
                }
                self.expression.push_str(token);
            }
            digit if digit.chars().all(|ch| ch.is_ascii_digit()) => {
                if self.expression == "Error" {
                    self.expression.clear();
                }
                self.expression.push_str(digit);
            }
            _ => {}
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn ends_with_operator(text: &str) -> bool {
    text.chars()
        .last()
        .map(|ch| matches!(ch, '+' | '-' | '*' | '/'))
        .unwrap_or(false)
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn current_number_segment(text: &str) -> &str {
    let start = text
        .rfind(|ch: char| matches!(ch, '+' | '-' | '*' | '/'))
        .map(|idx| idx + 1)
        .unwrap_or(0);
    &text[start..]
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn precedence(op: char) -> i32 {
    match op {
        '+' | '-' => 1,
        '*' | '/' => 2,
        _ => 0,
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn apply_op(values: &mut Vec<f64>, op: char) -> Result<(), String> {
    let rhs = values.pop().ok_or_else(|| "missing right-hand value".to_owned())?;
    let lhs = values.pop().ok_or_else(|| "missing left-hand value".to_owned())?;
    let result = match op {
        '+' => lhs + rhs,
        '-' => lhs - rhs,
        '*' => lhs * rhs,
        '/' => {
            if rhs.abs() < f64::EPSILON {
                return Err("division by zero".to_owned());
            }
            lhs / rhs
        }
        _ => return Err("invalid operator".to_owned()),
    };
    values.push(result);
    Ok(())
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn evaluate_expression(expr: &str) -> Result<f64, String> {
    let chars: Vec<char> = expr.chars().collect();
    if chars.is_empty() {
        return Ok(0.0);
    }

    let mut values = Vec::new();
    let mut ops = Vec::new();
    let mut index = 0;

    while index < chars.len() {
        let ch = chars[index];

        let unary_minus = ch == '-' && (index == 0 || matches!(chars[index - 1], '+' | '-' | '*' | '/'));
        if ch.is_ascii_digit() || ch == '.' || unary_minus {
            let mut number = String::new();
            if unary_minus {
                number.push('-');
                index += 1;
                if index >= chars.len() {
                    return Err("dangling unary minus".to_owned());
                }
            }

            let mut seen_dot = false;
            while index < chars.len() {
                let current = chars[index];
                if current == '.' {
                    if seen_dot {
                        break;
                    }
                    seen_dot = true;
                    number.push(current);
                    index += 1;
                    continue;
                }
                if current.is_ascii_digit() {
                    number.push(current);
                    index += 1;
                    continue;
                }
                break;
            }

            if number == "-" || number == "." || number == "-." {
                return Err("invalid number".to_owned());
            }

            let parsed = number
                .parse::<f64>()
                .map_err(|_| format!("invalid numeric token: {number}"))?;
            values.push(parsed);
            continue;
        }

        if matches!(ch, '+' | '-' | '*' | '/') {
            while let Some(top) = ops.last().copied() {
                if precedence(top) < precedence(ch) {
                    break;
                }
                let op = ops.pop().expect("operator should exist");
                apply_op(&mut values, op)?;
            }
            ops.push(ch);
            index += 1;
            continue;
        }

        return Err(format!("invalid character: {ch}"));
    }

    while let Some(op) = ops.pop() {
        apply_op(&mut values, op)?;
    }

    if values.len() != 1 {
        return Err("expression evaluation failed".to_owned());
    }

    Ok(values[0])
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn format_number(value: f64) -> String {
    if (value.fract()).abs() < f64::EPSILON {
        return format!("{value:.0}");
    }

    let mut text = format!("{value:.8}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn add_button(
    ui: &mut Ui<platform_backend::NativeBackend>,
    parent: WidgetId,
    label: &str,
    token: &str,
    width: i32,
    height: i32,
    button_map: &mut HashMap<WidgetId, String>,
) {
    let button = ui
        .create(WidgetKind::Button, Some(label))
        .expect("button should be created");
    ui.attach(parent, button).expect("button should attach");
    ui.set_size(button, width, height)
        .expect("button size should be set");
    button_map.insert(button, token.to_owned());
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn add_button_row(
    ui: &mut Ui<platform_backend::NativeBackend>,
    parent: WidgetId,
    buttons: &[(&str, &str)],
    button_map: &mut HashMap<WidgetId, String>,
) {
    let row = ui
        .create(WidgetKind::Container, None)
        .expect("row should be created");
    ui.set_container_direction(row, ContainerDirection::Horizontal)
        .expect("row direction should be set");
    ui.attach(parent, row).expect("row should attach");

    for (label, token) in buttons {
        add_button(ui, row, label, token, 104, 64, button_map);
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsCalculator")
        .expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Calculator"))
        .expect("window should be created");
    ui.set_size(window, 520, 640)
        .expect("set window size");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("set root direction");

    let display = ui
        .create(WidgetKind::Label, Some("0"))
        .expect("display should be created");
    ui.set_size(display, 480, 72)
        .expect("set display size");

    ui.attach(window, root).expect("attach root");
    ui.attach(root, display).expect("attach display");

    let keypad = ui
        .create(WidgetKind::Container, None)
        .expect("keypad should be created");
    ui.set_container_direction(keypad, ContainerDirection::Horizontal)
        .expect("set keypad direction");
    ui.attach(root, keypad).expect("attach keypad");

    let numbers = ui
        .create(WidgetKind::Container, None)
        .expect("numbers container should be created");
    ui.set_container_direction(numbers, ContainerDirection::Vertical)
        .expect("set numbers direction");
    ui.attach(keypad, numbers).expect("attach numbers");

    let operators = ui
        .create(WidgetKind::Container, None)
        .expect("operators container should be created");
    ui.set_container_direction(operators, ContainerDirection::Vertical)
        .expect("set operators direction");
    ui.attach(keypad, operators).expect("attach operators");

    let mut button_map = HashMap::new();
    add_button_row(&mut ui, numbers, &[("7", "7"), ("8", "8"), ("9", "9")], &mut button_map);
    add_button_row(&mut ui, numbers, &[("4", "4"), ("5", "5"), ("6", "6")], &mut button_map);
    add_button_row(&mut ui, numbers, &[("1", "1"), ("2", "2"), ("3", "3")], &mut button_map);
    add_button_row(&mut ui, numbers, &[("0", "0"), (".", ".")], &mut button_map);

    add_button(&mut ui, operators, "C", "C", 104, 64, &mut button_map);
    add_button(&mut ui, operators, "÷", "/", 104, 64, &mut button_map);
    add_button(&mut ui, operators, "×", "*", 104, 64, &mut button_map);
    add_button(&mut ui, operators, "−", "-", 104, 64, &mut button_map);
    add_button(&mut ui, operators, "+", "+", 104, 64, &mut button_map);
    add_button(&mut ui, operators, "＝", "=", 104, 96, &mut button_map);

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || {
        should_exit_close.set(true);
    })
    .expect("register close callback");

    ui.show(window).expect("show window");

    let calculator_state = Rc::new(RefCell::new(CalculatorState::default()));
    let pending_display = Rc::new(RefCell::new(None::<String>));

    while !should_exit.get() {
        let state_for_loop = Rc::clone(&calculator_state);
        let pending_display_for_loop = Rc::clone(&pending_display);
        ui.dispatch_events(|event| {
            if let UiEvent::Clicked { widget_id } = event {
                if let Some(token) = button_map.get(&widget_id) {
                    let mut state = state_for_loop.borrow_mut();
                    state.press(token);
                    let text = state.display_text();
                    *pending_display_for_loop.borrow_mut() = Some(text);
                }
            }
        })
        .expect("dispatch should succeed");

        if let Some(text) = pending_display.borrow_mut().take() {
            let _ = ui.set_text(display, &text);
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
    eprintln!(
        "This example requires Linux with --features gtk-backend or Windows with --features windows-backend"
    );
}
