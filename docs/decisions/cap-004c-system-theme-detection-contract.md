# Decision Contract: CAP-004c System Light/Dark Theme Detection, Change Events, and Capability Reporting

- **ID:** B-231 / CAP-004c
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L4 cap-004c-system-theme-detection
- **Scope:** `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-mock,native-gui-win32,native-gui-gtk,native-gui-cocoa}/src/lib.rs`

---

## 1. Context and Problem Statement

Modern desktop operating systems (Windows 10/11, macOS Mojave+, GNOME/KDE Linux) allow users to switch their system-wide appearance between Light and Dark modes. High-quality native applications must:
1. Detect the user's ambient system appearance preference at launch.
2. React promptly to dynamic system appearance switches without requiring an application restart.
3. Respect application autonomy: applications must be able to adopt the system theme automatically, lock to a specific mode, or offer user-controlled overrides.

Platform mechanisms for theme detection differ substantially:
- **Win32:** System theme state is held in the Windows Registry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` and signaled via top-level broadcast `WM_SETTINGCHANGE` (with `lParam` pointing to `"ImmersiveColorSet"`).
- **Linux (GTK4):** Theme preference is reflected through `GtkSettings` properties (`gtk-application-prefer-dark-theme`, `gtk-theme-name`) or via the XDG Desktop Portal `org.freedesktop.portal.Settings` (`org.freedesktop.appearance.color-scheme`).
- **macOS (Cocoa):** System appearance is governed by `NSApp.effectiveAppearance` (`NSAppearanceNameAqua` vs. `NSAppearanceNameDarkAqua`) and broadcast across the system via `NSDistributedNotificationCenter` with `AppleInterfaceThemeChangedNotification`.
- **Headless / CI (Mock):** Live host OS inspection during automated tests creates non-hermetic, flaky test runs. Tests must use deterministic programmatic injection.

This contract specifies the normative behavior for `ThemeCapabilities`, the non-coercive event model of `UiEvent::ThemeChanged`, native platform detection bridges, deduplication, and Mock injection.

---

## 2. Theme Capabilities Discovery Model

### 2.1 The `ThemeCapabilities` Bitfield

Not all platforms, windowing backends, or execution environments support theme detection or change broadcasts. The library exposes capability discovery through `ThemeCapabilities`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeCapabilities {
    /// True if the backend can inspect the current host OS light/dark theme.
    pub system_detection: bool,
    /// True if the backend receives and dispatches OS theme change events at runtime.
    pub change_events: bool,
}

impl ThemeCapabilities {
    pub const fn none() -> Self {
        Self { system_detection: false, change_events: false }
    }

    pub const fn all() -> Self {
        Self { system_detection: true, change_events: true }
    }
}
```

### 2.2 Honest Querying Without False Advertising

- The capability query is accessible on `Ui`:
  `ui.theme_capabilities() -> ThemeCapabilities`
- Default trait implementation on `Backend` returns `ThemeCapabilities::none()`.
- A backend MUST NOT advertise `system_detection: true` unless it can reliably differentiate between light and dark modes on the running host.
- A backend MUST NOT advertise `change_events: true` unless it has an active notification bridge in place.

---

## 3. `UiEvent::ThemeChanged` Event Semantics

### 3.1 Event Definition

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    // ...
    /// The ambient operating system theme mode transitioned.
    ThemeChanged {
        mode: ThemeMode,
    },
    // ...
}
```

### 3.2 Non-Coercive Notification Policy

`UiEvent::ThemeChanged` is strictly **informational**:
1. Receiving `UiEvent::ThemeChanged { mode }` **does not** automatically mutate the active application theme.
2. The active `Theme` used for widget styling changes **only** when the application explicitly calls:
   `ui.set_theme_mode(new_mode)` or `ui.set_theme(Theme::for_mode(new_mode))`
3. This design guarantees that applications with user-selected theme preferences (e.g., an editor locked to "High Contrast Dark") are never overridden against the user's explicit preference.

```
Operating System Theme Switch
             │
             ▼
[ Native Message / Signal ] ──> De-duplication Check
                                         │
                                         ▼
                            [ UiEvent::ThemeChanged ]
                                         │
                                         ▼
                               Application Handler
                                  /            \
                           Follow System?    Ignore?
                              /                \
                     Call ui.set_theme_mode()  Do Nothing
```

---

## 4. Win32 Platform Bridge

### 4.1 Registry Reading

On Windows 10/11:
- Key: `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
- Value: `AppsUseLightTheme` (`REG_DWORD`)
- Value `0` indicates Dark Mode; value `1` indicates Light Mode.
- Implemented via `RegGetValueW` using `RRF_RT_REG_DWORD`.
- Missing keys or reading errors default safely to `ThemeMode::Light`.

### 4.2 Message Pump Interception

- Top-level windows intercept `WM_SETTINGCHANGE`:
  ```rust
  if msg == WM_SETTINGCHANGE {
      if let Some(new_mode) = self.read_system_theme_mode() {
          if new_mode != self.last_reported_system_theme {
              self.last_reported_system_theme = new_mode;
              self.event_queue.push(UiEvent::ThemeChanged { mode: new_mode });
          }
      }
  }
  ```

---

## 5. GTK4 and Linux Desktop Bridge

### 5.1 Settings Resolution

GTK4 backends resolve appearance preference through two complementary tiers:
1. **Tier 1: `GtkSettings`**
   - Property `gtk-application-prefer-dark-theme` (boolean).
   - Property `gtk-theme-name`: checked for standard dark theme substrings (`"dark"`, `"Adwaita-dark"`, `"Yaru-dark"`).
2. **Tier 2: XDG Desktop Portal `Settings`**
   - Interface `org.freedesktop.portal.Settings`, namespace `org.freedesktop.appearance`, key `color-scheme`.
   - `0`: No preference, `1`: Prefer dark, `2`: Prefer light.

### 5.2 Signal Bridging

- Connects to GLib notify signals:
  `g_signal_connect(settings, "notify::gtk-application-prefer-dark-theme", ...)`
- State transitions are checked against `last_reported_system_theme` and queued as `UiEvent::ThemeChanged`.

---

## 6. macOS Cocoa Bridge

### 6.1 Appearance Resolution

On macOS 10.14+:
- Evaluates `NSApp.effectiveAppearance`:
  ```objc
  NSAppearanceName bestMatch = [NSApp.effectiveAppearance 
      bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]];
  ThemeMode mode = [bestMatch isEqualToString:NSAppearanceNameDarkAqua] 
      ? ThemeMode::Dark : ThemeMode::Light;
  ```

### 6.2 Distributed Notification Observer

- Registers an observer with `[NSDistributedNotificationCenter defaultCenter]`:
  - Notification Name: `@"AppleInterfaceThemeChangedNotification"`
- When received, re-evaluates `effectiveAppearance` and dispatches `UiEvent::ThemeChanged`.
- The observer is cleanly unregistered and released on backend teardown (`Drop`).

---

## 7. Deterministic Mock Injection Protocol

### 7.1 Hermetic Test Invariants

To avoid flaky tests caused by running CI suites on machines with dark or light modes:
1. `MockBackend::new()` initializes with:
   - `theme_capabilities = ThemeCapabilities::none()`
   - `system_theme_mode = None`
2. Zero OS API or registry reads are performed in the Mock backend.

### 7.2 Programmatic Injection API

```rust
impl MockBackend {
    /// Injects an OS system theme mode for deterministic test fixtures.
    pub fn inject_system_theme_mode(&mut self, mode: ThemeMode) {
        self.capabilities.system_detection = true;
        self.capabilities.change_events = true;
        self.system_theme = Some(mode);
        self.push_event(UiEvent::ThemeChanged { mode });
    }
}
```

Calling `inject_system_theme_mode` updates the state, sets capability flags, and queues the change event into the mock event queue.

---

## 8. Deduplication, Debouncing, and Polling Prevention

1. **State Seeding at Construction:** Backends query the system theme mode once during window initialization to seed `last_reported_system_theme`. No `ThemeChanged` event is emitted at launch unless the mode changes post-initialization.
2. **Redundant Broadcast Suppression:** Operating systems frequently fire multiple `WM_SETTINGCHANGE` or `notify` bursts for a single user toggle. Backends MUST filter out repeat notifications where `new_mode == last_reported_system_theme`.
3. **Polling Prohibition:** Backends MUST NOT poll registry keys or system settings in timer loops. All updates must be strictly event-driven.

---

## 9. Error Resilience and Fallback Strategies

| Hazard | Behavior |
|---|---|
| **Missing Win32 Registry Key** | Fallback to `ThemeMode::Light`, log informational trace, zero panic. |
| **XDG Portal Service Unavailable** | Fallback to `GtkSettings` inspection; if absent, advertise `ThemeCapabilities::none()`. |
| **macOS Version < 10.14** | Report `ThemeCapabilities::none()`; system theme returns `None`. |
| **High Contrast Accessibility Mode** | When Windows High Contrast is active (`SPI_GETHIGHCONTRAST`), system theme detection signals `ThemeMode::Dark` or `Light` based on background luminance, but flags `high_contrast: true`. |

---

## 10. Conformance Test Suite

The following 15 normative test scenarios define compliance with CAP-004c:

- **`CAP-THM-001` (Fresh Mock Baseline):** A freshly instantiated `MockBackend` reports `theme_capabilities() == ThemeCapabilities::none()` and `system_theme_mode() == None`.
- **`CAP-THM-002` (Mock Injection Event Delivery):** Invoking `inject_system_theme_mode(ThemeMode::Dark)` queues `UiEvent::ThemeChanged { mode: ThemeMode::Dark }`.
- **`CAP-THM-003` (Mock Injection Capabilities):** After injection, `theme_capabilities().system_detection` and `change_events` are both `true`.
- **`CAP-THM-004` (Mock System Theme Mode Readback):** After injecting `ThemeMode::Light`, `ui.system_theme_mode()` returns `Some(ThemeMode::Light)`.
- **`CAP-THM-005` (Non-Coercive Invariant):** Receiving `UiEvent::ThemeChanged { mode: ThemeMode::Dark }` does not change `ui.theme_mode()`, which remains at its prior setting until `set_theme_mode` is called.
- **`CAP-THM-006` (Deduplication of Identical Mode):** Consecutive identical mode signals from the OS do not dispatch duplicate `UiEvent::ThemeChanged` events.
- **`CAP-THM-007` (Win32 Registry Mode Extraction):** Emulating registry value `AppsUseLightTheme = 0` resolves to `ThemeMode::Dark`; value `1` resolves to `ThemeMode::Light`.
- **`CAP-THM-008` (Win32 Registry Key Missing Fallback):** Simulating a missing `Personalize` key gracefully returns `ThemeMode::Light` without panicking.
- **`CAP-THM-009` (Win32 `WM_SETTINGCHANGE` Bridge):** Dispatching `WM_SETTINGCHANGE` with a mutated registry value emits `UiEvent::ThemeChanged`.
- **`CAP-THM-010` (Win32 `WM_SETTINGCHANGE` No-Op):** Dispatching `WM_SETTINGCHANGE` when the registry value has not changed generates zero events.
- **`CAP-THM-011` (GTK4 Dark Setting Detection):** Setting `gtk-application-prefer-dark-theme = true` on `GtkSettings` resolves `system_theme_mode() == Some(ThemeMode::Dark)`.
- **`CAP-THM-012` (GTK4 Dark Theme Name Fallback):** With preference false but `gtk-theme-name = "Adwaita-dark"`, detection resolves to `ThemeMode::Dark`.
- **`CAP-THM-013` (Cocoa `effectiveAppearance` Mapping):** `NSAppearanceNameDarkAqua` maps to `ThemeMode::Dark`; `NSAppearanceNameAqua` maps to `ThemeMode::Light`.
- **`CAP-THM-014` (Cocoa Observer Teardown):** Dropping `CocoaBackend` successfully removes the distributed notification observer.
- **`CAP-THM-015` (Zero Polling Invariant):** Verifying with execution trace that no periodic timer or tick handler polls system appearance state.
