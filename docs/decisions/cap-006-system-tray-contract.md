# CAP-006 contract: system tray and status icon services

- **Backlog row:** B-159 (CAP-006), lane L12 (cap-contracts-a) of the 2026-09-28 wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  is the formal specification and acceptance contract that any implementation of the system tray
  capability must satisfy. APIs and symbols specified in Section 3 do not exist in `src/` yet
  unless Section 2 notes them as already available in the shared foundation.
- **Sources read & referenced:** `docs/audits/wxwidgets-sample-audit.md` (`taskbar`, `taskbarbutton`),
  `crates/native-gui-core/src/ui.rs` (`Ui<B>`, `Backend` trait, window lifecycle, layout integration), `crates/native-gui-core/src/menus.rs`
  (`MenuId`, `MenuItemId`, menu construction), `crates/native-gui-core/src/events.rs` (`UiEvent`), `crates/native-gui-core/src/widgets.rs`
  (`WidgetId`, `WidgetKind`), `crates/native-gui-core/src/artprov.rs` (`StockIcon`, RGBA rasters), `crates/native-gui-core/src/displays.rs`
  (`DisplayCapabilities` capability pattern), `crates/native-gui-core/src/async_ui.rs` (`UiProxy`, `TaskEvent`),
  `crates/native-gui-core/src/error.rs` (`GuiError`, `GuiResult`), `crates/native-gui-mock/src/lib.rs` (`MockBackend`),
  `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`,
  `docs/decisions/cap-006-power-session-lifecycle-contract.md`,
  `docs/decisions/cap-007-tray-taskbar-notifications-contract.md`,
  `docs/decisions/cap-007-notification-toast-contract.md`, `docs/backlog.md` (B-159, B-160).

---

## 1. Problem statement

Desktop applications frequently need to remain accessible and active even when their primary
windows are closed or minimized to the background. Common desktop paradigms include:
- Background daemons, sync tools, music players, communication clients, and hardware monitors;
- Minimizing or closing to the system notification area rather than terminating the process;
- Status indication via visual icon changes or dynamic badge states;
- Instant access to common commands via a lightweight, right-click context menu;
- Quick restoration of the main application window upon clicking or double-clicking the tray icon.

In native desktop GUI toolkits (e.g. `wxTaskBarIcon` in wxWidgets, `QSystemTrayIcon` in Qt,
`Tray` in Electron), this capability is universally referred to as the **System Tray**,
**Notification Area** (Windows), **StatusNotifierItem / AppIndicator** (Linux), or **Status Item**
(macOS `NSStatusItem` in `NSStatusBar`).

However, native desktop platforms exhibit sharp architectural divergences:
1. **Windows (Win32):** Built upon the shell notification area via `Shell_NotifyIconW`. Icons
   are associated with an application `HWND` and a caller-defined callback message ID. The shell
   can restart (`TaskbarCreated` message), requiring resilient icon re-registration.
2. **Linux (FreeDesktop / GTK4):** GTK4 deliberately removed `GtkStatusIcon` (which used the legacy
   X11 `_NET_SYSTEM_TRAY` protocol). Modern Linux desktops (GNOME via extensions, KDE Plasma,
   wlroots/Wayland bars) use the D-Bus `org.kde.StatusNotifierItem` (SNI) specification. On headless
   CI runners or minimal Wayland compositors lacking an SNI watcher, tray icon registration must
   gracefully degrade or report a typed capability refusal without aborting the application.
3. **macOS (AppKit / Cocoa):** The system status bar (`NSStatusBar.systemStatusBar`) hosts
   `NSStatusItem` instances in the top menu bar rather than a taskbar tray. Status items natively
   support template images (auto-inverting between light and dark menu bars), status titles, and
   direct `NSMenu` attachment.

To deliver cross-platform parity without leaking OS-specific paradigms into user code, `native-gui`
requires an explicit, doc-first contract defining:
- **Lifecycle ownership:** The tray icon is an application-level service owned directly by the
  `Ui<B>` instance, **not** a widget in the hierarchical layout tree;
- **Portable menu reuse:** Direct integration with existing `MenuId` / `MenuItemId` hierarchies;
- **Deterministic headless Mock semantics:** Complete simulation of tray creation, modification,
  click/interaction event delivery, and destruction in headless test suites;
- **Typed capability reporting:** Explicit introspection via `SystemTrayCapabilities` and error
  contracts via `GuiError::UnsupportedCapability("system_tray")`.

---

## 2. Source audit — what exists today (verified symbols)

An audit of the current `native-gui` codebase reveals that the core primitives needed to support
system tray functionality are mature, but no dedicated tray service exists in `src/`:

| Capability Area | Existing Symbols in `src/` | Location | Relevance to Tray Contract |
|---|---|---|---|
| **Menu Hierarchy** | `MenuId`, `MenuItemId`, `Ui::attach_menu_to_window`, `Ui::attach_context_menu`, `UiEvent::MenuItemSelected` | `crates/native-gui-core/src/menus.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs` | Tray context menus can directly reuse existing portable menu trees without creating a redundant menu type. |
| **Raster Data** | `StockIcon { width, height, pixels }`, `WidgetKind::Image` | `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/widgets.rs` | Tray icons accept straight RGBA8 byte vectors matching the established `StockIcon` memory layout. |
| **Window Lifecycle** | `WidgetKind::Window`, `Ui::show`, `Ui::hide`, `UiEvent::WindowClosed` | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs` | Apps can intercept `WindowClosed` or `WindowResized` and call `ui.hide(window)` to hide to tray. |
| **Async Wakeup** | `UiProxy`, `TaskEvent`, `Ui::task_proxy`, `Ui::drain_task_commands` | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` | Background workers can signal the UI thread to update tray tooltips or icons via standard tasks. |
| **Capability Queries** | `DisplayCapabilities`, `ArtCapabilities`, `ThemeCapabilities` | `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/theme.rs` | Precedent for `SystemTrayCapabilities` returning an honest feature bitset per backend. |
| **Error Handling** | `GuiError::{UnsupportedCapability(String), Backend(String), WidgetNotFound}` | `crates/native-gui-core/src/error.rs` | Standard typed error reporting when tray features are unsupported on the current platform/host. |

**Audit Conclusion:**
No tray types or methods currently exist in `crates/native-gui-core/src/ui.rs`, `crates/native-gui-mock/src/lib.rs`, or the native
backends. Tray support is entirely additive and does not break existing widget or window contracts.

---

## 3. Contract vocabulary (normative API specification)

The shared tray service is declared in a new module, `src/tray.rs` (exported through `lib.rs` and
re-exported through `Ui`):

```rust
// In src/tray.rs

use crate::menus::MenuId;
use crate::widgets::WidgetId;

/// Introspection report detailing system tray support on the current backend/host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SystemTrayCapabilities {
    /// True if the backend supports registering a system tray / status bar icon.
    pub tray_icon: bool,
    /// True if an existing portable `MenuId` can be bound as the tray's context menu.
    pub tray_menu: bool,
    /// True if user mouse clicks on the tray icon dispatch `UiEvent::TrayClicked`.
    pub tray_click_events: bool,
    /// True if double-click interactions are distinguished and reported.
    pub tray_double_click: bool,
    /// True if the platform supports displaying a hover tooltip on the tray icon.
    pub tray_tooltip: bool,
    /// True if the tray icon can be dynamically updated after creation without re-registration.
    pub dynamic_icon_update: bool,
}

impl SystemTrayCapabilities {
    /// Baseline fallback where no system tray service is available.
    pub const fn none() -> Self {
        Self {
            tray_icon: false,
            tray_menu: false,
            tray_click_events: false,
            tray_double_click: false,
            tray_tooltip: false,
            dynamic_icon_update: false,
        }
    }

    /// Full-featured platform support (e.g. standard Windows and macOS desktops).
    pub const fn all() -> Self {
        Self {
            tray_icon: true,
            tray_menu: true,
            tray_click_events: true,
            tray_double_click: true,
            tray_tooltip: true,
            dynamic_icon_update: true,
        }
    }
}

/// Image source for a system tray icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayIconSource {
    /// Raw RGBA8 pixel buffer (row-major, 4 bytes per pixel: [R, G, B, A]).
    Rgba {
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    },
    /// Borrowed reference to an existing `WidgetKind::Image` widget's raster.
    ImageWidget(WidgetId),
    /// Standard named system icon or theme icon (e.g. freedesktop icon name on Linux).
    Named(String),
}

/// Full specification for creating or updating a system tray icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIconSpec {
    /// The icon visual data.
    pub icon: TrayIconSource,
    /// Optional hover tooltip text.
    pub tooltip: Option<String>,
    /// Optional menu to display on primary or secondary activation.
    pub menu: Option<MenuId>,
    /// Initial visibility state (default: true).
    pub visible: bool,
}

impl TrayIconSpec {
    pub fn new(icon: TrayIconSource) -> Self {
        Self {
            icon,
            tooltip: None,
            menu: None,
            visible: true,
        }
    }

    pub fn with_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn with_menu(mut self, menu: MenuId) -> Self {
        self.menu = Some(menu);
        self
    }

    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// The user interaction gesture performed on the system tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayClickKind {
    /// Primary mouse button (typically left-click on Windows/Linux; single click on macOS).
    Primary,
    /// Secondary mouse button (typically right-click; context menu trigger).
    Secondary,
    /// Middle mouse button / scroll-wheel click.
    Middle,
    /// Rapid double-click with primary button.
    DoublePrimary,
}
```

### Event Additions in `crates/native-gui-core/src/events.rs`

```rust
// Add to pub enum UiEvent:

/// An interaction event occurring on the application's system tray icon.
TrayClicked {
    /// The specific button or gesture triggering the event.
    click_kind: TrayClickKind,
    /// Screen X-coordinate of the cursor at the time of the click, if provided by the OS.
    cursor_x: i32,
    /// Screen Y-coordinate of the cursor at the time of the click, if provided by the OS.
    cursor_y: i32,
},
```

### Trait & `Ui` Additions in `crates/native-gui-core/src/ui.rs`

```rust
// Additions to pub trait Backend:
fn tray_capabilities(&self) -> SystemTrayCapabilities {
    SystemTrayCapabilities::none()
}

fn set_system_tray(&mut self, spec: &TrayIconSpec) -> GuiResult<()>;
fn update_system_tray_icon(&mut self, icon: &TrayIconSource) -> GuiResult<()>;
fn update_system_tray_tooltip(&mut self, tooltip: Option<&str>) -> GuiResult<()>;
fn set_system_tray_visible(&mut self, visible: bool) -> GuiResult<()>;
fn remove_system_tray(&mut self) -> GuiResult<()>;

// Additions to impl<B: Backend> Ui<B>:
impl<B: Backend> Ui<B> {
    /// Returns the system tray capabilities reported by the underlying backend.
    pub fn system_tray_capabilities(&self) -> SystemTrayCapabilities {
        self.backend.tray_capabilities()
    }

    /// Creates or completely updates the application's system tray icon.
    ///
    /// The application may have at most one system tray icon active per `Ui` instance.
    /// Calling this when an icon already exists updates the existing icon in place.
    pub fn set_system_tray(&mut self, spec: &TrayIconSpec) -> GuiResult<()> {
        // Validation: verify menu existence if specified
        if let Some(menu_id) = spec.menu {
            if !self.has_menu(menu_id) {
                return Err(GuiError::WidgetNotFound(WidgetId(menu_id.0)));
            }
        }
        self.backend.set_system_tray(spec)
    }

    /// Fast-path update for changing the icon raster without altering tooltip or menu.
    pub fn update_system_tray_icon(&mut self, icon: &TrayIconSource) -> GuiResult<()> {
        self.backend.update_system_tray_icon(icon)
    }

    /// Fast-path update for modifying the hover tooltip text.
    pub fn update_system_tray_tooltip(&mut self, tooltip: Option<&str>) -> GuiResult<()> {
        self.backend.update_system_tray_tooltip(tooltip)
    }

    /// Toggles visibility of the system tray icon without destroying its state.
    pub fn set_system_tray_visible(&mut self, visible: bool) -> GuiResult<()> {
        self.backend.set_system_tray_visible(visible)
    }

    /// Destroys and unregisters the system tray icon from the host shell.
    pub fn remove_system_tray(&mut self) -> GuiResult<()> {
        self.backend.remove_system_tray()
    }
}
```

---

## 4. Capability specifications & behavioral invariants

### 4.1 Lifecycle ownership (Singleton per `Ui`)
- **Not a Widget:** The system tray icon is **never** allocated a `WidgetId`. It is not present in
  the widget tree, does not participate in Taffy layout computations, has no bounding box inside any
  window, and is not counted by `ui.widget_count()`.
- **Ownership Scope:** The system tray is owned by the `Ui<B>` container. At most **one** tray icon
  may exist per `Ui` instance. Subsequent calls to `set_system_tray` modify the existing tray icon.
- **Teardown Invariant:** When `Ui<B>` is dropped, or when `remove_system_tray()` is called, the
  backend **must** immediately and unconditionally unregister the icon from the host shell
  (e.g. calling `Shell_NotifyIconW(NIM_DELETE, ...)` on Windows, removing the `NSStatusItem` on macOS,
  or releasing the D-Bus SNI object on Linux). No orphaned or ghost icons may remain in the tray.

### 4.2 Context menu integration & click arbitration
- When `TrayIconSpec.menu` is `Some(menu_id)`:
  - On **Windows** and **Linux**: A `Secondary` click (right-click) automatically invokes the native
    popup menu positioned at the tray icon's screen coordinates. When an item is selected by the
    user, the menu dispatches `UiEvent::MenuItemSelected { menu_id, item_id }` through the standard
    event queue.
  - On **macOS**: The `NSStatusItem` anchors the `NSMenu`. Clicking the status item drops down the
    menu natively via AppKit.
  - **Click Event Suppression:** If a click natively opens a bound context menu, the backend must
    **not** dispatch a duplicate or conflicting `TrayClicked { click_kind: Primary, .. }` event unless
    the platform separates the icon body from a distinct drop-down arrow.
  - If `spec.menu` is `None`: All clicks (Primary, Secondary, DoublePrimary) are forwarded cleanly
    as `UiEvent::TrayClicked` for the application to handle custom navigation or popups.

### 4.3 Icon raster scaling & multi-DPI resolution
- Standard tray icon metrics:
  - **Windows:** Scaled to the small-icon system metric (`GetSystemMetrics(SM_CXSMICON)` / `SM_CYSMICON`),
    typically 16×16 at 100% DPI, 20×20 at 125%, 24×24 at 150%, 32×32 at 200%.
  - **macOS:** Standard menu bar height is 22 pt. Raster icons should provide 22×22 pt (or 44×44 px @2x).
  - **Linux (SNI):** Vector or standard pixmap sizes: 16×16, 22×22, 24×24, 32×32, 48×48.
- **Buffer Format:** All raw buffers are 32-bit RGBA8 (straight alpha, 4 bytes per pixel). Backends
  perform platform-specific color format conversions (e.g. Win32 `CreateIconIndirect` / `DIBSECTION`
  premultiplication or BGRA channel swapping) internally without leaking details to caller code.

---

## 5. Backend implementation architectures

### 5.1 Windows (`crates/native-gui-win32/src/lib.rs`)
- **Core API:** `Shell_NotifyIconW` using `NOTIFYICONDATAW`.
- **Modern Message Model:** Initialize `uVersion = NOTIFYICON_VERSION_4` via `NIM_SETVERSION`.
  This routes modern events:
  - `WM_LBUTTONUP` / `NIN_SELECT` → `TrayClickKind::Primary`
  - `WM_CONTEXTMENU` → Display context menu or dispatch `TrayClickKind::Secondary`
  - `WM_LBUTTONDBLCLK` → `TrayClickKind::DoublePrimary`
- **Shell Crash Recovery:**
  Register the broadcast message `RegisterWindowMessageW(w!("TaskbarCreated"))`.
  When `explorer.exe` restarts, it broadcasts `TaskbarCreated` to all top-level windows. The Win32
  backend's message pump intercepts this message and automatically re-issues `NIM_ADD` with the
  cached `TrayIconSpec` so the tray icon reappears immediately.
- **Menu Dismissal Fix:**
  Win32 popup menus shown from a notification icon suffer from a known OS quirk where clicking
  outside the menu fails to dismiss it. The backend must enforce the documented Win32 idiom:
  ```rust
  SetForegroundWindow(hwnd);
  TrackPopupMenuEx(hmenu, TPM_RIGHTBUTTON, pt.x, pt.y, hwnd, None);
  PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
  ```

### 5.2 Linux GTK4 & FreeDesktop (`crates/native-gui-gtk/src/lib.rs`)
- **D-Bus StatusNotifierItem (SNI):**
  Because GTK4 removed `GtkStatusIcon`, modern Linux systems expect an export over session D-Bus at:
  - Path: `/StatusNotifierItem`
  - Interface: `org.kde.StatusNotifierItem`
  - Registered with: `org.kde.StatusNotifierWatcher`
- **Fallback / Headless Behavior:**
  On minimal desktop configurations, container environments, or headless CI without a running
  `StatusNotifierWatcher`:
  - `tray_capabilities().tray_icon` returns `false`.
  - Calling `set_system_tray` returns `Err(GuiError::UnsupportedCapability("system_tray"))`.
  - The application remains completely functional and can run its primary window loop without
    crashing or panicking.

### 5.3 macOS Cocoa (`crates/native-gui-cocoa/src/lib.rs`)
- **Core API:** `NSStatusBar.systemStatusBar.statusItemWithLength(NSSquareStatusItemLength)`.
- **Template Images:**
  Icons configured with monochromatic transparency can have `setTemplate:YES` enabled on the
  underlying `NSImage`. AppKit will automatically invert icon colors when switching between macOS
  Light Mode and Dark Mode menu bars.
- **Menu Binding:**
  Setting `statusItem.menu = Some(ns_menu)` attaches the native menu. Clicking the icon presents
  the menu according to macOS Human Interface Guidelines.

### 5.4 Headless Mock (`crates/native-gui-mock/src/lib.rs`)
- **Mock State Storage:**
  ```rust
  pub struct MockBackend {
      // ... existing fields ...
      pub mock_tray: Option<TrayIconSpec>,
      pub mock_tray_capabilities: SystemTrayCapabilities,
  }
  ```
- **Deterministic Testing Support:**
  - `set_system_tray(&spec)` updates `mock_tray = Some(spec.clone())`.
  - `remove_system_tray()` clears `mock_tray = None`.
  - Inspection methods: `backend.mock_tray()` returns `Option<&TrayIconSpec>`.
  - Event injection: `backend.inject_tray_click(TrayClickKind::Primary, 100, 200)` pushes
    `UiEvent::TrayClicked` into the Mock event queue for immediate polling via `ui.poll_event()`.

---

## 6. Error handling & typed capability gates

When a platform or host configuration cannot provide system tray services, calls fail with
structured, typed errors:

| Operation | Trigger Condition | Returned Error |
|---|---|---|
| `set_system_tray` | Backend lacks tray support (e.g. headless Linux without SNI) | `GuiError::UnsupportedCapability("system_tray")` |
| `set_system_tray` | `spec.menu` specifies a `MenuId` that does not exist | `GuiError::WidgetNotFound(WidgetId(menu_id.0))` |
| `set_system_tray` | `spec.icon` is `ImageWidget(id)` where `id` does not exist | `GuiError::WidgetNotFound(id)` |
| `set_system_tray` | `spec.icon` has invalid dimensions (width == 0 or height == 0) | `GuiError::Backend("Invalid tray icon dimensions")` |
| `update_system_tray_*` | Called when no tray icon is currently active | `GuiError::UnsupportedCapability("system_tray_not_active")` |

No backend may ever execute a silent no-op when tray registration fails. Either capabilities are
proactively reported as false, or operations return an explicit `GuiError`.

---

## 7. Event flow and asynchronous integration

```
               [ Background Task / Worker Thread ]
                                │
                  ui_proxy.send_task(...) (B-149)
                                │
                                ▼
                      [ Ui Event Loop ]
                                │
               ui.update_system_tray_tooltip(...)
                                │
       ┌────────────────────────┴────────────────────────┐
       ▼                                                 ▼
[ Windows Win32 ]                                [ macOS Cocoa ]
Shell_NotifyIconW(NIM_MODIFY)              statusItem.button.toolTip = ...
       │                                                 │
User clicks tray icon                             User clicks status item
       │                                                 │
WM_LBUTTONUP / WM_CONTEXTMENU                     NSButton action callback
       │                                                 │
       └────────────────────────┬────────────────────────┘
                                ▼
                     ui.poll_event() yields:
       UiEvent::TrayClicked { click_kind: Primary, .. }
                                │
                   App restores main window:
                       ui.show(main_window);
```

### Thread Safety Rules
1. `Ui<B>` and all tray modification methods (`set_system_tray`, `remove_system_tray`, etc.) reside
   exclusively on the main UI thread.
2. Background threads communicating tray status must send messages via `UiProxy` or `TaskEvent`
   (the ASYNC-001 pattern from B-149). The UI thread drains tasks and performs the tray updates.

---

## 8. Acceptance criteria & test strategy

Any pull request implementing this contract must fulfill the following acceptance criteria:

1. **Shared Foundation:**
   - `src/tray.rs` defines `SystemTrayCapabilities`, `TrayIconSource`, `TrayIconSpec`, and `TrayClickKind`.
   - `UiEvent::TrayClicked` added to `crates/native-gui-core/src/events.rs`.
   - `Backend` trait gains the 6 tray methods with safe default fallbacks.
   - `Ui<B>` provides the public tray service facade.
2. **Mock Backend Implementation:**
   - `MockBackend` implements all 6 tray methods, recording state in `mock_tray`.
   - Comprehensive unit tests in `crates/native-gui-core/src/ui.rs` or `src/tray.rs` validating:
     - Creation, update, and removal round-trip;
     - Menu ID validation and rejection of invalid menu IDs;
     - Event injection and reception via `ui.poll_event()`.
3. **Headless & CI Safety:**
   - Default feature build (`cargo check`) compiles warning-free without requiring GUI backends.
   - All tests pass under `cargo test` in headless CI environments.
4. **Native Win32 Parity:**
   - Implementation in `crates/native-gui-win32/src/lib.rs` using `Shell_NotifyIconW`.
   - `TaskbarCreated` recovery tested or structurally guaranteed.
   - Context menu tracks correctly without dismissal hang.
5. **Example Verification:**
   - An example `gui_widget_system_tray` demonstrating minimize-to-tray and restore.

---

## 9. System boundaries & non-goals

### Non-Goals for Initial Release
- **Multiple Tray Icons:** An application is limited to one system tray icon per `Ui` instance.
  Multiple icons per process are excluded from v1 scope.
- **Animated Tray Icons:** While dynamic updates via `update_system_tray_icon` are supported, the
  library will not manage automatic animated GIF decoders in the tray service. Animation timers
  remain application-driven.
- **Arbitrary Child Widgets in Tray:** Custom complex popup windows (e.g. calendar views or mini-dashboards)
  are anchored through the extended popup window capability (CAP-008, B-161), not inside the tray icon
  spec itself.

---

## 10. Open questions & resolution path

1. **Wayland Support on Linux:** In the event that a Wayland session does not run any SNI watcher,
   is a fallback window permissible?
   *Resolution:* No. Silent window fallbacks create visual artifacts. The backend must report
   `tray_icon = false` and fail gracefully.
2. **macOS Dock Icon vs Menu Bar:** Should the tray contract control macOS Dock icon visibility?
   *Resolution:* No. Dock icon visibility and badge labels are app-level lifecycle concerns separate
   from `NSStatusItem` and belong in an application lifecycle specification.
