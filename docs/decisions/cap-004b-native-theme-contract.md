# Decision Contract: CAP-004b Native Theme Application, Platform Styling, and Visual Evidence

- **ID:** B-230 / CAP-004b
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L2 cap-004b-native-theme
- **Scope:** `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-mock,native-gui-win32,native-gui-gtk,native-gui-cocoa}/src/lib.rs`

---

## 1. Context and Problem Statement

A modern cross-platform GUI framework must provide consistent semantic styling across light and dark visual modes without breaking native widget appearance or accessibility contrasts. Desktop operating systems handle theming through fundamentally different architectures:
- **Win32**: Classic Win32 controls do not utilize CSS or declarative style cascades. Backgrounds and text colors are negotiated synchronously during window drawing through window messages (`WM_ERASEBKGND`, `WM_CTLCOLORSTATIC`, `WM_CTLCOLORBTN`, `WM_CTLCOLOREDIT`, `WM_CTLCOLORLISTBOX`, `WM_CTLCOLORDLG`). Title bar chrome requires Desktop Window Manager (DWM) window attribute adjustments (`DWMWA_USE_IMMERSIVE_DARK_MODE`).
- **Linux GTK4**: Styling is strictly governed by CSS through `GtkCssProvider` attached to the display or widget context. GTK applies theme styles via class selectors, font metrics, and Adwaita / system palette variables.
- **macOS (Cocoa)**: AppKit uses `NSAppearance` (`NSAppearanceNameAqua`, `NSAppearanceNameDarkAqua`) coupled with dynamic `NSColor` semantic catalogs and layer-backed view properties.
- **Headless Mock**: Validates theme token resolution, override lifecycles, and backend sync without requiring graphics hardware.

Without a normative contract, platform differences cause severe visual regressions:
1. Direct-child labels on themed Win32 windows render with jarring white bounding boxes ("white strips") because static controls default to the system window brush.
2. Dynamic theme mode switches fail to update existing controls, leaving inconsistent half-themed user interfaces.
3. Overriding widget background/foreground colors can accidentally clobber control state brushes or leak GDI resources.
4. Unsupported style overrides (e.g. padding on controls that manage fixed layout borders) fail silently instead of reporting typed capabilities.

This contract defines the normative specification for native theme application, per-widget overrides, Win32/GTK/Cocoa parity, and visual evidence verification.

---

## 2. Theme Token Architecture and Shared Model

### 2.1 Design Tokens

The theme contract is anchored in `crates/native-gui-core/src/theme.rs`:
- **ThemeMode**: `ThemeMode::Light` and `ThemeMode::Dark`.
- **ThemeColors**: Semantic RGBA palette:
  - `background`: Canvas and window surface background.
  - `surface`: Elevated cards, panels, list backgrounds, and grouped containers.
  - `text`: Primary readable high-contrast typography.
  - `text_muted`: Secondary metadata, captions, placeholders, and disabled cues.
  - `accent`: Primary call-to-action, focus indicators, selection fills.
  - `border`: Subtle dividers, container outlines, control edges.
  - `warning`: Amber/orange warning badges and alert indicators.
  - `error`: Red critical errors, destructive actions, and invalid inputs.
- **ThemeSpacing**: Density units in logical DIPs: `xs` (4px), `sm` (8px), `md` (16px), `lg` (24px), `xl` (32px).
- **ThemeTypography**: Sized typographic roles: `body` (14px), `label` (12px), `title` (18px bold), `heading` (24px bold).

### 2.2 Per-Widget Overrides

Applications may override specific theme tokens on a per-widget basis via `Ui::set_theme_override`:
```rust
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeOverride {
    Background(Color),
    Foreground(Color),
    FontSize(f32),
    Padding(f32),
}
```
Overrides take precedence over the ambient theme tokens for that specific widget. Calling `Ui::clear_theme_overrides(widget_id)` restores inherited theme values.

---

## 3. Win32 Implementation Details

### 3.1 GDI Brush Management and Window Properties

Win32 controls do not maintain internal CSS styles. Coloration is driven by parent window message callbacks during device context (DC) painting.

In `crates/native-gui-win32/src/lib.rs`:
1. **Brush Lifecycle and Property Storage**:
   When a theme is applied, background and surface brushes are created via `CreateSolidBrush(RGB(...))` and stored as window properties:
   - `NATIVE_GUI_BG_BRUSH`: Handle to the `HBRUSH` for the control's background.
   - `NATIVE_GUI_BG_COLOR`: Packed `COLORREF` representing background RGB.
   - `NATIVE_GUI_FG_COLOR`: Packed `COLORREF` representing foreground text RGB.
   Any pre-existing GDI brush stored in `NATIVE_GUI_BG_BRUSH` is destroyed via `DeleteObject` prior to replacement. All brushes are freed on `WM_DESTROY` or widget removal.

2. **WM_ERASEBKGND**:
   Top-level windows and containers handle `WM_ERASEBKGND` by filling the client rectangle with the active theme background brush:
   ```rust
   let brush = GetPropW(hwnd, NATIVE_GUI_BG_BRUSH);
   FillRect(hdc, &client_rect, brush);
   ```

3. **WM_CTLCOLOR* Ancestor Inheritance**:
   The `window_proc` intercepts `WM_CTLCOLORSTATIC`, `WM_CTLCOLORBTN`, `WM_CTLCOLOREDIT`, `WM_CTLCOLORLISTBOX`, and `WM_CTLCOLORDLG`:
   - Text color is applied via `SetTextColor(hdc, fg_color)`.
   - To resolve the "white strips" defect (B-253), static labels and transparent checkboxes borrow the background color and brush from their **nearest themed ancestor**:
     ```rust
     let bg_color = ancestor_color.unwrap_or(theme.colors.background);
     SetBkMode(hdc, TRANSPARENT);
     SetBkColor(hdc, bg_color.to_colorref());
     return brush.0 as isize;
     ```

### 3.2 DWM Immersive Dark Mode

When `ThemeMode::Dark` is active, the Win32 window title bar is styled using the DWM API:
```rust
let use_dark_mode: BOOL = TRUE;
DwmSetWindowAttribute(
    hwnd,
    DWMWA_USE_IMMERSIVE_DARK_MODE,
    &use_dark_mode as *const _ as *const c_void,
    std::mem::size_of::<BOOL>() as u32,
);
```
This ensures native window borders and title chrome visually match dark theme client areas.

### 3.3 Typography and Fonts

Typography scales are translated into Win32 fonts using `CreateFontW`:
- Logical pixel height is calculated against the monitor's DPI:
  $\text{lfHeight} = -\text{round}\left(\frac{\text{point\_size} \times \text{DPI}}{72}\right)$.
- Font weights (400 for regular, 700 for bold) are applied to `LOGFONTW`.
- Fonts are assigned via `SendMessageW(hwnd, WM_SETFONT, hfont, TRUE)`.

---

## 4. Linux GTK4 Implementation Details

### 4.1 Global Display CssProvider

GTK4 enforces styling through CSS. In `crates/native-gui-gtk/src/lib.rs`:
1. A singleton `gtk::CssProvider` is instantiated and registered on the default display:
   ```rust
   let provider = gtk::CssProvider::new();
   gtk::style_context_add_provider_for_display(
       &gdk::Display::default().unwrap(),
       &provider,
       gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
   );
   ```
2. **CSS Generation**: The active `Theme` is compiled into a dynamic stylesheet string:
   ```css
   window { background-color: #1e1e1e; color: #ffffff; }
   entry, textview { background-color: #2d2d2d; color: #ffffff; border-color: #3f3f3f; }
   button { background-color: #3a3a3a; color: #ffffff; border-radius: 4px; }
   .native-gui-title { font-size: 18px; font-weight: bold; }
   .native-gui-heading { font-size: 24px; font-weight: bold; }
   .native-gui-muted { color: #888888; }
   .native-gui-accent { color: #007acc; }
   ```
3. When `set_theme` or `set_theme_mode` is called, `provider.load_from_data(...)` reloads the stylesheet in place. GTK dynamically recalculates style contexts for all visible widgets.

### 4.2 Per-Widget Overrides

- `ThemeOverride::Foreground(color)` and `ThemeOverride::Background(color)` apply dedicated CSS classes (`native-gui-override-<widget_id>`) to the `gtk::Widget`.
- `ThemeOverride::Padding(val)`: GTK widgets cannot arbitrary accept pixel padding on standard controls that use internal margins. If a widget kind does not support dynamic padding, `Backend::set_theme_override` returns `Err(GuiError::UnsupportedCapability("theme_override_padding"))`.

---

## 5. macOS Cocoa Implementation Details

### 5.1 NSAppearance and Dynamic Colors

In `crates/native-gui-cocoa/src/lib.rs`:
1. **Window Appearance**:
   Setting `ThemeMode::Dark` configures `NSWindow.appearance`:
   ```objc
   NSAppearanceName appearanceName = dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua;
   [window setAppearance:[NSAppearance appearanceNamed:appearanceName]];
   ```
2. **Background Color**:
   `[window setBackgroundColor:[NSColor colorWithSRGBRed:r green:g blue:b alpha:a]]`.
3. **Control Styling**:
   Labels, text fields, and buttons apply `setTextColor:` using `NSColor`. `NSFont` system instances are configured using `[NSFont systemFontOfSize:size weight:weight]`.
4. **Overrides**:
   Background overrides on containers and custom views are applied via layer-backed `wantsLayer = YES` and `layer.backgroundColor = CGColorRef`.

---

## 6. Headless Mock Reference Model

The `MockBackend` in `crates/native-gui-mock/src/lib.rs`:
1. Stores `theme: Theme` and `theme_overrides: HashMap<WidgetId, Vec<ThemeOverride>>`.
2. Validates theme updates without graphics subsystem dependencies.
3. Tests assert that mode switches update the active palette, overrides are retained through theme swaps, and clear operations reset state completely.

---

## 7. Public API Contract Summary

```rust
impl<B: Backend> Ui<B> {
    /// Sets the active theme tokens.
    pub fn set_theme(&mut self, theme: Theme) -> GuiResult<()>;

    /// Returns a reference to the active theme.
    pub fn theme(&self) -> &Theme;

    /// Convenience helper to switch between standard Light and Dark modes.
    pub fn set_theme_mode(&mut self, mode: ThemeMode) -> GuiResult<()>;

    /// Returns the active theme mode.
    pub fn theme_mode(&self) -> ThemeMode;

    /// Applies a specific theme override to a single widget.
    pub fn set_theme_override(&mut self, id: WidgetId, override_spec: ThemeOverride) -> GuiResult<()>;

    /// Returns the active overrides for a widget.
    pub fn theme_overrides(&self, id: WidgetId) -> Option<&[ThemeOverride]>;

    /// Removes all overrides on a widget, restoring theme defaults.
    pub fn clear_theme_overrides(&mut self, id: WidgetId) -> GuiResult<()>;
}
```

---

## 8. Resource Invariants and Cleanup

1. **GDI Leak Prevention**: In Win32, whenever an existing window has an `NATIVE_GUI_BG_BRUSH` replaced or destroyed, `DeleteObject` **MUST** be executed immediately.
2. **DWM Safety**: Title bar dark mode calls must gracefully tolerate pre-Windows 10 build 17763 runtimes where `DWMWA_USE_IMMERSIVE_DARK_MODE` is unsupported.
3. **CSS Class Sanitization**: When a widget is removed from the GTK hierarchy or overrides are cleared, all dynamically generated CSS classes must be unhooked.
4. **Theme Persistence Across Widget Creation**: Widgets created *after* `set_theme` has been invoked MUST inherit the active theme tokens on initial display without requiring manual re-application.

---

## 9. Error Handling and Edge Cases

| Condition | Behavior |
|---|---|
| Set theme override on non-existent widget | Returns `Err(GuiError::WidgetNotFound(id))`. |
| Set `ThemeOverride::Padding` on unsupported control | Returns `Err(GuiError::UnsupportedCapability("theme_override_padding"))`. |
| Clear overrides on widget with no overrides | Idempotent `Ok(())`. |
| Rapid mode toggling (Light -> Dark -> Light) | Brushes and stylesheets update atomically; no memory leaks or stale brush handles. |
| Contrast Inversion Guard | Theme tokens must guarantee WCAG AA contrast ratio ($\ge 4.5:1$) between `text` and `background`. |

---

## 10. Normative Conformance Test Scenarios

| Scenario ID | Test Case | Target Assertion |
|---|---|---|
| `CAP-NATTHM-001` | Light/Dark Theme Token Resolution | Verify `Theme::for_mode(Light)` and `Dark` return distinct contrast-compliant palettes. |
| `CAP-NATTHM-002` | Dynamic Mode Switch Application | Call `set_theme_mode(Dark)`; verify `ui.theme_mode() == ThemeMode::Dark` and colors reflect dark tokens. |
| `CAP-NATTHM-003` | Post-Creation Widget Theme Inheritance | Switch theme to Dark, then create a Button; verify button renders with Dark palette styles. |
| `CAP-NATTHM-004` | Single Widget Background Override | Apply `ThemeOverride::Background(red)` to Container; verify background is red while parent window is theme color. |
| `CAP-NATTHM-005` | Single Widget Foreground Override | Apply `ThemeOverride::Foreground(green)` to Label; verify label text color is green. |
| `CAP-NATTHM-006` | Typography Scale Override | Apply `ThemeOverride::FontSize(24.0)` to Label; verify font size scales up. |
| `CAP-NATTHM-007` | Clear Overrides Restoration | Apply background override, then `clear_theme_overrides`; verify widget reverts to standard theme surface color. |
| `CAP-NATTHM-008` | Win32 GDI Brush Replacement Invariant | Change background override 10 times in a loop; verify old brushes are freed via `DeleteObject` without GDI handle leaks. |
| `CAP-NATTHM-009` | Win32 Ancestor Brush Inheritance | Verify direct-child Label on themed Window borrows ancestor brush in `WM_CTLCOLORSTATIC` (zero white bounding box). |
| `CAP-NATTHM-010` | Win32 DWM Immersive Dark Mode Application | Verify `DwmSetWindowAttribute` is called with `DWMWA_USE_IMMERSIVE_DARK_MODE` on theme switch to Dark. |
| `CAP-NATTHM-011` | GTK4 CssProvider Reload Consistency | Verify `GtkCssProvider` reloads stylesheet without dropping active widget signal handlers. |
| `CAP-NATTHM-012` | GTK4 Unsupported Padding Override Rejection | Attempt `ThemeOverride::Padding` on Button; verify returns `Err(UnsupportedCapability)`. |
| `CAP-NATTHM-013` | Cocoa NSAppearance Aqua/DarkAqua Switching | Verify `setAppearance:` maps `ThemeMode::Dark` to `NSAppearanceNameDarkAqua`. |
| `CAP-NATTHM-014` | High-DPI Font Height Calculation | Verify `CreateFontW` / `PangoFontDescription` scales logical font height proportionally with window DPI. |
| `CAP-NATTHM-015` | Headless Mock Determinism | Verify theme mode, override round-trip, and clear operations execute deterministically without display server. |
