# CAP-018 contract: system audio and haptic feedback

- **Backlog row:** B-171 (CAP-018), lane L14 (cap-contracts-c) of the 2026-09-28 wave-16 concurrent dispatch.
- **Status:** **design contract landed 2026-09-28 - implementation NOT started.** This document
  is the acceptance contract an implementation row must satisfy. No API named in section 3 exists
  in `src/` yet unless section 2 explicitly records it as shipped.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`sound`; summary row line 108, detail row
  line 137), `docs/decisions/cap-007-tray-taskbar-notifications-contract.md` (notification sound
  boundary), `docs/decisions/cap-020-media-playback.md` (bounded media playback deferral and kill
  criteria), `docs/decisions/cap-019-pen-touch-input-contract.md` (pointer, touch, and stylus input),
  `crates/native-gui-core/src/ui.rs` (`display_capabilities`, `theme_capabilities`, `task_proxy`), `crates/native-gui-core/src/error.rs`
  (`UnsupportedCapability`), `crates/native-gui-mock/src/lib.rs`, `docs/backlog.md` (B-171, B-160, B-173).

## 1. Problem statement

Desktop applications frequently need to communicate non-visual, immediate sensory cues to users:
alerting them to an invalid input, confirming a completed background task, snapping an object to an
alignment guideline, or acknowledging a drag threshold.

Currently, `native-gui` has:
1. **No system audio cue mechanism.** The wxWidgets `sound` sample audit notes that while heavy media
   playback was formally deferred in `docs/decisions/cap-020-media-playback.md` due to codec and
   dependency complexity, simple system alert beeps and semantic system event sounds (e.g. error,
   warning, notification, asterisk, exclamation) remain completely unaddressed in the portable API.
2. **No haptic or tactile feedback surface.** Modern operating systems and input hardware (macOS Force
   Touch trackpads, Windows Precision Haptic Touchpads, surface pens, and touchscreens) provide rich
   tactile actuators. Applications providing drawing canvases, sliders, and drag-and-drop operations
   cannot trigger physical confirmation pulses.
3. **No capability discovery or testability for sensory cues.** There is no typed way to discover
   whether the host platform supports tactile feedback or named sound themes, nor any headless Mock
   substrate to verify that an application emits the correct audio or tactile cue at the proper step
   in a workflow.

This contract specifies a lean, zero-external-dependency, backend-agnostic audio and haptic feedback
service. It strictly isolates lightweight OS alert sounds and tactile pulses from heavyweight media
playback.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Capability reporting pattern | `DisplayCapabilities`, `ArtCapabilities`, `ThemeCapabilities` with `none()`/`all()` and query methods | `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/ui.rs` |
| Structured error contract | `GuiError::UnsupportedCapability(String)`, `GuiError::Backend(String)` | `crates/native-gui-core/src/error.rs` |
| Async / task dispatch | `UiProxy`, `TaskEvent`, `Ui::task_proxy`, `Ui::drain_task_commands` (B-149) | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` |
| Mock inspection pattern | `MockBackend` records calls (e.g. `confirm_requests`, `shown`, `cursor_requests`) for deterministic assertion | `crates/native-gui-mock/src/lib.rs` |
| Audio playback | **Deferred / Not shipped.** B-173 (`docs/decisions/cap-020-media-playback.md`) evaluated and deferred media playback. No `sound` or `beep` API exists in `src/`. | `docs/decisions/cap-020-media-playback.md` |
| Haptic feedback | **Not shipped.** Pointer and touch contracts (`docs/decisions/cap-019-pen-touch-input-contract.md`) cover input samples, pressure, and gestures, but no output tactile actuation exists. | `docs/decisions/cap-019-pen-touch-input-contract.md` |

## 3. Contract vocabulary (proposed - validated at implementation)

The audio and haptic feedback service lives directly on `Backend` and is projected via `Ui`:

```rust
/// Capabilities report for system audio and tactile/haptic feedback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioHapticCapabilities {
    /// Host can emit a standard terminal or system alert beep.
    pub system_beep: bool,
    /// Host can play named semantic OS sound events (Info, Warning, Error, Question).
    pub named_sound_events: bool,
    /// Host hardware supports general tactile confirmation pulses (e.g. trackpad tap).
    pub haptic_tactile: bool,
    /// Host hardware supports alignment/snapping haptic cues.
    pub haptic_alignment: bool,
    /// Host hardware supports discrete level/interval stepped haptic feedback.
    pub haptic_level_change: bool,
}

impl AudioHapticCapabilities {
    pub const fn none() -> Self {
        Self {
            system_beep: false,
            named_sound_events: false,
            haptic_tactile: false,
            haptic_alignment: false,
            haptic_level_change: false,
        }
    }

    pub const fn all() -> Self {
        Self {
            system_beep: true,
            named_sound_events: true,
            haptic_tactile: true,
            haptic_alignment: true,
            haptic_level_change: true,
        }
    }
}

/// Standardized operating system semantic sound events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundEvent {
    /// Basic default terminal / alert beep.
    Beep,
    /// Informational or asterisk event sound.
    Information,
    /// Warning or exclamation alert sound.
    Warning,
    /// Critical error or hand alert sound.
    Error,
    /// Interrogative prompt or question sound.
    Question,
    /// Standard incoming user notification chime.
    Notification,
    /// Action completed confirmation cue.
    ActionCompleted,
}

/// Tactile / haptic feedback patterns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HapticFeedback {
    /// A single generic transient pulse.
    Generic(HapticIntensity),
    /// Cue indicating an item or guide has snapped to an alignment edge.
    Alignment,
    /// Cue indicating a discrete threshold or level step has been crossed (e.g. slider tick).
    LevelChange,
    /// Multi-pulse or resonant confirmation of a successful operation.
    Success,
    /// Warning or resistance pulse.
    Warning,
    /// Abortive or failure double-pulse.
    Failure,
}

/// Intensity parameter for generic haptic pulses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HapticIntensity {
    Light,
    Medium,
    Heavy,
}
```

### Typed Error and Refusal Identifiers

When an unsupported sound or haptic feedback invocation is made without the corresponding capability,
the backend returns `GuiError::UnsupportedCapability(id)` with one of the following stable string identifiers:

- `"audio_system_beep"`: System alert beep is not supported by the environment.
- `"audio_named_sound"`: Named OS sound event playback is not supported.
- `"haptic_tactile"`: General tactile feedback actuation is unavailable.
- `"haptic_alignment"`: Alignment snapping haptics are unavailable.
- `"haptic_level_change"`: Level-change tick haptics are unavailable.

## 4. Key architectural & behavioral specifications

### 4.1 Non-blocking asynchronous dispatch

Audio and haptic feedback invocations must be **strictly non-blocking and fire-and-forget**. Under no
circumstances may `Ui::play_sound` or `Ui::perform_haptic_feedback` block the UI event loop waiting for
an audio buffer to drain or a mechanical actuator cycle to conclude.

- Audio playback dispatches directly to the asynchronous OS sound engine (e.g. Win32 `PlaySoundW` with
  `SND_ASYNC`, GTK `gdk_surface_beep` or libcanberra async, macOS `NSSound` async).
- Haptic feedback is posted immediately to the hardware driver pipeline (macOS `NSHapticFeedbackPerformer`,
  Windows `SimpleHapticsController`).

### 4.2 System policy and accessibility respect

The library respects the host user's accessibility and telemetry configurations:
- **Audio accessibility:** If the user has configured "Show sounds visually" (Sound Sentry on Windows /
  visual bell on Linux), the OS handles the visual accompaniment naturally because the library delegates
  to the standard native API rather than writing directly to an audio output device.
- **Mute and volume:** System sound events inherit master, notification, and theme volume curves. The
  library never attempts to override the user's volume settings.
- **Haptic enable state:** If haptic feedback is disabled globally in OS accessibility settings or
  device settings, the native call is either a hardware no-op or gracefully omitted without error.

### 4.3 Deterministic Mock semantics

To enable robust headless testing of applications relying on feedback cues:
1. `MockBackend` maintains a record of invocations:
   ```rust
   pub struct MockBackend {
       // ... existing fields ...
       pub played_sounds: Vec<SoundEvent>,
       pub performed_haptics: Vec<HapticFeedback>,
       pub audio_haptic_caps: AudioHapticCapabilities,
   }
   ```
2. By default, `MockBackend` enables all capabilities (`AudioHapticCapabilities::all()`) and synchronously
   records every call into `played_sounds` and `performed_haptics`.
3. Test suites can configure forced refusals via `mock.set_audio_haptic_capabilities(AudioHapticCapabilities::none())`
   to assert that callers correctly handle or report `GuiError::UnsupportedCapability`.

### 4.4 Thread ownership and async integration

`Ui::play_sound` and `Ui::perform_haptic_feedback` are callable from the UI thread. For background tasks
running on worker threads via `UiProxy` (B-149), applications communicate completion via `TaskEvent::Finished`,
allowing the UI thread callback to issue the sensory cue. The library does not require a background thread
audio bridge.

## 5. Per-backend support matrix

`T` = implementation target (capability flag set after verified runtime evidence),
`G` = typed gate (`GuiError::UnsupportedCapability` returned),
`-` = structurally unavailable on host platform.

| Capability | Mock | Win32 | GTK4 (Linux) | Cocoa (macOS) |
|---|---|---|---|---|
| `system_beep` | T | T (`MessageBeep(0xFFFFFFFF)`) | T (`gdk_surface_beep` / `XBell`) | T (`NSBeep()`) |
| `named_sound_events` | T | T (`PlaySoundW(SND_ALIAS)`) | T (`libcanberra` / Freedesktop Sound) | T (`NSSound soundNamed:`) |
| `haptic_tactile` | T | T (`SimpleHapticsController`)* | G / - (X11/Wayland desktop) | T (`NSHapticFeedbackManager`) |
| `haptic_alignment` | T | T (`FeedbackType::Contact`) | G / - | T (`NSHapticFeedbackPatternAlignment`) |
| `haptic_level_change` | T | T (`FeedbackType::Click`) | G / - | T (`NSHapticFeedbackPatternLevelChange`) |

*\*Note on Win32 haptics:* Windows Precision Touchpad and Pen haptics require Windows 11 SDK / WinRT
`Windows.Devices.Haptics`. On Windows systems without haptic hardware, `haptic_tactile` dynamically reports
`false` and returns `GuiError::UnsupportedCapability("haptic_tactile")`.

## 6. Honesty rules and error contract

1. **No fake sound or silent failure when unsupported.** If a platform backend lacks audio integration
   or haptic actuators, the corresponding capability flag must report `false`. Direct calls must return
   `GuiError::UnsupportedCapability("<identifier>")`.
2. **No custom audio engine.** This contract explicitly prohibits linking `miniaudio`, `cpal`, `rodio`,
   or shipping audio decoders into the base `native-gui` crate. Only OS-native facilities are permitted.
3. **No blocking.** Audio or haptic requests must return immediately. If a platform API is inherently
   synchronous and slow, the backend must dispatch it to an internal worker thread or skip it.
4. **Mock inspection.** The Mock backend must provide inspecting accessors `mock.played_sounds()` and
   `mock.performed_haptics()`, plus `mock.clear_feedback_history()`.

## 7. Implementation plan (Mock first)

- **Phase 1: Shared vocabulary & Mock implementation.**
  - Define `AudioHapticCapabilities`, `SoundEvent`, `HapticFeedback`, `HapticIntensity` in `src/feedback.rs`.
  - Add `Backend::audio_haptic_capabilities`, `Backend::play_sound`, `Backend::perform_haptic_feedback`.
  - Implement full recording and capability manipulation in `MockBackend`.
  - Unit tests verifying Mock records and error gates in `crates/native-gui/tests/functional_flow.rs`.
- **Phase 2: macOS Cocoa implementation.**
  - Wire `NSBeep()` for `SoundEvent::Beep`.
  - Map `SoundEvent` variants to system sound names (`NSSound soundNamed:@"Hero"`, @"Bottle", etc.).
  - Map `HapticFeedback` to `NSHapticFeedbackManager` `defaultPerformer` using `performFeedbackPattern:performanceTime:`.
- **Phase 3: Windows Win32 implementation.**
  - Wire `MessageBeep(MB_OK)` / `MB_ICONERROR` / `MB_ICONWARNING` / `MB_ICONINFORMATION` for `SoundEvent`.
  - Probe Windows Haptics via WinRT if enabled, or gate cleanly when running on standard mice/keyboards.
- **Phase 4: Linux GTK4 implementation.**
  - Wire `gdk_surface_beep` on active window surface for `SoundEvent::Beep`.
  - Optional `libcanberra` probe or freedesktop sound theme spec integration. Return typed refusal if sound daemon is unreachable.
  - Return typed refusal `haptic_tactile` for haptics.

## 8. Acceptance criteria (traceable to B-171)

1. `AudioHapticCapabilities` correctly exposes `system_beep`, `named_sound_events`, and haptic flags.
2. `Ui::play_sound` and `Ui::perform_haptic_feedback` execute without blocking the UI event loop.
3. In headless/test builds, `MockBackend` records all sound events and haptic cues in insertion order.
4. Missing capabilities return exact typed error identifiers: `"audio_system_beep"`, `"audio_named_sound"`,
   `"haptic_tactile"`, `"haptic_alignment"`, `"haptic_level_change"`.
5. No new binary crate dependencies (such as media players or codec crates) are added to `Cargo.toml`.

## 9. Boundaries (explicitly out of scope)

- **Arbitrary file playback:** Loading MP3, OGG, WAV, or FLAC files from arbitrary disk paths or network
  URLs is out of scope (covered by the B-173 media playback evaluation).
- **Audio synthesis and mixing:** Polyphonic synthesizers, sound effect pitch/pan adjustments, and 3D
  spatial audio are out of scope.
- **Continuous haptic vibration:** Continuous motor vibration patterns (gamepad rumble / force feedback
  joysticks) belong to dedicated game input crates (e.g. `gilrs`), not native desktop GUI controls.
- **Microphone / audio capture:** Audio input and speech recognition are strictly separate capabilities.

## 10. Open questions and risks

1. **Linux sound theme daemon availability.** Desktop Linux distributions vary widely in sound theme
   support (PulseAudio vs PipeWire vs minimal window managers). Falling back cleanly to `gdk_surface_beep`
   is essential so headless or minimal environments never hang or crash.
2. **WinRT haptics dependency footprint.** Integrating `Windows.Devices.Haptics` requires WinRT bindings
   in `windows` crate features. The implementation must ensure compile times and binary size remain
   acceptable, or conditionally gate haptics behind a feature flag if needed.
3. **Trackpad focus requirement.** On macOS, `NSHapticFeedbackPerformer` generally requires the view to
   be under the cursor or active in the window responder chain. The implementation must verify whether
   window-level actuation functions without an active mouse cursor event.
