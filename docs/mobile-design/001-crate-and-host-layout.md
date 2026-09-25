# MOB-DESIGN-001 — Mobile crate and host-project layout (RFC)

> **Status:** design only. No mobile backend, host project, or `src/mobile/` module
> exists yet; nothing in this document is a shipped capability, and no line of it
> may be quoted as support evidence. Capability claims are governed by B-136
> (`PlatformCapabilities`) and B-143 (`docs/mobile-conformance.md`).
>
> **Backlog row:** `B-132` — MOB-DESIGN-001 mobile crate and host-project layout RFC.
>
> **Implements:** `docs/platforms/mobile-platform-five-year-plan.md` section 2 ("Shared
> architecture target" and "What 'portable mobile' means" items 4-5), section 3
> (Bet 1 substrate), section 5 (strategic debt: generated bindings only after both
> prototypes expose the ABI), section 6 (NOT-doing items 2, 4, 6), section 7
> (ownership model), section 8 (Y1 Q1-Q4 gates), section 10 (Recommendation 1).
>
> **Sibling designs:** `002-lifecycle-state-machine.md` through
> `006-resource-handles.md` (lane L7); `007…`–`012…` (lane L8, separate file set).
> This document freezes **names, directories, and build boundaries** only:
> B-139 owns the bridge ABI detail, B-141/B-142 own the file-by-file host plans,
> B-140 owns the Mock simulator design.

## 1. Scope

This RFC decides where mobile code lives, what may depend on what, and which
commands build what. Concretely it fixes:

1. The split between the portable substrate (`src/mobile/`) and the host backends
   (`src/backend/android.rs`, `src/backend/ios.rs`).
2. Cargo feature names and `target_os` gates, and the dependency-isolation rules
   that keep desktop feature graphs free of mobile platform crates.
3. The Gradle/AAR project tree (`mobile/android/`) and the Xcode/XCFramework
   project tree (`mobile/apple/`).
4. The generated-bindings policy (manual C ABI first; codegen deferred).
5. The shared reference application location and its zero-platform-branch rule.
6. Resource ownership (which directory belongs to which workstream, what is
   generated rather than checked in).
7. Contributor commands and the per-host build matrix.

Non-goals: lifecycle semantics (B-133), runner compatibility details (B-134),
viewport math (B-135), capability vocabulary (B-136), resource lifetime rules
(B-137), ABI marshaling (B-139), host implementation step lists (B-141/B-142).
This document cites those rows instead of pre-empting them.

The plan's section 6 constraints apply verbatim: no Jetpack Compose or SwiftUI in
the portable contract, no promise of zero native glue, no raw platform objects in
the portable prelude.

## 2. Decisions

| # | Decision | Rationale |
|---|----------|-----------|
| D1 | `src/mobile/` is the **portable substrate**: lifecycle state types, viewport metrics, capabilities, resource handles, `UiHost`/`Application`, and the Mock simulator. It has **zero platform dependencies** and is compiled **by default** (no feature flag). | B-140 acceptance requires lifecycle/proxy edge cases to run in default-feature CI with no Android/iOS SDKs; plain data types add no compile cost or platform coupling. Rejected alternative: a default-off `mobile` feature (would force mobile test lanes to add a feature and split every `#[cfg]`). |
| D2 | `src/backend/android.rs` and `src/backend/ios.rs` are the host backends. They are gated `cfg(all(target_os = "android", feature = "android-backend"))` and `cfg(all(target_os = "ios", feature = "ios-backend"))`, mirroring the existing `linux_gtk`/`windows_win32`/`macos_cocoa` pattern. | Matches the established backend conventions in `src/backend/mod.rs` and `docs/guides/backend-development.md`; a backend module only ever compiles for its own OS **with** its feature. |
| D3 | Cargo features: `android-backend` and `ios-backend`, each pulling only target-gated optional dependencies. No feature gates the substrate. | Feature names follow `gtk-backend`/`windows-backend`/`cocoa-backend`. Never enable both new features on one host (same rule as today's two desktop backends). |
| D4 | Mobile platform crates (`jni`, NDK crates, `objc2*`) appear **only** under `[target.'cfg(target_os = "…")'.dependencies]` and only via their feature. Desktop feature graphs must never contain them. | Row B-132 must-have; disconfirmed per §11 with `cargo metadata`. |
| D5 | Kotlin/Java glue lives only under `mobile/android/**`; Swift/Objective-C glue only under `mobile/apple/**`. No Kotlin/Java/Swift/ObjC file may live under `src/`, `examples/`, or `mobile/reference/`. | Plan section 2 "host-private" rule; keeps review scopes clean. |
| D6 | Generated artifacts — `.so`, `.a`, `.xcframework`, `.aar`, `jniLibs/` — are **never checked in**. Host directories contain sources, pinned build configuration, and wrapper scripts only. | Reproducibility; prevents binary drift and repo bloat. Gradle wrapper JAR is the one conventional exception (a pinned tool, not a build output). |
| D7 | Bindings are **hand-written `extern "C"`** on both sides until the B-105 dual-host spike exits. No codegen crate (`uniffi`, `cbindgen`, `flapigen`, `safer-ffi`) enters the dependency graph in this phase. | Plan section 5: "Early host glue may be hand-written; generated bindings or a stable bridge layer are considered only after both prototypes expose the actual ABI surface." |
| D8 | The shared reference application is the workspace member `ngrs-mobile-reference` at `mobile/reference/counter-core/`, with **zero `cfg(target_os)` branches** and no platform imports. | Plan section 1 vision + B-105: "no target-specific branch in its shared Rust module". |
| D9 | `UiHost<B>` and the `Application<B>` trait live in `src/mobile/host.rs`. `DesktopEventSource` lives beside `Backend` in `src/ui.rs` (B-134 owns that contract). | Keeps the desktop trait surface in one place; mobile substrate stays platform-free. |
| D10 | Substrate module filenames are frozen: `mod.rs`, `lifecycle.rs`, `host.rs`, `viewport.rs`, `capabilities.rs`, `resources.rs`, `mock_host.rs`. | Sibling docs 002–006 and lane L8's 007–012 cite these paths; renaming after publication is a breaking process change. |
| D11 | Mobile items are exported as `native_gui_rs::mobile::*` and stay **out of** the `prelude` until the B-105 and B-143 gates pass. | The prelude is a stable DX contract; prototypes must not leak into it. |
| D12 | Planned contributor scripts (created by implementation rows, not this lane): `scripts/build_mobile_android.sh`, `scripts/build_mobile_apple.sh`, `scripts/check_mobile_boundaries.py`. | One command per host + one static boundary check (§11). |
| D13 | `src/mobile/` modules may not reference `jni`, `ndk-context`, `objc2*`, or any `#[cfg(target_os)]` attribute. Enforced by the boundary check. | The substrate must compile everywhere the crate compiles, or the B-140 default-CI promise breaks. |
| D14 | A backend module may become a directory (`src/backend/android/{mod.rs, ffi.rs, widgets.rs}`) without an API change; `src/backend/android.rs` and `src/backend/android/mod.rs` are interchangeable homes. | Lets the Android lane grow without a second layout decision; a file today, a directory when it needs one. |

## 3. Repository layout (target tree)

```text
native-gui-rs/
├── src/
│   ├── lib.rs                        # + `pub mod mobile;` (no flat re-exports, D11)
│   ├── ui.rs                         # Backend, DesktopEventSource (§B-134), Ui<B>
│   ├── backend/
│   │   ├── mod.rs                    # + two new gates (D2)
│   │   ├── mock.rs                   # unchanged; desktop-style event source
│   │   ├── linux_gtk.rs              # unchanged
│   │   ├── windows_win32.rs          # unchanged
│   │   ├── macos_cocoa.rs            # unchanged
│   │   ├── android.rs                # NEW: AndroidBackend (JNI + Views), target+feature gated
│   │   └── ios.rs                    # NEW: IosBackend (UIKit), target+feature gated
│   └── mobile/                       # NEW: portable substrate (always compiled, D1/D13)
│       ├── mod.rs                    # re-exports only; no logic
│       ├── lifecycle.rs              # HostState, LifecycleEvent, HostGeneration, AttachToken   (B-133)
│       ├── host.rs                   # UiHost<B>, Application<B>, HostConfig, HostDiagnostics (B-133)
│       ├── viewport.rs               # ViewportMetrics, Insets, SizeClass, conversions         (B-135)
│       ├── capabilities.rs           # PlatformCapabilities, CapabilityId, SupportTier         (B-136)
│       ├── resources.rs              # ResourceHandle, ResourceId, release queue               (B-137)
│       └── mock_host.rs              # MockMobileHost (design owned by B-140 / lane L8)
├── mobile/                           # NEW: host projects and the shared reference app
│   ├── README.md                     # contributor entry point (commands in §9)
│   ├── reference/
│   │   └── counter-core/             # workspace member `ngrs-mobile-reference` (D8)
│   │       ├── Cargo.toml
│   │       └── src/lib.rs            # Application<B> impl + Mock-driven tests
│   ├── android/                      # Gradle project (D5/D6)
│   │   ├── settings.gradle.kts
│   │   ├── build.gradle.kts
│   │   ├── gradle/wrapper/…          # pinned wrapper (checked in)
│   │   ├── nativegui/                # SDK module that produces the AAR
│   │   │   ├── build.gradle.kts      # cargo-ndk invocation; jniLibs staging; AAR metadata
│   │   │   └── src/main/
│   │   │       ├── AndroidManifest.xml
│   │   │       └── kotlin/…          # Kotlin host glue (private to this module)
│   │   └── app/                      # sample app consuming the AAR
│   └── apple/                        # Apple project (D5/D6)
│       ├── NativeGui/                # Swift package wrapping the XCFramework
│       │   ├── Package.swift
│       │   └── Sources/NativeGuiHost/ # Swift/ObjC host glue (private)
│       ├── SampleApp/                # Xcode project consuming the package
│       │   └── SampleApp.xcodeproj
│       └── build/                    # generated: NativeGui.xcframework (git-ignored)
└── scripts/
    ├── build_mobile_android.sh       # planned (D12)
    ├── build_mobile_apple.sh         # planned (D12)
    └── check_mobile_boundaries.py    # planned (D12)
```

Generated and ignored (additions to `.gitignore` at implementation time, D6):

```text
mobile/android/nativegui/src/main/jniLibs/
mobile/android/**/build/
mobile/apple/build/
```

## 4. Crate and feature design

### 4.1 `Cargo.toml` shape (names frozen, dependency list indicative)

```toml
[features]
# Mobile substrate is always compiled (D1) — no feature flag.
android-backend = ["dep:jni", "dep:ndk-context"]        # usable only with target_os = "android"
ios-backend = ["dep:objc2", "dep:objc2-ui-kit"]          # usable only with target_os = "ios"

[target.'cfg(target_os = "android")'.dependencies]
jni = { version = "…", optional = true }
ndk-context = { version = "…", optional = true }

[target.'cfg(target_os = "ios")'.dependencies]
objc2 = { version = "…", optional = true }
objc2-ui-kit = { version = "…", optional = true }
```

Exact crate versions and the full objc2 family list are confirmed by the
implementation rows (B-108/B-113) and the B-139 ABI RFC; the **feature names and
target gates above are frozen**.

### 4.2 `src/backend/mod.rs` additions

```rust
#[cfg(all(target_os = "android", feature = "android-backend"))]
pub mod android;

#[cfg(all(target_os = "ios", feature = "ios-backend"))]
pub mod ios;
```

### 4.3 `src/lib.rs` export rule

```rust
pub mod mobile;   // no `pub use mobile::…` flat re-exports (D11)
```

App code writes `use native_gui_rs::mobile::{UiHost, LifecycleEvent, ViewportMetrics};`.
When the mobile profile stabilizes (post-B-143), a follow-up RFC may add selected
items to `prelude`; that is an open question (OQ-5), not part of this layout.

### 4.4 Ownership rules inside `src/mobile/`

| Rule | Applies to | Enforced by |
|---|---|---|
| No platform crates, no `#[cfg(target_os)]`, no `extern "C"` items | `src/mobile/**` | `scripts/check_mobile_boundaries.py` (planned) + review |
| Platform crates allowed, but only via the module's own feature | `src/backend/android.rs`, `src/backend/ios.rs` | Cargo target gates (D2) + review |
| No Kotlin/Java/Swift/ObjC files | `src/**`, `examples/**`, `mobile/reference/**` | boundary check |
| No `jni`/`objc2` type in any public portable signature | `src/mobile/**` | review + boundary check (type-name allowlist) |

The boundary check is deliberately static and cheap: it greps for banned crate
names and `cfg(target_os` occurrences inside `src/mobile/`, and for banned file
extensions under `src/`/`examples/`/`mobile/reference/`. It runs in the default CI
lane, so a violation fails without any platform SDK present.

## 5. Host project layout

### 5.1 Android (`mobile/android/`)

Two Gradle modules in one project:

| Module | Role | Notes |
|---|---|---|
| `:nativegui` | SDK module producing the AAR. Runs `cargo-ndk` to build `libnative_gui_mobile.so` for `arm64-v8a` (devices) and `x86_64` (emulators), stages them into `src/main/jniLibs/`, and packages the Kotlin glue. | The AAR is the shipping artifact for B-106/B-111 packaging rows; the Rust entry points are declared in the same module's Kotlin facade. |
| `:app` | Sample/template application consuming `:nativegui`. Owns the Activity, manifest, resources, and signing config (signing material never in-repo, D6). | Mirrors the plan's "thin Activity/JNI host" — the Activity is lifecycle glue only. |

Rules:

- Kotlin/Java in these modules **never** imports shared application types: the
  boundary is the `extern "C"` entry points plus the Kotlin facade classes. The
  facade is private to `:nativegui` (D5).
- The Gradle wrapper is pinned and checked in; dependency versions are locked via
  the standard Gradle verification files (D6).
- The `cargo-ndk` invocation is the *only* place the Android target triples are
  named outside `Cargo.toml` and CI.

### 5.2 Apple (`mobile/apple/`)

| Item | Role | Notes |
|---|---|---|
| `NativeGui/Package.swift` | Swift package wrapping `NativeGui.xcframework` produced into `mobile/apple/build/`. | The package is the stable consumption point; the XCFramework path is generated (D6). |
| `NativeGui/Sources/NativeGuiHost/` | Swift/Objective-C host glue (scene delegate, UIWindow ownership, main-thread dispatch). Private. | B-142 owns the class list. |
| `SampleApp/SampleApp.xcodeproj` | Sample/template app consuming the package. | Mirrors the Android sample app role. |

The XCFramework is assembled by `scripts/build_mobile_apple.sh`: build the
`staticlib` for `aarch64-apple-ios` (device) and `aarch64-apple-ios-sim`
(simulator; optionally `x86_64-apple-ios`), then `xcodebuild -create-xcframework`.
This step requires a macOS host; every other step in §10 is cross-platform.

### 5.3 Reference application (`mobile/reference/counter-core/`)

- One crate, package `ngrs-mobile-reference`, implementing `Application<B>` for a
  counter (label + increment button + persisted count through `Backend::data_dir`).
- **Zero `cfg(target_os)`**, zero JNI/UIKit imports; the host projects embed this
  crate as the app core (Android via `cargo-ndk` staticlib/JNI build, Apple via
  the same staticlib inside the XCFramework).
- The Mock walkthrough lives in this crate's tests (driven by the B-140
  `MockMobileHost`), so the shared core is exercised in default-feature CI.
- The host sample apps contain no application logic beyond wiring: everything in
  `:app`/`SampleApp` is lifecycle and platform glue.
- B-105's exit criterion is asserted here: a CI grep over this crate fails on any
  `cfg(target_os` occurrence.

## 6. Generated-bindings policy

1. **Manual first (D7).** Both hosts are wired by hand-written `extern "C"`
   functions plus hand-written Kotlin/Swift declarations. Symbols are prefixed
   `ngrs_*` and version-checked through an `ngrs_mobile_abi_version()` export the
   hosts call at startup (detail owned by B-139).
2. **No codegen in the graph.** Codegen crates do not appear in `Cargo.toml`
   until a B-139 review records the measured toil argument (call-site count,
   churn, marshaling defects) required by the plan's section 5 debt rule.
3. **If codegen lands later:** generated sources are checked in, regenerated by a
   dedicated script, and reviewed like hand-written code. The generated layer
   stays inside `src/backend/android|ios` and the host directories — never in
   `src/mobile/`.
4. **Boundary check.** `scripts/check_mobile_boundaries.py` also rejects codegen
   attributes outside the two backend modules in the manual phase, so the policy
   is machine-checked rather than aspirational.

## 7. Contributor commands (frozen names, hosts noted)

| Command | Host | Proves |
|---|---|---|
| `cargo check --lib` | any | desktop graph unchanged; substrate compiles by default |
| `cargo test --lib mobile::` | any | lifecycle/viewport/capability/resource unit fixtures (B-133…B-137) |
| `cargo check -p ngrs-mobile-reference` | any | shared app core compiles with zero platform features |
| `cargo check --target aarch64-linux-android --features android-backend` | Win/Linux (+NDK) | Android backend compiles |
| `cargo ndk -t arm64-v8a -t x86_64 -o mobile/android/nativegui/src/main/jniLibs build --features android-backend` | Win/Linux (+NDK) | native libraries for the AAR |
| `./gradlew :nativegui:assembleDebug` (in `mobile/android/`) | any (+Android SDK) | AAR assembly |
| `cargo check --target aarch64-apple-ios --features ios-backend` | any (expected; check §11) | iOS backend compiles |
| `scripts/build_mobile_apple.sh` | macOS only | XCFramework assembly |
| `python scripts/check_mobile_boundaries.py` | any | D5/D13 boundary rules |

Full device/simulator run commands are owned by B-141/B-142; screenshot capture is
out of scope for mobile until a release gate requires it (plan section 8).

## 8. Build matrix

| # | Host | Target triple | Features | Command | Expected result | CI lane |
|---|---|---|---|---|---|---|
| M1 | any | host | default | `cargo check --lib` | PASS — substrate compiled, no platform deps pulled | existing default lanes |
| M2 | any | host | default | `cargo test --lib mobile::` | PASS — Mock fixtures only | default test lane (new module tests) |
| M3 | any | host | default | `cargo check -p ngrs-mobile-reference` | PASS — shared core, zero platform branches | new workspace lane |
| M4 | Win/Linux | `aarch64-linux-android` | `android-backend` | `cargo check --target aarch64-linux-android --features android-backend` | PASS — android backend type-checks | Android lane (needs NDK) |
| M5 | Win/Linux | `aarch64-linux-android` | `android-backend` | `cargo clippy … --all-targets -- -D warnings` | PASS | Android lane |
| M6 | any | `aarch64-apple-ios` | `ios-backend` | `cargo check --target aarch64-apple-ios --features ios-backend` | expected PASS (no linking on `check`; pure-Rust objc2) — **disconfirming check §11** | Apple cross lane |
| M7 | macOS | `aarch64-apple-ios*` | `ios-backend` | `scripts/build_mobile_apple.sh` | XCFramework produced | Apple packaging lane |
| M8 | any (+SDK) | — | `android-backend` | Gradle `:nativegui:assembleDebug` | AAR produced | Android packaging lane |
| M9 | any | host | desktop features | `cargo metadata` assertions (§11) | no mobile crates in desktop graphs | default lanes |

M4–M8 are declared now and created by B-106/B-108/B-113 implementation rows; M1–M3
and M9 are prerequisites the first mobile implementation row must wire.

## 9. Disconfirming checks (run at implementation; kill criteria from B-132)

1. **Dependency isolation (M9).** Run `cargo metadata --format-version 1` for
   `--features windows-backend`, `--features gtk-backend`, `--features cocoa-backend`
   (as applicable) and assert no `jni`/`ndk-context`/`objc2*` package appears.
   Also assert the default-features graph is unchanged from today's.
   *Kill:* any mobile crate present in a desktop graph ⇒ stop and fix the gating
   before any host code is written.
2. **Target-cfg soundness.** Build an intentionally feature-less Android target:
   `cargo check --target aarch64-linux-android` (no `android-backend`) must not
   compile `src/backend/android.rs` at all and must still succeed.
   *Kill:* the module compiles or the crate fails without its feature ⇒ gate bug.
3. **Cross-compile dry run.** From Windows/Linux: `rustup target add aarch64-linux-android`
   and run M4 with only the NDK present. From any host: add `aarch64-apple-ios` and
   attempt M6 (check only, no linking). Record actual results in the implementing
   row's Notes.
   *Kill:* M6 requires a macOS host in practice ⇒ the iOS compile lane must be
   documented Mac-only and the plan's "compile-verifiable from any host" pattern
   (B-452 precedent) is revised explicitly, not silently.
4. **Boundary check dry run.** Seed one violating file (a `cfg(target_os` line in a
   `src/mobile/` test) inside a scratch branch and confirm the checker fails;
   remove it and confirm pass. A checker that cannot fail is not evidence.
5. **Packaging dry run (paper).** Walk the M7/M8 command lists on a machine without
   the respective SDKs and record every missing prerequisite; the B-141/B-142 host
   plans must consume that list so packaging is reproducible, not improvised.

## 10. Open questions

| # | Question | Owner row | Resolution trigger |
|---|---|---|---|
| OQ-1 | Does `cargo check --target aarch64-apple-ios --features ios-backend` genuinely work from Windows/Linux (pure-Rust objc2, no linker)? | B-132 implementation + B-113 | First iOS backend commit (M6) |
| OQ-2 | AAR distribution shape: does `:nativegui` ship as a local project only, or also publish a versioned AAR to a local Maven repo for pilots? | B-111 | Android beta gate |
| OQ-3 | Does the reference crate need a second app (small list/detail) before the B-105 gate, or is the counter enough? | B-105 | Spike exit review |
| OQ-4 | When the workspace moves to edition 2024, `#[no_mangle]` becomes `#[unsafe(no_mangle)]`; keep edition 2021 until the mobile ABI freezes? | B-139 | ABI RFC |
| OQ-5 | Which mobile items (if any) join `prelude`, and when? | B-143/B-117 | After conformance manifest passes |
| OQ-6 | `src/backend/ios.rs` vs `apple.rs` naming: `ios.rs` is frozen here (matches B-113); confirm it covers any future Mac Catalyst/tvOS surface rejection cleanly. | B-139 | ABI RFC |

## 11. Cross-dependencies

- **B-133/B-134/B-135/B-136/B-137 (this lane):** consume the module map (D1/D10)
  and the export rule (D11); B-134 owns `DesktopEventSource` in `src/ui.rs` (D9).
- **B-138/B-139/B-140/B-141/B-142/B-143 (lane L8):** B-139 details the ABI this
  document bounds; B-140 implements `src/mobile/mock_host.rs`; B-141/B-142 own the
  file-by-file host plans inside the trees frozen in §5; B-143 consumes the
  capability vocabulary and the reference crate as the conformance vehicle.
- **B-105:** the dual-host spike is the first consumer of this layout; its exit
  criteria (no platform objects in shared code, deterministic graph restore) are
  asserted by D8 and §5.3.
- **B-106:** CI substrate adopts matrix rows M1–M3, M9 first.
- **B-102 (research-only mode):** this layout is design work permitted under the
  activated research-only plan; nothing here authorizes Android/iOS delivery dates.
- **Desktop v1:** untouched — no edits to `Ui`, `Backend`, `UiEvent`, `GuiError`
  are proposed by this document beyond B-134's separate RFC.
