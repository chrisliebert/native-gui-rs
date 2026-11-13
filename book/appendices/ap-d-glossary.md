# Appendix D — Glossary

Terms used across the book, the repository, and the backlog. Where a term has a
canonical definition in code or docs, the source is named. HTML anchors below match
links from Chapter 1 and the index.

**[App core](#app-core)** — The backend-agnostic module holding an application's state and rules
(`apps/native-gui-examples/examples/common/<app>_core.rs`), with no `native-gui` dependency. See the core +
shell + twin pattern (Chapter 6).

<a id="app-core"></a>

**[App shell](#app-shell)** — The thin native entry point (`gui_<app>.rs`) that builds widgets and
translates events; contains no business rules.

<a id="app-shell"></a>

<a id="backend--lane"></a>
**[Backend / lane](#backend--lane)** — An implementation of the `Backend` trait for a platform
(Win32, GTK4, Cocoa, Mock, Web, TUI). "Lane" is the project's word for the same concept in
process contexts ("the GTK lane"). First used in Chapter 1.

**[Backend trait](#backend-trait)** — The `Backend` trait in `crates/native-gui-core/src/ui.rs`: the
complete list of platform promises. See also **Contract**, **Seam** (Chapter 17).

<a id="backend-trait"></a>

**[Bindings](#bindings)** — `crates/native-gui-core/src/bindings.rs`: change-only widget writers (`text`, `checked`,
`value`, `enabled`, `rows`) with write/skip counters. One-way (model → widget) by
design (Chapters 7–8).

<a id="bindings"></a>

<a id="capability"></a>
**[Capability](#capability)** — A feature that may exist on some lanes and not others, named in
typed refusals (`GuiError::UnsupportedCapability("<name>")`) and reported by
capability queries (`ThemeCapabilities`, `ArtCapabilities`,
`AdvancedHostCapabilities`) (Chapters 1, 12, 17, 22).

**[Cocoa](#cocoa)** — The macOS AppKit lane (`crates/native-gui-cocoa`), enabled with
`cocoa-backend` (Chapter 21).

<a id="cocoa"></a>

**[Compile-verified](#compile-verified)** — Evidence tier `L0`: cross-compiled against real platform
bindings; proves no runtime behavior by itself (Chapters 21, 24).

<a id="compile-verified"></a>

**[Contract](#contract)** — The `Backend` trait and its documented method-by-method guarantees;
the book's namesake (Chapter 17).

<a id="contract"></a>

**[Core + shell + twin](#core--shell--twin)** — Application split into a backend-agnostic core, a thin
native shell, and a headless twin for CI (Chapter 6).

<a id="core--shell--twin"></a>

**[Deferred action](#deferred-action)** — The translate-then-act pattern: event handlers record intents;
side effects apply after the dispatch pass (Chapters 6, 9).

<a id="deferred-action"></a>

**[Doc-first](#doc-first)** — The rule that designs land in `docs/roadmaps/widget-expansion-roadmap.md`
before code (`AGENTS.md`).

<a id="doc-first"></a>

**[DPI / scale factor](#dpi--scale-factor)** — Logical-to-physical pixel ratio (PerMonitorV2, Retina,
Wayland/X11). Layout roots recompute on live scale transitions (Chapter 8).

<a id="dpi--scale-factor"></a>

**[Evidence ladder / test level](#evidence-ladder--test-level)** — `L0`–`L4`, from compile-check to
captured screenshot (Appendix C, Chapters 22, 24).

<a id="evidence-ladder--test-level"></a>

**[First cut](#first-cut)** — A deliberately reduced first implementation with its limits stated
(and tracked), e.g. tree views as indented selectable rows (Chapters 13, 29).

<a id="first-cut"></a>

**[GTK4](#gtk4)** — The Linux native lane (`crates/native-gui-gtk`) via `gtk4-rs` (Chapter 20).

<a id="gtk4"></a>

<a id="hwnd"></a>
**[HWND](#hwnd)** — Win32 window or control handle. The Win32 lane builds real `HWND`s for
each `WidgetKind` (Chapters 1, 19).

**[Improvement loop](#improvement-loop)** — Treat example/doc edits as API audits: fix the library or
file a backlog row (`AGENTS.md`, Chapter 34).

<a id="improvement-loop"></a>

**[Lane](#backend--lane)** — see Backend / lane.

**[Layout root](#layout-root)** — The window registered with `Ui::set_layout_root` whose layout the
runner recomputes automatically on resize (Chapter 8).

<a id="layout-root"></a>

**[Manifest](#manifest)** — `docs/screenshots/widgets/manifest.json` (and related manifests): per-example
capture status consumed by galleries and verification (Chapter 25).

<a id="manifest"></a>

**[MATRIX cell](#matrix-cell)** — A named test lane/activity in
`docs/quality/testing-matrix.md` (`MATRIX-001`…`MATRIX-007`) (Chapter 24).

<a id="matrix-cell"></a>

<a id="mock"></a>
**[Mock](#mock)** — `MockBackend`: the headless backend (on by default through the facade's
`full` feature) and the **semantic oracle** — when lanes disagree, Mock's tests define the contract (Chapters 1, 18).

<a id="nsview"></a>
**[NSView](#nsview)** — AppKit view object. The Cocoa lane maps widgets to real `NSView` /
control subclasses (Chapters 1, 21).

**[Operation ID](#operation-id)** — `OperationId` in the advanced-controls layer: correlates
asynchronous completions to requests (Chapter 28); the same idea as dialog tokens
and task ids.

<a id="operation-id"></a>

**[Parity](#parity)** — Consistent behavior across Mock, Win32, GTK4, and Cocoa, demonstrated by
tests and examples across all native desktop lanes (Chapter 22).

<a id="parity"></a>

**[Platform note](#platform-note)** — A book callout for behavior that differs between
backends, with the reason.

<a id="platform-note"></a>

**[Seam](#seam)** — The single platform boundary: the `Backend` trait. "The only platform
seam" (Chapter 4).

<a id="seam"></a>

**[Signal<T>](#signalt)** — Change-gated observable value on the UI thread
(`crates/native-gui-core/src/state.rs`) (Chapter 8).

<a id="signalt"></a>

**[Spec (WidgetSpec)](#spec-widgetspec)** — The shared data description of a widget instance; the unit
of exchange across the seam (Chapter 5).

<a id="spec-widgetspec"></a>

**[Task / TaskId / TaskEvent / UiProxy](#task--taskid--taskevent--uiproxy)** — The background-work model: workers post
`TaskCommand`s through a bounded `UiProxy`; lifecycle notifications arrive as
`UiEvent::Task`; ids are per-proxy and stable (Chapter 15).

<a id="task--taskid--taskevent--uiproxy"></a>

**[Theme / ThemeMode](#theme--thememode)** — Resolved token set (colors, spacing, typography) and
light/dark/system follow mode (Chapter 12).

<a id="theme--thememode"></a>

**[Twin](#twin)** — The headless walkthrough (`mock_<app>.rs`) that exercises an app core
with PASS/FAIL scenarios and CI-visible exit codes (Chapters 6, 18).

<a id="twin"></a>

**[Wake hook](#wake-hook)** — `Backend::wake_handle`: a thread-safe nudge that interrupts a
blocked `wait_event` when a worker posts (Chapter 15).

<a id="wake-hook"></a>

**[Web / WebBackend](#web--webbackend)** — WebAssembly lane producing semantic HTML5 controls
(`crates/native-gui-web`) (Chapter 41).

<a id="web--webbackend"></a>

**[Win32](#win32)** — The Windows native lane (`crates/native-gui-win32`) via `windows-rs`
(Chapter 19).

<a id="win32"></a>

**[Zero-write idle](#zero-write-idle)** — The invariant that an idle render performs no widget writes;
asserted in twins and Bindings counters (Chapters 8, 27).

<a id="zero-write-idle"></a>

### Plain-language terms used in Parts III–VI

These short definitions back the first-use explanations in the later chapters.

<a id="dom"></a>
**[DOM](#dom)** — Document Object Model: the browser's live tree of page elements such as
`<button>` and `<input>`. The Web lane creates and updates DOM elements instead of
drawing pixels (Chapter 41).

<a id="headless"></a>
**[Headless](#headless)** — Running with no screen. Mock, the twins, and CI test jobs are
headless (Chapters 18, 24).

<a id="ime"></a>
**[IME](#ime)** — Input method editor: the system tool for typing languages such as Japanese,
Chinese, or Korean, where several keystrokes form a temporary *composition* that is
then *committed* (Chapters 9, 27).

<a id="mime-type"></a>
**[MIME type](#mime-type)** — A standard label for a kind of data, such as `text/plain`. Typed
drag-and-drop sessions carry MIME-labeled payloads (Chapters 17–18).

<a id="msaa--uia"></a>
**[MSAA / UIA](#msaa--uia)** — Windows' two accessibility interfaces: the older Microsoft Active
Accessibility (`IAccessible`) and the newer UI Automation. The Win32 lane answers
both from one snapshot (Chapters 19, 37).

<a id="notarization"></a>
**[Notarization](#notarization)** — Apple's automated check of a signed macOS app; Gatekeeper
blocks apps that have not passed it (Chapters 21, 36).

<a id="re-entrancy"></a>
**[Re-entrancy](#re-entrancy)** — Code being called again while it is still running, for example
a handler whose change fires a signal that calls the same handler. Backends queue
events to avoid it (Chapters 20, 27).

<a id="trust-boundary"></a>
**[Trust boundary](#trust-boundary)** — Any place where data from something you do not control
enters your code; the place to validate it (Chapter 40).

<a id="webassembly"></a>
**[WebAssembly (wasm)](#webassembly)** — A compact program format browsers run at close to native
speed. The Web lane compiles to `wasm32-unknown-unknown` (Chapter 41).

<a id="xvfb"></a>
**[Xvfb](#xvfb)** — X virtual framebuffer: an invisible X11 display that lets Linux test machines
run and screenshot GUI apps with no monitor (Chapters 24–25).

**[ArtProv / ArtProvider](#artprov--artprovider)** — Stock icon provider (`crates/native-gui-core/src/artprov.rs`)
with portable and optional native tiers (Chapter 12).

<a id="artprov--artprovider"></a>

*Sources:* `crates/native-gui/src/lib.rs` exports, `docs/README.md`, `AGENTS.md`, `docs/backlog.md`,
`book/meta/STYLE.md`, plus the chapters named inline.

**See also:** Appendix E (further reading), Appendix C (the matrices), Appendix H (Try it solutions),
Appendix I (cheat sheet), Appendix J (index).
