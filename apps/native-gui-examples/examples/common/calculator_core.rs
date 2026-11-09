//! Backend-agnostic calculator engine for the `gui_calculator` example.
//!
//! Pure Rust — no `native-gui` dependency — so the whole behavior is
//! unit-testable headlessly (defense review R-02 / backlog B-033). The GUI is
//! a thin shell over this state machine.

use std::fmt;

/// Why an evaluation failed. The UI displays `Error` for any failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcError {
    Syntax,
    DivByZero,
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::Syntax => write!(f, "syntax error"),
            CalcError::DivByZero => write!(f, "division by zero"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Number(f64),
    /// Binary operator: `+`, `-`, `*`, `/`.
    Op(char),
    /// Unary minus, produced when `-` prefixes a value.
    UnaryMinus,
    LParen,
    RParen,
    /// Postfix: divide the preceding value by 100.
    Percent,
}

/// Formats a computed value without trailing noise.
pub fn format_value(value: f64) -> String {
    if !value.is_finite() {
        return "Error".to_owned();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{value:.0}")
    } else {
        let text = format!("{value:.10}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        text.to_owned()
    }
}

/// The calculator state machine. Expressions are accumulated as typed and
/// evaluated on demand; the display never shows internal tokens.
#[derive(Debug, Clone, Default)]
pub struct Calculator {
    expression: String,
    result: Option<f64>,
    memory: f64,
    history: Vec<String>,
}

impl Calculator {
    pub fn new() -> Self {
        Self::default()
    }

    /// What the user sees: the expression being typed, the last result, or `0`.
    pub fn display(&self) -> String {
        if !self.expression.is_empty() {
            self.expression.clone()
        } else if let Some(result) = self.result {
            format_value(result)
        } else {
            "0".to_owned()
        }
    }

    /// Handles one keypad/menu token.
    ///
    /// Recognized control tokens: `C` (clear), `UNDO` (remove last character),
    /// `=` (evaluate), `SQR` (square the current value), `SQRT` (square root).
    /// Display operators are normalized: `÷`→`/`, `×`→`*`, `−`→`-`, `＝`→`=`.
    /// Anything else is appended verbatim (digits, `.`, `+`, `-`, `*`, `/`,
    /// `%`, `(`, `)`).
    pub fn press(&mut self, token: &str) {
        match token {
            "MC" => self.memory = 0.0,
            "MR" => {
                self.expression.clear();
                self.result = Some(self.memory);
            }
            "M+" | "M-" | "M−" => {
                if let Some(value) = self.evaluate_current().filter(|v| v.is_finite()) {
                    let next = self.memory + if token == "M+" { value } else { -value };
                    if next.is_finite() {
                        self.memory = next;
                    }
                }
            }
            "C" => self.clear(),
            "UNDO" => self.undo(),
            "=" | "＝" => self.evaluate_to_result(),
            "SQR" => self.apply_unary(|value| value * value),
            "SQRT" => {
                if self.evaluate_current().is_some_and(|value| value < 0.0) {
                    self.show_error();
                } else {
                    self.apply_unary(f64::sqrt);
                }
            }
            "%" => self.apply_unary(|value| value / 100.0),
            "÷" => self.append('/'),
            "×" => self.append('*'),
            "−" => self.append('-'),
            "+" | "-" | "*" | "/" => self.append(token.chars().next().unwrap()),
            _ => self.append_str(token),
        }
    }

    #[allow(dead_code)]
    pub fn history(&self) -> &[String] {
        &self.history
    }

    /// Clears the expression and the last result (not memory or the tape).
    pub fn clear(&mut self) {
        self.expression.clear();
        self.result = None;
    }

    /// Overrides the display with a message (e.g. menu feedback). The next
    /// digit starts a fresh expression.
    #[allow(dead_code)]
    pub fn set_display(&mut self, text: impl Into<String>) {
        self.expression = text.into();
        self.result = None;
    }

    /// Removes the last character of the expression being typed.
    pub fn undo(&mut self) {
        self.expression.pop();
        if self.expression.is_empty() {
            self.result = None;
        }
    }

    /// Evaluates the current expression with the shunting-yard algorithm.
    pub fn evaluate(&self) -> Result<f64, CalcError> {
        let tokens = tokenize(&self.expression)?;
        let rpn = shunting_yard(tokens)?;
        eval_rpn(&rpn)
    }

    /// The value that a unary button (√, x²) applies to: the current
    /// expression when one is being typed, else the last result.
    fn evaluate_current(&self) -> Option<f64> {
        if !self.expression.is_empty() {
            self.evaluate().ok()
        } else {
            self.result
        }
    }

    fn evaluate_to_result(&mut self) {
        if self.expression.is_empty() {
            // `=` on an empty entry is a no-op (keeps the last result).
            return;
        }
        match self.evaluate() {
            Ok(value) => {
                self.history
                    .push(format!("{} = {}", self.expression, format_value(value)));
                if self.history.len() > 200 {
                    self.history.remove(0);
                }
                self.expression.clear();
                self.result = Some(value);
            }
            Err(_) => self.show_error(),
        }
    }

    fn apply_unary(&mut self, f: impl FnOnce(f64) -> f64) {
        match self.evaluate_current() {
            Some(value) if value.is_finite() => {
                let out = f(value);
                if out.is_finite() {
                    self.expression.clear();
                    self.result = Some(out);
                } else {
                    self.show_error();
                }
            }
            _ => self.show_error(),
        }
    }

    fn show_error(&mut self) {
        self.expression = "Error".to_owned();
        self.result = None;
    }

    fn append(&mut self, ch: char) {
        if self.expression.is_empty() {
            if let Some(result) = self.result.take() {
                // An operator after a computed result continues from it.
                self.expression = format_value(result);
            }
        }
        self.expression.push(ch);
    }

    fn append_str(&mut self, token: &str) {
        if self.result.is_some()
            && self.expression.is_empty()
            && (token.starts_with(|c: char| c.is_ascii_digit() || c == '.') || token == "(")
        {
            self.result = None;
        }
        self.expression.push_str(token);
    }
}

fn tokenize(expr: &str) -> Result<Vec<Token>, CalcError> {
    let mut tokens = Vec::new();
    let mut chars = expr.chars().peekable();
    let mut expect_operand = true;

    while let Some(ch) = chars.next() {
        match ch {
            ' ' => {}
            '0'..='9' | '.' => {
                let mut number = String::new();
                number.push(ch);
                while let Some(next) = chars.peek() {
                    if next.is_ascii_digit() || *next == '.' {
                        number.push(chars.next().unwrap());
                    } else {
                        break;
                    }
                }
                let value: f64 = number.parse().map_err(|_| CalcError::Syntax)?;
                tokens.push(Token::Number(value));
                expect_operand = false;
            }
            '(' => {
                tokens.push(Token::LParen);
                expect_operand = true;
            }
            ')' => {
                tokens.push(Token::RParen);
                expect_operand = false;
            }
            '%' => {
                if expect_operand {
                    return Err(CalcError::Syntax);
                }
                tokens.push(Token::Percent);
            }
            '+' | '*' | '/' => {
                if expect_operand {
                    return Err(CalcError::Syntax);
                }
                tokens.push(Token::Op(ch));
                expect_operand = true;
            }
            '-' => {
                if expect_operand {
                    tokens.push(Token::UnaryMinus);
                } else {
                    tokens.push(Token::Op('-'));
                    expect_operand = true;
                }
            }
            _ => return Err(CalcError::Syntax),
        }
    }

    if expect_operand && !tokens.is_empty() {
        return Err(CalcError::Syntax);
    }
    Ok(tokens)
}

fn precedence(token: &Token) -> u8 {
    match token {
        Token::Op('+') | Token::Op('-') => 1,
        Token::Op('*') | Token::Op('/') => 2,
        Token::UnaryMinus | Token::Percent => 3,
        _ => 0,
    }
}

fn shunting_yard(tokens: Vec<Token>) -> Result<Vec<Token>, CalcError> {
    let mut output = Vec::new();
    let mut stack: Vec<Token> = Vec::new();

    for token in tokens {
        match token {
            Token::Number(_) => output.push(token),
            Token::Percent => output.push(token),
            Token::LParen => stack.push(token),
            Token::RParen => {
                while !matches!(stack.last(), Some(Token::LParen) | None) {
                    output.push(stack.pop().unwrap());
                }
                if stack.pop().is_none() {
                    return Err(CalcError::Syntax);
                }
            }
            Token::UnaryMinus => stack.push(token),
            Token::Op(_) => {
                while let Some(top) = stack.last() {
                    if *top != Token::LParen && precedence(top) >= precedence(&token) {
                        output.push(stack.pop().unwrap());
                    } else {
                        break;
                    }
                }
                stack.push(token);
            }
        }
    }

    while let Some(token) = stack.pop() {
        if token == Token::LParen {
            return Err(CalcError::Syntax);
        }
        output.push(token);
    }
    Ok(output)
}

fn eval_rpn(tokens: &[Token]) -> Result<f64, CalcError> {
    let mut stack: Vec<f64> = Vec::new();
    for token in tokens {
        match *token {
            Token::Number(value) => stack.push(value),
            Token::UnaryMinus => {
                let value = stack.pop().ok_or(CalcError::Syntax)?;
                stack.push(-value);
            }
            Token::Percent => {
                let value = stack.pop().ok_or(CalcError::Syntax)?;
                stack.push(value / 100.0);
            }
            Token::Op(op) => {
                let right = stack.pop().ok_or(CalcError::Syntax)?;
                let left = stack.pop().ok_or(CalcError::Syntax)?;
                let value = match op {
                    '+' => left + right,
                    '-' => left - right,
                    '*' => left * right,
                    '/' => {
                        if right == 0.0 {
                            return Err(CalcError::DivByZero);
                        }
                        left / right
                    }
                    _ => return Err(CalcError::Syntax),
                };
                stack.push(value);
            }
            _ => return Err(CalcError::Syntax),
        }
    }

    match stack.len() {
        1 => Ok(stack[0]),
        _ => Err(CalcError::Syntax),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press_all(calc: &mut Calculator, tokens: &[&str]) -> String {
        for token in tokens {
            calc.press(token);
        }
        calc.display()
    }

    #[test]
    fn starts_at_zero() {
        assert_eq!(Calculator::new().display(), "0");
    }

    #[test]
    fn digit_entry_and_undo() {
        let mut calc = Calculator::new();
        calc.press("4");
        calc.press("2");
        assert_eq!(calc.display(), "42");
        calc.press("UNDO");
        assert_eq!(calc.display(), "4");
    }

    #[test]
    fn simple_addition() {
        assert_eq!(
            press_all(&mut Calculator::new(), &["5", "+", "5", "="]),
            "10"
        );
    }

    #[test]
    fn operator_precedence() {
        assert_eq!(
            press_all(&mut Calculator::new(), &["2", "+", "3", "×", "4", "="]),
            "14"
        );
    }

    #[test]
    fn parentheses_override_precedence() {
        assert_eq!(
            press_all(
                &mut Calculator::new(),
                &["(", "2", "+", "3", ")", "×", "4", "="]
            ),
            "20"
        );
    }

    #[test]
    fn unary_minus() {
        assert_eq!(
            press_all(&mut Calculator::new(), &["-", "5", "+", "3", "="]),
            "-2"
        );
    }

    #[test]
    fn decimals() {
        assert_eq!(
            press_all(
                &mut Calculator::new(),
                &["0", ".", "5", "+", "0", ".", "2", "5", "="]
            ),
            "0.75"
        );
    }

    #[test]
    fn percent_divides_by_hundred() {
        assert_eq!(
            press_all(&mut Calculator::new(), &["2", "0", "0", "%"]),
            "2"
        );
    }

    #[test]
    fn square_root() {
        assert_eq!(press_all(&mut Calculator::new(), &["9", "SQRT"]), "3");
    }

    #[test]
    fn square() {
        assert_eq!(press_all(&mut Calculator::new(), &["3", "SQR"]), "9");
    }

    #[test]
    fn division_by_zero_shows_error() {
        assert_eq!(
            press_all(&mut Calculator::new(), &["1", "/", "0", "="]),
            "Error"
        );
    }

    #[test]
    fn negative_sqrt_shows_error() {
        assert_eq!(
            press_all(&mut Calculator::new(), &["4", "-", "9", "=", "SQRT"]),
            "Error"
        );
    }

    #[test]
    fn chaining_after_result() {
        let mut calc = Calculator::new();
        calc.press("5");
        calc.press("+");
        calc.press("5");
        calc.press("=");
        assert_eq!(calc.display(), "10");
        calc.press("+");
        calc.press("2");
        calc.press("=");
        assert_eq!(calc.display(), "12");
    }

    #[test]
    fn clear_resets_state() {
        let mut calc = Calculator::new();
        calc.press("7");
        calc.press("C");
        assert_eq!(calc.display(), "0");
    }

    #[test]
    fn control_tokens_never_leak_into_display() {
        // N-01 regression: internal tokens must not be echoed.
        assert_eq!(press_all(&mut Calculator::new(), &["9", "UNDO"]), "0");
        assert_eq!(press_all(&mut Calculator::new(), &["4", "SQR"]), "16");
        assert_eq!(
            press_all(&mut Calculator::new(), &["2", "+", "3", "="]),
            "5"
        );
    }
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    #[test]
    fn tape_and_memory() {
        let mut c = Calculator::new();
        c.press("2+3");
        c.press("=");
        assert_eq!(c.history(), &["2+3 = 5"]);
        c.press("M+");
        c.press("C");
        c.press("2");
        c.press("M-");
        c.press("MR");
        assert_eq!(c.display(), "3");
        c.press("MC");
        c.press("MR");
        assert_eq!(c.display(), "0");
        c.press("1/0");
        c.press("M+");
        c.press("MR");
        assert_eq!(c.display(), "0");
    }
}
