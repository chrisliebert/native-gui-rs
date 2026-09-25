# MOB-004 — Dual-host architecture spike (Android Activity/JNI + iOS UIKit scene)

| Field | Value |
|---|---|
| Item | B-105 (MOB-004) — dual-host architecture spike |
| Status | **Design half complete — 2026-09-25. Execution half NOT run** (host-gated: needs Android SDK/NDK for the Activity slice and a macOS host with Xcode for the UIKit slice). No line of mobile code exists in the tree; `mobile/` and `src/mobile/` do not exist yet. |
| Lane | L5 mobile design (wave 2026-09-25) |
| Implements | `docs/platforms/mobile-platform-five-year-plan.md` section 0 ("Local hypothesis and disconfirming check"), section 3 Bet 1 (success and kill criteria), section 4 (critical path), section 7 (research-only capacity mode authorizes time-boxed spikes), section 8 (Y1 Q2 gate) |
| Depends on | B-103/[013](013-mobile-application-rfc.md) (boundary RFC), B-104/[014](014-mobile-semantic-profile.md) (semantic profile), B-133/[002](002-lifecycle-state-machine.md), B-134/[003](003-desktop-runner-split.md), B-135/[004](004-viewport-and-units.md), B-136/[005](005-capability-contract.md), B-138/[007](007-ui-thread-proxy.md), B-139/[008](008-host-bridge-abi.md), B-140/[009](009-mock-mobile-host.md), B-141/[010](010-android-host-plan.md), B-142/[011](011-ios-host-plan.md), B-143/[012](012-conformance-manifest.md) |
| Related rows | B-106 (conformance substrate; consumes this spike's findings), B-107/B-112 (production backends — **blocked** until this spike passes, 013 D7), B-108/B-109/B-113/B-114 (execute the host plans), B-102 (research-only capacity decision), B-588 (docs reorg: this file keeps its path) |

> **This is the mandatory disconfirming test of the B-103/B-104 contracts** (013 D7).
> The design tranche froze a boundary; this spike is the experiment that can falsify
> it. Until the executed spike reports PASS, every tier in
> [005](005-capability-contract.md)/[012](012-conformance-manifest.md) stays
> `Unsupported` and no mobile widget implementation stabilizes.

---

## 1. Scope, execution status, and non-goals

**In scope (the spike):** the smallest end-to-end vertical slice per host — one
shared Rust counter app, a thin Android Activity/JNI host and a thin iOS UIKit
scene host, native label + button controls, click delivery, text update,
detach/reattach with stable `WidgetId`s, deterministic native rebuild, and the
evidence that decides go/no-go.

**Execution status (honest):** this host is Windows and the repository has no
Android SDK/NDK checkout, no emulator, and no macOS/Xcode; the research-only
mode of B-102 permits the spike but does not staff it. This document therefore
lands the **execution-ready protocol** (artifact set, sketches, run-book,
evidence format, decision rule). The executed spike remains open on B-105.

**Non-goals (deliberate, to keep the spike disconfirming rather than
productizing):**

1. **No API stabilization.** No `pub` item added by the spike may be published
   as stable; the spike's Rust surface is a prototype that feeds a revision pass
   of 001–013 first (013 D7, §12 below).
2. **No widget catalog.** Label + button (+ structural `Window`/`Container`) are
   the whole control set; the seven-control tranche and IME are B-109/B-114.
3. **No new `Backend` methods** beyond 003's split (`DesktopEventSource`,
   `MobileHostBackend`). The spike must be expressible with the frozen surface;
   gaps are findings, not new API.
4. **No codegen, no packaging releases, no CI jobs** — the AAR/XCFramework
   production shapes belong to 010 §7 / 011 §7 and the CI lanes to B-106. The
   spike builds locally and collects logs.
5. **No tier movement.** The spike passing does not make anything `Portable`;
   evidence is attached by the B-106 harness and the B-143 scenarios.
6. **No Jetpack Compose, no SwiftUI, no custom renderer** (plan section 6 items
   3 and 2): Android Views and UIKit controls only.

## 2. What the spike must disconfirm

The plan's hypothesis is: *event-loop ownership can be separated from widget
operations and mobile hosts can deliver lifecycle/UI callbacks into a
Rust-owned application model without platform objects in shared app code.*

The spike is one experiment with six falsifiable sub-hypotheses:

| # | Sub-hypothesis | Disconfirming observation | Evidence |
|---|---|---|---|
| H1 | The **same shared Rust module** (zero `cfg(target_os)`, zero platform types) runs on both hosts. | The shared crate needs a platform import, a `cfg` branch, or host-specific generic parameter to compile/run. | E1 (build logs), E2 (grep proof) |
| H2 | Native label + button are created by the host from portable ops; Rust never holds a `View`/`UIView`. | Creating the controls requires a raw handle/window API in shared code, or Rust must store a native pointer. | E3 (trace), §5/§6 sketches |
| H3 | A native click becomes one portable event; the app updates text; the native text updates exactly once (no echo). | Click is lost/duplicated; text update loops; text requires polling or a host-side read-back. | E4 (click trace) |
| H4 | Detach/reattach (Android Activity recreation; iOS scene disconnect/reconnect) **rebuilds the native controls deterministically** on the same `UiHost`: same `WidgetId`s, `build` runs once, generation + 1. | Ids renumbered or graph reset; native rebuild after `HostAttached` (flash); rebuild requires app re-`build`; second generation differs structurally. | E5 (gen1 vs gen2 trace diff) |
| H5 | No callback after detach; stale tokens are refused, never delivered; nothing panics across the bridge. | A stale callback reaches app code, or a rejection crashes the host. | E6 (late-callback log) |
| H6 | The bridge surface needed by the slice is exactly the [008](008-host-bridge-abi.md) §3.4 *spike subset* (lifecycle records, `0x10 WidgetClicked`, `0x80`–`0x82`, `0x89`, `0xA0`, `0x30`, `0xF0`). | The slice needs new opcodes, a return-value side channel, or host callbacks into Rust. | E7 (opcode census) |

**The gate wording (plan section 8, Y1 Q2):** "One shared counter app runs
through Android Activity and iOS scene hosts; attach/detach and native click
events work … Either host needs platform objects in shared app code ⇒
prototype fails"; kill criterion (Bet 1): "If both host prototypes cannot share
widget identity, event delivery, and restoration semantics by Year 1 Q2, freeze
backend work and redesign the application ownership model."

**Decision rule:** every sub-hypothesis must pass on **both** hosts. A pass on
one host plus a workaround on the other is a FAIL (the portability claim is the
point). Mock-only success is a prerequisite (§8), never a substitute.

## 3. Spike artifact set

The spike creates a subset of the trees frozen by
[001](001-crate-and-host-layout.md) — same locations, fewer files — so that
production rows extend rather than relocate it.

| Artifact | Spike content | Deferred to |
|---|---|---|
| `src/mobile/lifecycle.rs` | `HostState`, `HostGeneration`, `AttachToken`, `LifecycleEvent`, `Application<B>` (002 §2-§5 subset: states Created→Attached→Active/Suspended→Detached→Terminated, attach/resume/suspend/detach/terminate/shutdown, token + state guards) | full transition table, diagnostics counters (B-106 harness rows) |
| `src/mobile/host.rs` | `UiHost<B: MobileHostBackend>` with `attach/resume/suspend/detach/terminate/shutdown/deliver_event/pump/set_viewport/state/ui/ui_mut` (002 §2 subset) | proxy drain scheduling (007), resources (006) |
| `src/mobile/viewport.rs` | `ViewportMetrics`, `Insets`, `Orientation` with 004 §4 field names/order | size classes, keyboard metrics, coalescing (004 §7-§8; the slice ships one static inset) |
| `src/mobile/capabilities.rs` | `PlatformCapabilities` skeleton returning `all_unsupported` (005 default) so refusals already follow 005 D5/D6 | full 36-id registry, snapshots (B-106) |
| `src/mobile/codec.rs` | The hand-written batch codec for the 008 spike subset (header + framing + the opcodes in H6) | full tables, golden vectors, decoder generation policy (008 §10) |
| `src/mobile/mod.rs` | `pub mod mobile;` per 001 D11 (no flat re-exports) | prelude selection (001 OQ-5) |
| `src/ui.rs` | The 003 split: `DesktopEventSource` trait, runner family bound move (003 §3.2/§3.4), `pub(crate)` task-drain hook (003 D7) | — (this is a prerequisite change of the spike, one change set, 003 D8) |
| `src/backend/android.rs` | `AndroidBackend: Backend + MobileHostBackend`, `JNI_OnLoad`, `RegisterNatives` for `nativeAbiVersion/nativeCreate/nativeDispatch/nativeDestroy`, encode/decode calls into `codec` | full control mappings, RPC surface, metrics collection (010 §5-§6) |
| `src/backend/ios.rs` | `IosBackend: Backend + MobileHostBackend`, `ngrs_mobile_abi_version/ngrs_host_create/ngrs_host_dispatch/ngrs_host_destroy`, selector cache for the adapter protocol | full surface (011 §6), resource RPC (008 §3.6) |
| `src/mobile/mock_host.rs` | `MockMobileHost` + `HostGatedBackend<MockBackend>` with invariants I1–I6 and the script runner subset (009 §4-§8) | the full fixture catalog is B-106 |
| `mobile/reference/counter-core/` | `ngrs-mobile-reference`: the shared counter app (001 §5.3, D8) | a second app is an open question (001 OQ-3) |
| `mobile/android/` | `:nativegui` (Kotlin facade + decoder + view registry) and `:app` (MainActivity) — 010 §3.1 file list, spike subset | Gradle publishing, signing, in-repo wrappers beyond the spike (B-108/B-111) |
| `mobile/apple/` | `NativeGuiHost` (bridge, runtime, scene delegate, adapter) + `SampleApp` — 011 §3.1 file list, spike subset | SwiftPM packaging shape (011 Q1), signing (B-116) |
| `examples/` | none — the counter app lives in `mobile/reference/`, not in `examples/` (001 D5 boundary: no host files under `src/`, `examples/`, `mobile/reference/`) | — |

**Prerequisite sequencing (003 D8):** the `Backend` trait split lands first (or
in the same change set), with its `CHANGELOG.md` entry and the positive/negative
compile fixtures of 003 §9. The spike does not start on a branch that predates
the split.

## 4. The shared counter core (Rust sketch)

`mobile/reference/counter-core/src/lib.rs` — this is the entire application; it
must compile unchanged for `Mock`, Android, and iOS (H1), and 001 §5.3 freezes a
CI grep that fails on any `cfg(target_os)` occurrence in this crate.

```rust
use native_gui_rs::app::{App, AppFlow};
use native_gui_rs::mobile::{Application, LifecycleEvent, UiHost};
use native_gui_rs::{GuiResult, Ui, UiEvent, WidgetId, WidgetKind};

#[derive(Default)]
pub struct CounterApp {
    count: i64,
    label: Option<WidgetId>,
    button: Option<WidgetId>,
}

impl<B: native_gui_rs::Backend> App<B> for CounterApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Counter"))?;
        let label = ui.create(WidgetKind::Label, Some("0"))?;
        let button = ui.create(WidgetKind::Button, Some("Increment"))?;
        ui.attach(window, label)?;
        ui.attach(window, button)?;
        ui.show(window)?;
        self.count = load_count(ui);          // B-019 data_dir, portable
        ui.set_text(label, &self.count.to_string())?;
        self.label = Some(label);
        self.button = Some(button);
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let UiEvent::Clicked { widget_id } = event {
            if Some(widget_id) == self.button {
                self.count += 1;
                ui.set_text(self.label.unwrap(), &self.count.to_string())?;
                save_count(ui, self.count);   // same portable path
            }
        }
        Ok(AppFlow::Continue)
    }
}

impl<B: native_gui_rs::Backend> Application<B> for CounterApp {
    fn lifecycle(&mut self, ui: &mut Ui<B>, event: LifecycleEvent) -> GuiResult<AppFlow> {
        match event {
            LifecycleEvent::HostAttached(metrics) => {
                // Spike probe (portable): record generation/state for the evidence.
                record_spike_event(&format!("attached {}x{}", metrics.size.width, metrics.size.height));
            }
            LifecycleEvent::Terminating => save_count(ui, self.count),
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

/// Host glue builds exactly this; nothing platform-specific crosses in.
pub fn new_host<B: native_gui_rs::mobile::MobileHostBackend>(backend: B)
    -> UiHost<B>
{
    UiHost::new(CounterApp::default(), backend)
}
```

Notes:

- The app owns state and `WidgetId`s; `UiHost` owns the graph and dispatch
  (002 §1). `build` runs once per host, inside the first `attach` (002 §6).
- The four probes the spike asserts live in shared code only as *portable*
  observables: attach metrics, attached-count, counter value, and the fact that
  `ui.widget(self.label)` still resolves after reattach.
- `load_count`/`save_count` use `Ui::app_data_dir()` (B-019), the same mechanism
  the desktop examples use; the Android/iOS hosts obtain the directory from
  their platform context and hand it to the backend at construction — the app
  never sees a path policy difference.
- `record_spike_event` writes a host-neutral line to stderr (captured by
  `adb logcat` / `simctl`), so host logs carry the portable view of the run.

## 5. Android host sketch (Kotlin + JNI)

Spike subset of [010](010-android-host-plan.md) §5-§6, §9. Four Kotlin files and
one Activity; everything platform-typed stays inside them (H2).

```kotlin
// mobile/android/nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsHost.kt
package dev.nativegui.mobile

internal object NgrsHost {
    init { System.loadLibrary("native_gui_mobile") }
    external fun abiVersion(): Int                       // ngrs_mobile_abi_version()
    external fun create(config: ByteArray, adapter: HostAdapter): Long   // 0 on refusal
    external fun dispatch(handle: Long, batch: ByteArray): Int           // 008 status code
    external fun destroy(handle: Long)
}

internal interface HostAdapter {                          // 008 outbound side
    fun applyBatch(batch: ByteArray): Int
}
```

```kotlin
// mobile/android/nativegui/src/main/kotlin/dev/nativegui/mobile/NgrsViewHost.kt (spike)
internal class NgrsViewHost(private val root: NgrsLayout, private val handle: Long) : HostAdapter {
    private val views = HashMap<Long, View>()             // widget_id -> View (host-private)
    private val appliedText = HashMap<Long, String>()     // echo-suppression marker (010 §8.3)
    private var seq = 0

    override fun applyBatch(batch: ByteArray): Int {
        var i = 0
        while (i < batch.size) {                          // 008 §3.2 records
            val (opcode, id, payload) = decodeRecord(batch, i)
            when (opcode) {
                0x80 -> { val v = when (kindOf(payload)) {  // WidgetCreate
                        KIND_LABEL -> TextView(root.context)
                        KIND_BUTTON -> Button(root.context).apply {
                            setOnClickListener {
                                // portable event, one per tap (H3)
                                NgrsHost.dispatch(handle, encodeWidgetClicked(id))
                            }
                        }
                        else -> return -2                  // E_UNKNOWN_OPCODE-equivalent
                    }
                    views[id] = v; root.addView(v)
                    if (decodeFlags(payload).hasText) { appliedText[id] = decodeText(payload) }
                }
                0x81 -> root.addView(views[idOf(payload)], views[childOf(payload)])  // WidgetAttach
                0x82 -> { val text = decodeText(payload)      // WidgetSetText
                    (views[idOf(payload)] as TextView).setText(text)
                    appliedText[idOf(payload)] = text         // no echo: see 010 §8.3
                }
                0x89 -> { views.remove(idOf(payload))?.let(root::removeView) }          // WidgetRemove
                0xA0 -> return 0                              // SessionShutdown
                else -> return -2                             // fail closed (008 §3.5)
            }
            if (trace) log(++seq, opcode, id)                 // E3/E5 rebuild trace
            i = nextRecord(batch, i)
        }
        return 0
    }
}
```

```kotlin
// mobile/android/app/src/main/kotlin/dev/nativegui/sample/MainActivity.kt (spike)
class MainActivity : Activity() {
    private lateinit var runtime: NgrsRuntime
    override fun onCreate(bundle: Bundle?) {
        super.onCreate(bundle)
        runtime = NgrsRuntime(referenceHandle(), NgrsMetrics.of(this))   // spike: static 411x781
        val view = NgrsLayout(this)
        setContentView(view)
        runtime.attach(view)                                  // -> attach(metrics): build() runs once
    }
    override fun onResume() { super.onResume(); runtime.resume() }
    override fun onPause()  { runtime.pause(); super.onPause() }
    override fun onDestroy() {
        if (isFinishing) runtime.terminate() else runtime.detach()   // rotation: detach (010 §6.1)
        super.onDestroy()
    }
}
```

Lifecycle mapping is verbatim 010 §6.1; the slice exercises only
`onCreate/onResume/onPause/onDestroy(isChangingConfigurations)`. Rotation is
**deliberately not suppressed** (`android:configChanges` stays unset, 010 §9.4)
so every manual run exercises H4. `NgrsViewHost` implements the adapter and its
`views` registry is the *only* place a `View` reference ever exists; Rust holds
`jobject` values for the adapter only, and no `View` pointer crosses the bridge
(008 §4.4, §7).

## 6. iOS host sketch (Swift + Objective-C protocol)

Spike subset of [011](011-ios-host-plan.md) §6-§7. One header, three Swift
files, one scene delegate.

```objc
// mobile/apple/NativeGuiHost/include/ngrs_mobile.h (frozen names, 008 §8)
uint32_t ngrs_mobile_abi_version(void);
typedef uint64_t ngrs_host_t;
ngrs_host_t ngrs_host_create(const uint8_t *config, size_t len, id<NGRSHostAdapter> adapter);
int32_t ngrs_host_dispatch(ngrs_host_t host, const uint8_t *batch, size_t len);
void ngrs_host_destroy(ngrs_host_t host);

@protocol NGRSHostAdapter <NSObject>          // 011 §6, selector-frozen
- (int32_t)applyBatch:(NSData *)batch;
- (int32_t)lastErrorCode;
@end
```

```swift
// mobile/apple/NativeGuiHost/Sources/NativeGuiHost/NgrsViewHost.swift (spike)
final class NgrsViewHost: NSObject, NGRSHostAdapter {
    private var views: [UInt64: UIView] = [:]      // widget_id -> UIView (host-private)
    private let root: UIView                        // the scene's content view
    private unowned let runtime: NgrsRuntime        // owned by the scene; no cycle

    func applyBatch(_ batch: Data) -> Int32 {
        var i = 0
        while i < batch.count {
            guard let rec = NgrsCodec.decode(batch, at: i) else { return -2 }  // fail closed
            switch rec.opcode {
            case 0x80:                               // WidgetCreate
                let v: UIView
                switch rec.kind {
                case KIND_LABEL:  v = UILabel()
                case KIND_BUTTON: v = UIButton(type: .system).then {
                        $0.addTarget(self, action: #selector(onTap(_:)), for: .touchUpInside) }
                default: return -2
                }
                v.tag = Int(rec.id); views[rec.id] = v; root.addSubview(v)
            case 0x81: root.addSubview(views[rec.child]!)    // WidgetAttach (spike: flat)
            case 0x82: (views[rec.id] as? UILabel)?.text = rec.text   // WidgetSetText
            case 0x89: views.removeValue(forKey: rec.id)?.removeFromSuperview()
            case 0xA0: return 0                      // SessionShutdown
            default:   return -2
            }
            trace(rec)                               // E3/E5 rebuild trace
            i = rec.nextOffset
        }
        return 0
    }

    @objc private func onTap(_ sender: UIButton) {
        runtime.dispatch(NgrsCodec.widgetClicked(UInt64(sender.tag)))     // H3
    }
}
```

```swift
// mobile/apple/SampleApp/Sources/NgrsSceneDelegate.swift (spike)
final class NgrsSceneDelegate: UIResponder, UIWindowSceneDelegate {
    private var runtime: NgrsRuntime?
    func scene(_ scene: UIScene, willConnectTo: UISceneSession, options: UIScene.ConnectionOptions) {
        guard let windowScene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: windowScene)
        let runtime = NgrsRuntime.make(metrics: NgrsMetrics.of(windowScene))   // 011 §8
        runtime.attach(view: window.contentView!)   // -> attach(metrics)
        self.runtime = runtime
        window.makeKeyAndVisible()
    }
    func sceneDidBecomeActive(_ scene: UIScene) { runtime?.resume() }
    func sceneWillResignActive(_ scene: UIScene) { runtime?.suspend() }
    func sceneDidDisconnect(_ scene: UIScene) { runtime?.detach() }   // 011 §7.1
}
```

The Rust side of the bridge is `src/backend/ios.rs`: `ngrs_host_create`
`objc_retain`s the adapter, caches the selectors (008 §5.4), and every entry
point wraps Objective-C calls in an autorelease pool with `catch_unwind`
containment (008 A7). Adapter methods are non-`throws` and exception-free
(008 §5.5); failures are status codes plus `HostError`/`DiagnosticError`
records. Scene restoration policy is 011 §9: same-process reconnect =
`detach`/`attach` on the same `UiHost`; nothing app-visible is serialized in v1.

## 7. Deterministic restoration: definition, trace, and evidence

H4 is the sharpest failure mode: "cannot restore the graph deterministically ⇒
stop B-107/B-112 and redesign the host boundary" (row text, 013 D7). The spike
must be able to *prove* restoration, not eyeball it.

**Definition (spike-grade, observable):** after `detach` (generation N) and
`attach` (generation N+1) on the same `UiHost` with no app mutation in between:

1. `build` does not run again (the app counts `build` invocations; the Mock
   oracle is `build_count == 1`, 002 F2).
2. Every live widget from generation N exists natively in generation N+1 with
   the **same `WidgetId`** and the same kind/parent/text, and no extra or
   missing record exists (009 invariants I2/I5, applied to the host trace).
3. The native rebuild completes **before** the `HostAttached` callback (no
   flash; 002 row 20 ordering, 009 I4).
4. The post-reattach click still reaches the app (the rebuilt button is wired to
   the same portable id).

**Trace protocol (host-private, debug builds only):** each `HostAdapter`
appends one line per applied outbound op:

```
NGRS-REBUILD gen=2 seq=1 op=create id=1 kind=window
NGRS-REBUILD gen=2 seq=2 op=create id=2 kind=label
NGRS-REBUILD gen=2 seq=3 op=set_text id=2 text=0
NGRS-REBUILD gen=2 seq=4 op=create id=3 kind=button
NGRS-REBUILD gen=2 seq=5 op=attach id=1 child=2
NGRS-REBUILD gen=2 seq=6 op=attach id=1 child=3
```

Captured with `adb logcat -s NgrsViewHost` / `xcrun simctl spawn booted log
stream --predicate 'subsystem == "dev.nativegui.spike"'`. The trace is purely a
diagnostic tap on the host side; it adds no ABI surface and no library code
(H6 stays clean).

**Comparison:** strip the `gen=` field and compare generation-N and N+1 traces
byte-for-byte after normalization (record order sorted by `seq`; text values
verbatim). A diff is a FAIL with the diff attached as evidence. The app-side
`lifecycle.log` (portable `stderr` lines) additionally proves `build` ran once
and the attach callback arrived after the rebuild.

## 8. Spike protocol, run-book, and evidence artifacts

**Phase 0 — Mock-first (no SDKs required).** `MockMobileHost` (009 §8) runs the
scripted checklist for both profiles (`MockPlatform::Android`, `::Ios`) —
this validates the substrate, the codec, and the lifecycle tables before any
device work, and is the first tranche B-106 will adopt into CI. A Mock failure
stops the spike before device time is spent.

**Android run-book (per 010 §7.2):**

```
cargo ndk -t arm64-v8a -t x86_64 -o mobile/android/nativegui/src/main/jniLibs build --features android-backend
cd mobile/android && ./gradlew :app:installDebug
adb shell am start -n dev.nativegui.sample/.MainActivity
adb logcat -s NgrsViewHost NgrsRuntime CounterApp
adb shell cmd window user-rotation lock 1        # rotate -> detach/reattach (H4)
```

**iOS run-book (per 001 §7 / 011 §11):**

```
bash scripts/build_mobile_apple.sh               # macOS host only (M7)
xcodebuild -project mobile/apple/SampleApp/SampleApp.xcodeproj -scheme SampleApp \
           -destination 'platform=iOS Simulator,name=iPhone 16' build test
xcrun simctl launch booted dev.nativegui.sample.SampleApp
```

**Checklist (union of 010 §12 and 011 §13, run per host):**

| # | Step | Expected (both hosts) | Sub-hypothesis |
|---|---|---|---|
| V-1 | Launch the sample app | `build` once; `HostAttached`; label + button visible; ABI version matches | H1, H2 |
| V-2 | Tap the button | `WidgetClicked` → app updates the label → `WidgetSetText`; native text updates once (no echo) | H3 |
| V-3 | Rotate / background+foreground | `detach` (gen N) → `attach` (gen N+1); same `WidgetId`s; counter preserved; `build_count == 1` | H4 |
| V-4 | Disconnect/reconnect (iOS scene) or recreate (Android) | native rebuild completes before `HostAttached`; gen-N vs gen-N+1 trace identical modulo generation | H4 |
| V-5 | Force-stop and relaunch | fresh process; counter reloads from `data_dir`; no old-generation callback | H5 |
| V-6 | Late/stale call | stale token → typed refusal, counted, no app callback, no panic | H5 |
| V-7 | Finish the session | `Terminating` once, `finish()` once; later posts fail; no callback after teardown | H5 |
| V-8 | Worker-thread completion probe | completion lands on the UI thread; no native call from the worker | 007 boundary |

**Evidence artifacts (E1–E10), recorded per host per 012 §4 JSON + files:**

| # | Artifact | Proves |
|---|---|---|
| E1 | `cargo check --lib`, `cargo check -p ngrs-mobile-reference`, Android/iOS target check logs | H1 |
| E2 | grep output: zero `cfg(target_os` and zero platform-crate mentions in `src/mobile/**` and `mobile/reference/**` (001 §4.4 boundary rules) | H1 |
| E3 | `rebuild-genN.log` trace (host) | H2 |
| E4 | click trace: inbound `0x10` record, app log line, outbound `0x82`; native text asserted once | H3 |
| E5 | `rebuild-genN.log` vs `rebuild-genN+1.log` diff (empty) + `build_count == 1` app log + post-reattach click trace | H4 |
| E6 | stale-token rejection log + diagnostics counter (`rejected_calls`, `late_callbacks`) | H5 |
| E7 | opcode census: the set of opcodes observed in outbound batches ⊆ 008 §3.4 spike subset | H6 |
| E8 | Mock `ScriptReport` for both profiles, all steps green | prerequisite |
| E9 | ABI version handshake log (`nativeAbiVersion()` / `ngrs_mobile_abi_version()` == `NGRS_ABI_VERSION`) | 008 §9 |
| E10 | run notes: host OS/toolchain versions (NDK, AGP, Xcode), device/emulator ids, run timestamps | reproducibility |

Evidence is attached to B-105's done note and handed to B-106 for intake
(§13). A screenshot or a video alone is never evidence of H4 (012 §4.1); the
trace diff plus the portable log is.

## 9. Design-stage evaluation (performed now, on the paper contracts)

This table is the *static* half of the evaluation: for every failure class the
spike exists to catch, where the design already stands and what only execution
can still disprove. It is deliberately not a pass — it is the argument that
executing the spike is worthwhile rather than the claim that it passed.

| Failure class (kill-criterion wording) | Where the design stands | Residual risk only execution can settle | Probe |
|---|---|---|---|
| Platform objects leak into shared app code | Shared core sees only `App`/`Application`/`Ui`/`UiHost`; host registries are private (010 §2, 011 §2); 001 D13 boundary check + `cargo check -p ngrs-mobile-reference` enforce it statically | Kotlin/Swift glue pressure to expose a helper "just for the spike" | E1, E2 |
| Ids/graph cannot be restored deterministically | Rebuild = retained-spec replay through existing `Backend` methods before `HostAttached` (003 §3.3, 002 row 20); invariants I2/I4/I5 defined (009 §5.3) | Host ordering interleavings (recreate mid-batch; scene reconnect without a prior disconnect); native control identity/property drift | E5 |
| Events after detach reach the app | Two guards (generation, state) checked before any callback; rejections transactional (002 §5) | Platform callbacks arriving after `detach` returns (Android `onDestroy` ordering; iOS scene teardown) | E6 |
| Blocking runner tempts the host | `run_until_closed`/`dispatch_events` only exist for `DesktopEventSource` (003 §3.4, §4); negative compile fixture pins it | none structural; host code may try to block on the UI thread | E1 (negative fixture) |
| The bridge cannot carry the slice | 008 §3.4 defines the spike subset exactly (lifecycle, `0x10`, `0x80`–`0x82`, `0x89`, `0xA0`, plus diagnostics) | Encoder/decoder defects; id width/type mismatches; reentrancy during `applyBatch` (008 §12.3) | E7 |
| Text update echoes back into the app | Echo-suppression marker rule (010 §8.3, 011 §7.2) | Native text APIs normalizing strings (unlikely for the ASCII counter) | E4 |
| Thread rules violated by glue | `UiHost` `!Send + !Sync` + `ThreadId` assertion (003 §6); proxy is the only channel (007) | Android `Looper`/iOS main-queue callback timing on device | V-8 |
| ABI drift undetected | Version carried in every batch header; fail-closed decoding (008 §9) | Toolchain pairing during spike builds | E9 |

**Design-stage verdict: GO-CONDITIONAL — execute the spike.** No structural
disconfirmation was found in the design tranche: the sketches show both hosts
keeping every platform object behind the bridge, and the deterministic-rebuild
mechanism is defined at the trait level the spike will implement. The residual
risks above are exactly what the executed spike tests, and each has a named
probe. The verdict is *conditional*: it becomes a full GO only when E1–E10 are
green on both hosts, and it flips to NO-GO immediately if any trigger in §10
fires.

## 10. Go/no-go decision record

| Field | Value |
|---|---|
| Decision | **GO-CONDITIONAL (revision 1, design stage)** — execute the B-105 spike as specified here; B-107/B-112 remain blocked until the executed spike reports PASS |
| Decided by | Lane L5 mobile-design (wave 2026-09-25), acting under B-102 research-only mode: "time-boxed architecture and dual-host spikes may proceed" |
| Date | 2026-09-25 |
| Basis | 013 D7 (mandatory disconfirming test), plan §3 Bet 1 + §8 Y1 Q2 gate, design tranche 001–013, the §9 static evaluation above |
| Decision rule | PASS = E1–E10 green on **both** hosts, every V-1…V-8 row green, no trigger fired ⇒ recommend unblocking B-107/B-112 design start (implementation still gated by capacity and the remaining rows). FAIL = any trigger fired ⇒ NO-GO: stop B-107/B-112, redesign the host boundary (§11) |
| NO-GO triggers | (T1) shared core needs a `cfg`, a platform import, or a host-specific type to run on either host; (T2) either host cannot rebuild deterministically (E5 diff non-empty, ids renumbered, or `build_count > 1`); (T3) a stale/post-teardown callback reaches app code or crashes the host; (T4) the slice needs an opcode/ABI feature outside 008 §3.4 or a host→Rust callback; (T5) any native operation is attempted while detached |
| Non-evidence | Mock-only success; one host passing; "it works with `cfg` on two lines"; a demo video without the E5 trace diff; API changes made "because the spike needed them" |
| Re-evaluation | The executed spike appends its results to this table (revision 2) before B-107/B-112 claims resume; B-106 adopts E3–E7 into scenarios; 013 D7 note is updated only by the PASS path |
| Review trigger | Plan §4: any failure reopens the boundary design before any mobile API stabilizes |

## 11. Kill criteria and boundary-redesign procedure (if NO-GO)

If the executed spike fires any trigger, the plan requires stopping B-107/B-112
and redesigning the host boundary before any further mobile work (013 D7). The
redesign starts from the failing trigger, with these pre-approved directions:

1. **Restoration non-determinism (T2):** move restoration into an explicit
   app-facing restore payload (a serialized portable graph or an app-provided
   rebuild descriptor) instead of assuming retained-spec replay. This is 002
   OQ-2's deferred RFC; it becomes mandatory rather than optional.
2. **Platform objects in shared code (T1/T4):** widen the host-owned mirror
   concept — the host keeps a structured copy of the portable spec and Rust
   owns identity/state, with the bridge carrying *model deltas* rather than
   widget operations. Both hosts must approve; a single-platform workaround is
   not a redesign.
3. **Late callbacks (T3):** add a host-side epoch fence before the two-guard
   check (reject by epoch before token decode) and require hosts to drain the
   main queue before `detach` returns.
4. **Callback/ABI pressure (T4):** revisit 008 §2's push-only decision only
   with evidence of an operation the batch format cannot express; record it as
   a 008 Q5/Q7 finding and bump the ABI major, not a private side channel.

Whatever the direction, the redesign re-enters the design tranche as a new row
(never by silently editing landed contracts), and the spike's evidence files are
attached to that row.

## 12. Stabilization freeze (what the spike must not do)

While B-105 is open (and until B-106 exists), the following are frozen even if
the spike branch implements them (013 D7, row note "Do not stabilize backend
APIs during the spike"):

1. No `pub` stabilization: `src/mobile/**` items stay prototype-quality; any
   name/type change is expected and requires a design-doc revision first.
2. No capability tier above `Unsupported` (005 D8): the spike reports nothing
   as `Portable`.
3. No edits to the landed contracts (001–014) from the spike; findings come back
   as row notes and, if needed, new design rows.
4. No `Backend` methods beyond 003's split; no ABI additions beyond 008 §3.4.
5. No release, packaging, or CI claims; no README/CHANGELOG/support-matrix
   statements (those move only with B-106 evidence and the B-143 promotion).

## 13. Findings intake (contract with B-106)

The executed spike must hand B-106 a findings file with these fields, because
B-106's substrate design consumes them (per that row's dependency):

| Field | Used by B-106 for |
|---|---|
| Opcode census (E7) + any rejected-but-needed operation | golden-vector set, decoder fixtures |
| Rebuild trace format (E3/E5) | restoration scenario assertions (MOB-S-C02-*) |
| Stale-callback cases observed (E6) | late-callback test catalog (009 §8.2) |
| Host ordering surprises (Android `onDestroy`, iOS scene sequence) | host-callback mapping table corrections in 010 §6.1 / 011 §7.1 |
| Toolchain/device versions (E10) | CI image pinning (010 Q5, 011 Q5) |
| Any place the spike wanted an API that does not exist | substrate gap list feeding the B-106 workstreams |

## 14. Open questions and cross-dependencies

| # | Question | Owner | Trigger |
|---|---|---|---|
| Q1 | Does the spike need a second app (list/detail) before the gate, or is the counter enough? (001 OQ-3) | B-105 execution | Spike exit review |
| Q2 | Emulator + simulator alone, or is one physical device required for the spike evidence? (Plan puts physical-device evidence at B-111/B-116; the design of 010/011 uses mock profiles first.) | B-105 execution | Spike exit review |
| Q3 | Which host can be executed first on available hardware (Android from Windows/Linux, iOS only on macOS)? The plan wants both before the ADR; sequencing affects which evidence can exist at the gate. | B-102 owners (capacity gate) | Dispatch planning |
| Q4 | Does 008 Q5 (`is_reply` header bit) resolve during the spike? | B-105 → 008 revision | Executed spike |
| Q5 | Does the host need a wake path for `UiProxy` completions in the slice (010 §9.2), or is the next frame enough? | B-105/B-138 | Executed spike (V-8) |
| Q6 | `jni` crate vs hand-rolled `extern "system"` for the spike (008 Q1); same for `objc2` family scope. | B-105 execution | First host commit |

Cross-dependencies: B-106 consumes §13; B-108/B-109/B-113/B-114 extend §3's
subset to 010/011's full plans; B-143 maps V-1…V-8 to `MOB-S-C01-*`/`C02-*`;
B-102 governs the absence of delivery dates; B-588 relocations do not move this
file (it is new in this lane).

## 15. Verification (design half)

- File: `docs/mobile-design/mob-004-dual-host-architecture-spike.md` (new, one
  file — the lane's only addition for this item).
- Cross-references: every sibling link (001–014) and row id (B-102…B-143)
  resolves in this tree; plan sections cited exist in
  `docs/platforms/mobile-platform-five-year-plan.md`.
- Hygiene: `python scripts/check_mojibake.py` clean; `git diff --check` clean;
  `python scripts/check_backlog.py` 0 issues after the row release.
- **Execution half remains open on B-105** (host-gated); this document is the
  protocol the executor follows, and its §10 revision 2 is the go/no-go record.
