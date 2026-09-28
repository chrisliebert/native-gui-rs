# CAP-019 contract: pen, touch, hover, and gesture input

- **Backlog row:** B-172 (CAP-019), lane L4 (cap-contracts-b) of the 2026-09-25 wave-5 dispatch.
- **Status:** **design contract landed 2026-09-25 - implementation NOT started.** This document
  is the acceptance contract an implementation row must satisfy. Names introduced in section 3
  do not exist in `src/` yet unless section 2 lists them as shipped.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`stylus`, `touchtest`; summary row at
  line 105 and detail rows at 186/194), `src/events.rs` (`PointerDown/Move/Up`, `KeyDown`
  ctrl/shift/alt), `src/widgets.rs` (`WidgetKind::Canvas`, `CanvasScene`/`CanvasSurface`),
  `src/ui.rs` (`set_canvas_scene`/`set_canvas_surface`, canvas setters), `src/backend/linux_gtk.rs`
  (canvas `GestureClick` + `EventControllerMotion` wiring), `src/backend/windows_win32.rs`
  (canvas `WM_LBUTTONDOWN`/`WM_MOUSEMOVE` bridges; no `WM_POINTER` anywhere),
  `src/backend/macos_cocoa.rs` (`NGRSCanvasView` has `drawRect:`/`acceptsFirstResponder` only -
  no mouse bridge), `src/backend/mock.rs` (event queue, B-520 modal loops),
  `docs/design/canvas-api-rfc.md` (pointer geometry contract, `CanvasMetrics`),
  `docs/platforms/mobile-platform-five-year-plan.md` (MOB-C11), `docs/mobile-design/004`
  (D8/D9 logical units), `docs/mobile-design/005` (`mob.c11.touch_input`,
  `DeviceProfile::{touch, multi_touch}`), `docs/mobile-design/009` (§8.3 touch fixtures),
  `docs/mobile-design/012` (MOB-S-C11-01, MOB-S-C08-03), `docs/backlog.md`
  (B-058, B-120, B-105/B-106, B-108/B-109, B-113/B-114, B-110/B-115, B-121-B-131).

## 1. Problem statement

Pointer input today is one narrow shape: `UiEvent::PointerDown/Move/Up { widget_id, x, y,
button }`, emitted by `WidgetKind::Canvas` only. It cannot express:

- **hover boundaries** - there is no enter/leave event (hover motion arrives, if at all, as
  button-less `PointerMove`s), and no pointer-source identity;
- **pen metadata** - pressure, tilt, rotation, eraser state, proximity hover: the wxWidgets
  `stylus` sample's whole feature set;
- **multi-contact touch** - contact IDs and per-contact streams: the wxWidgets `touchtest`
  sample's whole feature set;
- **gestures** - tap/long-press/pan/pinch/rotate with a phase machine, which the mobile
  program (MOB-C11 "Touch/pointer normalization, gestures needed by portable controls") and
  the mobile conformance manifest already reference: MOB-S-C08-03 (long-press context action)
  is parked as `Unsupported` *"until the shared event vocabulary lands"*, and MOB-S-C11-01
  pins `PointerDown/Move/Up` order for touch drags;
- **capability reporting** - no way to ask what a lane's pointer stack can actually do.

The row's acceptance criteria are explicit: hover, pen pressure/tilt/rotation metadata,
multi-contact touch, and gesture events on pointer-capable widgets, **with capability
reporting**, sharing vocabulary with the mobile touch profiles.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Canvas pointer events | `UiEvent::PointerDown/Move/Up { widget_id, x, y, button }` (f32 logical, widget-local, top-left); `button` 1=left, 2=right, 3=middle; moves fire with or without a button held | `src/events.rs`, `docs/design/canvas-api-rfc.md` section 9 |
| GTK canvas input | `gtk::GestureClick` (pressed/released -> `PointerDown`/`PointerUp`) + `gtk::EventControllerMotion` (motion -> `PointerMove`); no stylus gesture, no touch contact model | `src/backend/linux_gtk.rs` |
| Win32 canvas input | `WM_LBUTTONDOWN`/`WM_RBUTTONDOWN`/`WM_MBUTTONDOWN` + `SetCapture`, `WM_MOUSEMOVE`, button-up -> bridged pointer messages; **no `WM_POINTER`/`GetPointerPenInfo` path exists** | `src/backend/windows_win32.rs` |
| Cocoa canvas input | **Missing.** `NGRSCanvasView` implements `drawRect:` and `acceptsFirstResponder` only - no `mouseDown:`/`mouseMoved:` bridge at all (honesty finding, section 6) | `src/backend/macos_cocoa.rs` |
| Canvas scene/surface | `CanvasScene` retained primitives; `CanvasSurface` RGBA overlay (PA-101a); `CanvasMetrics`/`CanvasDamage` are RFC-level (B-122/B-124) | `src/widgets.rs`, `src/ui.rs`, `docs/design/canvas-api-rfc.md` |
| Keyboard modifiers | `KeyDown`/`KeyUp` carry `ctrl`/`shift`/`alt` booleans; pointer events carry none | `src/events.rs` |
| Mobile touch vocabulary | `CapabilityId::TOUCH_INPUT = "mob.c11.touch_input"`; `DeviceProfile { touch, multi_touch, .. }`; logical-unit rule (D8: pointer coordinates stay f32 logical, widget-local, top-left); touch fixtures (`touch_tap`, `touch_tap_canvas`, `touch_press_move` -> `PointerDown/Move/Up`); MOB-S-C11-01 (touch drag order), MOB-S-C08-03 (long-press vocabulary pending) | `docs/mobile-design/004`, `005`, `009`, `012` |
| Toolbar hover (separate surface) | `UiEvent::ToolHovered` for toolbar buttons (GTK motion controller, Win32 hot-item) - not a general pointer-hover surface and unchanged by this contract | `src/events.rs`, `src/backend/*` |
| Nested-pump model | Mock `run_modal_loop`/`ModalLoopOutcome` (B-520); pointer sessions inside modal loops must keep FIFO event order | `src/backend/mock.rs` |

**Gap summary:** no hover enter/leave, no pointer source identity, no pen metadata, no contact
IDs or multi-contact stream, no gesture vocabulary, no pointer capability report, and the
Cocoa canvas has no pointer bridge at all. The mobile conformance manifest is already waiting
on this vocabulary (MOB-S-C08-03).

## 3. Contract vocabulary (proposed - validated at implementation)

Three layers, all additive; nothing in the existing `PointerDown/Move/Up` shape changes:

### 3.1 Raw pointer/contact stream

```rust
pub enum PointerSource { Mouse, Pen, Touch, Trackpad }

pub enum PointerPhase { Enter, Leave, Down, Move, Up, Cancel }

pub struct ContactId(pub u64);        // 0 = primary contact; monotonic per session

pub struct PenSample {                // present only for PointerSource::Pen
    pub pressure: f32,                // 0.0..=1.0, normalized by the backend
    pub tilt_x: f32,                  // degrees, -90..=90 (0 = no report)
    pub tilt_y: f32,                  // degrees, -90..=90 (0 = no report)
    pub rotation: f32,                // degrees, 0..360 (0 = no report)
    pub eraser: bool,                 // eraser end active
}

UiEvent::PointerInput {
    widget_id: WidgetId,
    phase: PointerPhase,
    source: PointerSource,
    contact: ContactId,
    x: f32, y: f32,                   // logical, widget-local, top-left (D8 unchanged)
    buttons: u8,                      // bitmask of held buttons (0 during hover)
    ctrl: bool, shift: bool, alt: bool,
    pen: Option<PenSample>,
}
```

Normative semantics:

1. **Legacy projection stays.** `PointerDown/Move/Up` keep their exact current semantics and
   remain the **primary-contact projection**: emitted for the primary contact of every source
   (mouse, pen, touch), so mouse-only apps continue to see one pointer and get pen/touch
   input for free - the same "pen/touch acts as a mouse" convention every desktop toolkit
   uses, and the behaviour MOB-S-C11-01 pins for primary-contact touch drags.
2. **`PointerInput` is the complete stream for non-mouse sources**: every pen/touch/trackpad
   contact (primary included) emits `PointerInput`; mouse-class input stays legacy-only (no
   duplicate events for the common case).
3. **Enter/Leave are new for every source** and are `PointerInput` phases (no separate
   variants): `Enter` precedes the first `Down`/`Move` of a contact and `Leave` follows its
   last phase. Pen proximity (hover without contact) is a pen-sourced `Enter`/`Move`
   (hover) /`Leave` sequence with `buttons == 0`. Mouse hover keeps emitting button-less
   `PointerMove` exactly as today, plus the new enter/leave boundaries.
4. **Phase ordering is FIFO and exactly-once**: `Enter` -> (`Down` -> `Move`* -> `Up`) |
   `Cancel` -> `Leave`; a contact never produces two `Up`s or phases after `Leave`; `Cancel`
   (capture lost, device removed, focus/OS gesture takeover) terminates the contact and is
   followed by `Leave`. Secondary contacts emit their own full sequence keyed by
   `ContactId` (no `Enter`/`Leave` for secondary contacts - those boundaries are
   primary/pointer-class only).
5. **Pen metadata is a typed refusal surface, not an approximation**: fields the lane cannot
   report use the documented neutral values (`pressure` = 1.0 while down / 0.0 hover,
   tilt/rotation = 0.0, `eraser` = false) **only when the lane's capability flags say the
   specific field is unsupported**; a lane claiming `pen_pressure` must report real values.
   The capability note must state the normalization source (for example Win32 pen pressure is
   RAW 0..1023 normalized by the lane; GTK stylus reports 0..1 natively).
6. **Coordinates are unchanged**: f32 logical units, widget-local, top-left, converted in the
   backend (`docs/mobile-design/004` D8) - no new geometry space.

### 3.2 Gesture layer (bounded)

```rust
pub enum GestureKind { Tap, LongPress, Pan, Pinch, Rotate }

pub enum GesturePhase { Began, Changed, Ended, Cancelled }

pub struct GestureEvent {
    pub widget_id: WidgetId,
    pub gesture: GestureKind,
    pub phase: GesturePhase,
    pub center: (f32, f32),               // logical, widget-local
    pub delta: Option<(f32, f32)>,        // Pan: movement since the previous phase
    pub scale: Option<f32>,               // Pinch: cumulative factor since Began (1.0)
    pub rotation_degrees: Option<f32>,    // Rotate: cumulative since Began (0.0)
    pub contacts: u8,                     // participating contacts
}

UiEvent::Gesture(GestureEvent)
```

Setters and gates:

```rust
// Ui::set_canvas_gestures(widget_id, &[GestureKind]) -> GuiResult<()>
//   enables exactly the listed recognizers on a Canvas; default: none enabled
//   (no surprise long-press/context-menu conflicts - apps opt in; the mobile
//   host opts in to LongPress where MOB-S-C08-03 needs it).
// Ui::pointer_capabilities() -> PointerCapabilities
```

Normative semantics:

1. **Opt-in, per canvas.** Recognizers run only for enabled kinds; disabling mid-session
   cancels any live gesture of that kind (`Cancelled`) and delivers no further phases.
2. **Phase machine**: `Began` -> `Changed`* -> `Ended` | `Cancelled`; cumulative
   `scale`/`rotation_degrees` are measured from `Began` (1.0 / 0.0), `delta` is
   per-event for Pan. Exactly-once terminal phase per gesture session.
3. **Gesture vs raw stream**: gestures do not suppress the raw `PointerInput` stream
   (both flow; apps choose). A gesture may span multiple contacts (Pinch/Rotate: 2+;
   `contacts` reports the count).
4. **Recognition source is honest**: backends may use native recognizers (GTK
   `GtkGestureLongPress/Zoom/Rotate`, Cocoa `NSEvent` magnify/rotate + click recognizers,
   Win32 `WM_GESTURE`/`GetGestureInfo`) or synthesize from the contact stream; the
   capability note must say which. Semantics above are the contract either way; timing
   thresholds remain lane-defined (documented, not part of the API).

### 3.3 Capability report

```rust
pub struct PointerCapabilities {          // defaults all-false (::none())
    pub hover: bool,          // enter/leave boundaries
    pub pen: bool,            // PointerSource::Pen at all
    pub pen_pressure: bool,
    pub pen_tilt: bool,
    pub pen_rotation: bool,
    pub pen_eraser: bool,
    pub touch: bool,
    pub multi_touch: bool,    // >1 simultaneous contacts
    pub gestures: bool,       // Tap/LongPress/Pan
    pub gesture_pinch: bool,
    pub gesture_rotate: bool,
}
```

Typed unsupported-capability identifiers (the `UnsupportedCapability(String)` style), returned
at set time where a setter exists:

| Identifier | Refused operation |
|---|---|
| `gesture_tap` / `gesture_long_press` / `gesture_pan` | enabling a basic gesture on a lane without `gestures` (or that specific recognizer) |
| `gesture_pinch` / `gesture_rotate` | enabling a two-contact gesture without `gesture_pinch` / `gesture_rotate` |
| `pointer_input` | (documented whole-surface identifier) any pointer session on a lane with no pointer stack - used by docs/tests, not returned by a setter in v0 |

## 4. Capability specifications

### 4.1 Hover and enter/leave (acceptance-critical)

- `Enter` is delivered once when the pointer first targets the canvas (including pen
  proximity when `pen` is true); `Leave` once when it exits or the session ends. Motion
  while inside keeps the existing `PointerMove` (mouse) / `PointerInput::Move` (pen)
  semantics; enter/leave never replace motion.
- Hover is **not** a per-button state: `buttons` distinguishes hover (0) from drags.
- Focus loss to another window does not by itself produce `Leave` (the pointer has not
  moved); a `Cancel` covers capture-loss cases where the contact is forcibly ended.

### 4.2 Pen input (acceptance-critical)

- A pen press emits `PointerInput::Down` with `source: Pen` and a `PenSample` carrying
  whatever the lane reports; pressure/tilt/rotation update per move; `Up` ends the contact.
- Proximity hover (stylus near the surface, not touching) is the hover sequence of 4.1 with
  `pen: Some(..)`, `buttons: 0` - the `stylus` sample's proximity feedback.
- Eraser-end activation sets `eraser: true` per lane; lanes without eraser detection keep it
  false and report `pen_eraser: false`.

### 4.3 Multi-contact touch (acceptance-critical)

- Every touch contact has a stable `ContactId` until its `Up`/`Cancel`; ids are unique within
  a `Ui` session and never reused (monotonic counter).
- The primary contact additionally projects to `PointerDown/Move/Up` (3.1 rule 1), keeping
  the mobile conformance page MOB-S-C11-01 and existing mouse-shaped canvas apps valid.
- Lanes without a raw multi-contact stream report `multi_touch: false` and refuse no setter
  (there is none) - the capability note documents that only the primary projection exists;
  the implementation must **not** synthesize second contacts from two-finger gestures
  (no silent fake contacts).

### 4.4 Gestures (acceptance-critical)

- The five kinds are the bounded v0 vocabulary: Tap, LongPress, Pan, Pinch, Rotate. A richer
  recognizer set (swipe, two-finger tap, fling, press-and-hold variants) is out of scope; the
  raw contact stream is the escape hatch for apps with custom recognition.
- LongPress is the vocabulary MOB-S-C08-03 waits for; this contract defines it as a
  `GestureEvent`, and the mobile host decides its context-action mapping.
- Pinch/Rotate are capability-gated because trackpad/OS recognizers do not exist everywhere
  (desktop Win32 touch: `WM_GESTURE` verify; Cocoa: `NSEvent` magnify/rotate verify).

### 4.5 Per-backend capability matrix (targets, not evidence)

`T` = implementation target (capability flag only after verified evidence), `G` = typed gate
(planned refusal), `-` = structurally out of v0.

| Capability | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| hover enter/leave | T | T | T | T (compile lane; runtime Mac-gated) |
| legacy primary projection | T | T | T | **missing today** - add the canvas mouse bridge or keep the recorded gap (section 6) |
| pen source + pressure | T | T (`WM_POINTER` + `GetPointerPenInfo`; **verify**) | T (`GtkGestureStylus`; **verify**) | T (tablet events; **verify**; runtime Mac-gated) |
| pen tilt / rotation | T | T **verify** | T **verify** | T **verify** |
| pen eraser | T | T **verify** | G (verify first) | G (verify first) |
| touch (primary) | T | T (`WM_POINTER`; **verify**) | T (verify) | - (no direct screen touch on macOS) |
| multi-contact touch | T | T **verify** | G (GTK4 public multi-contact API **verify**; gate and document if unproven) | - (trackpad `NSTouch` is indirect input; not a touch claim) |
| gestures Tap/LongPress/Pan | T (scripted) | T (synth or `WM_GESTURE`; **verify**) | T (`GtkGesture*`) | T (`NSEvent`/recognizers; **verify**) |
| Pinch / Rotate | T (scripted) | T (`WM_GESTURE`; **verify**) | T (`GtkGestureZoom`/`Rotate`) | T (`NSEventMagnify`/`NSEventRotate`; **verify**) |

Evidence rules mirror the rest of the project: Mock tests for the full model; Win32 runtime
evidence on the Windows host (a real pen/touch device is required for the pen/touch flags -
a synthetic-pointer harness does not count, per the audit's "no stored metadata as native
behavior" rule); GTK runtime evidence under Xvfb (pen/touch flags stay false without a
device - documented); Cocoa compile-lane evidence here plus Mac runtime evidence on the Mac
lanes. Flags are raised only with their lane's evidence.

**Dependency note (Cargo.toml):** the Win32 target already gates its `windows` crate
features; `Win32_UI_Input_Pointer` (and `Win32_UI_Input_Touch` if needed) will have to be
added by the implementation row. `Cargo.toml` is owned by the Win32 lane in the current
wave - the implementation row must claim that edit explicitly.

## 5. Mobile vocabulary alignment (B-110/B-115 profile)

- The shared vocabulary here is what the mobile design set already assumes:
  `CapabilityId::TOUCH_INPUT` (`mob.c11.touch_input`) is the mobile-side id for this
  surface; `DeviceProfile { touch, multi_touch }` maps 1:1 to `PointerCapabilities
  { touch, multi_touch }`; the logical-unit/coordinate rule is unchanged (004 D8).
- MOB-S-C11-01 (touch drag preserves `PointerDown/Move/Up` order and logical coordinates)
  holds by construction: primary-contact projection plus the new stream never reorders the
  legacy sequence (single FIFO queue, section 4.3).
- MOB-S-C08-03 (long-press context action `Unsupported` until the shared event vocabulary
  lands) is unblocked in vocabulary terms by `GestureKind::LongPress`; the mobile lane owns
  updating its manifest entry when the implementation lands (not this design row).
- The Mock mobile host fixtures (`touch_tap`, `touch_tap_canvas`, `touch_press_move`) keep
  working unchanged against the projection; new fixtures for `PointerInput` metadata are an
  implementation-phase addition.

## 6. Honesty rules and error contract

1. **No silent approximation.** A lane that cannot report pen metadata never emits a
   `PenSample` claiming precision it lacks: either the capability flag is true and values are
   real, or the flag is false and the documented neutral values are used with the capability
   note stating it. Gesture kinds that a lane cannot recognize are refused at
   `set_canvas_gestures` time with their identifier.
2. **Cocoa canvas honesty finding (must be fixed within this contract's implementation):**
   `NGRSCanvasView` currently has **no mouse/pointer bridge** - Cocoa canvases emit no
   `PointerDown/Move/Up` at all (unlike GTK/Win32). The implementation phase must add the
   bridge (`mouseDown:`/`mouseDragged:`/`mouseUp:` + tracking areas for hover) or record the
   whole Cocoa pointer column as a typed gap; a compile-only pass must not claim parity.
3. **Mock-first.** Mock implements the full semantic reference first: a fixture to inject
   contacts with metadata, scripted gesture sequences, deterministic contact ids, forced
   refusal modes per capability flag, and FIFO interleaving with the B-520 modal-loop model.
4. **Kind guard.** `set_canvas_gestures` validates `WidgetKind::Canvas` (v0 scope) before
   anything else and returns the existing kind-error shapes otherwise.
5. **Ordering.** All pointer/gesture events travel the one FIFO event queue - no reordering
   against task, timer, or widget events; inside `run_modal_loop`, scripted events keep
   serving first (B-520).
6. **Docs parity.** `docs/reference/widget-reference.md` gains a canvas-input section and the
   capability table once implemented; the Canvas/book chapter is updated through the
   book-update skill when implementation lands (not by this design row).

## 7. Implementation plan (Mock first)

- **Phase 1 - vocabulary + Mock:** `PointerSource`/`PointerPhase`/`ContactId`/`PenSample`/
  `PointerInput`, `GestureKind`/`GesturePhase`/`GestureEvent`, `PointerCapabilities`,
  `Ui::pointer_capabilities`, `Ui::set_canvas_gestures`; Mock fixture (contact scripting,
  gesture scripting, forced refusals) + tests for ordering, exactly-once phases, both
  projections, and every identifier. Exit: `cargo test` green; existing `PointerDown/Move/Up`
  tests untouched and green.
- **Phase 2 - GTK4:** `GtkGestureStylus` (pen + proximity), motion enter/leave, gesture
  recognizers for the enabled kinds; multi-contact verified or gated; WSL/Xvfb evidence
  (device-dependent flags documented as unproven).
- **Phase 3 - Win32:** `WM_POINTER` stream (pen/touch, contact = pointer id), pen info via
  `GetPointerPenInfo`, enter/leave via `WM_POINTERENTER`/`LEAVE`/mouse tracking, gestures via
  synthesis or `WM_GESTURE`; Cargo feature additions; Windows runtime evidence (real pen
  device for the pen flags).
- **Phase 4 - Cocoa:** fix the missing canvas pointer bridge (section 6), add tablet-event
  pen mapping (`NSEventTypeTabletPoint`/proximity), trackpad gestures (`NSEvent` magnify/
  rotate), hover tracking areas; compile-verified on the cross lane, runtime evidence queued
  for the Mac lanes.
- **Phase 5 - examples + docs:** the `stylus` and `touchtest` example pairs (native +
  headless per the app-example conventions) that this row unblocks, `docs/reference/widget-reference.md`
  section, and capture needs recorded for the capture lane (captures belong to that lane).

The Mock phase is the merge gate for everything after it; an implementation row should be
filed by the scheduling owner (the B-161/B-573 precedent).

## 8. Acceptance criteria (traceable to B-172)

1. **Hover:** enter/leave delivered exactly once per boundary on every implemented lane;
   hover moves distinguishable by `buttons == 0`; pen proximity hover reported where
   `pen` is true; Mock covers enter/move/leave ordering.
2. **Pen metadata:** pressure (normalized 0..1), tilt X/Y, rotation, and eraser surfaced via
   `PenSample` on lanes that claim them; capability flags gate the claims; at least one
   native lane proves pressure + tilt with runtime device evidence, or the flags stay false
   and the gap is documented.
3. **Multi-contact touch:** stable unique `ContactId`s per contact; per-contact complete
   sequences; primary projection keeps MOB-S-C11-01 valid; `multi_touch: false` lanes never
   emit second contacts.
4. **Gestures:** the five kinds with the Began/Changed/Ended/Cancelled machine; opt-in per
   canvas; per-kind typed refusals; Pinch/Rotate cumulative semantics; long-press vocabulary
   available for the mobile context-action page (MOB-S-C08-03).
5. **Capability reporting:** `PointerCapabilities` queryable per backend; every identifier in
   section 3.3 has a Mock refusal test; the section 4.5 matrix is updated to evidence
   statuses as lanes land; the Cocoa pointer-bridge finding is either fixed or recorded.
6. **Shared mobile vocabulary:** field/flag names align with `DeviceProfile::{touch,
   multi_touch}` and `mob.c11.touch_input`; the mobile manifest's C11 expectations remain
   satisfied by the primary projection.

## 9. Boundaries (explicitly out of scope)

- Pointer input on non-canvas widgets (v0 surface is `WidgetKind::Canvas`; a per-widget
  pointer opt-in is a follow-up only if a consumer needs it). The toolbar `ToolHovered`
  surface is untouched.
- Richer gesture recognition (swipe, fling, two-finger tap, press-and-hold variants, custom
  recognizer registration) - the raw contact stream is the escape hatch.
- Ink rendering, stroke smoothing, palm rejection policy, and pressure curves - apps own
  interpretation; the library transports samples.
- Force-touch/3D-touch pressure on touch devices (macOS trackpad `pressureChange` events are
  indirect input) and haptics.
- Mobile backend implementation (B-108/B-109/B-113/B-114 and the B-105/B-106 gates own it);
  this contract only fixes the shared vocabulary they consume.
- Changes to keyboard focus/IME events; `PointerInput` inherits the existing ctrl/shift/alt
  modifier triple as booleans.

## 10. Open questions and risks

1. **GTK4 multi-contact availability** is the largest verification risk: if the public API
   cannot expose per-contact streams, `multi_touch` stays false on GTK and the capability
   note documents "primary projection only" - the contract is shaped so this degrades to a
   gate, not to fake contacts.
2. **Win32 pointer vs mouse coexistence**: adding `WM_POINTER` does not replace the existing
   mouse messages; the lane must prove no double `PointerDown` for a pen/touch contact that
   Windows also promotes to mouse input (pen flicks/promotion settings). Verify on real
   hardware and document the chosen suppression strategy.
3. **Gesture timing thresholds** (long-press duration, pan slop, pinch/rotate dead zones)
   remain lane-defined; document the defaults per lane, and revisit a shared threshold spec
   only if adopter behaviour diverges.
4. **Rotation zero-reference** is device-dependent; apps must treat rotation as relative for
   ink. If a lane cannot define a stable reference, it reports `pen_rotation: false` rather
   than shipping meaningless numbers.
5. **Contact-id scope**: ids are `Ui`-session-scoped in v0. Cross-window/global ids and
   persistence are unnecessary; revisit only if a multi-window ink use case demands it.
