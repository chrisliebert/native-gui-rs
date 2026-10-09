# CAP-008 contract: extended window capabilities

- **Backlog row:** B-161 (CAP-008), lane L5 (cap-design) of the 2026-09-25 wave-4 dispatch.
- **Status:** **shared/Mock foundation landed 2026-10-07 (B-1026); native
  implementation remains B-1046 under B-573.** `windowing.rs` exports the
  options/capability vocabulary; `Ui` validates options and Mock simulates
  popup lifecycle and nonblocking splash/effect records. Configure splash
  through `WindowRole::Splash` and `Ui::show`, not a separate `show_splash`.
  Native flags remain false. Section 2 is the historical design audit.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`popup`, `splash`, `shaped`; summary rows at
  lines 94-96 and detail rows at lines 167/179/182), `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`,
  `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/async_ui.rs`,
  `crates/native-gui-mock/src/lib.rs` (TEST-006/B-520 modal-loop machinery), `docs/backlog.md`
  (B-161, B-158, B-149, B-153, B-162, B-163, B-269, B-520).

## 1. Problem statement

The wxWidgets `popup`, `splash`, and `shaped` samples cover three families of window behaviour
that the current portable window model cannot express:

- **anchored transient popups** - a window placed relative to another widget or the pointer,
  owning transient-for the parent, dismissed by focus loss (placement, ownership, focus
  dismissal);
- **undecorated / always-on-top splash windows** - borderless, topmost, shown during startup
  while initialization runs, with a non-blocking startup contract;
- **shaped / translucent windows and show/hide effects** - non-rectangular or translucent
  surfaces and animated show/hide, which platforms support unevenly.

The row's acceptance criteria are explicit: a **per-capability support matrix with no silent
approximation**, with **popup focus/accessibility** and **splash non-blocking startup** as
acceptance criteria, and typed errors wherever a backend cannot honour a capability.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Window widget + lifecycle | `WidgetKind::Window` (title comes from the create text), `Ui::{create, show, hide, remove, set_enabled}`, `Backend::{show, hide, remove, set_enabled}` | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` |
| Geometry | `Ui::{set_position, set_size}`, `WindowResized`, `Ui::on_window_resize`, `Ui::set_layout_root` | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs` |
| Focus | `Ui::{focus, focused, focus_order, focus_next, focus_previous, set_focusable}`, `Backend::set_focus`/`set_focusable`, `crates/native-gui-core/src/focus.rs` (`default_focusable`, `is_focusable`), `UiEvent::FocusChanged` | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/events.rs` |
| Close semantics | `Ui::set_close_guard`, `UiEvent::CloseRequested`, `UiEvent::WindowClosed`, `Ui::on_window_close`, `Backend::window_callback` plumbing | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs` |
| Menus (not popups) | `Ui::attach_menu_to_window`, `Ui::attach_context_menu` (native context menus; Win32 `TrackPopupMenu`, GTK gesture-popover, Cocoa menu bridge) | `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` |
| Modal dialogs | `Ui::show_confirm_dialog` + `UiEvent::DialogResponse`; pickers (`FileChooserDialog`, `ColorDialog`, `FontDialog`) | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/pickers.rs` |
| Nested-loop semantics | `ModalLoopOutcome`, `Ui::run_modal_loop` (Mock; B-520) models the re-entrant pump behind `MessageBoxW` and OS drag sessions; Mock `modal_loop_depth()`/`modal_loop_open()` | `crates/native-gui-mock/src/lib.rs` |
| Async readiness substrate | `UiProxy`, `TaskEvent`, `Ui::{task_proxy, drain_task_commands}`, `Backend::wake_handle` (B-149) | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` |
| Capability reporting precedent | `DisplayCapabilities`/`DisplayInfo` (B-158), `ArtCapabilities`, `GuiError::UnsupportedCapability(String)` with identifiers like `"display_metrics"`, `"image_fit_none"`, `"toolbar_vertical"`, `"scroll_anchor"` | `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/error.rs` |

**Gaps this contract closes (none of these exist):** anchored popup placement; transient
ownership between windows; focus-loss dismissal; undecorated windows; always-on-top stacking;
window-level translucency; rounded/region shapes; show/hide effects; splash startup readiness
semantics; any runtime `WindowCapabilities` report. There is also **no public widget-bounds
query** today - popup placement must be resolved backend-side from the anchor widget id (GTK
`compute_bounds` and Win32 `GetWindowRect` are available in-backend), unless a `Ui::widget_rect`
query is added (see section 10).

## 3. Contract vocabulary (proposed - validated at implementation)

Shared vocabulary in a new portable module (proposal: `src/windowing.rs`, mirroring
`crates/native-gui-core/src/displays.rs`; the exact module name is an implementation-phase decision):

```rust
pub struct WindowCapabilities {          // honest per-backend report; defaults all-false
    pub anchored_popups: bool,
    pub popup_focus_dismissal: bool,
    pub transient_ownership: bool,
    pub undecorated: bool,
    pub always_on_top: bool,
    pub uniform_translucency: bool,
    pub shape_rounded: bool,
    pub shape_region: bool,
    pub show_fade: bool,
    pub show_slide: bool,
}

pub enum WindowRole { Normal, Popup, Splash }
pub enum Stacking { Normal, AlwaysOnTop }
pub enum WindowFocusPolicy { Take, NoTake }
pub enum AnchorEdge { Below, Above, LeftOf, RightOf, Pointer }
pub enum WindowPlacement {
    Screen { x: i32, y: i32 },
    Anchored { widget_id: WidgetId, edge: AnchorEdge, offset: (i32, i32) },
}
pub enum WindowShape { Rect, Rounded { radius: i32 }, }   // v0; regions are gated beyond it
pub enum ShowEffect { None, Fade { duration_ms: u32 }, Slide { edge: AnchorEdge, duration_ms: u32 }, }

pub struct WindowOptions {               // set through Ui::set_window_options
    pub role: WindowRole,
    pub transient_for: Option<WidgetId>, // must be an existing WidgetKind::Window
    pub placement: WindowPlacement,
    pub decorations: bool,
    pub stacking: Stacking,
    pub focus: WindowFocusPolicy,
    pub dismiss_on_focus_loss: bool,     // popups only; refused otherwise
    pub opacity: f32,                    // 1.0 = opaque; < 1.0 needs uniform_translucency
    pub shape: WindowShape,
    pub show_effect: ShowEffect,
    pub hide_effect: ShowEffect,
}
```

**Backend/Ui additions (design level):** `Backend::window_capabilities() ->
WindowCapabilities` (default `none()`, like `DisplayCapabilities`), `Backend::set_window_options(
WidgetId, &WindowOptions)` + `Backend::dismiss_popup(WidgetId)` and their `Ui::set_window_options`
/ `Ui::dismiss_popup` wrappers. Every method repeats the `WidgetKind::Window` kind guard (the
existing `ensure_window` pattern) and validates option legality before touching the backend.

**Event:** `UiEvent::PopupDismissed { widget_id: WidgetId, reason: PopupDismissReason }` with
`PopupDismissReason { FocusLost, Escape, OwnerClosed, Replaced }`. Exactly one dismissal event
per popup session (the discipline already used by the completion-popup contract in
`crates/native-gui-core/src/events.rs`: at most one event per popup session). App-initiated `Ui::hide`/`remove` stay
silent, consistent with today's `hide` semantics; only user/OS-initiated dismissal hides the
popup, reports the reason, and lets the app react (refresh anchors, restore selection, ...).

**Typed unsupported-capability identifiers** (the `UnsupportedCapability(String)` style used by
`image_fit_none` / `toolbar_vertical`):

| Identifier | Refused operation |
|---|---|
| `window_popup` | anchored popup role on a backend without `anchored_popups` |
| `window_popup_focus_dismiss` | `dismiss_on_focus_loss` without `popup_focus_dismissal` |
| `window_transient` | `transient_for` without `transient_ownership` |
| `window_undecorated` | `decorations = false` without `undecorated` |
| `window_always_on_top` | `Stacking::AlwaysOnTop` without `always_on_top` |
| `window_translucent` | `opacity < 1.0` without `uniform_translucency` |
| `window_shape_rounded` | `WindowShape::Rounded` without `shape_rounded` |
| `window_show_fade` / `window_show_slide` | effects without `show_fade` / `show_slide` |
| `window_splash` | `WindowRole::Splash` on a backend that cannot honour its required combination |

`WindowRole::Splash` is a composite: it requires `decorations = false` + `Stacking::AlwaysOnTop`
and refuses with `window_splash` unless the backend reports both, plus the focus-policy override
in section 4.2.

## 4. Capability specifications

### 4.1 Anchored transient popups

- **Construction:** `create(WidgetKind::Window, ...)` + `set_window_options { role: Popup,
  transient_for: Some(owner), placement: Anchored { .. }, focus, dismiss_on_focus_loss }`,
  shown via `Ui::show`. Context menus (`attach_context_menu`) remain the right tool for menus;
  CAP-008 popups are for non-menu transient surfaces (command palettes, date popovers, inline
  inspectors).
- **Placement rules (normative):**
  1. anchor geometry (the anchor widget's screen rect) is resolved **backend-side** from the
     widget id; the placement math runs in logical units on the anchor's display;
  2. the popup is positioned on the anchor display's **work area** (`DisplayInfo.work_area`,
     B-158); it flips to the opposite edge when the preferred edge cannot fit and clamps to the
     work area otherwise;
  3. `AnchorEdge::Pointer` places at the last pointer position (pointer-anchored menus);
  4. on `DisplayChanged` or `WindowResized` of the owner, the backend re-clamps; a persistent
     re-anchor contract beyond that is **out of v0** (see section 10).
- **Ownership:** a popup must name an existing `WidgetKind::Window` as `transient_for`; orphan
  popups are refused with the existing widget/kind error (`WidgetNotFound` / backend error).
  Closing the owner first hides the popup and reports `PopupDismissed { OwnerClosed }` **before**
  the owner's `WindowClosed` event. A popup is never left as an orphan top-level window.
- **Focus + dismissal (acceptance-critical):**
  - default `WindowFocusPolicy::Take` so keyboard users can reach popup content; `NoTake` is the
    explicit opt-out for non-interactive surfaces;
  - focus moving to another window (or the owner) hides the popup and reports `FocusLost`;
    Escape reports `Escape`; closing the owner reports `OwnerClosed`; an app that re-shows the
    same popup for a new session after a dismissal does not double-report the old session;
  - **no input grab / modality in v0** - modal flows stay with `show_confirm_dialog` and the
    pickers. A modal popup would reintroduce grab semantics the contract explicitly avoids;
  - accessibility: the popup participates in `focus_order()` as a top-level window; its widgets
    keep `set_accessible_name` semantics; Win32 maps popups to `WS_POPUP | WS_EX_TOOLWINDOW`
    (no taskbar/Alt-Tab entry), GTK to a transient-for window without decorations, Cocoa to a
    child window with transient collection behaviour. **Evidence lanes:** GTK AT-SPI and Cocoa
    NSAccessibility evidence stays with the existing B-205/B-207 accessibility rows; this
    contract only guarantees the API shape the evidence lanes test.

### 4.2 Undecorated + always-on-top splash with startup readiness

- **Construction:** `role: Splash` requires `decorations = false` and
  `Stacking::AlwaysOnTop` (composite capability `window_splash`). Splashes are shown with
  `Ui::show` like any window; `focus: NoTake` is the recommended default so a splash never
  steals keyboard focus from startup work.
- **Startup readiness (acceptance-critical).** The readiness contract is about the **event
  loop**, not a new timer API:
  1. `Ui::show` for a splash must **never** enter a modal or nested pump - Mock asserts
     `modal_loop_depth() == 0` after `show`, and the native backends' show paths must not call
     their modal machinery (the B-520 nested-loop driver in `crates/native-gui-mock/src/lib.rs` is the model
     of what must NOT happen);
  2. readiness sources are (a) synchronous work completed before the main loop starts, or
     (b) background work reported through the existing `UiProxy`/`TaskEvent` machinery (B-149) -
     the app hides/removes the splash and shows the main window from its event handler;
  3. hiding or removing the splash from any handler is safe (existing `hide`/`remove`
     guarantees), and a splash is never required to keep the loop alive: `run_until_closed`
     semantics are unchanged;
  4. a splash that cannot be dismissed before readiness (e.g. a hung init) must leave the app
     free to close it: the splash is not a close guard and must not intercept `CloseRequested`
     unless the app opts in with `set_close_guard` itself.
- **Always-on-top scope:** topmost above normal application windows on the same display;
  `Stacking::Normal` must restore the previous level. Backends where topmost is a no-op report
  `window_always_on_top` instead of pretending.

### 4.3 Shaped / translucent support matrix

Three levels are contract-relevant; **v0 implements L1 and L2, L3 (arbitrary regions) is gated
beyond v0**:

| Level | Meaning | v0 target |
|---|---|---|
| L1 uniform translucency | whole-window alpha (`opacity`) | yes, per capability `uniform_translucency` |
| L2 rounded corners | `WindowShape::Rounded` | yes, per capability `shape_rounded` |
| L3 arbitrary region/custom shape | non-elliptical masks, per-pixel alpha | **no** - typed refusal |

Intended mechanisms (each **verified during implementation before the capability flag may be
set** - the flag must not be raised on hope):

- **Win32:** L1 `WS_EX_LAYERED` + `SetLayeredWindowAttributes`; L2 `SetWindowRgn` with a rounded
  rectangle region (re-apply on resize); L3 would require `UpdateLayeredWindow` per-pixel
  plumbing - deferred.
- **GTK4 (0.11.4):** GTK4 has no window-shape API; the honest target is L1 via the window
  widget's opacity/CSS and L2 **only if** a verified mechanism exists (e.g. transparent CSS
  background + corner-radius on a borderless window, compositor permitting). If verification
  fails, the capability flags stay false and both setters return `window_translucent` /
  `window_shape_rounded`. **No silent approximation** - a transparent rectangle is not "shaped".
- **Cocoa:** L1 `setOpaque(false)` + alpha background; L2 via layer-backed `cornerRadius` on a
  borderless window (compile-verified on the cross lane; runtime evidence Mac-gated like the
  rest of the Cocoa row set).
- **Mock:** the fixture supports all levels so downstream app code and tests can exercise the
  full surface deterministically, including forced-refusal modes for every capability flag.

### 4.4 Show/hide effects

- `ShowEffect`/`hide_effect` are set through options; `show`/`hide` **start** the effect and
  return immediately - an effect must never delay the call or change event ordering.
- Effect handling respects the OS animation policy (e.g. Win32 `AnimateWindow` honours the
  system animation settings; Cocoa window animations respect the window's animator). A
  platform that supports the effect but has animations disabled by the user degrades to no
  effect **silently by OS contract** - this is the one sanctioned degradation and must be
  documented in the capability note.
- A backend that cannot run the effect at all reports `window_show_fade` / `window_show_slide`
  at set time. No effect-completed event exists in v0; if completion callbacks are ever needed,
  they depend on the timer contract of **B-163 (CAP-010)** and are a follow-up - CAP-008 must
  not grow a private timer API.

## 5. Per-backend support matrix (targets, not evidence)

`T` = implementation target (capability flag only after verified evidence), `G` = typed gate
(planned refusal identifier), `-` = structurally unavailable in v0 (always gated).

| Capability | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| anchored popups + placement | T | T | T | T (compile lane; runtime Mac-gated) |
| popup focus dismissal | T | T | T | T (compile lane; runtime Mac-gated) |
| transient ownership | T | T | T | T |
| undecorated | T | T | T | T |
| always-on-top | T | T | T | T |
| splash role (composite) | T | T | T | T |
| L1 uniform translucency | T | T | T **verify** | T **verify** |
| L2 rounded corners | T | T | G (verify first) | T **verify** |
| L3 regions | - | - | - | - |
| fade / slide effects | T (recorded fixture) | T (fade = `AnimateWindow`) | G (verify first) | T **verify** |

Evidence rules: a `T` becomes "supported" only with the lane evidence required by the test
matrix - Mock tests for every path, Win32 runtime evidence on the Windows host, GTK runtime
evidence under Xvfb in WSL, Cocoa cross-compile evidence here plus runtime evidence on the Mac
lanes (the same split the other Cocoa rows use). Until then, the backend reports the capability
as false and the setter returns the typed identifier.

## 6. Honesty rules and error contract

1. **No silent approximation.** Every option either applies exactly, or is refused with the
   identifier from section 3 at set time. `WindowCapabilities` is the single source of truth a
   caller can query before setting options.
2. **Mock-first.** The Mock backend implements the full semantic reference first, including a
   fixture for every capability flag and for each dismissal reason; native backends may then
   diverge only by honest gating.
3. **Kind guards everywhere.** All setters validate `WidgetKind::Window` before anything else
   (the `ensure_window` pattern) and honour the existing `WidgetError`/`GuiError` shapes.
4. **Deterministic teardown.** Removing a window removes its options; a dismissed popup leaves
   no pending events; `WindowClosed` for an owner is preceded by its popups'
   `PopupDismissed` events.
5. **Docs parity.** `docs/reference/widget-reference.md` gains a window-capabilities section and the
   support matrix once implemented; the book chapter on windows is updated through the
   book-update skill when the implementation lands (not by this design row).

## 7. Implementation plan (Mock first)

- **Phase 1 - vocabulary + Mock (foundation, no OS code):** new portable module
  (`src/windowing.rs` proposal) with `WindowCapabilities`/`WindowOptions`/enums;
  `Backend::window_capabilities()` default `none()`; `Ui::set_window_options` + validation;
  `UiEvent::PopupDismissed`; Mock fixture (`set_window_capabilities`, dismissal injection,
  show/hide effect log) + unit/functional tests for every identifier and every dismissal
  reason. Exit: `cargo test` green, Mock matrix complete.
- **Phase 2 - Win32:** options application (`WS_POPUP`, `WS_EX_TOOLWINDOW`,
  `WS_EX_LAYERED` + `SetLayeredWindowAttributes`, `SetWindowRgn`, `SetWindowPos(HWND_TOPMOST)`,
  `AnimateWindow`), focus-dismiss bridge, runtime evidence on this host. Exit: Windows lane
  tests + example smoke.
- **Phase 3 - GTK4:** transient/undecorated/topmost application, verified L1/L2 mechanisms
  (gate what fails), focus-dismiss bridge; WSL/Xvfb evidence.
- **Phase 4 - Cocoa:** AppKit mapping (child window, level, style mask, alpha, corner radius),
  compile-verified on the cross lane, runtime evidence queued for the Mac lanes.
- **Phase 5 - examples + docs:** a window-capabilities example pair (native + headless) under
  the app-example conventions, `docs/reference/widget-reference.md`, README widget table if a new
  capability surface is user-facing, capture needs recorded for the L6 capture lane (captures
  themselves belong to that lane).
- Each phase may be delivered by the implementation row(s) as they are scheduled; the Mock
  phase is the merge gate for everything after it.

## 8. Acceptance criteria (traceable to B-161)

1. **Per-capability support matrix, no silent approximation:** `WindowCapabilities` is
   queryable per backend; every unsupported setter returns its typed identifier (table in
   section 3); Mock tests prove one refusal per identifier; the section 5 matrix is updated to
   evidence statuses as lanes land.
2. **Popup focus + accessibility:** dismissal reasons `FocusLost` / `Escape` / `OwnerClosed` /
   `Replaced` each have a Mock test; popups are keyboard-reachable (`WindowFocusPolicy::Take`)
   and appear in `focus_order()`; owner-close ordering (popup event before owner
   `WindowClosed`) is asserted.
3. **Splash non-blocking startup:** `Ui::show` on a splash never opens a modal loop (Mock
   asserts `modal_loop_depth() == 0`); the documented readiness flow uses `UiProxy`/`TaskEvent`
   (B-149); hide/remove from a handler is safe and `run_until_closed` semantics are unchanged.

## 9. Boundaries (explicitly out of scope)

- Modal input grabs, modal popups, and any new confirm-dialog surface (existing
  `show_confirm_dialog` / pickers stand).
- Window-state persistence across runs (B-269) and taskbar/tray integration (B-160).
- Drag preview images / drag sessions (B-162) and OS drag pumps beyond the B-520 Mock model.
- Timers, transitions, and animated images (B-163) - CAP-008 contributes no timing API.
- Per-pixel alpha / arbitrary region windows (L3), OS backdrop materials (Mica/Acrylic/
  vibrancy), fullscreen/immersive modes, multi-window taskbar grouping.
- A public `Ui::widget_rect` query (needed only if a future re-anchor contract wants it; see
  below).

## 10. Open questions and risks

1. **GTK4 L1/L2 verification** is the biggest unknown; the contract is deliberately shaped so a
   failed verification degrades to typed gates, not to fake support.
2. **Re-anchoring** a popup while the owner moves/resizes: v0 re-clamps on
   `WindowResized`/`DisplayChanged`; a continuous re-anchor (and any `widget_rect` query it
   implies) is a follow-up candidate to file only if adopter code needs it.
3. **Effect completion callbacks** (if any) must route through B-163's timer contract; the
   dependency is recorded here so neither row grows a duplicate timing surface.
4. **Reused popup windows:** apps may keep one popup window and re-show it; the "one dismissal
   event per session" rule must be implemented carefully in the Win32 focus path (compile-time
   logic is easy, runtime focus churn is the risk) - the Windows lane owns runtime evidence.
