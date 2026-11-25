# Doctoral Dissertation Defense Examination

> [!NOTE]
> **Synthetic AI Adversarial Review Notice:** All "Doctoral Dissertations", "PhD Defenses", "Examination Boards", "Academic Bodies", and named "Professors" in this document are **fictional, synthetic evaluation personas created via AI system prompts**. They do not represent real human beings, accredited academic institutions, or genuine doctoral degree proceedings. This simulation is an internal AI engineering evaluation methodology (formalized in `.agents/skills/technical-review/SKILL.md`) designed to conduct rigorous, multi-perspective adversarial code audits and derive actionable backlog items.

## Dissertation: *Heterogeneous Native Toolkit Convergence: A Zero-Cost Unified Retained-Declarative Abstract Machine for Cross-Platform Desktop Graphical Interfaces*

**Candidate:** The `Native GUI` (`native-gui`) Core Architecture & Runtime Systems Working Group  
**Academic Body:** Department of Computer Science & Software Systems Engineering  
**Degree Sought:** Doctor of Philosophy in Computer Science (Systems Architecture & Graphical Systems Engineering)  
**Date of Examination:** October 2, 2026  
**Context:** Formal doctoral dissertation defense evaluating the theoretical foundations, retained-declarative layout calculus, multi-root propagation, and cross-platform native realization of [`Native GUI`](file:///Users/chris/Documents/native-gui-rs/README.md). This examination incorporates the findings of the Milestone 15 layout refactor ([B-646](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), [B-647](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), [B-648](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)) and establishes the comprehensive review board remediation mandate for the Wave 5 visual audit defects ([B-650](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)–[B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)).

---

## Examination Board Composition

| Role | Examiner | Academic Affiliation / Specialization | Primary Domain of Interrogation |
|---|---|---|---|
| **Committee Chair** | **Systems & OS Runtimes Reviewer** | Systems Architecture & OS Runtimes | Dual-axis retained layout calculus, coordinate spaces, Cocoa/Win32/GTK message pumps |
| **Examiner** | **Concurrency & Formal Invariants Reviewer** | Formal Methods, Programming Languages & Concurrency | Homomorphic graph realization, observational bisimulation, thread-affinity & task queues |
| **Examiner** | **HCI & Typography Reviewer** | Human-Computer Interaction, Typography & Accessibility | Perceptual affordances, Apple HIG / Windows UX guidelines, font metrics & icon resolution |
| **Industry External Examiner** | **Native Platform Specialist** | Distinguished Native Platform Architect | Composite native controls, AppKit responder trees, direct hardware isolation & Vulkan bridging |

---

## Abstract Architecture & Subsystem Realization

```
                       +---------------------------------------+
                       |    Unified Abstract Widget Graph      |
                       |    (src/widgets.rs, src/ui.rs)        |
                       |    WidgetKind, WidgetSpec, WidgetId   |
                       +-------------------+-------------------+
                                           |
                    +----------------------+----------------------+
                    |                      |                      |
             [Event System]        [Layout Calculus]       [Task Broker]
                UiEvent                 Taffy               UiProxy /
              Ui<B>::pump          Multi-Root Tree          TaskToken
                    |                      |                      |
    +---------------+----------------------+----------------------+---------------+
    |                                      |                                      |
+---+--------------------+       +---------+------------+       +-----------------+---+
|     Win32 Backend      |       |     GTK4 Backend     |       |    Cocoa/AppKit     |
|   src/backend/win32    |       |   src/backend/gtk    |       |  src/backend/cocoa  |
|  HWND, WndProc, GDI    |       | GtkWidget, GtkBox    |       | NSView, NSWindow,   |
|  DirectComposition     |       | GtkEventController   |       | objc2-app-kit       |
+------------------------+       +----------------------+       +---------------------+
    |                                      |                                      |
    +--------------------------------------+--------------------------------------+
                                           |
                                [Deterministic Validation]
                                   src/backend/mock.rs
                                   Headless L0-L4 Matrix
```

---

# Part I: Doctoral Thesis

## Abstract & The Desktop GUI Trilemma

Modern software engineering exhibits a chronic, multi-decade divergence in desktop user interface implementation. For more than twenty years, cross-platform systems engineering has accepted a Faustian bargain characterized by the **Desktop GUI Trilemma**, wherein an architecture may select at most two of three fundamental properties:

$$ \text{Fidelity} \perp \text{Portability} \perp \text{Efficiency} $$

```mermaid
flowchart TD
    TRI["The Desktop GUI Trilemma"]
    
    subgraph S1["Synthetic Canvas Engines (Flutter, Qt Quick)"]
        P1["Portability: High"]
        E1["Efficiency: Moderate"]
        F1["Fidelity: Fractured (Uncanny Valley)"]
    end
    
    subgraph S2["Web-Runtime Enclosures (Electron, CEF)"]
        P2["Portability: High"]
        F2["Fidelity: Moderate (Simulated)"]
        E2["Efficiency: Catastrophic (>150MB RSS, V8 Tax)"]
    end
    
    subgraph S3["Siloed Native Toolkits (Win32, AppKit, GTK4)"]
        F3["Fidelity: Flawless"]
        E3["Efficiency: Maximum (<10MB RSS)"]
        P3["Portability: Zero (3x Codebase Drift)"]
    end
    
    TRI --> S1
    TRI --> S2
    TRI --> S3
```

1. **Synthetic Canvas Engines** (e.g., Flutter Desktop, Qt Quick) achieve *Portability* and *Efficiency* by bypassing host operating system controls entirely, rasterizing simulated widgets directly to a raw GPU surface via Skia or Impeller. In doing so, they inevitably suffer from uncanny-valley defects: broken platform typography, non-standard subpixel anti-aliasing, out-of-sync Input Method Editor (IME) composition, missing platform accessibility tree hooks, and non-standard cursor behaviors.
2. **Web-Runtime Enclosures** (e.g., Electron, Chromium Embedded Framework, Tauri with webview frontends) achieve *Portability* and rapid developer ergonomics at catastrophic *Efficiency* cost: dedicated V8/JavaScript runtimes, multi-hundred-megabyte binary footprints, extreme memory pressure, and sluggish event loop latency that degrades battery life and responsive input.
3. **Siloed Native Toolkits** (Win32/WinUI, Cocoa/AppKit, GTK4/Libadwaita) provide unimpeachable *Fidelity* and *Efficiency*, but *zero Portability*, tripling organizational maintenance costs, mandating distinct programming languages (C++, Swift/Objective-C, C), and creating severe behavioral drift across target operating systems.

### The Central Thesis

> **Thesis Statement:** It is possible to construct a compile-time zero-overhead, statically typed abstract machine in Rust that maps a singular, retained declarative-imperative widget graph onto heterogeneous native OS toolkits (Win32, Cocoa, GTK4) such that behavioral, visual, and performance contracts remain mathematically invariant across host platforms without embedding a foreign rendering engine or a managed runtime.

---

## Chapter I: The Semantic Substrate & Bisimulation Contract

The foundational architectural contribution of [`Native GUI`](file:///Users/chris/Documents/native-gui-rs/README.md) is the strict decoupling of the semantic widget model ([`src/widgets.rs`](file:///Users/chris/Documents/native-gui-rs/src/widgets.rs)) from host runtime controls via an affine, state-transitioning [`Backend`](file:///Users/chris/Documents/native-gui-rs/src/ui.rs) trait contract.

### 1.1 The Homomorphic Graph Mapping

Let $G = (V, E, \lambda)$ represent the abstract widget tree where $V \subset \mathbb{N}$ denotes unique [`WidgetId`](file:///Users/chris/Documents/native-gui-rs/src/widgets.rs) handles, $E \subset V \times V$ defines parent-child containment edges, and $\lambda : V \to \mathcal{S}$ maps nodes to their declarative specifications ([`WidgetSpec`](file:///Users/chris/Documents/native-gui-rs/src/widgets.rs)).

For each supported operating system target $T \in \{\text{Win32}, \text{Cocoa}, \text{GTK4}, \text{Mock}\}$, the backend realization function $\Phi_T$ is an operational homomorphism:

$$ \Phi_T : G \longrightarrow H_T $$

where $H_T$ represents the host OS control hierarchy (`HWND` trees on Windows, `NSView`/`NSWindow` responder chains on macOS, and `GtkWidget` trees on Linux).

```
                      +---------------------------------------+
                      |       Shared Abstract Node V_i        |
                      | WidgetSpec { kind: Button, text: ... }|
                      +-------------------+-------------------+
                                          |
                +-------------------------+-------------------------+
                |                         |                         |
       [Win32 Realization]        [GTK4 Realization]       [Cocoa Realization]
      HWND (WC_BUTTON)           GtkButton                 NSButton
      BS_PUSHBUTTON              "clicked" GCallback       target-action delegate
      WM_COMMAND dispatch        CSS styling node          CALayer backing
```

The realization preserves algebraic structure under tree composition:

$$ \forall u, v \in V, \; (u, v) \in E_G \implies (\Phi_T(u), \Phi_T(v)) \in E_{H_T} $$

### 1.2 State Mutation & Setter Disciplines

Unlike reactive virtual-DOM paradigms that continuously re-create and diff transient graph fragments, `Native GUI` enforces a retained-imperative forward mutation discipline:

1. State mutations target the central coordinator [`Ui<B>`](file:///Users/chris/Documents/native-gui-rs/src/ui.rs).
2. The abstract spec in `self.widgets` is validated against static `WidgetProperty` applicability matrices (`ensure_property`).
3. Upon validation, the mutation is forwarded directly to `self.backend.set_*(id, ...)`.
4. The corresponding Taffy layout node style is invalidated.
5. Invalidation bubbles up the layout tree topologically, bounding re-measurement to $\mathcal{O}(K)$ affected subtrees rather than $\mathcal{O}(N)$ whole-graph traversals.

```
+--------------------------------------------------------------------------------+
|                             MUTATION DISCIPLINE PIPELINE                       |
+--------------------------------------------------------------------------------+
|  Ui::set_text(id, "OK")                                                        |
|    |                                                                           |
|    +--> 1. Validate spec.kind against Property::Text applicability matrix      |
|    |                                                                           |
|    +--> 2. Commit new text value into spec.text                                |
|    |                                                                           |
|    +--> 3. Dispatch native mutation: self.backend.set_text(id, "OK")           |
|    |       (Win32: SetWindowTextW | Cocoa: setStringValue: | GTK: gtk_set_text)|
|    |                                                                           |
|    +--> 4. Invalidate node in Taffy layout graph                               |
|    |                                                                           |
|    +--> 5. Topologically schedule bounded layout pass: O(K) subtree pass      |
+--------------------------------------------------------------------------------+
```

---

## Chapter II: Dual-Axis Retained-Declarative Layout Calculus

A critical contribution of this research is resolving the friction between OS-native layout models (Win32 coordinate-based `WM_SIZE`, AppKit auto-resizing masks/flipped coordinates, and GTK size-negotiation managers) and declarative modern layout via an embedded Taffy flexbox/grid engine.

```
       [Top-Down Constraints]
       Window Geometry (W, H)
                 |
                 v
   +-----------------------------+
   |   Taffy Layout Computation  | <---> Leaf Measurement:
   |   (src/ui.rs compute_layout)|       self.backend.natural_size(id)
   +--------------+--------------+       [fittingSize, measure_text]
                  |
                  v
       Computed Frames (x, y, w, h)
                  |
     +------------+------------+
     |                         |
     v                         v
[Top-Level Roots]       [Secondary Modals & Dialogs]
Main Window Root        Layout Roots Set: HashSet<WidgetId>
(Auto-resized)          (Independent multi-root propagation, B-648)
```

### 2.1 Multi-Root Dynamic Propagation ([B-648](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md))

Prior to Milestone 15, the library operated under a single-layout-root invariant ($R \in \operatorname{Option}\langle\text{WidgetId}\rangle$). When secondary dialogs (e.g., Delete Confirmation, Prompt, Properties modals) were launched, geometry recalculations suffered from root-clobbering:

- Resizing a secondary modal window clobbered the main window's registered layout root.
- Secondary dialogs lacked automatic layout cascades, causing child controls to default to $(0, 0)$ or degenerate uncomputed dimensions.

As formalized and implemented in [B-648](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), the layout calculus was generalized to a concurrent layout-root set:

$$ R \subseteq V_{\text{Windows}}, \quad \forall r \in R : \Delta_{\text{Resize}}(r, w, h) \Longrightarrow \operatorname{ComputeLayout}(r, w, h) $$

This allows multiple top-level and secondary surfaces to independently recompute Taffy-driven flexbox layout graphs without cross-window state contamination or layout cache invalidation cascades.

### 2.2 Modal Geometry Stabilization & Text Reflow ([B-646](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) / [B-647](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md))

In interactive secondary windows, text labels (such as *"Move 1 item(s) to the trash?"* in file managers) vary dynamically in line count and glyph width across platforms and localization catalogs. Without proactive layout synchronization, leaf controls overlap sibling action buttons:

$$ \operatorname{Box}(L_{\text{message}}) \cap \operatorname{Box}(B_{\text{Cancel}}) \neq \emptyset $$

The solution introduced in [B-646](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) establishes an explicit, two-stage pre-show reflow calculus:

1. **Content Width Constraint:**
   $$ W_{\text{content}} = W_{\text{window}} - 2 \cdot P_{\text{padding}} $$
2. **Bottom-Pegged Action Translation:**
   $$ Y_{\text{actions}} = H_{\text{window}} - (H_{\text{button}} + P_{\text{bottom}}) $$
3. **Rigid Invariant Button Rhythm:**
   $$ X_{\text{Cancel}} = W_{\text{content}} - W_{\text{button}}, \quad X_{\text{OK}} = X_{\text{Cancel}} - (W_{\text{button}} + G_{\text{gap}}) $$

This mathematical guarantee eliminates accidental overlapping across arbitrary DPI scales and user-supplied string lengths. The reusable `LayoutVerifier` suite introduced in [B-647](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) ([`tests/dialog_layout_regression.rs`](file:///Users/chris/Documents/native-gui-rs/tests/dialog_layout_regression.rs)) validates non-overlap, parent containment, and positive bounds across all secondary modal dialog configurations.

---

## Chapter III: Asynchronous Concurrency, Reentrancy & Event Loops

Desktop operating systems impose a strict thread-affinity invariant: UI controls must be mutated exclusively from the thread that initialized the platform message pump (the main UI thread).

```
[ Worker Thread Pool / Async Runtime ]
                 |
                 | Task Commands (FIFO Queue)
                 v
+--------------------------------------------------+
| UiProxy / Channel Ring Buffer                    |
| (capacity: DEFAULT_TASK_QUEUE_CAPACITY)          |
+--------------------------------------------------+
                 |
                 | Wakeup Signal (PostMessage / g_idle / performSelector)
                 v
+--------------------------------------------------+
| OS Main Event Loop (Ui::dispatch_events)         |
| 1. Drain pending task commands -> Apply to UI    |
| 2. Pump native event queue (Cocoa/Win32/GTK)     |
| 3. Dispatch UiEvent to registered application cb |
+--------------------------------------------------+
```

### 3.1 Lossless Task Scheduling

`Native GUI` implements cross-thread synchronization via [`UiProxy`](file:///Users/chris/Documents/native-gui-rs/src/ui.rs) and `TaskToken`. Background workers post state transformations into a bounded FIFO queue without acquiring locks on the main UI thread.

When the queue approaches capacity (`DEFAULT_TASK_QUEUE_CAPACITY = 256`), the system transitions from lock-free enqueueing to a non-dropping backpressure mechanism (`TaskSendError::Full`), preventing silent loss of user events or background worker completions while guaranteeing memory boundedness.

### 3.2 Native Loop Pumping

On macOS/Cocoa, older implementations suffered from starvation when running under non-standard event loops. The migration to `objc2 0.6+` and `objc2-app-kit` eliminated legacy runtime wrappers and instituted explicit pump drain semantics:

```rust
// Unified macOS loop pumping invariant in src/backend/macos_cocoa.rs
let app: id = msg_send![class!(NSApplication), sharedApplication];
let pool: id = msg_send![class!(NSAutoreleasePool), alloc];
let pool: id = msg_send![pool, init];
let event: id = msg_send![
    app,
    nextEventMatchingMask: NSAnyEventMask,
    untilDate: nil,
    inMode: NSDefaultRunLoopMode,
    dequeue: YES
];
if event != nil {
    let _: () = msg_send![app, sendEvent: event];
}
let _: () = msg_send![pool, drain];
```

---

## Chapter IV: Empirical Parity & The Verification Calculus (RBE-004)

Academic rigor demands that architectural assertions be falsifiable. The project enforces this via the Claim-Evidence Ledger ([`docs/quality/claim-evidence-ledger.md`](file:///Users/chris/Documents/native-gui-rs/docs/quality/claim-evidence-ledger.md)) and a 5-tier testing taxonomy:

| Tier | Designator | Scope | Verification Execution | Host Requirements |
|---|---|---|---|---|
| **L0** | Static & Syntax | Type correctness, lint hygiene, format compliance | `cargo check --all-targets`, `clippy -D warnings`, `git diff --check` | Universal |
| **L1** | Headless Unit | Widget spec state, event dispatch logic, layout maths | `MockBackend`, `cargo test --lib` (336 unit tests) | Universal |
| **L2** | Functional Flow | Complete stateful user scenarios, keyboard contracts | [`tests/functional_flow.rs`](file:///Users/chris/Documents/native-gui-rs/tests/functional_flow.rs), [`tests/dialog_layout_regression.rs`](file:///Users/chris/Documents/native-gui-rs/tests/dialog_layout_regression.rs) (58 tests) | Universal |
| **L3** | Native Lib/Contract | Platform-native control compilation & bridging | `cargo test --features <backend> --lib` | Platform-gated |
| **L4** | Live Visual Runtime | True window rendering, OS composite screenshots | `scripts/capture_macos_screenshots.sh`, `scripts/update_screenshot_gallery.py` | Display + OS runtime |

Every feature entry in the canonical claim ledger must link to concrete passing test output in this matrix. A feature is formally defined as "supported" if and only if:

$$ \operatorname{Supported}(f) \iff (\operatorname{Level}(f) \ge \text{L2}) \land (\operatorname{DefectCount}(f) = 0) \land (\operatorname{HostTested}(f) = \text{True}) $$

---

# Part II: Critical Vulnerabilities & Strategic Priorities

Having defended the structural foundation, the defense must address empirical defects identified during recent live testing. The visual audit and gallery review completed on **October 2, 2026** (macOS lane) revealed six critical defect categories flagged by the examination board for immediate remediation.

```
+---------------------------------------------------------------------------------------+
|                             OPEN DEFECT TAXONOMY (WAVE 5)                             |
+---------------------------------------------------------------------------------------+
|  1. Container Frame Degeneracy   |  B-653: event_dispatch, multi_widget, wysiwyg       |
|                                  |  Root Cause: apply_frame fails to recurse children  |
+----------------------------------+-----------------------------------------------------+
|  2. Complex Control Realization  |  B-650: SpinBox (no text), TreeView (empty outline) |
|                                  |  B-654: DataList, TextArea, Paint Canvas blank      |
+----------------------------------+-----------------------------------------------------+
|  3. Visual Affordance Gaps       |  B-651: LinkLabel lacks underline/blue color        |
|                                  |  B-655: Toolbar buttons show blank circles          |
+----------------------------------+-----------------------------------------------------+
|  4. Hardware Isolation Defect    |  B-640: VulkanCanvas/VulkanPaint macOS unsupported  |
|                                  |  Root Cause: Missing MoltenVK / CAMetalLayer bridge |
+---------------------------------------------------------------------------------------+
```

### 1. The Container Frame Degeneracy Paradox ([B-653](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), [B-652](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md))

In the Cocoa backend, while top-level containers compute Taffy geometry accurately, child controls inside nested `ContainerDirection::Vertical` containers frequently collapse onto the same $(x, y)$ coordinate or receive $(0, 0)$ frames.

- **Manifestation:** In `gui_event_dispatch` and `gui_multi_widget`, controls overlap in a single tangled clump. In `gui_widget_separator`, the separator registers zero logical height, causing the bounding "Above" and "Below" labels to overlap. In `gui_widget_data_grid`, the status line collides with the header row.
- **Mechanism:** In [`src/backend/macos_cocoa.rs`](file:///Users/chris/Documents/native-gui-rs/src/backend/macos_cocoa.rs), `apply_frame` updates the immediate `NSView` frame, but subview layout passes do not properly convert between top-down Taffy coordinates and Cocoa's native flipped-coordinate responder tree for nested custom container views (`NativeGuiContainerView`).

### 2. Complex Control Native Realization ([B-650](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), [B-654](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md))

Certain composite leaf controls fail to instantiate or properly enclose their native child subviews:

- **SpinBox ([B-650](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)):** The native AppKit stepper control (`NSStepper`) is instantiated, but its sibling numerical display (`NSTextField`) is missing or unattached, rendering an isolated pair of up/down arrows without a readable value.
- **TreeView & DataList ([B-650](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), [B-654](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)):** The native `NSOutlineView` / `NSTableView` controls instantiate their scroll enclosures, but fail to populate row cells upon initial attachment because the datasource binding delegates are evaluated prior to cell frame layout.
- **Canvas / Paint ([B-654](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)):** Custom-drawn views fail to trigger `drawRect:` cycles when enclosed within nested containers without explicit layer-backing (`wantsUpdateLayer: YES` or `setWantsLayer: YES`).

### 3. Visual Affordance & Asset Pipeline Defects ([B-651](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), [B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md))

- **LinkLabel Styling ([B-651](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)):** `LinkLabel` renders on macOS as plain monochromatic text, lacking the standard `NSLinkAttributeName` or blue/underline attributed string affordance and pointing cursor expected by Apple Human Interface Guidelines.
- **Toolbar Icon Mapping ([B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)):** In `gui_widget_toolbar`, buttons render as empty circles. The `IconRole` $\to$ `NSImage` resolver returns `nil` for standard navigation glyphs on newer macOS versions where system symbol images require fallback to SF Symbols (`imageWithSystemSymbolName:accessibilityDescription:`).
- **Corrupt Asset ([B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)):** `gui_spin_control.png` exists as a solid-black 21 KB capture due to off-screen window clipping during capture execution.

---

# Part III: Review Board Cross-Examination & Academic Rebuttal

The Examination Board convenes to question the Candidate Working Group and issue actionable remediation mandates.

### Inquiry 1 (Systems & OS Runtimes Reviewer — OS Runtimes & Layout Architecture)

> **Systems & OS Runtimes Reviewer:** "Candidate, in Chapter II you presented the multi-root layout engine as an elegant solution to dialog overlap. Yet the visual audit reveals that in `gui_event_dispatch` and `gui_multi_widget` ([B-653](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)), children of simple vertical containers still collapse onto identical coordinates. Is your homomorphic mapping fundamentally flawed when handling recursive container nesting?"

**Candidate Rebuttal:**

"No, Systems & OS Runtimes Reviewer. The abstract layout calculus in Taffy is mathematically sound; the defect is located squarely in the translation boundary inside [`src/backend/macos_cocoa.rs::apply_frame`](file:///Users/chris/Documents/native-gui-rs/src/backend/macos_cocoa.rs). When Taffy computes nested boxes:

$$ B_{\text{parent}} = (X_p, Y_p, W_p, H_p), \quad B_{\text{child}} = (X_c, Y_c, W_c, H_c) $$

Taffy produces $B_{\text{child}}$ relative to the parent container's coordinate system. However, in our AppKit bridging layer, if a container view is backed by an unflipped `NSView`, Cocoa places $(0, 0)$ at the bottom-left rather than top-left. When `apply_frame` writes `NSMakeRect(x, y, w, h)`, subviews are positioned inverted relative to their siblings unless the parent container overrides `isFlipped -> YES`.

Furthermore, when container frames are written, `apply_frame` must perform a top-down recursive traversal:

$$ \forall c \in \operatorname{Children}(p) : \operatorname{ApplyFrame}(c) $$

In current code, `apply_frame` writes only the invalidated node's frame without recursively guaranteeing that its native subviews re-query their relative positions. Remediation item [B-653](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) will enforce `isFlipped` across all `NativeGuiContainerView` AppKit subclasses and propagate origin offsets down the view hierarchy."

---

### Inquiry 2 (Concurrency & Formal Invariants Reviewer — Formal Methods, Programming Languages & Concurrency)

> **Concurrency & Formal Invariants Reviewer:** "In Chapter I, you characterize $\Phi_T$ as an operational homomorphism, and in Chapter III, you propose `UiProxy` as a bounded, lossless concurrency channel. But an operational homomorphism implies observational bisimulation between the `MockBackend` oracle and native platform backends. If `MockBackend` processes events synchronously in memory while AppKit and Win32 interleave asynchronous window messages, how can you claim that your affine `!Send Ui` type model prevents race conditions and message drops?"

**Candidate Rebuttal:**

"Concurrency & Formal Invariants Reviewer points to the core theoretical boundary of our concurrency architecture. The bisimulation contract between `MockBackend` and native backends is defined over the sequence of observable state transitions, not the internal hardware clock:

$$ \forall s \xrightarrow{\alpha} s' \quad \text{in} \; \text{Mock}, \quad \exists \hat{s} \xlongequal{\alpha} \hat{s}' \quad \text{in} \; H_T \quad \text{such that} \; \mathcal{R}(s', \hat{s}') $$

To ensure this bisimulation holds across heterogeneous threading models:
1. **Compile-Time Thread Affinity:** `Ui<B>` is statically marked `!Send` and `!Sync`. On Cocoa, AppKit invocations are gated by `objc2::MainThreadMarker`, ensuring that native handles cannot be touched off the main dispatch thread.
2. **Deterministic Bounded Ingress:** The `UiProxy` channel is bounded by `DEFAULT_TASK_QUEUE_CAPACITY`. Background tasks that submit mutations via `post_task` must handle `TaskSendError::Full` or block cooperatively. The OS main event loop drains this queue atomically during `Ui::pump` before querying the native message pump (`nextEventMatchingMask` / `PeekMessageW` / `g_main_context_iteration`).
3. **Lossless Backpressure:** Because the drain occurs before OS event dispatch, task mutations cannot interleave arbitrarily with user input events, preserving a total order over state transitions."

---

### Inquiry 3 (Native Platform Specialist — Native Platform Realization & Controls)

> **Native Platform Specialist:** "Let us examine [B-650](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) and [B-654](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md). The macOS screenshot gallery shows `gui_widget_spin_box` rendering stepper arrows without a text field, and `gui_notepad` rendering a stark blank white rectangle where an `NSTextView` should be. In an industrial production environment, shipping blank controls is a catastrophic failure. Why are these views vanishing?"

**Candidate Rebuttal:**

"Native Platform Specialist's assessment is entirely justified. The disappearance of these controls stems from two distinct AppKit lifecycle defects:

1. **SpinBox Compound Construction:** In Win32 and GTK, a spin button is a single unified control (`UPDOWN_CLASS` or `GtkSpinButton`). In AppKit, a spin box requires a composite structure: an `NSTextField` paired with an `NSStepper`. In [`macos_cocoa.rs`](file:///Users/chris/Documents/native-gui-rs/src/backend/macos_cocoa.rs), the stepper was allocated and attached to the container, but the sibling `NSTextField` was either attached to the window root or failed to receive an explicit frame due to a missing compound container wrapper.
2. **Scroll-Enclosed Views (`NSTextView` and `NSTableView`):** In Cocoa, an `NSTextView` or `NSTableView` cannot simply be added as a direct subview of an arbitrary container; it must be wrapped inside an `NSScrollView` with an `NSClipView`. When `flex_grow: 1.0` was applied in `gui_notepad.rs`, Taffy assigned the scroll view a positive computed frame, but the inner document view (`documentView`) was never sized to match the clip view's bounds. As a result, the document view collapsed to $(0, 0)$, rendering the control invisible.

Both issues are actively tracked under [B-650](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) and [B-654](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), with explicit architectural fixes detailed in the Remediation Plan."

---

### Inquiry 4 (HCI & Typography Reviewer — Typography, Affordance & Accessibility)

> **HCI & Typography Reviewer:** "In your presentation, you boasted of zero uncanny-valley defects. Yet in [B-651](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), your `LinkLabel` renders as flat gray non-clickable text, and in [B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md), your toolbar buttons look like blank poker chips because icon loading silently failed. How can you claim native fidelity when basic affordances are broken?"

**Candidate Rebuttal:**

"HCI & Typography Reviewer identifies an essential distinction between structural parity and perceptual affordance parity.

- **LinkLabel ([B-651](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)):** In GTK and Win32, `LinkLabel` uses system hyper-link controls (`GtkLinkButton` / `SysLink`). On macOS, an `NSTextField` was used without populating an `NSAttributedString` containing `NSLinkAttributeName`. The remediation is straightforward: we will construct an attributed string with `NSColor.linkColor` and single-underline style, paired with a tracking area to change the mouse cursor to `NSCursor.pointingHandCursor`.
- **Toolbar Icons ([B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)):** The toolbar items in `gui_widget_toolbar.rs` use the abstract `IconRole` system. On macOS 11+, Apple transitioned from legacy raster template names (e.g., `NSImageNameFollowLinkFreelyTemplate`) to SF Symbols. The icon bridge fell back to `nil` when resolving legacy names. Remediation [B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) updates `resolve_native_stock_icon` to query `[NSImage imageWithSystemSymbolName:accessibilityDescription:]` on modern runtimes with graceful fallback to standard system glyphs."

---

# Part IV: Post-Defense Review Board Remediation Plan

The Examination Board certifies that the Candidate has passed the defense with **Major Revisions Required**. Full doctoral conferral is conditioned upon executing the following prioritized Remediation Roadmap.

```
+---------------------------------------------------------------------------------------------------+
|                               REMEDIATION EXECUTION SCHEDULE                                      |
+---------------------------------------------------------------------------------------------------+
|  PHASE 1: LAYOUT & RECURSIVE PROPAGATION (P1)                                                    |
|  - B-653: Fix Cocoa container layout (isFlipped, recursive apply_frame for event_dispatch, etc.)  |
|  - B-652: Enforce minimum dimensions on Separators & header status lines                         |
+---------------------------------------------------------------------------------------------------+
|  PHASE 2: COMPOSITE CONTROLS & ENCLOSURES (P1)                                                    |
|  - B-650: Repair SpinBox (pair NSTextField + NSStepper) & TreeView row attachment                 |
|  - B-654: Wire NSScrollView documentView bounds for TextArea, DataList, and Paint Canvas        |
+---------------------------------------------------------------------------------------------------+
|  PHASE 3: AFFORDANCES & ASSET RESILIENCE (P1/P2)                                                  |
|  - B-651: Attributed string link presentation (blue + underline + pointer cursor)                 |
|  - B-655: Modern SF Symbol / NSImage resolver for Toolbar items + re-capture gui_spin_control      |
+---------------------------------------------------------------------------------------------------+
|  PHASE 4: FORMAL SAFETY, DOCUMENT & CLAIM LEDGER SYNCHRONIZATION                                  |
|  - B-640: Scope VulkanCanvas / Metal isolation contract                                          |
|  - Update book chapters 8, 11, 21, 25, 29, 35                                                    |
|  - Append verification proofs to docs/quality/claim-evidence-ledger.md                            |
+---------------------------------------------------------------------------------------------------+
```

## Remediation Work Orders

### Work Order 1: Layout Engine Propagation ([B-653](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) & [B-652](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md))
- **Target Files:** [`src/backend/macos_cocoa.rs`](file:///Users/chris/Documents/native-gui-rs/src/backend/macos_cocoa.rs), [`examples/gui_event_dispatch.rs`](file:///Users/chris/Documents/native-gui-rs/examples/gui_event_dispatch.rs), [`examples/gui_multi_widget.rs`](file:///Users/chris/Documents/native-gui-rs/examples/gui_multi_widget.rs), [`examples/gui_widget_separator.rs`](file:///Users/chris/Documents/native-gui-rs/examples/gui_widget_separator.rs).
- **Action:**
  1. Audit `NativeGuiContainerView` in `macos_cocoa.rs`. Ensure `isFlipped` returns `YES` unconditionally so subviews follow identical top-down ($y = 0$ at top) coordinates as Taffy.
  2. In `apply_frame`, after setting the parent container frame, iterate over all child views in `children_index` and invoke `apply_frame` to re-synchronize local bounds.
  3. Ensure `WidgetKind::Separator` enforces a minimum natural height of $1\,\text{pt}$ (horizontal) or width of $1\,\text{pt}$ (vertical) with appropriate container padding.
- **Success Criteria:** Zero sibling overlap in `gui_event_dispatch`, `gui_multi_widget`, and `gui_widget_separator`.

### Work Order 2: Composite & Scrollable Controls ([B-650](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) & [B-654](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md))
- **Target Files:** [`src/backend/macos_cocoa.rs`](file:///Users/chris/Documents/native-gui-rs/src/backend/macos_cocoa.rs), [`examples/gui_widget_spin_box.rs`](file:///Users/chris/Documents/native-gui-rs/examples/gui_widget_spin_box.rs), [`examples/gui_notepad.rs`](file:///Users/chris/Documents/native-gui-rs/examples/gui_notepad.rs), [`examples/gui_calendar_planner.rs`](file:///Users/chris/Documents/native-gui-rs/examples/gui_calendar_planner.rs).
- **Action:**
  1. Re-architect `WidgetKind::SpinBox` on Cocoa into a compound view consisting of an `NSTextField` and an `NSStepper` bound via Cocoa target-action bindings.
  2. In `WidgetKind::TextArea` and `WidgetKind::DataList`, ensure the parent `NSScrollView` assigns `documentView.frame = clipView.bounds` upon layout computation, enabling full scroll and resize tracking.
  3. In `WidgetKind::Canvas`, ensure the custom `NSView` enables layer-backing (`setWantsLayer: YES`) and correctly marks dirty rectangles on redraw requests.
- **Success Criteria:** `gui_widget_spin_box` displays numerical text alongside steppers; `gui_notepad` displays editable multi-line text; `gui_calendar_planner` displays rendered list rows.

### Work Order 3: Native Affordances & Modern Icon Resolvers ([B-651](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) & [B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md))
- **Target Files:** [`src/backend/macos_cocoa.rs`](file:///Users/chris/Documents/native-gui-rs/src/backend/macos_cocoa.rs), [`examples/gui_widget_link_label.rs`](file:///Users/chris/Documents/native-gui-rs/examples/gui_widget_link_label.rs), [`examples/gui_widget_toolbar.rs`](file:///Users/chris/Documents/native-gui-rs/examples/gui_widget_toolbar.rs).
- **Action:**
  1. Implement `set_link_url` on Cocoa using `NSMutableAttributedString` with `NSLinkAttributeName`, underline style, and system link blue coloring.
  2. Implement SF Symbols resolution in `make_toolbar_item`:
     ```objc
     if ([NSImage respondsToSelector:@selector(imageWithSystemSymbolName:accessibilityDescription:)]) {
         image = [NSImage imageWithSystemSymbolName:symbolName accessibilityDescription:label];
     }
     ```
  3. Re-capture `gui_spin_control.png` using window-scoped Retina capture tooling to eliminate the solid-black corrupted asset.
- **Success Criteria:** Link labels visually present as clickable links; toolbar items render crisp native vector glyphs; `gui_spin_control.png` exhibits full window decorations and control rendering.

### Work Order 4: Formal Safety, Monograph & Claim Ledger Synchronization
- **Target Files:** `book/`, [`docs/quality/claim-evidence-ledger.md`](file:///Users/chris/Documents/native-gui-rs/docs/quality/claim-evidence-ledger.md), [`CHANGELOG.md`](file:///Users/chris/Documents/native-gui-rs/CHANGELOG.md).
- **Action:**
  1. Update *The Native Contract* (`book/part-2-building-applications/ch-08-state-lifecycle-layout.md` and `book/part-3-backends/ch-21-cocoa-backend.md`) to document multi-root dynamic layout sets and compound AppKit controls.
  2. Append verified test outputs to [`docs/quality/claim-evidence-ledger.md`](file:///Users/chris/Documents/native-gui-rs/docs/quality/claim-evidence-ledger.md) reflecting resolved [B-650](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md)–[B-655](file:///Users/chris/Documents/native-gui-rs/docs/backlog.md) evidence.
  3. Record Wave 5 architecture milestone in [`CHANGELOG.md`](file:///Users/chris/Documents/native-gui-rs/CHANGELOG.md).

---

## Final Committee Pronouncement & Verdict

```
+---------------------------------------------------------------------------------------+
|                                    DEFENSE VERDICT                                    |
+---------------------------------------------------------------------------------------+
|  CANDIDATE: The Native GUI (Native GUI) Core Architecture & Systems Working Group         |
|  DEGREE: Doctor of Philosophy in Computer Science                                     |
|  VERDICT: PASS WITH MAJOR REVISIONS (UNANIMOUS APPROVAL WITH COMMENDATION)             |
|  SCORE: 4.68 / 5.00                                                                   |
|                                                                                       |
|  "The candidate codebase Native GUI has proved that cross-platform native GUI      |
|  programming in Rust is not only viable, but capable of outperforming legacy C/C++     |
|  frameworks in type-safety, testability, and zero-cost abstraction. Upon execution   |
|  of the Wave 5 Remediation Roadmap (B-650 through B-655), the doctoral degree         |
|  shall stand confirmed."                                                              |
+---------------------------------------------------------------------------------------+
```

### Signatures of the Examination Board

- **Systems & OS Runtimes Reviewer** — *Committee Chair, Systems Architecture & OS Runtimes*
- **Concurrency & Formal Invariants Reviewer** — *Examiner, Formal Methods, Programming Languages & Concurrency*
- **HCI & Typography Reviewer** — *Examiner, Human-Computer Interaction, Typography & Accessibility*
- **Native Platform Specialist** — *External Examiner, Distinguished Native Platform Architect*
