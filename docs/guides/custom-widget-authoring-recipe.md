# Custom Composite Widget Authoring Recipe

> Canonical Reference: [Chapter 8 — Layout, State, and Lifecycle](../../book/part-2-building-applications/ch-08-state-lifecycle-layout.md) · [Chapter 14 — Canvas, Surfaces, and Custom Painting](../../book/part-2-building-applications/ch-14-canvas-and-painting.md)  
> Architectural Contract: [Widget Expansion Roadmap](../roadmaps/widget-expansion-roadmap.md) · [DRAW-002 Canvas API RFC](../design/canvas-api-rfc.md)  
> Tracking Item: `B-624`

In modern desktop applications, complex user interface elements rarely exist as monolithic, single-purpose controls. Instead, real-world interfaces demand sophisticated compound components: numeric steppers with increment and decrement buttons, search fields with clear buttons and filter chips, audio rotary dials with value readouts and reset buttons, color pickers combining palettes and sliders, and interactive chart panels with navigation controls.

While traditional GUI frameworks often force developers to subclass platform controls or write unsafe native C/C++ bindings (such as custom Win32 `WNDCLASS` window procedures or GTK `GtkWidget` class declarations), `Native GUI` (`native-gui`) provides a cleaner, safer, and 100% portable architectural pattern: **Custom Composite Widgets**.

By composing native primitives—[`WidgetKind::Container`](../../crates/native-gui-core/src/widgets.rs), [`WidgetKind::Button`](../../crates/native-gui-core/src/widgets.rs), [`WidgetKind::TextInput`](../../crates/native-gui-core/src/widgets.rs), [`WidgetKind::Label`](../../crates/native-gui-core/src/widgets.rs), and [`WidgetKind::Canvas`](../../crates/native-gui-core/src/widgets.rs)—within encapsulated Rust data structures, you achieve:
1. **Zero Unsafe FFI**: 100% safe Rust code with zero platform-specific C glue.
2. **Native Parity**: Native look-and-feel, OS rendering, and high-DPI scaling across Windows (Win32), Linux (GTK4), and macOS (Cocoa).
3. **Headless Testability**: Complete functional and unit verification running headlessly on [`MockBackend`](../../crates/native-gui-mock/src/lib.rs) without a display server or window manager.
4. **Strong Encapsulation**: Private child widget hierarchies exposing only clean, high-level semantic domain events and properties to host applications.

This recipe provides a complete architectural guide and reference implementations for building production-grade composite widgets using both **Container Composition** and **Canvas Composition**.

---

## 1. Architectural Foundation: Component Composition

### The Subclassing Dilemma vs. Composition

Legacy desktop toolkits often rely on inheritance to create custom controls:

```text
OS Window / Control Class
       ▲
       │  (C/C++ Subclassing / Inheritance)
Custom Monolithic Control (Vulnerable to OS ABI breaks, heavy FFI, non-portable)
```

In `native-gui`, native primitive controls map directly to platform handles:
- Windows: Win32 `HWND` (`BUTTON`, `EDIT`, `SysMonthCal32`, `STATIC`)
- Linux: GTK4 `GtkWidget` (`GtkButton`, `GtkEntry`, `GtkCalendar`, `GtkLabel`)
- macOS: AppKit `NSView` (`NSButton`, `NSTextField`, `NSDatePicker`)

Subclassing these controls directly from Rust introduces severe cross-platform liabilities: platform-dependent message loops, inconsistent paint callbacks, layout engine impedance mismatches, and fragile event dispatch.

Instead, `native-gui` adopts the **Component Composition Model**:

```mermaid
flowchart TD
    subgraph Host Application
        App[Host Application Window] -->|1. Mounts| CompRoot[Composite Widget Root Container]
        App -->|2. Dispatches UiEvent| CompHandler["handle_event(&mut ui, &event)"]
        CompHandler -->|3. Emits Domain Event| AppState[Application Domain Logic]
    end

    subgraph Composite Widget Internals (Encapsulated)
        CompRoot --> Child1[Child Primitive 1: Button]
        CompRoot --> Child2[Child Primitive 2: TextInput]
        CompRoot --> Child3[Child Primitive 3: Canvas]
        CompState[Internal State & Invariants] <--> CompHandler
        CompHandler -.->|Intercepts & Consumes| Child1
        CompHandler -.->|Intercepts & Consumes| Child2
        CompHandler -.->|Intercepts & Consumes| Child3
    end
```

### The Five Pillars of a Composite Widget

Every well-architected composite widget in `native-gui` implements five essential structural elements:

1. **State Encapsulation**: Internal state (values, bounds, formats, drag state) and private child [`WidgetId`](../../crates/native-gui-core/src/widgets.rs) handles remain private fields of the component struct.
2. **Hierarchical Mounting**: A dedicated mounting method (e.g. `mount(&mut self, ui: &mut Ui<B>, parent: WidgetId) -> GuiResult<WidgetId>`) constructs the child widgets inside a root [`WidgetKind::Container`](../../crates/native-gui-core/src/widgets.rs) and attaches the root to the parent window or container.
3. **Event Interception & Bubbling**: An event handling method (e.g. `handle_event(&mut self, ui: &mut Ui<B>, event: &UiEvent) -> Option<MyEvent>`) examines incoming [`UiEvent`](../../crates/native-gui-core/src/events.rs) instances. If an event belongs to an internal child, the component consumes it, updates internal state, synchronizes child UI elements, and returns a high-level semantic event. Unrelated events return `None`, allowing them to bubble up to the host application.
4. **Property Setters with Invariant Enforcement**: Public mutator methods (e.g. `set_value`, `set_range`) validate inputs, enforce business logic invariants (clamping, formatting), update internal fields, and synchronize child native controls transactionally.
5. **Headless Mock Verification**: Comprehensive unit test suites running against [`MockBackend`](../../crates/native-gui-mock/src/lib.rs) that simulate user interactions, verify widget tree construction, and assert state invariants without opening a graphical window.

---

## 2. The Two Core Composition Paradigms

Depending on whether your custom control relies on standard native UI primitives or custom 2D geometric rendering, you will choose between two primary paradigms:

| Architectural Trait | Paradigm A: Pure Container Composition | Paradigm B: Canvas Composition |
|---|---|---|
| **Primary Building Blocks** | `Container`, `Button`, `TextInput`, `Label`, `Slider`, `Checkbox` | `Canvas` + Retained `CanvasScene` + native controls (`Button`, `Label`) |
| **Visual Rendering** | Rendered directly by the host OS native theme engine | Retained vector primitives (`Rect`, `Line`, `Text`) rendered by OS compositor |
| **Typical Use Cases** | Numeric steppers, search boxes, breadcrumb bars, pagination bars, labeled inputs | Rotary dials, audio knobs, sparkline charts, color wheels, custom gauges |
| **Layout Responsibility** | Taffy flexbox layout via `ContainerDirection`, gap, and padding | Fixed logical viewport (DIPs) inside a container; internal geometry math |
| **Input Processing** | Native click (`UiEvent::Clicked`), text change (`UiEvent::TextChanged`) | Pointer math (`UiEvent::PointerDown`, `PointerMove`, `PointerUp`) |
| **Native Theming** | Fully automatic via OS style sheets and control styles | Explicit palette resolution using [`Theme`](../../crates/native-gui-core/src/theme.rs) tokens or defaults |

---

## 3. Paradigm A: Pure Container Composition (Control Aggregation)

### Anatomy of Container Composition

Container composition groups existing native widgets inside a [`WidgetKind::Container`](../../crates/native-gui-core/src/widgets.rs). The container orchestrates child layout, spacing, and orientation using `native-gui`'s layout integration.

```text
┌────────────────────────────────────────────────────────┐
│  Composite Container (Horizontal Flow, Gap = 4 DIPs)   │
│                                                        │
│  ┌─────────┐   ┌────────────────────────┐   ┌─────────┐│
│  │   [−]   │   │  Editable Input (42)   │   │   [+]   ││
│  │ Button  │   │       TextInput        │   │ Button  ││
│  └─────────┘   └────────────────────────┘   └─────────┘│
└────────────────────────────────────────────────────────┘
```

### Layout and Flow Management

When mounting child controls into a container, configure the container's layout properties using `Ui` APIs:

```rust
use native_gui::widgets::{ContainerDirection, WidgetId, WidgetKind};
use native_gui::{Backend, GuiResult, Ui};

pub fn build_container_layout<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
) -> GuiResult<WidgetId> {
    // 1. Create the container widget
    let container = ui.create(WidgetKind::Container, None)?;

    // 2. Set flow direction: Horizontal (row) or Vertical (column)
    ui.set_container_direction(container, ContainerDirection::Horizontal)?;

    // 3. Set spacing between adjacent children (in logical DIPs)
    ui.set_container_gap(container, 6)?;

    // 4. Set interior padding around children (in logical DIPs)
    ui.set_container_padding(container, 4)?;

    // 5. Attach the container to its parent
    ui.attach(parent, container)?;

    Ok(container)
}
```

### Managing Child Lifecycles and Private IDs

A critical design requirement of composite controls is that internal child [`WidgetId`](../../crates/native-gui-core/src/widgets.rs)s **must remain private**. Exposing child IDs invites external code to attach unintended children, mutate child properties directly, or bypass component invariants.

```rust
// GOOD: Encapsulated struct owns private child identifiers
pub struct SearchBox {
    root: Option<WidgetId>,
    input: Option<WidgetId>,
    clear_button: Option<WidgetId>,
    query: String,
}

// BAD: Leaking internal widget IDs compromises encapsulation
pub struct BadSearchBox {
    pub root: WidgetId,
    pub input: WidgetId,        // External code can mutate text directly!
    pub clear_button: WidgetId, // External code can hijack click handling!
}
```

---

## 4. Paradigm B: Canvas Composition (Retained Display Lists + Shell)

### Retained Display-List Core

When standard OS controls cannot render the desired visual form (such as circular gauges, waveform monitors, or dials), pair a [`WidgetKind::Canvas`](../../crates/native-gui-core/src/widgets.rs) with an immutable [`CanvasScene`](../../crates/native-gui-core/src/widgets.rs).

`native-gui` enforces an atomic, retained scene model:
- The component constructs a `CanvasScene` populated with [`CanvasPrimitive`](../../crates/native-gui-core/src/widgets.rs) variants:
  - `CanvasPrimitive::Rect { rect, fill, stroke, stroke_width }`
  - `CanvasPrimitive::Line { from, to, color, width }`
  - `CanvasPrimitive::Text { pos, text, color, size }`
  - `CanvasPrimitive::Image { rect, source }`
- The component uploads the scene via `ui.set_canvas_scene(canvas_id, &scene)`.
- The native backend (Direct2D on Windows, Cairo on Linux, Core Graphics on macOS) rasterizes the display list during the OS compositor expose pass. **No application code is ever invoked during paint.**

```text
┌────────────────────────────────────────────────────────┐
│  Composite Container (Vertical Flow)                   │
│                                                        │
│  ┌──────────────────────────────────────────────────┐  │
│  │  Canvas Viewport (100×100 DIPs)                  │  │
│  │                                                  │  │
│  │              ╭───────────╮                       │  │
│  │             │   \         │                      │  │
│  │             │    \ 75%    │  (Retained Scene)    │  │
│  │              ╰───●───────╯                       │  │
│  │                                                  │  │
│  └──────────────────────────────────────────────────┘  │
│  ┌──────────────────────────────────────────────────┐  │
│  │  [ Reset to Default ] Native Button              │  │
│  └──────────────────────────────────────────────────┘  │
└────────────────────────────────────────────────────────┘
```

### Coordinate Systems and Device-Independent Pixels

All coordinates in `CanvasScene` and pointer events are expressed in **Device-Independent Pixels (DIPs)** at 96 DPI:

$$\text{Physical Pixels} = \operatorname{round}(\text{Logical DIPs} \times \text{DPI Scale})$$

The origin `(0.0, 0.0)` is fixed at the **top-left corner** of the canvas across all platforms:
- $+X$ extends to the right.
- $+Y$ extends downward.

> [!NOTE]
> On macOS AppKit, standard `NSView` coordinates place `(0, 0)` at the bottom-left. `native-gui`'s Cocoa backend overrides `isFlipped -> YES` on its custom `NativeGuiCanvasView`, ensuring uniform top-left coordinates across Windows, Linux, and macOS without manual flipping math.

### Pointer Hit-Testing and Gesture Geometry

Interactive canvas widgets track pointer events to calculate user intent:
1. `UiEvent::PointerDown { widget_id, x, y, button }`: Initiate drag gesture; record initial coordinates; activate pointer capture state.
2. `UiEvent::PointerMove { widget_id, x, y }`: If dragging, transform `(x, y)` relative to the component center; calculate polar coordinates (radius, angle); update normalized value.
3. `UiEvent::PointerUp { widget_id, x, y, button }`: Release drag state; finalize transaction.

```rust
// Angle calculation for a circular dial centered at (cx, cy)
let dx = x - center_x;
let dy = y - center_y;

// dy is positive downward; raw_angle in radians (-PI..=PI)
let raw_angle = dy.atan2(dx);

// Normalize to [0.0, 2*PI)
let angle = if raw_angle < 0.0 {
    raw_angle + 2.0 * std::f32::consts::PI
} else {
    raw_angle
};
```

---

## 5. State Encapsulation and Invariant Enforcement

Composite widgets must guarantee internal consistency across user input, programmatic mutation, and external layout updates.

### Invariant Rules

1. **Range Invariants**: Values must strictly satisfy $\text{min} \le \text{value} \le \text{max}$. Constructor and setter methods must reject or clamp invalid inputs before mutating state.
2. **Step Positivity**: Incremental step values must be strictly positive ($\text{step} > 0$).
3. **Finite Floating-Point Coordinates**: For canvas components, all dimensions, radiuses, and normalized values must be verified using `f32::is_finite()`.
4. **Single Source of Truth**: The Rust struct holds the authoritative domain value. Child native widgets (`TextInput`, `Canvas`) reflect this value; they never own separate or conflicting copies.

### Preventing Re-Entrancy and Infinite Event Cascades

A common hazard in GUI development occurs when a programmatic property setter triggers an event, which triggers another setter, resulting in an infinite recursion loop:

```text
Programmatic set_value()  ──>  ui.set_text()  ──>  UiEvent::TextChanged  ──>  set_value()  (Stack Overflow!)
```

To eliminate infinite cascades, follow these two defensive practices:
- **Quiet Programmatic Updates**: `native-gui`'s `ui.set_*` methods do not generate synthetic `UiEvent`s; events are only emitted by direct user OS interaction.
- **Value Guarding**: In `handle_event`, check if the parsed or calculated value differs from the existing model value before applying mutations or emitting domain events:

```rust
// Only apply mutation and emit event if the value genuinely changed
if new_clamped_value != self.value {
    self.set_value(ui, new_clamped_value)?;
    Some(MyEvent::ValueChanged(self.value))
} else {
    None
}
```

---

## 6. Event Bubbling, Filtering, and Semantic Dispatch

### The Event Routing Dilemma

In `native-gui`, the application event loop receives flat [`UiEvent`](../../crates/native-gui-core/src/events.rs) instances:

```rust
while let Some(event) = ui.poll_event() {
    match event {
        UiEvent::Clicked { widget_id } => { /* Which button was this? */ }
        UiEvent::TextChanged { widget_id, text } => { /* Which field? */ }
        _ => {}
    }
}
```

If composite widgets exposed their internal child IDs, host applications would be cluttered with low-level matching logic (`if widget_id == stepper.btn_increment`).

### The Interceptor Pattern

Instead, composite widgets implement an event handling method that intercepts child events, translates them into semantic domain events, and leaves unrelated events untouched:

```rust
impl MyCompositeWidget {
    pub fn handle_event<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: &UiEvent,
    ) -> Option<MySemanticEvent> {
        // 1. Guard: Ensure component is mounted
        let child_id = self.some_child_id?;

        // 2. Match: Is this event directed at one of our private children?
        match event {
            UiEvent::Clicked { widget_id } if *widget_id == child_id => {
                // Consume event, update state, and emit domain event
                self.perform_internal_action(ui);
                Some(MySemanticEvent::ActionTriggered)
            }
            // Event does not belong to us; allow it to bubble up
            _ => None,
        }
    }
}
```

### Consumption vs. Bubbling Contract

- **Return `Some(SemanticEvent)`**: The incoming `UiEvent` targeted an internal child widget of this composite control. The component has consumed the event and converted it into a meaningful domain notification. The host application should handle the domain notification and avoid forwarding the raw event further.
- **Return `None`**: The incoming `UiEvent` was either not targeted at this control's children, or was an internal intermediate event that produced no state change. The host application can inspect the event or pass it to other widgets.

---

## 7. Comprehensive Tutorial 1: Building a `NumericStepper` (Container Composition)

We will now build a production-grade `NumericStepper` composite widget. It consists of:
- A horizontal container with a decrement (`−`) button, a center editable text input, and an increment (`+`) button.
- Bounds clamping (`min..=max`) and configurable `step` increments.
- Two-way interaction: button clicking, direct numeric text editing, and keyboard Up/Down arrow key stepping.
- High-level semantic event: `StepperEvent::ValueChanged(i32)`.

### 1. Struct and Event Definitions

```rust
use native_gui::error::{GuiError, GuiResult};
use native_gui::events::UiEvent;
use native_gui::ui::{Backend, Ui};
use native_gui::widgets::{ContainerDirection, WidgetId, WidgetKind};

/// High-level domain events emitted by the `NumericStepper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepperEvent {
    /// Emitted when the stepper's numeric value changes via user interaction.
    ValueChanged(i32),
}

/// A reusable composite numeric stepper control.
pub struct NumericStepper {
    // Encapsulated state and invariants
    value: i32,
    min: i32,
    max: i32,
    step: i32,

    // Encapsulated private child widget IDs
    root: Option<WidgetId>,
    btn_decrement: Option<WidgetId>,
    input_text: Option<WidgetId>,
    btn_increment: Option<WidgetId>,
}
```

### 2. Constructor and Builder

```rust
impl NumericStepper {
    /// Creates a new unmounted `NumericStepper` with strict invariant validation.
    pub fn new(initial: i32, min: i32, max: i32, step: i32) -> Result<Self, String> {
        if min > max {
            return Err(format!("Minimum bound ({min}) cannot exceed maximum bound ({max})"));
        }
        if step <= 0 {
            return Err(format!("Step increment ({step}) must be strictly positive"));
        }

        let clamped = initial.clamp(min, max);
        Ok(Self {
            value: clamped,
            min,
            max,
            step,
            root: None,
            btn_decrement: None,
            input_text: None,
            btn_increment: None,
        })
    }

    /// Returns the current value.
    pub fn value(&self) -> i32 {
        self.value
    }

    /// Returns the minimum allowed value.
    pub fn min(&self) -> i32 {
        self.min
    }

    /// Returns the maximum allowed value.
    pub fn max(&self) -> i32 {
        self.max
    }

    /// Returns the root container's `WidgetId`, if mounted.
    pub fn root_id(&self) -> Option<WidgetId> {
        self.root
    }
}
```

### 3. Mounting into the UI Tree

```rust
impl NumericStepper {
    /// Mounts the composite widget into the UI hierarchy under `parent`.
    pub fn mount<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        parent: WidgetId,
    ) -> GuiResult<WidgetId> {
        // 1. Create root container and configure horizontal layout
        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Horizontal)?;
        ui.set_container_gap(root, 4)?;
        ui.set_container_padding(root, 2)?;

        // 2. Create child native controls
        let btn_dec = ui.create(WidgetKind::Button, Some("−"))?;
        let input = ui.create(WidgetKind::TextInput, Some(&self.value.to_string()))?;
        let btn_inc = ui.create(WidgetKind::Button, Some("+"))?;

        // 3. Attach children to root container
        ui.attach(root, btn_dec)?;
        ui.attach(root, input)?;
        ui.attach(root, btn_inc)?;

        // 4. Attach root container to host parent
        ui.attach(parent, root)?;

        // 5. Store private handles
        self.root = Some(root);
        self.btn_decrement = Some(btn_dec);
        self.input_text = Some(input);
        self.btn_increment = Some(btn_inc);

        Ok(root)
    }
}
```

### 4. Property Mutators

```rust
impl NumericStepper {
    /// Programmatically sets the value, clamps to bounds, and updates the text input.
    pub fn set_value<B: Backend>(&mut self, ui: &mut Ui<B>, new_val: i32) -> GuiResult<()> {
        let clamped = new_val.clamp(self.min, self.max);
        self.value = clamped;

        // Synchronize child text control if mounted
        if let Some(input_id) = self.input_text {
            ui.set_text(input_id, &self.value.to_string())?;
        }
        Ok(())
    }

    /// Updates the allowable numeric bounds and re-clamps the current value.
    pub fn set_bounds<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        min: i32,
        max: i32,
    ) -> GuiResult<()> {
        if min > max {
            return Err(GuiError::Backend(format!(
                "Invalid stepper bounds: min ({min}) > max ({max})"
            )));
        }
        self.min = min;
        self.max = max;
        self.set_value(ui, self.value)
    }
}
```

### 5. Event Interception and Semantic Translation

```rust
impl NumericStepper {
    /// Handles incoming UI events, updates internal state, and emits domain events.
    pub fn handle_event<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: &UiEvent,
    ) -> Option<StepperEvent> {
        let btn_dec = self.btn_decrement?;
        let btn_inc = self.btn_increment?;
        let input = self.input_text?;

        match event {
            // Decrement button clicked
            UiEvent::Clicked { widget_id } if *widget_id == btn_dec => {
                let next = self.value.saturating_sub(self.step).clamp(self.min, self.max);
                if next != self.value {
                    let _ = self.set_value(ui, next);
                    Some(StepperEvent::ValueChanged(self.value))
                } else {
                    None
                }
            }

            // Increment button clicked
            UiEvent::Clicked { widget_id } if *widget_id == btn_inc => {
                let next = self.value.saturating_add(self.step).clamp(self.min, self.max);
                if next != self.value {
                    let _ = self.set_value(ui, next);
                    Some(StepperEvent::ValueChanged(self.value))
                } else {
                    None
                }
            }

            // Direct text editing in the input field
            UiEvent::TextChanged { widget_id, text } if *widget_id == input => {
                if let Ok(parsed) = text.trim().parse::<i32>() {
                    let clamped = parsed.clamp(self.min, self.max);
                    if clamped != self.value {
                        self.value = clamped;
                        Some(StepperEvent::ValueChanged(self.value))
                    } else {
                        None
                    }
                } else {
                    // Invalid string (e.g. letters or empty); retain existing value
                    None
                }
            }

            // Keyboard navigation when input field holds focus
            UiEvent::KeyDown { widget_id, key, .. } if *widget_id == input => {
                match key.as_str() {
                    "ArrowUp" | "Up" => {
                        let next = self.value.saturating_add(self.step).clamp(self.min, self.max);
                        if next != self.value {
                            let _ = self.set_value(ui, next);
                            Some(StepperEvent::ValueChanged(self.value))
                        } else {
                            None
                        }
                    }
                    "ArrowDown" | "Down" => {
                        let next = self.value.saturating_sub(self.step).clamp(self.min, self.max);
                        if next != self.value {
                            let _ = self.set_value(ui, next);
                            Some(StepperEvent::ValueChanged(self.value))
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }

            // Unrelated event; allow bubbling
            _ => None,
        }
    }
}
```

---

## 8. Comprehensive Tutorial 2: Building an Interactive `RotaryKnob` (Canvas Composition)

We will now build an audio-style `RotaryKnob` composite widget. It consists of:
- A custom 2D vector [`WidgetKind::Canvas`](../../crates/native-gui-core/src/widgets.rs) rendering a circular dial body, needle angle indicator, center pivot, and percentage readout text.
- Interactive mouse dragging to scrub the dial value.
- An integrated native [`WidgetKind::Button`](../../crates/native-gui-core/src/widgets.rs) beneath the canvas to reset the value to its configured default.
- High-level semantic events: `RotaryKnobEvent::ValueChanged(f32)` and `RotaryKnobEvent::Reset`.

### 1. Geometry and Rendering Calculations

```rust
use std::f32::consts::PI;
use native_gui::error::GuiResult;
use native_gui::events::UiEvent;
use native_gui::ui::{Backend, Ui};
use native_gui::widgets::{
    CanvasPrimitive, CanvasRect, CanvasScene, Color, ContainerDirection, WidgetId, WidgetKind,
};

/// High-level domain events emitted by `RotaryKnob`.
#[derive(Debug, Clone, PartialEq)]
pub enum RotaryKnobEvent {
    /// Normalized value changed in range [0.0, 1.0].
    ValueChanged(f32),
    /// Value was reset to default.
    Reset,
}

/// A composite rotary dial control combining a Canvas and a native Reset button.
pub struct RotaryKnob {
    // Domain model
    value: f32, // Normalized 0.0 ..= 1.0
    default_value: f32,
    diameter: f32,
    is_dragging: bool,

    // Private child IDs
    root: Option<WidgetId>,
    canvas: Option<WidgetId>,
    reset_button: Option<WidgetId>,
}
```

### 2. Retained Scene Generation

```rust
impl RotaryKnob {
    /// Constructs an unmounted rotary knob.
    pub fn new(initial: f32, default_value: f32, diameter: f32) -> Self {
        Self {
            value: initial.clamp(0.0, 1.0),
            default_value: default_value.clamp(0.0, 1.0),
            diameter: diameter.max(40.0),
            is_dragging: false,
            root: None,
            canvas: None,
            reset_button: None,
        }
    }

    /// Renders the complete vector display list for the current knob state.
    pub fn render_scene(&self) -> CanvasScene {
        let size = self.diameter;
        let mut scene = CanvasScene::new(size, size);
        let center_x = (size / 2.0) as i32;
        let center_y = (size / 2.0) as i32;
        let radius = (size / 2.0) - 4.0;

        // 1. Outer dial body
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 2,
                y: 2,
                width: (size - 4.0) as i32,
                height: (size - 4.0) as i32,
            },
            fill: Some(Color::rgb(45, 52, 64)),
            stroke: Some(Color::rgb(30, 36, 46)),
            stroke_width: 2,
        });

        // 2. Rotary needle indicator
        // Arc spans 270 degrees (3*PI/2) from 135 deg to 405 deg (45 deg)
        let min_angle = 135.0_f32.to_radians();
        let sweep = 270.0_f32.to_radians();
        let angle = min_angle + self.value * sweep;

        let needle_length = radius - 8.0;
        let needle_tip_x = center_x + (needle_length * angle.cos()) as i32;
        let needle_tip_y = center_y + (needle_length * angle.sin()) as i32;

        scene.primitives.push(CanvasPrimitive::Line {
            from: (center_x, center_y),
            to: (needle_tip_x, needle_tip_y),
            color: Color::rgb(76, 175, 80), // Accent green needle
            width: 3,
        });

        // 3. Center pivot dot
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: center_x - 4,
                y: center_y - 4,
                width: 8,
                height: 8,
            },
            fill: Some(Color::rgb(220, 220, 220)),
            stroke: None,
            stroke_width: 0,
        });

        // 4. Center numeric readout
        let pct = (self.value * 100.0).round() as i32;
        scene.primitives.push(CanvasPrimitive::Text {
            pos: (center_x - 12, center_y + (radius * 0.5) as i32),
            text: format!("{pct}%"),
            color: Color::rgb(200, 210, 225),
            size: 10,
        });

        scene
    }
}
```

### 3. Mounting and Property Setters

```rust
impl RotaryKnob {
    /// Mounts the composite rotary knob into the parent container.
    pub fn mount<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        parent: WidgetId,
    ) -> GuiResult<WidgetId> {
        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 6)?;

        let canvas = ui.create(WidgetKind::Canvas, None)?;
        ui.set_size(canvas, self.diameter as i32, self.diameter as i32)?;

        let reset = ui.create(WidgetKind::Button, Some("Reset"))?;

        ui.attach(root, canvas)?;
        ui.attach(root, reset)?;
        ui.attach(parent, root)?;

        self.root = Some(root);
        self.canvas = Some(canvas);
        self.reset_button = Some(reset);

        // Upload initial scene
        let scene = self.render_scene();
        ui.set_canvas_scene(canvas, &scene)?;

        Ok(root)
    }

    /// Returns the current normalized value [0.0, 1.0].
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Sets the normalized value and re-renders the canvas scene.
    pub fn set_value<B: Backend>(&mut self, ui: &mut Ui<B>, val: f32) -> GuiResult<()> {
        self.value = val.clamp(0.0, 1.0);
        if let Some(canvas_id) = self.canvas {
            let scene = self.render_scene();
            ui.set_canvas_scene(canvas_id, &scene)?;
        }
        Ok(())
    }
}
```

### 4. Interactive Drag Math and Event Interception

```rust
impl RotaryKnob {
    /// Intercepts canvas pointer events and reset button clicks.
    pub fn handle_event<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: &UiEvent,
    ) -> Option<RotaryKnobEvent> {
        let canvas = self.canvas?;
        let reset_btn = self.reset_button?;

        match event {
            // Native reset button clicked
            UiEvent::Clicked { widget_id } if *widget_id == reset_btn => {
                let _ = self.set_value(ui, self.default_value);
                Some(RotaryKnobEvent::Reset)
            }

            // Pointer press initiates dragging
            UiEvent::PointerDown { widget_id, x, y, button }
                if *widget_id == canvas && *button == 1 =>
            {
                self.is_dragging = true;
                self.update_from_pointer(ui, *x, *y)
            }

            // Pointer movement while dragging updates value
            UiEvent::PointerMove { widget_id, x, y }
                if *widget_id == canvas && self.is_dragging =>
            {
                self.update_from_pointer(ui, *x, *y)
            }

            // Pointer release ends drag gesture
            UiEvent::PointerUp { widget_id, button, .. }
                if *widget_id == canvas && *button == 1 =>
            {
                self.is_dragging = false;
                None
            }

            _ => None,
        }
    }

    fn update_from_pointer<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        x: f32,
        y: f32,
    ) -> Option<RotaryKnobEvent> {
        let center = self.diameter / 2.0;
        let dx = x - center;
        let dy = y - center;

        // Angle in radians (-PI..=PI)
        let raw_angle = dy.atan2(dx);
        let angle = if raw_angle < 0.0 {
            raw_angle + 2.0 * PI
        } else {
            raw_angle
        };

        // Dial covers 135 deg to 405 deg (45 deg modulo 360)
        let min_rad = 135.0_f32.to_radians();
        let sweep_rad = 270.0_f32.to_radians();

        let adjusted = if angle >= min_rad {
            angle - min_rad
        } else if angle <= 45.0_f32.to_radians() {
            angle + (2.0 * PI - min_rad)
        } else {
            // Dead zone at the bottom: snap to nearest boundary
            if (angle - 45.0_f32.to_radians()).abs() < (min_rad - angle).abs() {
                sweep_rad
            } else {
                0.0
            }
        };

        let normalized = (adjusted / sweep_rad).clamp(0.0, 1.0);
        if (normalized - self.value).abs() > 0.005 {
            let _ = self.set_value(ui, normalized);
            Some(RotaryKnobEvent::ValueChanged(self.value))
        } else {
            None
        }
    }
}
```

---

## 9. Headless Test Mock Verification

A core design strength of `native-gui` is that any composite widget can be fully verified headlessly using [`MockBackend`](../../crates/native-gui-mock/src/lib.rs). You do not need an X11/Wayland display server on Linux, a desktop session on Windows, or an active Cocoa window server on macOS.

### Testing the `NumericStepper` on MockBackend

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::events::UiEvent;
    use native_gui::widgets::{WidgetId, WidgetKind};
    use native_gui::Ui;

    #[test]
    fn test_numeric_stepper_construction_and_mounting() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Test")).unwrap();
        let mut stepper = NumericStepper::new(10, 0, 100, 5).unwrap();

        let root = stepper.mount(&mut ui, window).unwrap();

        // 1. Verify widget hierarchy on MockBackend
        assert_eq!(stepper.root_id(), Some(root));
        assert_eq!(ui.widget_count(), 5); // Window, Container, DecButton, TextInput, IncButton

        let root_spec = ui.widget(root).expect("root container spec");
        assert_eq!(root_spec.parent, Some(window));
        assert_eq!(root_spec.kind, WidgetKind::Container);
    }

    #[test]
    fn test_numeric_stepper_interaction_flow() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Test")).unwrap();
        let mut stepper = NumericStepper::new(10, 0, 100, 5).unwrap();
        stepper.mount(&mut ui, window).unwrap();

        let inc_btn = stepper.btn_increment.unwrap();
        let dec_btn = stepper.btn_decrement.unwrap();
        let input = stepper.input_text.unwrap();

        // 2. Simulate clicking the increment button
        let event = UiEvent::Clicked { widget_id: inc_btn };
        let result = stepper.handle_event(&mut ui, &event);
        assert_eq!(result, Some(StepperEvent::ValueChanged(15)));
        assert_eq!(stepper.value(), 15);
        assert_eq!(ui.widget(input).unwrap().text.as_deref(), Some("15"));

        // 3. Simulate clicking the decrement button
        let event = UiEvent::Clicked { widget_id: dec_btn };
        let result = stepper.handle_event(&mut ui, &event);
        assert_eq!(result, Some(StepperEvent::ValueChanged(10)));
        assert_eq!(stepper.value(), 10);
        assert_eq!(ui.widget(input).unwrap().text.as_deref(), Some("10"));

        // 4. Simulate user typing a new number
        let event = UiEvent::TextChanged {
            widget_id: input,
            text: "42".to_string(),
        };
        let result = stepper.handle_event(&mut ui, &event);
        assert_eq!(result, Some(StepperEvent::ValueChanged(42)));
        assert_eq!(stepper.value(), 42);

        // 5. Test bounds clamping via programmatic setter
        stepper.set_value(&mut ui, 999).unwrap();
        assert_eq!(stepper.value(), 100); // Clamped to max
        assert_eq!(ui.widget(input).unwrap().text.as_deref(), Some("100"));

        stepper.set_value(&mut ui, -50).unwrap();
        assert_eq!(stepper.value(), 0); // Clamped to min
        assert_eq!(ui.widget(input).unwrap().text.as_deref(), Some("0"));

        // 6. Verify unrelated event bubbling returns None
        let foreign_event = UiEvent::Clicked {
            widget_id: WidgetId(9999),
        };
        assert_eq!(stepper.handle_event(&mut ui, &foreign_event), None);
    }
}
```

### Testing the `RotaryKnob` on MockBackend

```rust
#[cfg(test)]
mod knob_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::events::UiEvent;
    use native_gui::widgets::{CanvasPrimitive, WidgetKind};
    use native_gui::Ui;

    #[test]
    fn test_rotary_knob_scene_and_reset() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Audio Test")).unwrap();
        let mut knob = RotaryKnob::new(0.5, 0.0, 100.0);
        knob.mount(&mut ui, window).unwrap();

        let canvas_id = knob.canvas.unwrap();
        let reset_btn = knob.reset_button.unwrap();

        // 1. Verify canvas scene primitives stored in Mock spec
        let canvas_spec = ui.widget(canvas_id).expect("canvas spec");
        let scene = canvas_spec.canvas_scene.as_ref().expect("scene");
        assert_eq!(scene.primitives.len(), 4); // Dial rect, needle line, pivot rect, readout text

        // 2. Simulate clicking the native Reset button
        let click = UiEvent::Clicked { widget_id: reset_btn };
        let outcome = knob.handle_event(&mut ui, &click);
        assert_eq!(outcome, Some(RotaryKnobEvent::Reset));
        assert_eq!(knob.value(), 0.0);

        // 3. Verify scene updated with 0% text readout
        let updated_spec = ui.widget(canvas_id).unwrap();
        let updated_scene = updated_spec.canvas_scene.as_ref().unwrap();
        let text_primitive = &updated_scene.primitives[3];
        match text_primitive {
            CanvasPrimitive::Text { text, .. } => assert_eq!(text, "0%"),
            _ => panic!("Expected text primitive at index 3"),
        }

        // 4. Simulate pointer drag interaction
        let down = UiEvent::PointerDown {
            widget_id: canvas_id,
            x: 50.0, // Center X
            y: 0.0,  // Top Y -> maps to 12 o'clock (270 deg -> normalized ~0.5)
            button: 1,
        };
        let drag_outcome = knob.handle_event(&mut ui, &down);
        assert!(drag_outcome.is_some());
        assert!((knob.value() - 0.5).abs() < 0.05);
    }
}
```

---

## 10. Accessibility, Focus, and Theming Integration

To ensure composite widgets meet enterprise desktop standards, integrate `native-gui`'s accessibility, keyboard focus, and theme systems.

### 1. Accessibility Metadata

Use [`Ui::set_accessible_name`](../../crates/native-gui-core/src/ui.rs) and [`Ui::set_accessible_description`](../../crates/native-gui-core/src/ui.rs) to provide screen readers with context for the composite control and its interactive children:

```rust
ui.set_accessible_name(input, "Numeric input value")?;
ui.set_accessible_description(input, "Enter a number between 0 and 100")?;

ui.set_accessible_name(btn_dec, "Decrease value")?;
ui.set_accessible_name(btn_inc, "Increase value")?;
```

### 2. Focus and Tab Navigation

Composite controls must participate cleanly in keyboard tab navigation:
- Inputs and buttons are focusable by default.
- Root containers and labels are non-focusable.
- To programmatically direct focus to a composite control's primary input:

```rust
pub fn focus<B: Backend>(&self, ui: &mut Ui<B>) -> GuiResult<()> {
    if let Some(input_id) = self.input_text {
        ui.focus(input_id)?;
    }
    Ok(())
}
```

### 3. Theme Adaptation

When an application switches between light and dark modes ([`UiEvent::ThemeChanged`](../../crates/native-gui-core/src/events.rs)), canvas-based composite widgets should refresh their scenes using theme-appropriate colors:

```rust
use native_gui::theme::ThemeMode;

pub fn theme_adjusted_colors(mode: ThemeMode) -> (Color, Color) {
    match mode {
        ThemeMode::Light => (Color::rgb(240, 240, 245), Color::rgb(30, 30, 35)),
        ThemeMode::Dark => (Color::rgb(35, 38, 46), Color::rgb(220, 225, 235)),
    }
}
```

---

## 11. Common Anti-Patterns and Pitfalls

### Anti-Pattern 1: Leaking Internal Child Identifiers
* **The Pitfall**: Making child `WidgetId` fields public in the composite struct.
* **The Consequence**: External code directly mutates text or hijacks child clicks, desynchronizing the component's internal state and invariants.
* **The Remedy**: Keep all child IDs private (`Option<WidgetId>`). Expose only the root container ID via `root_id(&self)` if the parent needs attachment information.

### Anti-Pattern 2: Double State Ownership
* **The Pitfall**: Querying the text or slider value from the UI backend (`ui.widget(...)`) as the source of truth instead of maintaining a typed field in Rust.
* **The Consequence**: String parsing errors, latency, and race conditions during high-frequency user interactions.
* **The Remedy**: Store typed domain fields (`value: i32`, `value: f32`) inside the struct. Push updates down to child native widgets via property setters.

### Anti-Pattern 3: Swallowing Foreign Events
* **The Pitfall**: Returning `Some(...)` or panicking when receiving an unhandled `UiEvent`.
* **The Consequence**: Breaks the application event loop; sibling controls and host menus fail to receive clicks or shortcuts.
* **The Remedy**: Always return `None` in the `_ => None` fallback arm of `handle_event`.

### Anti-Pattern 4: Hardcoding Physical Device Pixels
* **The Pitfall**: Assuming 96 DPI and hardcoding pixel widths on High-DPI / Retina displays.
* **The Consequence**: Controls render illegibly small on 4K monitors or clip on standard screens.
* **The Remedy**: Use Device-Independent Pixels (DIPs) everywhere. Let `native-gui`'s backends and Taffy layout scale primitives automatically according to the active DPI scale factor.

---

## 12. Composite Widget Authoring Checklist

Before releasing or merging a custom composite widget into production, verify each of the following criteria:

- [ ] **Private Child Handles**: All child `WidgetId`s are private `Option<WidgetId>` fields.
- [ ] **Validated Invariants**: Constructors and setters validate constraints (`min <= max`, `step > 0`, finite floats).
- [ ] **Single Root Node**: Mounting returns a single root [`WidgetKind::Container`](../../crates/native-gui-core/src/widgets.rs).
- [ ] **Semantic Event Stream**: Dedicated `enum MyWidgetEvent` decoupling raw inputs from application domain logic.
- [ ] **Clean Event Bubbling**: `handle_event` returns `None` for unhandled or non-state-changing events.
- [ ] **Atomic Scene Uploads**: Canvas components build complete `CanvasScene` display lists and upload via `ui.set_canvas_scene`.
- [ ] **No Immediate Paint Callbacks**: Zero OS paint inversion; retained display lists only.
- [ ] **DIP Unit Discipline**: All geometric coordinates, line widths, and padding use Device-Independent Pixels.
- [ ] **Headless Mock Tests**: Comprehensive test suite utilizing [`MockBackend`](../../crates/native-gui-mock/src/lib.rs) covering mounting, event handling, setters, and boundary conditions.
- [ ] **Accessibility and Focus**: Accessible names, descriptions, and keyboard navigation verified.
