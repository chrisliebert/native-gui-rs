# MOB-DESIGN-004 — Viewport, units, and relayout contract

> **Status:** design only. No mobile code exists; no layout behavior described here
> is implemented or supported.
>
> **Backlog row:** `B-135` — MOB-DESIGN-004 viewport, units, and relayout contract.
>
> **Implements:** `docs/platforms/mobile-platform-five-year-plan.md` section 2 (MOB-C03 —
> density-independent units, scale factor, orientation, safe areas,
> software-keyboard inset, relayout; "Container, Taffy size, position — portable
> after viewport extension"), section 5 (density/safe-area debt), section 8
> (Y2 Q2 "keyboard insets, rotation, density, and safe-area scenarios" gate;
> Y4 Q1 size classes gate).
>
> **Sibling designs:** `001-crate-and-host-layout.md` (`src/mobile/viewport.rs`),
> `002-lifecycle-state-machine.md` (`HostAttached(ViewportMetrics)`,
> `set_viewport`, coalescing hooks), `003-desktop-runner-split.md`
> (`ViewportMetrics` as a `host_attach` parameter), `005-capability-contract.md`
> (per-device capability mapping), `006-resource-handles.md`. Lane L8:
> B-140 (fixture host), B-141/B-142 (host metric sources).

## 1. Scope

Defines the unit system, the `ViewportMetrics` payload, conversion and rounding
rules, how metrics reach Taffy, keyboard/safe-area policy, resize coalescing,
Canvas coordinate mapping, minimum sizes, and the pure-Rust fixture set the row
requires. It does not design lifecycle (002), capabilities (005), or host metric
collection APIs (B-141/B-142).

## 2. Decisions

| # | Decision | Rationale |
|---|----------|-----------|
| D1 | **96-DPI logical units are the portable unit system**, unchanged from desktop: every portable length (spec sizes/positions, insets, canvas geometry, pointer coordinates) is expressed in logical units where `1 unit = 1/96 inch` on the desktop baseline. | Continuity with `DisplayInfo::scale_factor` ("relative to 96 DPI", `src/displays.rs`) and every existing `set_size`/`set_position` call site. |
| D2 | On mobile, `scale_factor` is the host's **density ratio** (`DisplayMetrics.density` on Android; `UIScreen.scale` on iOS), so 1 logical unit equals 1 dp / 1 pt. `ViewportMetrics::dpi()` (= `scale_factor * 96.0`) is a unit-conversion constant, **not** a physical panel claim. | The plan's "96-DPI logical units" names the unit system, not a hardware measurement; dp/pt equality is what mobile authors expect from lengths they write. |
| D3 | Taffy always receives **logical** f32 space. Physical pixels appear only at the backend boundary (one conversion per native call). Nothing ever converts physical back into logical to feed layout. | Deterministic layout: rounding can never feed back into the next layout pass (the oscillation the row's acceptance criteria forbid). |
| D4 | Available layout space = `size − safe_area − keyboard(if visible)`, per axis, floored at 0; the layout root's native origin is `(safe_area.left, safe_area.top)`. | Conservative mobile convention (Android `adjustResize`-equivalent). Apps that want keyboard-overlay behavior read `viewport.keyboard` and scroll themselves. |
| D5 | `UiEvent::WindowResized` remains the one app-visible resize notification (no new event type). `UiHost::set_viewport` coalesces: latest metrics win; exactly **one** notification per pump batch, carrying the floored logical layout size. | Reuses the existing event and `Ui::pre_dispatch` layout recompute path (`layout_root`); keeps desktop and mobile notifications identical. |
| D6 | Rounding is **half away from zero** at the logical→physical boundary (`.round()`), applied once per native call; sizes clamp to ≥ 1 physical pixel. Host insets are converted physical→logical once at `attach`/`set_viewport` entry. | One documented rule, deterministic across platforms (Rust `f64::round` semantics), no ties-to-even surprises. |
| D7 | `Orientation` and `SizeClasses` are **host-provided** values; `Orientation::from_size` and `SizeClasses::from_logical` exist as documented fallbacks for Mock and for hosts without a platform class API. The fallback threshold is `< 600` logical units per axis → `Compact`. | iOS/Android have platform size-class notions that a portable threshold cannot reproduce; hosts supply truth, mock supplies determinism. |
| D8 | Canvas: pointer events (`PointerDown/Move/Up`) stay f32 **logical, widget-local, top-left**; `CanvasRect`/`CanvasScene` stay integer logical (existing types). No new canvas API. | No change to the existing event geometry contract; conversion happens in the backend. |
| D9 | Minimum authored size stays the existing `set_size` validation (positive integer logical, ≥ 1). `MIN_TOUCH_TARGET = 44.0` logical units is a documented authoring guideline (not layout-enforced in v1). | Matches Android 48dp / iOS 44pt conventions under D2; enforcement would silently rewrite authored layouts. |
| D10 | All of this lands as pure-Rust, default-feature code in `src/mobile/viewport.rs` with the fixtures in §11; no platform SDK is needed to verify it. | B-140 must run these in default CI; the row's acceptance names a "pure-Rust metrics fixture". |

## 3. Unit system

- Portable lengths: logical units (f32 internally; i32 at the existing
  `set_size`/`set_position`/`CanvasRect` APIs, unchanged).
- Desktop: `scale_factor = dpi / 96` (existing `DisplayInfo` semantics).
- Mobile: `scale_factor = host density ratio` (D2). Example: a 3× phone reports
  `scale_factor = 3.0`; 44 logical units = 132 physical pixels = 44 pt.
- `dpi()` on mobile is derived and advisory (e.g. 3.0 → "288 dpi"); it exists for
  vocabulary parity with `DisplayInfo::dpi()` and must not be shown as hardware
  truth in docs. Implementations resolve this by documenting the caveat on the
  method (D2).

## 4. Types (`src/mobile/viewport.rs`)

```rust
/// Logical-unit size (f32); the viewport's full surface, insets not subtracted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalSize { pub width: f32, pub height: f32 }

/// Per-edge logical insets, in the same order everywhere: top, right, bottom, left.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Insets { pub top: f32, pub right: f32, pub bottom: f32, pub left: f32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation { Portrait, Landscape }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeClass { Compact, Regular }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeClasses { pub horizontal: SizeClass, pub vertical: SizeClass }

/// Software-keyboard state; `height` is the logical height of the occluded
/// region measured from the bottom edge. `visible == false` implies `height == 0`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct KeyboardMetrics { pub visible: bool, pub height: f32 }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportMetrics {
    pub size: LogicalSize,          // full host surface, logical
    pub scale_factor: f64,          // physical px per logical unit (D2)
    pub orientation: Orientation,
    pub safe_area: Insets,          // logical; display cutouts/system bars handled by the host
    pub keyboard: KeyboardMetrics,  // logical
    pub size_classes: SizeClasses,  // host-provided (D7)
}

impl ViewportMetrics {
    /// Constructor used by host glue and tests. Validates: scale_factor finite and > 0;
    /// non-negative insets and keyboard height; keyboard.visible && height > 0 or visible == false.
    pub fn new(size: LogicalSize, scale_factor: f64, orientation: Orientation,
               safe_area: Insets, keyboard: KeyboardMetrics, size_classes: SizeClasses)
        -> GuiResult<Self>;

    /// Physical pixel dimensions: round(size * scale_factor) per axis (D6).
    pub fn physical_size(&self) -> (u32, u32);
    /// Unit-conversion constant (D2 caveat applies).
    pub fn dpi(&self) -> u32;
    /// Logical → physical, top-left origin, half-away rounding (D6).
    pub fn to_physical(&self, logical: f32) -> i32;
    /// Physical → logical (used only for host-supplied insets, never for layout feedback).
    pub fn to_logical(&self, physical: i32) -> f32;
    /// Space handed to Taffy: size − safe_area − keyboard (visible), floored at 0 (D4).
    pub fn layout_size(&self) -> LogicalSize;
    /// Origin of the layout root inside the surface: (safe_area.left, safe_area.top).
    pub fn layout_origin(&self) -> (f32, f32);
    /// The floored integer size carried by the coalesced WindowResized event (D5).
    pub fn layout_size_i32(&self) -> (i32, i32);
}

impl Orientation { pub fn from_size(size: LogicalSize) -> Self; }          // fallback (D7)
impl SizeClasses { pub fn from_logical(size: LogicalSize) -> Self; }       // fallback, 600 threshold (D7)
pub const MIN_TOUCH_TARGET: f32 = 44.0;                                    // authoring guideline (D9)
pub const FALLBACK_SIZE_CLASS_THRESHOLD: f32 = 600.0;
```

## 5. Conversion and rounding rules (normative)

| # | Rule |
|---|------|
| R1 | Logical→physical: `p = round(v * scale_factor)` (half away from zero). Applies to control sizes, positions, insets, and any native extent. |
| R2 | Physical→logical: `v = p as f32 / scale_factor`. Used **only** when importing host-supplied values (insets, pointer coordinates). |
| R3 | Round-trip stability: `to_physical(v)` computed twice from the same logical `v` is identical; `to_logical(to_physical(v))` differs from `v` by at most `0.5 / scale_factor`. Layout never consumes the round-tripped value (D3/R2). |
| R4 | Native sizes clamp to ≥ 1 physical pixel after rounding; zero/negative results are never sent to a native API. |
| R5 | The layout input is floored conservatively for the resize *event* (`layout_size_i32` floors each axis after subtracting insets/keyboard, clamped ≥ 0) so layout never occupies space that may be occluded. |
| R6 | Insets are subtracted per edge with no rounding inside the subtraction; only the final event size is floored (R5). |

## 6. Taffy integration

- `Ui` keeps ownership of `taffy::TaffyTree` and the existing `compute_layout`
  path (`src/ui.rs`); `pre_dispatch` recomputes layout when a `WindowResized`
  for `layout_root` arrives — **this mechanism is unchanged**.
- The only change is the source of the numbers: `UiHost` sets metrics, derives
  `layout_size_i32()` (D5/R5), and queues one `WindowResized { widget_id:
  root_window, width, height }` whose dimensions are that floored logical size.
  `compute_layout` then sees exactly today's `(width as f32, height as f32)`
  input.
- Layout is computed in logical f32 throughout (`Root` available space =
  layout size); the backend converts per-widget sizes/positions to physical at
  the native call boundary (R1). Backends must not feed measured native sizes
  back as layout input; `natural_size` reports logical values derived from the
  spec/native content, never from a rounded physical round-trip.
- No new Taffy API, no new layout dependency, no per-platform layout code.

## 7. Insets, keyboard, and size classes

- **Safe area** is subtracted unconditionally (D4). Hosts report it as logical
  insets after one physical→logical conversion (R2/R6). Status-bar/keyboard
  overlap is the host's responsibility to fold into `safe_area` or `keyboard`,
  never both.
- **Keyboard**: while `visible`, `height` is subtracted from available height
  (D4). Appearance/disappearance each produce new metrics (and therefore one
  coalesced notification). Apps that need overlay semantics (canvas behind the
  keyboard) read `viewport.keyboard` and scroll; the framework does not pan.
- **Orientation**: host-provided; `from_size` fallback documented (D7). Rotation
  is *just* a metrics change — no lifecycle event (002 §5), no widget rebuild.
- **Size classes**: host-provided; used by apps and later by adapted widget
  layouts (e.g. tablet split behavior, an expansion profile per the plan).
  `SizeClasses::from_logical` exists only as the Mock/deterministic fallback.

## 8. Resize coalescing (normative)

1. `UiHost::set_viewport(token, metrics)` validates (active/attached states per
   002), replaces stored metrics, marks `viewport_notification_pending`, and
   returns **without running app callbacks**.
2. The pending notification is delivered during the next `UiHost::pump` (or
   `flush_viewport_notification()` for host glue on an idle frame), as exactly
   one `UiEvent::WindowResized` for the *latest* metrics — intermediate values
   are discarded, never queued.
3. N back-to-back `set_viewport` calls deliver 1 notification (Mock fixture F5).
4. The notification path runs the standard pipeline (002 §6): `pre_dispatch`
   layout recompute → registered callbacks → `Application::update`.
5. `viewport()` always returns the latest metrics immediately after
   `set_viewport`, even before the notification is delivered.

## 9. Canvas coordinate mapping

- `UiEvent::PointerDown/PointerMove/PointerUp { x, y }` remain logical f32 in
  **widget-local top-left** coordinates (D8); mobile backends convert native
  pixel coordinates with `to_logical` (R2) at the backend boundary. Existing
  desktop semantics and every pointer consumer are unchanged.
- `CanvasRect { x, y, width, height }` and `CanvasScene` geometry remain integer
  logical units; canvas raster scale (if any) is a renderer concern behind the
  backend, using `scale_factor` for crispness.
- The safe-area origin (D4) is not part of canvas coordinates: canvases are
  widget-local; the root offset is applied by the backend when positioning the
  layout root.
- Touch normalization (multi-touch, gestures) is out of scope here — MOB-C11 and
  B-110's expansion profiles own it.

## 10. Minimum sizes

- Authored sizes: unchanged validation (`set_size` rejects non-positive values);
  runtime clamp to ≥ 1 physical pixel (R4).
- `MIN_TOUCH_TARGET = 44.0` logical: documented guideline for interactive
  controls (Android 48dp / iOS 44pt; under D2 these are directly comparable).
  Not enforced in v1 layout; the mobile conformance manifest (B-143) may add a
  scenario that flags smaller interactive targets in examples.
- `layout_size_i32` never returns negative space (R5); a fully occluded surface
  lays out at 0×0 and widgets remain in the graph (they simply get no space).

## 11. Pure-Rust fixtures (`src/mobile/viewport.rs` `#[cfg(test)]`, default features)

| Fixture | Input | Expected |
|---|---|---|
| V1 — 1× desktop-like | `size 800×600`, `scale 1.0`, no insets | `physical_size == (800, 600)`; `to_physical(10.4) == 10`; `layout_size == 800×600` |
| V2 — 1.25× fractional | `scale 1.25`: `to_physical(10.0) == 13` (12.5 rounds half away from zero); `to_physical(390.4) == 488` (exactly 488.0); `to_physical(0.2) == 0` (0.25 → 0; coordinates may legitimately round to 0, R4's ≥ 1 px clamp applies only where a native size is required) |
| V3 — 2× portrait phone | `size 390×844`, `scale 2.0`, safe `top 47 / bottom 34`, no keyboard | `physical_size == (780, 1688)`; `layout_size == 390×763`; `layout_origin == (0, 47)` |
| V4 — landscape with side safe areas | `size 844×390`, safe `left 47 / right 47 / bottom 21` | `layout_size == 750×369`; `orientation` host-provided (fallback `from_size` → Landscape) |
| V5 — fractional device bounds | `size 390.666×844.333`, `scale 3.0`, safe physical `(141, 102)` → logical `47.0 / 34.0` | `physical_size == (1172, 2533)`; `layout_size.height == 844.333 − 81.0`; `layout_size_i32 == (390, 763)` (floor) |
| V6 — keyboard appearance/disappearance | V3 + keyboard `{ visible: true, height: 336 }`, then `{ visible: false, height: 0 }` | layout height 763 → 427 → 763 exactly (no drift; pure functions) |
| V7 — rounding idempotence (no oscillation) | for `scale ∈ {0.5, 1.0, 1.25, 1.5, 2.0, 2.75, 3.0}` and `v` on a fractional grid: `to_physical` is idempotent under re-application and `to_logical(to_physical(v))` respects the `0.5/scale` bound (R3) | exact equality assertions per table row |
| V8 — size-class fallback | widths `{390, 599.9, 600, 800}` at `v = Compact/Compact/Regular/Regular` | `SizeClasses::from_logical` per D7 threshold, inclusive at 600 |
| V9 — validation | `scale_factor` of `0`, `-1.0`, `NaN`, `∞`; negative inset; `visible == false` with `height > 0` | `ViewportMetrics::new` returns `Err` (`GuiError::Backend` payload naming the field) |
| V10 — coalescing (with 002 F-fixtures) | three `set_viewport` calls between two `pump`s | exactly one `WindowResized`, carrying the latest metrics; `viewport()` reflects the newest immediately |

V1–V9 are pure functions over `ViewportMetrics` with no backend; V10 is a
`MockMobileHost` fixture (B-140) and is listed here to keep the expectation
registry in one place.

## 12. Open questions

| # | Question | Owner |
|---|---|---|
| OQ-1 | Should the keyboard policy be switchable (resize vs overlay) per root, or stay fixed (resize) in v1? | B-141/B-142 |
| OQ-2 | Is `Insets` order (top/right/bottom/left) also the ABI order? (B-139 must mirror it exactly.) | B-139 |
| OQ-3 | Should `WindowResized` on mobile carry the metrics generation/coalescing counter for tests, or stay byte-identical to the desktop variant? (Chosen: identical; tests use `diagnostics`.) | B-140 |
| OQ-4 | Device-profile table (which density buckets, safe-area expectations) — capability fixtures or viewport fixtures? | B-143 |
| OQ-5 | Multi-window/split-screen (two roots, per-root metrics) — deferred; single-viewport assumption recorded. | B-117 |

## 13. Cross-dependencies

- **002**: `HostAttached(ViewportMetrics)` and `set_viewport` are the only ways
  metrics enter the host; §8's coalescing contract is consumed by F5/V10.
- **003**: `MobileHostBackend::host_attach` takes `&ViewportMetrics`; backends
  derive native values exclusively through `to_physical`.
- **005**: device-profile queries may surface orientation/size-class reasons for
  unsupported behavior; capability fixtures snapshot metrics.
- **B-140**: implements V10 and the 002 F-fixtures that reference metrics.
- **B-141/B-142**: own where `DisplayMetrics`/`UIScreen` values are converted
  into `ViewportMetrics` (including insets import, R2/R6).
- **B-143**: maps MOB-C03 scenarios to these fixtures.
- **Desktop:** `DisplayInfo`/`DisplayRect` behavior unchanged; `WindowResized`
  semantics on desktop unchanged.
