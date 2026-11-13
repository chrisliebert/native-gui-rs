# Chapter 1 — Why Native

![Chapter 1 Illustration](../media/ch01-1792458868306-5258fd32.jpg)

> **The Awakening at the Threshold**  
> *In the quiet dawn of an old cobblestone city, a wanderer pushes open a weathered green wooden door marked simply "1". Upon his shoulder perches a steadfast black cat, whiskers twitching in the cool morning air. Scattered at his feet on the worn stones lie the remnants of yesterday's rushed journey—a crumpled transit ticket, a ticking brass pocket watch, a dropped quill, and an open notebook with unfinished thoughts. Behind him lies the cozy warmth of familiar rooms; ahead stretches an empty alleyway bathed in pastel sunrise, flanked by leaning chimney tops and lantern light. He pauses on the doorstep, one boot firmly planted on the ancient paving stones, stepping out into the crisp, unadorned reality of the new day.*
>
> **The Engineering Reality**  
> The wanderer leaves yesterday's clutter on the step and walks out with only what he needs. Choosing how your app draws its window is a similar decision about what you carry. A webview app carries a browser engine; a custom-drawn app carries its own imitation of every button. This chapter weighs those loads against using the operating system's own controls, shows measured numbers for a bare window on one Windows machine, and is just as clear about the cases where the heavier pack is worth it.

You are about to make a choice that shapes everything else about your desktop
application: who draws the pixels. This chapter argues that letting the operating
system draw them — with controls the OS itself owns — is a defensible engineering
decision, and it shows the measured evidence the rest of the book rests on. It also
says where the other approaches genuinely win, because you deserve the whole picture
before you commit.

**In this chapter:**

- What the "webview tax" is, and what it actually costs.
- The uncanny valley problem of custom-drawn interfaces.
- What "native controls" means in engineering terms.
- The measured comparison: binary size, memory, time-to-window.
- Where webviews and custom renderers are the right choice.
- What Native GUI promises — and what it does not.

## The two extremes

For most of the last decade, a Rust developer asking "how do I put a window on
screen?" was pushed toward one of two extremes.

**The webview wrapper.** You write HTML and CSS, package it with a native shell, and
ship an embedded browser engine — WebView2 on Windows, WebKitGTK on Linux, WKWebView
on macOS. Electron made the approach famous; Tauri made it dramatically leaner by
using the system's own webview instead of bundling Chromium. Your interface is
rendered by a browser, and your application logic talks to it across an IPC bridge
(inter-process communication: your Rust code and the page's JavaScript pass messages
back and forth instead of calling each other directly).

**The custom renderer.** You write Rust, and a GPU-backed framework draws its own
interface — egui and iced are the best-known examples. Nothing about your UI is
HTML; everything about it is drawn pixel by pixel by the framework's own renderer.

Both are serious engineering achievements. Both carry costs that are structural
rather than incidental, and neither cost disappears with a faster machine or a newer
release.

```mermaid
flowchart TD
    subgraph WEB["Approach 1: Webview Shell"]
        direction LR
        W_UI["HTML / CSS / DOM Tree"] --> W_IPC["IPC Serialization Bridge"]
        W_IPC --> W_SYS["Embedded Browser Engine (WebView2, WebKitGTK)"]
    end
    subgraph GPU["Approach 2: Custom GPU Painter"]
        direction LR
        G_UI["Custom Immediate / Retained Model"] --> G_REN["Framework Vector & Glyph Rasterizer"]
        G_REN --> G_PIX["Synthetic Canvas Pixels (HIG Uncanny Valley)"]
    end
    subgraph NAT["Approach 3: Native GUI"]
        direction LR
        N_UI["Shared Backend-Agnostic Model"] --> N_SEAM["Zero-Cost Backend Trait Seam"]
        N_SEAM --> N_OS["Genuine Native Controls (Win32 HWND, GTK4, Cocoa NSView, Web DOM, TUI)"]
    end
    WEB ~~~ GPU ~~~ NAT
```
*Figure 1.1: The Desktop GUI Trilemma: architectural tradeoffs between embedded web engines, custom GPU renderers, and genuine platform controls.*


Terms used below — **[lane](../appendices/ap-d-glossary.md#backend--lane)**, **Mock**, **capability**, **HWND**, **NSView**, and the **Backend** trait seam — are defined in the [Glossary](../appendices/ap-d-glossary.md). On first use in later chapters, prefer that appendix when a term is unfamiliar.

## The webview tax

When you ship a webview application, you ship a browser. Even in Tauri's efficient
model — where the webview engine itself belongs to the OS — your process still runs a
scripting runtime, a renderer, and a sandboxed engine process, then bridges every
interaction between that world and your Rust world.

The bill arrives in three places.

### 1. Startup and footprint

A browser engine has to initialize before your first pixel appears: compositor,
JavaScript runtime, security sandboxes. On modern hardware this is measured in
hundreds of milliseconds, and the resident cost persists for the lifetime of the
process. The project's own comparison harness measures bare windows only — no
widgets beyond a default window — precisely so the numbers isolate framework cost
from application work. Release-build results on the reference host (Windows 11
ARM64, 12 logical processors, 2026-09-25):

| Framework | Release exe | Time-to-window (median) | Working set |
|---|---|---|---|
| **Native GUI (Win32)** | **0.67 MiB** | **443.5 ms** | **16.34 MiB** |
| Tauri 2 (WebView2) | 6.70 MiB | 686.9 ms | 29.18 MiB |
| egui 0.32 (glow) | 3.67 MiB | 1738.6 ms | 65.08 MiB |
| iced 0.13 (wgpu) | 8.88 MiB | 2011.2 ms | 129.00 MiB |
| Electron 44 (packaged) | 216.08 MiB | 245.1 ms | 105.12 MiB (tree: 315.36 MiB) |

Read the table with its own caveats in mind. The executable size difference —
tenfold against Tauri (0.67 vs 6.70 MiB) and over 300-fold against Electron (216.08 MiB
launcher) — is unambiguous. The memory difference — about 1.8× against Tauri (29.18 MiB),
4.0× against egui (65.08 MiB), 7.9× against iced (129.00 MiB), and 6.4× (105.12 MiB main
process; 19.3× across the 315.36 MiB Chromium process tree) against Electron — is large
and repeatable, but remember that a webview's number will grow with page complexity in a
way a native window's will not: you are comparing a framework floor, not an application budget.

Time-to-window is the column to be most careful with. On this host, under concurrent
development load, medians moved by hundreds of milliseconds between runs; cross-framework
differences under ~200 ms are unproven until a quiesced runner reproduces them. Note that
webview shells (Tauri, Electron) display their shell window before embedded content finishes
loading, so time-to-window is not page-ready. That is also why packaged Electron's
245 ms median is the lowest in the table: its empty shell window appears before its
browser content is ready. The summary: **native stays small, and webviews stay large;
on this host Native GUI reached a window ahead of Tauri, egui, and iced, but startup
order is not proven at differences under about 200 ms.** Every number here regenerates with
`scripts/benchmarks/run_comparison.ps1`, and the raw protocol lives in
`docs/benchmarks/comparison.md`.

[![Authored reference graphic with native window chrome and Win32 inset](../../docs/screenshots/blog/native-window.png)](../../docs/screenshots/blog/native-window.png)

*Figure 1.2: An authored reference graphic illustrating genuine platform window chrome and native controls with a Win32-styled window inset (blog/native-window); this is an authored promotional illustration rather than an automated live platform capture.*

### 2. The IPC bottleneck

In a webview architecture your UI and your logic live in different runtimes. Moving
data between them means serializing it — usually to JSON — sending it across a bridge,
and parsing it on the other side. For a settings form, you will never notice. For a
data grid receiving high-frequency updates, you are now running a marshalling
pipeline inside your UI thread's critical path, and JavaScript garbage collection
enters your latency budget whether you invited it or not.

In `Native GUI` there is no second runtime. Your application and the widget model
are in the same process, in the same allocation domain, and `ui.set_text(...)` is a
direct call into the platform's own API — a Win32 message, a GTK property, an AppKit
selector. Chapter 26 puts numbers on the framework's own costs; the point here is
structural, not micro-optimized: **no serialization boundary exists to pay for.**

### 3. The platform is a guest in your app

A webview application renders text, handles IME, draws menus, and positions dialogs
according to browser rules — which approximate, but never equal, the host platform's
rules. Sometimes the difference is invisible. Sometimes it is the reason a user
notices your app "feels off": text selection highlights in the wrong shade, a
right-click menu misses the system's shadow, a font renders with slightly different
hinting than the control next to it in the same window.

There is a real cost, too: an embedded engine is a large security surface. You
inherit the browser's CVE feed and its patch cadence, whether or not your application
resembles a browser.

## The uncanny valley of custom renderers

If you reject the webview, the next tempting option is to draw everything yourself
with a GPU. egui and iced are fast, pure Rust, and free of engine processes. What they
cannot be is the operating system.

A custom-rendered button can look exactly like a native button — on one platform, in
one theme, at one DPI setting, on one OS version. Multiply those axes and the lookalike
strategy becomes a maintenance treadmill: you are reimplementing, in your framework,
all the visual behavior of three platforms — then tracking their every redesign.
Meanwhile the behaviors users never consciously notice are the ones that hurt most
when they are missing:

- **Accessibility.** A native control exposes itself to the OS accessibility tree —
  Narrator, NVDA, VoiceOver — through APIs the platform provides. A custom-drawn
  control must rebuild that bridge by hand, control family by control family, state
  by state. Some frameworks don't try.
- **Text input.** Selection, caret behavior, IME composition for CJK languages,
  dead keys, emoji pickers, accessibility of the text itself — native text controls
  have decades of edge-case fixes. Reimplementations start over from zero.
- **Platform conventions.** Menus, focus rings, tab order, dialog placement, window
  chrome: users navigate these by muscle memory. Violations produce the "uncanny
  valley" feeling without an obvious culprit.

To be fair: if you are building a game UI, a node graph, a DAW timeline, or a
visualization, custom rendering is not a compromise — it is the correct tool. The
uncanny valley is a problem for *ordinary application surfaces*: windows, forms,
lists, menus, dialogs. That is the surface `Native GUI` targets.

## What "native controls" means here

The library's claim is simple enough to fit in one sentence: **when you create a
`Button`, you get the platform's own button — not a drawing of one.**

| You create | Win32 lane builds | GTK4 lane builds | Cocoa lane builds |
|---|---|---|---|
| `WidgetKind::Button` | `HWND` with the `BUTTON` class | `gtk::Button` | `NSButton` |
| `WidgetKind::TextInput` | `EDIT` control | `gtk::Entry` | `NSTextField` (editable) |
| `WidgetKind::DataList` | `LISTBOX` | `gtk::ListBox` | `NSTableView` |
| `WidgetKind::Window` | `HWND` (custom class) | `gtk::ApplicationWindow` | `NSWindow` |

Everything downstream follows from that choice: the platform's theme applies
automatically; the platform's accessibility tree contains your controls; the
platform's IME, clipboard, and file dialogs are one call away; and when the platform
redesigns its look, your application inherits it for free.

[![Authored desktop composition featuring widget demonstrations](../../docs/screenshots/blog/desktop-composition.png)](../../docs/screenshots/blog/desktop-composition.png)

*Figure 1.3: An authored desktop composition featuring widget demonstrations (including SplitPane and Tabs demos with Win32-style framing) rather than an automated multi-platform application capture suite (blog/desktop-composition).*

The cost is equally structural, and this book does not hide it: **three toolkits
behave differently.** Not every control exists everywhere, per-control behavior
diverges in details, and the library's job is to manage that divergence on your
behalf. That is what the Backend contract and the parity system (Part III) are for.

## Where the alternatives win

A fair comparison needs the other column.

| Situation | Better choice than Native GUI |
|---|---|
| You already have a web application and want a shell | Tauri or Electron — your HTML is the product |
| Rich text layout with complex styling is the core of the UI | The web platform's text engine is superb; a webview may earn its cost |
| Your UI is a canvas: charts, games, node editors, timelines | Custom rendering (egui/iced) is designed for this |
| You need pixel-identical rendering across all platforms, by contract | A custom renderer guarantees it; native controls intentionally differ |
| You need a shipped, battle-tested ecosystem with a decade of examples | Established frameworks, native or not, remain the conservative choice |

None of those rows is a flaw in this project. They are the boundary of its claim, and
a claim without a boundary is marketing.

## What Native GUI promises

The promise the rest of this book examines, in exact terms:

1. **One shared model.** Your application code — widget graph, events, menus, layout,
   state — is written once against backend-agnostic types (`WidgetKind`, `UiEvent`,
   `Ui<B>`), with no `#[cfg]` per platform in application code. (`#[cfg]` is Rust's
   switch for compiling different code on different systems; you should not need it
   in app logic.)
2. **Real controls per lane.** Each backend honors the model with genuine platform
   controls: Win32, GTK4, Cocoa.
3. **A headless lane that is a first-class citizen.** The `Mock` backend implements
   the same contract in memory, so the widget tree and whole application flows can be
   tested in CI without a display server (the part of an OS that actually shows
   windows on a screen). This is the project's most unusual
   decision and, arguably, its most important: it turns "does this work on macOS?"
   from a hope into a matrix row.
4. **Explicit capability reporting.** When a lane cannot honor a request, the library
   returns `GuiError::UnsupportedCapability` or `GuiError::UnsupportedWidget` with a
   named capability. The rule is that a missing feature is reported, not silently
   skipped. A capability system (Chapters 22 and 28)
   extends this to features beyond the base contract.
5. **Evidence, not adjectives.** Test levels `L0–L4`, the platform test matrix
   (every cell is catalogued in Appendix C), screenshot manifests, and benchmarks
   are part of the repository's definition of done.

## The name of this book

The book is called *The Native Contract* because the library is, mechanically, a
contract. `crates/native-gui-core/src/ui.rs` declares a trait — `Backend` — whose methods are the promises a
platform implementation makes to your application: create this widget, set this
value, deliver these events, return these native handles. Each backend signs the same
contract; the test matrix checks who has actually kept which clause on which platform.

Reading the contract is the fastest way to understand everything else — and writing
it correctly, without silent lies, is the hardest engineering problem in the project.
Chapters 4 and 17 take it apart in detail.

## Summary

- Webview shells buy reach and pay in engine footprint, an IPC serialization
  boundary, and platform fidelity that is approximate by construction.
- Custom renderers buy control and pay in accessibility, text-input depth, and a
  permanent race to imitate three platforms' looks.
- Native controls make the OS responsible for looks, behavior, and assistive
  technology; the cost is that three toolkits diverge, which the Backend contract and
  parity system exist to manage.
- Measured on the reference host: 0.67 MiB binary and 16.34 MiB working set for a
  bare Win32 window, versus 6.70 MiB / 29.18 MiB for Tauri, 216.08 MiB / 105.12 MiB (315.36 MiB tree)
  for Electron, and larger numbers for egui and iced; regeneration instructions ship with the numbers.
- The promise has boundaries — deliberately different native looks across platforms
  and a younger ecosystem — and the book states them.
- The Mock lane plus the capability system are what make the native promise
  verifiable rather than aspirational.

## Try it

1. Read `docs/benchmarks/comparison.md` in the repository, then find the row for your
   development machine's OS. Identify which numbers are `not-run` and why.
2. If you have an Electron or Tauri app handy, launch it and observe the process
   in Task Manager or `htop` for thirty seconds. Note the working set. Then compare
   against the numbers above, keeping the harness caveats in mind.
3. Reproduce the native number for your platform:

```bash
cargo run --release --features windows-backend --example gui_widget_window   # Windows
cargo run --release --features gtk-backend --example gui_widget_window       # Linux
```

*Sources:* `docs/audits/the-webview-tax.md`, `docs/benchmarks/comparison.md`,
`docs/benchmarks/benchmark-results.md`, `README.md`.

**Next:** [Chapter 2 — The Rust GUI Landscape](ch-02-rust-gui-landscape.md) →
