# [ARCHIVED / DEPRECATED] Strategy Document: Native Mobile Backends (Permanently Retired)

> **STATUS: PERMANENTLY RETIRED & EXCLUDED (2026-09-26)**
>
> All work on mobile targets (Android and iOS) has been completely cancelled and permanently removed from the active roadmap and backlog.
> `native-gui-rs` is committed exclusively to desktop workstation control perfection (Windows Win32, Linux GTK4, macOS Cocoa).
> This document is retained solely as an architectural archive of historical mobile analysis.

> **Date:** 2026-09-12 | **Time horizon:** 2026 Q4 through 2031 Q3 | **Status:** Retired | **Review:** Complete (Out of Scope)
>
> **Scope note:** This is a v2+ companion to the desktop v1 roadmap. It does not change the `prd.md` decision that Android and iOS are out of scope for v1. Delivery dates assume the dedicated capacity in section 7 and do not reuse capacity already assigned to the advanced-controls program.
>
> **Execution note:** Quarterly mobile workstreams, sprint packaging, file ownership, and cross-program concurrency are maintained in the [Five-Year Concurrent Execution Plan](../roadmaps/five-year-concurrent-execution-plan.md). This strategy defines mobile outcomes and gates; the execution plan defines how agents work in parallel.

---

## Executive Summary

Android and iOS are viable future targets for native-gui-rs, but they are not two more desktop backends. The shared `WidgetKind`, `WidgetSpec`, `Ui`, Taffy layout, event vocabulary, and Mock backend are reusable. The current desktop execution contract is not: Win32 and GTK let Rust block in `wait_event`, while Android and iOS own application startup, suspension, restoration, and event delivery.

The strategy preserves the high-value portable surface: applications still create widgets, attach them, update properties, and handle normalized `UiEvent` values in Rust. A new host-driven application contract handles mobile lifecycle callbacks. Capability manifests distinguish behavior that is native, adapted to mobile conventions, or unsupported. Native document handles replace path assumptions, viewport metrics cover density and safe areas, and a general graphics-surface contract prevents iOS from being forced into Vulkan semantics.

Android is the first reference backend because it can be developed from Windows or Linux and validates JNI, Activity recreation, density, IME, and document-provider behavior. A small UIKit spike runs during Year 1 so Android assumptions do not become the portable contract. Full iOS work follows only after the shared lifecycle boundary passes both prototypes.

The funded reference program is two dedicated engineering FTE equivalents over five years at 70% planned allocation, or 7.0 planned engineer-years. The current one-engineer baseline is already committed to desktop work, so this is a conditional program, not a promise against present capacity.

**Fund a separate two-engineer mobile lane, prove one shared Rust application through Android and iOS host prototypes before stabilizing APIs, ship an Android core profile first, and claim mobile portability only after the same profile passes on Android, iOS, and Mock.**

---

## Step 0: Framework Selection

| Strategy question type | Primary frameworks (apply in full) | Supporting frameworks (scan only) | Skipped (why) |
|---|---|---|---|
| Multi-year platform expansion with high lifecycle and packaging uncertainty | Vision-to-Roadmap Cascade, Strategic Bet-Sizing, Option-Value Sequencing, Resource Allocation | Strategic Tension Surfacing, NOT-Doing, Roadmap Communication | Pricing and GTM are skipped because this plan decides product and engineering sequence, not commercialization |

### Context gate

| Check | Result | Consequence |
|---|---|---|
| Problem defined | Pass | Rust applications need one shared native-widget codebase that can reach phones and tablets without becoming a webview or custom-rendered toolkit. |
| Product baseline known | Pass | The repository has a shared widget graph, Mock backend, GTK and Win32 backends, Taffy layout, normalized events, and a developing Cocoa backend. |
| Market/customer evidence | Partial | No mobile adopter interviews, issue demand, or funded pilots are recorded. Demand is T6 and must be validated before backend GA investment. |
| Resource constraints known | Pass | The PRD records one Rust engineer plus a part-time reviewer. That capacity is already sequenced against desktop milestones. |
| Company strategy alignment | Partial | Mobile extends the native-controls thesis but conflicts with v1 scope and competes directly with macOS and advanced-controls work for native-platform expertise. |

### Current-state evidence

- The portable model already separates widget specifications and IDs from native implementations (`../src/widgets.rs`, T1).
- `Backend` combines widget operations with blocking `poll_event` and `wait_event`, and `Ui::run_until_closed` assumes a desktop-owned window lifetime (`../src/ui.rs`, T1).
- Platform modules and Cargo dependencies only cover Mock, GTK, Win32, and a partial Cocoa implementation (`../src/backend/mod.rs`, `../Cargo.toml`, T1).
- The v1 PRD explicitly excludes iOS, tvOS, Android, and WASM, so mobile requires a future-scope decision rather than silent v1 expansion (`../prd.md`, T1).
- The product roadmap already identifies the async bridge, accessibility, DPI, and threading contract as unfinished foundations; mobile depends on all four (`docs/roadmaps/product-improvements-roadmap.md`, T1).
- Rust publishes ARM64 Android, ARM64 iOS, and ARM64 iOS Simulator standard libraries as Tier 2 targets without host tools. This validates cross-compilation availability, not GUI integration or runtime quality (Rust Compiler Platform Support, T3).

### Local hypothesis and disconfirming check

**Hypothesis:** native-gui-rs can preserve its portable widget-building API if event-loop ownership is separated from widget operations and mobile hosts deliver lifecycle and UI callbacks into a Rust-owned application model.

**Disconfirming check:** By the end of Year 1 Q2, the same backend-agnostic counter application must create native controls, update state, survive host detach/reattach, and receive events through an Android Activity and an iOS `UIWindowScene`, with no target-specific branch in its shared Rust module. If either prototype requires platform objects in the shared app API or cannot restore the widget graph deterministically, stop backend expansion and redesign the host boundary.

---

## 1. Vision Statement: One Rust Application Core, Two Native Mobile Hosts

By 2031-09-30, native-gui-rs will let a Rust application share its widget graph, state transitions, and event handling across Android and iOS while rendering genuine Android View and UIKit controls, with the portable mobile profile passing the same behavioral suite on Mock and both mobile backends.

**Falsification test:** The vision is false if, on 2031-09-30, a core reference application needs target-specific branches in its shared Rust module, either mobile backend lacks a stable lifecycle/restoration path, or any required mobile-profile capability has undocumented behavioral differences.

### What "portable mobile" means

1. **Portable:** The same intent, state transition, and observable event contract passes on Mock, Android, and iOS.
2. **Adapted:** The intent remains portable but presentation follows platform conventions, such as a desktop menu becoming an Android overflow action or iOS navigation action.
3. **Capability-gated:** A useful feature is unavailable on a device or platform. Applications can query support and receive `GuiError::UnsupportedCapability`, never a silent no-op.
4. **Host-private:** JNI, Kotlin/Java, Swift/Objective-C, UIKit, and Android framework objects remain inside backend and packaging layers. They do not appear in shared application code.
5. **Desktop-compatible:** Existing desktop applications retain `create`, `attach`, setters, `UiEvent`, `dispatch_events`, and `run_until_closed`; mobile support is additive at the application-runner layer.

---

## 2. Strategy Pillars: Preserve the Builder, Change Event Ownership

| # | Pillar | Strategic intent | Maps to vision how |
|---|---|---|---|
| P1 | Host-driven lifecycle | Separate widget operations from event-loop ownership and model attach, detach, resume, suspend, restoration, and termination explicitly. | Lets Android and iOS own their required run loops without leaking platform callbacks into application logic. |
| P2 | Native semantics with explicit adaptation | Define portable, adapted, and capability-gated behavior for every exposed mobile capability. | Preserves honest portability while respecting phone, tablet, and desktop interaction conventions. |
| P3 | Rust-owned state, thin native hosts | Keep widget identity, application state, command handling, and Mock behavior in Rust; limit Kotlin/Java and Swift/Objective-C to lifecycle, packaging, and native-control bridges. | Maximizes shared code without making zero native glue an artificial constraint. |
| P4 | Device-grade quality before platform claims | Gate releases on lifecycle restoration, IME, accessibility, safe areas, packaging, security, emulator/simulator CI, and physical-device smoke tests. | Prevents a one-screen demonstration from being marketed as a production backend. |

### Shared architecture target

The exact public shape is decided by RFC, but the separation must resemble:

```rust
pub trait Backend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()>;
    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()>;
    fn capabilities(&self) -> &PlatformCapabilities;
    // Portable widget operations remain here.
}

pub trait DesktopEventSource: Backend {
    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>>;
    fn wait_event(&mut self) -> GuiResult<UiEvent>;
}

pub enum LifecycleEvent {
    HostAttached(ViewportMetrics),
    Resumed,
    Suspended,
    HostDetached,
    MemoryWarning,
    Terminating,
}

pub trait Application<B: Backend> {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<()>;
    fn event(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<()>;
    fn lifecycle(&mut self, ui: &mut Ui<B>, event: LifecycleEvent) -> GuiResult<()>;
}
```

Required architecture properties:

- Desktop runners continue to block efficiently through `DesktopEventSource` and preserve `Ui::run_until_closed` behavior.
- Android and iOS hosts invoke lifecycle entry points and deliver translated native callbacks on the UI thread.
- `Ui` owns the portable widget graph; a backend can rebuild native controls after Activity or scene recreation without changing `WidgetId` values.
- UI mutation is main-thread-only. A sendable `UiProxy` or command channel posts results from background work without making native controls `Send` or `Sync`.
- `PlatformCapabilities` reports support at compile time and runtime, including device-class differences such as compact phone versus tablet split views.
- `ResourceHandle` abstracts Android content URIs and iOS security-scoped URLs; shared application code must not assume that a selected document is a filesystem path.
- A backend-specific raw-handle layer remains outside the portable prelude and cannot be required by shared examples.

### Mobile semantic profile

| Existing concept | Required mobile meaning | Support tier |
|---|---|---|
| `Window` | Root content associated with an Android Activity or iOS scene; additional windows depend on device capability | Adapted |
| `show` / `hide` | Attach/present or remove/conceal native content without implying process termination | Portable |
| `run_until_closed` | Desktop-only runner; mobile hosts call the application contract | Capability-gated |
| `Container`, Taffy size, position | Density-aware layout inside safe-area and software-keyboard insets | Portable after viewport extension |
| Menus and shortcuts | Android toolbar/overflow actions and iOS navigation/toolbar actions; hardware shortcuts where present | Adapted |
| Context menu | Long-press or platform context-menu interaction | Adapted |
| `FileChooserDialog` | Android document provider or iOS document picker returning an opaque resource handle | Adapted |
| Tooltip | Accessibility description or long-press help only where native conventions support it | Capability-gated |
| `Tabs` | In-content tabs, Android tab navigation, or iOS tab/navigation presentation according to declared intent | Adapted |
| `TreeView`, `DataGrid`, `SplitPane` | Expandable or virtual collection views; split presentation primarily on tablets | Capability-gated until separate profiles pass |
| Row drag and drop | Touch drag where supported, with device- and control-level capability reporting | Capability-gated |
| `VulkanCanvas` | Android Vulkan surface; iOS uses a future graphics-surface contract backed by Metal or explicitly reports unsupported | Capability-gated |

### Portable mobile capability manifest

| ID | Capability group | Minimum portable outcome | Target |
|---|---|---|---|
| MOB-C01 | Host lifecycle | Attach, detach, resume, suspend, terminate, memory pressure, deterministic teardown, and no callbacks after detach | Y1 |
| MOB-C02 | Widget graph restoration | Stable IDs, create/attach/show/hide/remove, backend rebind after host recreation, and state reapplication | Y1 |
| MOB-C03 | Viewport and layout | Density-independent units, scale factor, orientation, safe areas, software-keyboard inset, and relayout | Y1-Y2 |
| MOB-C04 | Core controls | Window/root, Container, Label, Button, Checkbox, RadioButton, Slider, SpinBox, Separator, Image, ProgressBar, and LinkLabel | Y2-Y4 |
| MOB-C05 | Text and IME | TextInput and TextArea editing, selection, submit/change events, Unicode, composition, focus, and keyboard dismissal | Y2-Y4 |
| MOB-C06 | Choice and collections | ComboBox-equivalent choice, Tabs, DataList/ListView virtualization, selection, activation, and bounded updates | Y2-Y4 |
| MOB-C07 | Dialogs and resources | Alert/confirm, date picker, document open/save, opaque resource access, cancellation, and parent lifecycle | Y2-Y4 |
| MOB-C08 | Commands and navigation | Portable actions, adapted menus/toolbars, back navigation, deep-link delivery, context actions, and hardware shortcuts | Y2-Y4 |
| MOB-C09 | Threading and async | Main-thread contract, sendable command proxy, cancellation, background completion, and deterministic event ordering | Y1-Y3 |
| MOB-C10 | Accessibility and adaptation | Accessible names/roles/values/actions, focus traversal, screen readers, dynamic text, locale, theme, and reduced motion | Y2-Y5 |
| MOB-C11 | Input and graphics | Touch/pointer normalization, gestures needed by portable controls, Canvas, Android Vulkan, and capability-gated iOS graphics surface | Y3-Y5 |
| MOB-C12 | Distribution and operations | Reproducible Android and iOS packages, resources, diagnostics, crash symbols, dependency inventory, CI, device smoke, and release docs | Y1-Y5 |

The mobile core profile is MOB-C01 through MOB-C10 plus portable Canvas behavior from MOB-C11. Advanced grids, trees, split panes, drag/drop, multiple scenes, and native GPU APIs are expansion profiles and do not block the first mobile GA.

---

## 3. Strategic Bets: Fund the Shared Contract More Heavily Than Either Backend

### Bet 1: Mobile Lifecycle and Portability Substrate

- **Pillar:** P1, P2, P3
- **Category:** Core
- **Hypothesis:** If event ownership, lifecycle, viewport metrics, capability discovery, resource handles, and UI-thread dispatch become explicit shared contracts, then Android and iOS can preserve the existing widget-building model without infecting application code with platform APIs.
- **Confidence:** H - based on the repository's existing backend separation and retained widget metadata (T1), plus the direct mismatch between blocking desktop loops and host-driven mobile lifecycle (T1/T3).
- **Investment:** 2.4 planned engineer-years over five years, or 34.3% of mobile-program engineering capacity.
- **Success criteria:** MOB-C01 through MOB-C03 and MOB-C09 pass on Mock, Android, and iOS prototypes by Year 1 Q4; desktop examples remain source-compatible; one shared counter app contains no target-specific branch.
- **Kill criteria:** If both host prototypes cannot share widget identity, event delivery, and restoration semantics by Year 1 Q2, freeze backend work and redesign the application ownership model before stabilizing any mobile API.
- **Key assumption:** The retained `WidgetSpec` graph contains enough portable state to recreate native controls without making the native host the application source of truth.

### Bet 2: Android as the First Production Mobile Backend

- **Pillar:** P2, P3, P4
- **Category:** Adjacent
- **Hypothesis:** If native Android Views are driven through a thin host/JNI bridge behind the mobile substrate, then native-gui-rs can ship a useful phone/tablet backend while preserving Rust-owned application state and deterministic Mock tests.
- **Confidence:** M - Rust and Android NDK/JNI provide a viable toolchain (T3), but this repository has no Android packaging, lifecycle, IME, or accessibility prototype (T1/T6).
- **Investment:** 1.5 planned engineer-years of Android-specific work over Years 1-5, or 21.4% of capacity; shared substrate and quality investment are additional.
- **Success criteria:** Android passes MOB-C01 through MOB-C10 and portable Canvas scenarios; an AAR or equivalently documented package builds for ARM64 devices and x86-64 emulators; two reference apps survive rotation, background restoration, and process recreation; one external pilot ships a test release by Year 3 Q3.
- **Kill criteria:** If reproducible packaging plus native control callbacks cannot work without exposing JNI objects to shared application code by Year 2 Q1, stop the in-tree backend and publish the host bridge as an experimental external adapter.
- **Key assumption:** The classic Android View system remains supportable enough to provide imperative native controls without requiring Jetpack Compose in the Rust-facing contract.

### Bet 3: UIKit After the Contract Survives an Early Apple Spike

- **Pillar:** P1, P2, P4
- **Category:** Transformational
- **Hypothesis:** If a Year 1 UIKit spike validates the shared lifecycle boundary and Android later proves the mobile profile, then an iOS backend can reuse the Rust model, Mock suites, semantics, and packaging lessons while implementing only Apple-specific hosting and native controls.
- **Confidence:** L - iOS native compilation is established (T3), but the repository lacks a complete Cocoa backend, UIKit bindings, Xcode packaging, Apple lifecycle tests, and a named macOS/iOS owner (T1/T6).
- **Investment:** 1.0 planned engineer-year of iOS-specific work over Years 1-5, or 14.3% of capacity; shared substrate and release investment are additional.
- **Success criteria:** iOS passes MOB-C01 through MOB-C10 and portable Canvas scenarios; an XCFramework or equivalent documented artifact supports ARM64 devices and simulator CI; VoiceOver, Dynamic Type, scene reconnection, document access, and two pilot apps pass by Year 5 Q2.
- **Kill criteria:** Do not enter full UIKit implementation without a dedicated Apple owner and maintained macOS/Xcode CI by Year 3 Q3. Keep iOS experimental if scene restoration, IME, or accessibility cannot pass by Year 4 Q4.
- **Key assumption:** UIKit remains a viable imperative native-control layer and thin Swift/Objective-C hosting is acceptable to adopters who want shared Rust application logic.

### Bet 4: Mobile Conformance, Distribution, and Adoption

- **Pillar:** P2, P4
- **Category:** Core
- **Hypothesis:** If capability manifests, host simulators, package templates, device tests, accessibility checks, diagnostics, examples, and adopter pilots are funded as product work, then mobile support can mature beyond demonstrations without weakening desktop reliability.
- **Confidence:** M - the repository's Mock and CI matrix patterns are strong reusable evidence (T1), but mobile device infrastructure and adopter demand are unproven (T6).
- **Investment:** 2.1 planned engineer-years over five years, or 30.0% of capacity.
- **Success criteria:** Every portable capability maps to a versioned scenario; CI builds both packages and runs emulator/simulator smoke tests; physical-device evidence is recorded at each beta/GA gate; three external pilots run one shared app core; release documentation lists every adapted and unsupported behavior.
- **Kill criteria:** If fewer than two credible pilot applications exist by Year 3 Q2, stop GA date commitments and maintain mobile as experimental until demand is demonstrated.
- **Key assumption:** Contributors or sponsors will provide reliable access to Apple hardware, representative Android devices, and platform-specific review.

### Portfolio Balance Check

| Category | Bets | Planned engineer-years | % of investment | Target range | Assessment |
|---|:---:|---:|---:|---:|---|
| Core | 2 | 4.5 | 64.3% | 50-70% | In range; lifecycle and release quality receive most capacity. |
| Adjacent | 1 | 1.5 | 21.4% | 20-30% | In range; Android is the lower-risk platform expansion. |
| Transformational | 1 | 1.0 | 14.3% | 5-15% | In range but low confidence; iOS remains gated on ownership and the early spike. |
| **Total** | **4** | **7.0** | **100%** | **100%** | Balanced only as a separately funded lane. |

---

## 4. Sequencing Rationale: Prove Both Hosts, Productize Android, Then Scale UIKit

| Sequence | Bet | Rationale type | Counterfactual |
|:---:|---|---|---|
| 1st | Mobile lifecycle and portability substrate | Dependency and option value | If Android widgets land first, Activity/JNI assumptions become accidental shared policy and later force iOS or desktop breakage. |
| Parallel spike | Minimal Android and UIKit hosts | Information and risk | If UIKit is postponed until after Android API stabilization, the project discovers Apple lifecycle incompatibilities only after public contracts harden. |
| 2nd | Android production backend | Accessibility and information | If iOS is productized first, every development and CI cycle requires Apple hardware and the team learns less cheaply about the shared profile. |
| 3rd | UIKit production backend | Dependency | If both full backends run concurrently before Android stabilizes the profile, two teams debug the contract and native wiring simultaneously with no reference behavior. |
| Continuous | Conformance, distribution, and adoption | Risk and product credibility | If quality work waits until backend completion, lifecycle, accessibility, and packaging defects become architectural rather than incremental fixes. |

**Critical path:** Mobile lifecycle RFC -> dual-host vertical slice -> Android mobile-profile conformance -> iOS mobile-profile conformance -> cross-mobile stable release.

**Information gates:** The dual-host prototype decides whether the current `Ui<B>` ownership model survives. Android alpha calibrates the core profile. Pilot usage decides whether iOS proceeds to stable support and whether expansion profiles earn investment.

### Five-year outcome map

| Year | Dates | Primary outcome | Product release gate |
|---|---|---|---|
| Year 1 | 2026-10-01 to 2027-09-30 | Lifecycle RFC, capability model, resource and viewport abstractions, plus Android and UIKit vertical slices | Same shared counter app runs through both native hosts; MOB-C01-C03 and C09 pass in prototype suites |
| Year 2 | 2027-10-01 to 2028-09-30 | Android core controls, text/IME, documents, navigation, restoration, and alpha package | MOB-C01-C09 pass on Mock and Android; emulator plus two physical-device smoke configurations are green |
| Year 3 | 2028-10-01 to 2029-09-30 | Android beta/GA, pilot applications, and iOS implementation entry | Android MOB-C01-C10 plus Canvas pass; package/docs stable; at least one external pilot; Apple ownership gate passes |
| Year 4 | 2029-10-01 to 2030-09-30 | UIKit core controls, text/IME, resources, scene lifecycle, accessibility, and alpha | iOS MOB-C01-C10 pass on Mock and simulator; device lifecycle and VoiceOver gates pass |
| Year 5 | 2030-10-01 to 2031-09-30 | iOS beta/GA and unified mobile-profile stabilization | Both mobile backends pass the same manifest, three pilots run shared app cores, and no undocumented semantic difference remains |

### Backlog execution map

The complete mobile program is tracked by **B-101 through B-117**, with implementation-ready design work in **B-132 through B-143**.

| Outcome | Backlog |
|---|---|
| Program capacity, architecture, semantics, host spikes, and conformance | B-101 through B-106 |
| Implementation-ready mobile design tranche | B-132 through B-143 |
| Android backend and release | B-107 through B-111 |
| iOS backend and release | B-112 through B-116 |
| Cross-program adoption and release governance | B-117 |

**What's next:** Decide B-102 capacity, draft B-103 and B-104 in parallel, run the B-105 dual-host disconfirming spike, then build B-106 conformance infrastructure before either production backend epic starts.

---

## 5. Strategic Tensions: Mobile Must Not Consume Desktop Credibility

| Tension | Bet A | Bet B | Type | Resolution | What we lose |
|---|---|---|---|---|---|
| Desktop v1 completion vs mobile expansion | macOS, stability, existing parity | All mobile bets | Resource | Mobile remains v2+ and receives no committed date until a separate two-FTE lane exists. | A later mobile start and less near-term platform reach. |
| Advanced controls vs mobile | B-067 program | B-101 program | Resource | Treat their capacity plans as additive. If the same owners are proposed, rebaseline both plans and defer one program explicitly. | The project cannot market every long-range roadmap as concurrently staffed. |
| Identical API vs native convention | Existing desktop concepts | Mobile capability profile | Strategic | Preserve intent and observable state, but mark adapted presentation and unsupported behavior explicitly. | Some applications cannot move to mobile without UX adaptation. |
| Pure Rust packaging vs maintainable native integration | Rust-owned application | Thin Kotlin/Java and Swift/Objective-C hosts | Platform | Permit audited host glue while prohibiting native objects in shared app APIs. | A completely Rust-only project tree is not a goal. |
| Android first vs cross-platform neutrality | Android reference backend | UIKit viability | Timing | Run the smallest UIKit host spike during Year 1 and require it to approve the lifecycle RFC. | Some duplicate prototype work before Android alpha. |
| Stable widget IDs vs host recreation | Rust-retained graph | OS-owned Activity/scene lifecycle | Platform | Make native handles replaceable and rebuild from portable state; callbacks carry stable IDs, never cached native pointers. | Backends need explicit teardown/rebind complexity. |

**Strategic debt created:** Android alpha may support only one Activity root and iOS alpha only one foreground scene. Those constraints must become explicit capabilities and be revisited before Year 5 GA. Early host glue may be hand-written; generated bindings or a stable bridge layer are considered only after both prototypes expose the actual ABI surface.

---

## 6. What We Are NOT Doing

| # | Item | Category | Why not | What we lose | Reconsider if |
|---|---|---|---|---|---|
| 1 | Add Android or iOS to v1 | Deferred | Desktop parity, macOS, threading, accessibility, and DPI foundations are already committed and mobile changes application lifecycle. | Earlier mobile experimentation under the main support promise. | v1 gates are stable and the B-102 capacity gate passes. |
| 2 | Require all 27 desktop widget kinds for first mobile GA | Declined | Several controls have poor phone semantics and would delay useful core applications. Scenario-based mobile profiles are more honest. | Immediate source compatibility for data-heavy desktop applications. | Pilot demand funds an expansion profile with portable semantics on both platforms. |
| 3 | Use SwiftUI or Jetpack Compose as the primary backend contract | Declined | Their declarative, language-coupled runtimes do not fit the current imperative Rust widget model or thin-host boundary. | Access to their newest composition APIs and ecosystem components. | A maintained bridge proves lifecycle, state, accessibility, and packaging with less complexity than UIKit/Views. |
| 4 | Promise zero Kotlin/Java, Swift, or Objective-C glue | Declined | Mobile operating systems own lifecycle and packaging, and a small native host is safer than exposing framework objects through broad FFI. | A pure-Rust repository claim. | Stable Rust bindings cover full lifecycle and native widget hosting without reducing debuggability. |
| 5 | Pretend iOS has native Vulkan parity | Declined | Metal is the native graphics API; MoltenVK is a provider choice, not an identical platform primitive. | A single Vulkan-only graphics story. | A funded provider passes App Store, performance, lifecycle, and maintenance gates. |
| 6 | Expose raw `Activity`, `UIView`, JNI object, or Objective-C pointer types in the portable prelude | Declined | Raw host objects make shared code platform-specific and create lifetime/thread hazards. | Immediate access to every platform API from core. | Never for the portable prelude; backend-specific extension crates can provide explicit escape hatches. |
| 7 | Expand to tvOS, watchOS, foldable-specific APIs, or desktop-on-Android modes in the core profile | Deferred | They multiply lifecycle and interaction profiles before phone/tablet fundamentals are proven. | Early reach into adjacent device classes. | Core mobile GA is stable and at least two funded adopters require the same profile. |

**Stakeholder communication:** Describe mobile as a separately funded v2+ platform program with a smaller, explicit core profile. Do not present five-year dates as commitments until capacity, dual-host architecture, and pilot gates pass. Explain adapted behavior as native UX fidelity rather than incomplete desktop emulation.

---

## 7. Resource Plan: Two Dedicated Engineers Are the Minimum Credible Lane

**Capacity decision, 2026-09-15 (MOB-001).** The required two dedicated mobile
engineering FTE equivalents, Android/shared owner, and Apple/quality owner are
not recorded. The current engineer is already allocated to desktop work and
cannot be counted again. The mobile program is therefore in research-only mode:
time-boxed architecture and dual-host spikes may proceed, while Android and iOS
implementation dates are removed from the committed horizon. The 70% planned,
20% reactive, and 10% exploration allocation remains protected. A quarterly
review may restore delivery sequencing only with additive funding and named
owners.

### Capacity model

The table is required program capacity, not current staffing. These FTE equivalents are separate from the four-engineer advanced-controls reference team. Sharing people between the two plans requires a portfolio rebaseline rather than counting one engineer twice.

| Team/Function | Total FTE | Planned (70%) | Reactive (20%) | Exploration (10%) | Override? |
|---|---:|---:|---:|---:|---|
| Engineering | 2.0 | 1.40 | 0.40 | 0.20 | No; upstream SDK churn, device failures, and desktop regressions require reserve. |
| Product/design | 0.4 | 0.28 | 0.08 | 0.04 | May be contributed by maintainers, but mobile adaptation and accessibility need named ownership. |
| Security/release review | 0.2 | 0.14 | 0.04 | 0.02 | `[UNVERIFIED]`; concentrated around FFI, package signing, document access, and GA. |

**Capacity arithmetic:** Two engineering FTE over five years at 70% planned allocation provide `2 x 5 x 0.70 = 7.0` planned engineer-years. The repository's current one engineer would provide only 3.5 planned engineer-years if assigned exclusively to mobile, but that engineer is already committed to desktop work.

### Per-bet allocation

| Bet | Planned eng-years | Product/design | Security/review | Active duration | Dependencies |
|---|---:|---:|---:|---|---|
| Lifecycle and portability substrate | 2.4 | 0.10 FTE in Years 1-2 | FFI/thread review | 5 years including compatibility | Existing `Ui`, Mock, M4 async bridge, M11 DPI, M15 threading |
| Android backend | 1.5 | 0.15 FTE in Years 2-3 | JNI and package review | 4 years | Android SDK/NDK, Gradle host, device access |
| UIKit backend | 1.0 | 0.15 FTE in Years 4-5 | Apple package/signing review | Spike plus 2 active years | macOS/Xcode CI, UIKit host, Apple platform owner |
| Conformance, distribution, and adoption | 2.1 | 0.18 FTE throughout | Accessibility/release reviews | 5 years | CI, emulator/simulator, physical devices, pilots |
| **Total** | **7.0** | **Within 0.28 planned FTE** | **Within 0.14 planned FTE except gated reviews** | **5 years** | **Conditional on dedicated funding** |

### Annual engineering allocation

| Year | Substrate | Android | iOS | Quality/distribution | Total planned FTE |
|---|---:|---:|---:|---:|---:|
| Year 1 | 0.80 | 0.25 | 0.10 | 0.25 | 1.40 |
| Year 2 | 0.55 | 0.55 | 0.05 | 0.25 | 1.40 |
| Year 3 | 0.40 | 0.50 | 0.15 | 0.35 | 1.40 |
| Year 4 | 0.35 | 0.15 | 0.45 | 0.45 | 1.40 |
| Year 5 | 0.30 | 0.05 | 0.25 | 0.80 | 1.40 |
| **Total engineer-years** | **2.40** | **1.50** | **1.00** | **2.10** | **7.00** |

### Ownership model

1. Mobile architecture and Android owner: shared lifecycle, Mock reference, JNI bridge, Android controls, and Gradle packaging.
2. Apple and quality owner: UIKit bridge, Xcode packaging, accessibility, conformance infrastructure, device testing, and cross-platform release evidence.

Both owners review the portable contract. Neither platform owner can unilaterally add shared behavior that the other prototype has not evaluated.

**Hiring implications:** Secure two dedicated engineering FTE equivalents, or one additional engineer plus an explicit reassignment that pauses another roadmap. Senior native-platform hiring or sponsorship needs 3-7 months. Apple work also requires maintained macOS hardware and signing ownership. If the Year 1 Q2 capacity gate fails, keep only time-boxed architecture research and remove Android/iOS release dates.

**Capacity check:** Planned allocation is exactly 70%; reactive plus exploration remain 30%. No year exceeds 1.4 planned engineering FTE. The plan is not executable concurrently with the existing advanced-controls plan unless their teams are additive.

---

## 8. Quarterly Gates: Each Platform Claim Follows Lifecycle, Accessibility, and Package Evidence

Quarters are program-relative: Year 1 Q1 is October-December 2026 and Year 5 Q4 is July-September 2031.

| Quarter | Primary focus | Gate criteria (pass/fail) | Adaptation trigger | Kill or defer criterion |
|---|---|---|---|---|
| Y1 Q1 | Scope, demand, and lifecycle RFC | Mobile profile draft, semantic matrix, threading/lifecycle proposal, two adopter problem interviews, and thin-host ABI threat review complete | Current `Backend` cannot be split without breaking desktop call sites | No credible shared application boundary can be proposed |
| Y1 Q2 | Dual-host disconfirming prototypes and capacity | One shared counter app runs through Android Activity and iOS scene hosts; attach/detach and native click events work; two-FTE ownership plan approved | Either host needs platform objects in shared app code | Prototype fails on either host or capacity remains unowned: research-only mode |
| Y1 Q3 | Retained graph and Mock lifecycle | MOB-C01-C03/C09 reference state machines pass in Mock; native handles are replaceable; teardown has no late callbacks | WidgetSpec lacks state required for deterministic rebuild | Stable IDs or state cannot survive host recreation |
| Y1 Q4 | Architecture alpha | Android and iOS prototypes rebuild the same graph; capability snapshots and viewport metrics pass; desktop tests remain green | More than one desktop public call needs removal | No source-compatible desktop migration path exists |
| Y2 Q1 | Android host and core controls | Reproducible debug package; root, container, label, button, checkbox, image, slider, and progress scenarios pass | JNI ownership or local-reference pressure appears in stress tests | Packaging or callbacks require JNI objects in shared APIs |
| Y2 Q2 | Android text, IME, and layout | TextInput/TextArea composition, Unicode, focus, keyboard insets, rotation, density, and safe-area scenarios pass | OEM keyboard behavior exposes contract ambiguity | Composition corrupts text or blocks native accessibility |
| Y2 Q3 | Android resources and lifecycle | Document open/save, alerts, date choice, background/foreground, Activity recreation, low-memory response, and async proxy pass | Path-based APIs cannot migrate compatibly | Resource access or restoration loses user state |
| Y2 Q4 | Android alpha | MOB-C01-C09 pass on emulator and two physical configurations; example template, diagnostics, and known capability table publish | Crash-free smoke or event ordering is flaky | Any lifecycle severity-1 issue remains unresolved |
| Y3 Q1 | Android collections and accessibility | Choice, tabs, virtual lists, TalkBack, dynamic text, locale, theme, commands, and back navigation pass | Collection behavior needs an expansion profile | Core list cannot remain native, virtualized, and accessible |
| Y3 Q2 | Android beta and pilots | Public beta package, upgrade test, two pilot candidates, 8-hour soak, crash symbols, and dependency inventory pass | Fewer than two credible pilot candidates | No pilots: freeze GA dates and remain experimental |
| Y3 Q3 | Android GA and Apple ownership | MOB-C01-C10 plus Canvas pass; one pilot test release; semver/support policy publishes; dedicated Apple owner and macOS CI confirmed | Pilot exposes missing core semantics | Android has an unresolved lifecycle/accessibility blocker or Apple ownership fails |
| Y3 Q4 | UIKit production foundation | XCFramework/static package path, scene host, root/container/label/button/input, callbacks, and graph rebuild pass on device and simulator | Swift/Objective-C host surface grows beyond audited lifecycle bridge | Native objects leak into shared application contracts |
| Y4 Q1 | UIKit core controls and layout | MOB-C03-C06 core scenarios pass with safe areas, rotation, Dynamic Type, touch, and list virtualization | Compact and regular size classes need separate capability values | Core controls require custom-drawn replacements |
| Y4 Q2 | UIKit text, documents, and commands | IME/Unicode, document picker/resource handles, alerts, dates, navigation actions, links, and async proxy pass | Security-scoped resource lifetime differs from shared handle contract | Resource lifetime cannot be made deterministic and safe |
| Y4 Q3 | UIKit lifecycle and accessibility | Scene disconnect/reconnect, background/foreground, memory warning, VoiceOver, focus, locale, theme, and teardown pass | Multiple-scene support threatens core schedule | Single-scene restoration or VoiceOver remains broken |
| Y4 Q4 | iOS alpha | MOB-C01-C10 pass on simulator plus two physical configurations; package template, diagnostics, and capability table publish | Signing/package workflow is not reproducible for contributors | IME, accessibility, lifecycle, or packaging severity-1 defect remains |
| Y5 Q1 | iOS beta and pilots | Two pilot apps, upgrade test, 8-hour soak, crash symbols, privacy manifest/dependency inventory, and release candidate pass | Pilot needs an expansion-profile widget | Fewer than two viable pilots: keep backend experimental |
| Y5 Q2 | iOS GA | Mobile core profile and Canvas pass; support policy, migration guide, and physical-device evidence publish | A required capability differs from Android semantics | Any undocumented difference or unresolved severity-1 defect |
| Y5 Q3 | Cross-mobile stabilization | Same app core packages for both platforms; tablet adaptation, graphics capability, long-duration tests, and desktop regression matrix pass | Expansion features destabilize core | More than one backend misses a required core scenario |
| Y5 Q4 | Mobile profile 1.0 decision | Three external pilots, all required manifests green, complete semantic matrix, ownership rotation, and annual SDK update drill pass | Adoption or ownership is below threshold | Release platforms independently; do not claim cross-mobile GA unless both pass |

**Replanning protocol:** Review confidence monthly and make a continue/pivot/defer decision each quarter. Replan immediately when a mobile SDK deprecates a required API, a platform owner leaves, desktop regression rate rises, signing or CI access disappears, or planned mobile capacity remains below 1.4 engineering FTE for two consecutive quarters. Never consume the 20% reactive reserve to preserve a published date.

---

## 9. Roadmap Communication Views

| Audience | View | Emphasis | Omit |
|---|---|---|---|
| Executive/sponsor | Four bets, 7.0 engineer-years, capacity separation, annual gates, pilot thresholds | Funding, platform ownership, explicit v2 scope, stop conditions | JNI selectors, UIKit class mappings, and method-level APIs |
| Engineering | Lifecycle RFC, semantic profile, host ABI, package boundaries, conformance, critical path | Thread ownership, restoration, resource lifetimes, CI/device coverage | Unvalidated market-size claims |
| Contributors | One backlog row and capability group at a time | Mock reference, native mapping, tests, docs, platform prerequisites | Five-year delivery promises |
| Adopters | Core versus expansion profile and maturity per backend | Shared-code boundary, adapted behavior, package requirements, support policy | Internal staffing and prototype implementation details |
| Marketing | Native Android Views and UIKit controls after GA only | No webview shell, shared Rust application logic, honest support matrix | Low-confidence dates and prototype screenshots presented as support |

---

## 10. Strategic Recommendations

### Recommendation 1: Ratify Lifecycle Ownership Before Adding Mobile Widgets

- **Observation (T1/T3):** The current backend trait requires blocking event polling, while Android and iOS deliver application and UI events through OS-owned lifecycle callbacks.
- **Implication:** Adding controls before event ownership is solved will encode one platform's host model into portable APIs and create expensive rework.
- **Response:** The mobile architecture owner delivers B-103 and the dual-host B-105 spike before any Android or iOS widget backlog row is implemented.
- **Confidence:** H - assumes desktop source compatibility remains a release requirement.
- **Watch:** Any mobile prototype adds a target-specific type to `Ui`, `WidgetSpec`, or shared example code; if so, stop and revisit the boundary.

### Recommendation 2: Use Android as Reference, Not as Policy

- **Observation (T1/T6):** Android can be developed with the current Windows/Linux environment, but no UIKit implementation exists to challenge Android-specific assumptions.
- **Implication:** Android-first sequencing lowers iteration cost but risks turning Activity, JNI, and View behavior into accidental portability rules.
- **Response:** Productize Android first while requiring an iOS host prototype to approve every shared lifecycle and resource decision through Year 2.
- **Confidence:** M - assumes maintained access to a macOS/Xcode reviewer during the Android phase.
- **Watch:** Shared RFC decisions reviewed only against Android; two consecutive unreviewed decisions pause API stabilization.

### Recommendation 3: Define Mobile Parity by Scenarios, Not Widget Count

- **Observation (T1):** Desktop concepts such as menubars, tooltips, split panes, data grids, and Vulkan surfaces do not have identical phone semantics.
- **Implication:** Requiring every desktop widget before release either produces unnatural mobile UX or prevents a useful mobile profile from shipping.
- **Response:** The API owner versions MOB-C01-C12, labels every behavior portable/adapted/gated, and accepts a platform claim only when all required scenarios pass.
- **Confidence:** H - assumes users value predictable intent more than nominal method equality.
- **Watch:** Documentation lists a widget as supported without a scenario and semantic tier; that blocks release.

### Recommendation 4: Keep Mobile Capacity Separate From Existing Roadmaps

- **Observation (T1):** The PRD records one engineer, while the advanced-controls plan already requires a separately funded four-engineer reference team.
- **Implication:** Treating mobile as spare-time work would delay desktop commitments and leave mobile lifecycle, accessibility, and packages under-maintained.
- **Response:** The maintainer activates B-102 before publishing dates and reports mobile and advanced-controls staffing independently at every quarterly review.
- **Confidence:** H - assumes roadmap credibility is more valuable than announcing every desired platform.
- **Watch:** The same named engineer is allocated above 100% across plans; if detected, defer the lower-confidence program immediately.

---

## Assumption Registry

| # | Assumption | Bets it underpins | Confidence | Evidence | What would invalidate this |
|---|---|---|:---:|---|---|
| 1 | Two dedicated engineering FTE equivalents can be funded for five years | All | L | Current baseline is one engineer already assigned to desktop priorities (T1) | B-102 has no owners by Year 1 Q2 |
| 2 | Existing `WidgetSpec` state can reconstruct native views after host recreation | Substrate, both backends | M | Retained Mock/widget graph exists, but native restoration is untested (T1/T6) | Dual-host prototype loses identity or user state |
| 3 | Android Views remain a viable imperative native layer | Android | M | Established Android platform model (T3); no repository prototype (T6) | Required controls move behind unsupported or unstable integration paths |
| 4 | UIKit remains a viable imperative native layer | iOS | M | Established Apple platform model (T3); no repository prototype (T6) | UIKit hosting cannot meet lifecycle/accessibility gates or platform direction changes materially |
| 5 | Thin native host glue is acceptable to Rust adopters | Both backends | L | Architectural inference only; no adopter research (T6) | Interviews require pure-Rust packaging or reject Xcode/Gradle host projects |
| 6 | A smaller mobile core profile is commercially and technically useful | Both backends | L | No recorded mobile user evidence (T6) | Pilot applications require expansion controls before they can test the library |
| 7 | Mock scenarios predict mobile state and event behavior usefully | Quality | M | Mock is effective for existing desktop flows (T1), but lifecycle simulation is absent | Device failures repeatedly escape equivalent Mock scenarios |
| 8 | Apple hardware, signing, and physical devices remain available to maintainers | iOS, quality | L | No ownership commitment is recorded (T6) | CI/signing/device access is unavailable for two consecutive quarters |
| 9 | Desktop APIs can remain source-compatible while backend implementor traits evolve | Substrate | M | `Ui` already isolates most native work (T1) | RFC requires removing or changing common desktop call sites |

---

## Adversarial Self-Critique

**Weakness 1: Demand is assumed rather than demonstrated.**

Technical feasibility does not prove that Rust native-widget users want mobile more than stronger desktop support. The program is strategically wrong if it diverts maintainers before two credible mobile workflows and funded pilots appear. B-102 and the Year 3 pilot gate must be enforced rather than treated as paperwork.

**Weakness 2: The iOS estimate depends heavily on shared investment.**

Only 1.0 engineer-year is labeled iOS-specific. That is credible only if the lifecycle substrate, conformance suites, resource abstractions, and Android-learned packaging patterns transfer cleanly. If the Year 1 UIKit spike exposes major independent work, section 7 must be rebaselined before iOS dates survive.

**Weakness 3: A capability profile can become an excuse for weak parity.**

Explicit adaptation is necessary, but maintainers might label difficult core behavior optional. The defense is versioned scenarios, pilot-reviewed profile changes, and a rule that unsupported capabilities never count toward portable claims.

**Weakness 4: Native hosts create long-term ecosystem obligations.**

Gradle, Android SDK/NDK, Xcode, signing, privacy manifests, mobile accessibility, and annual SDK changes expand maintenance beyond Rust. The plan fails if native host ownership is treated as scaffolding rather than permanent product surface.

**Weakness 5: Desktop and mobile architecture can drift apart.**

Splitting desktop event sources from mobile hosts may create two application models. The shared `Application` and event-conformance suites must demonstrate that app state and UI behavior remain common, while runner differences stay at process boundaries.

---

## Revision Triggers

| Trigger | What to re-assess | Timeline |
|---|---|---|
| Dual-host disconfirming prototype fails | `Ui` ownership, lifecycle model, host ABI, and entire sequence | Immediately; no widget implementation proceeds |
| Planned mobile capacity remains below 1.4 engineering FTE for two quarters | Dates, platform order, and reduced research-only plan | Next strategy review, no later than 30 days |
| Fewer than two pilot candidates by Year 3 Q2 | Product demand, Android GA, and iOS investment | Before Android GA or UIKit scale-up |
| Android or Apple deprecates a required hosting/control API | Backend provider choice and capability manifest | Within 30 days of stable SDK announcement |
| Desktop tests or public APIs regress because of lifecycle changes | Architecture compatibility and rollout plan | Immediate release blocker |
| Same staff are allocated to mobile and advanced-controls programs | Both capacity plans and portfolio priority | Immediate rebaseline before new claims |
| Missing macOS/Xcode owner, signing, or device access | iOS dates and support tier | At each quarterly gate |
| More than 10% of a reference application's shared Rust module becomes platform-conditional | Portable API, capability boundaries, and product claim | Immediate architecture review |

---

## Sources

| Evidence tier | Source | Use in this strategy |
|---|---|---|
| T1 | [`src/ui.rs`](../../src/ui.rs), repository state on 2026-09-12 | Current backend, blocking event, `Ui`, and runner contracts |
| T1 | [`src/widgets.rs`](../../src/widgets.rs), repository state on 2026-09-12 | Retained widget graph, portable kinds, metadata, and IDs |
| T1 | [`src/events.rs`](../../src/events.rs), repository state on 2026-09-12 | Existing normalized event vocabulary and missing lifecycle events |
| T1 | [`Cargo.toml`](../../Cargo.toml) and [`src/backend/mod.rs`](../../src/backend/mod.rs), repository state on 2026-09-12 | Current platform features, dependencies, and backend coverage |
| T1 | [`prd.md`](../../prd.md), version 1.1 | v1 mobile non-goal, product promise, and current staffing constraint |
| T1 | [`docs/roadmaps/product-improvements-roadmap.md`](../roadmaps/product-improvements-roadmap.md), repository state on 2026-09-12 | Async, accessibility, DPI, threading, macOS, and testing prerequisites |
| T1 | [`docs/roadmaps/advanced-controls-five-year-plan.md`](../roadmaps/advanced-controls-five-year-plan.md), 2026-09-12 | Existing long-range capacity commitments and capability/conformance precedent |
| T3 | Rust Compiler Platform Support, <https://doc.rust-lang.org/rustc/platform-support.html>, accessed 2026-09-12 | Android and Apple target availability; target support is necessary but not evidence of GUI readiness |
| T3 | Android Activity Lifecycle, <https://developer.android.com/guide/components/activities/activity-lifecycle>, accessed 2026-09-12 | OS-owned Activity lifecycle and recreation constraints |
| T3 | Android JNI Tips, <https://developer.android.com/training/articles/perf-jni>, accessed 2026-09-12 | JNI ownership, thread, and reference-lifetime constraints |
| T3 | Apple UIKit App and Environment, <https://developer.apple.com/documentation/uikit/app_and_environment>, accessed 2026-09-12 | UIKit application, scene, and environment lifecycle constraints |
