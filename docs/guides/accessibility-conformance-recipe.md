# Accessibility Conformance Recipe: Building Fully Inclusive Desktop Applications in Rust

> **Normative Specifications:**
> - [CAP-001b GTK Accessible Name/Description Application and AT-SPI Evidence](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-001b-gtk-accessibility-contract.md)
> - [CAP-001d Cocoa NSAccessibility Mapping, Role Taxonomy, and Verification Protocol](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-001d-cocoa-accessibility-contract.md)
> - [DRAW-011 Canvas Accessibility Semantics & Retained Display Lists](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/draw-011-canvas-accessibility-semantics.md)
> - [CAP-002b Native Focus & Tab Traversal Contract](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-002b-native-focus-contract.md)
> - [CAP-004b System Theme & High Contrast Listener Contract](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-004b-native-theme-contract.md)
>
> **Core API Reference:**
> - [`crate::access`](../../crates/native-gui-core/src/access.rs) — [`AccessibleRole`](../../crates/native-gui-core/src/access.rs), [`AccessibleAction`](../../crates/native-gui-core/src/access.rs), [`AccessibilitySpec`](../../crates/native-gui-core/src/access.rs), [`AccessibilityState`](../../crates/native-gui-core/src/access.rs)
> - [`crate::focus`](../../crates/native-gui-core/src/focus.rs) — [`is_focusable`](../../crates/native-gui-core/src/focus.rs), [`default_focusable`](../../crates/native-gui-core/src/focus.rs)
> - [`crate::theme`](../../crates/native-gui-core/src/theme.rs) — [`Theme`](../../crates/native-gui-core/src/theme.rs), [`ThemeMode`](../../crates/native-gui-core/src/theme.rs), [`ThemeCapabilities`](../../crates/native-gui-core/src/theme.rs), [`HighContrastPreset`](../../crates/native-gui-core/src/theme.rs)
> - [`crate::ui::Ui`](../../crates/native-gui-core/src/ui.rs) — [`Ui::set_accessible_name`](../../crates/native-gui-core/src/ui.rs), [`Ui::set_accessible_description`](../../crates/native-gui-core/src/ui.rs), [`Ui::accessibility`](../../crates/native-gui-core/src/ui.rs), [`Ui::set_focusable`](../../crates/native-gui-core/src/ui.rs), [`Ui::focus`](../../crates/native-gui-core/src/ui.rs), [`Ui::focus_next`](../../crates/native-gui-core/src/ui.rs)
> - [`crate::widgets::WidgetSpec`](../../crates/native-gui-core/src/widgets.rs) — [`with_accessible_name`](../../crates/native-gui-core/src/widgets.rs), [`with_accessible_description`](../../crates/native-gui-core/src/widgets.rs), [`with_focusable`](../../crates/native-gui-core/src/widgets.rs)
>
> **Tracking Backlog Items:** `B-204` (Shared Access Model), `B-205` (GTK AT-SPI), `B-206` (Win32 UIA/MSAA), `B-207` (Cocoa NSAccessibility), `B-208` (Access Example Pair), `B-613` (Accessibility Conformance Recipe)

---

## 1. Executive Overview & The Native Accessibility Imperative

Desktop software accessibility is not merely an optional polish item; it is a fundamental requirement for inclusive computing, civil rights compliance (such as the US Americans with Disabilities Act / Section 508, EU EN 301 549, and the European Accessibility Act), and professional desktop software delivery. Users with diverse sensory, physical, cognitive, and neurological capabilities navigate desktop software using **Assistive Technologies (AT)**, including:
- **Screen Readers**: Orca (Linux), NVDA / JAWS / Windows Narrator (Windows), VoiceOver (macOS).
- **Screen Magnifiers & Contrast Modifiers**: Windows Magnifier, macOS Zoom, High Contrast and Contrast Themes.
- **Alternative Input Systems**: Switch access devices, head tracking, eye-gaze pointers, and pure keyboard navigation.

### The `native-gui` Approach: Native-First Parity

Many cross-platform toolkits attempt to simulate accessibility by synthesizing an artificial, parallel document object model in userspace, or worse, completely ignore native accessibility APIs in custom rendered canvas scenes. This results in lagging announcements, missing parent-child hierarchies, broken screen reader cursors, and broken focus rings.

In `native-gui`, accessibility follows the core library philosophy: **one shared, backend-agnostic semantic contract compiling down to 100% native platform accessibility bridges**.

```
                           +-------------------------------------+
                           |      Shared Application Code        |
                           |   (Ui::set_accessible_name, etc.)   |
                           +-------------------------------------+
                                              |
                                              v
                           +-------------------------------------+
                           |     Shared Model: crates/native-gui-core/src/access.rs     |
                           | AccessibleRole, AccessibilitySpec,  |
                           |      AccessibilityState (of)        |
                           +-------------------------------------+
                                              |
                     +------------------------+------------------------+
                     |                        |                        |
                     v                        v                        v
        +-------------------------+ +-------------------+ +-------------------------+
        |   Win32 UIA / MSAA      | |  Linux GTK4 AT-SPI| |  macOS NSAccessibility  |
        |  WM_GETOBJECT bridge    | | GtkAccessible prop| |  NSAccessibilityElement |
        |  IAccessible & UIA Root | | org.a11y.atspi bus| |  accessibilityLabel/Help|
        +-------------------------+ +-------------------+ +-------------------------+
                     |                        |                        |
                     v                        v                        v
            Inspect.exe / NVDA            Accerciser / Orca       Accessibility Inspector
```

1. **Windows (`crates/native-gui-win32/src/lib.rs`)**:
   - Every control answers `WM_GETOBJECT` for `OBJID_CLIENT` with an `IAccessible` implementation (`NativeGuiAccessible`).
   - Standard controls (`BUTTON`, `EDIT`, `COMBOBOX`) are subclassed so their system accessibility objects inherit the shared accessible metadata without breaking system-level hit-testing, bounding rectangles, or native action triggers.
   - Backend-owned window classes (`Window`, `Container`, `SplitPane`, `Canvas`, `DataGrid`) expose direct UI Automation root fragment providers (`IRawElementProviderFragmentRoot`, `IRawElementProviderSimple`).
2. **Linux (`crates/native-gui-gtk/src/lib.rs`)**:
   - Every widget implements `gtk::Accessible`.
   - Accessible names and descriptions bind directly to `gtk::accessible::Property::Label` and `gtk::accessible::Property::Description`.
   - Synchronous property mutations emit standard AT-SPI2 D-Bus events (`org.a11y.atspi.Event.Object:PropertyChange:accessible-name`) over the session bus to Orca.
3. **macOS (`crates/native-gui-cocoa/src/lib.rs`)**:
   - Standard AppKit views are decorated via the formal `NSAccessibility` protocol (`setAccessibilityLabel:`, `setAccessibilityHelp:`, `setAccessibilityRole:`).
   - Structural containers and layout separators set `isAccessibilityElement = NO`, preventing screen reader pollution, while interactive widgets set `isAccessibilityElement = YES`.
4. **Headless Mock (`crates/native-gui-mock/src/lib.rs`)**:
   - Maintains an in-memory accessibility state machine. Every mutation, role check, and state projection can be verified in automated CI tests with zero display dependencies.

---

## 2. Core Semantic Model: Roles, Names, Descriptions, and State

The shared accessibility domain in `native-gui` lives in [`crates/native-gui-core/src/access.rs`](../../crates/native-gui-core/src/access.rs).

### 2.1 Accessible Roles (`AccessibleRole`)

The accessible role informs assistive technologies what a control is and what interaction patterns the user can expect. Rather than requiring developers to manually register raw OS integer constants, `AccessibleRole` is derived directly and exhaustively from the widget's [`WidgetKind`](../../crates/native-gui-core/src/widgets.rs).

| Portable `AccessibleRole` | Associated `WidgetKind` | Win32 UIA Control Type / MSAA Role | GTK4 `gtk::AccessibleRole` | macOS AppKit `NSAccessibilityRole` | Default Actions (`AccessibleAction`) |
|:---|:---|:---|:---|:---|:---|
| `Window` | `Window` | `UIA_WindowControlTypeId` / `ROLE_SYSTEM_WINDOW` | `Window` | `NSAccessibilityWindowRole` | *(none)* |
| `Container` | `Container` | `UIA_GroupControlTypeId` / `ROLE_SYSTEM_GROUPING` | `Group` | `NSAccessibilityGroupRole` *(hidden if unnamed)* | *(none)* |
| `Dialog` | `FileChooserDialog`, `ColorDialog`, `FontDialog` | `UIA_WindowControlTypeId` / `ROLE_SYSTEM_DIALOG` | `Dialog` | `NSAccessibilityWindowRole` | *(none)* |
| `Alert` | `AlertDialog` | `UIA_WindowControlTypeId` / `ROLE_SYSTEM_ALERT` | `Alert` | `NSAccessibilityWindowRole` | *(none)* |
| `Label` | `Label` | `UIA_TextControlTypeId` / `ROLE_SYSTEM_STATICTEXT` | `Static` | `NSAccessibilityStaticTextRole` | *(none)* |
| `Button` | `Button` | `UIA_ButtonControlTypeId` / `ROLE_SYSTEM_PUSHBUTTON` | `Button` | `NSAccessibilityButtonRole` | `Press` |
| `CheckBox` | `Checkbox` | `UIA_CheckBoxControlTypeId` / `ROLE_SYSTEM_CHECKBUTTON` | `Checkbox` | `NSAccessibilityCheckBoxRole` | `Toggle`, `Press` |
| `RadioButton` | `RadioButton` | `UIA_RadioButtonControlTypeId` / `ROLE_SYSTEM_RADIOBUTTON` | `RadioButton` | `NSAccessibilityRadioButtonRole` | `Press` |
| `Slider` | `Slider` | `UIA_SliderControlTypeId` / `ROLE_SYSTEM_SLIDER` | `Slider` | `NSAccessibilitySliderRole` | `Increment`, `Decrement` |
| `SpinBox` | `SpinBox` | `UIA_SpinnerControlTypeId` / `ROLE_SYSTEM_SPINBUTTON` | `SpinButton` | `NSAccessibilityIncrementorRole` | `Increment`, `Decrement` |
| `ProgressBar` | `ProgressBar` | `UIA_ProgressBarControlTypeId` / `ROLE_SYSTEM_PROGRESSBAR` | `ProgressBar` | `NSAccessibilityProgressIndicatorRole` | *(none)* |
| `Separator` | `Separator` | `UIA_SeparatorControlTypeId` / `ROLE_SYSTEM_SEPARATOR` | `Separator` | `NSAccessibilitySplitterRole` *(ignored)* | *(none)* |
| `Group` | `GroupBox` | `UIA_GroupControlTypeId` / `ROLE_SYSTEM_GROUPING` | `Group` | `NSAccessibilityGroupRole` | *(none)* |
| `TabList` | `Tabs` | `UIA_TabControlTypeId` / `ROLE_SYSTEM_PAGETABLIST` | `TabList` | `NSAccessibilityTabGroupRole` | *(none)* |
| `Image` | `Image` | `UIA_ImageControlTypeId` / `ROLE_SYSTEM_GRAPHIC` | `Img` | `NSAccessibilityImageRole` | *(none)* |
| `DatePicker` | `DatePicker`, `Calendar` | `UIA_CalendarControlTypeId` / `ROLE_SYSTEM_CLIENT` | `Widget` | `NSAccessibilityGroupRole` | *(none)* |
| `Link` | `LinkLabel` | `UIA_HyperlinkControlTypeId` / `ROLE_SYSTEM_LINK` | `Link` | `NSAccessibilityLinkRole` | `Press` |
| `TextInput` | `TextInput` | `UIA_EditControlTypeId` / `ROLE_SYSTEM_TEXT` | `TextBox` | `NSAccessibilityTextFieldRole` | *(none)* |
| `TextArea` | `TextArea` | `UIA_DocumentControlTypeId` / `ROLE_SYSTEM_TEXT` | `TextBox` | `NSAccessibilityTextAreaRole` | *(none)* |
| `ComboBox` | `ComboBox` | `UIA_ComboBoxControlTypeId` / `ROLE_SYSTEM_COMBOBOX` | `ComboBox` | `NSAccessibilityPopUpButtonRole` | `Open` |
| `List` | `ListView`, `DataList` | `UIA_ListControlTypeId` / `ROLE_SYSTEM_LIST` | `List` | `NSAccessibilityListRole` | `Select` |
| `Tree` | `TreeView` | `UIA_TreeControlTypeId` / `ROLE_SYSTEM_OUTLINE` | `Tree` | `NSAccessibilityOutlineRole` | `Select`, `Expand`, `Collapse` |
| `Table` | `DataGrid` | `UIA_TableControlTypeId` / `ROLE_SYSTEM_TABLE` | `Grid` | `NSAccessibilityTableRole` | `Select` |
| `SplitPane` | `SplitPane` | `UIA_PaneControlTypeId` / `ROLE_SYSTEM_SPLITBUTTON` | `Group` | `NSAccessibilitySplitGroupRole` | *(none)* |
| `Canvas` | `Canvas`, `VulkanCanvas` | `UIA_CustomControlTypeId` / `ROLE_SYSTEM_CLIENT` | `Widget` | `NSAccessibilityGroupRole` | *(none)* |
| `Toolbar` | `Toolbar` | `UIA_ToolBarControlTypeId` / `ROLE_SYSTEM_TOOLBAR` | `Toolbar` | `NSAccessibilityToolbarRole` | *(none)* |

### 2.2 Accessible Names (`name`)

The accessible name is the primary text announced by screen readers when navigating to a widget.
- **Toolkit Fallback**: If `name` is `None`, standard controls naturally fall back to their visible caption or text (for example, a button created with text `"Submit"` announces as `"Submit, button"`).
- **When to Specify Explicit Names**:
  1. **Icon-only buttons**: If a button contains an icon without text, screen readers announce `"unlabeled button"` unless an explicit accessible name is provided.
  2. **Text inputs without adjacent programmatic labels**: Search inputs or form fields that rely on placeholder text or spatial layout.
  3. **Complex widgets & Canvases**: Custom drawing areas or graphics that render charts, diagrams, or status indicators.
- **Naming Rule**: **Never include the role in the accessible name.** Say `"Save"`, never `"Save Button"`. Assistive technology announces the role automatically based on `AccessibleRole`. Repeating the role results in verbose, confusing announcements like `"Save Button, button"`.

```rust
// Spec builder configuration:
let save_btn = ui.create_with(
    WidgetSpec::builder(WidgetKind::Button)
        .with_icon(IconRole::Save)
        .with_accessible_name("Save document")
        .with_accessible_description("Writes the active document to disk")
        .build()
)?;

// Dynamic runtime modification:
ui.set_accessible_name(save_btn, "Save document (modified)")?;
```

### 2.3 Accessible Descriptions (`description`)

An accessible description provides secondary, supplemental information announced after a short pause or when the user queries for help (e.g., `VO+Shift+H` in VoiceOver or `Insert+F1` in NVDA).
- Use descriptions to communicate **shortcuts**, **format requirements** (e.g., `"Password must be at least 12 characters"`), or **consequences of destructive actions** (e.g., `"Permanently deletes the selected user from the database"`).
- Do not repeat the accessible name in the description.

```rust
ui.set_accessible_description(delete_btn, "Permanently removes the record; this cannot be undone.")?;
```

### 2.4 Accessible State Projections (`AccessibilityState`)

The accessible state is projected dynamically from the widget specification:
```rust
pub struct AccessibilityState {
    pub enabled: bool,
    pub checked: Option<bool>,
    pub selected: bool,
}
```
Assistive technologies query this state in real time:
- **`enabled: false`**: The control announces as **"unavailable"** or **"disabled"**. Actions are suppressed.
- **`checked: Some(true)` / `Some(false)`**: For checkable widgets, announced as **"checked"** or **"not checked"**.
- **`selected: true`**: In lists, grids, and tabs, announced as **"selected"**.

Because the native bridges bind to live widget properties, mutating state via `ui.set_enabled(btn, false)` immediately dispatches OS accessibility events without widget destruction or recreation.

---

## 3. Keyboard Navigation and Focus Management (CAP-002)

Total keyboard operability is a mandatory prerequisite for accessibility conformance. Users with motor impairments or visual impairments cannot use precision pointing devices.

### 3.1 Focus Traversal Contract

1. **Tab & Shift+Tab Navigation**: Pressing `Tab` moves forward through the focus order; pressing `Shift+Tab` moves backward.
2. **Deterministic Focus Order**: The traversal order follows the logical visual flow of the UI hierarchy (depth-first traversal through layout containers).
3. **Per-Kind Focus Defaults (`crates/native-gui-core/src/focus.rs`)**:
   - **Focusable by default (`true`)**: `Button`, `Checkbox`, `RadioButton`, `Slider`, `SpinBox`, `ComboBox`, `TextInput`, `TextArea`, `ListView`, `TreeView`, `DataList`, `DataGrid`, `Tabs`, `DatePicker`, `LinkLabel`, `Canvas`.
   - **Non-focusable by default (`false`)**: `Window`, `Container`, `Label`, `Separator`, `GroupBox`, `Image`, `ProgressBar`, `SplitPane`, `VulkanCanvas`, `Toolbar`.
4. **Explicit Focus Overrides**:
   Use `.with_focusable(bool)` or `ui.set_focusable(widget_id, bool)` to adjust traversal:
   ```rust
   // Make an informational readonly text area non-focusable:
   ui.set_focusable(log_readout, false)?;

   // Make an interactive custom canvas focusable for keyboard controls:
   ui.set_focusable(interactive_canvas, true)?;
   ```
5. **Programmatic Focus**:
   ```rust
   // Focus a specific widget directly (e.g., moving focus to the first invalid field):
   ui.focus(name_input)?;

   // Programmatically advance or reverse focus:
   let next_widget = ui.focus_next()?;
   let prev_widget = ui.focus_previous()?;
   ```

### 3.2 Standard Keyboard Interaction Conventions

Applications built with `native-gui` should adhere to platform keyboard standards:

| Control Type | Key Commands | Standard Behavior |
|:---|:---|:---|
| **Push Button** | `Space`, `Enter` | Activates the button (dispatches `UiEvent::Clicked`). |
| **Checkbox** | `Space` | Toggles checked state (dispatches `UiEvent::Toggled`). |
| **Radio Button** | `Up` / `Down`, `Left` / `Right` | Moves selection between mutually exclusive options in the group. |
| **Slider / SpinBox** | `Left` / `Down`, `Right` / `Up` | Decrements or increments the value by small steps. `PageUp`/`PageDown` for large steps. |
| **ComboBox** | `Alt + Down` or `Space` | Opens the dropdown list. Arrow keys move selection; `Enter` confirms; `Esc` dismisses. |
| **List / DataGrid** | `Up` / `Down`, `Home` / `End` | Changes selected row. `Space` toggles row selection in multi-select mode. |
| **Tabs** | `Left` / `Right` | Switches active tab panel. |
| **Dialogs** | `Enter` / `Escape` | `Enter` triggers the default primary action; `Escape` triggers cancel/close. |

---

## 4. High Contrast & Assistive Theming (CAP-004)

Users with low vision, cataracts, macular degeneration, or photophobia rely on OS high-contrast themes. In high contrast mode, the operating system overrides application styling with a restricted, high-contrast palette guaranteeing WCAG 2.1 AAA contrast ratios (\(\ge 7:1\) for standard text, \(\ge 4.5:1\) for large text and interactive boundaries).

### 4.1 Following the System Theme (`crate::theme`)

The shipped CAP-004c contract reports the OS **light/dark** preference. It does not yet report whether high contrast is on. That detection is tracked as a follow-up backlog item; until it lands, let users choose a high-contrast preset in your app's settings.

```rust
use native_gui::{ThemeMode, UiEvent};

// Gate follow-the-system logic on real backend support.
if ui.theme_capabilities().system_detection {
    if let Some(mode) = ui.system_theme_mode() {
        ui.set_theme_mode(mode)?;
    }
}

// Later, in the event loop (only when `theme_capabilities().change_events`):
if let UiEvent::ThemeChanged { mode } = event {
    ui.set_theme_mode(mode)?;
}
```

### 4.2 High Contrast Color Presets

When rendering custom controls or canvases, never hardcode colors like `#E0E0E0` or `#333333`. Read the active theme's semantic tokens instead. For high contrast, install one of the built-in presets: `BlackOnWhite`, `WhiteOnBlack`, `Desert`, or `NightSky`. In each preset, `text`, `text_muted`, `accent`, `border`, `warning`, and `error` all meet WCAG 2.1 AAA (\(\ge 7:1\)) against `background` and `surface`. Unit tests in `crates/native-gui-core/src/theme.rs` enforce this.

```rust
use native_gui::{HighContrastPreset, Theme};

ui.set_theme(Theme::high_contrast(HighContrastPreset::WhiteOnBlack))?;

let colors = ui.theme().colors;
let bg = colors.background;   // Color::rgb(0, 0, 0)
let text = colors.text;       // Color::rgb(255, 255, 255)
let focus = colors.accent;    // focus rings, selection, links
let outline = colors.border;  // explicit borders replace shadows
```

### 4.3 High Contrast Conformance Rules

1. **Never convey information through color alone**: When indicating an error state, display an icon or descriptive text along with color changes.
2. **Maintain visible borders**: In standard themes, subtle drop shadows delineate cards and panels. In high-contrast modes, drop shadows vanish; always draw explicit 1px or 2px borders around interactive regions.
3. **Respect system focus rectangles**: Never suppress or hide focus rings (`outline: none` equivalent).

---

## 5. Custom Graphics & Canvas Accessibility (DRAW-011)

Custom-drawn surfaces (`WidgetKind::Canvas`) represent the biggest accessibility risk in modern applications: raw Direct2D, Cairo, or Metal draw calls render pixels directly to a framebuffer without informing the operating system what those pixels represent.

Under [DRAW-011 Canvas Accessibility Semantics](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/draw-011-canvas-accessibility-semantics.md):
1. **Canvas Container Semantics**:
   Every canvas widget must carry an accessible name and role describing the overall surface.
   ```rust
   ui.set_accessible_name(canvas, "Quarterly Revenue Bar Chart")?;
   ui.set_accessible_description(canvas, "Interactive chart displaying Q1-Q4 revenue. Use arrow keys to explore bars.")?;
   ```
2. **Keyboard Interactivity**:
   If a canvas contains interactive sub-elements (nodes in a diagram, points in a scatter plot), make the canvas focusable:
   ```rust
   ui.set_focusable(canvas, true)?;
   ```
3. **Live Status Announcer Pattern**:
   Pair dynamic canvases with an off-screen or adjacent accessible `Label` acting as a live status readout. When the user navigates items within the canvas via keyboard, update the label's text:
   ```rust
   ui.set_text(status_label, format!("Selected Q{}: ${}M revenue", quarter, amount))?;
   ```

---

## 6. Concrete Recipes & Runnable Code Patterns

### Recipe 1: Accessible Account Form with Icon Buttons & Validation

This recipe demonstrates building an accessible form featuring:
- Explicit accessible labels for text fields.
- Icon-only action buttons with proper accessible names and descriptions.
- Checkbox controls linked to dynamic enablement.
- Proper focus traversal.

```rust
use native_gui::prelude::*;

pub fn build_accessible_account_form<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = ui.create_with(
        WidgetSpec::builder(WidgetKind::Window)
            .text("Account Settings")
            .size(600, 480)
            .build(),
    )?;

    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.attach(window, root)?;

    // 1. Heading Label
    let heading = ui.create_with(
        WidgetSpec::builder(WidgetKind::Label)
            .text("Security & Profile Settings")
            .position(24, 20)
            .size(550, 28)
            .build(),
    )?;
    ui.attach(root, heading)?;

    // 2. Text Input with Programmatic Accessibility
    let email_label = ui.create_with(
        WidgetSpec::builder(WidgetKind::Label)
            .text("Email Address:")
            .position(24, 60)
            .size(140, 24)
            .build(),
    )?;
    ui.attach(root, email_label)?;

    let email_input = ui.create_with(
        WidgetSpec::builder(WidgetKind::TextInput)
            .text("user@example.com")
            .position(170, 58)
            .size(380, 28)
            .with_accessible_name("Email Address")
            .with_accessible_description("Primary login and notification email address")
            .build(),
    )?;
    ui.attach(root, email_input)?;

    // 3. Two-Factor Authentication Checkbox
    let mfa_checkbox = ui.create_with(
        WidgetSpec::builder(WidgetKind::Checkbox)
            .text("Enable Two-Factor Authentication (2FA)")
            .position(170, 100)
            .size(380, 24)
            .with_accessible_name("Enable Two-Factor Authentication")
            .with_accessible_description("Requires a hardware security key or authenticator app on sign-in")
            .build(),
    )?;
    ui.attach(root, mfa_checkbox)?;
    ui.set_checked(mfa_checkbox, true)?;

    // 4. Volume / Notification Slider
    let vol_label = ui.create_with(
        WidgetSpec::builder(WidgetKind::Label)
            .text("Alert Volume:")
            .position(24, 140)
            .size(140, 24)
            .build(),
    )?;
    ui.attach(root, vol_label)?;

    let volume_slider = ui.create_with(
        WidgetSpec::builder(WidgetKind::Slider)
            .position(170, 138)
            .size(380, 30)
            .with_accessible_name("Alert Volume")
            .with_accessible_description("Adjust notification volume level between 0 and 100 percent")
            .build(),
    )?;
    ui.attach(root, volume_slider)?;
    ui.set_range(volume_slider, 0, 100)?;
    ui.set_value(volume_slider, 75)?;

    // 5. Action Buttons with Stock Icons
    // CRITICAL: Icon-only or combined buttons MUST have an accessible name!
    let save_btn = ui.create_with(
        WidgetSpec::builder(WidgetKind::Button)
            .text("Save Changes")
            .position(170, 200)
            .size(160, 32)
            .with_icon(IconRole::Save)
            .with_accessible_name("Save Changes")
            .with_accessible_description("Writes profile updates to your local system configuration")
            .build(),
    )?;
    ui.attach(root, save_btn)?;

    let delete_btn = ui.create_with(
        WidgetSpec::builder(WidgetKind::Button)
            .text("Delete Account")
            .position(350, 200)
            .size(160, 32)
            .with_icon(IconRole::Delete)
            .with_accessible_name("Delete Account")
            .with_accessible_description("Permanently removes account data; disabled until confirmed")
            .build(),
    )?;
    ui.attach(root, delete_btn)?;
    ui.set_enabled(delete_btn, false)?; // Starts disabled (announces as unavailable)

    // 6. Live Status Announcement Region
    let status_label = ui.create_with(
        WidgetSpec::builder(WidgetKind::Label)
            .text("Ready")
            .position(24, 260)
            .size(550, 24)
            .with_accessible_name("Status readout")
            .build(),
    )?;
    ui.attach(root, status_label)?;

    Ok(window)
}
```

### Recipe 2: Dynamic Live Property Updates & State Synchronization

This recipe shows how modifying application state (e.g. validating an input or toggling a safety switch) synchronizes accessible state live across native bridges:

```rust
use native_gui::prelude::*;

pub struct FormController {
    delete_button: WidgetId,
    confirm_checkbox: WidgetId,
    status_label: WidgetId,
}

impl FormController {
    /// Dispatched when the user toggles the safety confirmation checkbox.
    pub fn handle_confirm_toggle<B: Backend>(
        &self,
        ui: &mut Ui<B>,
        confirmed: bool,
    ) -> GuiResult<()> {
        if confirmed {
            // Enable the button: Native screen readers immediately broadcast the state change
            ui.set_enabled(self.delete_button, true)?;
            ui.set_accessible_description(
                self.delete_button,
                "Warning: Clicking will immediately erase all user records.",
            )?;
            ui.set_text(self.status_label, "Account deletion unlocked.")?;
        } else {
            // Disable the button: Announces as unavailable
            ui.set_enabled(self.delete_button, false)?;
            ui.set_accessible_description(
                self.delete_button,
                "Disabled. Check the confirmation box above to enable.",
            )?;
            ui.set_text(self.status_label, "Account deletion locked.")?;
        }
        Ok(())
    }
}
```

### Recipe 3: High-Contrast Adaptive Theme Handler

This recipe follows the system light/dark preference, lets the user opt into a high-contrast preset, and repaints custom canvas visuals from the active theme tokens:

```rust
use native_gui::prelude::*;
use native_gui::{HighContrastPreset, Theme, ThemeMode};

pub struct AdaptiveCanvasView {
    pub canvas_id: WidgetId,
    /// User setting; `None` follows the system light/dark preference.
    pub high_contrast: Option<HighContrastPreset>,
}

impl AdaptiveCanvasView {
    pub fn apply_theme<B: Backend>(
        &self,
        ui: &mut Ui<B>,
        system_mode: ThemeMode,
    ) -> GuiResult<()> {
        match self.high_contrast {
            Some(preset) => {
                ui.set_theme(Theme::high_contrast(preset))?;
                // Custom visuals must render with solid high-contrast outlines.
                ui.set_accessible_description(
                    self.canvas_id,
                    "High contrast chart rendering active: solid outlines enabled.",
                )?;
            }
            None => {
                ui.set_theme_mode(system_mode)?;
                ui.set_accessible_description(
                    self.canvas_id,
                    "Standard chart rendering active.",
                )?;
            }
        }
        // Repaint the canvas from `ui.theme().colors` on the next draw.
        Ok(())
    }
}
```

Call `apply_theme` at startup with `ui.system_theme_mode().unwrap_or(ThemeMode::Light)`, again when the user changes the setting, and again on every `UiEvent::ThemeChanged { mode }`.

---

## 7. Platform Verification & Auditing Tooling

Accessibility conformance cannot be verified through visual inspection alone. You must test with the native auditing tools and screen readers used by real people.

### 7.1 Windows: Verification with `Inspect.exe` and Screen Readers

#### Using `Inspect.exe` (Windows SDK)
`Inspect.exe` is the authoritative Microsoft tool for inspecting the accessibility tree exposed by Win32 windows and controls.

1. **Locate `Inspect.exe`**:
   Install the Windows SDK (included with Visual Studio Desktop C++ workload) or locate it at:
   ```
   C:\Program Files (x86)\Windows Kits\10\bin\<version>\x64\Inspect.exe
   ```
2. **Configure Inspect**:
   - In the toolbar dropdown, select **UI Automation** mode (to verify the `IRawElementProviderFragment` tree).
   - Switch the dropdown to **MSAA** mode (to verify `IAccessible` responses from `WM_GETOBJECT`).
   - Check **Watch Focus** to have Inspect automatically follow keyboard focus as you press `Tab`.
3. **Inspect Checklist**:
   - [ ] **Name**: Matches the specified `.with_accessible_name` or visible control text.
   - [ ] **ControlType**: Displays the expected UIA control type (`UIA_ButtonControlTypeId`, `UIA_EditControlTypeId`, etc.).
   - [ ] **HelpText**: Displays the assigned description (`with_accessible_description`).
   - [ ] **IsEnabled**: Reports `true` when active, `false` when disabled via `ui.set_enabled`.
   - [ ] **HasKeyboardFocus**: Reflects `true` when navigated to with `Tab`.
   - [ ] **BoundingRectangle**: Bounds match the physical screen coordinates of the control.

#### Testing with NVDA & Windows Narrator
- **NVDA (NonVisual Desktop Access)**:
  - Download free from [nvaccess.org](https://www.nvaccess.org/).
  - Turn on Speech Viewer: `NVDA Menu -> Tools -> Speech Viewer`.
  - Navigate the application using `Tab`, `Shift+Tab`, and Arrow keys.
  - Verify that every control speaks its name, role, state, and shortcut.
- **Windows Narrator**:
  - Toggle on/off using the global shortcut `Win + Ctrl + Enter`.
  - Use `Caps Lock + Right Arrow` to step through elements sequentially.

---

### 7.2 Linux: Verification with `Accerciser` and `Orca`

#### Using `Accerciser` (GNOME Interactive Accessibility Explorer)
`Accerciser` is the primary AT-SPI2 debugging application for GNOME and Linux desktops.

1. **Installation**:
   ```bash
   sudo apt-get install accerciser at-spi2-core
   # Or via Fedora / Red Hat:
   sudo dnf install accerciser at-spi2-core
   ```
2. **Launch & Navigation**:
   - Run `accerciser` in a terminal.
   - Launch your native application: `cargo run --features gtk-backend --example gui_access`.
   - In the Accerciser tree view on the left, locate the application under the root AT-SPI tree (`/org/a11y/atspi/accessible/root`).
   - Expand the application node to find the top-level `Window` and its child widgets.
3. **Verify Properties**:
   - Select an interactive widget. In the **Interface Viewer** panel:
     - Check `Accessible` -> `Name`: Must reflect the label.
     - Check `Accessible` -> `Description`: Must reflect help text.
     - Check `Accessible` -> `Role`: Displays `button`, `check box`, `text`, etc.
     - Check `Component` -> `Position & Size`: Bounding box matches visual layout.
4. **Event Monitor**:
   - Open the **Event Monitor** tab in Accerciser.
   - Check `object:property-change` and `object:state-changed`.
   - In your app, click a toggle or disable a button.
   - Verify that D-Bus events (`PropertyChange:accessible-name`, `StateChanged:enabled`) appear immediately in the event log.

#### Testing with Orca
- Start Orca: `orca --replace` or toggle via `Super + Alt + S`.
- Open speech preferences: `orca -s`.
- Navigate using `Tab` and `Orca Key + Space` to inspect controls.
- The repeatable protocol, and a Linux Orca 46.1 transcript from 2026-11-29,
  live in [Screen reader audit](../screen-reader-audit.md). That page is the
  place to add VoiceOver and NVDA transcripts for the same examples.

---

### 7.3 macOS: Verification with `Accessibility Inspector` and `VoiceOver`

#### Using `Accessibility Inspector` (Xcode Developer Tools)
Apple provides the `Accessibility Inspector` directly inside Xcode.

1. **Launch the Inspector**:
   - In Xcode: `Xcode -> Open Developer Tool -> Accessibility Inspector`.
   - Or launch from the terminal:
     ```bash
     open /Applications/Xcode.app/Contents/Applications/Accessibility\ Inspector.app
     ```
2. **Inspection Pointer Mode**:
   - Click the **Target** crosshair icon in the top left of the inspector toolbar.
   - Hover the mouse over any widget in your running `native-gui` application window.
   - The inspector will immediately lock onto the underlying `NSView` and display:
     - **Role**: `Button`, `Check Box`, `Text Field`, etc.
     - **Title / Label**: Value of `accessibilityLabel`.
     - **Help**: Value of `accessibilityHelp`.
     - **Element Status**: Shows whether `isAccessibilityElement` is `YES`.
3. **Automated Audit**:
   - Click the **Audit** (stethoscope) button in the Accessibility Inspector toolbar.
   - Select your application process and click **Run Audit**.
   - The audit automatically flags:
     - Controls missing accessible descriptions or labels.
     - Low contrast text elements.
     - Missing hit-test regions.

#### Testing with VoiceOver
- Toggle VoiceOver: `Cmd + F5`.
- VoiceOver modifier keys: `Control + Option` (abbreviated as `VO`).
- Navigate forward: `VO + Right Arrow`.
- Navigate backward: `VO + Left Arrow`.
- Activate control: `VO + Space`.
- Read descriptive help: `VO + Shift + H`.

---

### 7.4 Headless CI Verification: Automated Oracle Tests (`MockBackend`)

To ensure that accessibility regressions never enter the codebase, `native-gui` enables writing fast, headless unit tests using [`MockBackend`](../../crates/native-gui-mock/src/lib.rs).

```rust
#[cfg(test)]
mod accessibility_tests {
    use native_gui::prelude::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::access::{AccessibleRole, AccessibilityState};

    #[test]
    fn test_accessible_form_invariants() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        // 1. Create a button with explicit accessibility metadata
        let save_btn = ui.create_with(
            WidgetSpec::builder(WidgetKind::Button)
                .text("Save")
                .with_accessible_name("Save document")
                .with_accessible_description("Persists active file")
                .build(),
        ).expect("create button");

        // 2. Assert role is derived accurately
        let meta = ui.accessibility(save_btn).expect("accessibility metadata exists");
        assert_eq!(meta.role, AccessibleRole::Button);
        assert_eq!(meta.name.as_deref(), Some("Save document"));
        assert_eq!(meta.description.as_deref(), Some("Persists active file"));

        // 3. Verify state projection
        let spec = ui.widget(save_btn).expect("widget spec");
        let state = AccessibilityState::of(spec);
        assert!(state.enabled);

        // 4. Test live mutation
        ui.set_enabled(save_btn, false).expect("disable button");
        let spec = ui.widget(save_btn).expect("widget spec");
        let state = AccessibilityState::of(spec);
        assert!(!state.enabled, "disabled control must project enabled:false");

        // 5. Test dynamic accessible name update
        ui.set_accessible_name(save_btn, "Save document (offline)")
            .expect("update accessible name");
        let updated_meta = ui.accessibility(save_btn).expect("updated meta");
        assert_eq!(updated_meta.name.as_deref(), Some("Save document (offline)"));
    }

    #[test]
    fn test_focus_traversal_order() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, None).expect("window");
        let input1 = ui.create(WidgetKind::TextInput, None).expect("input 1");
        let label = ui.create(WidgetKind::Label, Some("Skip me")).expect("label");
        let input2 = ui.create(WidgetKind::TextInput, None).expect("input 2");

        ui.attach(window, input1).unwrap();
        ui.attach(window, label).unwrap();
        ui.attach(window, input2).unwrap();

        // Labels are not focusable by default; inputs are.
        assert_eq!(ui.is_focusable(input1), Some(true));
        assert_eq!(ui.is_focusable(label), Some(false));
        assert_eq!(ui.is_focusable(input2), Some(true));

        // Focus progression moves from input1 directly to input2, skipping label
        ui.focus(input1).unwrap();
        let next = ui.focus_next().unwrap();
        assert_eq!(next, Some(input2));
    }
}
```

---

## 8. Accessibility Conformance Checklist (WCAG 2.1 AA / Section 508)

Use this checklist during code review and QA release gating:

| # | Conformance Criterion | Requirement | Verification Method |
|:---|:---|:---|:---|
| **1** | **Non-Text Content (1.1.1)** | All icon-only buttons, image controls, and custom canvases have explicit accessible names. | Inspect tool check: zero elements with empty Name or "unlabeled". |
| **2** | **Info and Relationships (1.3.1)** | Input fields have associated accessible names matching visual labels; grouped controls are contained in `GroupBox`. | Screen reader tab walkthrough speaks every input's intended purpose. |
| **3** | **Meaningful Sequence (1.3.2)** | Tab traversal order follows visual and logical reading order (top-to-bottom, left-to-right). | Tab through the window using pure keyboard; focus ring never jumps erratically. |
| **4** | **Keyboard Operability (2.1.1)** | All functionality can be operated via keyboard alone (Space, Enter, Arrows, Esc). | Complete all application workflows without touching a mouse or trackpad. |
| **5** | **No Keyboard Traps (2.1.2)** | Focus can move away from any component using standard Tab / Shift+Tab keys. | Tab forward through all widgets and back without becoming trapped. |
| **6** | **Focus Visible (2.4.7)** | The active focused control displays a clear, unobstructed focus ring. | Visual check: focused control has distinct border/ring on all platforms. |
| **7** | **Contrast Minimum (1.4.3)** | Text against background achieves \(\ge 4.5:1\) contrast (\(\ge 3:1\) for large text). | Color contrast analyzer / Accessibility Inspector Audit. |
| **8** | **High Contrast Mode Support** | Layout and text remain legible when the OS switches into High Contrast mode. | Test with Windows Contrast Theme and macOS Increase Contrast. |
| **9** | **Name, Role, Value (4.1.2)** | Every interactive element exposes its native role, current state (checked, disabled), and value. | Verify role and state in `Inspect.exe` / `Accerciser` / `Accessibility Inspector`. |
| **10** | **Status Messages (4.1.3)** | Asynchronous operations (save complete, error alerts) update accessible readouts. | Screen reader speaks status update without stealing focus from user input. |

---

## 9. Common Anti-Patterns & Troubleshooting

### Anti-Pattern 1: Redundant Role in Accessible Name
- **Bad**: `ui.set_accessible_name(button, "Submit Button")`
- **Announcement**: Screen reader announces *"Submit Button, button"*.
- **Fix**: `ui.set_accessible_name(button, "Submit")` $\rightarrow$ Screen reader announces *"Submit, button"*.

### Anti-Pattern 2: The Unlabeled Icon Button Trap
- **Bad**: Adding an icon button without text or accessible name:
  ```rust
  let btn = ui.create_with(
      WidgetSpec::builder(WidgetKind::Button)
          .with_icon(IconRole::Settings)
          .build()
  )?;
  ```
- **Announcement**: VoiceOver/NVDA announces *"unlabeled button"*.
- **Fix**: Always specify `.with_accessible_name("Preferences")`.

### Anti-Pattern 3: Trapping Focus in Layout Containers
- **Bad**: Marking layout containers as focusable:
  ```rust
  ui.set_focusable(container, true)?; // Anti-pattern!
  ```
- **Consequence**: The user is forced to press Tab multiple times through invisible, non-interactive boxes.
- **Rule**: Only widgets with actionable keyboard semantics (`Button`, `TextInput`, `Slider`, interactive `Canvas`) should be focusable.

### Anti-Pattern 4: Hardcoding Low-Contrast Colors
- **Bad**: Setting custom background and text colors using hardcoded light gray on white:
  ```rust
  ui.set_background_color(panel, Color::rgb(240, 240, 240))?;
  // Label text defaults to #999999 -> Contrast ratio is 2.8:1 (FAIL!)
  ```
- **Fix**: Always test color combinations using a contrast calculator to guarantee at least 4.5:1, and offer a `Theme::high_contrast(HighContrastPreset::…)` option whose tokens are verified at WCAG AAA.

### Anti-Pattern 5: Crashing on Unimplemented Backend Bridges
- On platform backends that do not support a specific accessibility feature, `ui.set_accessible_name` may return `GuiError::UnsupportedCapability`.
- **Best Practice**: Follow the resilient pattern established in [`apps/native-gui-examples/examples/common/access_core.rs`](../../apps/native-gui-examples/examples/common/access_core.rs):
  ```rust
  fn apply_accessible_metadata<B: Backend>(
      ui: &mut Ui<B>,
      widget: WidgetId,
      name: &str,
      description: &str,
  ) -> GuiResult<()> {
      for res in [
          ui.set_accessible_name(widget, name),
          ui.set_accessible_description(widget, description),
      ] {
          if let Err(err) = res {
              if !matches!(err, GuiError::UnsupportedCapability(_)) {
                  return Err(err);
              }
          }
      }
      Ok(())
  }
  ```
  This ensures that your application populates the shared model everywhere, running cleanly on backends while maintaining full native compliance on platforms with complete bridges.
