# Chapter 2 — The Rust GUI Landscape

![Chapter 2 Illustration](../media/ch02-1792459109610-3dccb418.jpg)

> **The Threshold of Echoes**  
> *Before venturing into the whispering forest of ancient trees, the traveler in coat and fedora heeds the warning etched into stone and leaf: "Listen before you speak." Strange echoes reverberate among the glowing boughs—some clear, some deceptive, some calling out with the siren songs of bygone expeditions. A brass pocket watch rests beside fallen autumn leaves on the stone path, measuring the passing moments while ravens watch silently from moss-covered branches.*
>
> **The Engineering Reality**  
> The traveler stops to listen before choosing a path, because the forest is full of voices and not all of them lead where they promise. Rust's GUI libraries are like that: there are many, and they disagree about basic questions such as who draws the buttons and who owns the event loop. This chapter sorts them into four families — webview shells, immediate-mode renderers, retained custom renderers, and native-control wrappers — shows where Native GUI stands, and lists what it deliberately does not try to be.

Rust has more GUI libraries than most people expect, and they disagree about
fundamentals: who owns the event loop, who draws, who owns state, who defines the
widget vocabulary. This chapter maps the terrain and places `Native GUI` on it,
so that "we use native controls" becomes a describable position rather than a slogan.

**In this chapter:**

- The four architectural families of Rust GUI code.
- Where `Native GUI` sits and what that implies for your code.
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
egui is the canonical example; the API is immediate-mode: each frame, your code
describes the whole interface again (`if ui.button("Save").clicked() { … }`), and
layout and interaction are recomputed from scratch. Performance is excellent for dynamic, visualization-heavy UIs,
and its programming model is unusually pleasant for small tools.

**Defining trait:** the frame is the unit of truth; there is no retained widget tree
to query or mutate later.

### Family 3 — Retained custom renderers

The library keeps a widget tree and draws it itself, with its own layout, styling,
and rendering stack — iced is the best-known Rust member. This is the architecture
most familiar to people coming from Qt or GTK, minus the native toolkits: the
renderer, not the OS, draws the controls.

**Defining trait:** a retained tree (like native toolkits) with self-drawn pixels
(like immediate mode). "Retained" just means the widgets stay alive between frames as
objects you can find and change, instead of being described again every frame.

### Family 4 — Native-control wrappers

The library maps a shared abstraction onto the operating system's own controls.
Historically, this family has meant per-platform code (GTK code here, Win32 code
there) or thin crate-per-toolkit bindings (`gtk4-rs`, `windows-rs`, `cocoa`/`objc`).
The hard part has always been the *shared* part: one vocabulary, one event model, one
lifecycle across toolkits whose idioms differ.

**Defining trait:** the OS renders; the library translates.

```mermaid
flowchart TD
    subgraph F1["Family 1: Webview Shells (Tauri, Electron)"]
        direction TB
        A1["Rust App Logic"] <-->|"IPC JSON Bridge"| B1["Browser Engine (WebView2, Chromium)"]
        B1 --> C1["DOM Tree & CSS Cascade"]
        C1 --> D1["Browser Compositor / WebGL"]
    end

    subgraph F2["Family 2: Immediate-Mode (egui)"]
        direction TB
        A2["Rust App Logic"] -->|"Frame Loop (~60 Hz)"| B2["Immediate Calls ui.button()"]
        B2 --> C2["Tessellation Engine (Vertex Mesh)"]
        C2 --> D2["Direct GPU Paint (wgpu, glow)"]
    end

    subgraph F3["Family 3: Retained Custom Renderers (iced, Slint)"]
        direction TB
        A3["Rust App Logic & Messages"] --> B3["Retained Virtual Widget Tree"]
        B3 --> C3["Custom Layout & Style Solver"]
        C3 --> D3["Framework Vector Rasterizer"]
    end

    subgraph F4["Family 4: Native Controls (Native GUI)"]
        direction TB
        A4["Rust App Logic & Signals"] --> B4["Shared Model (Ui, WidgetSpec)"]
        B4 -->|"Zero-Cost Trait Seam"| C4["Native Backend Adapters"]
        C4 --> D4["Genuine OS Controls (HWND, GtkWidget, NSView)"]
    end
```
*Figure 2.1: The Rust GUI Paradigm Spectrum: comparison of runtime pipelines and OS boundaries across Webview shells, Immediate-mode GPU painters, Retained custom scene graphs, and genuine native controls.*

## Where Native GUI sits

`Native GUI` is a Family 4 library with an unusual commitment: the vocabulary and
event model are not merely similar across platforms — they are *defined once* in a
backend-agnostic core, and each platform backend is an implementation of one explicit
Rust trait. The trait is the contract; the book is named for it.

Concretely, the library occupies this position:

| Property | Native GUI's answer |
|---|---|
| Who renders? | The OS toolkit per desktop lane: Win32, GTK4, Cocoa (plus the browser's own form controls on the Web lane and a text-cell grid on the terminal lane) |
| API model | Retained widget graph, imperative setters, id-based events |
| Event loop | The library owns a blocking loop (`app::run` / `Ui::run_until_closed`) with an event-returning iterator API underneath |
| State ownership | Your application owns its state; the `Ui` owns the widget graph and forwards changes |
| Layout | Declarative layout via an owned flex/grid engine, plus explicit `set_position`/`set_size` when you want absolute control |
| Testability | First-class headless lane (`MockBackend`) implementing the same contract |
| Unsafe code | Confined to backends, apart from two small blocks in the core that lend native window handles to other libraries (`window_handle.rs`); your application code is safe Rust |
| Platform parity | Tracked per-widget in a live matrix with test levels `L0–L4` |

[![Architectural comparison: one shared model dispatching to native backends](../../docs/screenshots/blog/architecture-diagram.png)](../../docs/screenshots/blog/architecture-diagram.png)
*Figure 2.2: The Native GUI architecture: one shared, backend-agnostic model compiling down to native Win32, GTK4, Cocoa, and headless Mock backends (blog/architecture-diagram).*

Two consequences deserve emphasis because they shape how you will write code.

**First: your application is generic over the backend.** The idiomatic shape is an
application type implementing `App<B: Backend>`, compiled once per platform build
with the backend chosen by a Cargo feature. Application code does not know whether it
is driving Win32 or GTK4; it only knows the shared model. Chapter 7 builds this
pattern in full.

**Second: the framework can test itself without a screen.** Because `MockBackend`
implements the same contract, the repository's functional suite — graph
construction, setters, events, lifetimes — runs with no display server at all, so CI
can run it on every push and on every operating system. The Mock lane is also why this book can describe backend behavior
precisely: there is a reference implementation of the semantics to point at.

## The example-coverage benchmark

A library's real vocabulary is visible in what its example suite can build. The
project treats established sample suites — wxWidgets's widget showcase, Qt's
examples, the GTK4 demo applications — as coverage benchmarks, and audits itself
against them in `docs/audits/wxwidgets-sample-audit.md`, `docs/audits/qt-sample-audit.md`, and
`docs/audits/gtk-sample-audit.md`. The audits classify every sample family as *Covered*,
*Composable* (buildable from existing primitives), *Blocked* (needs a library
capability), or *Out of scope*, with the reason recorded.

That discipline produces sentences like this one from the wxWidgets audit: the
`notebook` family — tabs in their listbook/choicebook/treebook variants — is
**covered** for its common form; the other navigation styles "can be composed or
added only with adopter demand." No capability is claimed that an adopter cannot
actually exercise.

When you evaluate the library for your own project, run the same exercise in
reverse: take the three screens that define your application, then grep the examples
index (`docs/examples-index.md`) and the widget reference for the primitives they
need. The audits are the project doing that work for the ecosystems it came from.

## What the library deliberately is not

A landscape chapter must end with fences, because "framework that does a bit of
everything" is how projects lose their identity.

- **Not a web toolkit.** The Web lane (Chapter 41) can run the same app in a browser
  by building plain HTML form controls, but you do not write HTML or CSS, and it is
  not a way to build a website. If the web is your primary surface, a web framework
  or a webview shell is the right choice.
- **Not a drawing framework.** `Canvas` and `CanvasSurface` (Chapter 14) give you a
  retained primitives scene and a raster surface for embedded rendering — including a
  Vulkan host surface — but the philosophy is "native controls with an escape hatch,"
  not "everything is a canvas."
- **Not a styling engine.** There is no CSS. Theming is a token system
  (`Theme`, `ThemeMode`; Chapter 12) plus per-widget overrides, mapping to each
  platform's native facilities where they exist — and reporting where they
  do not.
- **Not an ecosystem yet.** Established frameworks have thousands of answered forum
  questions; this project has a book, a documentation set, and a very active backlog.
  That matters, and it belongs in your evaluation.

## Choosing, in one table

| Your requirement | Family that fits | Why not Native GUI |
|---|---|---|
| One codebase for web + desktop, web skills on the team | Webview | The Web lane is younger and builds plain form controls; your team's HTML/CSS skills do not carry over |
| Frame-perfect custom visuals, games, visualizations | Immediate-mode custom renderer | Native controls are the point; visuals are the OS's |
| Pixel-identical UI on every platform, enforced centrally | Retained custom renderer | Native controls intentionally look like their platform |
| OS-faithful appearance, accessibility, IME, small footprint, long-lived desktop app | **Native wrappers** | — |
| A Rust desktop app where the UI *is* the product's differentiator | Either native wrappers or custom rendering | Depends on whether "differentiator" means OS-faithful or pixel-custom |
| A small internal tool by one developer, shipped yesterday | Immediate-mode renderer | The native path is heavier to learn first |

The last two rows are the gray zone. This book exists to make the native
choice less intimidating than it used to be — not to claim it is always correct.

## Summary

- Rust GUI options split into webview shells, immediate-mode renderers, retained
  custom renderers, and native-control wrappers; each family makes a different
  fundamental choice about who renders.
- `Native GUI` is a native-control wrapper with one shared, explicitly contracted
  model rather than per-platform APIs.
- Your application code is generic over the backend; the backend is selected at
  compile time by Cargo features.
- The Mock backend makes the native promise testable headlessly — the project's most
  distinctive architectural bet.
- The project audits itself against wxWidgets, Qt, and GTK sample suites and records
  what it does *not* cover.
- Non-goals — web, drawing framework, CSS-like styling — are stated so you
  can rule the library in or out quickly.

## Try it

1. Open the examples index (`docs/examples-index.md`) and find the three examples closest to your product.
   Run each one with your platform's feature flag.
2. Read one of the sample audits (`docs/audits/wxwidgets-sample-audit.md` is the deepest)
   and find a family classified *Blocked* or *Composable*. Search
   `docs/backlog.md` for its follow-up item — every one should exist.
3. Write down the three screens that define your application, then answer for each:
   OS-faithful or pixel-custom? The answer decides the family more reliably than any
   feature matrix.

*Sources:* `docs/benchmarks/comparison.md`, `docs/audits/wxwidgets-sample-audit.md`,
`docs/audits/qt-sample-audit.md`, `docs/audits/gtk-sample-audit.md`, `docs/examples-index.md`,
`Cargo.toml`.

**Next:** [Chapter 3 — Hello, Window](ch-03-hello-window.md) →
