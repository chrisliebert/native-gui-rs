# CAP-025 Decision: ProgressBar Indeterminate Mode Contract

- **Backlog row:** B-276 (`CAP-025`), Lane L2 (`design-indeterminate-progress`) of Wave 24 concurrent backlog dispatch (2026-10-01).
- **Status:** **Accepted Normative Design Contract** — Ready for implementation across Mock, Win32, GTK4, and Cocoa.
- **Date:** 2026-10-01
- **Author:** Antigravity (cli-dispatch L2 design-indeterminate-progress)
- **Sources consulted:**
  - `docs/audits/gtk-sample-audit.md` (Spinner, GtkProgressBar pulse).
  - `docs/audits/wxwidgets-sample-audit.md` (Gauge pulse and marquee behavior).
  - `docs/audits/qt-sample-audit.md` (QProgressBar busy/indeterminate mode: min=0, max=0).
  - `crates/native-gui-core/src/widgets.rs` (`WidgetKind::ProgressBar`, `WidgetSpec`).
  - `docs/reference/widget-reference.md` (`ProgressBar` APIs and properties).

---

## 1. Executive Summary

This decision contract defines the normative data model, mode transitions, timer lifecycles, and cross-backend
platform mappings for **`ProgressBar` Indeterminate (Marquee/Pulse) Mode** (`CAP-025`).

### Key Decisions

1. **`ProgressMode` Enum & `WidgetSpec.progress_mode`:** Adds public enum `ProgressMode { Determinate, Indeterminate }`
   with default `Determinate`, configured via `with_progress_mode` and mutated via `Ui::set_progress_mode`.
2. **Animation Loop and Pulse Semantics:**
   - In `Determinate` mode, progress reflects a scalar value in range `[0.0, 1.0]`.
   - In `Indeterminate` mode, scalar values are ignored; the control renders a continuous moving marquee block
     (Win32/Cocoa) or requires periodic pulsing (`pulse_progress` on GTK4 or internal timer source).
3. **Timer Resource Lifecycle Invariants:**
   Background animation timers must **suspend** when the widget is hidden (`Ui::hide`), destroyed (`Ui::remove`),
   or when its parent window is minimized, preventing CPU wakeups and power drain when invisible.
4. **Native Substrate Mappings:**
   - **Win32:** Toggles window style `PBS_MARQUEE` and sends message `PBM_SETMARQUEE(TRUE/FALSE, msec)`.
   - **GTK4:** Invokes `gtk::ProgressBar::pulse()`; managed by an internal GLib idle/timeout source attached
     to widget visibility.
   - **Cocoa:** Invokes `[indicator setIndeterminate:YES]`, `[indicator startAnimation:nil]` and `stopAnimation:nil`.
   - **Mock:** Reference state machine tracking mode, marquee state, and pulse invocation counts.
5. **Conformance Test Suite:** 15 comprehensive conformance scenarios (`PROG-001` through `PROG-015`).

---

## 2. Core Domain Model & Public API

```rust
/// Progress bar rendering mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ProgressMode {
    /// Progress represents a known percentage between 0.0 and 1.0.
    #[default]
    Determinate,
    /// Progress represents an ongoing task of unknown duration (marquee/busy animation).
    Indeterminate,
}

impl ProgressMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Determinate => "determinate",
            Self::Indeterminate => "indeterminate",
        }
    }
}
```

### Public API on `Ui<B>`

```rust
impl<B: Backend> Ui<B> {
    /// Sets the progress bar mode between Determinate and Indeterminate.
    pub fn set_progress_mode(&mut self, widget_id: WidgetId, mode: ProgressMode) -> GuiResult<()>;

    /// Advances the pulse/marquee animation by one tick.
    pub fn pulse_progress(&mut self, widget_id: WidgetId) -> GuiResult<()>;
}
```

---

## 3. Conformance Test Suite (PROG-001..015)

| ID | Title | Verification Condition |
|---|---|---|
| `PROG-001` | Default Mode Determinate | `ProgressBar` spec defaults to `ProgressMode::Determinate`. |
| `PROG-002` | Builder ProgressMode Setting | `ProgressBar::new().with_progress_mode(...)` sets spec mode. |
| `PROG-003` | Mode Round-Trip | `ui.set_progress_mode` updates spec and forwards to backend. |
| `PROG-004` | Non-ProgressBar Rejection | Calling `set_progress_mode` on a `Button` returns `Err(UnsupportedWidget)`. |
| `PROG-005` | Win32 Style Toggle | Win32 asserts `PBS_MARQUEE` style and `PBM_SETMARQUEE` message. |
| `PROG-006` | GTK Pulse Invocation | Calling `pulse_progress` advances `gtk::ProgressBar::pulse()`. |
| `PROG-007` | Cocoa Animation Start/Stop | Cocoa calls `startAnimation:` on indeterminate and `stopAnimation:` on determinate. |
| `PROG-008` | Hidden Animation Suspension | Hiding an indeterminate progress bar suspends animation timers. |
| `PROG-009` | Destruction Cleanup | Removing the progress bar cleans up GLib sources / marquee timers. |
| `PROG-010` | Value Ignored in Indeterminate | `set_progress_value` in indeterminate mode preserves mode without error. |
| `PROG-011` | Transition Indeterminate to Determinate | Returning to determinate restores scalar progress rendering. |
| `PROG-012` | Accessible Role Preservation | Accessibility role remains `ROLE_SYSTEM_PROGRESSBAR`. |
| `PROG-013` | Accessible Busy State | Screen readers announce indeterminate state or busy status. |
| `PROG-014` | Mock Pulse Counter | Mock records pulse invocation count in `MockWidgetRecord`. |
| `PROG-015` | Pre-Dispatch Invariant | Switching modes does not trigger unnecessary layout recomputation. |
