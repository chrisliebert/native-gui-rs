# CAP-029 Decision: Picker Capability Progression for Web and TUI Lanes (RFC)

- **Backlog row:** B-1488 (`CAP-029`), Lane L2 of Wave 198 concurrent backlog dispatch (2026-11-14).
- **Status:** **Accepted Architectural RFC / Normative Contract Amendment** — Ready for staged lane implementation across Web and TUI backends.
- **Date:** 2026-11-14
- **Author:** Antigravity (cli-dispatch L2-picker-progression-rfc)
- **Sources consulted:**
  - `docs/design/tui-and-wasm-screenshot-contract.md` (§8 Degradation rules and lane exceptions).
  - `crates/native-gui-web/src/widgets_remaining.rs` (FontDialog degraded placeholder).
  - `crates/native-gui-tui/src/widgets/pickers.rs` (ColorDialog, FontDialog, FileChooserDialog placeholders).
  - `crates/native-gui-tui/src/lib.rs` (contract tests `capability_placeholders_name_the_capability_and_tui_lane`).
  - `crates/native-gui-web/src/lib.rs` (contract tests `web_backend_widget_kind_coverage_and_capability_placeholders`).
  - `book/appendices/ap-g-screenshot-atlas.md` (Figure G.46 ColorPickerDialog, G.48 FontPickerDialog).

---

## 1. Executive Summary & Problem Statement

In the initial design of Native GUI's non-desktop lanes (Web and TUI), the normative screenshot contract (`docs/design/tui-and-wasm-screenshot-contract.md` §8) established a strict anti-hallucination rule:
> *"A lane that cannot implement a capability must say so in the image. Drawing a native-looking control, a fake dialog, a fake tray, or an ASCII imitation of a GPU surface is prohibited. For this contract, only the following capability classes may render an honest labeled placeholder: VulkanCanvas, MetalCanvas, Tray icon, FileChooserDialog, ColorDialog, FontDialog."*

This rule prevented visual regressions where simulated or incomplete desktop dialogs were masqueraded as native controls. Consequently, Web `FontDialog` and TUI `ColorDialog`, `FontDialog`, and `FileChooserDialog` were rendered as bordered, static text frames reading `[degraded capability placeholder]`.

While honest about the absence of desktop OS dialog panels (e.g., Win32 `ChooseColorW` or AppKit `NSColorPanel`), this degradation strategy introduces substantial usability limitations:
1. **Web Capabilities Gaps:** Modern browsers do not expose a system-wide font selection dialog, but they natively support CSS font family cascading, `@font-face`, and semantic dropdown selectors. Rendering an inert placeholder on Web when a semantic font selector is fully idiomatic in HTML violates the platform fidelity principle.
2. **Terminal Affordances Gaps:** While terminal emulators lack modal graphical window managers, they natively support standard 16-color ANSI palettes, 256-color lookups, and text attribute flags (bold, dim, italic, underline, reverse). A terminal application invoking `ColorDialog` or `FontDialog` expects an authentic terminal picker experience (such as an ANSI color grid or attribute check group), not a dead-end placeholder.

This RFC defines the **Picker Capability Progression** (`CAP-029`): the migration path from inert placeholders to standard, idiomatic platform affordances on Web and TUI lanes while strictly maintaining the "no fake desktop decorations" invariant.

---

## 2. Web Lane Specification

### 2.1 FontDialog Progression
Browsers provide no native `<dialog type="font">` or `<input type="font">`. However, the Web platform's native font affordance consists of semantic font family groups paired with typographic controls.

- **DOM Structure:**
  ```html
  <div class="ng-font-picker" role="group" aria-label="Font Selection">
    <label class="ng-font-family-label">Family
      <select class="ng-font-family-select" aria-label="Font Family">
        <option value="system-ui" selected>System Default (system-ui)</option>
        <option value="sans-serif">Sans-Serif</option>
        <option value="serif">Serif</option>
        <option value="monospace">Monospace</option>
      </select>
    </label>
    <div class="ng-font-modifiers">
      <label class="ng-font-size-label">Size
        <input type="number" class="ng-font-size-input" min="8" max="72" value="12" step="1" />
      </label>
      <label class="ng-font-weight-label">Weight
        <select class="ng-font-weight-select">
          <option value="400" selected>Regular (400)</option>
          <option value="700">Bold (700)</option>
        </select>
      </label>
    </div>
  </div>
  ```
- **Lifecycle & Events:**
  - Upon user change or submit button activation, the picker emits `UiEvent::FontSelected { widget_id, font: Some(FontDescriptor) }`.
  - The descriptor carries `family: "system-ui"`, `size: 12.0`, `weight: FontWeight::Normal`.
  - Closing without selection emits `UiEvent::FontSelected { widget_id, font: None }`.
- **CSS Styling:**
  - Uses the active Native GUI Web palette variables (`--ng-bg`, `--ng-border`, `--ng-text`).
  - Fits within the widget's allocated layout bounds.

### 2.2 FileChooserDialog & ColorDialog Continuity
- `FileChooserDialog` continues to use standard browser `<input type="file">`.
- `ColorDialog` continues to use standard browser `<input type="color">`.
- Degraded placeholder rendering on Web is reserved solely for environments where DOM element construction fails (e.g. headless mock without window document).

---

## 3. TUI Lane Specification

### 3.1 ColorDialog Progression (ANSI 16-Color Grid)
Terminals render color via standard ANSI escape sequences (SGR 30–37, 90–97 foreground; 40–47, 100–107 background).

- **Grid Layout:**
  A 4x4 matrix of ANSI color cells rendered inside the allocated terminal cell grid:
  ```text
  ┌ Color Picker ──────────────────────┐
  │ [■ 0: Black  ] [■ 4: Blue   ]      │
  │ [■ 1: Red    ] [■ 5: Magenta]      │
  │ [■ 2: Green  ] [■ 6: Cyan   ]      │
  │ [■ 3: Yellow ] [■ 7: White  ]      │
  │ High Intensity:                    │
  │ [■ 8: BBlack ] [■12: BBlue  ]      │
  │ [■ 9: BRed   ] [■13: BMagenta]     │
  │ [■10: BGreen ] [■14: BCyan  ]      │
  │ [■11: BYellow] [■15: BWhite ]      │
  │ Enter: Select  Esc: Cancel         │
  └────────────────────────────────────┘
  ```
- **Interaction Contract:**
  - Arrow keys navigate the active cell.
  - `Enter` or `Space` commits the selection and emits `UiEvent::ColorSelected { widget_id, color: Some(Rgba) }` with the RGB equivalent of the ANSI color.
  - `Esc` or `q` cancels and emits `UiEvent::ColorSelected { widget_id, color: None }`.

### 3.2 FontDialog Progression (Text Attribute Toggles)
Terminals do not support arbitrary font faces or point sizes. The native terminal analogue of font configuration is terminal text rendition attributes.

- **TUI Affordance:**
  ```text
  ┌ Font & Style ──────────────────────┐
  │ [X] Bold / Bright                  │
  │ [ ] Dim / Faint                    │
  │ [ ] Italic                         │
  │ [X] Underline                      │
  │ [ ] Inverted / Reverse             │
  │ Family: Fixed Terminal Cell (TTY)  │
  │ Enter: Apply   Esc: Dismiss        │
  └────────────────────────────────────┘
  ```
- **Interaction & Events:**
  - Space toggles the focused attribute.
  - Enter commits and emits `UiEvent::FontSelected { widget_id, font: Some(FontDescriptor) }` with `weight: FontWeight::Bold` and monospace family.
  - Esc cancels and emits `UiEvent::FontSelected { widget_id, font: None }`.

### 3.3 FileChooserDialog (Bounded Path Input)
- In terminal environments where an OS file dialog does not exist, provide an interactive inline text input with directory auto-completion (`Tab`), defaulting to current working directory.

---

## 4. Contract Transition & Verification Rules

To uphold the project's **Verification Contract** (Rule 4: *Never weaken expectations to pass*):
1. **Contract Amendment Precedes Implementation:**
   This RFC document and the amendment to `docs/design/tui-and-wasm-screenshot-contract.md` §8 must be merged into the repository prior to modifying any contract tests.
2. **Atomic Lane Migration:**
   Each lane (Web, TUI) must migrate its implementation, update its unit tests, and recapture its screenshot gallery frames in a single atomic dispatch lane:
   - When migrating Web `FontDialog`: update `crates/native-gui-web`, re-capture `docs/screenshots/web/widgets/gui_widget_font_dialog.png`, update `baselines/web.json`, and update `web_backend_widget_kind_coverage_and_capability_placeholders`.
   - When migrating TUI `ColorDialog`/`FontDialog`: update `crates/native-gui-tui`, re-capture TUI screenshots, update `baselines/tui.json`, and update `capability_placeholders_name_the_capability_and_tui_lane`.
3. **No Intermediate Assertion Weakening:**
   Tests asserting `[degraded capability placeholder]` must remain strictly enforced until the replacement affordance test is simultaneously committed.

---

## 5. Acceptance Criteria

1. **RFC Acceptance:** `docs/decisions/cap-029-picker-capability-progression-rfc.md` created and referenced in `docs/backlog.md` under `B-1488`.
2. **Contract Amendment:** `docs/design/tui-and-wasm-screenshot-contract.md` §8 amended with Section §8.4 referencing this RFC.
3. **Traceability:** Backlog row `B-1488` updated with RFC reference and marked ready for implementation dispatch.
