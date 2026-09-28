# PG-005 Decision Contract: PropertyGrid Extensibility and GA (P9–P10)

- **Backlog row:** B-076 (PG-005), lane L7 (adv-propertygrid) of the 2026-09-28 wave.
- **Status:** **Design contract landed 2026-09-28 — implementation NOT started.** This document is the normative specification, extensibility architecture, and GA acceptance contract for the final phase of the PropertyGrid advanced control family.
- **Scope:** Capability groups P9 ("Extensibility and appearance") and P10 ("Production quality and GA") of the PropertyGrid advanced control family (`docs/roadmaps/advanced-controls-five-year-plan.md`), completing the design contract suite following PG-001/PG-002 (B-072/B-073), PG-003 (B-074), and PG-004 (B-075).
- **Sources read:** `docs/roadmaps/advanced-controls-five-year-plan.md` (P9–P10 manifest, Bet 2, Year 3 GA gate), `src/properties.rs`, `src/theme.rs` (`Theme`, `ThemeMode`, `ThemeColors`), `src/artprov.rs` (`IconRole`), `src/widgets.rs`, `src/ui.rs`, `docs/quality/advanced-controls-test-plan.md` (Cases PG-P9-001..006, PG-P10-001..008), `docs/design/wysiwyg-editor-design.md`, `examples/common/wysiwyg_editor/document.rs`, `docs/spikes/advanced-control-architecture-rfc.md`.

---

## 1. Problem Statement

With the typed data model (PG-001/PG-002), platform-native inline editors (PG-003), and selection/column/filtering/virtualization foundations (PG-004) specified, the PropertyGrid family reaches its production and extensibility phase:

1. **Extensibility & Appearance (P9):** Applications require metadata attributes on individual properties (e.g. numeric ranges, precision, placeholders, units), custom value codecs for domain types, custom editor registration seams, value adornments (color swatches, icon role glyphs, status badges), and strict adherence to the application's active `Theme` tokens (dark/light mode, high contrast).
2. **Production Quality & GA (P10):** A platform control cannot be declared General Availability (GA) without passing rigorous release gates:
   - Full state persistence and serialization (preserving expansion, splitter position, selections, and scroll anchor);
   - Diagnostics and health monitoring snapshots;
   - Complete accessibility coverage across screen readers (UIA on Windows, AT-SPI on Linux, NSAccessibility on macOS) with zero mouse requirement;
   - 10,000-property performance gate verified against hardware benchmarks;
   - Complete migration blueprint for `gui_wysiwyg_editor`, replacing its hand-built property inspector controls with the unified `PropertyGrid`.

This contract specifies the extensibility seams, theme integration, GA verification suite, and adopter migration plan.

---

## 2. Source Audit: What Exists Today vs. Gaps Closed

### Existing Foundations

| Area | What Exists Today | Where |
|---|---|---|
| Property Model | Stable IDs, 11 value variants, 9 built-in editor families, two-phase change veto protocol. | `src/properties.rs` |
| Native Editors | Specification of 9 native flyweight editors, focus traversal, rollback protocol. | `docs/decisions/pg-003-native-property-grid-editors.md` |
| Selection & Columns | Multi-selection, splitter drag/persist, label editing, sort/filter, virtualization. | `docs/decisions/pg-004-propertygrid-selection-columns.md` |
| Theming Subsystem | `ThemeMode`, `ThemeColors`, `ThemeSpacing`, `ThemeTypography`, per-widget overrides. | `src/theme.rs`, `src/ui.rs` |
| Stock Art Provider | 26 portable stock icon roles (`IconRole`), theme-aware rasterization. | `src/artprov.rs` |
| WYSIWYG Inspector | Hand-built inspector assembled from `Container`, `Label`, `TextInput`, `ComboBox`, `Slider`. | `examples/gui_wysiwyg_editor.rs` |

### Gaps Closed by this PG-005 Contract

1. **Per-Property Attributes:** Typed key-value attribute bag modifying editor presentation and validation constraints.
2. **Custom Codecs and Custom Editor Seam:** Extensibility hooks allowing applications to register domain types and custom cell editor factories.
3. **Value Images & Swatches:** Adornment protocol for prepending custom icons, color swatches, or status pills before the value text.
4. **Theme Token Integration:** Formal rules mapping `ThemeColors` to alternating row backgrounds, category banners, borders, and error highlights.
5. **State Serialization:** Full JSON schema for saving/restoring user inspector state.
6. **Diagnostics Snapshot:** Structured observability schema for inspection tree audits.
7. **Accessibility Release Gate:** Verification criteria for screen readers, live regions, and 200% scale.
8. **10,000-Item Performance Gate:** Calibrated execution budget and benchmarking harness.
9. **WYSIWYG Inspector Migration Blueprint:** Detailed migration plan converting `gui_wysiwyg_editor` to `PropertyGrid`.

---

## 3. Capability Group P9: Extensibility and Appearance

```
 +------------------------------------------------------------------------------------+
 | Property Label               | Adornment | Value & Editor                          |
 +------------------------------------------------------------------------------------+
 | Diffuse Color                | [Swatch]  | #3A86FF            (Color Swatch)       |
 | Texture File                 | [Folder]  | /assets/diffuse.png(IconRole Adornment) |
 | Opacity (min: 0, max: 100)   |           | 85%                (Units attribute)    |
 | Password Key                 |           | ********           (Obscured attribute) |
 | Custom Bezier Curve          | [Curve]   | Edit Curve...      (Custom Editor Seam) |
 +------------------------------------------------------------------------------------+
```

### 3.1 Per-Property Attributes
A property often needs formatting and behavioral constraints beyond its base type. `PropertyModel` nodes carry an optional attribute map:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropertyAttribute {
    /// Numeric minimum bound.
    Min(f64),
    /// Numeric maximum bound.
    Max(f64),
    /// Step increment for spinners/sliders.
    Step(f64),
    /// Decimal precision for floating-point formatting.
    Precision(usize),
    /// Placeholder text displayed when string values are empty.
    Placeholder(String),
    /// Unit label rendered suffixing the value (e.g. "px", "ms", "%", "deg").
    Units(String),
    /// Whether text should be obscured (password entry).
    Obscured(bool),
    /// File extension filters for path pickers (e.g. "*.png;*.jpg").
    FileFilters(Vec<String>),
    /// Custom application attribute payload.
    Custom { key: String, value: String },
}
```

Attributes are applied via `Ui::set_property_attribute(grid_id, prop_id, attr)` or during declarative node construction. Native editors (PG-003) query these attributes at activation time (e.g. `GtkSpinButton` binds `Min`/`Max`/`Step` to its `GtkAdjustment`; Win32 `EDIT` applies `ES_PASSWORD` if `Obscured(true)`).

### 3.2 Value Adornments (Images and Color Swatches)
Cells can display visual previews beside their values:
```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ValueAdornment {
    /// No adornment.
    None,
    /// Solid color swatch box (14x14 px with 1px border).
    ColorSwatch(Color),
    /// System stock icon from the art provider (B-232).
    StockIcon(IconRole),
    /// Custom 16x16 RGBA image buffer.
    CustomImage { width: u32, height: u32, rgba: Vec<u8> },
}
```
- Swatches and icons are rendered in Column 1 preceding the text or inline editor.
- The adornment remains visible in both idle display mode and active editing mode.
- Clicking a `ColorSwatch` adornment acts as a quick shortcut to launch the `ColorDialog`.

### 3.3 Custom Value Codecs & Custom Editor Registration Seam
To support domain types without polluting the core library with app-specific enums:

```rust
/// Trait for converting custom application types to/from portable PropertyValues.
pub trait PropertyValueCodec<T>: Send + Sync {
    fn encode(&self, value: &T) -> PropertyValue;
    fn decode(&self, prop_val: &PropertyValue) -> Result<T, String>;
    fn format(&self, value: &T) -> String;
}

/// Custom editor factory seam for application-registered editor widgets.
pub trait CustomPropertyEditorFactory<B: Backend>: Send + Sync {
    /// Creates and attaches a custom inline editor control inside the row container.
    fn create_editor(
        &self,
        ui: &mut Ui<B>,
        parent_container: WidgetId,
        property_id: PropertyId,
        current_value: &PropertyValue,
    ) -> Result<WidgetId, GuiError>;

    /// Extracts the edited PropertyValue from the custom widget.
    fn extract_value(&self, ui: &Ui<B>, editor_widget: WidgetId) -> Result<PropertyValue, GuiError>;
}
```
Applications register a custom editor factory via `Ui::register_custom_editor(grid_id, custom_type_name, factory)`. If a custom editor is invoked on a backend where custom hosting is unavailable, it gracefully degrades to a standard `Text` editor using the codec's string representation.

### 3.4 Theme Token Integration
PropertyGrid inherits colors directly from the active `Theme` (`src/theme.rs`):

| PropertyGrid Element | Theme Token Mapping | Dark Mode Behavior |
|---|---|---|
| Control background | `ThemeColors::surface` | Dark grey/slate (`#1E1E1E`) |
| Category Header banner | `ThemeColors::surface` + 5% contrast tint | Slightly elevated grey with subtle divider |
| Category Header text | `ThemeColors::text` (bold / semibold) | High contrast white (`#FFFFFF`) |
| Property Label text | `ThemeColors::text` | Off-white (`#E0E0E0`) |
| Alternating row background | Optional 2% tint of `ThemeColors::surface` | Subtle row zebra striping |
| Splitter bar | `ThemeColors::border` | 1px border line (`#333333`) |
| Focused row highlight | `ThemeColors::accent` with 20% alpha | Translucent blue/brand focus rectangle |
| Active Editor border | `ThemeColors::accent` (solid 1px) | Vibrant border indicating active edit |
| Validation Error cell | `ThemeColors::error` border + light red fill | Highlighted warning indicating veto |

When the OS or application switches theme mode (`UiEvent::ThemeChanged`), the PropertyGrid refreshes all brushes, CSS classes, and font colors without losing active editor state or selection.

---

## 4. Capability Group P10: Production Quality & GA Gates

### 4.1 State Serialization & Persistence
Users expect tool inspectors to remember their layout across sessions. PropertyGrid provides complete state serialization:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyGridState {
    /// Version tag for forward migration.
    pub version: u32,
    /// Set of expanded category and property node labels/paths.
    pub expanded_paths: BTreeSet<String>,
    /// Persisted column split ratio.
    pub splitter_ratio: f32,
    /// Active sort mode.
    pub sort_mode: PropertySortMode,
    /// Selected property path (if any).
    pub selected_path: Option<String>,
    /// Vertical scroll offset.
    pub scroll_y_px: u32,
}
```
Paths (e.g. `"Window/Geometry/Width"`) are serialized instead of raw numeric `PropertyId`s so that saved states remain valid even if the application initializes properties in a different order.

### 4.2 Diagnostics and Observability
For developer debugging and automated crash reporting (B-169):
```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyGridDiagnostics {
    pub total_properties: usize,
    pub visible_rows: usize,
    pub category_count: usize,
    pub max_depth: usize,
    pub active_editor: Option<(PropertyId, String)>,
    pub modified_count: usize,
    pub validation_errors: Vec<(PropertyId, String)>,
    pub memory_allocated_bytes: usize,
}
```
Accessible via `Ui::property_grid_diagnostics(id)`.

### 4.3 Complete Accessibility (A11Y) Release Gate
The control must satisfy WCAG 2.1 AA and native OS accessibility standards:
1. **Keyboard Navigable:** 100% of all inspector workflows (traversal, expanding, editing, committing, cancelling, browsing files) must be executable via keyboard alone.
2. **Screen Reader Live Regions:**
   - Expanding or collapsing a category announces: `"[Category Name], expanded/collapsed, [N] items"`.
   - Validation errors trigger live announcements: `"Invalid entry: [Validation Error Text]"`.
3. **Screen Reader Role & Value:**
   - Active controls announce label, control role (`Edit`, `Combo box`, `Checkbox`, `Slider`), current value, and keyboard instructions.
4. **Visual Contrast:** High contrast themes must render borders with at least 4.5:1 contrast against backgrounds.
5. **DPI Scaling:** At 200% scaling, all fonts, row heights, swatches, and expander arrows scale cleanly without clipping or pixelation.

### 4.4 10,000-Property Performance Gate
To ensure workstation performance on desktop datasets:
- **Populate Budget:** Populating 10,000 simple properties into a `PropertyModel` must take $\le 1,000\text{ ms}$ on standard reference hardware.
- **Scroll Latency:** Scrolling through virtualized rows must maintain a steady 60 fps (render cycle $\le 16.6\text{ ms}$).
- **Commit Latency:** Committing an active edit on a visible row in a 10,000-item grid must complete with p95 latency $\le 50\text{ ms}$.
- **Memory Footprint:** The resident memory overhead for 10,000 loaded properties must not exceed $15\text{ MiB}$ (excluding user image buffers).

---

## 5. WYSIWYG Inspector Migration Blueprint

The definitive proof of PropertyGrid's viability is migrating the in-repository visual designer `gui_wysiwyg_editor` from its hand-built inspector (`examples/gui_wysiwyg_editor.rs` + `examples/common/wysiwyg_editor/`) to `WidgetKind::PropertyGrid`.

### 5.1 Current Inspector Architecture vs. Target Architecture

```
CURRENT (Hand-built):
  [ gui_wysiwyg_editor.rs ]
       |
       +---> Creates Container "inspector_panel"
       |        |
       |        +---> Label("X") + TextInput("x_input")
       |        +---> Label("Y") + TextInput("y_input")
       |        +---> Label("Width") + TextInput("w_input")
       |        +---> Label("Height") + TextInput("h_input")
       |        +---> Label("Text") + TextInput("text_input")
       |        +---> Label("Direction") + ComboBox("dir_combo")
       |        +---> Label("Color") + TextInput("color_input")
       |
       +---> Dispatches raw UiEvent::TextChanged / SelectionChanged
       +---> Manually parses string inputs, syncs to DesignDocument

TARGET (PropertyGrid):
  [ gui_wysiwyg_editor.rs ]
       |
       +---> Creates WidgetKind::PropertyGrid "inspector_grid"
                |
                +---> Populates PropertyModel from selected DesignNode:
                         [v] Geometry (Category)
                             X      : Int(node.geometry.x) [Numeric Editor]
                             Y      : Int(node.geometry.y) [Numeric Editor]
                             Width  : Int(node.geometry.width) [Numeric Editor]
                             Height : Int(node.geometry.height) [Numeric Editor]
                         [v] Appearance (Category)
                             Text   : Text(node.props.text) [Text Editor]
                             Color  : Color(node.props.color) [Color Editor + Swatch]
                         [v] Layout (Category)
                             Flow   : Enum(node.props.direction) [Choice Editor]
                |
                +---> Listens to PropertyEvent::Changed { id, value }
                +---> Translates cleanly to Command::UpdateNodeProps
```

### 5.2 Migration Phases
1. **Phase 1: Model Translation (`inspector_model.rs`):**
   - Implement `node_to_property_model(node: &DesignNode) -> PropertyModel`.
   - Map each property from `NodeProps` to a typed `PropertyValue` and `PropertyEditor`.
2. **Phase 2: Two-Way Synchronization:**
   - PropertyGrid `PropertyEvent::Changing`: Validate node bounds (e.g. `Width > 0`, `Height > 0`). Veto non-positive dimensions.
   - PropertyGrid `PropertyEvent::Changed`: Execute `Command::SetNodeProps` on the document history, enabling undo/redo.
   - Canvas selection change: Refresh the PropertyGrid with the newly selected node's model in a single `batch()` call.
3. **Phase 3: Teardown of Hand-Built Controls:**
   - Remove ~400 lines of manual per-widget creation, layout, and synchronization code from `gui_wysiwyg_editor.rs`.
   - Verify all 38 `mock_wysiwyg_editor` tests pass with identical or improved fidelity.

---

## 6. Per-Backend GA Release Matrix & Conformance Tests

| Capability Group | Mock Backend | Win32 (Windows) | GTK4 (Linux) | Cocoa (macOS) |
|---|---|---|---|---|
| **P9 Attributes** | Tested in-memory | Win32 control style flags | GTK widget properties | AppKit view settings |
| **P9 Swatches/Images** | Recorded metadata | Owner-draw swatch GDI | Cairo/GtkSnapshot paint | CoreGraphics draw |
| **P9 Theme Tokens** | Verified color map | `WM_CTLCOLOR*` & Brushes | CSS Provider classes | `NSAppearance` tokens |
| **P9 Custom Editors** | Factory test seam | Subclassed Child HWND | GtkWidget child overlay | NSView child overlay |
| **P10 State Serde** | Full JSON round-trip | Verified persistence | Verified persistence | Verified persistence |
| **P10 Diagnostics** | Accurate snapshot | Accurate snapshot | Accurate snapshot | Accurate snapshot |
| **P10 Accessibility** | Accessible hierarchy | UIA Provider audit | AT-SPI tree audit | NSAccessibility audit |
| **P10 Performance** | 10k items < 250ms | 10k items < 1000ms | 10k items < 1000ms | 10k items < 1000ms |
| **P10 WYSIWYG** | Headless walkthrough | Native UI verified | Native UI verified | Native UI verified |

### Conformance Test Suite (PG-P9-001..006, PG-P10-001..008)

The implementation must pass the 14 normative test cases specified in `docs/quality/advanced-controls-test-plan.md` §7:

- **PG-P9-001 (`test_property_attributes_enforced`):** Set `Min(10)` and `Max(50)` on numeric property; attempt to input 5; verify editor clamps or rejects input before commit.
- **PG-P9-002 (`test_color_swatch_adornment_renders`):** Configure `ColorSwatch(#FF5500)`; verify adornment renders alongside value and click opens color dialog.
- **PG-P9-003 (`test_stock_icon_adornment`):** Configure `StockIcon(IconRole::Folder)`; verify folder glyph resolves from theme and displays in cell.
- **PG-P9-004 (`test_custom_codec_roundtrip`):** Register custom codec for `struct Point { x: i32, y: i32 }`; encode, format, edit, decode; verify exact round-trip.
- **PG-P9-005 (`test_custom_editor_factory_registration`):** Register custom editor factory; activate property; verify custom widget is instantiated and commits value.
- **PG-P9-006 (`test_theme_switch_restyles_grid`):** Switch theme from Light to Dark; verify all cell text, background, and borders update without dropping active editor or selection.
- **PG-P10-001 (`test_state_serialization_roundtrip`):** Expand 3 categories, drag splitter to 40%, select property X; serialize to JSON; load into new grid; verify layout identical.
- **PG-P10-002 (`test_diagnostics_snapshot_accuracy`):** Mutate 5 properties, create 1 validation error; verify `PropertyGridDiagnostics` matches exact state counts.
- **PG-P10-003 (`test_screen_reader_category_expansion_announcement`):** Toggle category expansion; verify accessible live event is dispatched with category label and state.
- **PG-P10-004 (`test_screen_reader_validation_error_announced`):** Commit invalid value; verify validation error description is attached to accessible node and announced.
- **PG-P10-005 (`test_high_contrast_contrast_ratio`):** Verify text and borders meet WCAG 4.5:1 contrast against backgrounds in high contrast mode.
- **PG-P10-006 (`test_10000_property_populate_benchmark`):** Benchmark populating 10,000 properties; assert total elapsed time $\le 1,000\text{ ms}$.
- **PG-P10-007 (`test_10000_property_edit_latency_benchmark`):** Benchmark active edit commit on 10,000-item grid; assert p95 latency $\le 50\text{ ms}$.
- **PG-P10-008 (`test_wysiwyg_inspector_migration_parity`):** Run full `mock_wysiwyg_editor` walkthrough using PropertyGrid; assert all 38 test scenarios pass with zero regressions.

---

## 7. Architectural Boundaries & Non-Goals

### In Scope for PG-005
- Per-property attributes and value adornments (swatches, stock icons).
- Custom value codecs and custom editor factory registration seams.
- Theme token integration across light, dark, and high contrast modes.
- State serialization, diagnostics, and accessibility gates.
- 10,000-item benchmark verification.
- Complete migration blueprint and execution plan for `gui_wysiwyg_editor`.

### Non-Goals (Explicit Exclusions)
- **Complex Rich Text / HTML Cell Rendering:** Property values are single-line formatted strings or standard adornments, never arbitrary multi-line HTML documents.
- **Arbitrary Spreadsheet Formula Engines:** PropertyGrid is an object property inspector, not a spreadsheet calculation grid like Excel.
- **Raw Backend Leaks:** Custom editors must communicate through the `Ui` abstraction and `PropertyValue` codecs, never by casting raw OS window pointers.
