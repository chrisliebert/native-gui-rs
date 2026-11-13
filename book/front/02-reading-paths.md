# How to Read This Book

The book has one spine and several doors. This page tells you which door to use.

## If you are an application developer

You want to build and ship an app. Read in this order:

1. [Chapter 1 — Why Native](../part-1-foundations/ch-01-why-native.md) — make sure the
   trade-offs match your product.
2. [Chapter 3 — Hello, Window](../part-1-foundations/ch-03-hello-window.md) — get
   something on screen today.
3. [Chapter 4 — The Architecture](../part-1-foundations/ch-04-architecture.md) and
   [Chapter 5 — The Widget Model](../part-1-foundations/ch-05-widget-model.md) — the
   mental model everything else uses.
4. **All of Part II** — bootstrap, state, events, menus, dialogs, theming, data
   widgets, canvas, background work, persistence, and then the two chapters that turn
   a working app into a shippable one:
   [Chapter 36 — Packaging](../part-2-building-applications/ch-36-packaging-and-shipping.md)
   and [Chapter 37 — Accessibility](../part-2-building-applications/ch-37-accessibility.md).
5. [Chapter 29 — A File Manager](../part-5-case-studies/ch-29-file-manager.md) and the
   other case studies — see a full application assembled.

Skip the backend chapters (Part III) on a first read; return to them when you hit a
platform-specific behavior. The pitfalls chapter
([27](../part-4-quality/ch-27-pitfalls-field-guide.md)) is worth reading early anyway.

## If you are a backend contributor

You are implementing or extending a lane. Read:

1. [Chapter 4 — The Architecture](../part-1-foundations/ch-04-architecture.md) and
   [Chapter 5 — The Widget Model](../part-1-foundations/ch-05-widget-model.md) — the
   data model crossing the seam.
2. [Chapter 17 — The Backend Contract](../part-3-backends/ch-17-backend-contract.md) —
   the trait, method group by method group.
3. [Chapter 18 — The Mock Backend](../part-3-backends/ch-18-mock-backend.md) — the
   reference implementation and the test harness you will live in.
4. Your lane's chapter: [Win32](../part-3-backends/ch-19-win32-backend.md),
   [GTK4](../part-3-backends/ch-20-gtk-backend.md),
   [Cocoa](../part-3-backends/ch-21-cocoa-backend.md), or
   [WebAssembly and the terminal](../part-3-backends/ch-41-wasm-and-tui.md).
5. [Chapter 22 — Parity and Capabilities](../part-3-backends/ch-22-parity-and-capabilities.md),
   [Chapter 23 — Porting a Widget End to End](../part-3-backends/ch-23-porting-a-widget.md),
   and [Chapter 39 — Error Handling](../part-3-backends/ch-39-error-handling.md), which
   lists the errors your lane is allowed to return.
6. [Chapter 24 — The Test Matrix](../part-4-quality/ch-24-test-matrix.md) before your
   first PR.

## If you own quality, testing, or release

Read:

1. [Chapter 4 — The Architecture](../part-1-foundations/ch-04-architecture.md) — enough
   context to interpret failures.
2. [Chapter 18 — The Mock Backend](../part-3-backends/ch-18-mock-backend.md) — what the
   headless lane can and cannot prove.
3. **Part IV in full** — the test matrix, screenshot gallery and manifest, benchmark
   evidence, pitfalls, the advanced-controls test plan, debugging, and security.
4. [Chapter 34 — Working in the Repository](../part-6-contributing-and-future/ch-34-working-in-the-repo.md)
   — the release checklist and backlog protocol.

## If you are evaluating the approach

You may not write Rust this week; you want to know whether native-first is the right
call. Read:

1. [Chapter 1 — Why Native](../part-1-foundations/ch-01-why-native.md) — the trade in
   full, including where webviews win.
2. [Chapter 2 — The Rust GUI Landscape](../part-1-foundations/ch-02-rust-gui-landscape.md)
   — where this project sits.
3. [Chapter 26 — Performance and Benchmarks](../part-4-quality/ch-26-performance.md) —
   measured numbers with regeneration commands.
4. [Chapter 33 — Migrating](../part-5-case-studies/ch-33-migrating-from-webviews.md) —
   what moving an existing product looks like.
5. [Chapter 35 — The Road Ahead](../part-6-contributing-and-future/ch-35-road-ahead.md)
   — maturity, commitments, and open risks.

## If you maintain this book

Read [Appendix F](../appendices/ap-f-book-maintenance.md), then
`book/meta/STYLE.md`, `book/meta/SOURCES.md`, and `book/meta/OUTLINE.md`. The
`book-update` skill in `.github/skills/` is the workflow; `book/meta/polish-log.md`
is the history.

## The map at a glance

| Part | Question it answers | Read it when |
|---|---|---|
| I — Foundations | Why does this library exist, and what is its model? | First, always |
| II — Building Applications | How do I build a real app with it? | You are writing app code |
| III — The Backends | How is each platform honored, and what can break? | You contribute to a lane, or debug platform behavior |
| IV — Quality and Operations | How does the project prove it works? | You test, review, or release |
| V — Case Studies | What does a full application look like? | You want an architectural model to copy |
| VI — Contributing and the Future | How do I work here, and where is it going? | Before your first PR; before you bet on it |

## Reference codes at a glance

The book and the repository share one ID grammar, and this book cites it the way
its sources do. When a code appears without surrounding context, look it up here:

| Code | Reads as | Lives in |
|---|---|---|
| `B-nnn` | A backlog row (one work item) | `docs/backlog.md` |
| `GH-nnn` | A user story in the product requirements | `prd.md` |
| `MATRIX-nnn` | A test-matrix cell (lane × activity) | `docs/quality/testing-matrix.md` |
| `L0–L4` | Evidence tiers, compile-check to screenshots | [Chapter 24](../part-4-quality/ch-24-test-matrix.md) |
| `CAP-nnn` | A capability family (accessibility, focus, theming, displays, …) | [Chapter 22](../part-3-backends/ch-22-parity-and-capabilities.md), `docs/` |
| `DX-nnn` | A developer-experience workstream | `docs/spikes/app-authoring-dx-research.md` |
| `PA-nnn` | The paint-app program's workstream | `docs/prds/prd-paint-app.md`, the backlog |
| `PG-nnn` | The PropertyGrid program's workstream | `docs/roadmaps/advanced-controls-five-year-plan.md` |
| `NPC-nnn` | Native productivity controls (pickers, toolbar) | `docs/roadmaps/widget-expansion-roadmap.md` |
| `FS-nnn` | The file-manager program's workstream | `docs/prds/prd-file-manager.md` |
| `ST-nnn` / `WV-nnn` | StyledText / WebView program workstreams | `docs/roadmaps/advanced-controls-five-year-plan.md` |
| `IRB-nnn` / `RBE-nnn` | Review and safety-evidence items | `docs/backlog.md`, `docs/quality/safety-evidence.md` |

Two callouts recur inside chapters and mean exactly this:

- **Platform note** — behavior that differs between backends, with the reason.
- **Honesty** — a capability that is partial or tracked, with its backlog reference.

**Next:** [Chapter 1 — Why Native](../part-1-foundations/ch-01-why-native.md) →
