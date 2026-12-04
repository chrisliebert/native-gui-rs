---
title: "State of the Project: What Ships, What Doesn't, What's Next"
date: 2026-09-17
author: "Chris Liebert"
tags: [progress, roadmap]
summary: "A plain accounting of where Native GUI stands — measured in tests, benchmarks, and gaps."
---

Most cross-platform GUI libraries begin with an audacious promise: *"write once, run anywhere."* They claim a single abstraction will render identical, native, fast interfaces across desktop platforms without compromise.

`native-gui` was founded on a different premise: **a smaller, verifiable promise.**

Rather than chasing universal abstractions that paper over platform differences with simulated controls or bundled browser engines, this project asks: what is the minimal, sound contract required to drive genuine OS controls through idiomatic Rust? Where can platform behavior be legitimately normalized, and where must platform variance be exposed as a typed contract?

Today marks a major milestone for `native-gui`. We are publishing an unvarnished state-of-the-project accounting: what ships and works reliably, what is partial, what does not work yet, and what we are building next.

---

## By the Numbers

> **Note (2026-11-30):** the benchmark figures in this post come from the September 2026 harness and are kept as they were published. Current numbers are in [BENCHMARKS.md](../../BENCHMARKS.md): a bare window shows its real controls 12.5 ms after launch on Windows x64 (14.1 ms on ARM64) with an 11.78 MiB working set and a 1.19 MiB exe. On macOS the same measurement is 137.9 ms, against a Floor.app floor of 128.4 ms (126.9 ms for the plain floor without the profile probe). On Linux, native-gui is 102.4 ms and Tauri's blank window is 68.1 ms; with `NATIVE_GUI_GTK_RENDERER=software` (a runtime choice, not a build flag; the GPU renderer stays the default) native-gui is 21.2 ms.

Every claim in this report is anchored in checked-in code, automated tests, and reproducible benchmarks:

| Metric | Value | Verification & Scope |
|---|---|---|
| **Source Code** | ~170,000 lines of Rust | Across production crates in `crates/` (over 300,000 across workspace) |
| **Widgets** | 34 `WidgetKind` variants | Complete enum in `crates/native-gui-core/src/widgets.rs` |
| **Backend Trait** | 162 items, 17 subsystems | 160 methods + 1 supertrait fn + 1 assoc type in `crates/native-gui-core/src/ui.rs` |
| **Events** | 63 `UiEvent` variants | Normalized event stream with typed payloads in `crates/native-gui-core/src/events.rs` |
| **Examples** | 153 runnable `.rs` files | In `apps/native-gui-examples/examples/` (widgets, patterns, and full apps) |
| **Documentation** | Guides & API contracts | `docs/reference/` architecture invariants, widget reference, and recipes |
| **Backlog** | 1,400+ tracked items | 1,393+ completed in archive, actively triaged in the internal backlog |
| **CI Matrix** | 6-lane core matrix | Windows (Win32), Linux (GTK4), macOS (Cocoa) × Mock/Native + Web & TUI |

These figures reflect a desktop foundation where architectural growth is strictly anchored in verification.

---

## What Works Well

### Win32 + GTK4 + Cocoa Native Parity

`native-gui` uses compile-time backend polymorphism via `Ui<B: Backend>`. Application code drives a uniform API, while static dispatch routes calls directly to the platform backend without vtable overhead:

```rust
pub struct Ui<B: Backend> {
    backend: B,
    widgets: HashMap<WidgetId, WidgetSpec>,
    // ...
}
```

Today, **all 34 widget kinds** are in the shared model and mapped on the primary desktop backends (with documented capability gaps: Cocoa has no Vulkan surface, and Win32 and GTK have no Metal surface):
- **Windows (Win32):** Real Win32 controls instantiated via `windows-rs` (`HWND` styled by `uxtheme.dll`).
- **Linux (GTK4):** Real GTK4 controls managed via `gtk4-rs` (`GtkWidget` styled by system CSS).
- **macOS (Cocoa):** Real AppKit controls via modern `objc2` (`NSWindow`, `NSButton`, `NSTextField`, `NSView`) with Apple Silicon runtime verification and native contract suites (`crates/native-gui/tests/cocoa_contracts.rs`).
- **Web & TUI:** WebAssembly DOM elements via `native-gui-web` and terminal ANSI cell grids via `native-gui-tui`.
- **Mock:** Zero-dependency headless testing oracle via `native-gui-mock`.

Standard controls—from buttons, text inputs, and combo boxes to data grids, tree views, tabs, split panes, and dialogs—instantiate genuine OS controls, lay them out via the shared layout engine, and bridge host messages into normalized `UiEvent` streams. Rich pickers and command surfaces are fully operational:
- `ColorDialog`: Portable RGBA selection with live preview, color selection events, and native Win32 (`ChooseColorW`), GTK4 (`gtk::ColorDialog`), and Cocoa (`NSColorPanel`) dialogs.
- `FontDialog`: Font descriptor querying, clamped point-size ranges, effects, and native Win32 (`ChooseFontW`), GTK4 (`gtk::FontDialog`), and Cocoa (`NSFontPanel`) dialogs.
- `Toolbar`: Stable tool identifiers, toggle states, exclusive tool groups, dropdowns, and native Win32/GTK4 compositions.
- `Calendar`, `RichText`, and `MultiSelect`: Integrated across the shared model and backends.

To prevent capability drift, all widget property setters consult a centralized table: `WidgetProperty::applicable_kinds()` in `crates/native-gui-core/src/widgets.rs`. Applying an inapplicable property (such as setting a slider range on a push button) is intercepted by `Ui` and returned as a typed `GuiError::UnsupportedWidget`. Unsupported platform capabilities return explicit `GuiError::UnsupportedCapability` errors rather than failing silently.

### Performance: Proving the PRD Budgets

A core motivation for `native-gui` is eliminating the resource overhead of webview shells and immediate-mode canvas renderers.

We maintain a Criterion benchmark suite (`crates/native-gui/benches/`) and an automated cross-framework harness (`scripts/benchmarks/run_comparison.ps1`). Every figure is measured directly on release builds with real OS controls:

| Framework / Implementation | Binary Size | Time-to-Window (median) | Private Commit (RAM) | Working Set RSS |
|---|---|---|---|---|
| **native-gui (Win32)** | **0.67 MiB** (~0.85 MB `release-small`) | 415.4 ms | **2.44 MiB** | **16.84 MiB** |
| **Tauri 2 (WebView2)** | 6.68 MiB | 391.3 ms | ~15.0 MiB | 29.64 MiB |
| **iced 0.13 (wgpu + tiny-skia)**| 8.88 MiB | 1222.0 ms | ~48.0 MiB | 129.71 MiB |
| **egui 0.32 (eframe glow)** | 3.67 MiB | 738.8 ms | ~22.0 MiB | 65.58 MiB |

- **Binary footprint:** At **~0.85–0.90 MB** stripped (`release-small`), our standalone executable is **roughly ten times smaller than Tauri** and **thirteen times smaller than iced**, embedding no Chromium runtime or web bundles.
- **Memory disambiguation:** We distinguish *Private Commit* (heap and unshared allocations) from *Working Set RSS* (total mapped pages including shared OS DLLs). At **2.44 MiB private commit**, `native-gui` uses **6× less private memory than Tauri** and **20× less than iced**.
- **PRD budgets:** Our PRD (`docs/prds/prd-core.md`) mandates widget mutations < 100 µs on 10,000 nodes. In Criterion benchmarks under `MockBackend`, `set_text` executes in **77–103 ns** and `set_background_color` in **26–41 ns** (~1,000× margin). Event poll dispatch takes **60–93 ns** (< 1 ms budget).

### Testing: Mock-First Methodology and Hard-Won Lessons

GUI code is notoriously fragile in CI. `native-gui` relies on a **Mock-First** architecture centered on `MockBackend`.

`MockBackend` is the project's **semantic oracle**. Implementing all 162 items of the `Backend` contract, it maintains an in-memory widget hierarchy, records layout reflows, and provides deterministic event injection. Developers test complex multi-window workflows, tab cycling, focus traversal, and background tasks in headless unit tests running in milliseconds without a display server.

Key testing policies:
1. **Example tests in CI:** CI lanes run `cargo test -p native-gui-examples --examples` across example walkthrough targets, ensuring full scenario coverage is continuously verified.
2. **Win32 test serialization:** To eliminate window station collisions during parallel test execution, native Win32 tests acquire a module-wide synchronization guard (`native_test_guard`), allowing headless tests to run in parallel while Win32 native tests run deterministically.
3. **Automated visual regression diffing:** Visual regression baselines and CI enforcement are active. `scripts/visual_regression.py` enforces 64-bit pHash-DCT and exact dimension baselines in CI against committed PNG baselines.

### The Architectural Documentation

Alongside the code, the repository maintains architecture invariants (`docs/reference/architecture.md`), decision records, pitfall guides, and complete example applications (a file manager, photo viewer, paint application, CSV editor, and visual UI designer).

### Safety: Strict FFI Quarantine

Through extensive codebase expansion, our safety boundary has held firm:
- **Core Library (`crates/native-gui-core/src/`):** The widget graph, flexbox layout engine, async task proxy, event pipelines, property grids, themes, and mock backend are safe Rust. Two bounded `unsafe` blocks are isolated strictly within `window_handle.rs` for `raw-window-handle` interop, guarded by explicit compile-time `SAFETY:` justifications.
- **Quarantine Boundary:** Platform-specific unsafe FFI is quarantined to platform backend crates (`crates/native-gui-win32`, `crates/native-gui-gtk`, `crates/native-gui-cocoa`). Unsafe FFI defects cannot corrupt safe widget trees or event queues above the trait seam.
- **Error Propagation:** All public mutating APIs return typed `GuiResult<T>` errors, refusing invalid states deterministically.

---

## What Doesn't Work Yet: Known Boundaries

A useful accounting has to state where the library has deliberate boundaries and active roadmap work:

### 1. Assistive Technology Daemon CI Verification
Compile-time accessibility mapping is complete: all 34 `WidgetKind` variants map to an `AccessibleRole` in `crates/native-gui-core/src/access.rs`, bridged to Win32 COM `IAccessible` / UI Automation, GTK AT-SPI2, and macOS NSAccessibility. However, **automated end-to-end testing with active third-party screen reader daemons (NVDA on Windows, Orca on Linux, VoiceOver on macOS) inside headless CI runners remains in active development.** Real assistive technology verification is still open.

### 2. PropertyGrid Native Inline Editors
Our advanced-controls program introduced `crates/native-gui-core/src/properties.rs`, providing a typed property arena, two-phase transactional editing, validation rules, and hosting substrates. The complete suite of **in-place native editing controls** (embedded text inputs, color swatches, dropdowns, and modal triggers inside cells) is on the roadmap.

### 3. StyledText & Syntax Highlighting
A code editor control with line numbers, gutter annotations, and syntax highlighting hooks is planned as part of the advanced-controls roadmap.

### 4. Optional Embedded WebView Integration
An opt-in webview container for hybrid scenarios (such as rendering external HTML documentation or OAuth login flows) without forcing the rest of the application into a web runtime.

---

## How to Evaluate native-gui

If you are evaluating GUI libraries for your next Rust desktop application, do not take our word for it, and do not rely on marketing claims.

Evaluate `native-gui` through its concrete verification artifacts:

1. **Inspect the Testing Matrix:** Read [`docs/quality/testing-matrix.md`](../../docs/quality/testing-matrix.md) to review our L0 through L4 verification taxonomy across all platforms.
2. **Review the Benchmarks:** Examine [`docs/benchmarks/comparison.md`](../../docs/benchmarks/comparison.md) and [`docs/benchmarks/benchmark-results.md`](../../docs/benchmarks/benchmark-results.md) for hardware protocols, reproduction commands, and memory disambiguation.
3. **Read the Architecture:** Browse [`docs/reference/architecture.md`](../../docs/reference/architecture.md) to inspect our design decisions, error handling conventions, and platform boundary contracts.
4. **Try the Starter Template:** Clone the repository and inspect `starter-template/`, which demonstrates the minimal setup required for a production binary.

To verify the library on your own machine:

```bash
# Clone the repository
git clone https://github.com/chrisliebert/native-gui-rs.git
cd native-gui-rs

# Run headless tests across core and mock (completes in seconds)
cargo test

# Run example-target integration test suites
cargo test -p native-gui-examples --examples

# Run a native Win32 button control example (on Windows)
cargo run -p native-gui-examples --example gui_widget_button --features windows-backend

# Run a native GTK4 button control example (on Linux)
cargo run -p native-gui-examples --example gui_widget_button --features gtk-backend

# Run a native Cocoa button control example (on macOS)
cargo run -p native-gui-examples --example gui_widget_button --features cocoa-backend

# Run the complete controls laboratory
cargo run -p native-gui-examples --example gui_controls_lab --features windows-backend
```

The best way to evaluate `native-gui` is to run its tests, inspect its memory footprint in Task Manager or `ps`, read its error messages, and try to break its contracts. We have built this project to be verified, not merely believed.
