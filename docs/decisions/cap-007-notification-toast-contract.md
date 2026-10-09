# CAP-007 contract: native notifications and toast services

- **Backlog row:** B-160 (CAP-007), lane L12 (cap-contracts-a) of the 2026-09-28 wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  is the formal specification and acceptance contract that any implementation of the native
  notification / toast capability must satisfy. APIs and symbols specified in Section 3 do not exist
  in `src/` yet unless Section 2 notes them as already available in the shared foundation.
- **Sources read & referenced:** `docs/audits/wxwidgets-sample-audit.md` (`taskbar`, `sound`),
  `crates/native-gui-core/src/ui.rs` (`Ui<B>`, `Backend` trait, monotonic token minting in `show_confirm_dialog`),
  `crates/native-gui-core/src/events.rs` (`UiEvent`), `crates/native-gui-core/src/widgets.rs` (`WidgetId`), `crates/native-gui-core/src/artprov.rs` (`StockIcon`, RGBA rasters),
  `crates/native-gui-core/src/displays.rs` (`DisplayCapabilities` capability pattern), `crates/native-gui-core/src/async_ui.rs` (`UiProxy`, `TaskEvent`),
  `crates/native-gui-core/src/error.rs` (`GuiError`, `GuiResult`), `crates/native-gui-mock/src/lib.rs` (`MockBackend`),
  `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`,
  `docs/decisions/cap-006-system-tray-contract.md`,
  `docs/decisions/cap-007-tray-taskbar-notifications-contract.md`, `docs/backlog.md` (B-159, B-160).

---

## 1. Problem statement

Desktop applications constantly perform asynchronous and long-running operations away from the
user's immediate gaze: compiling assets, syncing cloud state, receiving chat messages, completing
file transfers, or triggering alarms. When an event requires user awareness, applications must
notify the user without forcibly stealing window focus or disrupting active typing.

Native desktop platforms provide dedicated, rich notification substrates:
- **Windows:** Action Center / Windows Toast Notification system (via WinRT / Windows App SDK)
  displaying transient banner toasts in the lower-right corner and logging into the Notification
  Center, with legacy balloon tooltips as a fallback for unpackaged or older environments.
- **Linux:** The FreeDesktop Desktop Notifications Specification (`org.freedesktop.Notifications`)
  over session D-Bus, supported across GNOME Shell, KDE Plasma, XFCE, and modern Wayland
  notification daemons (Mako, Dunst, SwayNC).
- **macOS:** AppKit / UserNotifications framework (`UNUserNotificationCenter`), presenting
  banners or alerts in the upper-right corner and archiving to the macOS Notification Center.

While wxWidgets addresses this with `wxNotificationMessage` and `wxSound`, `native-gui` requires
a modern, memory-safe, and backend-agnostic abstraction that addresses:
1. **Ephemeral vs Persistent Lifecycle:** Unlike windows or system tray icons, notifications are
   transient items managed by the OS shell. The library needs an identifier model (`NotificationId`)
   to correlate asynchronous activations, dismissals, and explicit cancellations.
2. **Interactive Action Affordances:** Notifications frequently present action buttons (e.g.
   "View", "Reply", "Ignore", "Cancel"). User selections must report through the unified `UiEvent`
   event queue.
3. **Urgency & Sound Semantics:** Alerts range from low-priority background telemetry to critical
   errors requiring immediate acoustic cues (`SoundKind`).
4. **Resilient Shell Degradation:** On headless test runners, containers, or minimal Linux
   compositors lacking notification daemons, notification calls must either gracefully degrade or
   return typed errors without panicking.

---

## 2. Source audit — what exists today (verified symbols)

An audit of the current `native-gui` codebase reveals strong precedents for token-based
asynchronous interactions and capability gating, but no notification or audio APIs:

| Capability Area | Existing Symbols in `src/` | Location | Relevance to Notifications |
|---|---|---|---|
| **Token-Based Responses** | `Ui::show_confirm_dialog(title, msg) -> GuiResult<u64>`, `UiEvent::DialogResponse { token, confirmed }` | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs` | Direct precedent for `Ui::show_notification` minting a monotonic `NotificationId(u64)` and correlating async events. |
| **Async Tasks & Proxies** | `UiProxy`, `TaskEvent`, `Ui::task_proxy`, `Ui::drain_task_commands` | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` | Background workers emit task events that lead the UI thread to fire native notifications. |
| **Raster Data** | `StockIcon { width, height, pixels }`, `TrayIconSource` (CAP-006) | `crates/native-gui-core/src/artprov.rs`, `docs/decisions/cap-006-system-tray-contract.md` | Notifications can display app badges or custom icon rasters using identical RGBA8 layouts. |
| **Capability Bitsets** | `DisplayCapabilities`, `ArtCapabilities`, `ThemeCapabilities` | `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/theme.rs` | Architectural model for `NotificationCapabilities`. |
| **Typed Errors** | `GuiError::{UnsupportedCapability(String), Backend(String)}` | `crates/native-gui-core/src/error.rs` | Error reporting when notification features or sounds are unavailable on the host. |

**Audit Conclusion:**
Neither `src/` nor `apps/native-gui-examples/examples/` currently contains notification or sound APIs. The capability is
completely additive.

---

## 3. Contract vocabulary (normative API specification)

The shared notification service is declared in a new module, `src/notifications.rs` (exported
through `lib.rs` and re-exported via `Ui`):

```rust
// In src/notifications.rs

use crate::tray::TrayIconSource;

/// Opaque, monotonically increasing identifier for a dispatched notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NotificationId(pub u64);

/// Introspection report detailing notification and audio support on the current backend/host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NotificationCapabilities {
    /// True if the backend supports showing native notification banners/toasts.
    pub notifications: bool,
    /// True if notification banners support interactive action buttons.
    pub actions: bool,
    /// True if auditory cues can be played alongside notifications.
    pub sound: bool,
    /// True if the host respects explicit notification urgency levels.
    pub urgency: bool,
    /// True if the host allows specifying a custom display timeout.
    pub timeout: bool,
    /// True if custom raster icons can be displayed within notification banners.
    pub custom_icon: bool,
    /// True if notifications can be programmatically dismissed via `close_notification`.
    pub close_notification: bool,
}

impl NotificationCapabilities {
    /// Baseline fallback where no native notification service is available.
    pub const fn none() -> Self {
        Self {
            notifications: false,
            actions: false,
            sound: false,
            urgency: false,
            timeout: false,
            custom_icon: false,
            close_notification: false,
        }
    }

    /// Full-featured platform support.
    pub const fn all() -> Self {
        Self {
            notifications: true,
            actions: true,
            sound: true,
            urgency: true,
            timeout: true,
            custom_icon: true,
            close_notification: true,
        }
    }
}

/// Urgency level directing OS presentation and interruption policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NotificationUrgency {
    /// Low priority: does not interrupt fullscreen apps or play sound; archived silently.
    Low,
    /// Normal priority (default): standard banner presentation and system sound.
    #[default]
    Normal,
    /// High priority: prominent presentation, may bypass certain focus assist settings.
    High,
    /// Critical priority: stays on screen until dismissed, requires immediate user attention.
    Critical,
}

/// An interactive action button presented within a notification banner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationAction {
    /// Application-defined action identifier, passed back in `UiEvent::NotificationActivated`.
    pub id: u64,
    /// User-facing label displayed on the action button.
    pub label: String,
}

impl NotificationAction {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Auditory feedback options associated with a notification or triggered independently.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SoundKind {
    /// Use the default platform notification sound.
    #[default]
    Default,
    /// Completely silent: suppress all audio even if urgency is High.
    None,
    /// Standard system beep / bell.
    SystemBeep,
    /// Information / Asterisk sound.
    Asterisk,
    /// Exclamation / Warning sound.
    Exclamation,
    /// Error / Hand / Stop sound.
    Hand,
    /// Question sound.
    Question,
    /// Platform-specific named sound (e.g. Windows sound event name or macOS sound name).
    Named(String),
}

/// Complete configuration for dispatching a native notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationSpec {
    /// Primary headline text of the notification.
    pub title: String,
    /// Detailed description or body text.
    pub body: String,
    /// Optional custom icon raster or named theme icon.
    pub icon: Option<TrayIconSource>,
    /// Urgency level determining presentation prominence.
    pub urgency: NotificationUrgency,
    /// Optional expiration timeout in milliseconds (None = OS default).
    pub timeout_ms: Option<u32>,
    /// Sound to play when the notification is presented.
    pub sound: SoundKind,
    /// Up to 3 interactive action buttons.
    pub actions: Vec<NotificationAction>,
}

impl NotificationSpec {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            icon: None,
            urgency: NotificationUrgency::Normal,
            timeout_ms: None,
            sound: SoundKind::Default,
            actions: Vec::new(),
        }
    }

    pub fn with_icon(mut self, icon: TrayIconSource) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn with_urgency(mut self, urgency: NotificationUrgency) -> Self {
        self.urgency = urgency;
        self
    }

    pub fn with_timeout_ms(mut self, timeout_ms: u32) -> Self {
        self.timeout_ms = Some(timeout_ms);
        self
    }

    pub fn with_sound(mut self, sound: SoundKind) -> Self {
        self.sound = sound;
        self
    }

    pub fn with_action(mut self, id: u64, label: impl Into<String>) -> Self {
        if self.actions.len() < 3 {
            self.actions.push(NotificationAction::new(id, label));
        }
        self
    }
}

/// Reason explaining why a notification was removed from the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationDismissReason {
    /// The user explicitly clicked the close button or swiped the banner away.
    UserDismissed,
    /// The notification expired automatically according to its timeout.
    TimedOut,
    /// The application explicitly dismissed the notification via `close_notification`.
    ApplicationClosed,
}
```

### Event Additions in `crates/native-gui-core/src/events.rs`

```rust
// Add to pub enum UiEvent:

/// Dispatched when the user clicks or activates a native notification.
NotificationActivated {
    /// The ID of the activated notification.
    id: NotificationId,
    /// The ID of the action button clicked, or `None` if the main banner was clicked.
    action_id: Option<u64>,
},

/// Dispatched when a notification is closed or dismissed without activating an action.
NotificationDismissed {
    /// The ID of the dismissed notification.
    id: NotificationId,
    /// The reason for the dismissal.
    reason: NotificationDismissReason,
},
```

### Trait & `Ui` Additions in `crates/native-gui-core/src/ui.rs`

```rust
// Additions to pub trait Backend:
fn notification_capabilities(&self) -> NotificationCapabilities {
    NotificationCapabilities::none()
}

fn show_notification(&mut self, id: NotificationId, spec: &NotificationSpec) -> GuiResult<()>;
fn close_notification(&mut self, id: NotificationId) -> GuiResult<()>;
fn play_sound(&mut self, sound: &SoundKind) -> GuiResult<()>;

// Additions to impl<B: Backend> Ui<B>:
impl<B: Backend> Ui<B> {
    /// Returns the native notification capabilities supported by the current backend.
    pub fn notification_capabilities(&self) -> NotificationCapabilities {
        self.backend.notification_capabilities()
    }

    /// Dispatches a native desktop notification and returns its tracking ID.
    pub fn show_notification(&mut self, spec: &NotificationSpec) -> GuiResult<NotificationId> {
        let id = NotificationId(self.next_notification_token());
        self.backend.show_notification(id, spec)?;
        Ok(id)
    }

    /// Programmatically requests dismissal of an active notification.
    pub fn close_notification(&mut self, id: NotificationId) -> GuiResult<()> {
        self.backend.close_notification(id)
    }

    /// Plays a standalone system alert sound or auditory cue.
    pub fn play_sound(&mut self, sound: SoundKind) -> GuiResult<()> {
        self.backend.play_sound(&sound)
    }
}
```

---

## 4. Capability specifications & behavioral invariants

### 4.1 Ephemeral Lifecycle & Token Tracking
- Calling `ui.show_notification(&spec)` generates a monotonically increasing `NotificationId(u64)`.
- The notification is non-blocking: `show_notification` schedules delivery with the operating
  system shell and returns immediately.
- When the user interacts with the notification banner:
  - Clicking the notification body dispatches `UiEvent::NotificationActivated { id, action_id: None }`.
  - Clicking an action button dispatches `UiEvent::NotificationActivated { id, action_id: Some(action.id) }`.
- When the notification disappears:
  - If dismissed by user click on the close button or swipe gesture:
    `UiEvent::NotificationDismissed { id, reason: NotificationDismissReason::UserDismissed }`.
  - If dismissed due to timeout:
    `UiEvent::NotificationDismissed { id, reason: NotificationDismissReason::TimedOut }`.
  - If closed via `ui.close_notification(id)`:
    `UiEvent::NotificationDismissed { id, reason: NotificationDismissReason::ApplicationClosed }`.
- **Terminal Event Invariant:** For every notification that dispatches a `NotificationActivated` or
  `NotificationDismissed` event, at most **one** terminal dismissal event is emitted.

### 4.2 Content Limits & Denial of Service Safeguards
To prevent memory exhaustion, shell crashes, or string overflows across native FFI boundaries:
- `title`: Maximum length 256 characters. Longer strings are truncated with an ellipsis (`…`).
- `body`: Maximum length 4,096 characters. Longer strings are truncated.
- `actions`: Maximum of 3 action buttons per notification. Additional actions are safely ignored.
- `timeout_ms`: Clamped to a valid range of 1,000 ms (1 s) to 60,000 ms (1 minute).

### 4.3 Auditory Cues (`SoundKind`)
- When `SoundKind::None` is specified, the backend explicitly requests silent delivery (e.g.
  setting `silent = true` in Windows toast XML or `sound = None` in macOS).
- `Ui::play_sound(SoundKind)` allows triggering standalone audio cues (e.g. on invalid input or
  boundary collision) without spawning a notification banner.

---

## 5. Backend implementation architectures

### 5.1 Windows (`crates/native-gui-win32/src/lib.rs`)
- **Primary Mechanism (Windows 10 / 11):**
  Uses the Windows Runtime (WinRT) `windows::UI::Notifications::ToastNotificationManager`.
  Constructs standard Toast XML:
  ```xml
  <toast duration="short">
      <visual>
          <binding template="ToastGeneric">
              <text>{title}</text>
              <text>{body}</text>
          </binding>
      </visual>
      <audio silent="{is_silent}" />
      <actions>
          <action content="{action1_label}" arguments="action:{action1_id}" activationType="background"/>
      </actions>
  </toast>
  ```
- **AppUserModelID (AUMID) Requirement:**
  Modern Windows toast notifications require an AUMID registered in the shell. If the application
  has not explicitly configured an AUMID, the backend falls back to using the executable path or
  falls back to balloon tooltips via `Shell_NotifyIconW`.
- **Legacy / Balloon Fallback:**
  If WinRT toast initialization fails (e.g. on older Windows versions or headless runners), the
  backend uses `Shell_NotifyIconW` with the `NIF_INFO` flag (`NOTIFYICONDATAW.szInfoTitle` and
  `szInfo`), providing basic notification delivery.
- **Standalone Audio:**
  Implements `play_sound` via Win32 `MessageBeep(u32)`:
  - `SystemBeep` → `0xFFFFFFFF`
  - `Asterisk` → `MB_ICONASTERISK`
  - `Exclamation` → `MB_ICONEXCLAMATION`
  - `Hand` → `MB_ICONHAND`
  - `Question` → `MB_ICONQUESTION`

### 5.2 Linux GTK4 & FreeDesktop (`crates/native-gui-gtk/src/lib.rs`)
- **D-Bus Specification:**
  Connects to session D-Bus at:
  - Destination: `org.freedesktop.Notifications`
  - Object Path: `/org/freedesktop/Notifications`
  - Interface: `org.freedesktop.Notifications`
- **Method Call:**
  Calls `org.freedesktop.Notifications.Notify`:
  ```
  Notify(
      app_name: "native-gui-app",
      replaces_id: 0,
      app_icon: icon_path_or_empty,
      summary: spec.title,
      body: spec.body,
      actions: ["action_id", "Label", ...],
      hints: { "urgency": Variant(urgency_byte) },
      expire_timeout: timeout_ms_or_negative_one
  ) -> (notification_id: u32)
  ```
- **D-Bus Signal Subscriptions:**
  Listens for `ActionInvoked(id: u32, action_key: String)` and `NotificationClosed(id: u32, reason: u32)`.
  Translates received D-Bus signals into `UiEvent::NotificationActivated` and `UiEvent::NotificationDismissed`
  and pushes them into the UI event pump.
- **Headless & Fallback Handling:**
  If D-Bus is unavailable or `org.freedesktop.Notifications` is not owned by any active service:
  - `notification_capabilities().notifications` reports `false`.
  - `show_notification` returns `Err(GuiError::UnsupportedCapability("notifications"))`.

### 5.3 macOS Cocoa (`crates/native-gui-cocoa/src/lib.rs`)
- **Modern API:** `UserNotifications.framework` (`UNUserNotificationCenter`).
- **Authorization Request:**
  On first use, requests authorization via `requestAuthorizationWithOptions:completionHandler:`
  with `UNAuthorizationOptionAlert | UNAuthorizationOptionSound`.
- **Content Building:**
  Creates `UNMutableNotificationContent`:
  - `title = spec.title`
  - `body = spec.body`
  - `sound = UNNotificationSound.defaultSound` (or custom sound)
- **Action Categories:**
  Action buttons are registered via `UNNotificationCategory` and `UNNotificationAction`.
- **Delegate Bridge:**
  A lightweight ObjC delegate implementing `UNUserNotificationCenterDelegate` captures:
  - `userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:`
  and forwards user responses directly into the thread-local event queue.

### 5.4 Headless Mock (`crates/native-gui-mock/src/lib.rs`)
- **Mock State Storage:**
  ```rust
  pub struct MockBackend {
      // ... existing fields ...
      pub mock_notifications: HashMap<NotificationId, NotificationSpec>,
      pub mock_sounds_played: Vec<SoundKind>,
      pub mock_notification_capabilities: NotificationCapabilities,
  }
  ```
- **Deterministic Testing Methods:**
  - `show_notification(id, spec)` records the entry in `mock_notifications`.
  - `close_notification(id)` removes the entry from `mock_notifications` and pushes
    `UiEvent::NotificationDismissed { id, reason: NotificationDismissReason::ApplicationClosed }`.
  - `play_sound(sound)` pushes `sound.clone()` into `mock_sounds_played`.
  - Test helper: `backend.inject_notification_activation(id, action_id)` pushes
    `UiEvent::NotificationActivated { id, action_id }` into the event queue.

---

## 6. Error handling & typed capability gates

When notification services are unavailable or given invalid parameters, operations fail with
explicit typed errors:

| Operation | Condition | Returned Error |
|---|---|---|
| `show_notification` | Backend lacks notification support (e.g. headless CI) | `GuiError::UnsupportedCapability("notifications")` |
| `show_notification` | Actions provided but backend lacks action button support | `GuiError::UnsupportedCapability("notification_actions")` |
| `show_notification` | Title is empty string | `GuiError::Backend("Notification title cannot be empty")` |
| `close_notification` | `id` does not correspond to any active notification | `GuiError::UnsupportedCapability("notification_not_found")` |
| `play_sound` | Sound output device unavailable or audio unsupported | `GuiError::UnsupportedCapability("sound")` |

No backend may ever silently drop a notification without reporting `false` in capabilities or
returning a `GuiError`.

---

## 7. Event flow and asynchronous integration

```
               [ Background Worker Thread ]
                            │
               task completes / download finishes
                            │
               ui_proxy.send_task(...) (B-149)
                            │
                            ▼
                  [ Ui Event Loop ]
                            │
            ui.show_notification(&spec) -> id
                            │
       ┌────────────────────┴────────────────────┐
       ▼                                         ▼
[ Windows Win32 ]                         [ Linux GTK / D-Bus ]
WinRT ToastNotificationManager           org.freedesktop.Notifications.Notify
       │                                         │
User clicks action button                 User clicks banner
       │                                         │
ToastNotificationActivated                ActionInvoked D-Bus signal
       │                                         │
       └────────────────────┬────────────────────┘
                            ▼
                 ui.poll_event() yields:
   UiEvent::NotificationActivated { id, action_id }
                            │
              App handles action or navigates
```

---

## 8. Acceptance criteria & test strategy

Any pull request implementing this contract must fulfill the following acceptance criteria:

1. **Shared Foundation:**
   - `src/notifications.rs` defines `NotificationId`, `NotificationCapabilities`, `NotificationUrgency`,
     `NotificationAction`, `SoundKind`, and `NotificationSpec`.
   - `UiEvent::NotificationActivated` and `UiEvent::NotificationDismissed` added to `crates/native-gui-core/src/events.rs`.
   - `Backend` trait gains `notification_capabilities`, `show_notification`, `close_notification`,
     and `play_sound` with safe default fallbacks.
   - `Ui<B>` provides the public notification facade with automatic token allocation.
2. **Mock Backend Implementation:**
   - `MockBackend` implements all notification methods, recording state in `mock_notifications`
     and `mock_sounds_played`.
   - Comprehensive unit tests validating:
     - Notification creation and token incrementing;
     - Programmatic closure emitting `NotificationDismissed`;
     - Simulated user activation delivering `NotificationActivated`;
     - Standalone sound playback recording in `mock_sounds_played`.
3. **Headless & CI Safety:**
   - Default feature build (`cargo check`) compiles warning-free.
   - All tests pass under `cargo test` on headless CI.
4. **Native Win32 Parity:**
   - Implementation in `crates/native-gui-win32/src/lib.rs` with Toast / Balloon fallback.
   - Audio playback via Win32 `MessageBeep`.
5. **Example Verification:**
   - An example `gui_widget_notifications` demonstrating dispatching toast banners and responding
     to action clicks.

---

## 9. System boundaries & non-goals

### Non-Goals for Initial Release
- **Remote Push Notifications:** The library provides local desktop notifications only. Integration
  with remote push services (Apple APNs, Google FCM, Windows WNS) is excluded.
- **Inline Text Input Fields in Toasts:** Quick-reply text fields inside notification banners are
  deferred to a future capability extension.
- **Synthesizer / Audio Streamer:** `SoundKind` provides short acoustic cues only. High-fidelity
  media playback or streaming is explicitly governed by CAP-020 (B-173).

---

## 10. Open questions & resolution path

1. **Linux Flatpak / Snap Sandboxing:** Does `org.freedesktop.Notifications` work inside sandboxed
   environments?
   *Resolution:* Yes. The notification portal (`org.freedesktop.portal.Notification`) uses an
   identical signature and is transparently routed by D-Bus proxies.
2. **Notification History / Center Queries:** Can apps query past notifications stored in Action Center?
   *Resolution:* No. Notification history is OS-private on several platforms. The contract governs
   outbound posting and immediate interaction only.
