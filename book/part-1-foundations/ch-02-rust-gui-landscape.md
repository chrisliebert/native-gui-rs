# Chapter 2 — The Rust GUI Landscape

Rust has more GUI libraries than most people expect, and they disagree about
fundamentals: who owns the event loop, who draws, who owns state, who defines the
widget vocabulary. This chapter maps the terrain and places `native-gui-rs` on it,
so that "we use native controls" becomes a describable position rather than a slogan.

**In this chapter:**

- The four architectural families of Rust GUI code.
- Where `native-gui-rs` sits and what that implies for your code.
- The project's own coverage benchmark: how its examples compare to wxWidgets, Qt,
  and GTK sample suites.
- The library's non-goals, stated plainly.
- A decision table from requirements to families.

## Four families

Every Rust desktop GUI library ultimately answers one question: *who renders the
pixels?* The answers cluster into four families.

### Family 1 — Webview shells

The library embeds a browser engine and your UI is web content: HTML, CSS,
JavaScript or WASM. In Rust the well-known members are Tauri (system webview) and
Electron-style stacks (bundled Chromium). Framework-specific glue is thin; the real
platform is the web.

**Defining trait:** your UI skills come from the web world, and your interface is
portable back to the web almost by construction.

### Family 2 — Immediate-mode custom renderers

The library draws every widget itself, every frame, from your code's declarations.
egui is the canonical example; the API is immediate-mode: layout and interaction are
recomputed per frame. Performance is excellent for dynamic, visualization-heavy UIs,
and its programming model is unusually pleasant for small tools.

**Defining trait:** the frame is the unit of truth; there is no retained widget tree
to query or mutate later.

### Family 3 — Retained custom renderers

The library keeps a widget tree and draws it itself, with its own layout, styling,
and rendering stack — iced is the best-known Rust member. This is the architecture
most familiar to people coming from Qt or GTK, minus the native toolkits: the
renderer, not the OS, draws the controls.

**Defining trait:** a retained tree (like native toolkits) with self-drawn pixels
(like immediate mode).

### Family 4 — Native-control wrappers

The library maps a shared abstraction onto the operating system's own controls.
Historically, this family has meant per-platform code (GTK code here, Win32 code
there) or thin crate-per-toolkit bindings (`gtk4-rs`, `windows-rs`, `cocoa`/`objc`).
The hard part has always been the *shared* part: one vocabulary, one event model, one
lifecycle across toolkits whose idioms differ.

**Defining trait:** the OS renders; the library translates.

## Where native-gui-rs sits

`native-gui-rs` is a Family 4 library with an unusual commitment: the vocabulary and
event model are not merely similar across platforms — they are *defined once* in a
backend-agnostic core, and each platform backend is an implementation of one explicit
Rust trait. The trait is the contract; the book is named for it.

Concretely, the library occupies this position:

| Property | native-gui-rs's answer |
|---|---|
| Who renders? | The OS toolkit per lane: Win32, GTK4, Cocoa (in development) |
| API model | Retained widget graph, imperative setters, id-based events |
| Event loop | The library owns a blocking loop (`app::run` / `Ui::run_until_closed`) with an event-returning iterator API underneath |
| State ownership | Your application owns its state; the `Ui` owns the widget graph and forwards changes |
| Layout | Declarative layout via a Taffy-backed engine, plus explicit `set_position`/`set_size` when you want absolute control |
| Testability | First-class headless lane (`MockBackend`) implementing the same contract |
| Unsafe code | Confined to backends; the shared model and your application code are safe Rust |
| Platform parity | Tracked per-widget in a live matrix with test levels `L0–L4` |

![Architectural comparison: one shared model dispatching to native backends](../../docs/screenshots/blog/architecture-diagram.png)
*Figure 2.1: The native-gui-rs architecture: one shared, backend-agnostic model compiling down to native Win32, GTK4, Cocoa, and headless Mock backends (blog/architecture-diagram).*

Two consequences deserve emphasis because they shape how you will write code.

**First: your application is generic over the backend.** The idiomatic shape is an
application type implementing `App<B: Backend>`, compiled once per platform build
with the backend chosen by a Cargo feature. Application code does not know whether it
is driving Win32 or GTK4; it only knows the shared model. Chapter 7 builds this
pattern in full.

**Second: the framework can test itself without a screen.** Because `MockBackend`
implements the same contract, the repository runs its functional suite — graph
construction, setters, events, lifetimes — on every push, on every platform, with no
display server. The Mock lane is also why this book can describe backend behavior
precisely: there is a reference implementation of the semantics to point at.

## The example-coverage benchmark

A library's real vocabulary is visible in what its example suite can build. The
project treats established sample suites — wxWidgets's widget showcase, Qt's
examples, the GTK4 demo applications — as coverage benchmarks, and audits itself
against them in `docs/audits/wxwidgets-sample-audit.md`, `docs/audits/qt-sample-audit.md`, and
`docs/audits/gtk-sample-audit.md`. The audits classify every sample family as *Covered*,
*Composable* (buildable from existing primitives), *Blocked* (needs a library
capability), or *Out of scope*, with the reason recorded.

That discipline produces honest sentences like this one from the wxWidgets audit: the
`notebook` family — tabs in their listbook/choicebook/treebook variants — is
**covered** for its common form; the other navigation styles "can be composed or
added only with adopter demand." No capability is claimed that an adopter cannot
actually exercise.

When you evaluate the library for your own project, run the same exercise in
reverse: take the three screens that define your application, then grep the examples
index (`docs/example-gallery.md`) and the widget reference for the primitives they
need. The audits are the project doing that work for the ecosystems it came from.

## What the library deliberately is not

A landscape chapter must end with fences, because "framework that does a bit of
everything" is how projects lose their identity.

- **Not a mobile toolkit today.** Android and iOS are a documented v2+ program with
  host-driven lifecycle semantics (`docs/platforms/mobile-platform-five-year-plan.md`). Desktop
  code written against this library does not automatically become a mobile app, and
  the book does not pretend otherwise.
- **Not a web toolkit.** There is no HTML story and no browser target. If the web is
  your primary surface, a webview shell is the honest choice.
- **Not a drawing framework.** `Canvas` and `CanvasSurface` (Chapter 14) give you a
  retained primitives scene and a raster surface for embedded rendering — including a
  Vulkan host surface — but the philosophy is "native controls with an escape hatch,"
  not "everything is a canvas."
- **Not a styling engine.** There is no CSS. Theming is a token system
  (`Theme`, `ThemeMode`; Chapter 12) plus per-widget overrides, mapping to each
  platform's native facilities where they exist — and reporting honestly where they
  do not.
- **Not an ecosystem yet.** Established frameworks have thousands of answered forum
  questions; this project has a book, a documentation set, and a very active backlog.
  That matters, and it belongs in your evaluation.

## Choosing, in one table

| Your requirement | Family that fits | Why not native-gui-rs |
|---|---|---|
| One codebase for web + desktop, web skills on the team | Webview | No web target |
| Frame-perfect custom visuals, games, visualizations | Immediate-mode custom renderer | Native controls are the point; visuals are the OS's |
| Pixel-identical UI on every platform, enforced centrally | Retained custom renderer | Native controls intentionally look like their platform |
| OS-faithful appearance, accessibility, IME, small footprint, long-lived desktop app | **Native wrappers** | — |
| A Rust desktop app where the UI *is* the product's differentiator | Either native wrappers or custom rendering | Depends on whether "differentiator" means OS-faithful or pixel-custom |
| A small internal tool by one developer, shipped yesterday | Immediate-mode renderer | The native path is heavier to learn first |

The last two rows are the honest gray zone. This book exists to make the native
choice less intimidating than it used to be — not to claim it is always correct.

## Summary

- Rust GUI options split into webview shells, immediate-mode renderers, retained
  custom renderers, and native-control wrappers; each family makes a different
  fundamental choice about who renders.
- `native-gui-rs` is a native-control wrapper with one shared, explicitly contracted
  model rather than per-platform APIs.
- Your application code is generic over the backend; the backend is selected at
  compile time by Cargo features.
- The Mock backend makes the native promise testable headlessly — the project's most
  distinctive architectural bet.
- The project audits itself against wxWidgets, Qt, and GTK sample suites and records
  what it does *not* cover.
- Non-goals — mobile, web, drawing framework, CSS-like styling — are stated so you
  can rule the library in or out quickly.

## Try it

1. Open the examples index (`docs/example-gallery.md`) and find the three examples closest to your product.
   Run each one with your platform's feature flag.
2. Read one of the sample audits (`docs/audits/wxwidgets-sample-audit.md` is the deepest)
   and find a family classified *Blocked* or *Composable*. Search
   `docs/backlog.md` for its follow-up item — every one should exist.
3. Write down the three screens that define your application, then answer for each:
   OS-faithful or pixel-custom? The answer decides the family more reliably than any
   feature matrix.

*Sources:* `docs/benchmarks/comparison.md`, `docs/audits/wxwidgets-sample-audit.md`,
`docs/audits/qt-sample-audit.md`, `docs/audits/gtk-sample-audit.md`, `docs/example-gallery.md`,
`docs/platforms/mobile-platform-five-year-plan.md`, `Cargo.toml`.

**Next:** [Chapter 3 — Hello, Window](ch-03-hello-window.md) →
