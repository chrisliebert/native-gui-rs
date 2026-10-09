# DRAW-011 Contract: Canvas Accessibility Semantics

- **Backlog row:** B-129 (DRAW-011), lane L6 (draw-design-d) of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the lane scope. No API named here exists in `src/` yet unless section 2 says it does.
- **Sources read:**
  - `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (L4 accessibility checks, Phase 4 advanced extensions).
  - `docs/quality/test-plan.md` (Canvas drawing conformance, L4 visual, interaction, and accessibility checks).
  - `crates/native-gui-core/src/access.rs` (CAP-001 desktop accessibility semantics: `AccessibleRole`, `AccessibleAction`, `AccessibilitySpec`, `AccessibilityState`).
  - `docs/roadmaps/widget-expansion-roadmap.md` (Section 10: Desktop accessibility semantics CAP-001).
  - `docs/decisions/draw-009-canvas-damage-scheduling.md` (B-127: Canvas damage, scheduling, and coordinate space).
  - `docs/decisions/draw-010-target-independent-rendering.md` (B-128: Target-independent rendering and export).
  - `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-mock/src/lib.rs`.

---

## 1. Problem Statement & Scope

In native desktop GUI applications, standard native controls (buttons, checkboxes, text fields, lists) provide built-in accessibility through the operating system's platform accessibility APIs (UI Automation on Windows, AT-SPI on Linux, and NSAccessibility on macOS). Assistive technologies—such as screen readers (NVDA, JAWS, Narrator, Orca, VoiceOver), screen magnifiers, and switch access devices—query native widget handles to inspect roles, names, states, and bounding boxes, and invoke actions.

`WidgetKind::Canvas` surfaces present a severe accessibility challenge:
1. **Pixel barrier:** Drawing commands (paths, curves, fills, glyphs) are rendered directly into a raster surface or native paint context. To the operating system, a `Canvas` is merely a single rectangular HWND, `GtkWidget`, or `NSView`.
2. **Loss of semantics:** Without explicit metadata, assistive technologies perceive an interactive canvas (such as a chart, diagram editor, custom slider, node graph, or timeline) as an unlabeled, opaque visual element. Screen readers announce only "pane" or "custom control", with zero information about its contents.
3. **Keyboard and focus isolation:** Drawn elements have no native window handles, preventing standard OS focus traversal and spatial navigation unless the application and library collaborate to maintain a virtual accessibility hierarchy.

### Core Architectural Principles

- **Never infer semantics from paint commands:** Drawing commands are purely visual instructions (`stroke_rect`, `fill_path`, `draw_text`). Attempting to infer semantic hierarchy, roles, or interactive affordances by parsing primitive streams is fragile, incomplete, and computationally wasteful.
- **Strict decorative vs. interactive distinction:**
  - **Decorative canvas:** A purely visual element (e.g. static background gradient, decorative logo, illustration) requires only top-level accessible metadata (`name` and `description` via `WidgetSpec.accessibility`) or an explicit indication that it is decorative and should be skipped by assistive navigation.
  - **Interactive canvas:** A custom surface featuring selectable, actionable, or navigable elements (e.g. data chart with inspectable bars, CAD viewport, diagram editor) requires an explicit, separate `CanvasSemantics` tree populated with stable virtual children.
- **Top-left DIP coordinate alignment:** Semantic bounding boxes (`Rect`) are specified in the exact same logical Device-Independent Pixel (DIP) space as drawing commands in `CanvasScene`. Backends automatically handle scaling to physical pixels and mapping to screen coordinates.
- **Bi-directional event flow:** Assistive technologies must not only read state; they must be able to perform actions (click, toggle, adjust, focus) on virtual semantic nodes, which native-gui bridges into portable `UiEvent`s delivered to the application event loop.

---

## 2. Source Audit — Baseline & Current Code State

| Area | Exists Today | Where | Status / Gap |
|---|---|---|---|
| **Top-Level Widget Accessibility** | `AccessibleRole`, `AccessibilitySpec`, `AccessibilityState` | `crates/native-gui-core/src/access.rs` | CAP-001 shared types exist; `AccessibleRole::Canvas` maps to `"canvas"` |
| **Canvas Widget** | `WidgetKind::Canvas`, `WidgetSpec` | `crates/native-gui-core/src/widgets.rs` | Canvas exists; carries `accessibility: Option<AccessibilitySpec>` |
| **Virtual Child Semantics** | None | - | **GAP**: No virtual child representation, sub-tree model, or node collection |
| **Semantic IDs & Roles** | None for canvas elements | - | **GAP**: No typed `SemanticNodeId` or canvas sub-role vocabulary |
| **Assistive Action Dispatch** | Native control actions only | `crates/native-gui-core/src/access.rs` | **GAP**: No `UiEvent` for assistive technology actions invoked on canvas virtual nodes |
| **Focus & Traversal** | Outer widget focus only | `crates/native-gui-core/src/focus.rs` | **GAP**: Outer canvas can gain focus; no sub-element virtual focus state machine |
| **Platform Bridges** | Win32 UIA, GTK AT-SPI, Cocoa AX stubs | `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` | **GAP**: No `IRawElementProviderFragmentRoot`, `GtkAccessible` virtual child, or `NSAccessibilityElement` bridging for Canvas children |
| **Mock Semantic Fixture** | None | `crates/native-gui-mock/src/lib.rs` | **GAP**: Mock records only outer widget spec; no semantic tree inspection or action injection |

---

## 3. Contract Vocabulary & Domain Model

The Canvas accessibility model introduces the following public types in `src/canvas_semantics.rs` (exported via `crates/native-gui-core/src/lib.rs` and integrated into `crates/native-gui-core/src/ui.rs`):

```rust
use crate::widgets::{Rect, WidgetId};

/// Stable identifier for a virtual semantic node within a Canvas.
///
/// IDs are assigned by the application, must be unique within a given Canvas,
/// and must remain stable across updates to preserve screen-reader cursor position
/// and AT client caching.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SemanticNodeId(pub u64);

impl SemanticNodeId {
    /// Reserved ID representing the canvas root itself.
    pub const ROOT: SemanticNodeId = SemanticNodeId(0);

    pub fn new(id: u64) -> Self {
        SemanticNodeId(id)
    }

    pub fn as_u64(&self) -> u64 {
        self.0
    }
}

/// Accessible role of a virtual element inside a Canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CanvasSemanticRole {
    /// Generic container grouping other semantic nodes.
    Group,
    /// An actionable button.
    Button,
    /// A two-state toggleable item.
    CheckBox,
    /// A mutually exclusive option in a group.
    RadioButton,
    /// A continuous or stepped numeric slider / dial.
    Slider,
    /// Static or read-only text element.
    StaticText,
    /// An interactive hyperlink.
    Link,
    /// An embedded diagram node, shape, or geometric entity.
    DiagramNode,
    /// A data point or bar in a visual chart.
    ChartItem,
    /// An item within a custom drawn list or grid.
    ListItem,
    /// A decorative element that assistive technology should ignore.
    Decorative,
}

impl CanvasSemanticRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Group => "group",
            Self::Button => "button",
            Self::CheckBox => "checkbox",
            Self::RadioButton => "radio_button",
            Self::Slider => "slider",
            Self::StaticText => "static_text",
            Self::Link => "link",
            Self::DiagramNode => "diagram_node",
            Self::ChartItem => "chart_item",
            Self::ListItem => "list_item",
            Self::Decorative => "decorative",
        }
    }
}

/// Actions that assistive technologies can request on a virtual semantic node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CanvasSemanticAction {
    /// Activate the element (e.g. click a button, follow a link).
    Press,
    /// Toggle a checkbox or radio button.
    Toggle,
    /// Increment slider or stepped value.
    Increment,
    /// Decrement slider or stepped value.
    Decrement,
    /// Select the element.
    Select,
    /// Set programmatic focus onto this node.
    SetFocus,
}

impl CanvasSemanticAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::Toggle => "toggle",
            Self::Increment => "increment",
            Self::Decrement => "decrement",
            Self::Select => "select",
            Self::SetFocus => "set_focus",
        }
    }
}

/// Current state and value properties of a semantic node.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CanvasSemanticState {
    pub enabled: bool,
    pub focused: bool,
    pub selected: Option<bool>,
    pub checked: Option<bool>,
    /// Numeric value and range for sliders and gauges: (current, min, max).
    pub numeric_range: Option<(f64, f64, f64)>,
    /// Value description (e.g. "72%", "March 2026").
    pub value_text: Option<String>,
}

/// A single node in the Canvas accessibility tree.
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasSemanticNode {
    pub id: SemanticNodeId,
    pub role: CanvasSemanticRole,
    pub label: String,
    pub description: Option<String>,
    pub bounds: Rect,
    pub state: CanvasSemanticState,
    pub actions: Vec<CanvasSemanticAction>,
    pub children: Vec<SemanticNodeId>,
}

impl CanvasSemanticNode {
    pub fn new(id: SemanticNodeId, role: CanvasSemanticRole, label: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            role,
            label: label.into(),
            description: None,
            bounds,
            state: CanvasSemanticState {
                enabled: true,
                focused: false,
                selected: None,
                checked: None,
                numeric_range: None,
                value_text: None,
            },
            actions: Vec::new(),
            children: Vec::new(),
        }
    }
}

/// Complete semantic tree representing the interactive contents of a Canvas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CanvasSemantics {
    pub nodes: Vec<CanvasSemanticNode>,
    pub focused_node: Option<SemanticNodeId>,
}

impl CanvasSemantics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_node(mut self, node: CanvasSemanticNode) -> Self {
        self.nodes.push(node);
        self
    }

    pub fn find_node(&self, id: SemanticNodeId) -> Option<&CanvasSemanticNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn find_node_mut(&mut self, id: SemanticNodeId) -> Option<&mut CanvasSemanticNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    /// Performs spatial hit-testing in logical DIP coordinates.
    pub fn hit_test(&self, point: crate::widgets::Point) -> Option<SemanticNodeId> {
        // Deepest leaf node with matching bounds takes precedence
        for node in self.nodes.iter().rev() {
            if node.role != CanvasSemanticRole::Decorative && node.bounds.contains(point) {
                return Some(node.id);
            }
        }
        None
    }
}
```

---

## 4. Public `Ui` APIs & Event Flow

### `Ui` Methods

```rust
impl<B: Backend> Ui<B> {
    /// Replaces the virtual accessibility tree of the specified Canvas widget.
    ///
    /// Backends synchronize this hierarchy with the platform accessibility subsystem
    /// and notify assistive clients of structural changes.
    pub fn set_canvas_semantics(&mut self, canvas_id: WidgetId, semantics: CanvasSemantics) -> GuiResult<()>;

    /// Programmatically shifts virtual accessibility focus to a specific semantic node.
    ///
    /// Passes `None` to clear virtual child focus while keeping focus on the Canvas itself.
    pub fn set_canvas_semantic_focus(&mut self, canvas_id: WidgetId, node_id: Option<SemanticNodeId>) -> GuiResult<()>;

    /// Returns a reference to the currently retained semantic tree for the Canvas, if any.
    pub fn canvas_semantics(&self, canvas_id: WidgetId) -> Option<&CanvasSemantics>;
}
```

### Event Additions in `crates/native-gui-core/src/events.rs`

```rust
#[derive(Clone, Debug, PartialEq)]
pub enum UiEvent {
    // ... existing variants ...

    /// Assistive technology requested an action on a virtual Canvas semantic node.
    CanvasSemanticAction {
        canvas_id: WidgetId,
        node_id: SemanticNodeId,
        action: CanvasSemanticAction,
    },

    /// Virtual accessibility focus changed inside a Canvas.
    CanvasSemanticFocusChanged {
        canvas_id: WidgetId,
        node_id: Option<SemanticNodeId>,
    },
}
```

---

## 5. Platform Accessibility Bridge Architecture

```mermaid
flowchart TD
    App[Application State / Diagram / Chart] -->|Ui::set_canvas_semantics| UiCore[Ui Core Manager]
    UiCore -->|Backend::set_canvas_semantics| Backends
    
    subgraph Backends [Platform Accessibility Bridges]
        direction TB
        B_Win[Win32: UIA Fragment Providers\nIRawElementProviderFragmentRoot\nIRawElementProviderFragment]
        B_GTK[GTK4: AT-SPI D-Bus Bridge\nGtkAccessible Virtual Hierarchy]
        B_Mac[macOS: AppKit NSAccessibility\nNSAccessibilityElement Children]
        B_Mock[Mock: Deterministic In-Memory Tree\nAction Injection Fixtures]
    end
    
    B_Win -->|Native AT Queries & Events| AT_Win[Windows Narrator / NVDA / JAWS]
    B_GTK -->|AT-SPI Bus Messages| AT_GTK[Linux Orca Screen Reader]
    B_Mac -->|Accessibility Protocol| AT_Mac[macOS VoiceOver]
```

### 1. Windows (UI Automation Provider Architecture)

On Win32, native controls expose UI Automation (UIA). For `WidgetKind::Canvas`, the window procedure hosts an implementation of `IRawElementProviderFragmentRoot`:

1. **Fragment Root:** The Canvas HWND implements `IRawElementProviderFragmentRoot` and `IRawElementProviderSimple`.
2. **Virtual Child Fragments:** Each `CanvasSemanticNode` is bridged as a lightweight COM object implementing `IRawElementProviderFragment` and relevant pattern interfaces:
   - `IInvokeProvider` for `CanvasSemanticAction::Press`.
   - `IToggleProvider` for `CanvasSemanticAction::Toggle`.
   - `IRangeValueProvider` for `CanvasSemanticRole::Slider`.
   - `ISelectionItemProvider` for selectable items.
3. **Navigation:** `IRawElementProviderFragment::Navigate` resolves `NavigateDirection_Parent`, `NavigateDirection_FirstChild`, `NavigateDirection_LastChild`, `NavigateDirection_NextSibling`, and `NavigateDirection_PreviousSibling` using the `CanvasSemantics` tree structure.
4. **Coordinate Mapping:** `get_BoundingRectangle` converts logical DIP bounds (`node.bounds`) to physical screen coordinates by multiplying by the monitor DPI scale factor (`GetDpiForWindow`) and adding the HWND client origin obtained via `ClientToScreen`.
5. **Spatial Hit-Testing:** `IRawElementProviderFragmentRoot::ElementProviderFromPoint(x, y)` maps screen coordinates back to client DIP coordinates and delegates to `CanvasSemantics::hit_test`.
6. **Property Change Events:** When `set_canvas_semantics` updates an existing node, the bridge fires `UiaRaiseAutomationPropertyChangedEvent` or `UiaRaiseAutomationEvent(..., UIA_StructureChangedEventId)`.

### 2. Linux (GTK4 / AT-SPI Bridge)

In GTK4, accessibility is built around `GtkAccessible`. For custom drawing areas:

1. **Virtual Hierarchy:** GTK4 exposes virtual children via `GtkAccessible` implementations or directly over the AT-SPI D-Bus session bus (`org.a11y.atspi.Accessible`).
2. **Interface Implementation:** Virtual nodes implement `org.a11y.atspi.Component` (bounds, extents, hit-testing) and `org.a11y.atspi.Action` (listing actions: `"press"`, `"toggle"`, etc.).
3. **Coordinate Space:** Extents are translated to window or root coordinates using `gtk_widget_compute_bounds`.
4. **State Reporting:** `AT_SPI_STATE_FOCUSABLE`, `AT_SPI_STATE_FOCUSED`, `AT_SPI_STATE_SELECTED`, and `AT_SPI_STATE_CHECKED` are reported according to `CanvasSemanticState`.

### 3. macOS (Cocoa NSAccessibility Protocol)

On macOS AppKit:

1. **Child Array:** The `NativeGuiCanvasView` (subclass of `NSView`) overrides `accessibilityChildren` to return an `NSArray` of `NSAccessibilityElement` instances corresponding to the top-level nodes of `CanvasSemantics`.
2. **Element Attributes:** Each `NSAccessibilityElement` defines:
   - `accessibilityRole`: mapped from `CanvasSemanticRole` (e.g. `NSAccessibilityButtonRole`, `NSAccessibilitySliderRole`, `NSAccessibilityGroupRole`).
   - `accessibilityLabel`: node `label`.
   - `accessibilityHelp`: node `description`.
   - `accessibilityFrame`: converted from top-left logical DIP coordinates to AppKit's bottom-left screen coordinate system using `NSWindow.convertRectToScreen:`.
3. **Actions:** The element implements `accessibilityPerformPress`, `accessibilityPerformIncrement`, and `accessibilityPerformDecrement`, converting them directly to `UiEvent::CanvasSemanticAction`.

### 4. Headless Mock Backend

The `MockBackend` retains `CanvasSemantics` per `WidgetId`:
- Provides synchronous inspection: `last_canvas_semantics(widget_id)`.
- Supports deterministic simulation: `inject_canvas_semantic_action(widget_id, node_id, action)`.
- Tracks focus transitions: records history of virtual focus assignments.
- Validates structural invariants (e.g. cycles, orphan node IDs, duplicate IDs).

---

## 6. Focus, Navigation & Visible Indicators

Accessibility requires seamless integration between assistive technology navigation and physical keyboard use.

### Two-Tier Focus Model

```mermaid
stateDiagram-v2
    [*] --> WindowUnfocused
    WindowUnfocused --> CanvasFocused: Tab key / click
    
    state CanvasFocused {
        [*] --> CanvasRoot: Default
        CanvasRoot --> NodeA: Arrow Down / Tab (Inner)
        NodeA --> NodeB: Arrow Down / Next
        NodeB --> NodeA: Arrow Up / Prev
        NodeB --> CanvasRoot: Escape / Shift+Tab
    }
    
    CanvasFocused --> NextWidget: Tab key at boundary
```

1. **Outer Focus (Widget Level):**
   - The `WidgetKind::Canvas` participates in standard top-level tab ordering (`crates/native-gui-core/src/focus.rs`).
   - Sighted keyboard users reach the canvas via `Tab` or `Shift+Tab`.
2. **Inner Focus (Semantic Node Level):**
   - Once the canvas has outer focus, internal navigation keys (Arrow keys, `Home`, `End`, or sub-tabbing) navigate among virtual nodes.
   - Screen readers navigate virtual nodes using their virtual cursor commands (e.g. NVDA Browse Mode, VoiceOver Control-Option-Arrows).
   - When a virtual node receives focus, the backend updates `focused_node` and emits `UiEvent::CanvasSemanticFocusChanged`.

### Visual Focus Invariant

> **Strict Accessibility Rule:** A focused interactive element must always display a visible focus indicator. Assistive focus without visual indication fails WCAG 2.4.7 (Focus Visible) and harms keyboard users.

To satisfy this:
- When a `SemanticNode` receives focus (`state.focused == true`), the application's redraw logic must render a distinct visual focus ring (or high-contrast border) around the element.
- The drawing recorder provides a standardized helper in `CanvasRecorder`:
  ```rust
  impl CanvasRecorder {
      /// Draws a standard platform-consistent focus ring around the specified bounds.
      pub fn draw_focus_ring(&mut self, bounds: Rect);
  }
  ```

---

## 7. Hit-Testing & Spatial Synchronization

Assistive technology users on touchscreens or using screen magnifiers frequently explore interfaces by touch or mouse hover (hover-to-read).

1. **Spatial Correspondence:**
   - The `bounds` of every `CanvasSemanticNode` must precisely envelop the visual representation produced by the corresponding `CanvasScene` commands.
   - If an application applies a pan/zoom affine transform to the drawing scene, it **must** update the `bounds` of its `CanvasSemantics` to reflect the transformed positions.
2. **Layering & Hit-Test Precedence:**
   - When two semantic nodes overlap, hit-testing resolves to the leaf-most, topmost node in the semantics list.
   - `CanvasSemanticRole::Decorative` nodes are transparent to hit-testing.
3. **Offscreen & Clipped Elements:**
   - If drawn items are scrolled out of the canvas viewport, their semantic bounds should either be clamped or marked with an offscreen state attribute so screen readers do not instruct users to activate invisible controls.

---

## 8. Update, Invalidation & Lifetime Rules

1. **Atomic Replacement:**
   - Applications submit an entire updated `CanvasSemantics` tree via `Ui::set_canvas_semantics`. Partial node patching is not supported in the portable API.
2. **Diffing & State Retention:**
   - Backends compare the new node list against the previous list using `SemanticNodeId`:
     - **Preserved IDs:** Retain native provider wrappers; update labels, bounds, and states; fire granular property-change events (`UIA_AutomationPropertyChangedEventId`, `NSAccessibilityValueChangedNotification`).
     - **Added IDs:** Construct new native virtual children; fire structure change events.
     - **Removed IDs:** Invalidate native wrappers; fire structure change events.
     - If the currently focused `SemanticNodeId` is removed from the new tree, virtual focus is automatically reset to `None` (the canvas root).
3. **Canvas Teardown:**
   - When a Canvas widget is destroyed (`Ui::remove(canvas_id)`), the backend explicitly tears down all native virtual child providers and calls `UiaDisconnectProvider` on Windows or AT-SPI unregistration on Linux, preventing dangling pointer dereferences from assistive clients.

---

## 9. Verification & L4 Test Plan

In accordance with `docs/quality/test-plan.md` (Level 4: Visual, interaction, and accessibility checks), Canvas accessibility must be verified across four testing layers:

### L1: Shared Model & Unit Verification (`src/canvas_semantics.rs`)
- Invariant tests rejecting duplicate `SemanticNodeId`s within a single tree.
- Validation that bounding boxes have positive finite dimensions.
- Unit testing `CanvasSemantics::hit_test` with nested, overlapping, and disjoint nodes.
- Serde round-trip tests for persistent semantic manifests.

### L2: Mock Contract Suite (`tests/canvas_semantics_flow.rs`)
- Submit `CanvasSemantics` to `MockBackend`; verify `last_canvas_semantics` matches.
- Call `Ui::set_canvas_semantic_focus`; verify `CanvasSemanticFocusChanged` dispatches in FIFO order.
- Inject `inject_canvas_semantic_action(canvas_id, node_id, CanvasSemanticAction::Press)`; assert application event loop receives `UiEvent::CanvasSemanticAction`.
- Verify teardown: removing canvas clears semantic records and resets virtual focus.

### L3: Native Provider Probes (Win32 / GTK / Cocoa)
- **Win32:** Call `WM_GETOBJECT` with `OBJID_CLIENT`; query `IRawElementProviderFragmentRoot`. Walk children via `Navigate(NavigateDirection_FirstChild)`; assert returned child count and properties match `CanvasSemantics`. Verify `ElementProviderFromPoint` returns expected node COM pointer.
- **Cocoa:** Query `accessibilityChildren` on `NativeGuiCanvasView`; verify array length and inspect `accessibilityLabel` of children.
- **GTK:** Inspect AT-SPI component interface over D-Bus test fixture.

### L4: End-to-End Assistive Scenarios

1. **Scenario 1 — Decorative Canvas:**
   - Create a Canvas displaying a background banner.
   - Set `AccessibilitySpec` name = `"Company Logo"`, role = `Image`. Do not supply child semantics.
   - Screen reader reads: "Company Logo, graphic".
2. **Scenario 2 — Accessible Bar Chart:**
   - Render three bars: Q1 ($10k), Q2 ($15k), Q3 ($22k).
   - Supply `CanvasSemantics` with 3 `ChartItem` nodes with corresponding labels and bounds.
   - User navigates with Arrow keys; screen reader announces "Q1: $10,000, bar 1 of 3", etc.
   - Pressing Enter or clicking triggers `CanvasSemanticAction::Press` on the active bar.
3. **Scenario 3 — Interactive Node Editor:**
   - Canvas contains draggable diagram nodes with connection ports.
   - Each node and port has a distinct `SemanticNodeId`.
   - Assistive client can inspect node names, traverse connections, and invoke actions without relying on pixel coordinates.

---

## 10. Capability Gating & Non-Goals

### Capability Identifiers

The following identifiers are queried via `Ui::has_capability`:

- `"canvas_semantics"` — Platform support for hosting a virtual accessibility child tree within a Canvas.
- `"canvas_semantic_actions"` — Platform support for receiving and bridging actions initiated by assistive clients.
- `"canvas_virtual_focus"` — Platform support for synchronizing virtual child focus with system accessibility focus.

If a backend lacks virtual accessibility support (e.g. during early platform bootstrap), calling `set_canvas_semantics` returns `GuiError::UnsupportedCapability("canvas_semantics")` or cleanly degrades to updating top-level canvas accessibility without crashing.

### Explicit Non-Goals

- **No automatic OCR or computer-vision semantics:** The library will never attempt to recognize text or shapes within pixel buffers.
- **No full HTML/DOM canvas accessibility proxy:** We do not maintain an invisible DOM tree; our tree is a lightweight, flat-or-nested list of semantic descriptors.
- **No replacement for native widgets:** Applications should not draw buttons on a Canvas when standard `WidgetKind::Button` controls satisfy the user experience. Canvas accessibility is exclusively for custom visual content that cannot be represented with native controls.
