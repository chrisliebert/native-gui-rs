---
title: "State of the Project: What Ships, What Doesn't, What's Next"
date: 2026-09-17
author: "Chris Liebert"
tags: [progress, roadmap]
summary: "An honest accounting of where native-gui-rs stands — measured in tests, benchmarks, and gaps."
---

Most cross-platform GUI libraries begin with an audacious promise: *"write once, run anywhere."* They promise that a single abstraction will render identical, native, fast interfaces across every desktop and mobile platform without compromise.

`native-gui-rs` was founded on a different premise: **a smaller, verifiable promise.**

Rather than chasing universal abstractions that paper over platform differences with simulated controls or bundled browser engines, this project asks: what is the minimal, sound contract required to drive genuine OS controls through idiomatic Rust? Where can platform behavior be legitimately normalized, and where must platform variance be exposed as a typed contract?

Today marks a major milestone for `native-gui-rs`. Following a formal academic dissertation re-examination and an intensive engineering sprint, we are publishing an honest state-of-the-project accounting. This is not marketing copy. It is an unvarnished technical audit of where the library stands today: what ships and works reliably, what is partial or experimental, what does not work yet, and what we are building next.

---

## By the Numbers

Every claim in this report is anchored in checked-in code, automated tests, and reproducible benchmarks:

| Metric | Value | Verification & Scope |
|---|---|---|
| **Source Code** | 39,457 lines of Rust | Across 29 source files in `src/` |
| **Widgets** | 30 `WidgetKind` variants | Complete enum in `src/widgets.rs` |
| **Backend Trait** | 80 methods, 13 subsystems | Core abstraction contract in `src/ui.rs` |
| **Events** | 45 `UiEvent` variants | Normalized event stream with typed payloads |
| **Tests** | 489 total | 253 core library tests + 236 example tests |
| **Win32 Native Tests** | 248 passing | Runtime tests against live Windows OS controls |
| **Examples** | 114 runnable `.rs` files | In `examples/` (widgets, patterns, and full apps) |
| **Technical Book** | 240 pages (71,964 words) | *The Native Contract*, across 50 content files |
| **Backlog** | 388 tracked items | 190 done (49% completed) in `docs/backlog.md` |
| **CI Matrix** | 6-lane matrix | Windows, Linux (Ubuntu/GTK4), macOS (Cocoa) × Mock/Native |

These figures reflect a desktop foundation where architectural growth is anchored in verification.

---

## What Works Well

### Win32 + GTK4 Native Parity

`native-gui-rs` uses compile-time backend polymorphism via `Ui<B: Backend>`. Application code drives a uniform API, while static dispatch routes calls directly to the platform backend without vtable overhead:

```rust
pub struct Ui<B: Backend> {
    backend: B,
    widgets: HashMap<WidgetId, WidgetSpec>,
    // ...
}
```

Today, **27 of our 30 widget kinds have achieved complete triple parity** across `MockBackend`, GTK4 on Linux, and Win32 on Windows. Standard controls—buttons, inputs, text areas, checkboxes, radios, sliders, spin boxes, progress bars, combo boxes, list views, tree views, data lists, data grids, split panes, group boxes, tabs, images, date pickers, link labels, and dialogs—all instantiate genuine OS controls, lay them out via the embedded Taffy flexbox engine, and translate host messages into normalized `UiEvent` streams.

The 3 newest widgets—`ColorDialog`, `FontDialog`, and `Toolbar`—landed shared contracts and initial implementations during the recent sprint and are in active hardening:
- `ColorDialog` (NPC-003): Portable RGBA selection with a 16-color custom palette contract.
- `FontDialog` (NPC-005): Structured font descriptor querying, point-size range clamping, and font effect toggles.
- `Toolbar` (NPC-007): Command tools, toggle tools, dropdown affordances, and separators.

To prevent capability drift, all widget property setters consult a centralized table: `WidgetProperty::supports(kind)` in `src/properties.rs`. If an application applies an inapplicable property—like a slider range on a button—the `Ui` facade intercepts the call and returns a typed `GuiError::IncompatibleProperty`. Unsupported platform capabilities return explicit `GuiError::UnsupportedCapability` errors rather than failing silently.

### Performance: Proving the PRD Budgets

A core goal of `native-gui-rs` is eliminating the resource overhead of webview shells and immediate-mode canvas renderers.

We maintain a Criterion benchmark suite (`benches/`) and an automated cross-framework harness (`scripts/benchmarks/run_comparison.ps1`). Every figure is measured directly on release builds with real OS controls:

| Framework / Implementation | Binary Size | Time-to-Window (median) | Private Commit (RAM) | Working Set RSS |
|---|---|---|---|---|
| **native-gui-rs (Win32)** | **0.67 MiB** | 415.4 ms | **2.44 MiB** | **16.84 MiB** |
| **Tauri 2 (WebView2)** | 6.68 MiB | 391.3 ms | ~15.0 MiB | 29.64 MiB |
| **iced 0.13 (wgpu + tiny-skia)**| 8.88 MiB | 1222.0 ms | ~48.0 MiB | 129.71 MiB |
| **egui 0.32 (eframe glow)** | 3.67 MiB | 738.8 ms | ~22.0 MiB | 65.58 MiB |

- **Binary size:** At **0.67 MiB**, a standalone `native-gui-rs` executable is **10× smaller than Tauri** and **13× smaller than iced**. It embeds no Chromium runtime, Node processes, or bundled web assets.
- **Memory disambiguation:** We report both *Private Commit* (heap and unshared memory) and *Working Set RSS* (total mapped pages, including shared OS DLLs like `user32.dll`). Comparing private commit to another tool's working set is misleading. At **2.44 MiB private commit**, `native-gui-rs` uses **6× less private memory than Tauri** and **20× less than iced**.
- **PRD budgets:** Our PRD (`prd.md`) mandates widget mutations < 100 µs on 10,000 nodes. In Criterion benchmarks under `MockBackend`, `set_text` takes **77–103 ns** and `set_background_color` takes **26–41 ns** (~1,000× margin). Event poll dispatch takes **60–93 ns**, well within the 1 ms budget.

### Testing: Mock-First Methodology and Hard-Won Lessons

GUI code is notoriously difficult to test reliably in CI. `native-gui-rs` relies on a **Mock-First** architecture centered on `MockBackend`.

`MockBackend` is the project's **semantic oracle**. Implementing all 80 `Backend` methods, it maintains an in-memory widget hierarchy, records layout reflows, and provides deterministic event injection. Developers test complex multi-window workflows, tab cycling, focus traversal, and background tasks in headless unit tests that run in milliseconds without a display server.

Two lessons shaped our testing discipline:

#### The B-056 Lesson: Example Tests in CI
During development of the WYSIWYG editor case study, four tests in the example modules were broken, yet local `cargo test` runs and CI were completely green. Plain `cargo test` does not compile or run tests inside example targets (`examples/`). The failures went unnoticed until someone ran `cargo test --example mock_wysiwyg_editor`.

The project converted this lesson into policy:
1. CI lanes now run `cargo test --examples` across all 93 testable targets (236 active example tests).
2. The pitfall was cataloged in Chapter 27 of our book (*Pitfalls Field Guide*, Entry #18).
3. Every backtest in the repository explicitly states which verification gate detects it.

#### Win32 Test Serialization (B-330)
As the Win32 native test suite reached 248 tests, parallel test execution caused intermittent focus flakes (e.g., in `focus_moves_between_standard_controls_and_reports_events`). Win32 message queues and window focus are bound to the OS thread and desktop station; concurrent test worker threads stole focus from one another mid-assertion.

Rather than slowing headless suites with a global `--test-threads=1`, we introduced a module-wide synchronization guard in `src/backend/windows_win32.rs`:

```rust
fn native_test_guard() -> std::sync::MutexGuard<'static, ()> {
    static GUARD: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    GUARD
        .get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
```

Every native Win32 runtime test acquires `let _guard = native_test_guard();` at entry. This serializes access to the Win32 window station while allowing headless Mock tests to execute in parallel. Today, all **248 Win32 native tests pass deterministically** (0 failures, 0 ignored).

### The Book: A Living Specification

Alongside the code, we maintain *The Native Contract*, a 240-page technical book (71,964 words across 50 content files in `book/`). It details architectural decisions, pitfall guides, and complete case studies (a file manager, photo viewer, and visual UI designer).

The manuscript is tested by automated tooling:
- `scripts/check_book.py` verifies cross-references, image links, table structures, and page metrics.
- `scripts/check_book_samples.py` validates all 108 code listings against repository code.
- `book/meta/SOURCES.md` maps chapters to source files, flagging chapters for updates whenever underlying code changes.

After 32 editorial passes, a systematic audit of all 50 files found only 8 minor issues across the entire manuscript—all immediately cataloged in the backlog (B-402 through B-409).

### Safety: Zero Unsafe in Core Code

Through a 50% codebase expansion (reaching 39,457 lines of Rust), our safety boundary held firm:
- **Core Library (`src/` excluding backends): 0 `unsafe` blocks.** Shared models, layout engines, async channels, event pipelines, property grids, themes, and mock backends are 100% safe Rust.
- **Quarantine Boundary:** Unsafe code is strictly quarantined to platform FFI modules (`windows_win32.rs`, `linux_gtk.rs`, `cocoa_macos.rs`). Unsafe FFI bugs cannot corrupt safe widget trees or event queues above the trait seam.
- **Production `unwrap()` Calls: Exactly 2.** One resides in an infallible Taffy layout calculation, and one in a GTK model data callback. All other paths use typed `GuiResult<T>` error propagation.

---

## What Doesn't Work Yet

An honest accounting requires stating where the library falls short of a general-purpose release:

### 1. Cocoa Backend Maturity (B-150, B-152)
While the macOS Cocoa backend (`src/backend/cocoa_macos.rs`, 4,243 lines) compiles and passes Level 0 CI checks, **it is not at functional parity with Win32 and GTK4.** The implementation currently relies on legacy `objc` and `cocoa` crates. Migrating to modern `objc2` and `objc2-app-kit` (tracked in B-150 and B-152) is the prerequisite for complete native event handling, menus, and controls on macOS. Cocoa remains explicitly marked *"in development."*

### 2. Mobile Platforms (Explicitly Post-Desktop v2+)
We frequently receive questions about iOS and Android. Our position is clear: **mobile is a v2+ concern.** Mobile platforms have fundamentally different lifecycles, touch models, soft keyboards, and permission systems. Attempting to support mobile before desktop parity is complete would dilute engineering focus. Desktop Windows, Linux, and macOS come first.

### 3. Visual Regression Golden-Image Diffing (B-329)
Our screenshot capture pipeline (`scripts/capture_gui_widget_screenshots.sh`) reliably captures automated screenshots under Xvfb and Win32, verified via `scripts/verify_screenshot_manifest.sh`. However, **automated pixel-diff comparison against blessed golden baselines has not yet shipped.** The capture pipeline exists, but the diff pipeline is tracked under B-329 and IRB-003. Screenshot verification currently remains a semi-automated review process.

### 4. Assistive Technology Runtime Verification (B-332, B-333)
Compile-time accessibility mapping is complete: all 30 `WidgetKind` variants map to an `AccessibleRole` in `src/access.rs`, bridged to Win32 COM `IAccessible` and GTK AT-SPI. However, **runtime testing with live screen readers (NVDA on Windows, Orca on Linux, VoiceOver on macOS) has not been performed.** The accessibility trees are structurally complete, but real assistive technology verification remains tracked under B-332 and B-333.

### 5. PropertyGrid Native Inline Editors (B-074–B-076)
Our advanced-controls program introduced `src/properties.rs` (2,764 lines), providing a typed property arena, two-phase transactional editing, validation rules, and a Win32 hosting substrate spike. However, the complete suite of **in-place native editing controls** (embedded text inputs, color pickers, dropdowns, and modal triggers inside cells) is still under active development under B-074 through B-076.

### 6. Book Target Page Deficit
While *The Native Contract* spans 240 pages across 35 complete chapters, our long-term plan targets a 523-page comprehensive reference manual. The current 46% completion rate represents a **gap in depth, not coverage**—the remaining pages will provide deeper platform FFI internals, profiler traces, and migration case studies.

---

## What's Next: Near-Term Priorities

Our immediate roadmap focuses on specific architectural debts:

1. **Spec-Based Widget Creation (B-400):** Currently, widgets are created via `ui.create(kind, text)` followed by setter calls. However, certain OS capabilities *must exist at window creation time*—such as Win32 vertical toolbars requiring `CCS_VERT` during `CreateWindowExW`. B-400 introduces `Ui::create_from_spec` to instantiate widgets with their full `WidgetSpec` atomically.
2. **`TaskCommand` Collection Updates (B-401):** Background worker threads communicate with the UI via `UiProxy`. Currently, `TaskCommand` lacks collection payloads, forcing background workers (like filesystem watchers) to serialize data into strings for `TextArea`. B-401 adds `SetDataListItems` and `SetDataGridRows` commands.
3. **Win32 Backend Modular Refactor Planning (B-415):** At 12,325 lines, `src/backend/windows_win32.rs` is approaching the threshold where a single file strains comprehension. We are planning a modular decomposition (`win32/controls.rs`, `win32/menus.rs`, `win32/accessibility.rs`) before the file crosses 15,000 lines.
4. **Book Editorial Maintenance (B-402–B-409):** Resolving the 8 findings from the full book review, including synchronizing `WidgetKind` variant counts across Chapters 5 and 17, correcting code sample provenance in Chapter 3, and updating Appendix A.
5. **Backend Trait Method-Group Index (B-414):** Documenting the 80 methods across the 13 functional subsystems in trait doc comments and Chapter 17 to lower the onboarding barrier for new backend contributors.

---

## How to Evaluate native-gui-rs

If you are evaluating GUI libraries for your next Rust desktop application, we encourage you not to take our word for it—and certainly not to rely on marketing claims.

Evaluate `native-gui-rs` through its concrete verification artifacts:

1. **Inspect the Testing Matrix:** Read [`docs/testing-matrix.md`](../../docs/testing-matrix.md) to review our L0 through L4 verification taxonomy across all platforms.
2. **Review the Benchmarks:** Examine [`docs/benchmarks/comparison.md`](../../docs/benchmarks/comparison.md) and [`docs/benchmark-results.md`](../../docs/benchmark-results.md) for hardware protocols, reproduction commands, and memory disambiguation.
3. **Read the Architecture:** Browse [*The Native Contract*](../../book/README.md) to inspect our design decisions, error handling conventions, and platform boundary contracts.
4. **Try the Starter Template:** Clone the repository and inspect `starter-template/`, which demonstrates the minimal setup required for a production binary.

To verify the library on your own machine:

```bash
# Clone the repository
git clone https://github.com/chrisliebert/native-gui-rs.git
cd native-gui-rs

# Run all 253 headless core library tests (completes in seconds)
cargo test

# Run example-target integration test suites
cargo test --examples

# Run a native Win32 button control example (on Windows)
cargo run --features windows-backend --example gui_widget_button

# Run the complete controls laboratory
cargo run --features windows-backend --example gui_controls_lab
```

The best way to evaluate `native-gui-rs` is to run its tests, inspect its memory footprint in Task Manager or `ps`, read its error messages, and try to break its contracts. We have built this project to be verified, not merely believed.
