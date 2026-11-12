# Chapter 35 — The Road Ahead

![Chapter 35 Illustration](../media/ch35-1792464338682-da4b914f.jpg)

> **The Unclaimed Throne**  
> *In the crumbling hall of an ancient sanctuary beneath shattered stained-glass portraits of departed kings, a cloaked seeker reaches out toward a thorn-encircled silver crown resting upon a velvet throne. Beside the dais lie a broken sword and an ancient treaty scroll, while an inscription in the margin solemnly warns: "It remembers every head it failed."*
>
> **The Engineering Reality**  
> The crown remembers every head it failed. Desktop GUI history is full of toolkits that were once the future, such as MFC, Motif, and Swing. This chapter does not crown Native GUI. It lays out the roadmap documents, what is shipped, what is in progress, and what is only planned; the real limit, which is how many engineer-years are available; the named risks; and a checklist for deciding whether to adopt the library today.

Before you build a product on a library, you want an honest answer to one question:
will it still be here, and will it do what I need, in three years? Every technical
book ends with a forecast, and most forecasts rot. This one is built
differently: it reports the project's roadmap stack, its capacity reality, and a
maturity assessment you can check against the same evidence this book has used
throughout — and it says which parts are shipped, which are promised, and which are
merely imagined. Read it as an adoption brief.

**In this chapter:**

- The roadmap stack: PRD, product milestones, and the three five-year plans.
- Desktop priorities: workstation ergonomics and native OS control fidelity.
- The advanced-controls and builder programs, in maturity order.
- Capacity: the real constraint, in engineer-years.
- The proposed Native GUI Assurance service model and its MIT boundary.
- Risks, named.
- An adoption checklist grounded in evidence.

## The roadmap stack

The planning documents each own a different horizon:

| Document | Owns | Horizon |
|---|---|---|
| `prd.md` | v1.0 user stories, scope decisions | Current release |
| `docs/roadmaps/product-improvements-roadmap.md` | Milestone sequencing, story mapping | Near term |
| `docs/roadmaps/five-year-concurrent-execution-plan.md` | Quarterly horizons, workstreams, file ownership, capacity gates | 2026–2031 |
| `docs/roadmaps/advanced-controls-five-year-plan.md` | PropertyGrid / StyledText / WebView program (Chapter 28) | 2026–2031 |
| `docs/roadmaps/wysiwyg-builder-five-year-plan.md` | Builder ingestion pipeline, UX program, code export (Chapter 32) | 2026–2031 |
| `docs/roadmaps/go-live/go-live-plan.md` | Repository split, public-release gates, and crates.io 1.0.0 sequence | Go-live |

The [go-live package](../../docs/roadmaps/go-live/README.md) handles a different
horizon: the bounded transition from the current private monorepo to public repositories
and a crates.io release. Its phase is detected by `scripts/go_live_status.py`; the
dated plan is not a live status report.

The plans share a discipline worth noting even if you never read them: each has
**gates** (quarterly continue/pivot/defer decisions), **kill criteria**, and
**capacity models** — strategy with exit conditions, not wish lists. When this book
says "planned," it means "has a row, a design, and a gate in one of these."

Laid on one axis, the five-year horizon reads like this (durations are the plan's
own quarters; the WebView band is deliberately split because its entry gate must
pass before its build phase starts):

```mermaid
gantt
    title Five-year horizon (2026 Q4 - 2031 Q3) from docs/roadmaps/five-year-concurrent-execution-plan.md
    dateFormat YYYY-MM-DD
    axisFormat %Y
    section Desktop
    Cocoa baseline to parity (shipped) :done, d1, 2026-10-01, 2026-10-02
    Release hardening to v1 RC      :active, d2, 2026-10-02, 2028-09-30
    Maintenance to LTS              :d3, 2028-10-01, 2031-09-30
    section Canvas
    Audit, RFC, renderer, core      :c1, 2026-10-01, 2027-09-30
    Images, text, damage, export    :c2, 2027-10-01, 2028-09-30
    Extensions and migration        :c3, 2028-04-01, 2028-12-31
    section Advanced controls
    PropertyGrid model to GA        :a1, 2026-10-01, 2029-06-30
    StyledText provider to GA       :a2, 2027-04-01, 2029-09-30
    WebView entry gate              :a3, 2027-04-01, 2027-09-30
    WebView build to GA candidate   :a4, 2029-07-01, 2031-03-31
```

*Figure 35.1: The five-year execution plan's tracks at a glance (desktop, Canvas,
and the three advanced-control families), placed on their quarters — every band
carries quarterly gates and kill criteria in the source document. The Cocoa desktop
baseline and widget parity track converged ahead of the multi-year schedule and
shipped in milestone M1 (B-632, B-645).*

## Desktop priorities

`native-gui` is designed for native desktop applications. Its engineering plan prioritizes
workstation ergonomics: dense layouts, native control hierarchies, keyboard
accelerators, and desktop windowing semantics across Windows, Linux, and macOS.

## Maturity by program

**Shipped layout ownership program (M20).** The shared core uses an owned,
dependency-free layout engine (`crates/native-gui-core/src/layout/`). The
[owned engine specification](../../docs/design/owned-layout-engine.md)
and epic B-1080 replaced external dependencies through contract inventory, owned
types, independent expected-geometry fixtures, and pure-Rust flex/grid solvers.
Separate Win32, GTK4, and Cocoa runtime rows maintain exact geometry parity
across platforms without third-party layout crates.

**Planned measurement program (M18).** The
[Competitive Task Benchmark Epic](../../docs/prds/competitive-task-benchmarks/epic.md)
(B-769/B-779; B-770-B-778, B-780/B-781) defines equivalent forms, data-table and live-log tasks
against egui, iced, Slint, fltk-rs and required Tauri, with a later canvas extension. You need
correctness oracles, calibrated native observations, repeated same-host sessions
and generated KPI deltas before publishing a task-performance claim. Linux is
the first evidence lane; Win32 and Cocoa need their own runtime hosts. This plan
does not change current benchmark results or establish a competitive advantage.
The required Tauri track includes the production webview's resource cost,
loaded response, worker data delivery, idle/background activity and repeated
view memory curves. Startup alone cannot satisfy its pilot acceptance.
The large-grid extension (B-782-B-785) requires million-row resident/lazy
profiles, real interaction and update traces, and generated independently
reproduced proof bundles before a large-grid improvement claim. The base
pilot can finish first, without establishing million-row grid performance.

A three-tier ledger at the tracked version:

**Shipped and evidenced (desktop core).** The shared model; Mock, GTK4, Win32, and
Cocoa desktop lanes with the test matrix and screenshots (M1 Cocoa core runtime
verified on Apple Silicon; 73/76 window-scoped screenshot examples captured (96.1%),
with VulkanCanvas unsupported on macOS and MetalCanvas supported instead via B-1155; B-632, B-645, B-696);
window state and geometry persistence (M14; the CAP-025 window-state contract,
`crates/native-gui-core/src/window_state.rs`, B-269);
threading contract hardening and concurrency model (M15; `crates/native-gui-core/src/async_ui.rs`,
`crates/native-gui-core/src/ui.rs`, B-149); cross-platform native UI-thread event loop wake hooks (B-666)
unblocking worker tasks without waiting for organic user events via Win32 `WM_TASK_WAKE`,
GTK4 `glib::MainContext::wakeup`, and Cocoa `CFRunLoopWakeUp(CFRunLoopGetMain())`,
returning `UiEvent::TasksPending`; accessibility metadata with the Win32
bridge and GTK4/Cocoa native accessibility bridges; focus, theming, and art
capability models; async proxy; the file-manager, paint, gallery, and builder
example programs at their documented scopes, including the shipped v1 WYSIWYG
core; the WebAssembly and HTML5 DOM substrate (`crates/native-gui-web`, Epic B-1166..B-1171),
compiling to `wasm32-unknown-unknown`, creating all 34 widget kinds (31 as semantic
DOM controls or structures, three as labeled placeholders: `FontDialog`, `VulkanCanvas`,
and `MetalCanvas`), and running a cooperative `requestAnimationFrame` loop. The Web substrate
ships with 74/76 visual captures in the gallery (`screenshot-capture (web + tui)` CI job);
the terminal (TUI) substrate (`crates/native-gui-tui`) similarly ships all 34 kinds with complete
76/76 cell-grid visual captures.

**In progress, with named gaps.** CAP-026 capability discovery and policy APIs shipped
(`Ui::supports_capability`, `gpu_surface_capabilities`, and strict/diagnostic/2D
degradation policies); native placeholder/2D renderers remain planned.
Cocoa reports no Vulkan surface and returns
`GuiError::UnsupportedCapability("vulkan_surface")` for `VulkanCanvas`; Mock
simulates the non-strict paths, but native placeholder/2D renderers are not
shipped. What is shipped on Cocoa is the native Metal surface itself:
`WidgetKind::MetalCanvas` renders into a `CAMetalLayer` behind the
`metal_surface` capability (B-1155).
See the [CAP-026 decision record](../../docs/decisions/cap-026-gpu-surface-contract.md)
and the [testing matrix](../../docs/quality/testing-matrix.md#gpu-surface-capability-status).
The remaining Apple Silicon work is the `VulkanCanvas`-to-Metal fallback bridge
under M17;
advanced-controls families
(property model landed; hosting spike proven Mock+Win32; GTK hosting pending; design contracts closed under B-074…B-076);
DataGrid richness across lanes; tree expansion models; broader UI Automation support;
and the remaining Web and TUI gaps: real-example mounts, interactive hosted zero-install
showcase, and numbered matrix cells (`B-1181`…`B-1200`).

**Planned, not built.** The live hosted web gallery and interactive zero-install showcase
deployment (allowing prospective adopters and evaluators to interact with Native GUI controls
directly in any modern browser without local toolchain installation);
the `VulkanCanvas`-to-Metal fallback bridge (`CAMetalLayer`
under M17 / CAP-026; the native `MetalCanvas` widget itself has shipped on Cocoa);
StyledText and WebView engines; wider UIA adoption;
the builder's code-export tiers; anything a reader cannot find a row for in
`docs/backlog.md`. If it is not in the backlog with a source, it is imagination —
treat it accordingly.

## The capacity constraint

The advanced-controls plan's first capacity gate states the arithmetic plainly: the
program's committed scope needs a multi-engineer-year investment, while the current
documented capacity is a small fraction of that — on the order of one engineer plus
a reviewer. The plan's response is the right one, and worth copying: *publish the
reduced plan* — sequence families instead of parallelizing them, defer WebView first
if the gate fails, and let quarterly gates re-decide with evidence.

For adopters this is not a sales problem; it is a planning input. A library whose
own roadmap shows the capacity math lets you calibrate your dependence on unshipped
features exactly as well as on shipped ones. Prefer committing to what the matrix
shows; treat roadmap features as options with schedules, not entitlements.

## Commercial assistance without a license gate

You can use the public Native GUI core commercially under its
[MIT license](../../LICENSE) without purchasing support. Preserve its required
notices and assess the separate licenses of dependencies, native toolkits, and
platform assets. MIT licensing of the library does not relicense OS artwork or
provide legal clearance for your distribution.

The proposed [Native GUI Assurance offer](../../docs/business/native-gui-assurance.md) separates
that permission from paid engineering assistance. Its four offers are a
Readiness Review, Team support, Release support, and Sponsored Engineering.
You buy an agreed service scope, not permission to develop or distribute an app.
Your MIT rights continue if a service subscription ends. For the current public
summary, GitHub installation route, and support-status links, see the
[native-gui press release](../../docs/business/press-release.md) and
[README](../../README.md). Donation checkout remains unverified.

For adoption planning, require a coverage record that names the Native GUI release,
features, OS versions, architectures, required workflows, contacts, and available
engineering capacity. An initial-response commitment is not a promised fix.
Release assistance does not establish all-platform parity, indefinite maintenance,
regulatory certification, or store acceptance. New development needs explicit
milestones and acceptance criteria; sponsored library work is normally intended
for upstream MIT publication, subject to review and contributor rights.

> **Honesty.** Assurance is a proposed commercial service, not evidence of staffed
> support or an active SLA. Prices remain quote-based. The
> [sales playbook](../../docs/business/native-gui-assurance-sales-playbook.md#publication-gates)
> requires delivery capacity, reviewed contracts, and working inquiry processes
> before commercial launch. Older software-tier proposals do not define its terms.

The [marketing kit](../../docs/business/native-gui-assurance-marketing-kit.md) supplies
exploratory and approved-launch copy separately. Neither copy nor a service
subscription changes a capability's evidence level in the testing matrix.

The founder-led [operating plan](../../docs/business/native-gui-assurance-business-plan.md)
names Chris Liebert as the commercial contact via the
[Official GitHub Issue Tracker](https://github.com/chrisliebert/native-gui-rs/issues). It separates pricing from
developer-seat licensing and budgets actual delivery capacity before selling
support. An inquiry is not an accepted engagement.

Voluntary [donations and sponsorship](../../docs/business/donations-and-sponsorship.md)
support general public maintenance separately from Assurance contracts. A tip
does not buy an SLA, a priority fix, or licensing rights. The repository's funding
configuration names an intended GitHub recipient; it does not prove that a
payment profile or payout account is activated. Publish checkout links only after
verification, and do not describe contributions as charitable tax deductions
without an appropriate legal basis.

## Risks, named

- **Capacity** (above): the dominant risk. Long horizons with small teams slip;
  the gate structure exists to make slips visible early.
- **Cocoa parity and GPU convergence.** The macOS Cocoa core desktop lane has converged
  and shipped (M1; 73/76 screenshot examples captured, 96.1%; B-632, B-645, B-696,
  B-650..B-656). The remaining platform disparity on macOS is embedded 3D acceleration:
  Vulkan is absent, and `WidgetKind::VulkanCanvas` returns
  `GuiError::UnsupportedCapability("vulkan_surface")`. CAP-026 capability
  discovery and policy APIs are implemented, and the native `MetalCanvas`
  surface has shipped on Cocoa (B-1155); the native diagnostic/2D fallback renderers for `VulkanCanvas` remain planned; see the
  [decision record](../../docs/decisions/cap-026-gpu-surface-contract.md).
  On macOS, plan core desktop controls as equal and verified, and treat GPU
  degradation as Mock-only until native fallback work lands.
- **Toolkit drift.** GTK5, Windows UI evolution, and macOS redesigns will land
  eventually; the architecture's answer (one seam, per-lane adapters) contains the
  cost, but migration work is real.
- **Advanced-control substrate.** StyledText's provider and WebView's engine
  integration carry the program's largest technical unknowns; both have kill
  criteria and sanctioned fallbacks (external adapters), which is the difference
  between a risk and a gamble.
- **Adoption feedback loops.** Examples and audits are proxies; real adopters'
  workloads will surface gaps the samples miss. The backlog protocol is the intake
  mechanism — use it.

## An adoption checklist

Grounded in everything this book has shown, the pre-commitment list:

1. **Run the examples on your lane.** The gallery and example index are the fastest
   fidelity check; if your screens resemble Part V's case studies, the risk is low.
2. **Read the matrix rows for the widgets and capabilities you need.** Note the
   evidence tier per lane; anything `L0` is a compile-check, not a behavior.
3. **Prototype the hardest screen first** (the one with the most exotic controls),
   using the core + twin pattern. Its cost is the true measure of migration.
4. **Budget for the platform differences you are choosing.** Native fidelity is the
   product; per-lane visual review (Chapter 25) is the price.
5. **Pin to the tracked version and re-read the matrix at upgrade time** — this
   book is versioned against exactly that practice.
6. **Engage the backlog.** Gaps you find with evidence are the project's preferred
   currency; the improvement loop is not decoration, it is how the library grew.

## Closing

The native path has always been the longer road: three toolkits, three sets of
conventions, three owners of the pixels. This project's contribution is not the
claim that the road is short — it is the machinery that makes the road walkable and
the progress checkable: one explicit contract, a headless reference lane, a
capability system that refuses loudly, an evidence matrix, and a backlog that
records every promise with its source.

*The Native Contract* documents that machinery and the applications built on it. It
is maintained with the code, versioned against the library, and accurate by policy. If
you adopt the library, you inherit the contract — and if you have read this far, you
know exactly what that contract is, what it covers, and what it does not.

## Summary

- The roadmap stack: PRD (current scope), product roadmap (near term), the five-year
  execution and program plans (horizons) — each with gates, and the programs with
  kill criteria.
- Desktop focus: engineering is directed toward workstation ergonomics and native
  operating-system control fidelity.
- What is shipped: the desktop core on Mock, GTK4, Win32, and Cocoa; saved window
  state (milestone M14); background threads that can wake the UI thread (M15);
  native accessibility bridges; the native `MetalCanvas` surface on Cocoa; and
  visual captures for 74 of 76 Web and 76 of 76 TUI examples.
- What is in progress: GPU capability discovery and fallback policy (the APIs exist,
  native placeholder and 2D renderers do not yet); the advanced control families,
  whose designs are settled; real Web and TUI example mounts; and the new
  interactive terminal pieces, which are not yet wired to the app runner.
- What is planned: the `VulkanCanvas`-to-Metal fallback bridge (M17), the StyledText
  and WebView engines, and wider UI Automation support on Windows. Anything that is
  not in the backlog with a source is imagination.
- Capacity is the dominant constraint and is published; the reduced plan sequences
  families instead of over-promising.
- Assurance proposes scoped commercial assistance alongside MIT, not a paid
  permission-to-use gate; availability and commitments require operational approval.
- Five named risks, each paired with the structure that contains it.
- Adoption checklist: run examples, read matrix tiers, prototype the hardest screen,
  budget platform differences, pin versions, engage the backlog.

## Try it

1. Open `docs/roadmaps/five-year-concurrent-execution-plan.md` and find the current quarter's
   gates. List the three most relevant to features you depend on.
2. Take one roadmap feature you care about (say, StyledText) and gather its full
   trail: plan section, backlog rows, kill criteria, and current evidence tier.
   Decide whether your product can schedule on it — then write the sentence you
   would give a stakeholder.
3. Re-read this chapter in six months and check the maturity ledger against the
   matrix. Anything that moved tiers without evidence is a finding worth filing.

*Sources:* `docs/roadmaps/product-improvements-roadmap.md`,
`docs/ways-of-work/plan/competitive-task-benchmarks/epic.md`,
`docs/roadmaps/five-year-concurrent-execution-plan.md`,
`docs/roadmaps/advanced-controls-five-year-plan.md`, `docs/roadmaps/wysiwyg-builder-five-year-plan.md`,
`docs/decisions/cap-025-window-state-persistence-contract.md`,
`docs/decisions/cap-026-gpu-surface-contract.md`, `docs/design/wasm-dom-backend.md`,
`docs/quality/testing-matrix.md`,
`docs/business/native-gui-assurance.md`, `docs/business/native-gui-assurance-marketing-kit.md`,
`docs/business/native-gui-assurance-sales-playbook.md`,
`docs/business/native-gui-assurance-business-plan.md`,
`docs/business/donations-and-sponsorship.md`, `README.md`, `.github/FUNDING.yml`,
`prd.md`, `CHANGELOG.md`, `docs/backlog.md`. Tracker rows behind this chapter:
`GH-001`…`GH-019+` (the `prd.md` story set), `M1` (macOS parity), `M14` (window state),
`M15` (threading contract), `M17` (GPU surface), `B-068` (the advanced-controls
capacity gate), `B-632`/`B-645` (Cocoa convergence), `B-664` (CAP-026), `B-666` (async wake hooks),
`B-1166`..`B-1171` (WebAssembly and HTML5 DOM substrate),
`B-1181`..`B-1200` (Web/TUI full-catalog captures and the terminal lane),
`MATRIX-007` (the macOS evidence cell; Appendix C maps the cell set).

**Next:** [Appendix A — Widget Quick Reference](../appendices/ap-a-widget-quick-reference.md) →
