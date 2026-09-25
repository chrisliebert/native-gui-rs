# Strategy Document: Advanced Controls, 2026-2031

> **Date:** 2026-09-12 | **Time horizon:** 2026 Q4 through 2031 Q3 | **Confidence band:** M | **Next review:** 2026-12-15
>
> **Scope note:** This is a long-range companion to the v1 product roadmap, not a commitment that overrides current v1 priorities. Delivery dates assume the funded capacity in section 7. The current team does not have that capacity. Android and iOS are a separate v2+ program in [Mobile Platform Five-Year Plan](../platforms/mobile-platform-five-year-plan.md); the two plans must not double-count staff or claim shared backend completion.
>
> **Execution note:** Use the [Five-Year Concurrent Execution Plan](five-year-concurrent-execution-plan.md) for shared agent lanes, sprint packaging, file ownership, quarterly concurrency, and cross-program capacity decisions.

---

## Executive Summary

native-gui-rs can deliver useful equivalents of `wxPropertyGrid`, `wxStyledTextCtrl`, and `wxWebView` within five years, but it should not copy their APIs method for method. `wxStyledTextCtrl` exposes the very large raw Scintilla surface, `wxPropertyGrid` is a specialized composite control, and `wxWebView` inherits material differences from each platform browser engine. The portable contract should instead cover audited capability groups, expose backend differences through capability discovery, and reserve native escape hatches for separate extension traits.

The recommended order is PropertyGrid, StyledText, then WebView. PropertyGrid has the strongest internal adopter: the existing WYSIWYG editor already contains a hand-built inspector. It can validate typed models, validation, dynamic editors, focus, and accessibility before those foundations are reused elsewhere. StyledText should embed the proven Scintilla/Lexilla engine behind a Rust-owned, bounded API. WebView should wrap system engines and remain optional; it also requires asynchronous initialization, cancellable policy decisions, profile isolation, and a security model that the current API does not yet provide.

The repository records one Rust engineer plus a part-time reviewer. At the standard 70% planned-capacity allocation, that supplies 3.5 planned engineer-years over five years. This plan requires 14.0, leaving a 10.5 engineer-year gap. The five-year outcome is therefore conditional on reaching four engineering FTE equivalents through hiring, sponsorship, or durable platform maintainers. Without that gate, WebView is deferred and the target narrows to PropertyGrid plus a StyledText core.

**Fund a four-engineer advanced-controls program, build the shared contract and PropertyGrid first, integrate proven engines for StyledText and WebView, and require Mock, GTK, Win32, and Cocoa conformance before claiming portable equivalence.**

---

## Step 0: Framework Selection

| Strategy question type | Primary frameworks (apply in full) | Supporting frameworks (scan only) | Skipped (why) |
|---|---|---|---|
| Multi-year platform roadmap for three advanced control families | Vision-to-Roadmap Cascade, Strategic Bet-Sizing, Option-Value Sequencing, Resource Allocation | Strategic Tension Surfacing, NOT-Doing, Roadmap Communication | Pricing and GTM are skipped because this plan decides product and engineering sequence, not commercialization |

### Context gate

| Check | Result | Consequence |
|---|---|---|
| Problem defined | Pass | Advanced desktop applications need source editing, typed property inspection, and embedded web content without abandoning the shared Rust API. |
| Product baseline known | Pass | The repository has 27 widget kinds, Mock/GTK/Win32 implementations, a developing Cocoa backend, and an example-level WYSIWYG inspector. |
| Market/customer evidence | Partial | There is no adoption or willingness-to-fund evidence for these three controls. Product demand remains T6 and must be tested before major WebView investment. |
| Resource constraints known | Pass | The PRD states one Rust engineer plus a part-time reviewer. The reference delivery team is a requirement, not current capacity. |
| Company strategy alignment | Partial | PropertyGrid and StyledText reinforce native desktop tooling. WebView conflicts with existing shorthand such as "no webview" unless the message becomes "no webview shell; optional embedded web content." |

### Current-state evidence

- The shared model has no StyledText, PropertyGrid, or WebView kind today; it does have `TextArea`, `DataGrid`, `TreeView`, and retained `Canvas` foundations ([widgets.rs](../../src/widgets.rs)).
- The `Backend` trait is a broad mandatory contract. Adding hundreds of advanced-control methods directly would create churn for every backend and downstream implementation ([ui.rs](../../src/ui.rs)).
- The event model handles value, selection, pointer, keyboard, dialog, and drag events, but has no general asynchronous operation result, capability report, or cancellable policy-decision protocol ([events.rs](../../src/events.rs)).
- The WYSIWYG example already has a typed document model, validation rules, command history, and an inspector assembled from primitive widgets. It is the first credible PropertyGrid adopter ([wysiwyg-editor-design.md](../design/wysiwyg-editor-design.md)).
- macOS parity remains a prerequisite. No advanced control is portable until its Cocoa path passes the same conformance suite as Mock, GTK, and Win32 ([product-improvements-roadmap.md](product-improvements-roadmap.md)).
- Mobile lifecycle and packaging are not prerequisites for the desktop advanced-control GA gates. If an advanced control later targets mobile, it must pass the mobile capability profile and host-driven lifecycle gates separately.

### Local hypothesis and disconfirming check

**Hypothesis:** PropertyGrid should precede StyledText and WebView because replacing the WYSIWYG inspector will exercise the shared model, validation, dynamic-editor lifecycle, and accessibility contracts with no external runtime dependency.

**Disconfirming check:** By the end of Year 1 Q2, a Mock plus one-native PropertyGrid prototype must support typed edits, validation rejection, category expansion, keyboard traversal, and WYSIWYG model round-tripping. If it cannot, stop building a dedicated `WidgetKind::PropertyGrid` and ship the inspector as a reusable composition layer while redesigning the backend boundary.

---

## 1. Vision Statement: Three Advanced Controls, One Portable Contract

By 2031-09-30, native-gui-rs will let a Rust desktop application use production-grade property inspection, source editing, and embedded web content through one backend-agnostic API, with every portable capability passing the same behavioral suite on Mock, GTK4, Win32, and Cocoa.

**Falsification test:** The vision is false if, on 2031-09-30, any family lacks a stable portable tier on one of the four backends, requires application code to branch on the operating system for required behavior, or cannot run its core workflow headlessly through Mock.

### What "equivalent" means

Equivalence is behavioral, not a copy of wxWidgets names or ABI:

1. **Portable tier:** Capabilities that have matching semantics and conformance tests on Mock, GTK, Win32, and Cocoa. These are stable API commitments.
2. **Capability-gated tier:** Useful operations that some native engines cannot provide. Applications query support and receive `GuiError::UnsupportedCapability`, never a silent no-op.
3. **Native extension tier:** Raw engine access lives in feature-gated, backend-specific extension traits. It is not accepted as evidence of portable parity.
4. **Scenario parity:** Completion is measured against capability manifests and end-to-end scenarios, not method counts. Deprecated wx APIs, raw pointers, and duplicate convenience calls do not create obligations.

The release gate for each family is 100% of its portable scenarios passing on all four backends, zero undocumented capability differences, and a native plus Mock example pair.

---

## 2. Strategy Pillars: Bound the Surface, Reuse Engines, Prove Parity

| # | Pillar | Strategic intent | Maps to vision how |
|---|---|---|---|
| P1 | Portable semantics before API volume | Define small typed operations, explicit lifecycle, capability discovery, and deterministic events. | Prevents a raw Scintilla or browser API from leaking into the shared contract. |
| P2 | Proven engines behind native hosts | Use Scintilla/Lexilla and system browser engines; compose PropertyGrid from native editors. | Makes five-year delivery feasible without inventing text layout or browser engines. |
| P3 | Mock-first behavioral conformance | Put document/property/navigation state machines and fake providers under headless tests before native wiring. | Preserves the repository's strongest differentiator: deterministic CI without a display. |
| P4 | Security, accessibility, and operability as release gates | Treat web trust boundaries, keyboard/screen-reader behavior, packaging, diagnostics, and performance as required behavior. | Converts demos into controls applications can ship. |

### Shared architecture target

Do not add the complete advanced surface to the existing mandatory `Backend` trait. Introduce feature-gated extension contracts and typed facades:

```rust
pub trait PropertyGridBackend: Backend { /* bounded property operations */ }
pub trait StyledTextBackend: Backend { /* document and editor operations */ }
pub trait WebViewBackend: Backend { /* async browser operations */ }

impl<B: Backend + StyledTextBackend> Ui<B> {
    pub fn styled_text(&mut self, id: WidgetId) -> GuiResult<StyledText<'_, B>>;
}
```

The public shape is decided by RFC, but it must preserve these properties:

- Cargo features are independent: `property-grid`, `styled-text`, and `webview`; an `advanced-controls` feature is only an aggregate.
- Default features remain free of Scintilla and browser dependencies.
- `BackendCapabilities` reports compile-time and runtime support, engine name/version, and optional operations.
- `OperationId` correlates asynchronous initialization, script, print/PDF, and browsing-data results.
- `DecisionToken` supports bounded, default-deny responses for navigation, permission, download, and property-validation requests.
- Batch updates suppress redraw/event storms while keeping the final state observable.
- Each family has a Rust-owned model that Mock can execute without loading a native engine.
- Engine-specific escape hatches are unsafe or explicitly non-portable and live outside the shared prelude.

The concrete contract — features, the single defaulted base-`Backend` hosting hook, extension-trait and facade shapes, capability honesty rules, `OperationId`/`DecisionToken`/batching semantics, and the native extension tier — is specified in `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002a, B-358); the substrate proof is B-359.

---

## 3. Strategic Bets: Invest in Foundations and Two Native Adjacencies Before WebView

### Bet 1: Advanced-Control Substrate and Conformance

- **Pillar:** P1, P3, P4
- **Category:** Core
- **Hypothesis:** If native-gui-rs adds optional backend extension traits, capability discovery, asynchronous operation tokens, cancellable decisions, batching, and shared conformance fixtures, then all three families can grow without destabilizing the base `Backend` contract.
- **Confidence:** H - based on direct repository evidence that the current mandatory trait and event enum own all widget behavior (T1), plus official wxWebView documentation showing asynchronous and backend-dependent behavior (T3).
- **Investment:** 4.5 planned engineer-years over five years, or 32.1% of program engineering capacity.
- **Success criteria:** By Year 1 Q3, the extension-trait pattern works in Mock and two native backends; by Year 2 Q2, operation ordering, cancellation, capability errors, batch updates, and backend conformance macros are documented and tested; every later family uses them without adding more than a creation hook to base `Backend`.
- **Kill criteria:** If two native prototypes cannot share lifecycle and event semantics by Year 1 Q2, freeze new control work and redesign the extension boundary before another backend is added.
- **Key assumption:** Rust extension traits and typed facades can remain ergonomic while preserving the current `Ui<B>` ownership model.

### Bet 2: PropertyGrid as the First Productized Advanced Control

- **Pillar:** P1, P2, P3
- **Category:** Core
- **Hypothesis:** If the WYSIWYG inspector is replaced by a typed PropertyGrid, then native-gui-rs will validate its advanced-control architecture on a real in-repository workflow and remove duplicated editor plumbing.
- **Confidence:** H - the adopter, editable fields, validation rules, undo model, and preview loop already exist in the repository (T1); wxPropertyGrid's typed hierarchy and validation model provide a mature comparison surface (T3).
- **Investment:** 3.2 planned engineer-years over five years, or 22.9% of capacity.
- **Success criteria:** PropertyGrid supports the P1-P10 capability groups below; the WYSIWYG editor uses it with no app-local per-field control creation; a 10,000-property fixture remains responsive against a documented reference machine; keyboard-only and screen-reader workflows pass on all native backends.
- **Kill criteria:** If inline native editors cannot preserve focus, validation veto, and accessible name/value relationships on GTK and Win32 by Year 1 Q3, stop the dedicated widget and release a reusable composite inspector API instead.
- **Key assumption:** A backend-owned composite using native row presentation and native child editors can provide consistent behavior without becoming a custom widget toolkit.

### Bet 3: StyledText Through a Bounded Scintilla Integration

- **Pillar:** P1, P2, P4
- **Category:** Adjacent
- **Hypothesis:** If native-gui-rs embeds Scintilla/Lexilla behind a Rust-owned document API and curated capability groups, then it can support editor-class applications without implementing text layout, IME, lexing, folding, and accessibility from scratch.
- **Confidence:** M - wxStyledTextCtrl demonstrates cross-platform viability and the capability set (T3), but reproducible Rust packaging, Cocoa integration, and accessibility behavior remain unproven in this repository (T6).
- **Investment:** 4.2 planned engineer-years over Years 1-5, or 30.0% of capacity.
- **Success criteria:** All S1-S18 portable groups pass; Rust, JSON, Markdown, and plain-text examples demonstrate lexing and editing; a 5 MiB/200,000-line benchmark meets the Year 2 calibrated latency budget; IME, Unicode, accessibility, and crash-recovery tests pass on all native backends.
- **Kill criteria:** If the selected Scintilla packaging cannot build reproducibly on GTK, Win32, and Cocoa or cannot pass IME and accessibility gates by Year 2 Q2, stop the bundled integration and publish only an external adapter until a viable provider exists.
- **Key assumption:** Scintilla's native ports can be embedded without exposing its raw message API as the portable API.

### Bet 4: Optional, Security-Bounded WebView

- **Pillar:** P1, P2, P4
- **Category:** Transformational
- **Hypothesis:** If native-gui-rs wraps WebView2, WebKitGTK, and WKWebView behind explicit capabilities and secure defaults, then applications can embed documentation, authentication, and rich remote/local content without turning their whole interface into a webview shell.
- **Confidence:** L - system engines and wxWebView prove technical precedent (T3), but customer demand, maintenance ownership, packaging, and fit with current positioning are unvalidated (T6).
- **Investment:** 2.1 planned engineer-years over three active years, or 15.0% of capacity.
- **Success criteria:** All W1-W12 portable groups pass; runtime availability is diagnosable; navigation and script bridges are origin-scoped; permissions/downloads/new windows default to deny; local-content, OAuth, and documentation-browser examples pass security review; no default-feature dependency is added.
- **Kill criteria:** Do not enter full implementation if Year 1 spikes fail child embedding or distribution on any native backend, or if fewer than three credible adopters provide written use cases by Year 4 Q1. Keep the result experimental if no maintainer owns each native engine by Year 5 Q1.
- **Key assumption:** Optional embedded web content expands addressable applications without invalidating the project's native-controls position.

### Portfolio Balance Check

| Category | Bets | Planned engineer-years | % of investment | Target range | Assessment |
|---|:---:|---:|---:|---:|---|
| Core | 2 | 7.7 | 55% | 50-70% | In range; funds the shared substrate and the in-repo PropertyGrid adopter. |
| Adjacent | 1 | 4.2 | 30% | 20-30% | At upper bound; StyledText is the largest product expansion. |
| Transformational | 1 | 2.1 | 15% | 5-15% | At upper bound; WebView stays gated until demand and maintainership exist. |
| **Total** | **4** | **14.0** | **100%** | **100%** | Balanced only if the reference team is funded. |

---

## 4. Sequencing Rationale: PropertyGrid Generates the Information Needed for the Larger Bets

| Sequence | Bet | Rationale type | Counterfactual |
|:---:|---|---|---|
| 1st | Advanced-Control Substrate | Dependency and option value | If a control lands first, its lifecycle and event assumptions become accidental platform policy and force later breaking changes. |
| 2nd | PropertyGrid | Information and internal adoption | If StyledText goes first, the team confronts FFI and packaging before validating typed facades, validation, composite focus, and conformance on a lower-risk control. |
| 3rd | StyledText | Dependency and risk | If WebView goes first, the least-validated and highest-security surface consumes platform capacity before the reusable editor and event foundations mature. |
| 4th | WebView | Information and strategic fit | If WebView is committed before adopter, security, and positioning gates, the project takes on three volatile browser integrations without evidence that the opportunity justifies them. |

**Critical path:** Cocoa backend readiness, followed by the advanced-control extension boundary. A family cannot claim portable GA while Cocoa is absent, and every family depends on the bounded optional-backend pattern.

**Information gates:** The Year 1 PropertyGrid prototype validates the API shape. The Year 1 Scintilla and browser spikes select providers without committing their public APIs. StyledText's asynchronous styling and provider lifecycle validate mechanisms later needed by WebView. Adopter interviews before Year 4 determine whether WebView proceeds.

### Five-year outcome map

| Year | Dates | Primary outcome | Product release gate |
|---|---|---|---|
| Year 1 | 2026-10-01 to 2027-09-30 | Shared substrate plus PropertyGrid alpha; provider spikes for StyledText and WebView | PropertyGrid P1-P5 on Mock, GTK, and Win32; Cocoa path designed; extension RFC accepted |
| Year 2 | 2027-10-01 to 2028-09-30 | PropertyGrid beta plus StyledText alpha | PropertyGrid P1-P8 and StyledText S1-S10 on all available native backends; no base-feature dependency growth |
| Year 3 | 2028-10-01 to 2029-09-30 | PropertyGrid GA plus StyledText beta | PropertyGrid P1-P10 on four backends; WYSIWYG migrated; StyledText S1-S16 and performance gates pass |
| Year 4 | 2029-10-01 to 2030-09-30 | StyledText GA plus WebView alpha | StyledText S1-S18 on four backends; WebView W1-W5 passes with threat model and capability matrix |
| Year 5 | 2030-10-01 to 2031-09-30 | WebView GA and advanced-controls stabilization | WebView W1-W12, all-family accessibility/performance, migration docs, and long-duration tests pass |

### Capability manifests

#### PropertyGrid portable groups

| ID | Capability group | Minimum portable outcome | Target |
|---|---|---|---|
| P1 | Typed property model | Stable property IDs; string, bool, signed/unsigned integer, float, enum, flags, color, date, path, and aggregate values | Y1 |
| P2 | Hierarchy and categories | Nested properties, collapsible categories, expansion state, and category-free mode | Y1 |
| P3 | Native editors | Text, checkbox, choice, numeric, slider, color, date, file/directory, and dialog-backed editors | Y1-Y2 |
| P4 | Mutation and lookup | Append, insert, remove, clear, get/set value, enable, hide, read-only, and ensure-visible | Y1 |
| P5 | Validation and events | Changing with veto, changed, selected, activated, expanded/collapsed, and field-level error state | Y1 |
| P6 | Selection | Single and multiple selection with stable IDs and programmatic focus | Y2 |
| P7 | Columns and splitters | Two or more columns, resizable splitters, label editing, and persisted column state | Y2 |
| P8 | Sort, filter, and batch | Categorized/alphabetic order, filter, freeze/thaw, and event-coalesced bulk updates | Y2 |
| P9 | Extensibility and appearance | Attributes, custom value codecs, custom editor registration, value images/swatches, and theme tokens | Y3 |
| P10 | Production quality | Accessible roles/name/value/error, keyboard traversal, 10,000-row virtualization, state serialization, and diagnostics | Y3 |

#### StyledText portable groups

| ID | Capability group | Minimum portable outcome | Target |
|---|---|---|---|
| S1 | Document editing | Set/get/append/insert/delete/replace ranges, read-only mode, UTF-8 position contract | Y2 |
| S2 | Caret and selection | Position/line/column conversion, selection, selected text, goto, and visibility | Y2 |
| S3 | Undo and save points | Undo/redo, grouped transactions, clean/dirty save point, capability state | Y2 |
| S4 | Search and replace | Forward/backward, case/word/regex flags, target replacement, and match ranges | Y2 |
| S5 | Clipboard and commands | Cut/copy/paste/select-all plus typed editor commands and configurable key bindings | Y2 |
| S6 | EOL, tabs, and indentation | EOL conversion, tab width/use-tabs, indent/unindent, guides, and visible whitespace | Y2 |
| S7 | View control | Wrap, scroll-to, zoom, long-line edge, caret-line highlight, and read-only presentation | Y2 |
| S8 | Style definitions | Named style IDs, font/color/weight/italic/underline, selection/caret colors, and style spans | Y2 |
| S9 | Lexing | Lexer selection, keyword sets, properties, incremental colorization, and style-needed events | Y2 |
| S10 | Core events | Modified ranges, selection/caret change, update UI, save-point state, focus, and errors | Y2 |
| S11 | Margins and markers | Line-number/symbol margins, click events, breakpoint/bookmark markers, and navigation | Y3 |
| S12 | Indicators and annotations | Squiggles/highlights, range values, line annotations, and diagnostic hit-testing | Y3 |
| S13 | Folding | Fold levels, expand/collapse/toggle, ensure-visible, and automatic folding | Y3 |
| S14 | Completion and user lists | Show/cancel/select completion, filtering options, icons where supported, and selection events | Y3 |
| S15 | Call tips and hotspots | Show/cancel/highlight call tips and activate styled hotspots | Y3 |
| S16 | Advanced selection | Multiple carets, rectangular selection, virtual space, and multi-paste | Y3 |
| S17 | Shared documents and large files | Multiple views, ref-counted document handles, background load, and bounded memory behavior | Y4 |
| S18 | Production quality | IME/Unicode, accessibility, print/export capability, crash isolation tests, and performance budgets | Y4 |

#### WebView portable groups

| ID | Capability group | Minimum portable outcome | Target |
|---|---|---|---|
| W1 | Lifecycle and capabilities | Async created/failed event, runtime availability, provider/version report, profile configuration | Y4 |
| W2 | Navigation and content | Load URL, set HTML with base URL, reload, stop, current URL/title, busy state | Y4 |
| W3 | Policy and errors | Cancellable navigation, loaded/error, new-window, close, fullscreen, permission, and download requests | Y4-Y5 |
| W4 | History | Back/forward state and commands; list/clear/disable are capability-gated where engines differ | Y4 |
| W5 | Page interaction | Find, zoom factor, selection/text/source queries where supported, clipboard, and context menu | Y4 |
| W6 | Async script execution | Request IDs, structured JSON result/error, cancellation, time/size limits, no synchronous portable API | Y5 |
| W7 | Host messaging and user scripts | Named handlers, origin allowlists, bounded payloads, injection timing, removal, and audit events | Y5 |
| W8 | Local content | Custom schemes or virtual-host mapping, MIME metadata, traversal-safe routing, and streaming response | Y5 |
| W9 | Security and profiles | Ephemeral/persistent profiles, data directory, user agent, proxy capability, cookie/cache controls, and default-deny permissions | Y5 |
| W10 | Developer and browser controls | DevTools capability, browser accelerators, editable mode, undo/redo, and diagnostics | Y5 |
| W11 | Print and PDF | Print UI plus async PDF export where supported, both capability-reported | Y5 |
| W12 | Production quality | Accessibility, process/runtime failure reporting, browsing-data clear result, offline fixtures, and long-duration stability | Y5 |

#### Native productivity controls (NPC, filed 2026-09-12; designed 2026-09-14)

Three portable controls added beyond the original portfolio — `ColorDialog`, `FontDialog`, and `Toolbar` — tracked by B-091 and detailed in `docs/roadmaps/widget-expansion-roadmap.md` sections 12–14.

| Control | Groups | Bettable scope | Sequence |
|---|---|---|---|
| ColorDialog | C1–C3 | App-owned RGBA data, 16-entry custom palette, alpha/full-mode capability report, preview/accept/cancel | With the PropertyGrid P3 editor wave (it is the P3 color-editor consumer) |
| FontDialog | F1–F3 | `FontDescriptor` shared with Canvas text (B-126), effects/size-range/fixed-pitch capability report, help event | Same wave as ColorDialog; both are the “dialog-backed editors” PropertyGrid P3 already requires |
| Toolbar | T1–T4 | Stable `ToolId` model, radio groups, dropdown/hover/context events, DPI icons | Before the StyledText adoption wave so the editor demos absorb it; replaces ad-hoc `Container` toolbars |

**Capacity rebaseline.** NPC adds composed portable widgets (native controls behind the existing `WidgetKind` pattern; no engine hosting and no new substrate), so it does not raise the substrate's 14.0-planned-engineer-year requirement tracked by the B-068 capacity gate — it draws on the same P3-editor pool already allocated to PropertyGrid. Under the reduced plan (3.5 of 14.0 EY available), NPC is sequenced after the PropertyGrid P1–P5 foundations and before WebView; if capacity does not activate, Toolbar is the only NPC element that pays for itself early through adoption savings, and ColorDialog/FontDialog stay with the PropertyGrid program rather than starting independently.

---

## 5. Strategic Tensions: Native Identity and Browser Capability Must Coexist Explicitly

| Tension | Bet A | Bet B | Type | Resolution | What we lose |
|---|---|---|---|---|---|
| "No webview" positioning vs embedded web content | Native platform identity | WebView | Strategic | Keep application UI native by default; make WebView opt-in and change public shorthand to "no webview shell" only when the control ships. | The simpler absolute claim disappears, and messaging needs more nuance. |
| Small shared API vs wx feature breadth | Substrate | StyledText/WebView | Platform | Stabilize portable capability groups; move raw engine access to backend extensions. | Some wx migrations require adaptation instead of mechanical renaming. |
| Current staffing vs three desktop platform engines | All | Current v1 commitments | Resource | Require four engineering FTE equivalents and preserve 30% non-roadmap capacity. If funding fails, defer WebView first. Mobile staffing is additive and tracked by the separate mobile plan. | A one-person team cannot credibly promise the five-year full set. |
| Fast PropertyGrid adoption vs reusable internals | PropertyGrid | Substrate | Timing | Time-box the first reusable extension pattern to two quarters, then dogfood it in WYSIWYG. | The WYSIWYG inspector remains duplicated for up to one year. |
| Dependency leverage vs supply-chain ownership | StyledText/WebView | Small core | Platform | Pin providers, keep adapters internal, maintain SBOM/licence notices, and require an exit spike before GA. | More build engineering and slower upgrades than a direct dependency call-through. |
| Strict parity vs native engine differences | WebView | Portable promise | Strategic | Use capability discovery and define a smaller required tier. Never emulate a security-sensitive browser feature in application code. | Some backend-specific wxWebView operations remain optional. |

**Strategic debt created:** PropertyGrid alpha may use a simpler native row host before full virtualization, and early StyledText builds may support only one view per document. Both debts must be repaid before their GA gates. WebView capability differences are not debt if they are explicit; undocumented no-ops are release blockers.

---

## 6. What We Are NOT Doing

| # | Item | Category | Why not | What we lose | Reconsider if |
|---|---|---|---|---|---|
| 1 | A one-to-one clone of every wxStyledTextCtrl method and constant | Declined | wxStyledTextCtrl intentionally mirrors raw Scintilla, including deprecated, pointer, and duplicate convenience APIs. That is incompatible with a small Rust-safe portable surface. | Mechanical source migration from wxWidgets and access to obscure engine knobs. | Three or more funded adopters require the same omitted capability; add it to a typed extension after review. |
| 2 | Public raw `SendMsg`, native document pointers, or unrestricted engine pointers in the portable API | Declined | They bypass lifetime, thread, and backend guarantees. | Expert users cannot reach every engine feature through core. | A separate explicitly unsafe backend extension crate can define a supportable contract. |
| 3 | Hand-written text layout, lexer engine, or browser engine | Declined | Five years is insufficient and these are mature specialist systems. | Complete control over rendering and upstream schedules. | A provider becomes unmaintained and no replacement meets security/accessibility gates. |
| 4 | IE or bundled CEF as a required WebView backend | Declined | IE is obsolete; CEF adds a large runtime and separate patch burden. System engines cover the intended portable tier. | Legacy Windows support and byte-identical Chromium behavior across platforms. | A funded adopter owns packaging, security updates, and CI for a separate optional provider. |
| 5 | WebView in default features or as the framework's rendering shell | Declined | It would impose heavy platform dependencies and contradict native-widget composition. | Zero-config HTML UI and a simpler cross-platform rendering story. | The project's product strategy explicitly changes away from native controls. |
| 6 | Dynamic lexer-library loading in the portable StyledText API | Deferred | Loading arbitrary native plugins expands code-execution and ABI risk. Bundled Lexilla plus container lexing covers the initial outcome. | Third-party proprietary lexer plugins. | Sandboxing, signing, ABI policy, and a named maintainer are funded. |
| 7 | Claiming any advanced family GA before Cocoa parity | Deferred | The product promise is cross-platform, and macOS is already an explicit roadmap requirement. | Earlier Windows/Linux marketing and adoption. | Product scope is formally narrowed to two platforms. |

**Stakeholder communication:** Describe the program as outcome parity with explicit capability tables. Tell wxWidgets migrators where adaptation is required, tell native-control users that WebView is optional content embedding rather than an app shell, and never publish a date from the low-confidence WebView bet before its Year 4 entry gate passes.

---

## 7. Resource Plan: The Current Team Covers Only One Quarter of Required Engineering Capacity

### Capacity model

The PRD records one Rust engineer plus a part-time reviewer. The table below is the **required reference team**, not approved staffing. Reviewer allocation is a planning placeholder to confirm at the first gate.

| Team/Function | Total FTE | Planned (70%) | Reactive (20%) | Exploration (10%) | Override? |
|---|---:|---:|---:|---:|---|
| Engineering | 4.0 | 2.80 | 0.80 | 0.40 | No; native integrations and upstream churn require the full reserve. |
| Product/design | 0.5 | 0.35 | 0.10 | 0.05 | May be supplied by a maintainer rotating across the program. |
| Security/release review | 0.2 | 0.14 | 0.04 | 0.02 | `[UNVERIFIED]`; rises to 0.4 during WebView security gates. |

**Capacity arithmetic:** Four engineering FTE over five years at 70% planned capacity provide $4 \times 5 \times 0.70 = 14.0$ planned engineer-years. The current one-engineer baseline provides $1 \times 5 \times 0.70 = 3.5$, leaving a 10.5 engineer-year gap, or 75% of the plan.

### Per-bet allocation

| Bet | Planned eng-years | Product/design | Security/review | Active duration | Dependencies |
|---|---:|---:|---:|---|---|
| Advanced-control substrate | 4.5 | 0.10-0.20 FTE | Part-time throughout | 5 years | Existing `Ui`, Mock, event loop, macOS parity, test matrix |
| PropertyGrid | 3.2 | 0.25 FTE in Years 1-3 | Accessibility reviews | 4 years including stabilization | WYSIWYG core, native editor composition, virtualization |
| StyledText | 4.2 | 0.10 FTE | FFI, licence, accessibility reviews | 4 years | Scintilla/Lexilla provider, build tooling, IME tests |
| WebView | 2.1 | 0.15 FTE in Years 4-5 | 0.4 FTE at security gates | 3 active years including spike | WebView2, WebKitGTK, WKWebView, async/policy substrate |
| **Total** | **14.0** | **Within 0.35 planned FTE** | **Within baseline except gated surge** | **5 years** | **Conditional on staffing** |

### Annual engineering allocation

| Year | Substrate | PropertyGrid | StyledText | WebView | Total planned FTE |
|---|---:|---:|---:|---:|---:|
| Year 1 | 1.5 | 1.0 | 0.2 | 0.1 | 2.8 |
| Year 2 | 0.8 | 1.0 | 1.0 | 0.0 | 2.8 |
| Year 3 | 0.7 | 0.7 | 1.4 | 0.0 | 2.8 |
| Year 4 | 0.7 | 0.3 | 1.0 | 0.8 | 2.8 |
| Year 5 | 0.8 | 0.2 | 0.6 | 1.2 | 2.8 |
| **Total engineer-years** | **4.5** | **3.2** | **4.2** | **2.1** | **14.0** |

### Ownership model

The four engineering FTE equivalents need stable ownership, whether employees, sponsored maintainers, or contracted contributors:

1. Shared API, Rust models, Mock, and conformance owner.
2. Win32, Scintilla packaging, and WebView2 owner.
3. GTK4, Scintilla GTK, and WebKitGTK owner.
4. Cocoa, accessibility, release engineering, and cross-backend quality owner.

**Hiring implications:** Secure three additional engineering FTE equivalents before committing the five-year dates. Senior native-platform hiring or sponsorship needs a planning allowance of 3-7 months. If the Year 1 Q2 capacity gate fails, continue only substrate research and PropertyGrid at current capacity, move StyledText after PropertyGrid, and remove WebView from the committed horizon.

**Capacity check:** Planned allocation is exactly 70%; reactive plus exploration remain 30%. No year exceeds 2.8 planned engineering FTE. The plan is not executable with current staffing.

---

## 8. Quarterly Gates: Every Year Ends With a Release or a Scope Decision

Quarters below are program-relative: Year 1 Q1 is October-December 2026 and Year 5 Q4 is July-September 2031.

| Quarter | Primary focus | Gate criteria (pass/fail) | Adaptation trigger | Kill or defer criterion |
|---|---|---|---|---|
| Y1 Q1 | Scope and provider spikes | Capability manifests approved; extension RFC drafted; minimal PropertyGrid, Scintilla, and browser child-host prototypes run on at least Mock plus one native backend; legal/SBOM review opened | Provider API requires base `Backend` expansion or OS branches in examples | No provider path can preserve child embedding and event ownership |
| Y1 Q2 | Shared substrate and staffing | Capability query, operation IDs, decision tokens, batching, and conformance harness work in Mock plus two native backends; four-FTE funding/ownership plan approved | Async decision response cannot fit the event loop | Capacity remains at one engineer: switch to reduced plan and remove WebView dates |
| Y1 Q3 | PropertyGrid core | P1-P5 pass on Mock, GTK, and Win32; WYSIWYG round-trip prototype passes; keyboard focus and validation veto demonstrated | Composite editors cause focus loss or event recursion | Dedicated widget fails the disconfirming check: pivot to reusable composition API |
| Y1 Q4 | PropertyGrid alpha | Native and Mock examples, docs, 1,000-row benchmark, JSON model fixtures, and Cocoa implementation plan ship | 95th-percentile edit commit misses calibrated budget or selection identity drifts | Alpha cannot preserve values and stable IDs under sort/filter |
| Y2 Q1 | PropertyGrid breadth and StyledText packaging | P6-P8 in Mock/GTK/Win32; reproducible pinned Scintilla/Lexilla builds on Windows and Linux CI | Upstream build cannot be isolated behind an optional feature | No reproducible provider package on two platforms |
| Y2 Q2 | StyledText editing core | S1-S5 pass on Mock, GTK, and Win32; UTF-8 position rules, undo grouping, save points, clipboard, IME smoke tests documented | Native text and Mock document semantics diverge | IME/accessibility failure has no upstream or adapter remedy |
| Y2 Q3 | StyledText presentation | S6-S10 pass; Rust/Markdown/plain-text lexing demos; performance baseline and budget recorded | Full-document restyling blocks input or memory exceeds calibrated ceiling | Incremental styling cannot maintain responsive input |
| Y2 Q4 | Two-family beta/alpha | PropertyGrid beta P1-P8; StyledText alpha S1-S10; Cocoa paths compile and at least one runs natively | Cocoa parity slips more than two quarters | Freeze new capability groups until Cocoa catches up |
| Y3 Q1 | PropertyGrid extensibility | P9 custom codecs/editors/attributes and theme tokens pass; no app-local inspector controls remain in WYSIWYG | Custom editors require unsafe lifetime escapes | Move custom editors to a capability-gated extension and preserve built-ins |
| Y3 Q2 | Editor diagnostics | S11-S13 margins, markers, indicators, annotations, and folding pass | Lexer and fold state become backend-dependent | Narrow portable lexer/folding set to the intersection and document extensions |
| Y3 Q3 | Editor assistance | S14-S16 completion, call tips, hotspots, multi-caret, rectangular selection, and keymaps pass | Multi-selection breaks undo or IME correctness | Defer S16 from portable tier rather than compromise document integrity |
| Y3 Q4 | PropertyGrid GA, StyledText beta | P1-P10 pass on four backends, WYSIWYG migration complete, two external PropertyGrid pilots; StyledText S1-S16 passes and two editor pilots start | External pilots reveal incompatible value/schema needs | No adopter uses PropertyGrid after WYSIWYG migration: maintenance-only status |
| Y4 Q1 | StyledText hardening and WebView entry | StyledText large-file, Unicode, IME, accessibility, and recovery suites pass; three written WebView adopter use cases; provider/brand/security decision approved | Browser provider lacks one platform or maintainers | Fewer than three WebView adopters or no platform owner: defer WebView |
| Y4 Q2 | StyledText GA and WebView lifecycle | S1-S18 pass on four backends; WebView W1-W2 initializes and loads offline fixtures on Win32, GTK, and Cocoa | Engine initialization ordering cannot be normalized | Any platform requires OS branching in portable example code |
| Y4 Q3 | Web navigation semantics | W3-W5 navigation policy, errors, history, find, zoom, and selection pass against deterministic local server fixtures | A provider cannot delay policy decisions safely | No default-deny navigation/new-window policy can be enforced |
| Y4 Q4 | WebView alpha | Local documentation-browser and OAuth redirect examples pass; threat model reviewed; runtime diagnostics identify missing engines | Remote-content crashes or deadlocks are not isolated/reported | Security review finds an unmitigated critical boundary flaw |
| Y5 Q1 | Script bridge and local content | W6-W8 async scripts, origin-scoped messaging, user scripts, and traversal-safe local content pass fuzz and abuse tests | Payload or callback reentrancy destabilizes UI state | No safe origin/payload enforcement on all providers |
| Y5 Q2 | Browser operations | W9-W11 profiles, data clearing, context/devtools, print, and PDF capability results pass; unsupported operations are explicit | Provider support changes upstream | Required operation becomes unavailable on a platform: move it to gated tier |
| Y5 Q3 | Cross-family stabilization | Four-backend accessibility, screenshot, performance, API semver, packaging, upstream-update, and 24-hour soak suites pass | Flaky native tests or unresolved accessibility severity-1 defects | More than one backend misses a required scenario: no GA claim |
| Y5 Q4 | Advanced-controls GA | All portable manifests are green; migration guide, examples, support matrix, SBOM, security guide, and maintainer rotation publish | Final adopter feedback exposes a contract-breaking gap | Ship stable families independently; do not bundle a failing family into the claim |

**Replanning protocol:** Maintain monthly confidence updates and a quarterly continue/pivot/defer decision. A security advisory, provider end-of-life notice, macOS slip over two quarters, loss of a platform owner, or capacity below three engineering FTE for two consecutive quarters triggers an immediate strategy review. Never fill a slipped quarter by consuming the 20% reactive reserve.

---

## 9. Roadmap Communication Views

| Audience | View | Emphasis | Omit |
|---|---|---|---|
| Executive/sponsor | Four bets, 14 engineer-years, annual gates, explicit capacity gap | Funding, platform ownership, WebView entry criteria, GA outcomes | Method-level APIs and backend implementation details |
| Engineering | Capability manifests, extension architecture, provider decisions, conformance and critical path | Ownership, FFI lifecycle, event ordering, CI, accessibility, security | Unvalidated market claims |
| Contributors | One capability group at a time with Mock/native/examples/docs gate | Bounded issues, test fixtures, supported provider versions | Five-year date promises |
| Adopters | Portable vs capability-gated matrix and release maturity | Stable scenarios, migration guidance, runtime requirements | Internal staffing and experimental provider comparisons |
| Marketing | PropertyGrid and StyledText outcomes first; WebView only after entry gate | "Native application UI with optional web content" | Low-confidence dates and unsupported parity claims |

---

## 10. Strategic Recommendations

### Recommendation 1: Ratify Capability Manifests Before Public API

- **Observation (T1/T3):** The base backend is already broad, while the wx controls expose hundreds of operations and platform differences.
- **Implication:** Copying APIs directly would make every backend change together and turn unsupported behavior into ambiguity.
- **Response:** The core maintainer authors three versioned manifests and the extension-trait RFC in Year 1 Q1; each public method must map to a portable or capability-gated scenario.
- **Confidence:** H - assumes the project keeps its small backend-agnostic API principle.
- **Watch:** Base `Backend` gains more than one advanced-family method; if it does, stop API review and enforce the extension boundary.

### Recommendation 2: Use PropertyGrid to Prove the Architecture

- **Observation (T1):** WYSIWYG already owns typed fields, validation, undo, and an inspector made from primitive controls.
- **Implication:** PropertyGrid has immediate dogfood feedback and lower dependency risk than the other families.
- **Response:** The PropertyGrid owner replaces the WYSIWYG inspector by Year 3 Q1 and uses every mismatch to tighten the shared contract.
- **Confidence:** H - assumes WYSIWYG remains a maintained flagship example.
- **Watch:** Count app-local inspector controls and conversion branches; if they do not trend to zero by Year 2 Q4, the abstraction is not carrying its weight.

### Recommendation 3: Integrate Scintilla, Do Not Reimplement an Editor Engine

- **Observation (T3):** wxStyledTextCtrl is itself a Scintilla integration, and its differentiating behaviors include lexing, markers, indicators, folding, completion, call tips, and multi-selection.
- **Implication:** A from-scratch renderer would consume the horizon before achieving mature IME, accessibility, and large-file behavior.
- **Response:** The StyledText owner selects a pinned Scintilla/Lexilla provider after cross-platform build spikes, then exposes a Rust-owned command/query layer rather than raw messages.
- **Confidence:** M - assumes upstream embedding and licensing remain viable on all platforms.
- **Watch:** Upstream security/maintenance cadence and platform build failures; two missed upgrade windows trigger an alternative-provider spike.

### Recommendation 4: Make WebView Earn Its Place

- **Observation (T1/T3/T6):** Browser engines are system-provided and asynchronous, but current project positioning rejects webview shells and no repository evidence proves adopter demand for embedded web content.
- **Implication:** WebView is both a valuable escape hatch and a maintenance/security liability.
- **Response:** The product owner gathers written use cases, the security reviewer approves the threat model, and platform owners prove child embedding before Year 4 implementation starts.
- **Confidence:** L - assumes adopter value outweighs positioning and maintenance costs.
- **Watch:** Number of credible adopters, platform owners, and unmitigated security findings; any entry threshold miss defers the bet.

---

## Assumption Registry

| # | Assumption | Bets it underpins | Confidence | Evidence | What would invalidate this |
|---|---|---|:---:|---|---|
| 1 | Four engineering FTE equivalents can be funded and retained | All | L | Current PRD states one engineer plus part-time review (T1); no funding commitment is recorded | Capacity gate fails in Year 1 Q2 |
| 2 | Cocoa parity is available before family GA | All | M | Cocoa is planned but in development (T1) | macOS slips more than two quarters or lacks an owner |
| 3 | Scintilla/Lexilla can be reproducibly embedded on all three native platforms | StyledText | M | wxStyledTextCtrl and Scintilla ports demonstrate precedent (T3) | Build, IME, accessibility, or packaging spike fails |
| 4 | System browser engines expose a useful shared core | WebView | M | wxWebView documents WebView2/WebKit backends and their differences (T3) | W1-W5 cannot share semantics without OS branches |
| 5 | At least three credible adopters need embedded web content | WebView | L | No direct repository/customer evidence (T6) | Year 4 interviews produce fewer than three written use cases |
| 6 | A composite PropertyGrid can remain native and accessible | PropertyGrid | M | Existing primitive editors and mature wx precedent (T1/T3) | Native prototype fails focus, validation, or accessibility gates |
| 7 | Capability discovery is acceptable to adopters | StyledText, WebView | M | wxWebView itself exposes backend availability/support checks (T3) | Pilot users demand silent emulation or strict feature identity |
| 8 | Optional WebView can coexist with native-first positioning | WebView | M | Distinction between shell rendering and embedded content is strategically coherent (T6) | Community/adopter feedback shows material trust or positioning damage |

---

## Adversarial Self-Critique

**Weakness 1: The plan is capacity-conditional, not currently funded.**

The repository's current team supplies only 25% of required planned engineering capacity. If additional ownership does not appear, the dates are false precision. The reduced plan must be activated rather than spreading one maintainer across twelve native integrations.

**Weakness 2: Demand is inferred from feature precedent, not users.**

Official wx documentation proves that the capabilities exist, not that native-gui-rs adopters prioritize them. PropertyGrid has one internal use case; StyledText and WebView need interviews, issue demand, and funded pilots. The strategy is catastrophically wrong if maintainers spend years on controls that do not improve adoption or sponsorship.

**Weakness 3: Five-year provider forecasts decay quickly.**

WebView2, WebKitGTK, WKWebView, Rust bindings, and Scintilla packaging can change materially before their implementation years. This plan deliberately commits to capability outcomes and decision gates rather than a specific wrapper crate, but upstream churn can still consume the reserve.

**Weakness 4: "Equivalent" remains contestable at the edges.**

Power users can reasonably define equivalence as raw Scintilla or every wx property/editor class. The manifest approach is defensible only if omissions are public, capability-gated, and informed by pilots. A green method-count metric would be easier to market but less honest.

---

## Revision Triggers

| Trigger | What to re-assess | Timeline |
|---|---|---|
| Engineering capacity remains below three FTE for two quarters | Five-year dates, WebView inclusion, and backend sequence | Immediate; activate reduced plan |
| Cocoa backend slips more than two quarters | GA definitions and whether Windows/Linux previews may ship independently | Next monthly review |
| Scintilla or selected binding becomes unmaintained or changes licence/ABI materially | StyledText provider, vendoring, and release schedule | Within 14 days |
| Browser provider reaches end of life or receives a critical advisory | WebView provider, runtime floor, security guidance, and release block | Within 48 hours for triage |
| Three funded adopters request the same omitted capability | Portable/capability-gated manifest and allocation | Next quarterly gate |
| WebView positioning causes measurable contributor or adopter confusion | Naming, feature defaults, messaging, or the bet itself | Next strategy review |
| Performance or accessibility budget misses on two native backends | Capability scope, provider choice, and GA date | Before the next capability group starts |

---

## Sources

### Repository evidence

- [PRD](../../prd.md), especially team composition and macOS-first sequencing - T1 internal source, reviewed 2026-09-12.
- [Widget model](../../src/widgets.rs), [backend contract](../../src/ui.rs), and [event model](../../src/events.rs) - T1 current implementation, reviewed 2026-09-12.
- [WYSIWYG editor design](../design/wysiwyg-editor-design.md) - T1 internal design and adopter evidence, reviewed 2026-09-12.
- [Product improvements roadmap](product-improvements-roadmap.md), [widget expansion roadmap](widget-expansion-roadmap.md), and [backlog](../backlog.md) - T1 planning/implementation history, reviewed 2026-09-12.
- [Brand guidelines](../business/brand-guidelines.md) - T1 current positioning, reviewed 2026-09-12.

### External technical references

- [wxStyledTextCtrl class reference](https://docs.wxwidgets.org/latest/classwx_styled_text_ctrl.html) - T3 primary technical documentation, consulted 2026-09-12.
- [wxPropertyGrid class reference](https://docs.wxwidgets.org/latest/classwx_property_grid.html) and [property-grid overview](https://docs.wxwidgets.org/latest/overview_propgrid.html) - T3 primary technical documentation, consulted 2026-09-12.
- [wxWebView class reference](https://docs.wxwidgets.org/latest/classwx_web_view.html) - T3 primary technical documentation, including asynchronous behavior and backend limitations, consulted 2026-09-12.
- [Scintilla documentation](https://www.scintilla.org/ScintillaDoc.html) and [Lexilla documentation](https://www.scintilla.org/Lexilla.html) - T3 upstream engine documentation; provider details must be revalidated at the Year 1 spike.
- [Microsoft WebView2 documentation](https://learn.microsoft.com/microsoft-edge/webview2/), [WebKitGTK documentation](https://webkitgtk.org/reference/webkit2gtk/stable/), and [Apple WKWebView documentation](https://developer.apple.com/documentation/webkit/wkwebview) - T3 platform-engine documentation; APIs and supported OS floors must be revalidated at each annual gate.

---

## Reduced Plan if Capacity Is Not Funded

This is the automatic fallback, not an aspirational second roadmap:

**Activated 2026-09-15 (ADV-001).** The repository records one Rust engineer
and part-time review capacity (3.5 planned engineer-years), not the four stable
engineering FTE equivalents (14.0 planned engineer-years) required for the full
program. No funded owners for the shared/Mock, Win32, GTK4, and Cocoa/release
lanes are recorded. The reduced plan is therefore active: PropertyGrid remains
the only committed delivery family, StyledText is sequenced after its beta, and
WebView has no committed implementation date. The 70% planned, 20% reactive,
and 10% exploration allocation remains protected; future staffing evidence can
reopen the full-program schedule at a quarterly review.

1. Keep the advanced-control extension RFC and conformance harness.
2. Deliver PropertyGrid through WYSIWYG dogfooding with Mock plus one native backend, then finish parity serially.
3. Deliver StyledText S1-S10 only after PropertyGrid reaches beta; keep advanced groups capability-gated.
4. Publish WebView spike findings but do not add `WidgetKind::WebView` or a support promise.
5. Recompute dates quarterly from measured throughput. Do not preserve 2031 scope by reducing testing, accessibility, security, or backend parity.
