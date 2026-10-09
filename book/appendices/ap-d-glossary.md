# Appendix D — Glossary

Terms used across the book, the repository, and the backlog. Where a term has a
canonical definition in code or docs, the source is named.

**App core** — The backend-agnostic module holding an application's state and rules
(`examples/common/<app>_core.rs`), with no `Native GUI` dependency. See the core +
shell + twin pattern (Chapter 6).

**App shell** — The thin native entry point (`gui_<app>.rs`) that builds widgets and
translates events; contains no business rules.

**Backend / lane** — An implementation of the `Backend` trait for a platform
(Win32, GTK4, Cocoa, Mock). "Lane" is the project's word for the same concept in
process contexts ("the GTK lane").

**Bindings** — `crates/native-gui-core/src/bindings.rs`: change-only widget writers (`text`, `checked`,
`value`, `enabled`, `rows`) with write/skip counters. One-way (model → widget) by
design (Chapter 7).

**Capability** — A feature that may exist on some lanes and not others, named in
typed refusals (`GuiError::UnsupportedCapability("<name>")`) and reported by
capability queries (`ThemeCapabilities`, `ArtCapabilities`,
`AdvancedHostCapabilities`) (Chapters 17, 22, 28).

**Compile-verified** — Evidence tier `L0`: cross-compiled against real platform
bindings; proves no behavior (Chapter 21's Cocoa framing).

**Contract** — The `Backend` trait and its documented method-by-method guarantees;
the book's namesake (Chapter 17).

**Deferred action** — The translate-then-act pattern: event handlers record intents;
side effects apply after the dispatch pass (Chapters 6, 9).

**Doc-first** — The rule that designs land in `docs/roadmaps/widget-expansion-roadmap.md`
before code (AGENTS.md).

**Evidence tier / test level** — `L0`–`L4`, from compile-check to captured
screenshot (Appendix C, Chapters 22, 24).

**First cut** — A deliberately reduced first implementation with its limits stated
(and tracked), e.g. tree views as indented selectable rows (Chapters 13, 29).

**Improvement loop** — Treat example/doc edits as API audits: fix the library or
file a backlog row (AGENTS.md, Chapter 34).

**Lane** — see Backend.

**Layout root** — The window registered with `Ui::set_layout_root` whose layout the
runner recomputes automatically on resize (Chapter 8).

**Manifest** — `docs/screenshots/widgets/manifest.json`: per-example capture status
consumed by galleries and verification (Chapter 25).

**MATRIX cell** — A named test lane/activity in
`docs/quality/testing-matrix.md` (`MATRIX-001`…`MATRIX-007`) (Chapter 24).

**Mock** — `MockBackend`: the always-compiled headless backend and the **semantic
oracle** — when lanes disagree, Mock's tests define the contract (Chapter 18).

**Operation ID** — `OperationId` in the advanced-controls layer: correlates
asynchronous completions to requests (Chapter 28); the same idea as dialog tokens
and task ids.

**Parity** — The project's done-definition: Mock + GTK4 + Win32, demonstrated by
tests and examples; Cocoa is outside the gate while in development (Chapter 22).

**Platform note** — A book callout for behavior that differs between
backends, with the reason.

**Seam** — The single platform boundary: the `Backend` trait. "The only platform
seam" (Chapter 4).

**Spec (WidgetSpec)** — The shared data description of a widget instance; the unit
of exchange across the seam (Chapter 5).

**Task / TaskId / TaskEvent / UiProxy** — The background-work model: workers post
`TaskCommand`s through a bounded `UiProxy`; lifecycle notifications arrive as
`UiEvent::Task`; ids are per-proxy and stable (Chapter 15).

**Twin** — The headless walkthrough (`mock_<app>.rs`) that exercises an app core
with PASS/FAIL scenarios and CI-visible exit codes (Chapters 6, 18).

**Wake hook** — `Backend::wake_handle`: a thread-safe nudge that interrupts a
blocked `wait_event` when a worker posts (`B-149`) (Chapter 15).

**Zero-write idle** — The invariant that an idle render performs no widget writes;
asserted in tests (`B-016`) (Chapters 8, 27).

*Sources:* `crates/native-gui/src/lib.rs` exports, `docs/README.md`, `AGENTS.md`, `docs/backlog.md`,
plus the chapters named inline.

**See also:** Appendix E (further reading), Appendix C (the matrices).
