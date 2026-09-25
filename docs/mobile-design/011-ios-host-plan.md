# MOB-DESIGN-011 - iOS Host Implementation Plan

| Field | Value |
|---|---|
| Item | B-142 (MOB-DESIGN-011) |
| Status | Design complete - 2026-09-25 |
| Lane | L8 mobile design B (wave 2026-09-25) |
| Implements | `docs/platforms/mobile-platform-five-year-plan.md` Bet 3 (UIKit after the contract survives an early spike), section 4 (sequencing), section 8 gates Y3 Q4-Y4 Q4 |
| Depends on | B-132/001 (`mobile/apple/` layout, XCFramework policy), B-133/002 (lifecycle state machine), B-134/003 (`MobileHostBackend`), B-135/004 (viewport), B-136/005 (capability IDs), B-137/006 (resources), B-138/007 (proxy), B-139/008 (bridge ABI incl. the section 3.6 RPC surface), B-140/009 (simulator) |
| Related rows | B-105 (spike slice), B-113 (implements this plan), B-114 (widget catalog), B-115 (services), B-116 (beta/GA), B-143 (manifest scenarios) |

File-by-file implementation plan for the UIKit host: scene and application
callback mapping, `UIWindow`/`UIViewController` ownership, Xcode/XCFramework
layout, deployment target and architectures, the Swift/Objective-C surface,
main-thread scheduling, scene restoration, document-picker security scope, the
simulator/device matrix, and the first native control set. Nothing here is
implemented by this design row; B-113/B-114 execute it.

---

## 1. Scope and non-goals

**In scope:** the first working iOS slice and the structure later iOS rows
extend: packaging, class/entry-point names, callback tables, threading,
restoration, document flow, test matrix, commands.

**Non-goals:**

- No SwiftUI in the portable contract (plan section 6 item 3); UIKit only.
- No widget catalog beyond section 12's tranche (B-114 owns the rest).
- No tvOS/watchOS/Catalyst; iOS (and its simulator) only.
- No app-facing state-restoration payload: scene restoration stays host-private
  in v1 (section 9; answers 002 OQ-2).
- No generated bindings in this phase (001 D7).

---

## 2. Ownership model (who owns what)

| Thing | Owner | NOT owned by |
|---|---|---|
| Widget graph, `WidgetId`s, application state | Rust (`Ui` + `Application`, 002) | Swift |
| Native controls (`UIView`s) for the current generation | Swift `NgrsViewHost` registry (`widget_id -> UIView`) | Rust (no `UIView*` crosses the ABI, 008 section 1) |
| `UIWindow` and the root view controller | `NgrsSceneDelegate` (one window per scene, v1) | Rust |
| Scene/application callbacks | `NgrsSceneDelegate` / `NgrsAppDelegate` (thin) | Rust |
| Application state / persistence | the shared Rust core (`data_dir`, 002 section 8) | the scene |
| Security-scoped URL / content URL | Swift (`NgrsDocuments` + `NgrsViewHost` registry, keyed by `nativeKey`) | portable Rust types (006 D7) |
| Command batches | 008 ABI: encoded by Rust, applied by Swift on the main thread | app code |

Rules: the scene delegate is lifecycle glue only; Rust never retains an
Objective-C object other than the adapter (008 section 5); `UiHost` remains the
single dispatch owner (002 section 6); on detach the Swift registry drops every
`UIView` association (002 section 7, 003 section 3.3).

---

## 3. File-by-file plan

### 3.1 Apple project (per 001 section 5.2; all paths under `mobile/apple/`)

| File | Contents |
|---|---|
| `NativeGui/Package.swift` | Swift package `NativeGuiHost`; `binaryTarget(name: "NativeGuiKit", path: "../build/NativeGui.xcframework")`; header search path to `include/ngrs_mobile.h` (shipped inside the XCFramework slice); platforms `.iOS(.v16)`; no external dependencies |
| `NativeGui/Sources/NativeGuiHost/NgrsHostBridge.swift` | C interop layer: declares/imports `ngrs_mobile_abi_version`, `ngrs_host_create`, `ngrs_host_dispatch`, `ngrs_host_destroy`, `ngrs_resource_mint`; version check at startup |
| `NativeGui/Sources/NativeGuiHost/NGRSHostAdapter.h` | `@objc protocol NGRSHostAdapter` - **selector-frozen** (see 3.2); imported by the Swift implementation and referenced by Rust `objc2` code |
| `NativeGui/Sources/NativeGuiHost/NgrsAdapter.swift` | `final class NgrsAdapter: NSObject, NGRSHostAdapter` - implements `applyBatch` and the resource RPCs (008 section 3.6) |
| `NativeGui/Sources/NativeGuiHost/NgrsRuntime.swift` | session orchestration: create/destroy, main-thread assertion, `pump()`, lifecycle forwarding, metrics handoff |
| `NativeGui/Sources/NativeGuiHost/NgrsViewHost.swift` | widget registry + batch decode/apply (shared decoder rules with Kotlin, golden vectors per 008 section 10.2) |
| `NativeGui/Sources/NativeGuiHost/NgrsLayoutView.swift` | `UIView` subclass placing children at Taffy-computed rects converted with 004 `to_physical` |
| `NativeGui/Sources/NativeGuiHost/NgrsSceneDelegate.swift` | `UIWindowSceneDelegate`: window/root ownership, callback mapping (section 7), rotation forwarding |
| `NativeGui/Sources/NativeGuiHost/NgrsAppDelegate.swift` | `UIApplicationDelegate`: scene configuration (single scene), memory warning, termination |
| `NativeGui/Sources/NativeGuiHost/NgrsMetrics.swift` | `UIScreen.scale`/bounds, `safeAreaInsets`, keyboard notifications -> `ViewportMetrics` payload (section 8) |
| `NativeGui/Sources/NativeGuiHost/NgrsDocuments.swift` | `UIDocumentPickerViewController` + security-scope lifetime (section 10) |
| `NativeGui/Tests/NativeGuiHostTests/...` | decoder golden-vector tests; registry unit tests |
| `SampleApp/SampleApp.xcodeproj` | Xcode project consuming the package; scene manifest; template app |
| `SampleApp/SampleApp/*.swift` | `@main` app class + `SceneDelegate: NgrsSceneDelegate` subclass; no app logic |
| `SampleApp/SampleApp/Info.plist` | `UIApplicationSceneManifest` with one scene configuration; no `UISceneSupportsMultipleWindows` |
| `scripts/build_mobile_apple.sh` (planned, 001 D12) | cargo staticlib builds + `xcodebuild -create-xcframework` into `mobile/apple/build/` (git-ignored) |

### 3.2 Why one Objective-C header

Rust calls the adapter through `objc2` (`objc_msgSend` against cached
selectors, 008 section 5.4). Selectors therefore must be frozen independently
of Swift class shape: `NGRSHostAdapter.h` declares the protocol in Objective-C
(selector-stable), `NgrsAdapter.swift` conforms to it, and Rust's selector
caches are built once at session creation. The header is the single
Objective-C artifact; everything else is Swift.

### 3.3 Rust side

| File | Contents |
|---|---|
| `src/backend/ios.rs` | `pub struct IosBackend` implementing `Backend + MobileHostBackend`; the `ngrs_*` C exports per 008 section 8; adapter calls via `objc2`; resource registry (`ResourceId -> nativeKey`) |
| `src/backend/mod.rs` | gate: `#[cfg(all(target_os = "ios", feature = "ios-backend"))] pub mod ios;` (001 section 4.2, frozen) |
| `include/ngrs_mobile.h` (inside the XCFramework slice) | hand-maintained C header: the four session exports + `ngrs_resource_mint` (008 sections 8, 3.6) |

---

## 4. Cargo/build matrix notes (from 001, frozen here)

| # | Command | Host | Expected |
|---|---|---|---|
| M6a | `cargo check --target aarch64-apple-ios --features ios-backend` | any (pure-Rust `objc2`, check only) | PASS |
| M6b | `cargo check --target aarch64-apple-ios-sim --features ios-backend` | any | PASS |
| M7 | `scripts/build_mobile_apple.sh` | macOS only | `NativeGui.xcframework` produced from `aarch64-apple-ios` + `aarch64-apple-ios-sim` |
| M8 | `xcodebuild -project SampleApp.xcodeproj -scheme SampleApp -destination 'platform=iOS Simulator,name=<current>' build` | macOS only | sample builds |
| M9 | `swift test` in `mobile/apple/NativeGui` | macOS only (needs the built XCFramework) | decoder/registry tests pass |

`x86_64-apple-ios` is **not** built by default (001 section 5.2: optional);
Intel simulators are out of policy unless an adopter needs them (B-116).

---

## 5. Deployment target and architectures

| Decision | Value | Rationale |
|---|---|---|
| Deployment target | **iOS 16.0** | Scene lifecycle, `safeAreaInsets`, `UIDocumentPickerViewController(forOpeningContentTypes:)`, and modern Swift concurrency baselines are all long-stable; matches the plan's Y4 positioning without carrying pre-2022 fallback paths. Reviewed annually (B-117). |
| Architectures | `arm64` device; `arm64-simulator` (Apple Silicon Macs) | Rust Tier-2 targets without host tools; CI runs check-only from any host (001 M6). |
| Swift | current stable, one pinned toolchain line in CI | 001 D6 locking rule. |
| Objective-C | only the adapter protocol header | section 3.2. |
| `objc2` family | pinned versions chosen by B-113; same policy as `macos_cocoa` | 001 section 4.1. |

---

## 6. Swift/Objective-C surface (names frozen)

```swift
// NgrsHostBridge.swift
enum NgrsAbi {
    static func version() -> UInt32          // ngrs_mobile_abi_version()
    static func create(config: [UInt8], adapter: NGRSHostAdapter) -> UInt64
    static func dispatch(handle: UInt64, batch: [UInt8]) -> Int32
    static func destroy(handle: UInt64)
    static func resourceMint(handle: UInt64, widgetId: UInt64, nativeKey: UInt64, info: [UInt8]) -> Int64
}

// NGRSHostAdapter.h - selector-frozen protocol (008 section 3.6)
@protocol NGRSHostAdapter <NSObject>
- (int32_t)applyBatch:(NSData *)batch;
- (int64_t)resourceLength:(uint64_t)resourceId;
- (nullable NSData *)readResource:(uint64_t)resourceId offset:(uint64_t)offset max:(uint32_t)max;
- (int32_t)writeResource:(uint64_t)resourceId offset:(uint64_t)offset data:(NSData *)data;
- (void)releaseResource:(uint64_t)resourceId;
- (int32_t)lastErrorCode;
@end
```

`NgrsRuntime` (Swift, package-internal) owns the handle and exposes only:
`attach(metrics:)`, `resume/suspend/detach/terminate/shutdown`, `deliver(event:)`,
`pump()`, `setViewport(_:)`. **Transport:** each lifecycle transition is
encoded as the matching 008 inbound record (`0x01`-`0x06`, carrying the
runtime's locally tracked generation: first connect = 1, each reconnect = +1)
and sent through `NgrsHostBridge.dispatch`; Rust-side, the batch handler calls
the `UiHost` entry points (002 section 2). The Rust `AttachToken` never
crosses the ABI - the runtime keeps the generation and Rust validates it.
`deliver` encodes widget/input records the same way. The sample app's
`SceneDelegate` calls only `NgrsRuntime`.

---

## 7. Callback mapping (normative)

### 7.1 Scene/application callbacks to `UiHost`

| iOS callback | Condition | `UiHost` call | Resulting state (002) |
|---|---|---|---|
| `scene(_:willConnectTo:options:)` | first connect | build root window/`NgrsLayoutView`, then `attach(metrics)` | Created -> Attached; `build` once; generation 1 |
| `scene(_:willConnectTo:options:)` | reconnected scene | `attach(metrics)` | Detached -> Attached; generation + 1; native rebuild first (003) |
| `sceneWillEnterForeground` | - | *(absorbed; resume happens at activation)* | - |
| `sceneDidBecomeActive` | Attached or Suspended | `resume(token)` | Active |
| `sceneWillResignActive` | Active | `suspend(token)` | Suspended (app switcher, Control Center, system alerts) |
| `sceneDidEnterBackground` | Suspended | *(absorbed)* | Suspended |
| `sceneDidDisconnect(_:)` | - | `detach(token)` | Detached; registry dropped; `HostBound` ops fenced (007 R6.2) |
| `applicationDidReceiveMemoryWarning` | - | `memory_warning(token)` | callback-only (002) |
| `applicationWillTerminate` | delivered | `terminate(token)` then `shutdown()` | Terminated; `finish()` once; channel closed (007 R6.3) |
| process killed | - | *no callback* | process ends; restoration app-owned (002 section 8) |
| `viewWillTransition(to:with:)` | size change | `setViewport(new metrics)` | metrics change only (004 section 8 coalescing) |

Notes: `applicationWillTerminate` is not delivered on every process death
(iOS may kill a suspended app without it); `terminate`/`shutdown` therefore
also runs through `sceneDidDisconnect` + session reuse rules where applicable,
and the `Drop` fallback of 002 section 8 covers the rest. Callbacks run
synchronously on the main thread; stale tokens surface as
`GuiError::StaleAttachToken` (002) and are logged, never crash.

### 7.2 Native event mapping (UIKit -> 008 inbound records)

Mirrors the Android table (010 section 8.3) so both hosts emit identical
records: `UIButton` `addTarget` -> `0x10 WidgetClicked`; `UISwitch`
`valueChanged` -> `0x14 WidgetToggled`; `UISlider` `valueChanged` ->
`0x15 WidgetValueChanged`; `UITextField` editing (`editingChanged` with echo
suppression) -> `0x11 WidgetTextChanged`; return key -> `0x12
WidgetTextSubmitted`; focus (`becomeFirstResponder`/`resignFirstResponder`)
-> the `FocusChanged` record (opcode allocated additively per 010's note).
The decoder rules and the echo-suppression marker are shared with the Kotlin
decoder through the 008 golden vectors.

---

## 8. Metrics collection (`NgrsMetrics`)

- `size`: `windowScene.coordinateSpace.bounds` (points == logical units, 004 D2).
- `scale_factor`: `UIScreen.main.scale` (or the scene screen).
- `safe_area`: `window.safeAreaInsets` (already points; no conversion needed,
  but converted through the 004 constructors for validation).
- `keyboard`: `keyboardWillShow/WillHide` notifications; frame converted from
  screen coordinates; `visible == false` implies height 0 (004 section 4).
- `orientation`: `windowScene.interfaceOrientation`; `size_classes`: host
  class from `traitCollection` (regular/compact per axis) - host-provided,
  004 D7 fallback only when unavailable.
- Rotation triggers `viewWillTransition` -> `setViewport`; the notification is
  004's coalesced `WindowResized`.

### 8.1 Capability reporting (005)

`IosBackend::capabilities()` returns a complete map per 005 D3. The slice
targets: `mob.c01.*`, `mob.c02.graph_rebuild`/`show_hide`,
`mob.c03.viewport_relayout`/`keyboard_insets`, `mob.c09.ui_proxy` as the
transparent set once scenarios pass; `mob.c04.window_root` and `mob.c05.text_ime`
stay `Unsupported` until B-114/B-115. `mob.c11.vulkan_android` is
`Unsupported { OperationNotSupported }` on iOS by design (plan section 6 item
5); a future graphics surface reports through `mob.c11.graphics_surface`
(005 registry). No tier moves without the B-143 scenario (005 D8/D9).

---

## 9. Scene restoration (v1 policy)

- **Same process:** scene disconnect = `detach`; scene reconnect (user
  foregrounds the app again, or the system reconnects) = `attach` with
  generation + 1 on the same `UiHost`; app state and `WidgetId`s survive
  (002 F2 pattern, iOS flavour).
- **Process death:** fresh process, fresh `UiHost`; the app reloads persisted
  state (002 section 8). No framework state restoration payload in v1:
  `stateRestorationActivity(for:)` returns `nil`, no `NSUserActivity` graph
  serialization (answers 002 OQ-2 for iOS).
- **Rotation** is a metrics change only (004 section 7), never a lifecycle
  event and never a rebuild.
- **Multiple scenes** are out of scope in v1 (single `UIWindowScene`; 008
  section 12.4); the scene manifest declares one configuration and no
  multi-window support. Expansion is B-117 profile work.

---

## 10. Document picker and security scope

- Outbound: adapted `FileChooserDialog`; `NgrsDocuments` presents
  `UIDocumentPickerViewController(forOpeningContentTypes:)` (or
  `forExporting:` for save) with UTType filters derived from the request
  payload.
- On pick: call `url.startAccessingSecurityScopedResource()`; the URL stays in
  Swift, registered under the `nativeKey` slot; mint via the 008 section 3.6
  RPC (`ngrs_resource_mint`), which allocates the `ResourceId` through
  `UiHost::create_resource` (006 section 4); emit exactly one
  `UiEvent::ResourceSelected { widget_id, resource: Some(handle) }` (006
  section 7). Cancel emits `{ resource: None }`; nothing is minted.
- Lifetime: the backend stores `ResourceId -> nativeKey`; every
  `releaseResource(id)` RPC calls `stopAccessingSecurityScopedResource()`
  **exactly once** for handles whose pick started access. Release is queued by
  006 D3 (last clone drop / `close_resource` / `shutdown`) and must not skip
  the balancing stop call; shutdown drains before returning (006 section 4.5).
- Persistence: v1 grants are **not persistable**; `bookmarkData(options:
  .minimalBookmark)` is the later `mob.c07.bookmarks` capability (006 section
  8, OQ-3 owner B-115). `stopAccessing...` always runs at release; no bookmark
  survives.
- Portable types never see the URL or its security scope (006 D1/D7); refusals
  map to `ResourceError` (006 section 5).
- Answer to 006 OQ-4 (content-type provenance): the provider-supplied type
  wins; `NgrsDocuments` normalizes to lowercase `type/subtype` from the URL's
  `UTType` and passes `None` when unavailable - the host never guesses.

---

## 11. Simulator and device matrix (per plan Y4 gates)

| # | Configuration | Purpose | Gate |
|---|---|---|---|
| D1 | Physical ARM64 device, current iOS - 1 | primary device evidence | Y3 Q4-Y4 Q4 |
| D2 | Physical device at/near the iOS 16 floor (or older hardware on a current OS) | deployment-target honesty | Y4 Q1 |
| D3 | Apple Silicon simulator, current iOS | dev loop; CI smoke | Y3 Q4 |
| D4 | Simulator on the deployment-target OS (iOS 16) | floor behavior | Y4 Q1 |
| D5 | Simulator with hardware keyboard connected + one IME (e.g. Japanese) | IME/keyboard honesty | Y4 Q2 |
| D6 | Simulator "Simulate Memory Warning" + background/foreground cycle | `memory_warning`, suspend/resume | Y4 Q3 |
| D7 | Scene disconnect/reconnect script (background the app, relaunch scene) | detach/reattach evidence | Y4 Q3 |
| D8 | VoiceOver enabled run over the slice | accessibility baseline | Y4 Q3 |

Evidence format is B-143's; the slice records: boot flow, click, text update,
scene disconnect/reconnect, restoration, VoiceOver name, no callback after
teardown.

---

## 12. First native control tranche

Same seven kinds as Android (010 section 8.1), mapped to UIKit; iOS-native
adaptations are called out per the plan's "Adapted" tier:

| # | `WidgetKind` | UIKit view | Notes |
|---|---|---|---|
| 1 | `Label` | `UILabel` | `text` updates via `0x82 WidgetSetText` |
| 2 | `Button` | `UIButton` | click -> `0x10` |
| 3 | `TextInput` | `UITextField` | editing changed/return; full IME scenarios B-114 |
| 4 | `Checkbox` | `UISwitch` | **Adapted**: iOS convention for a boolean control (`Adapted` summary: "boolean toggle presented as a switch"); `0x14` |
| 5 | `Image` | `UIImageView` | bitmap from the app bundle or a B-137 resource; no decode pipeline in the slice |
| 6 | `Slider` | `UISlider` | value -> `0x15` |
| 7 | `ProgressBar` | `UIProgressView` | non-interactive; `setValue` |

Structural: `Window` -> `UIWindow` + root controller; `Container` ->
`NgrsLayoutView` (nested). Accessibility baseline: `accessibilityLabel` set
from control text for the three text-bearing controls, with
`accessibilityTraits` defaults from UIKit; full MOB-C10 work is B-115.

---

## 13. Vertical-slice checklist (acceptance for B-105/B-113)

| # | Step | Expected |
|---|---|---|
| V-1 | Launch sample app | build once; `HostAttached`; label + button at Taffy positions; ABI version matches |
| V-2 | Tap the button | `WidgetClicked` -> app updates the label; native text updates once (no echo) |
| V-3 | Background and foreground the scene | `detach` (gen N) -> `attach` (gen N+1); same `WidgetId`s; counter preserved; `build_count == 1` |
| V-4 | Reconnect after scene disconnect | same as V-3 with the window rebuilt before `HostAttached` |
| V-5 | Terminate process and relaunch | fresh process; counter reloads from `data_dir` (002 F4) |
| V-6 | VoiceOver over the slice | each interactive control announces its name; no empty labels |
| V-7 | Finish/terminate the session | `terminate` + `shutdown`; `finish()` once; posts fail `Closed` (007 R6.3); no callback after teardown |
| V-8 | Worker-thread completion (dev-mode script) | completion lands on the main thread; S-001/S-003 pass with the `ios-phone` Mock profile |

---

## 14. Answers to sibling open questions

| OQ | Owner row | Answer here |
|---|---|---|
| 002 OQ-1 (drop vs queue events while Suspended) | B-141/B-142 | Adopt drop-and-count; iOS suspends at `sceneWillResignActive` (before backgrounding). |
| 002 OQ-2 (app-facing restore payload) | B-108/B-113 | Not in v1: no `NSUserActivity` graph; reconnect relies on in-memory state + rebuild; process death uses app persistence. |
| 004 OQ-1 (keyboard policy switchable) | B-141/B-142 | Fixed resize policy for the slice (004 D4); overlay variant deferred. |
| 003 OQ-2 (runner methods available to mobile) | B-141/B-142 | Confirm 003 D3: not available; the scene host uses `UiHost` only. |
| 006 OQ-4 (content-type provenance) | B-141/B-142 | Provider/UTType wins; normalize lowercase; `None` when unknown (section 10). |

---

## 15. Open questions and cross-dependencies

| # | Question / dependency | Owner |
|---|---|---|
| Q1 | Whether SwiftPM `binaryTarget` layout is the final packaging shape, or the Swift package wraps a plain framework path instead (affects `scripts/build_mobile_apple.sh` outputs) | B-113 |
| Q2 | `objc2` selector-cache details and the exact `@objc` names of adapter methods (must match section 6 verbatim) | B-113/B-139 |
| Q3 | IME/keyboard notification handling for hardware keyboards (ambiguous `keyboardWillShow` behavior) | B-115 |
| Q4 | VoiceOver trait mapping beyond labels (roles/values on all controls) | B-115 (MOB-C10) |
| Q5 | Xcode/simulator pinned versions and the macOS CI lane that runs M7-M9 | B-106/B-113 |
| Q6 | Whether the sample app needs an explicit `sceneDidDisconnect` terminate path for the template (current: detach only) | B-116 |

Cross-dependencies: B-105 implements the slice; B-113/B-114/B-115 execute the
file list; B-139 section 3.6 is the mint/RPC contract used here; B-140's
`ios-phone` profile runs V-1…V-8 headlessly before any simulator run; B-143
owns scenario IDs and the evidence format for the matrix above.
