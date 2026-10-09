# CAP-007 contract: tray, taskbar, and notification services

- **Backlog row:** B-160 (CAP-007), lane L3 (cap-contracts-a) of the 2026-09-25 wave-5 dispatch.
- **Status:** **design contract landed 2026-09-25 - implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the wave-5 L3 lane scope (the row's hygiene note asked for a doc-first capability contract;
  the roadmaps belong to other lanes this wave). No API named here exists in `src/` yet unless
  section 2 says it does.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`taskbar`, `taskbarbutton`, `sound`;
  summary row at line 93 and detail rows at lines 181/189/190), `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`,
  `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-core/src/menus.rs`, `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/artprov.rs`,
  `crates/native-gui-core/src/displays.rs`, `crates/native-gui-mock/src/lib.rs`, `docs/backlog.md` (B-160, B-159, B-158, B-149,
  B-161, B-163).

## 1. Problem statement

The wxWidgets `taskbar`, `taskbarbutton`, and `sound` samples cover four families of
desktop-service behaviour that the current portable model cannot express:

- **system tray / taskbar icon** - a persistent icon in the OS notification area with a tooltip,
  an optional context menu, click events, and a lifecycle owned by the `Ui` instance (not the
  widget tree);
- **native notifications** - OS-level notifications (toast / banner) with title, body, optional
  icon, urgency, and optional action buttons, delivered outside the app's own windows;
- **notification sound** - a small optional capability to play a system sound (beep / named
  sound) as a notification cue;
- **Windows taskbar progress / thumb buttons** - a capability-gated Windows extension that paints
  a progress bar, overlay icon, or thumb buttons on the app's taskbar button.

The row's acceptance criteria are explicit: **headless Mock semantics and lifecycle ownership**,
with the Windows taskbar progress/thumb buttons kept as an **explicit Windows capability
extension, not a baseline promise**. The entry condition names the two things the design must
settle before any backend work: (a) what the Mock models deterministically, and (b) who owns the
tray/notification lifecycle and how it tears down.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Window widget + lifecycle | `WidgetKind::Window`, `Ui::{create, show, hide, remove, set_enabled}` | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` |
| Menus (reused by tray) | `MenuId`, `MenuItemId`, `Ui::attach_menu_to_window`, `Ui::attach_context_menu`, `UiEvent::MenuItemSelected` | `crates/native-gui-core/src/menus.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs` |
| Image rasters (reused by tray/notifications) | `StockIcon` (RGBA8 raster), `ArtCapabilities`, `WidgetKind::Image` | `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/widgets.rs` |
| Async readiness substrate | `UiProxy`, `TaskEvent`, `Ui::{task_proxy, drain_task_commands}` (B-149) | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` |
| Capability reporting precedent | `DisplayCapabilities`/`DisplayInfo` (B-158), `ArtCapabilities`, `GuiError::UnsupportedCapability(String)` with identifiers like `"display_metrics"`, `"image_fit_none"`, `"toolbar_vertical"` | `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/error.rs` |
| Error contract | `GuiError::{WidgetNotFound, UnsupportedWidget, UnsupportedCapability, Backend, ResourceExhausted}` | `crates/native-gui-core/src/error.rs` |

**Gaps this contract closes (none of these exist):** a system tray icon; a tray context menu;
tray click events; native OS notifications; a notification-sound capability; Windows taskbar
progress/overlay/thumb buttons; any runtime `TrayCapabilities`/`TaskbarCapabilities` report. A
grep of `src/` for `tray|taskbar|notification|notify|balloon|toast|sound|audio|beep` finds only
unrelated hits (GTK `connect_notify` scale-factor callbacks, Win32 `WM_NOTIFY`/`TPM_NONOTIFY`
message constants, the `LBS_NOTIFY` list style, the `SS_NOTIFY` static style, and the Mock's
"sound" comment about its flat FIFO pump) - **no tray, taskbar, notification, or sound API exists
in `src/` or `apps/native-gui-examples/examples/`**.

## 3. Contract vocabulary (proposed - validated at implementation)

Shared vocabulary in a new portable module (proposal: `src/tray.rs`, mirroring
`crates/native-gui-core/src/displays.rs`; the exact module name is an implementation-phase decision):

```rust
pub struct TrayCapabilities {           // honest per-backend report; defaults all-false
    pub tray_icon: bool,
    pub tray_menu: bool,
    pub tray_click_events: bool,
    pub notifications: bool,
    pub notification_sound: bool,
}

pub struct TaskbarCapabilities {        // Windows-only extension; defaults all-false
    pub progress: bool,
    pub overlay: bool,
    pub thumbs: bool,
}

pub enum TrayIcon {
    /// Reference to an existing `WidgetKind::Image` widget.
    Widget(WidgetId),
    /// An inline RGBA8 raster (row-major, straight alpha; like `StockIcon::pixels`).
    Rgba { width: u32, height: u32, pixels: Vec<u8> },
}

pub struct TrayIconSpec {
    pub icon: TrayIcon,
    pub tooltip: String,
    pub menu: Option<MenuId>,           // must be an existing menu
    pub visible: bool,
}

pub enum NotificationUrgency { Low, Normal, High, Critical }

pub struct NotificationAction {
    pub id: u64,
    pub label: String,
}

pub struct NotificationSpec {
    pub title: String,
    pub body: String,
    pub icon: Option<TrayIcon>,
    pub urgency: NotificationUrgency,
    pub timeout_ms: Option<u32>,
    pub actions: Vec<NotificationAction>,
}

pub struct NotificationId(pub u64);

pub enum SoundKind {
    SystemBeep,
    Asterisk,
    Question,
    Exclamation,
    Hand,
    /// A platform-named system sound (e.g. a Windows system-event name).
    Named(String),
}

pub enum TaskbarProgress {
    None,
    Progress { value: f64 },            // 0.0..=1.0
    Indeterminate,
    Error,
    Paused,
}

pub struct ThumbButton {
    pub id: u64,
    pub label: String,
    pub icon: Option<TrayIcon>,
    pub enabled: bool,
}
```

**Backend/Ui additions (design level):** `Backend::tray_capabilities() -> TrayCapabilities` and
`Backend::taskbar_capabilities() -> TaskbarCapabilities` (both default `none()`, like
`DisplayCapabilities`), plus:

- `Ui::set_tray_icon(&TrayIconSpec)` / `Ui::remove_tray_icon()` - create/update/destroy the
  app's single tray icon;
- `Ui::show_notification(&NotificationSpec) -> GuiResult<NotificationId>` - fire a native
  notification;
- `Ui::play_notification_sound(SoundKind)` - play a system sound;
- `Ui::set_taskbar_progress(WidgetId, TaskbarProgress)` - set the window's taskbar progress
  state;
- `Ui::set_taskbar_overlay(WidgetId, Option<&TrayIcon>)` - set/clear the window's taskbar
  overlay icon;
- `Ui::set_taskbar_thumbs(WidgetId, Vec<ThumbButton>)` - set the window's taskbar thumb buttons.

Every method repeats the relevant kind guard (taskbar methods require `WidgetKind::Window`, the
`ensure_window` pattern) and validates spec legality before touching the backend. The tray icon
is **not** a widget: it has no `WidgetId` and is not in the widget tree; it is a service-level
resource owned by the `Ui` instance (section 4.1).

**Events:**

- `UiEvent::TrayClicked { kind: TrayClickKind }` with `TrayClickKind { Left, Right, DoubleLeft }`
  - user interaction with the tray icon (right-click conventionally opens the menu; the menu
  itself reports through the existing `UiEvent::MenuItemSelected`).
- `UiEvent::NotificationActivated { id: NotificationId, action: Option<u64> }` - the user
  activated the notification (or one of its action buttons; `action` is the
  `NotificationAction::id` when a button was pressed).
- `UiEvent::TaskbarThumbClicked { button_id: u64 }` - a taskbar thumb button was clicked
  (Windows-only).

**Typed unsupported-capability identifiers** (the `UnsupportedCapability(String)` style used by
`image_fit_none` / `toolbar_vertical`):

| Identifier | Refused operation |
|---|---|
| `tray_icon` | `set_tray_icon` on a backend without `tray_icon` |
| `tray_menu` | a `TrayIconSpec` with `menu: Some(..)` without `tray_menu` |
| `notifications` | `show_notification` without `notifications` |
| `notification_sound` | `play_notification_sound` without `notification_sound` |
| `taskbar_progress` | `set_taskbar_progress` without `taskbar_progress` |
| `taskbar_overlay` | `set_taskbar_overlay` without `taskbar_overlay` |
| `taskbar_thumbs` | `set_taskbar_thumbs` without `taskbar_thumbs` |

`tray_click_events` is not a refusal identifier: when false, the tray icon still works but no
`TrayClicked` events are delivered (the backend reports the flag so callers can degrade).

## 4. Capability specifications

### 4.1 System tray icon + menu + lifecycle (acceptance-critical: lifecycle ownership)

- **Construction:** `Ui::set_tray_icon(&TrayIconSpec { icon, tooltip, menu, visible })`. The
  `Ui` instance owns **exactly one** tray icon; calling `set_tray_icon` again updates the
  existing icon (icon/tooltip/menu/visibility) rather than creating a second.
  `Ui::remove_tray_icon()` destroys it.
- **Not a widget.** The tray icon has no `WidgetId`, is not returned by `widget_count()`, and is
  not in the layout tree. It is a service-level resource, like the display enumeration in B-158.
  This is the core of the row's "lifecycle ownership" entry condition: the `Ui` instance is the
  single owner.
- **Menu:** `menu: Some(menu_id)` must name an existing menu (the same `MenuId` space as
  `attach_menu_to_window` / `attach_context_menu`). Right-click (or the platform's "open menu"
  gesture) shows it; selections report through the existing `UiEvent::MenuItemSelected`. A menu
  id that does not exist is refused with the existing widget/menu error.
- **Click events:** when `tray_click_events` is true, user clicks report
  `UiEvent::TrayClicked`. The convention is: left-click = app-defined primary action,
  right-click = open the menu, double-left = app-defined. The backend must not synthesize a
  `TrayClicked` for the menu-open gesture itself (the menu's own `MenuItemSelected` is the
  report).
- **Lifecycle + deterministic teardown (acceptance-critical):**
  1. the tray icon is created lazily on the first `set_tray_icon` and destroyed on
     `remove_tray_icon` or on `Ui` teardown;
  2. `Ui` teardown **always** removes the tray icon first, before windows, so no orphaned OS
     tray icon survives a dropped `Ui` (the same discipline as the B-520 modal-loop teardown in
     `crates/native-gui-mock/src/lib.rs`);
  3. a tray icon that fails to register with the OS (e.g. the notification area is full) reports
     `ResourceExhausted { operation: "tray_icon", .. }` and leaves no half-registered icon;
  4. removing the icon clears any pending `TrayClicked` events for it (no event names a removed
     icon).
- **Icon source:** `TrayIcon::Widget(id)` resolves the raster from an existing
  `WidgetKind::Image`; `TrayIcon::Rgba { .. }` is an inline raster. The backend scales to the OS
  notification-area size (DPI-aware); a raster that is too small to be legible is a caller error,
  not a backend approximation.

### 4.2 Native notifications

- **Construction:** `Ui::show_notification(&NotificationSpec) -> GuiResult<NotificationId>`. The
  call is **non-blocking**: it hands the notification to the OS and returns immediately with an
  id; it never enters a modal or nested pump (the B-520 discipline).
- **Delivery:** the OS renders the notification (toast on Windows, banner on macOS, desktop
  notification via the platform notifier on Linux). The app's own windows are not involved.
- **Activation:** when the user activates the notification (clicks it or one of its action
  buttons), the backend reports `UiEvent::NotificationActivated { id, action }` through the
  normal event queue. `action` is `None` for a body activation and `Some(action_id)` for a
  button. A notification that expires without activation reports **no** event (silence is the
  contract; there is no "expired" event in v0).
- **Urgency + timeout:** `urgency` maps to the OS priority (e.g. Windows toast priority, macOS
  `UNNotificationPriority`); `timeout_ms` maps to the OS display duration where the platform
  supports it, and is ignored (honestly) where it does not.
- **Actions:** `actions` are optional buttons (e.g. "Retry", "Open"). The platform caps the
  number of buttons; a spec with more actions than the platform supports is refused with
  `notifications` (no silent truncation).
- **No persistence in v0.** Notifications are transient; there is no notification-center history
  API. If adopters need history, it is a follow-up row.

### 4.3 Notification sound

- **Construction:** `Ui::play_notification_sound(SoundKind)`. Plays a system sound as a
  notification cue. Non-blocking where the platform is; the call returns once the sound is
  queued.
- **Scope:** this is a **small optional** capability (the wxWidgets `sound` sample is "simple
  notification audio"). It is not a general audio engine - no streaming, no mixing, no volume
  control. `SoundKind::Named` is the escape hatch for platform-named sounds; a name the platform
  does not know is refused with `notification_sound`.
- **Gating:** backends without a sound API (notably GTK4) report `notification_sound = false`
  and refuse with the identifier. No silent no-op.

### 4.4 Windows taskbar progress / overlay / thumb buttons (capability-gated extension)

This family is an **explicit Windows capability extension, not a baseline promise** (the row's
own wording). It is gated on `TaskbarCapabilities` and is `-` (structurally unavailable) on every
non-Windows backend. It is also gated on the portable tray service existing first (the row says
"after a portable taskbar service").

- **Progress:** `Ui::set_taskbar_progress(window_id, TaskbarProgress)` paints a progress bar /
  state on the window's taskbar button (Win32 `ITaskbarList3::SetProgressValue` /
  `SetProgressState`). `value` is clamped to `0.0..=1.0`; out-of-range is a caller error.
- **Overlay:** `Ui::set_taskbar_overlay(window_id, Some(icon))` sets a small overlay icon on the
  taskbar button (e.g. an unread-count badge); `None` clears it (Win32
  `ITaskbarList3::SetOverlayIcon`).
- **Thumbs:** `Ui::set_taskbar_thumbs(window_id, Vec<ThumbButton>)` sets the window's taskbar
  thumb/preview buttons (Win32 `ITaskbarList3::ThumbBarAddButtons` /
  `ThumbBarUpdateButtons`). Clicks report `UiEvent::TaskbarThumbClicked { button_id }`.
- **Kind guard:** all three require `WidgetKind::Window` (the `ensure_window` pattern); a
  non-window id is refused with `WidgetNotFound`.
- **No cross-platform promise:** GTK4 and Cocoa report `TaskbarCapabilities::none()` and refuse
  with the typed identifiers. The Mock records the calls deterministically so app code and tests
  can exercise the full surface (section 5).

## 5. Per-backend support matrix (targets, not evidence)

`T` = implementation target (capability flag only after verified evidence), `G` = typed gate
(planned refusal identifier), `-` = structurally unavailable in v0 (always gated).

| Capability | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| tray icon | T | T (`Shell_NotifyIcon`) | G (GTK4 removed `StatusIcon`) | T (`NSStatusItem`) |
| tray menu | T | T | G | T |
| tray click events | T | T | G | T |
| native notifications | T | T (toast / balloon) | T **verify** (`libnotify`) | T (`UNUserNotificationCenter`) |
| notification sound | T | T (`MessageBeep`/`PlaySoundW`) | G (no sound API) | T (`NSSound`) |
| taskbar progress | T (recorded) | T (`ITaskbarList3`) | - | - |
| taskbar overlay | T (recorded) | T | - | - |
| taskbar thumbs | T (recorded) | T | - | - |

Evidence rules: a `T` becomes "supported" only with the lane evidence required by the test
matrix - Mock tests for every path, Win32 runtime evidence on the Windows host, GTK runtime
evidence under Xvfb in WSL, Cocoa cross-compile evidence here plus runtime evidence on the Mac
lanes (the same split the other Cocoa rows use). Until then, the backend reports the capability
as false and the setter returns the typed identifier.

**GTK4 tray is the honest gap.** GTK4 removed `GtkStatusIcon` (deprecated in GTK3, gone in
GTK4), so there is no baseline GTK4 tray API. The contract's target is a typed gate
(`tray_icon` / `tray_menu` / `tray_click_events`); if a verified AppIndicator mechanism is later
adopted, the flags may be raised then - not on hope. GTK4 notifications target `libnotify` (the
`notify-rust` crate) as the mechanism, verified during implementation; if verification fails, the
flag stays false.

## 6. Honesty rules and error contract

1. **No silent approximation.** Every operation either applies exactly, or is refused with the
   identifier from section 3 at call time. `TrayCapabilities` / `TaskbarCapabilities` are the
   single source of truth a caller can query before calling.
2. **Mock-first.** The Mock backend implements the full semantic reference first, including a
   fixture for every capability flag, a recorded notification queue with activation injection, a
   sound log, and a taskbar state log; native backends may then diverge only by honest gating.
3. **Kind guards everywhere.** Taskbar setters validate `WidgetKind::Window` before anything
   else (the `ensure_window` pattern); tray/notification/sound validate spec legality (existing
   menu ids, action counts, sound names) before touching the backend.
4. **Deterministic teardown.** `Ui` teardown removes the tray icon before windows; removing the
   icon clears its pending events; a failed registration leaves no half-registered icon;
   notifications are transient and leave no state.
5. **Docs parity.** `docs/reference/widget-reference.md` gains a desktop-services section and the support
   matrix once implemented; the book chapter on platform services is updated through the
   book-update skill when the implementation lands (not by this design row).

## 7. Implementation plan (Mock first)

- **Phase 1 - vocabulary + Mock (foundation, no OS code):** new portable module (`src/tray.rs`
  proposal) with `TrayCapabilities`/`TaskbarCapabilities`/`TrayIconSpec`/`NotificationSpec`/
  `SoundKind`/`TaskbarProgress`/`ThumbButton`; `Backend::tray_capabilities()` +
  `Backend::taskbar_capabilities()` default `none()`; `Ui::set_tray_icon`/`remove_tray_icon`/
  `show_notification`/`play_notification_sound`/`set_taskbar_progress`/`set_taskbar_overlay`/
  `set_taskbar_thumbs` + validation; `UiEvent::{TrayClicked, NotificationActivated,
  TaskbarThumbClicked}`; Mock fixture (tray state, notification queue + activation injection,
  sound log, taskbar log, forced-refusal modes) + unit/functional tests for every identifier.
  Exit: `cargo test` green, Mock matrix complete.
- **Phase 2 - Win32:** `Shell_NotifyIcon` tray + menu + click bridge, toast/balloon
  notifications, `MessageBeep`/`PlaySoundW` sound, `ITaskbarList3` progress/overlay/thumbs;
  runtime evidence on this host. Exit: Windows lane tests + example smoke.
- **Phase 3 - GTK4:** `libnotify` notifications (verify), typed gates for tray + sound (GTK4 has
  no baseline tray/sound API); WSL/Xvfb evidence.
- **Phase 4 - Cocoa:** `NSStatusItem` tray + menu + click bridge, `UNUserNotificationCenter`
  notifications, `NSSound` sound; compile-verified on the cross lane, runtime evidence queued for
  the Mac lanes.
- **Phase 5 - examples + docs:** a desktop-services example pair (native + headless) under the
  app-example conventions, `docs/reference/widget-reference.md`, README if a new capability surface is
  user-facing, capture needs recorded for the capture lane.
- Each phase may be delivered by the implementation row(s) as they are scheduled; the Mock phase
  is the merge gate for everything after it.

## 8. Acceptance criteria (traceable to B-160)

1. **Headless Mock semantics:** the Mock models tray state, a recorded notification queue with
   activation injection, a sound log, and a taskbar state log deterministically; every capability
   flag has a forced-refusal mode; Mock tests prove one refusal per identifier in section 3.
2. **Lifecycle ownership:** the `Ui` instance owns exactly one tray icon; `Ui` teardown removes
   it before windows (no orphaned OS tray icon); a failed registration reports
   `ResourceExhausted` and leaves no half-registered icon; removing the icon clears its pending
   events.
3. **Windows taskbar as a gated extension:** `TaskbarCapabilities` is `none()` on GTK4/Cocoa
   (typed refusal); Win32 implements progress/overlay/thumbs via `ITaskbarList3` with runtime
   evidence; the Mock records the calls so app code is portable.
4. **Non-blocking notifications:** `show_notification` never opens a modal loop (Mock asserts
   `modal_loop_depth() == 0`); activation reports `NotificationActivated` with the correct
   `action`; expiry reports no event.

## 9. Boundaries (explicitly out of scope)

- General audio playback (streaming, mixing, volume) - CAP-007 sound is a notification cue only;
  a media-playback provider is B-173 (CAP-020).
- Notification-center history / persistence, rich notification templates, and per-notification
  threading.
- Multi-window taskbar grouping, taskbar jump lists, and taskbar corner badges beyond the
  single-window overlay.
- AppIndicator / SNI (Status Notification Item) as a baseline GTK4 tray mechanism - only a
  verified, adopted mechanism may raise the GTK4 tray flags.
- Accessibility evidence for tray/notification surfaces (stays with the existing accessibility
  rows, like CAP-008's popup accessibility).
- Any timer API - notification timeouts map to the OS; no private timer surface (timers are
  B-163 / CAP-010).

## 10. Open questions and risks

1. **GTK4 tray** is the biggest unknown; the contract is deliberately shaped so the absence of a
   baseline GTK4 tray API degrades to typed gates, not to fake support. Adopting an AppIndicator
   crate is a follow-up decision, not a v0 promise.
2. **Windows toast vs balloon:** Win32 has two notification mechanisms (legacy
   `Shell_NotifyIcon` balloon and modern WinRT toast). v0 targets the mechanism that works without
   a packaged-app identity (balloon / `ITaskbarList3`-adjacent); WinRT toast requires a registered
   app package and is a follow-up. The Windows lane owns this runtime decision.
3. **Notification action-button caps** differ per platform; the "refuse if over the cap" rule
   means the same spec may succeed on one platform and refuse on another. The Mock models the most
   permissive cap so tests are stable; the per-platform cap is documented in the capability note.
4. **Tray icon DPI scaling:** the OS notification area size varies by DPI and platform; the
   backend scales the raster, but legibility at very small sizes is a caller concern. The
   contract does not promise a minimum legible size.
