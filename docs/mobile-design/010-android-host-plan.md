# MOB-DESIGN-010 - Android Host Implementation Plan

| Field | Value |
|---|---|
| Item | B-141 (MOB-DESIGN-010) |
| Status | Design complete - 2026-09-25 |
| Lane | L8 mobile design B (wave 2026-09-25) |
| Implements | `docs/platforms/mobile-platform-five-year-plan.md` Bet 2 (Android as first production backend), section 4 (sequencing), section 8 gates Y2 Q1-Q4 |
| Depends on | B-132/001 (`mobile/android/` layout, ABI policy), B-133/002 (lifecycle state machine), B-134/003 (`MobileHostBackend`), B-135/004 (viewport metrics), B-136/005 (capability IDs), B-137/006 (resource handles), B-138/007 (proxy), B-139/008 (bridge ABI), B-140/009 (simulator) |
| Related rows | B-105 (spike consumes this plan's slice), B-108 (implements it), B-109 (widget catalog), B-110 (services), B-111 (beta/GA), B-143 (manifest scenarios) |

This is the file-by-file implementation plan for the Android host: Activity and
View ownership, Kotlin class list, Rust entry points, the lifecycle callback
table, JNI registration, main-thread scheduling, saved-state and process-death
strategy, document-provider integration, the emulator/device matrix, the first
native control set, and the vertical-slice checklist. Nothing here is
implemented by this design row; B-108/B-109 execute it.

---

## 1. Scope and non-goals

**In scope:** everything needed for the first working Android slice and the
structure the later Android rows extend: packaging tree, class/entry-point
names, callback tables, threading, restoration, document flow, test matrix,
commands.

**Non-goals (per the row):**

- No theme/styles/product decisions beyond what `Styles.xml` must do to make
  controls usable; no Material adoption mandate.
- No widget catalog beyond section 8's tranche - the rest is B-109.
- No Jetpack Compose anywhere (plan section 6 item 3); Android Views only.
- No Kotlin/Java or Gradle files under `src/`, `examples/`, or
  `mobile/reference/` (001 D5).
- No generated bindings/codegen in this phase (001 D7, 008 section 10).

---

## 2. Ownership model (who owns what)

| Thing | Owner | NOT owned by |
|---|---|---|
| Widget graph, `WidgetId`s, application state | Rust (`Ui` + `Application`, 002) | Kotlin |
| Native control instances (`View`s) for the current generation | Kotlin `NgrsViewHost` registry (`widget_id -> View`) | Rust (Rust never holds a `View`/`jobject`) |
| Lifecycle callbacks | Kotlin `NgrsActivityDelegate` (thin) | Rust (it receives normalized `UiHost` calls) |
| Application state / persistence | the app's shared Rust core (`Application::lifecycle` + `data_dir`) | the Activity |
| Content root view | the Activity (`setContentView`) | the SDK module |
| Command batches | 008 ABI, encoded by Rust, applied by Kotlin on the main thread | app code |

Ownership rules:

1. The Activity is lifecycle glue only: it forwards callbacks and owns its
   content root. It contains no widget logic and no direct native control
   creation.
2. Rust never stores a JNI reference to a `View`; the registry above is the
   only place view identity lives (008 section 1: no native pointers in the
   ABI).
3. `UiHost` is the single dispatch owner (002 section 6); Kotlin calls only
   `NgrsHost`/`NgrsRuntime` APIs, which call the Rust entry points.
4. On detach, `NgrsViewHost` drops its registry; on attach, it is rebuilt from
   the Rust-side replay (003 section 3.3).

---

## 3. File-by-file plan

### 3.1 Gradle project (per 001 section 5.1; all paths under `mobile/android/`)

| File | Contents |
|---|---|
| `settings.gradle.kts` | `pluginManagement` + `dependencyResolutionManagement` repos; `include(":nativegui", ":app")` |
| `build.gradle.kts` (root) | AGP/Kotlin plugin versions pinned; shared `compileSdk`/`minSdk` constants exposed to modules |
| `gradle.properties` | `android.useAndroidX=true`, JVM args, `org.gradle.configuration-cache=true` |
| `gradle/wrapper/gradle-wrapper.properties` + wrapper JAR | pinned Gradle version (the one checked-in binary exception, 001 D6) |
| `nativegui/build.gradle.kts` | Android library module: `namespace = "dev.nativegui.mobile"`; `minSdk`/`compileSdk` from root; `externalNativeBuild` is NOT used - instead a Gradle task runs `cargo ndk` (section 7.1) and stages outputs into `src/main/jniLibs/arm64-v8a` + `x86_64`; AAR metadata (`minCompileSdk`), no resources beyond `AndroidManifest.xml` |
| `nativegui/src/main/AndroidManifest.xml` | empty permissions (no `INTERNET` etc. until a row needs it); no Activities declared in the SDK module |
| `nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsHost.kt` | JNI facade (section 5) |
| `nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsRuntime.kt` | session lifecycle orchestration + threading (sections 6, 9) |
| `nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsActivityDelegate.kt` | maps Activity callbacks to `NgrsRuntime` (section 9) |
| `nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsViewHost.kt` | `HostAdapter` implementation: widget registry + batch application (section 5.3) |
| `nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsLayout.kt` | `ViewGroup` subclass placing children at Taffy-computed rects (section 8.2) |
| `nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsMetrics.kt` | `DisplayMetrics`/insets/window metrics → `ViewportMetrics` payload (004 section 4; section 6.2) |
| `nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsDocuments.kt` | Activity Result wiring for open/save (section 10; lands with B-110, stub registered from day one) |
| `nativegui/src/test/kotlin/...` | Kotlin unit tests for the batch decoder + registry (golden vectors from 008 section 10.2) |
| `app/build.gradle.kts` | sample app module; depends on `:nativegui`; signing config references environment (no material in-repo, 001 D6) |
| `app/src/main/AndroidManifest.xml` | `MainActivity` (exported), `android:configChanges` deliberately NOT set (section 9.3) |
| `app/src/main/kotlin/dev/nativegui/sample/MainActivity.kt` | thin Activity: `NgrsRuntime` + `NgrsActivityDelegate`, nothing else |
| `app/src/main/res/...` | launcher icon/labels only |

### 3.2 Rust side

| File | Contents |
|---|---|
| `src/backend/android.rs` | `pub struct AndroidBackend` implementing `Backend + MobileHostBackend`; JNI entry points (`JNI_OnLoad`, `ngrs_android_create/dispatch/destroy/abi_version`) per 008 section 8; batch codec lives in a shared module (008 section 10.1) |
| `src/backend/mod.rs` | gate: `#[cfg(all(target_os = "android", feature = "android-backend"))] pub mod android;` (001 section 4.2, frozen) |
| `mobile/reference/counter-core/` | shared reference app (001 D8) exercised by the `:app` sample and the Mock host (009) |

---

## 4. Minimum SDK / ABI / toolchain policy

| Decision | Value | Rationale |
|---|---|---|
| `minSdk` | **26** (Android 8.0) | Modern insets APIs usable without fallback forests; adaptive icon/`java.util.concurrent` assumptions safe; drops pre-2017 devices the plan never targets. Revisit only with pilot evidence (B-111). |
| `targetSdk` / `compileSdk` | current stable at implementation time (pinned in the version catalog) | Standard policy; no behavioral workarounds planned. |
| ABIs shipped | `arm64-v8a` (devices) + `x86_64` (emulators) | 001 section 5.1; 32-bit ABIs are **not** shipped (policy: add `armeabi-v7a` only on demonstrated pilot demand, B-111). |
| Rust targets | `aarch64-linux-android`, `x86_64-linux-android` | NDK triple mapping via `cargo ndk`. |
| NDK | r27+ pinned in CI; `cargo-ndk` pinned version | 16 KB page-size compliance era; reproducibility. |
| Kotlin / AGP / Gradle | version catalog with one pinned version line each | 001 D6: locked versions, no floating. |
| Java toolchain | 17 (AGP default) | no Java sources planned; Kotlin only. |

---

## 5. Kotlin surface and JNI registration

### 5.1 `NgrsHost` (the only JNI facade)

```kotlin
package dev.nativegui.mobile

internal object NgrsHost {
    init { System.loadLibrary("native_gui_mobile") }          // libnative_gui_mobile.so (001)

    external fun abiVersion(): Int                            // ngrs_mobile_abi_version() equivalent
    external fun create(config: ByteArray): Long              // 0 on refusal; see status codes
    external fun dispatch(handle: Long, batch: ByteArray): Int
    external fun destroy(handle: Long)
}
```

`create`'s `config` carries the 008 config buffer (ABI version, platform
facts for `DeviceProfile`); `dispatch` carries one encoded batch and returns
the 008 status code (`0` / first-failure index / negative reject code).

### 5.2 Registration table (JNI, via `RegisterNatives` in `JNI_OnLoad`)

| Kotlin method | JNI signature | Rust function (allowlisted, 008 section 8) | 008 direction |
|---|---|---|---|
| `abiVersion` | `()I` | `ngrs_android_abi_version` | - |
| `create` | `([B)J` | `ngrs_android_create` | inbound session |
| `dispatch` | `(J[B)I` | `ngrs_android_dispatch` | inbound batches |
| `destroy` | `(J)V` | `ngrs_android_destroy` | session end |

Rules: registration happens once in `JNI_OnLoad`; class and method names are
decoupled from Rust symbols so the exported surface stays exactly the
allowlist (008 section 8); no Kotlin method performs work beyond argument
checking and a call into Rust.

### 5.3 `HostAdapter` (Rust calls into Kotlin)

```kotlin
internal interface HostAdapter {
    /** Applies one outbound batch (008 section 3). Returns the status code. */
    fun applyBatch(batch: ByteArray): Int
}
```

`NgrsViewHost` implements it; `NgrsRuntime` passes it through `create` as a
global ref held by Rust (008 section 7 lifetime table). All methods run on the
main thread; `NgrsRuntime` asserts `Looper.myLooper() == Looper.getMainLooper()`
in debug builds and otherwise refuses off-main calls (counted, dropped - never
exceptions; 008 section 4.5).

---

## 6. Lifecycle callback mapping (normative)

### 6.1 Activity callbacks to `UiHost` (002 states)

| Android callback | Condition | `UiHost` call | Resulting state (002) |
|---|---|---|---|
| `onCreate` | session not attached | `attach(metrics)` (after `setContentView`) | Created -> Attached; `build` runs once; generation 1 |
| `onCreate` (recreated) | session detached | `attach(metrics)` | Detached -> Attached; generation + 1; native rebuild first (003) |
| `onStart` | - | *(absorbed; attach already happened in `onCreate`)* | - |
| `onResume` | Attached or Suspended | `resume(token)` | Active |
| `onPause` | Active | `suspend(token)` | Suspended; input stops |
| `onStop` | Suspended | *(absorbed)* | Suspended (unchanged) |
| `onDestroy` | `activity.isFinishing == true` | `terminate(token)` then `shutdown()` | Terminated; `finish()` once; channel closed (007 R6.3) |
| `onDestroy` | `isChangingConfigurations == true` | `detach(token)` | Detached; native registry dropped; `HostBound` ops fenced (007 R6.2) |
| `onTrimMemory(level)` | level >= `TRIM_MEMORY_RUNNING_LOW` | `memory_warning(token)` | callback-only (002) |
| `onNewIntent` | - | B-110 (deep links; not in this slice) | - |
| process killed | - | *no callback* | process ends; restoration is app-owned (002 section 8) |

Ordering guarantees: all rows execute synchronously on the main thread, in
callback order. Transport: `NgrsActivityDelegate` encodes each transition as
the matching 008 inbound lifecycle record (`0x01`-`0x06`, with the runtime's
locally tracked generation: first attach = 1, each reattach = +1) and calls
`NgrsHost.dispatch`; Rust-side, the batch handler applies it to `UiHost`, so
the table's call column names the Rust-side effect. A stale generation
surfaces as `GuiError::StaleAttachToken` (002) and is logged, never crash.

### 6.2 Metrics collection (`NgrsMetrics`)

- `size`: window logical size from `WindowMetrics` (API 30+) with a
  `DisplayMetrics` fallback path (minSdk 26) - logical units, not pixels
  (004 D2).
- `scale_factor`: `resources.displayMetrics.density` (004 D2).
- `safe_area`: `WindowInsetsCompat.systemBars()/cutout()` converted
  physical -> logical once (004 R2/R6).
- `keyboard`: from `WindowInsetsCompat.ime()` visibility + height
  (`visible=false` implies height 0, 004 section 4).
- `orientation`, `size_classes`: host-provided from configuration
  (`smallestScreenWidthDp` bucket), falling back to 004's `from_size`
  helpers only when a value is unavailable.
- `set_viewport` is called on metrics changes (rotation, IME show/hide,
  multi-window resize on API 30+); coalescing is 004 section 8's, not the
  host's job to queue.

### 6.3 Capability reporting (005)

`AndroidBackend::capabilities()` returns a complete `PlatformCapabilities`
map (005 D3) refreshed at `host_attach`/`set_viewport`; the slice reports:

| Capability ID (005) | Slice tier |
|---|---|
| `mob.c01.host_attach` / `host_detach` / `memory_warning` | `Portable` once the slice passes |
| `mob.c02.graph_rebuild`, `mob.c02.show_hide` | `Portable` once the slice passes |
| `mob.c03.viewport_relayout`, `mob.c03.keyboard_insets` | `Portable` once scenarios pass |
| `mob.c04.window_root`, `mob.c05.text_ime` | `Unsupported` until B-109/B-110 report otherwise |
| `mob.c09.ui_proxy` | `Portable` once S-001…S-014 run on device (007/009) |
| everything else | `Unsupported` with the 005 reason - never a silent no-op |

No tier moves without the B-143 scenario passing (005 D8/D9); nothing in this
plan may be quoted as shipped support before that.

---

## 7. Build and packaging

### 7.1 Native build step (Gradle -> cargo)

```kotlin
// nativegui/build.gradle.kts (shape)
val cargoNdkBuild = tasks.register<Exec>("cargoNdkBuild") {
    workingDir = rootProject.projectDir.parentFile.parentFile   // repo root
    commandLine("cargo", "ndk", "-t", "arm64-v8a", "-t", "x86_64",
        "-o", "mobile/android/nativegui/src/main/jniLibs",
        "build", "--release", "--features", "android-backend")
}
tasks.named("preBuild") { dependsOn(cargoNdkBuild) }
```

Frozen by 001 section 7; `jniLibs/` and `build/` are git-ignored (001 D6).

### 7.2 Commands (freeze these for docs and CI)

| Purpose | Command | Host |
|---|---|---|
| Backend type-check | `cargo check --target aarch64-linux-android --features android-backend` | Win/Linux (+NDK) |
| Backend clippy | `cargo clippy --target aarch64-linux-android --features android-backend --all-targets -- -D warnings` | Win/Linux (+NDK) |
| Native libs for the AAR | `cargo ndk -t arm64-v8a -t x86_64 -o mobile/android/nativegui/src/main/jniLibs build --features android-backend` | Win/Linux |
| AAR assembly | `./gradlew :nativegui:assembleDebug` (in `mobile/android/`) | +Android SDK |
| Sample install | `./gradlew :app:installDebug` + `adb shell am start -n dev.nativegui.sample/.MainActivity` | +device/emulator |
| Logs | `adb logcat -s NgrsHost NgrsRuntime` | +device/emulator |
| Golden-vector checks | `./gradlew :nativegui:testDebugUnitTest` (decoder vs 008 fixtures) | +SDK |

---

## 8. First native control tranche

### 8.1 The seven controls (plus structural scaffolding)

The row's "first seven native controls"; chosen as the union of the B-105
spike needs (label/button, text update, click) and the plan's Y2 Q1 gate
controls (label, button, checkbox, image, slider, progress), with TextInput
added because the gate's Y2 Q2 focus is text/IME and `set_text` on an input is
the proof-of-approach for text plumbing:

| # | `WidgetKind` | Android view | Notes |
|---|---|---|---|
| 1 | `Label` | `TextView` | text update via 008 `WidgetSetText`; no editable affordances |
| 2 | `Button` | `Button` | click -> 008 `WidgetClicked`; enabled/visible from batch |
| 3 | `TextInput` | `EditText` | `setText` with caret policy; text-changed -> `WidgetTextChanged`; full IME scenarios are B-109/Y2 Q2 |
| 4 | `Checkbox` | `CheckBox` | toggled -> `WidgetToggled`; `setChecked` |
| 5 | `Image` | `ImageView` | bitmap from app resources or a B-137 resource; **no decode pipeline in this slice** (B-109 owns it) |
| 6 | `Slider` | `SeekBar` | value change -> `WidgetValueChanged`; `setValue` |
| 7 | `ProgressBar` | `ProgressBar` (horizontal) | `setValue`; not interactive |

Structural prerequisites (not counted in the seven): `Window` -> the
Activity's content root (`NgrsLayout`), `Container` -> `NgrsLayout` instances
(nested), positioned by Taffy output.

Deferred to B-109: RadioButton (+`RadioGroup`), SpinBox, Separator, LinkLabel,
Tabs, ComboBox, DataList/ListView virtualization, DataGrid/TreeView/SplitPane
(expansion profile), DatePicker, Toolbar/actions.

### 8.2 `NgrsLayout` (absolute placement)

- A `ViewGroup` subclass; children are added/removed by batch ops
  (`WidgetCreate`/`WidgetAttach`/`WidgetRemove`).
- `onLayout` places each child at its Taffy-computed rect converted with
  004 `to_physical` (one conversion per native call; sizes clamp to >= 1 px).
- No native measurement feedback loop: layout inputs come from the Rust side
  only (004 D3).
- Accessibility: `NgrsViewHost` sets `contentDescription` / `importantForAccessibility`
  from the accessible-name fields when they land (B-110 MOB-C10); the slice
  sets `contentDescription` on Label/Button/TextInput from their text as a
  baseline (never empty for interactive controls).

### 8.3 Event mapping (native -> 008 inbound records)

| User action | Android callback (in `NgrsViewHost`) | 008 record |
|---|---|---|
| Button tap | `OnClickListener` | `0x10 WidgetClicked` |
| Checkbox toggle | `OnCheckedChangeListener` | `0x14 WidgetToggled` |
| Slider move | `OnSeekBarChangeListener` (progress from user) | `0x15 WidgetValueChanged` |
| Text edit commit | `TextWatcher` (user edits only; echo suppression by comparing to last applied text) | `0x11 WidgetTextChanged` |
| Enter/submit | `OnEditorActionListener` (IME action) | `0x12 WidgetTextSubmitted` |
| Focus change | `OnFocusChangeListener` | `FocusChanged` (portable event; a new inbound opcode is allocated additively in the 008 table when this lands with B-110 - number not yet assigned) |
| Resize | `onConfigurationChanged`/insets listener | `set_viewport` path (not a batch event) |

Echo rule: `setText` from a batch sets a "last applied" marker; `TextWatcher`
events matching that marker are suppressed, so a native round-trip never
echoes back into the app (the IME-composition rule from the desktop
`TextInput` work applies on top; full IME sequencing is B-109).

### 8.4 Position tracking for the vertical slice

The layout pipeline must be verifiable without pixel screenshots on CI: the
MetricsRecorder path (structural only, no pixels) lives outside this slice;
pixel-level evidence is captured by the device matrix (section 11) and
recorded per B-143's format.

---

## 9. Main-thread scheduling and rendering

1. **Entry points are main-thread-only.** `NgrsActivityDelegate` forwards
   callbacks on the main thread; `NgrsRuntime` wraps every native entry point
   call in a `debug`-build assertion and drops-with-count any off-main attempt
   (008 section 4.2, 003 section 6).
2. **Outbound batches apply inline** on the calling (main) thread; no
   `Handler` round-trip for batches (they are already main-thread). The
   `Handler(Looper.getMainLooper())` exists only for *inbound* wakeups:
   `UiProxy` posts -> `wake_handle` -> Kotlin schedules a main-thread
   `NgrsRuntime.pump()` (or relies on the next frame; slice uses the explicit
   post so completions surface without frame rate dependence).
3. **Rendering** is the platform's: `View` invalidation from batch ops; no
   custom renderer, no GL.
4. **Rotation** is deliberately handled by Activity recreation (no
   `android:configChanges` escape) so the detach/reattach path is exercised
   in every manual run (section 10.2).

## 10. Saved state, process death, and documents

### 10.1 Rotation (same process)

`onDestroy(isChangingConfigurations)` -> `detach`; new Activity `onCreate` ->
`attach`; native rebuild from retained specs (003); app state stays in Rust
memory. No saved-state payload is needed for this path; 002 OQ-2 (app-facing
restore payload) is answered **not in v1**: nothing app-visible is serialized,
and zero-flash is guaranteed by rebuilding before the first `HostAttached`
callback rather than by restoring views from a bundle.

### 10.2 Process death

- Android may kill the process while backgrounded; the next launch is a fresh
  process with a new `UiHost` and a new app instance (002 section 8).
- The framework guarantees nothing across process death; the reference app
  persists its counter through `Ui::app_data_dir()` (B-019 semantics) and
  reloads it in `build`, which is exactly 002 F4's scenario.
- `onSaveInstanceState` is used only for host-private transient facts
  (currently none planned); it must not carry widget state, widget ids, or
  handles (002: no serialized widget graph).

### 10.3 Document provider (B-137/B-110; stub wiring from the slice)

- Outbound: the adapted `FileChooserDialog` flow (008 `0x91 RequestDocumentOpen`
  / `0x92 RequestDocumentSave` for the later profile); `NgrsDocuments` starts
  `ActivityResultContracts.OpenDocument`/`CreateDocument` with MIME filters
  from the request payload.
- Inbound: the resolved URI stays inside the Kotlin layer (`nativeKey` slot);
  the glue calls the 008 section 3.6 mint RPC and `UiHost::create_resource(info)`
  allocates the `ResourceId` (006 section 4); the backend emits exactly one
  `UiEvent::ResourceSelected { widget_id, resource: Some(handle) }` per
  activation (006 section 7). Cancel emits `{ resource: None }` and mints
  nothing.
- Persistence: v1 grants are not persistable - `takePersistableUriPermission`
  is NOT called in this tranche; persisted-grant bookmarks are the later
  `mob.c07.bookmarks` capability (006 section 8, OQ-3 owner B-115).
- Read/write/length go through the 008 section 3.6 outbound RPCs keyed by
  `ResourceId`; refusals map to `ResourceError` (006 section 5).
- Answer to 006 OQ-4 (content-type provenance): the provider-supplied MIME
  wins; the host normalizes it to lowercase `type/subtype` with parameters
  stripped and passes `None` when the provider supplies nothing - the host
  never guesses.
- The slice registers `NgrsDocuments` but exercises it only in B-110; before
  that, `mob.c07.*` stays `Unsupported` (005).
- Capability IDs used: `mob.c07.document_picker`, `mob.c07.resource_handle`
  (005 section 3).

---

## 11. Emulator and device matrix (per plan Y2 gates)

| # | Configuration | Purpose | Gate |
|---|---|---|---|
| D1 | Physical ARM64 phone, stock Android (current stable - 1) | primary device evidence | Y2 Q1-Q4 |
| D2 | Physical ARM64 phone, OEM with IME variance (e.g. a second vendor) | keyboard/insets honesty (Y2 Q2) | Y2 Q2 |
| D3 | x86_64 emulator, API 26 | lowest supported SDK | Y2 Q1 |
| D4 | x86_64 emulator, current API | current-target behavior; insets API 30+ path | Y2 Q1 |
| D5 | Emulator with keyboard shown (soft IME) | `mob.c03.keyboard_insets` scenarios | Y2 Q2 |
| D6 | Low-memory emulator profile (`hw.ramSize` reduced) or `adb shell am send-trim-memory` | `memory_warning` path | Y2 Q3 |
| D7 | Repeated `adb shell am start` + rotation script | repeated recreate cycles stress (B-108) | Y2 Q3 |

Evidence format is B-143's; the slice must record: boot flow, click, text
update, rotation, detach/reattach, saved state, no-callback-after-teardown.

---

## 12. Vertical-slice checklist (acceptance for B-105/B-108)

| # | Step | Expected |
|---|---|---|
| V-1 | Launch sample app | `build` once; `HostAttached`; label + button visible at Taffy positions; `abiVersion()` matches `NGRS_ABI_VERSION` |
| V-2 | Tap the button | `WidgetClicked` -> app updates the label via `WidgetSetText`; native text updates once (no echo) |
| V-3 | Rotate device | `detach` (gen N) -> `attach` (gen N+1); same `WidgetId`s; counter preserved; `build_count == 1` (002 F2) |
| V-4 | Background/foreground | `suspend` then `resume`; no events delivered while suspended (002 F3); counter unchanged |
| V-5 | Force-stop and relaunch | fresh process; counter reloads from `data_dir` (002 F4) |
| V-6 | `adb shell am kill` while backgrounded, then relaunch | same as V-5; no old-generation callback reaches the new host (002 F5) |
| V-7 | Finish the Activity | `terminate` + `shutdown`; `finish()` once; later posts fail `Closed` (007 R6.3); no callback after teardown |
| V-8 | Dev-mode script that posts from a worker thread | token cancellation observed; `send_lossless` completion lands on the main thread; S-001/S-003 pass with `MockMobileHost`'s Android profile |

---

## 13. Answers to sibling open questions

| OQ | Owner row | Answer here |
|---|---|---|
| 002 OQ-1 (drop vs queue events while Suspended) | B-141/B-142 | Adopt 002's drop-and-count for Android; revisit only with pilot evidence (B-111). |
| 002 OQ-2 (app-facing restore payload) | B-108 | Not in v1: rotation relies on in-memory state + rebuild; process death uses app persistence (section 10). |
| 004 OQ-1 (keyboard policy switchable) | B-141/B-142 | Fixed resize policy for the slice (004 D4); overlay variant deferred to an expansion row. |
| 003 OQ-2 (runner methods available to mobile) | B-141/B-142 | Confirm 003 D3: not available; Android host uses `UiHost` only. |

---

## 14. Open questions and cross-dependencies

| # | Question / dependency | Owner |
|---|---|---|
| Q1 | Resolved by 006: mint via the 008 section 3.6 RPC + `UiHost::create_resource`; persisted grants deferred to `mob.c07.bookmarks` (B-115). | - |
| Q2 | Deep links / `onNewIntent` mapping and `mob.c08.*` reporting | B-110 |
| Q3 | Image decode/resource pipeline (`ImageView` sourcing) | B-109/B-137 |
| Q4 | Whether `NgrsHost`/`NgrsRuntime` stay `internal` or become public SDK API for adopters | B-111 |
| Q5 | NDK/AGP/Kotlin exact pinned versions and the CI image | B-106/B-108 |
| Q6 | Accessibility bridge (TalkBack) surface beyond `contentDescription` | B-110 (MOB-C10) |
| Q7 | 16 KB page-size verification job | B-106 |

Cross-dependencies: B-105 implements the slice on this plan; B-108/B-109/B-110
execute the file list; B-139's ABI tables are the source of every record
number used here; B-140's simulator runs V-1…V-8 headlessly before any device
run; B-143 owns the scenario IDs and evidence format for the matrix above.
