# PG-005 Decision Contract: PropertyGrid Extensibility and General Availability (P9–P10)

- **Backlog row:** B-076 (`PG-005`), Lane L2 (`adv-propertygrid-extensibility-ga`) of the 2026-09-30 concurrent backlog wave.
- **Status:** **Accepted Normative Decision Contract** — Ready for implementation under `property-grid`.
- **Date:** 2026-09-30
- **Author:** Antigravity (cli-dispatch L2 adv-propertygrid-extensibility-ga)
- **Scope:** Capability groups P9 ("Extensibility & Customization") and P10 ("Production Hardening & GA") of the PropertyGrid advanced control family (`docs/roadmaps/advanced-controls-five-year-plan.md`), completing the PropertyGrid roadmap alongside P1–P2 (`crates/native-gui-core/src/properties.rs`, B-072), P4–P5 (`crates/native-gui-core/src/properties.rs`, B-073), P3 (`docs/decisions/pg-003-native-property-grid-editors.md`, B-074), and P6–P8 (B-075).
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (§2 Bet 2 wxPropertyGrid, §4 PropertyGrid Manifest P1–P10).
  - `crates/native-gui-core/src/properties.rs` (`PropertyValue`, `PropertyEditor`, `PropertyModel`, `PropertyEvent`, `PropertyId`, `ChangeToken`, `DenialReason`, `PendingChange`).
  - `docs/decisions/pg-003-native-property-grid-editors.md` (P3 native inline editor contract, flyweight hosting, commit/cancel semantics).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: extension traits, capability records, `PropertyGridBackend`, `OperationId`, `DecisionToken`).
  - `docs/quality/advanced-controls-test-plan.md` (§7 PropertyGrid cases PG-P1..P10, §13 `property_grid_10k.json` fixture).
  - `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`.
  - `apps/native-gui-examples/examples/gui_wysiwyg_editor.rs` & `apps/native-gui-examples/examples/common/wysiwyg_editor/**` (adopter migration target).

---

## 1. Executive Summary & Problem Statement

### 1.1 The Role of P9 and P10 in PropertyGrid GA

The `PropertyGrid` control provides typed, hierarchical property inspection and mutation across all native desktop platforms. Preceding milestones delivered:
- **P1 & P2 (B-072):** Shared typed arena model, 11 `PropertyValue` kinds, 9 `PropertyEditor` families, hierarchical nesting, and categorized/category-free projections.
- **P4 & P5 (B-073):** Complete mutation/lookup API, two-phase user change protocol (`request_change` → `commit_change` / `deny_change`) with default-deny `ChangeToken` semantics, and deterministic event ordering.
- **P3 (B-074):** Flyweight native inline editors for the 9 built-in families, dialog integration (Color, Date, Path), focus-preserving validation rollback, and keyboard activation.
- **P6–P8 (B-075):** Multi-selection, column resizing, splitter persistence, alphabetic/categorized sorting, filtering, and bulk batch updates.

**P9 ("Extensibility & Customization")** and **P10 ("Production Hardening & GA")** close the remaining gaps required to ship PropertyGrid as a tier-1 production control ready for general availability:
1. **Extensibility (P9):** Domain applications (e.g. 3D engines, CAD systems, UI visual designers, game toolkits) frequently require specialized properties not covered by the 9 primitive editor families—such as 3D coordinate vector pickers, curve editors, regex-validated masks, physics layer masks, and custom asset selectors. Applications need a clean, safe, backend-agnostic plugin SPI to register custom value codecs, custom inline editor factories, per-property attribute dictionaries, dynamic color swatches, inline icons, and diagnostic tracing hooks.
2. **Production Hardening & GA (P10):** A component is not production-ready until it exhibits bulletproof keyboard traversal, full assistive technology support across screen readers, hard performance guarantees under massive load (10,000 properties), seamless integration with OS dark and high-contrast themes, and proven migration of real-world production adopters (specifically replacing the hand-built ad-hoc inspector in `gui_wysiwyg_editor`).

### 1.2 Core Architectural Principles

- **Zero Unsafe in Consumer SPI:** Extensibility hooks (custom editors, codecs, adorners) run entirely in safe Rust through trait contracts.
- **Flyweight Native Control Composition:** Custom and built-in editors are ephemeral, flyweight native widgets. At any time, exactly zero or one native editor widget exists in memory. Idle rows are rendered via high-performance platform drawing pipelines (DirectWrite/GDI on Win32, Cairo/Pango on GTK4, CoreText on Cocoa).
- **No Canvas-Emulated Widgets:** Every editor is composed from genuine native controls or native container sub-hierarchies. PropertyGrid never draws faux software text inputs or buttons.
- **Deterministic Assistive Accessibility:** Screen readers (NVDA, JAWS, Narrator, Orca, VoiceOver) must see standard tree-grid and table accessibility patterns, not opaque blobs.
- **Strict Performance Ceilings:** 10,000 properties must load in $< 100$ ms, consume $< 15$ MiB of RSS delta, and scroll smoothly at 60 FPS ($\le 16.6$ ms frame time).

---

## 2. Group P9: Extensibility & Customization

```
+-----------------------------------------------------------------------------------------------+
| Label Column (Col 0)                      | Value Column & Inline Editor (Col 1)              |
+-----------------------------------------------------------------------------------------------+
| [Icon] [Swatch] Transform.Scale           | [ 1.0 , 1.0 , 1.0 ] (Custom 3D Vector Editor)     |
|   ↳ Attribute: {"step": 0.1, "min": 0.0}  |   ↳ Trait: CustomInlineEditor                     |
| [Icon] [Swatch] Material.DiffuseColor     | [ #FF3A86 ] [Sw] [...] (Custom Shader Codec)      |
|   ↳ Attribute: {"alpha": true}            |   ↳ Trait: PropertyValueCodec                     |
+-----------------------------------------------------------------------------------------------+
```

### 2.1 Per-Property Custom Attribute Maps

In real-world applications, properties require rich metadata that governs presentation, validation boundaries, formatting, and editor behavior without bloating the core `PropertyValue` enum.

#### 2.1.1 `PropertyAttributes` Data Model

```rust
use std::collections::BTreeMap;
use crate::Color;

/// Strongly-typed attribute value for property metadata and editor hints.
#[derive(Debug, Clone, PartialEq)]
pub enum AttributeValue {
    String(String),
    Bool(bool),
    Int(i64),
    Float(f64),
    Color(Color),
    Bytes(Vec<u8>),
}

/// Key-value attribute container attached to a property node.
/// Keys use standard namespaced lowercase identifiers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PropertyAttributes {
    entries: BTreeMap<String, AttributeValue>,
}

impl PropertyAttributes {
    pub fn new() -> Self {
        Self { entries: BTreeMap::new() }
    }

    pub fn set(&mut self, key: impl Into<String>, value: AttributeValue) -> &mut Self {
        self.entries.insert(key.into(), value);
        self
    }

    pub fn get(&self, key: &str) -> Option<&AttributeValue> {
        self.entries.get(key)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        match self.entries.get(key) {
            Some(AttributeValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.entries.get(key) {
            Some(AttributeValue::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    pub fn get_int(&self, key: &str) -> Option<i64> {
        match self.entries.get(key) {
            Some(AttributeValue::Int(i)) => Some(*i),
            _ => None,
        }
    }

    pub fn get_float(&self, key: &str) -> Option<f64> {
        match self.entries.get(key) {
            Some(AttributeValue::Float(f)) => Some(*f),
            _ => None,
        }
    }

    pub fn remove(&mut self, key: &str) -> Option<AttributeValue> {
        self.entries.remove(key)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &AttributeValue)> {
        self.entries.iter()
    }
}
```

#### 2.1.2 Standardized Attribute Vocabulary

| Attribute Key | Type | Target Editor(s) | Description |
|---|---|---|---|
| `"min"` | `Int` / `Float` | `Numeric`, `Slider` | Lower numerical boundary for clamping and stepper validation. |
| `"max"` | `Int` / `Float` | `Numeric`, `Slider` | Upper numerical boundary for clamping and stepper validation. |
| `"step"` | `Int` / `Float` | `Numeric`, `Slider` | Increment / decrement step size per click or keyboard arrow. |
| `"precision"` | `Int` | `Numeric`, `Float` | Number of decimal places rendered in display mode (default: 2). |
| `"unit"` | `String` | `Numeric`, `Slider` | Unit suffix rendered after number (e.g. `"px"`, `"ms"`, `"°"`, `"kg"`). |
| `"placeholder"` | `String` | `Text`, Custom | Muted watermark text displayed when string buffer is empty. |
| `"password"` | `Bool` | `Text` | Mask input characters with bullets/asterisks for sensitive data. |
| `"multiline"` | `Bool` | `Text`, Custom | Allow Enter to insert newlines instead of committing immediately. |
| `"file_filter"` | `String` | `Path` | Comma-separated file extensions for file chooser (e.g. `"*.png;*.jpg"`). |
| `"picker_mode"` | `String` | `Path` | `"open_file"`, `"save_file"`, or `"folder"`. |
| `"alpha"` | `Bool` | `Color` | Enable / disable alpha channel editing in color dialog. |
| `"enum_icons"` | `Bytes` | `Choice` | Optional serialized icon ids mapped to enum indices. |

---

### 2.2 Custom Value Codecs

A codec bridges domain-specific data types to and from portable strings and `PropertyValue` representations.

#### 2.2.1 `PropertyValueCodec` Trait Contract

```rust
use crate::error::GuiResult;
use crate::properties::PropertyValue;

/// Custom serializer / deserializer for domain property values.
pub trait PropertyValueCodec: Send + Sync {
    /// Unique identifier for this codec (e.g. "engine.vec3", "physics.collision_mask").
    fn codec_id(&self) -> &'static str;

    /// Formats a PropertyValue into a human-readable display string for Col 1.
    fn format_value(&self, value: &PropertyValue, attrs: &PropertyAttributes) -> String;

    /// Parses user-entered string text into a validated PropertyValue.
    /// Returns GuiError::InvalidInput with field context if parsing fails.
    fn parse_value(&self, text: &str, attrs: &PropertyAttributes) -> GuiResult<PropertyValue>;

    /// Validates whether a proposed PropertyValue conforms to domain rules.
    fn validate(&self, value: &PropertyValue, attrs: &PropertyAttributes) -> Result<(), String> {
        let _ = (value, attrs);
        Ok(())
    }
}
```

#### 2.2.2 Reference Codec Example: 3D Vector (`Vec3Codec`)

```rust
pub struct Vec3Codec;

impl PropertyValueCodec for Vec3Codec {
    fn codec_id(&self) -> &'static str {
        "math.vec3"
    }

    fn format_value(&self, value: &PropertyValue, attrs: &PropertyAttributes) -> String {
        let precision = attrs.get_int("precision").unwrap_or(2) as usize;
        match value {
            PropertyValue::Aggregate(elements) if elements.len() == 3 => {
                let x = elements[0].as_float().unwrap_or(0.0);
                let y = elements[1].as_float().unwrap_or(0.0);
                let z = elements[2].as_float().unwrap_or(0.0);
                format!("({x:.precision$}, {y:.precision$}, {z:.precision$})")
            }
            _ => "(0.0, 0.0, 0.0)".to_string(),
        }
    }

    fn parse_value(&self, text: &str, _attrs: &PropertyAttributes) -> GuiResult<PropertyValue> {
        let cleaned = text.trim().trim_start_matches('(').trim_end_matches(')');
        let parts: Vec<&str> = cleaned.split(',').map(|s| s.trim()).collect();
        if parts.len() != 3 {
            return Err(crate::error::GuiError::InvalidInput(
                "Expected 3 comma-separated coordinates: (X, Y, Z)".into(),
            ));
        }
        let x = parts[0].parse::<f64>().map_err(|_| crate::error::GuiError::InvalidInput("Invalid X float".into()))?;
        let y = parts[1].parse::<f64>().map_err(|_| crate::error::GuiError::InvalidInput("Invalid Y float".into()))?;
        let z = parts[2].parse::<f64>().map_err(|_| crate::error::GuiError::InvalidInput("Invalid Z float".into()))?;
        Ok(PropertyValue::Aggregate(vec![
            PropertyValue::Float(x),
            PropertyValue::Float(y),
            PropertyValue::Float(z),
        ]))
    }
}
```

---

### 2.3 User-Defined Custom Inline Editor Factories

Applications must be able to inject bespoke native controls when editing a cell without modifying `native-gui` internals.

#### 2.3.1 `CustomInlineEditor` Lifecycle Trait

```rust
use crate::{WidgetId, Ui, Backend};
use crate::properties::{PropertyId, PropertyValue};

/// State machine lifecycle for an active custom inline editor.
pub trait CustomInlineEditor {
    /// Returns the root native widget representing the editor.
    fn root_widget(&self) -> WidgetId;

    /// Reads the current in-progress value staged in the editor controls.
    fn current_value(&self) -> PropertyValue;

    /// External programmatic update: synchronizes the editor controls to a new value.
    fn set_value(&mut self, value: &PropertyValue) -> crate::error::GuiResult<()>;

    /// Requests keyboard focus inside the editor's primary input control.
    fn focus(&mut self);

    /// Called before commit to validate staged input. Returns Err(message) on invalid data.
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }

    /// Teardown hook called immediately before widget destruction.
    fn destroy(&mut self) {}
}

/// Factory trait for instantiating custom inline editors.
pub trait CustomEditorFactory<B: Backend>: Send + Sync {
    /// Unique identifier for this editor factory (e.g. "editor.gradient_slider").
    fn factory_id(&self) -> &'static str;

    /// Spawns the native inline editor inside the PropertyGrid cell container.
    fn create_editor(
        &self,
        ui: &mut Ui<B>,
        parent: WidgetId,
        property_id: PropertyId,
        initial_value: &PropertyValue,
        attrs: &PropertyAttributes,
    ) -> crate::error::GuiResult<Box<dyn CustomInlineEditor>>;
}
```

#### 2.3.2 Fallback and Error Containment Policy

If a property specifies a `Custom("unknown_factory")` that is not registered in the active `PropertyGridRegistry`:
1. The grid logs a diagnostic warning via `tracing::warn!`.
2. The grid does **not panic or crash**.
3. The grid falls back to `PropertyEditor::Text` using the property's codec (or default string representation).
4. If editing the fallback text succeeds, `request_change` is dispatched normally.

---

### 2.4 Inline Icons, Images, and Dynamic Color Swatches

Property rows often present visual cues beside their labels or values to indicate data type, warning states, texture thumbnails, or color values.

```rust
use std::path::PathBuf;
use crate::Color;

/// Visual adornment rendered in the label or value column.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyAdornment {
    /// No adornment.
    None,
    /// Solid or alpha-checkered color swatch (14x14 px rectangle with 1px border).
    Swatch(Color),
    /// Standard built-in system icon role (e.g. Folder, File, Warning, Locked).
    IconRole(crate::IconRole),
    /// Custom raster thumbnail image from asset path or memory.
    Image(PathBuf),
    /// Badged text badge with background pill color (e.g. "Deprecated", "GPU").
    Badge { text: String, background: Color, foreground: Color },
}

/// Placement location for the adornment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdornmentPlacement {
    /// Left of the property label in Column 0.
    LeadingLabel,
    /// Right of the property label in Column 0 (indicator/warning).
    TrailingLabel,
    /// Left of the value string in Column 1 (standard for Color swatches).
    LeadingValue,
}
```

#### Rendering & Update Semantics

- **Color Swatch:** Automatically rendered for any `PropertyValue::Color` or when `AdornmentPlacement::LeadingValue` with `PropertyAdornment::Swatch` is set. If the color contains alpha $< 255$, the swatch paints a $2 \times 2$ checkerboard background pattern before rendering the alpha fill.
- **Dynamic Updates:** Modifying a property value immediately updates its associated swatch in place without triggering a re-layout or recreation of the row's native cell.

---

### 2.5 Theme Tokens & High-Contrast Integration

PropertyGrid integrates with the system theme engine (`crates/native-gui-core/src/theme.rs`) and reacts dynamically to `UiEvent::ThemeChanged`.

#### 2.5.1 Semantic Theme Tokens

```rust
use crate::Color;

/// Semantic styling tokens governing PropertyGrid visual appearance.
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyGridThemeTokens {
    pub background: Color,
    pub border: Color,
    pub category_background: Color,
    pub category_foreground: Color,
    pub category_font_weight_bold: bool,
    pub label_foreground: Color,
    pub label_selected_foreground: Color,
    pub value_foreground: Color,
    pub value_modified_foreground: Color,
    pub value_selected_foreground: Color,
    pub selection_background: Color,
    pub selection_unfocused_background: Color,
    pub grid_line_color: Color,
    pub splitter_color: Color,
    pub splitter_hover_color: Color,
    pub validation_error_background: Color,
    pub validation_error_border: Color,
    pub validation_error_foreground: Color,
    pub high_contrast_mode: bool,
}
```

#### 2.5.2 High-Contrast (Accessibility) Guarantees

When the operating system signals High-Contrast mode (e.g. Windows High Contrast Black / White, GTK HighContrast, macOS Increase Contrast):
1. **Grid Lines:** Drawn as crisp 1px solid high-contrast borders (minimum 4.5:1 contrast ratio against cell background).
2. **Category Headers:** Must render with distinct inverted backgrounds or explicit framing borders, never subtle grey tints.
3. **Focus Rectangles:** Active focused cells draw a 2px dotted or solid contrasting focus outline (using `SystemColor::HighlightText`).
4. **Modified Values:** Instead of relying solely on bold font weight or subtle color tinting, modified values display an explicit asterisk (`*`) prefix or indicator badge to support colorblind users.

---

### 2.6 Diagnostic Tracing & Inspection Events

To enable automated debugging, developer telemetry, and IDE inspection, PropertyGrid emits structured diagnostic events through a dedicated inspection channel.

```rust
use crate::properties::{PropertyId, PropertyValue};

/// Diagnostic event emitted by PropertyGrid for monitoring and testing.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyGridDiagnosticEvent {
    EditorOpened { id: PropertyId, editor_kind: String },
    EditorCommitted { id: PropertyId, old_value: PropertyValue, new_value: PropertyValue },
    EditorCancelled { id: PropertyId, staged_value: PropertyValue },
    ValidationFailed { id: PropertyId, message: String },
    VirtualWindowScrolled { first_visible: usize, last_visible: usize, total_properties: usize },
    SplitterMoved { offset: i32, ratio: f32 },
    CustomCodecInvoked { codec_id: &'static str, operation: &'static str },
    MemoryHighWaterMark { live_nodes: usize, allocated_bytes: usize },
}
```

Applications register a diagnostic listener via `Ui::set_property_grid_diagnostic_listener(grid_id, callback)`.

---

## 3. Group P10: Production Hardening & GA

### 3.1 Comprehensive Keyboard Navigation Matrix

A production PropertyGrid must provide 100% mouse-free operability. It defines two distinct interaction modes: **Grid Navigation Mode** and **Inline Editing Mode**.

```
                        [ Enter / F2 / Printable Char ]
   +--------------------+ ----------------------------> +--------------------+
   |  Grid Navigation   |                                |   Inline Editing   |
   |        Mode        | <---------------------------- |        Mode        |
   +--------------------+   [ Enter / Escape / Tab ]     +--------------------+
```

| Key / Key Combo | Mode | Context | Action / Result |
|---|---|---|---|
| `Down Arrow` | Grid | Row focused | Move focus to the next visible row (expanding sub-nodes if already open). |
| `Up Arrow` | Grid | Row focused | Move focus to the previous visible row. |
| `Right Arrow` | Grid | Category / Parent row | If collapsed: expand category. If already expanded: move focus to first child. |
| `Left Arrow` | Grid | Category / Child row | If expanded category: collapse it. If child row: move focus to parent category. |
| `Home` / `End` | Grid | Any row | Jump focus to the first / last visible property row in the grid. |
| `PageUp` / `PageDown`| Grid | Any row | Jump focus up / down by one visible viewport page height (typically 15–25 rows). |
| `Enter` | Grid | Property row | Open inline editor for focused row. Focus moves into the native editor control. |
| `F2` | Grid | Property row | Standard universal edit/rename shortcut: open inline editor with text fully selected. |
| `Space` | Grid | Checkbox property | Immediately toggle boolean value via `request_change`; do not open text box. |
| `Space` | Grid | Dialog property | Trigger dialog button (Color picker, File browse) immediately. |
| `Tab` | Grid | Any cell | Advance focus to next UI control outside the grid (or next panel). |
| `Escape` | Edit | Editor active | **Cancel editing:** Discard staged text, rollback editor display, destroy editor control, restore focus to row. Zero `Changed` events. |
| `Enter` | Edit | Editor active | **Commit editing:** Invoke `request_change(id, staged_val)`. If committed: close editor, update cell display, advance focus to next row. |
| `Tab` | Edit | Editor active | **Commit & Advance:** Commit current editor and immediately activate inline editor on the next editable row. |
| `Shift + Tab` | Edit | Editor active | **Commit & Reverse:** Commit current editor and immediately activate inline editor on the previous editable row. |
| `Down` / `Up Arrow` | Edit | Choice / Combo | Cycle through dropdown options without closing the popup. |
| `Down` / `Up Arrow` | Edit | Spin / Numeric | Step value up or down by `step` attribute. |
| `Ctrl + C` | Grid | Property row | Copy property formatted string value (`"Label: Value"`) to system clipboard. |
| `Ctrl + V` | Grid | Property row | Paste clipboard text, invoke codec `parse_value`, and trigger `request_change`. |
| `Delete` / `Backspace`| Grid| Property row | If property is optional/nullable: reset to default/empty value. |

---

### 3.2 Screen-Reader Accessibility Mapping

PropertyGrid maps directly to native platform accessibility trees to ensure screen readers provide clear, intelligible announcements of categories, property labels, values, expansion states, and validation errors.

#### 3.2.1 Native Accessibility Architecture

```
+-------------------------------------------------------------------------------------------------+
| Win32 UI Automation (UIA)      | Linux AT-SPI2 / ATK           | macOS NSAccessibility          |
+--------------------------------+-------------------------------+--------------------------------+
| ControlType.DataGrid / Tree    | ROLE_TREE_TABLE / ROLE_TABLE  | NSAccessibilityOutlineRole     |
|   ↳ ISelectionProvider         |   ↳ AtkSelection              |   ↳ SelectedRowsAttribute      |
|   ↳ ITableProvider             |   ↳ AtkTable                  |   ↳ RowsAttribute              |
| Category: TreeItemControl      | ROLE_TABLE_CELL (Header)      | NSAccessibilityRowRole (Group) |
|   ↳ IExpandCollapseProvider    |   ↳ STATE_EXPANDABLE          |   ↳ DisclosedRowsAttribute     |
| Row: DataItemControl           | ROLE_TABLE_ROW                | NSAccessibilityRowRole         |
| Cell Col 0: Header / Text      | ROLE_ROW_HEADER / ROLE_CELL   | NSAccessibilityCellRole        |
| Cell Col 1: Edit / Value       | ROLE_TABLE_CELL               | NSAccessibilityCellRole        |
|   ↳ IValueProvider             |   ↳ AtkValue / AtkText        |   ↳ ValueAttribute             |
|   ↳ IToggleProvider (Checkbox) |   ↳ STATE_CHECKED / CHECKABLE |   ↳ NSAccessibilityCheckBoxRole|
|   ↳ IRangeValueProvider(Slider)|   ↳ AtkValue (min/max/step)   |   ↳ NSAccessibilitySliderRole  |
+-------------------------------------------------------------------------------------------------+
```

#### 3.2.2 Accessible Announcements & Relations

1. **Category Traversal:** When moving between categories, the screen reader announces: `"Appearance, collapsed, group 2 of 5"`. Expanding announces: `"Appearance, expanded, 4 items"`.
2. **Property Announcement:** Col 0 (Name) and Col 1 (Value) are combined into a composite label: `"Width: 720 pixels, editable text, item 1 of 4"`.
3. **Modified State:** If `is_modified == true`, the control reports `ItemStatus: "Modified"` (UIA) or appends `"modified"` to the accessibility description.
4. **Validation Error Adornment:** When a property has `validation: Some("Out of range")`, the editor element sets:
   - **Win32 UIA:** `ItemStatus: "Error: Out of range"`, `HelpText: "Out of range"`.
   - **Linux AT-SPI2:** Relation `RELATION_DESCRIBED_BY` pointing to the error tooltip label object.
   - **macOS:** `NSAccessibilityErrorMessageAttribute: "Out of range"`.
   - The screen reader immediately reads out the validation error as focus enters the control.

---

### 3.3 Calibrated Performance Budgets for 10,000 Properties

To prevent UI hitching, frame drops, or runaway memory consumption in data-intensive applications, PropertyGrid enforces strict, measurable performance budgets validated by automated benchmarks.

#### 3.3.1 Benchmark Fixture Specification: `property_grid_10k.json`

The benchmark uses a deterministic fixture containing:
- Exactly 10,000 property nodes.
- 500 top-level categories (average 20 properties per category).
- Balanced distribution across all 11 `PropertyValue` variants:
  - 3,000 `Text` strings.
  - 2,500 `Numeric` (`Int`, `Uint`, `Float`).
  - 1,500 `Bool` (Checkbox).
  - 1,000 `Choice` (Enum with 5 options).
  - 500 `Color`.
  - 500 `Date`.
  - 500 `Path`.
  - 500 `Aggregate` (nested 3-element vectors).
- 2,000 properties configured with custom `PropertyAttributes`.
- 1,000 properties carrying active `validation` error strings.

#### 3.3.2 Budget Limits & Acceptance Thresholds

$$\text{Scroll Frame Budget} \le 16.66\,\text{ms} \quad (60\,\text{FPS steady state})$$
$$\text{Single Edit Latency } p95 \le 2.0\,\text{ms}$$

| Metric | Target | Hard Fail Threshold | Test Level | Verification Mechanism |
|---|---|---|---|---|
| **Cold Ingestion / Population** | $< 50$ ms | $> 100$ ms | L1 / L2 | Measure elapsed time to parse `property_grid_10k.json` and build model arena. |
| **Initial Native Window Layout** | $< 30$ ms | $> 60$ ms | L3 Native | Time from widget attach to first native window paint event. |
| **Steady-State Scroll Frame Time**| $< 8$ ms | $> 16.6$ ms | L3 Native | Virtualized scroll across 10,000 rows (sub-16.6 ms avoids frame drops). |
| **Flyweight Native Controls** | 1 control | $> 2$ controls | L2 / L3 | Audit live platform window handles (`HWND`, `GtkWidget`, `NSView`). |
| **Single Row Edit Commit** | $< 1$ ms ($p95$) | $> 2$ ms | L1 / L2 | Time from `commit_change` to model update and visible row repaint. |
| **Category Collapse / Expand** | $< 5$ ms | $> 10$ ms | L2 / L3 | Time to recalculate visible projection list and adjust scrollbar extents. |
| **Total RSS Memory Footprint** | $< 10$ MiB | $> 15$ MiB | L1 / Stress | Memory delta before and after populating 10,000 nodes ($\le 120$ bytes/node). |

---

### 3.4 Concrete Migration Plan for `gui_wysiwyg_editor`

The visual designer example (`apps/native-gui-examples/examples/gui_wysiwyg_editor.rs`) currently uses a primitive, hand-rolled inspector composed of ad-hoc container widgets (`WidgetKind::Label`, `WidgetKind::TextInput`, and two `WidgetKind::Button`s for apply and toggle) in the center panel.

#### 3.4.1 As-Is State Audit (`apps/native-gui-examples/examples/gui_wysiwyg_editor.rs`)

```rust
// Lines 190-206 in existing gui_wysiwyg_editor.rs:
let inspector = ui.create(WidgetKind::Label, Some(&localizer.tr(keys::PANEL_INSPECTOR_EMPTY)))?;
let inspector_input = ui.create(WidgetKind::TextInput, None)?;
let inspector_apply = ui.create(WidgetKind::Button, Some(&localizer.tr(keys::BTN_APPLY_TEXT)))?;
let inspector_toggle = ui.create(WidgetKind::Button, Some(&localizer.tr(keys::BTN_TOGGLE_CHECKED)))?;
```
- Only supports editing a single string or toggling a boolean via explicit button clicks.
- Requires manual multi-line string formatting in `update_inspector()` (lines 440–490).
- Lacks undoable command integration for individual property adjustments.
- Cannot inspect complex properties (colors, dimensions, paddings, anchors).

#### 3.4.2 Target State Architecture with `PropertyGrid`

The migrated inspector lives in a dedicated docked right pane (`right_col`), hosting a full `Ui::property_grid`.

```
+---------------------------------------------------------------------------------------------------+
| WYSIWYG Designer Window (960 x 600)                                                               |
+---------------------------------------------------------------------------------------------------+
| Menu Bar: [File] [Edit] [View] [Templates]                                                        |
| Toolbar:  [Undo] [Redo] [Open] [Save]                                                             |
+----------------------+---------------------------------------+------------------------------------+
| Left Pane (Palette)  | Center Pane (Canvas Viewport)         | Right Pane (PropertyGrid Inspector)|
+----------------------+---------------------------------------+------------------------------------+
| [Button]             |                                       | [-] Identity                       |
| [TextInput]          |   +--------------------+              |   ID: #102                         |
| [Checkbox]           |   | [X] Click Me       |              |   Kind: Button                     |
| [Label]              |   +--------------------+              | [-] Geometry                       |
| [Container]          |                                       |   X: 120 px                        |
|                      |                                       |   Y: 80 px                         |
|                      |                                       |   Width: 140 px                    |
|                      |                                       |   Height: 36 px                    |
|                      |                                       | [-] Appearance                     |
|                      |                                       |   Text: "Click Me"                 |
|                      |                                       |   BgColor: [ #3A86FF ] [Sw] [...]  |
|                      |                                       |   Enabled: [X]                     |
+----------------------+---------------------------------------+------------------------------------+
| Status Bar: Ready                                                                                 |
+---------------------------------------------------------------------------------------------------+
```

#### 3.4.3 Migration Step-by-Step Runbook

1. **Step 1: Declare Inspector Property Model Structure:**
   Create an inspector bridge in `apps/native-gui-examples/examples/common/wysiwyg_editor/inspector_adapter.rs`.
   Define the projection from `DesignNode` to `PropertyModel`:
   - Category `"Identity"`: `id` (Uint, read-only), `kind` (Enum, read-only).
   - Category `"Geometry"`: `x`, `y`, `width`, `height` (Numeric `Int` with `"unit": "px"`, `"min": 0`).
   - Category `"Appearance"`: `text` (Text with `"placeholder": "Button label"`), `background_color` (Color with swatch), `enabled` (Bool checkbox).
   - Category `"Layout"`: `direction` (Choice: Horizontal/Vertical), `padding` (Numeric).
2. **Step 2: Replace Ad-hoc Widgets in `gui_wysiwyg_editor.rs`:**
   Remove `inspector_input`, `inspector_apply`, `inspector_toggle`.
   Instantiate `let prop_grid = ui.property_grid(right_col)?;`.
3. **Step 3: Bi-Directional Event Binding:**
   - **Selection Change:** When user clicks a node on the Canvas or in the tree list, call `inspector_adapter::sync_from_node(&mut prop_grid, &selected_node)`.
   - **Property Change Event:** Hook `PropertyEvent::Changed`:
     ```rust
     match event {
         UiEvent::PropertyChanged { property_id, new_value } => {
             let command = inspector_adapter::create_command(selected_node_id, property_id, new_value);
             shell.apply_command(command);
         }
         _ => {}
     }
     ```
   - Each property modification routes through the existing `shell.apply_command(...)` pipeline, automatically populating the Undo/Redo stack!
4. **Step 4: Verification & Parity Gate:**
   Verify `gui_wysiwyg_editor` compiles on default, GTK4, and Win32 features. Run `mock_wysiwyg_editor` to ensure headless parity.

---

### 3.5 Production GA Readiness Checklist

| Category | Item | Verification Gate | Owner / Artifact |
|---|---|---|---|
| **Architecture** | Bounded Memory Footprint | 10,000 properties consume $< 15$ MiB RSS | Benchmark PG-P10-013 |
| **Architecture** | Single-Control Virtualization | Exactly 0 or 1 native editor widget active | Mock audit PG-P3-001 |
| **Extensibility** | Custom Codecs | Registration, formatting, and parsing round-trip | Suite PG-P9-001..002 |
| **Extensibility** | Custom Inline Editor SPI | Safe trait contracts without library forks | Suite PG-P9-003..004 |
| **Extensibility** | Adornments & Swatches | Real-time color swatches and icon rendering | Visual test PG-P9-005 |
| **Keyboard** | 100% Mouse-Free Traversal | F2, Enter, Escape, Tab, Arrows, PageUp/Down | Conformance PG-P10-010 |
| **Accessibility** | UIA / AT-SPI2 / NSAccessibility | Table/Tree roles, Value/Toggle, error relations | A11Y Audit PG-P10-012 |
| **Performance** | Scroll Latency Budget | Steady-state scrolling $\le 16.6$ ms ($> 60$ FPS) | Benchmark PG-P10-014 |
| **Performance** | Cold Ingestion Budget | 10,000 properties loaded in $< 100$ ms | Benchmark PG-P10-013 |
| **Adopter** | WYSIWYG Designer Migration | Replaces ad-hoc inspector with PropertyGrid | `apps/native-gui-examples/examples/gui_wysiwyg_editor.rs` |
| **Theming** | OS Dark & High-Contrast Mode | 4.5:1 contrast, visible high-contrast borders | Theme suite PG-P9-007 |
| **Platforms** | 4-Backend Parity | Mock, Win32, GTK4, Cocoa parity verified | Matrix CI run |

---

## 4. Normative Conformance Matrix (PG-P9-001 through PG-P10-015)

The implementation must pass these 15 normative conformance scenarios:

| Test ID | Title | Test Level | Scenario & Verification Criteria |
|---|---|---|---|
| **PG-P9-001** | `test_property_attributes_storage_and_query` | L1 Model | Attach standard and custom attributes (`"min"`, `"max"`, `"step"`, `"custom_meta"`) to a property node. Query attributes by key. Verify type-safe extraction and values surviving serialization round-trip. |
| **PG-P9-002** | `test_custom_value_codec_lifecycle` | L1 Model | Register a custom `Vec3Codec`. Format a `PropertyValue::Aggregate` into `" (1.00, 2.00, 3.00)"`. Parse text `"(4.5, -2.1, 0.0)"`. Verify correct `PropertyValue` output. Inject invalid text `"(abc, 1)"` and assert `GuiError::InvalidInput`. |
| **PG-P9-003** | `test_custom_editor_factory_activation` | L2 Mock | Register a `CustomEditorFactory`. Trigger editor activation on target property. Verify `create_editor` is invoked, `root_widget()` is attached to cell, and staged input propagates through `current_value()`. |
| **PG-P9-004** | `test_unregistered_custom_editor_fallback` | L2 Mock | Assign a property to `PropertyEditor::Custom("missing_editor")`. Attempt activation. Verify system logs warning, does not panic, and gracefully opens standard `PropertyEditor::Text` fallback editor. |
| **PG-P9-005** | `test_inline_color_swatch_dynamic_update` | L2 / L4 | Create a `Color` property. Verify Col 1 renders a leading swatch matching RGB color. Programmatically mutate color to `Color(0, 255, 0)`. Verify swatch updates immediately without full row recreation. |
| **PG-P9-006** | `test_property_adornment_icons_and_badges` | L2 Mock | Attach `PropertyAdornment::IconRole(IconRole::Warning)` and `Badge { text: "Beta" }` to property labels. Verify layout geometry reserves appropriate leading margins and badge strings are rendered. |
| **PG-P9-007** | `test_theme_tokens_dark_mode_transition` | L2 / L3 | Apply dark theme tokens. Verify background, category headers, grid lines, and selection colors transition to dark palette. Emit `UiEvent::ThemeChanged` and assert immediate palette invalidation. |
| **PG-P9-008** | `test_high_contrast_accessibility_borders` | L2 / L3 | Enable High-Contrast mode. Verify grid lines render with 1px solid high-contrast borders and active cell outlines draw a 2px high-visibility contrasting focus rectangle. |
| **PG-P9-009** | `test_diagnostic_tracing_event_stream` | L1 / L2 | Register a diagnostic listener. Open an editor, commit a change, trigger a validation error, and scroll the grid. Verify `EditorOpened`, `EditorCommitted`, `ValidationFailed`, and `VirtualWindowScrolled` events are received with correct timestamps and IDs. |
| **PG-P10-010** | `test_comprehensive_keyboard_traversal` | L2 Mock | Drive complete keyboard walkthrough: Down/Up arrow navigation, Right arrow category expand, Left arrow collapse, Enter to activate editor, Tab to commit and advance to next row, Shift+Tab to reverse. Assert exact focus trajectory. |
| **PG-P10-011** | `test_f2_activation_and_escape_cancellation` | L2 Mock | Focus a text property. Press `F2` to activate inline editor. Type new text `"Temporary"`. Press `Escape`. Verify editor control is destroyed, focus returns to cell, previous value is preserved, and zero `Changed` events emit. |
| **PG-P10-012** | `test_screen_reader_accessibility_patterns` | L3 Native | Query accessibility provider interface. Verify root reports `Table`/`TreeTable` role, categories report `ExpandCollapse` pattern, cells expose `Value` / `Toggle` patterns, and invalid cells expose `ItemStatus` / `described-by` error text. |
| **PG-P10-013** | `test_10k_properties_cold_load_and_memory` | L1 / PERF | Ingest `property_grid_10k.json` (10,000 properties, 500 categories). Assert total instantiation time $< 100$ ms and RSS memory delta $< 15$ MiB ($\le 120$ bytes/node). |
| **PG-P10-014** | `test_virtualized_scroll_frame_budget` | L3 / PERF | Simulate rapid scrolling across 10,000 rows. Assert frame render time $\le 16.6$ ms ($> 60$ FPS) with steady-state latency $p95 < 8$ ms. Confirm exactly 0 or 1 native editor widgets exist throughout the scroll sequence. |
| **PG-P10-015** | `test_wysiwyg_editor_inspector_roundtrip` | L2 / L3 | Instantiate WYSIWYG editor shell with PropertyGrid inspector. Select a Canvas button node. Mutate `"Width"` via PropertyGrid. Verify `Command::Resize` is dispatched, preview updates, and `Undo` restores original dimension in the grid. |

---

## 5. Cross-Backend Platform Mappings

### 5.1 Windows (Win32 & UI Automation)

- **Container & Hosting:**
  - The PropertyGrid host is to be a custom registered Win32 window class (`NgrsPropertyGrid`; proposed, not yet implemented) with `WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_CLIPCHILDREN`.
  - Double-buffered GDI+ / Direct2D rendering in `WM_PAINT` prevents flickering during resize and scrolling.
  - Category headers and idle property rows are painted directly into the back-buffer memory DC.
- **Flyweight Native Editors:**
  - When editing begins, the corresponding Win32 control (`EDIT`, `COMBOBOX`, `BUTTON`) is created as a child of the grid with bounds aligned precisely to Column 1.
  - Subclassed via `SetWindowSubclass` to intercept `WM_KEYDOWN` (`VK_RETURN`, `VK_ESCAPE`, `VK_TAB`) before the control processes it.
- **Accessibility:**
  - Implements `IRawElementProviderSimple`, `ITableProvider`, `ISelectionProvider`, and `IExpandCollapseProvider`.
  - Child elements return virtual `IRawElementProviderSimple` handles using UIA fragment roots.

### 5.2 Linux (GTK4 & AT-SPI2)

- **Container & Hosting:**
  - Built using `GtkScrolledWindow` wrapping a custom `GtkWidget` layout or a virtualized `GtkListView` using `GtkSignalListItemFactory`.
  - Custom drawing for idle rows uses Cairo / Pango via `gtk_drawing_area_set_draw_func`.
- **Flyweight Native Editors:**
  - Dynamic overlay: `GtkEntry`, `GtkDropDown`, `GtkCheckButton` attached via `GtkOverlay` at the cell coordinates.
  - Event controllers: `GtkEventControllerKey` attached to intercept Enter/Escape/Tab before GTK default navigation handles them.
- **Accessibility:**
  - Implements GTK4 `GtkAccessible` with `GTK_ACCESSIBLE_ROLE_TREE_GRID`, `GTK_ACCESSIBLE_ROLE_ROW`, and `GTK_ACCESSIBLE_ROLE_GRID_CELL`.
  - Validation errors bind via `gtk_accessible_update_relation(..., GTK_ACCESSIBLE_RELATION_DESCRIBED_BY, ...)`.

### 5.3 macOS (Cocoa & NSAccessibility)

- **Container & Hosting:**
  - `NSScrollView` wrapping a custom `NSView` subclass or an `NSOutlineView` configured with cell-recycling.
  - High-DPI Retina rendering using CoreGraphics and CoreText.
- **Flyweight Native Editors:**
  - Ephemeral `NSTextField`, `NSPopUpButton`, `NSButton` added as subviews to the active row.
  - Uses `NSControlTextEditingDelegate` to intercept `-control:textView:doCommandBySelector:` (`insertNewline:`, `cancelOperation:`, `insertTab:`).
- **Accessibility:**
  - Implements `NSAccessibilityOutlineRole`, `NSAccessibilityRowRole`, and `NSAccessibilityCellRole`.
  - Exposes `NSAccessibilityDisclosedRowsAttribute` for category collapse/expand.

### 5.4 Headless MockBackend

- **In-Memory Virtual Double:**
  - Pure in-memory representation tracking row count, visible projection list, active editor state, and event history.
  - Injected input hooks:
    - `mock_activate_editor(property_id)`
    - `mock_input_text(property_id, text)`
    - `mock_commit(property_id)`
    - `mock_cancel(property_id)`
    - `mock_scroll_to(row_index)`
  - Deterministic timing and synthetic memory allocation queries for CI performance test suites.

---

## 6. Architectural Boundaries & Non-Goals

### In Scope for P9 & P10
- Per-property custom attributes, value codecs, custom editor factories, swatches, and theme tokens.
- Complete keyboard navigation matrix (F2, Tab, Arrows, Enter, Escape).
- Screen-reader accessibility (UIA, AT-SPI2, NSAccessibility).
- 10,000-property performance benchmarks and virtualization guarantees.
- Concrete migration plan and execution for `gui_wysiwyg_editor`.
- Conformance test cases PG-P9-001 through PG-P10-015.

### Explicitly Out of Scope (Non-Goals)
- **General Spreadsheet Engine:** PropertyGrid is an inspector for named object properties, not an infinite tabular spreadsheet calculation engine (no formula evaluation, no arbitrary multi-column matrices beyond label/value).
- **Direct Database ORM Binding:** PropertyGrid binds to Rust data models in memory; direct SQL/GraphQL fetching is the responsibility of application layers.

---

## 7. Decision Summary & Ratification

| Dimension | Decision | Rationale |
|---|---|---|
| **Custom Editor SPI** | Safe `CustomInlineEditor` trait with flyweight native widget lifecycle. | Prevents unsafe code while enabling arbitrary domain-specific editors (3D vectors, gradients). |
| **Attribute Storage** | `BTreeMap<String, AttributeValue>` in `PropertyAttributes`. | Space-efficient for sparse metadata; provides type-safe accessors for standard and custom keys. |
| **Editor Allocation** | Exactly $\le 1$ native editor widget alive at any point in time. | Guarantees minimal memory and handle consumption, scaling smoothly to 10,000+ properties. |
| **Keyboard Standard** | Universal spreadsheet/inspector model (F2 rename, Tab cycle, Enter commit, Esc cancel). | Conforms to standard desktop conventions across Visual Studio, Blender, Unity, and Xcode. |
| **A11Y Architecture** | Native TreeGrid / Table accessibility patterns with error descriptions. | Full screen-reader accessibility on Windows (UIA), Linux (AT-SPI2), and macOS (NSAccessibility). |
| **WYSIWYG Adopter** | Replace ad-hoc container controls with full PropertyGrid mapped to command pipeline. | Validates real-world production utility and unlocks full undoable property editing in the designer. |
