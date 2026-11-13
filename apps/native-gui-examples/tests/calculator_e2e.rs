//! Calculator E2E test suite.
//!
//! Executes end-to-end user interaction scenarios for the Calculator example
//! using the unified `native_gui::e2e` framework. Exercises keypad button clicks,
//! expression accumulation, arithmetic operations, decimal points, percentages,
//! power/square-root, parentheses precedence, undo, clear, and division-by-zero
//! error handling.

#![cfg(feature = "e2e")]

#[path = "../examples/common/calculator_core.rs"]
mod calculator_core;

use std::collections::HashMap;
use std::time::Duration;

use native_gui::e2e::{
    BackendType, HarnessConfig, Locator, Scenario, ScenarioContext, ScenarioRegistry,
};
use native_gui::{ContainerDirection, GuiResult, UiEvent, WidgetId, WidgetKind};

struct CalculatorAppState {
    _window: WidgetId,
    display_label: WidgetId,
    _status_label: WidgetId,
    button_map: HashMap<WidgetId, String>,
    calc: calculator_core::Calculator,
    last_event_idx: usize,
}

impl CalculatorAppState {
    fn build(ctx: &mut ScenarioContext) -> GuiResult<Self> {
        let window = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Window, Some("Calculator"))?;
        let root = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(root, ContainerDirection::Vertical)?;

        let display_label = ctx.driver.ui_mut().create(WidgetKind::Label, Some("0"))?;
        let status_label = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Label, Some("Standard"))?;

        ctx.driver.ui_mut().attach(window, root)?;
        ctx.driver.ui_mut().attach(root, display_label)?;
        ctx.driver.ui_mut().attach(root, status_label)?;

        let keypad = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(keypad, ContainerDirection::Vertical)?;
        ctx.driver.ui_mut().attach(root, keypad)?;

        let mut button_map = HashMap::new();

        let rows: &[&[&str]] = &[
            &["7", "8", "9", "÷", "Undo", "Clear"],
            &["4", "5", "6", "×", "(", ")"],
            &["1", "2", "3", "−", "x²", "√"],
            &["0", ".", "%", "+", "＝"],
        ];

        for row_tokens in rows {
            let row_container = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
            ctx.driver
                .ui_mut()
                .set_container_direction(row_container, ContainerDirection::Horizontal)?;
            ctx.driver.ui_mut().attach(keypad, row_container)?;

            for &label in *row_tokens {
                let token = match label {
                    "Clear" => "C",
                    "Undo" => "UNDO",
                    "÷" => "÷",
                    "×" => "×",
                    "−" => "−",
                    "x²" => "SQR",
                    "√" => "SQRT",
                    "＝" => "＝",
                    other => other,
                };
                let btn = ctx
                    .driver
                    .ui_mut()
                    .create(WidgetKind::Button, Some(label))?;
                ctx.driver.ui_mut().attach(row_container, btn)?;
                ctx.driver.ui_mut().show(btn)?;
                button_map.insert(btn, token.to_string());
            }
            ctx.driver.ui_mut().show(row_container)?;
        }

        ctx.driver.ui_mut().show(window)?;
        ctx.driver.ui_mut().show(root)?;
        ctx.driver.ui_mut().show(display_label)?;
        ctx.driver.ui_mut().show(status_label)?;
        ctx.driver.ui_mut().show(keypad)?;

        Ok(Self {
            _window: window,
            display_label,
            _status_label: status_label,
            button_map,
            calc: calculator_core::Calculator::new(),
            last_event_idx: 0,
        })
    }

    fn sync(&mut self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let events = ctx.events();
        for ev in &events[self.last_event_idx..] {
            if let UiEvent::Clicked { widget_id } = ev {
                if let Some(token) = self.button_map.get(widget_id) {
                    self.calc.press(token);
                    let display_text = self.calc.display();
                    ctx.driver
                        .ui_mut()
                        .set_text(self.display_label, &display_text)?;
                }
            }
        }
        self.last_event_idx = events.len();
        Ok(())
    }
}

fn run_calculator_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch calculator and verify initial display is 0");
    let mut app = CalculatorAppState::build(ctx)?;

    let display = ctx.driver.expect_one(&Locator::id(app.display_label))?;
    assert_eq!(display.text(ctx.driver)?, "0");

    let btn_7 = ctx
        .driver
        .expect_one(&Locator::text("7").with_kind(WidgetKind::Button))?;
    let btn_8 = ctx
        .driver
        .expect_one(&Locator::text("8").with_kind(WidgetKind::Button))?;
    let btn_5 = ctx
        .driver
        .expect_one(&Locator::text("5").with_kind(WidgetKind::Button))?;
    let btn_3 = ctx
        .driver
        .expect_one(&Locator::text("3").with_kind(WidgetKind::Button))?;
    let btn_2 = ctx
        .driver
        .expect_one(&Locator::text("2").with_kind(WidgetKind::Button))?;
    let btn_4 = ctx
        .driver
        .expect_one(&Locator::text("4").with_kind(WidgetKind::Button))?;
    let btn_0 = ctx
        .driver
        .expect_one(&Locator::text("0").with_kind(WidgetKind::Button))?;
    let btn_plus = ctx
        .driver
        .expect_one(&Locator::text("+").with_kind(WidgetKind::Button))?;
    let btn_mult = ctx
        .driver
        .expect_one(&Locator::text("×").with_kind(WidgetKind::Button))?;
    let btn_div = ctx
        .driver
        .expect_one(&Locator::text("÷").with_kind(WidgetKind::Button))?;
    let btn_eq = ctx
        .driver
        .expect_one(&Locator::text("＝").with_kind(WidgetKind::Button))?;
    let btn_clear = ctx
        .driver
        .expect_one(&Locator::text("Clear").with_kind(WidgetKind::Button))?;
    let btn_undo = ctx
        .driver
        .expect_one(&Locator::text("Undo").with_kind(WidgetKind::Button))?;
    let btn_dot = ctx
        .driver
        .expect_one(&Locator::text(".").with_kind(WidgetKind::Button))?;
    let btn_sqr = ctx
        .driver
        .expect_one(&Locator::text("x²").with_kind(WidgetKind::Button))?;
    let btn_lparen = ctx
        .driver
        .expect_one(&Locator::text("(").with_kind(WidgetKind::Button))?;
    let btn_rparen = ctx
        .driver
        .expect_one(&Locator::text(")").with_kind(WidgetKind::Button))?;

    ctx.step("Basic addition: 7 + 5 = 12");
    btn_7.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_plus.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_5.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_eq.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "12");

    ctx.step("Chained multiplication: 12 * 3 = 36");
    btn_mult.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_3.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_eq.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "36");

    ctx.step("Square calculation: 36 x² = 1296");
    btn_sqr.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "1296");

    ctx.step("Clear: display returns to 0");
    btn_clear.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "0");

    ctx.step("Undo: type 7 5 3, undo -> 75");
    btn_7.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_5.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_3.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "753");
    btn_undo.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "75");

    ctx.step("Decimal calculation: Clear, then 7.5 + 2.5 = 10");
    btn_clear.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_7.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_dot.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_5.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_plus.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_2.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_dot.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_5.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_eq.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "10");

    ctx.step("Parentheses precedence: Clear, then 2 * ( 3 + 4 ) = 14");
    btn_clear.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_2.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_mult.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_lparen.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_3.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_plus.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_4.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_rparen.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_eq.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "14");

    ctx.step("Division by zero: Clear, then 7 / 0 = Error");
    btn_clear.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_7.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_div.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_0.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_eq.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "Error");

    ctx.step("Undo after error (B-1463): restores expression 7/0, never Erro");
    btn_undo.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "7/0");

    ctx.step("Digit after error (B-1463): 7 / 0 =, then 8 -> starts fresh entry 8, never Erro8");
    btn_clear.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_7.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_div.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_0.click(ctx.driver)?;
    app.sync(ctx)?;
    btn_eq.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "Error");
    btn_8.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "8");

    ctx.step("Recovery after error: Clear resets to 0");
    btn_clear.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(display.text(ctx.driver)?, "0");

    Ok(())
}

#[test]
fn test_calculator_e2e_flow() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(10),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("native-gui-e2e-calculator"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("calculator_e2e_flow", run_calculator_scenario).with_description(
            "Calculator flow: arithmetic, decimals, brackets, clear, undo, div by zero",
        ),
    );

    let report = registry.run_all();
    assert_eq!(report.total(), 1);
    assert_eq!(report.passed(), 1);
    assert_eq!(report.failed(), 0);
}
