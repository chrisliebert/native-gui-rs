//! Headless walkthrough of the calculator engine (default features, no display).
//!
//! Exercises `examples/common/calculator_core.rs` (backlog B-033) through the
//! keypad token stream the GUI sends, and proves the N-01 fix: control tokens
//! (`UNDO`/`SQR`/`SQRT`/`=`) never leak into the display. Also satisfies the
//! headless half of B-032 for the calculator (the notepad walkthrough remains
//! with B-032 once the notepad core lands).

#[path = "common/calculator_core.rs"]
mod calculator_core;

use calculator_core::Calculator;

fn main() {
    let mut passed = 0;
    let mut failed = 0;

    fn check(name: &str, calc: &Calculator, expected: &str, passed: &mut i32, failed: &mut i32) {
        let actual = calc.display();
        if actual == expected {
            println!("[pass] {name} — {actual}");
            *passed += 1;
        } else {
            println!("[fail] {name} — expected {expected:?}, got {actual:?}");
            *failed += 1;
        }
    }

    // 1. Digit entry + undo.
    let mut calc = Calculator::new();
    calc.press("4");
    calc.press("2");
    check("digit entry", &calc, "42", &mut passed, &mut failed);
    calc.press("UNDO");
    check(
        "undo removes a character",
        &calc,
        "4",
        &mut passed,
        &mut failed,
    );

    // 2. Evaluation with precedence, unary minus, parentheses, decimals.
    calc.clear();
    for token in ["2", "+", "3", "×", "4", "="] {
        calc.press(token);
    }
    check("precedence 2+3×4", &calc, "14", &mut passed, &mut failed);

    calc.clear();
    for token in ["-", "5", "+", "3", "="] {
        calc.press(token);
    }
    check("unary minus", &calc, "-2", &mut passed, &mut failed);

    calc.clear();
    for token in ["(", "2", "+", "3", ")", "×", "4", "="] {
        calc.press(token);
    }
    check("parentheses", &calc, "20", &mut passed, &mut failed);

    calc.clear();
    for token in ["0", ".", "5", "+", "0", ".", "2", "5", "="] {
        calc.press(token);
    }
    check("decimals", &calc, "0.75", &mut passed, &mut failed);

    // 3. Unary buttons: √, x², %.
    calc.clear();
    calc.press("9");
    calc.press("SQRT");
    check("square root", &calc, "3", &mut passed, &mut failed);

    calc.clear();
    calc.press("3");
    calc.press("SQR");
    check("square", &calc, "9", &mut passed, &mut failed);

    calc.clear();
    calc.press("2");
    calc.press("0");
    calc.press("0");
    calc.press("%");
    check(
        "percent divides by 100",
        &calc,
        "2",
        &mut passed,
        &mut failed,
    );

    // 4. Errors are surfaced, never raw tokens.
    calc.clear();
    for token in ["1", "/", "0", "="] {
        calc.press(token);
    }
    check(
        "division by zero shows Error",
        &calc,
        "Error",
        &mut passed,
        &mut failed,
    );

    // 4a. B-1463: Undo after error restores expression without editing "Error".
    calc.press("UNDO");
    check(
        "undo after error restores expression (never Erro)",
        &calc,
        "1/0",
        &mut passed,
        &mut failed,
    );
    calc.press("UNDO");
    check(
        "second undo pops last character",
        &calc,
        "1/",
        &mut passed,
        &mut failed,
    );

    // 4b. B-1463: Typing a digit after error starts fresh input (never "Erro8").
    calc.clear();
    for token in ["5", "÷", "0", "="] {
        calc.press(token);
    }
    check(
        "division by zero shows Error",
        &calc,
        "Error",
        &mut passed,
        &mut failed,
    );
    calc.press("8");
    check(
        "digit after error starts fresh input (never Erro8)",
        &calc,
        "8",
        &mut passed,
        &mut failed,
    );

    // 4c. B-1463: Operator during error is ignored.
    calc.clear();
    for token in ["5", "÷", "0", "="] {
        calc.press(token);
    }
    calc.press("+");
    check(
        "operator during error is ignored",
        &calc,
        "Error",
        &mut passed,
        &mut failed,
    );

    calc.clear();
    for token in ["4", "-", "9", "=", "SQRT"] {
        calc.press(token);
    }
    check(
        "negative sqrt shows Error",
        &calc,
        "Error",
        &mut passed,
        &mut failed,
    );

    // 5. Chaining continues from the last result.
    calc.clear();
    for token in ["5", "+", "5", "=", "+", "2", "="] {
        calc.press(token);
    }
    check("chained computation", &calc, "12", &mut passed, &mut failed);

    // 6. Paste-style display replacement uses the same path as the GUI.
    calc.set_display("81");
    check(
        "display override replaces the expression",
        &calc,
        "81",
        &mut passed,
        &mut failed,
    );

    // 7. Clear resets to 0.
    calc.press("C");
    check("clear resets to zero", &calc, "0", &mut passed, &mut failed);

    if failed > 0 {
        println!("mock_calculator FAIL — {failed} scenario(s) failed");
        std::process::exit(1);
    }
    println!("mock_calculator PASS — {passed} scenarios");
}
