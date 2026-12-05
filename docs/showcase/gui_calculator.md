# Calculator — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_calculator`](../../apps/native-gui-examples/examples/gui_calculator.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_calculator`.

**Sample data.** Pure-Rust math engine evaluating expressions, arithmetic operations, parentheses precedence, scientific squares, roots, and division by zero.

## Actions

- [Calculator Initial State](#overview) — *Launch*
- [Enter Arithmetic Expression](#enter-expression) — *Keypad › 4 2 × 1 5 + 3 0*
- [Evaluate Computed Expression](#compute-result) — *Keypad › ＝*
- [Compute Scientific Square Root](#scientific-square-root) — *Keypad › 1 4 4 √*
- [Compute Scientific Square](#scientific-square) — *Keypad › 2 5 x²*
- [Division by Zero Error](#division-by-zero) — *Keypad › 4 2 ÷ 0 ＝*
- [Clear Display](#clear-display) — *Keypad › Clear*
- [About Feedback](#about-menu) — *Help › About*
- [Switch to Standard Mode](#standard-mode) — *View › Standard*

<a id="overview"></a>

## Calculator Initial State

**Trigger:** Launch · **Step id:** `overview`

Initial keypad and display showing 0 with scientific functions active.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/overview.png"><img src="../screenshots/windows/showcase/gui_calculator/overview.png" width="480" alt="Calculator: Calculator initial state (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/overview.png"><img src="../screenshots/macos/showcase/gui_calculator/overview.png" width="480" alt="Calculator: Calculator initial state (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/overview.png"><img src="../screenshots/linux/showcase/gui_calculator/overview.png" width="480" alt="Calculator: Calculator initial state (Linux)"></a> |

<a id="enter-expression"></a>

## Enter Arithmetic Expression

**Trigger:** Keypad › 4 2 × 1 5 + 3 0 · **Step id:** `enter-expression`

Accumulated arithmetic expression displayed in the main display.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/enter-expression.png"><img src="../screenshots/windows/showcase/gui_calculator/enter-expression.png" width="480" alt="Calculator: Enter arithmetic expression (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/enter-expression.png"><img src="../screenshots/macos/showcase/gui_calculator/enter-expression.png" width="480" alt="Calculator: Enter arithmetic expression (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/enter-expression.png"><img src="../screenshots/linux/showcase/gui_calculator/enter-expression.png" width="480" alt="Calculator: Enter arithmetic expression (Linux)"></a> |

<a id="compute-result"></a>

## Evaluate Computed Expression

**Trigger:** Keypad › ＝ · **Step id:** `compute-result`

Evaluates the arithmetic expression 42 × 15 + 30 yielding result 660.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/compute-result.png"><img src="../screenshots/windows/showcase/gui_calculator/compute-result.png" width="480" alt="Calculator: Evaluate computed expression (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/compute-result.png"><img src="../screenshots/macos/showcase/gui_calculator/compute-result.png" width="480" alt="Calculator: Evaluate computed expression (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/compute-result.png"><img src="../screenshots/linux/showcase/gui_calculator/compute-result.png" width="480" alt="Calculator: Evaluate computed expression (Linux)"></a> |

<a id="scientific-square-root"></a>

## Compute Scientific Square Root

**Trigger:** Keypad › 1 4 4 √ · **Step id:** `scientific-square-root`

Evaluates square root of 144 yielding 12.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/scientific-square-root.png"><img src="../screenshots/windows/showcase/gui_calculator/scientific-square-root.png" width="480" alt="Calculator: Compute scientific square root (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/scientific-square-root.png"><img src="../screenshots/macos/showcase/gui_calculator/scientific-square-root.png" width="480" alt="Calculator: Compute scientific square root (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/scientific-square-root.png"><img src="../screenshots/linux/showcase/gui_calculator/scientific-square-root.png" width="480" alt="Calculator: Compute scientific square root (Linux)"></a> |

<a id="scientific-square"></a>

## Compute Scientific Square

**Trigger:** Keypad › 2 5 x² · **Step id:** `scientific-square`

Evaluates square of 25 yielding 625.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/scientific-square.png"><img src="../screenshots/windows/showcase/gui_calculator/scientific-square.png" width="480" alt="Calculator: Compute scientific square (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/scientific-square.png"><img src="../screenshots/macos/showcase/gui_calculator/scientific-square.png" width="480" alt="Calculator: Compute scientific square (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/scientific-square.png"><img src="../screenshots/linux/showcase/gui_calculator/scientific-square.png" width="480" alt="Calculator: Compute scientific square (Linux)"></a> |

<a id="division-by-zero"></a>

## Division by Zero Error

**Trigger:** Keypad › 4 2 ÷ 0 ＝ · **Step id:** `division-by-zero`

Evaluates illegal division by zero resulting in Error display.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/division-by-zero.png"><img src="../screenshots/windows/showcase/gui_calculator/division-by-zero.png" width="480" alt="Calculator: Division by zero error (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/division-by-zero.png"><img src="../screenshots/macos/showcase/gui_calculator/division-by-zero.png" width="480" alt="Calculator: Division by zero error (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/division-by-zero.png"><img src="../screenshots/linux/showcase/gui_calculator/division-by-zero.png" width="480" alt="Calculator: Division by zero error (Linux)"></a> |

<a id="clear-display"></a>

## Clear Display

**Trigger:** Keypad › Clear · **Step id:** `clear-display`

Clears display and intermediate state returning to 0.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/clear-display.png"><img src="../screenshots/windows/showcase/gui_calculator/clear-display.png" width="480" alt="Calculator: Clear display (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/clear-display.png"><img src="../screenshots/macos/showcase/gui_calculator/clear-display.png" width="480" alt="Calculator: Clear display (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/clear-display.png"><img src="../screenshots/linux/showcase/gui_calculator/clear-display.png" width="480" alt="Calculator: Clear display (Linux)"></a> |

<a id="about-menu"></a>

## About Feedback

**Trigger:** Help › About · **Step id:** `about-menu`

Menu command displays version information in the status line.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/about-menu.png"><img src="../screenshots/windows/showcase/gui_calculator/about-menu.png" width="480" alt="Calculator: About feedback (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/about-menu.png"><img src="../screenshots/macos/showcase/gui_calculator/about-menu.png" width="480" alt="Calculator: About feedback (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/about-menu.png"><img src="../screenshots/linux/showcase/gui_calculator/about-menu.png" width="480" alt="Calculator: About feedback (Linux)"></a> |

<a id="standard-mode"></a>

## Switch to Standard Mode

**Trigger:** View › Standard · **Step id:** `standard-mode`

Hides scientific function keys and updates status.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calculator/standard-mode.png"><img src="../screenshots/windows/showcase/gui_calculator/standard-mode.png" width="480" alt="Calculator: Switch to standard mode (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calculator/standard-mode.png"><img src="../screenshots/macos/showcase/gui_calculator/standard-mode.png" width="480" alt="Calculator: Switch to standard mode (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calculator/standard-mode.png"><img src="../screenshots/linux/showcase/gui_calculator/standard-mode.png" width="480" alt="Calculator: Switch to standard mode (Linux)"></a> |
