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
use native_gui_rs::{Color, ContainerDirection, Ui, UiEvent, WidgetId, WidgetKind};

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
            "UNDO" => {
                if self.expression == "Error" {
                    self.expression.clear();
                } else {
                    self.expression.pop();
                }
            }
            "SQR" => {
                if self.expression.is_empty() {
                    return;
                }
                match evaluate_expression(&self.expression) {
                    Ok(value) => self.expression = format_number(value * value),
                    Err(_) => self.expression = "Error".to_owned(),
                }
            }
            "SQRT" => {
                if self.expression.is_empty() {
                    return;
                }
                match evaluate_expression(&self.expression) {
                    Ok(value) if value >= 0.0 => self.expression = format_number(value.sqrt()),
                    _ => self.expression = "Error".to_owned(),
                }
            }
            "%" => {
                if self.expression.is_empty() {
                    return;
                }
                match evaluate_expression(&self.expression) {
                    Ok(value) => self.expression = format_number(value / 100.0),
                    Err(_) => self.expression = "Error".to_owned(),
                }
            }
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

                if !ends_with_operator(&self.expression)
                    && !self.expression.ends_with('(')
                {
                    if let Ok(value) = evaluate_expression(&self.expression) {
                        self.expression = format_number(value);
                    }
                }

                if ends_with_operator(&self.expression) {
                    self.expression.pop();
                }
                self.expression.push_str(token);
            }
            "(" => {
                if self.expression == "Error" {
                    self.expression.clear();
                }
                if self.expression.is_empty()
                    || ends_with_operator(&self.expression)
                    || self.expression.ends_with('(')
                {
                    self.expression.push('(');
                }
            }
            ")" => {
                if self.expression == "Error" {
                    return;
                }
                let opens = self.expression.chars().filter(|ch| *ch == '(').count();
                let closes = self.expression.chars().filter(|ch| *ch == ')').count();
                if opens > closes
                    && !self.expression.is_empty()
                    && !ends_with_operator(&self.expression)
                    && !self.expression.ends_with('(')
                {
                    self.expression.push(')');

                    let opens_after = self.expression.chars().filter(|ch| *ch == '(').count();
                    let closes_after = self.expression.chars().filter(|ch| *ch == ')').count();
                    if opens_after == closes_after {
                        if let Ok(value) = evaluate_expression(&self.expression) {
                            self.expression = format_number(value);
                        }
                    }
                }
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

        if ch.is_whitespace() {
            index += 1;
            continue;
        }

        let unary_minus = ch == '-' && (index == 0 || matches!(chars[index - 1], '+' | '-' | '*' | '/'));
        if unary_minus && index + 1 < chars.len() && chars[index + 1] == '(' {
            values.push(0.0);
            while let Some(top) = ops.last().copied() {
                if top == '(' || precedence(top) < precedence('-') {
                    break;
                }
                let op = ops.pop().expect("operator should exist");
                apply_op(&mut values, op)?;
            }
            ops.push('-');
            index += 1;
            continue;
        }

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

        if ch == '(' {
            ops.push(ch);
            index += 1;
            continue;
        }

        if ch == ')' {
            let mut found_open = false;
            while let Some(op) = ops.pop() {
                if op == '(' {
                    found_open = true;
                    break;
                }
                apply_op(&mut values, op)?;
            }
            if !found_open {
                return Err("mismatched closing parenthesis".to_owned());
            }
            index += 1;
            continue;
        }

        if matches!(ch, '+' | '-' | '*' | '/') {
            while let Some(top) = ops.last().copied() {
                if top == '(' {
                    break;
                }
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
        if op == '(' {
            return Err("mismatched opening parenthesis".to_owned());
        }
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
    color: Color,
    button_map: &mut HashMap<WidgetId, String>,
) {
    let button = ui
        .create(WidgetKind::Button, Some(label))
        .expect("button should be created");
    ui.attach(parent, button).expect("button should attach");
    ui.set_size(button, width, height)
        .expect("button size should be set");
    ui.set_background_color(button, color)
        .expect("button background color should be set");
    button_map.insert(button, token.to_owned());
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
    let row = ui
        .create(WidgetKind::Container, None)
        .expect("row should be created");
    ui.set_container_direction(row, ContainerDirection::Horizontal)
        .expect("row direction should be set");
    ui.attach(parent, row).expect("row should attach");

    for (label, token, width) in buttons {
        add_button(
            ui,
            row,
            label,
            token,
            *width,
            36,
            button_color(label),
            button_map,
        );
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
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsCalculator")
        .expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Calculator"))
        .expect("window should be created");
    ui.set_size(window, 318, 322)
        .expect("set window size");
    ui.set_background_color(window, Color::rgb(231, 231, 231))
        .expect("set window background");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("set root direction");
    ui.set_background_color(root, Color::rgb(231, 231, 231))
        .expect("set root background");

    let display = ui
        .create(WidgetKind::Label, Some("0"))
        .expect("display should be created");
    ui.set_size(display, 294, 78)
        .expect("set display size");
    ui.set_background_color(display, Color::rgb(244, 244, 244))
        .expect("set display background");

    ui.attach(window, root).expect("attach root");
    ui.attach(root, display).expect("attach display");

    let keypad = ui
        .create(WidgetKind::Container, None)
        .expect("keypad should be created");
    ui.set_container_direction(keypad, ContainerDirection::Vertical)
        .expect("set keypad direction");
    ui.set_background_color(keypad, Color::rgb(231, 231, 231))
        .expect("set keypad background");
    ui.attach(root, keypad).expect("attach keypad");

    let mut button_map = HashMap::new();
    add_button_row(
        &mut ui,
        keypad,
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
        keypad,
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
        keypad,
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
        keypad,
        &[
            ("0", "0", 42),
            (".", ".", 42),
            ("%", "%", 42),
            ("+", "+", 42),
            ("＝", "=", 90),
        ],
        &mut button_map,
    );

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
