# RFC: Continuous Input Tensor Algebra (`InputTensor`)

**Status:** Draft (EVENT-008, B-517), prompted by the Phase IV thesis review and the
[Chapter 9](../../book/part-2-building-applications/ch-09-events-and-input.md) section
"Continuous Input Virtualization Algebra". This RFC exists to make the critique
concrete; it sanctions **no implementation**. If promoted, it feeds the CAP-019 pen
and touch program (B-172), which owns delivery.

**Related:** B-172 (pen/touch capability, P2), B-058/B-120 (canvas pointer events
and API), B-110/B-115 (mobile touch profiles and vocabulary), B-135 (viewport and
units), B-103 (mobile lifecycle). The paint PRD currently defers pressure input to
B-172 explicitly (`docs/prds/prd-paint-app.md`).

## Problem statement

All spatial input is projected into one 2-D affine pointer triple
(`src/events.rs`):

```rust
PointerDown { widget_id: WidgetId, x: f32, y: f32, button: u8 },
PointerMove { widget_id: WidgetId, x: f32, y: f32 },
PointerUp   { widget_id: WidgetId, x: f32, y: f32, button: u8 },
```

That projection is **lossy and non-injective**. During the projection, the model
discards:

- **Contact multiplicity.** N-point touch becomes one coordinate pair; the second
  finger either disappears or masquerades as another `PointerMove`. There is no
  contact id, so a stroke cannot be attributed to a finger across frames.
- **Continuous axes.** Stylus pressure, tilt ($x$/$y$), twist/rotation, and contact
  size are dropped before any application can see them.
- **Device identity and phase richness.** Mouse vs. touch vs. pen is not expressed,
  so hover, proximity, and cancel semantics cannot be modelled per device.

Downstream consequences:

1. **Anything the model cannot express, the Mock oracle cannot test.** The shared
   contract promises parity for what it represents; richness eliminated at the
   event boundary is outside every property test, permanently.
2. **Cross-lane equivalence is only provable for the projected sub-algebra.** GTK4
   can deliver per-axis stylus data (`GtkGestureStylus` carries
   `GDK_AXIS_PRESSURE`/`XTILT`/`YTILT`) and Win32 can deliver pen/touch detail via
   `WM_POINTERDOWN/UPDATE/UP` + `GetPointerPenInfo`/`GetPointerTouchInfo` — but the
   backend contract today reads mouse messages (`WM_BRIDGED_POINTER_*` is posted
   from `WM_LBUTTONDOWN`/`WM_MOUSEMOVE`/`WM_LBUTTONUP`) and GTK gestures expose only
   position/button. The public parity ceiling sits *below* the platform floor.
3. **Gesture semantics have no shared home.** Pinch, rotate, and press-and-hold are
   re-derived per application, so two apps on two lanes can disagree on the same
   gesture with no contract broken — exactly the silent-divergence pattern the
   capability discipline exists to prevent.

In short: the current algebra is a projection $\pi$ from a frame-sampled
high-dimensional input stream to $\mathbb{R}^2 \times \text{button}$, and the model
claims nothing about what $\pi$ throws away. Sound virtualization needs the domain of
$\pi$, not just its image.

## Design constraints (for any option)

- **Additive and Mock-first.** No existing event may change shape or ordering.
- **Capability-honest.** Fidelity is advertised per lane (runtime capability record,
  Chapter 28 style: portable promise, typed `UnsupportedCapability` refusal, never a
  silent approximation).
- **No lane-specific gesture engines in the base model.** Recognition that cannot be
  proven equivalent stays a derived, optional layer.
- **Vocabulary shared with mobile profiles** (B-110/B-115) so desktop touch and the
  v2+ mobile lanes describe contacts identically.
- **Bounded frames.** Input must not allocate per event on the hot path.

## Options

### Option A — `InputFrame` snapshots with a documented projection (recommended)

Add one additive event carrying a per-frame tensor, and keep `PointerDown/Move/Up`
as the *documented projection* of its primary contact:

```rust
UiEvent::InputFrame { widget_id: WidgetId, frame: InputFrame },

pub struct InputFrame {
    pub phase: InputPhase,          // Down | Move | Up | Cancel
    pub device: InputDevice,        // Mouse | Touch | Pen
    pub timestamp_micros: u64,      // backend clock, monotone per widget
    pub contacts: ContactSet,       // bounded, e.g. up to 10 contacts
}

pub struct Contact {
    pub id: u32,                    // stable across frames of one gesture
    pub x: f32, pub y: f32,         // logical pixels, as today
    pub pressure: f32,              // 0.0..=1.0, 0.5 = unknown/absent
    pub tilt_x: f32, pub tilt_y: f32, // radians, 0.0 = unknown/absent
    pub twist: f32,                 // radians
    pub contact_size: f32,          // logical pixels
}
```

Semantics:

- **Frame, not delta.** Each event is a snapshot; `Down`/`Up` carry the whole
  contact set, `Move` carries the current set. "Latest frame wins" — no internal
  accumulation, no hidden queue.
- **Projection rule.** `PointerDown/Move/Up` remain derivable and unchanged for
  apps that use them: primary contact position/button, phase pass-through. Mouse
  input always produces a one-contact frame whose projection is byte-identical to
  today's events.
- **Capability record.** A new `InputCapabilities { tensors: bool, pressure: bool,
  tilt: bool, twist: bool, max_contacts: u8 }` reported per backend; a lane that
  cannot deliver axes reports them absent (defaults), never zeros-that-mean-something.
- **Mock injects frames.** Tests assert contact stability, ordering, and the
  projection contract headlessly.

### Option B — widen `PointerMove` with optional fields

Add `pressure: Option<f32>` (etc.) to the existing variants.

*Rejected.* It cannot express N-point input at all (there is still exactly one
coordinate pair per event), it makes every consumer's match arm churn anyway, and
it invites per-event partial states (`Some` pressure on one event, `None` on the
next) that the Mock oracle would have to special-case. The algebra problem is
multiplicity and identity; B does not address either.

### Option C — per-lane semantic gestures only (`Pinch`, `Rotate`, `LongPress`)

Let each backend recognize gestures and report them as new event variants.

*Rejected as the primary mechanism.* Recognition thresholds differ across toolkits
(GTK recognizers vs. Win32 gesture messages vs. hand-rolled mouse heuristics), so
two lanes would disagree about when a pinch exists with no provable contract. Kept
as a possible **derived layer above Option A** (recognition as model-side logic over
contact frames would at least be testable once).

### Option D — full algebra including recognition in the core

Fold recognized gestures into `UiEvent` with fixed semantics.

*Deferred.* This is Option A plus model-side recognizers; exploring it before the
tensor exists would repeat the closed-set mistake (Chapter 5) at a higher level —
guessing the finite set of gestures to bless. Contact frames are the sound
substrate; recognition policy can be layered later without re-opening the event
surface.

## Migration cost (Option A)

| Area | Change | Estimate | Risk |
|---|---|---|---|
| `src/events.rs` | `InputFrame` + `InputFrame` types; docs | Small | Low (additive) |
| `src/ui.rs` | capability accessor + dispatch pass-through | Small | Low |
| `src/backend/mock.rs` | injector + ordering/projection tests | Small | Low |
| `src/backend/linux_gtk.rs` | `GestureStylus` + multi-sequence handling on canvas; map axes to contacts | Medium | X11 stylus availability varies; capability flags absorb gaps |
| `src/backend/windows_win32.rs` | opt window into pointer input (`WM_POINTER*`, `GetPointerPenInfo`/`GetPointerTouchInfo`), keep mouse fallback | Medium–Large | Pointer stack behavior under RDP/legacy devices; needs the largest evidence lane |
| Examples | none required (projection keeps `Pointer*` behavior) | None | — |
| Docs/book | Chapter 9 section update; B-172 program rows | Small | — |

Compatibility: nothing breaks by construction — the projection preserves today's
events exactly for one-contact input, and every existing app, example, and test
keeps compiling and passing. Delivery should be sequenced per lane with capability
evidence, not as a single big-bang change; the Win32 lane is the critical path.

## Disconfirming evidence (what would falsify this RFC)

1. **Use-case audit.** If every shipped or planned desktop app is content with a
   single logical pointer — file manager, photo gallery, WYSIWYG, and the paint PRD
   as currently scoped (pressure explicitly deferred) — the tensor is speculative
   cost. Status: paint is the one plausible consumer, and it is parked, which is
   exactly why this stays P3 until B-172 is prioritized.
2. **Lane availability.** If a required lane cannot deliver axes or contacts in a
   representative environment (remote sessions, X11 without stylus, bare mice), a
   *portable* tensor promises what lanes cannot keep. The capability record hedges,
   but if more than one lane must report `tensors: false`, the algebra's value
   collapses to "test-only richness".
3. **Projection fidelity.** If implementing frames changes observed ordering or
   count of the legacy `Pointer*` events in any lane, the compatibility story is
   false and the design must be reworked before merge.
4. **Capacity.** If the mobile profile program (B-110/B-115) redefines contact
   vocabulary differently, a desktop-first `InputFrame` would need a breaking
   revision; the vocabulary must be agreed with the mobile RFC *before* promotion.
5. **Mock oracle check.** If any proposed semantic cannot be stated as a Mock
   property over frame sequences, the design is not yet an algebra — fix the design,
   not the tests.

## Non-goals

- No gesture-recognition engine, no pressure-sensitive rendering, no accessibility
  mapping changes.
- No mobile-lane work: v2+ only, per the mobile plan; this RFC merely keeps the
  vocabulary compatible.
- No implementation without a promoted row and a delivery program (B-172).

## Promotion plan (if raised above P3)

1. Agree contact/device vocabulary with the mobile input profiles (B-110/B-115).
2. Land Option A in `src/events.rs` + Mock injection, with the projection contract
   tested (frames ⇒ identical legacy events for mouse input).
3. Per-lane capability rows: GTK stylus/multi-touch, then Win32 pointer stack, each
   with runtime evidence per the testing matrix; Cocoa follows its port rows.
4. Update Chapter 9 and `docs/reference/widget-reference.md`; add `gui_widget_canvas`-scale
   evidence and a `mock_*` walkthrough for contact streams.
5. Only then evaluate derived gesture recognition as a separate RFC.

---

*Sources:* `src/events.rs` (pointer variants), `src/backend/windows_win32.rs`
(mouse-message pointers), `src/backend/linux_gtk.rs` (`GestureClick`,
`EventControllerMotion`), `book/part-2-building-applications/ch-09-events-and-input.md`,
`docs/prds/prd-paint-app.md`, `docs/audits/gtk-sample-audit.md` (B-172), `docs/backlog.md`
(B-517, B-172, B-110/B-115, B-135).
