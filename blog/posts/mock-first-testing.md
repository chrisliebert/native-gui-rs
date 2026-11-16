---
title: "Mock-First Testing: A Headless Oracle for Native GUIs"
date: 2026-09-17
author: "Chris Liebert"
tags: [testing, deep-dive]
summary: "How a zero-dependency headless backend makes native GUI applications testable in CI without a display server."
---

## The Problem with Testing Native GUIs

Native GUI testing has historically forced software teams into an uncomfortable dilemma: maintain a slow, brittle testing harness that depends on real display servers and window managers, or abandon automated testing for the user interface entirely. Most projects choose the latter. As a result, the GUI layer is routinely the least-tested, most regression-prone code in a native application.

The mechanical reasons for this neglect are well understood. Traditional GUI test suites require an active desktop session. On Linux, that means provisioning an X11 server or fighting Wayland headless protocols. On Windows, tests must run inside an interactive desktop station that permits window message dispatching without colliding over keyboard focus. On macOS, code interacting with AppKit must run on the main thread and connect to WindowServer. When tests run inside continuous integration (CI) runners, developers are forced to orchestrate headless display wrappers like `xvfb-run`, deal with DISPLAY authorization cookies, manage window manager race conditions, and tolerate mysterious timeouts caused by desktop state changes.

When teams do attempt automated assertions against native controls, they frequently resort to pixel-level screenshot diffing or coordinate-based synthetic clicks. These tests are notoriously fragile. A one-pixel antialiasing shift in a system font rasterizer, an updated theme palette in an OS patch release, or an altered default margin breaks builds without exposing a genuine defect in application logic. When tests are flaky, slow, and expensive to maintain, engineers stop writing them. Business logic gets tested in isolation, while the code that constructs the widget hierarchy, manages state transitions, routes menu accelerators, and coordinates modal dialogues goes unverified until someone clicks through a release binary.

## MockBackend as Semantic Oracle

In `native-gui`, we chose a different architectural foundation: headless verification is not an afterthought, an optional external mock crate, or a test harness bolted on top of native OS controls. It is a first-class, zero-dependency implementation of our core `Backend` trait: `MockBackend`.

The `Backend` trait defines the contract between the platform-agnostic `Ui<B>` facade and the underlying windowing environment. It encompasses 160 items (158 methods, 1 inherited supertrait method, and 1 associated type) organized across 17 functional subsystems covering widget lifecycle, container hierarchies, property mutations, window geometry, menu bars, clipboard operations, dialog invocations, input event polling, and E2E adapters. The Win32 backend on Windows, the GTK4 backend on Linux, and the Cocoa backend on macOS implement this trait. `MockBackend` implements the exact same trait. Crucially, `MockBackend` is **always compiled** into the crate without feature flags. When you run `cargo test` on a clean checkout with default features, your test suite exercises a complete, functional backend implementation—not a hollow stub.

Instead of translating calls into platform FFI handles (`HWND` on Windows or `GtkWidget*` on Linux), `MockBackend` maintains internal state purely through standard Rust data structures:

* **Spec store (`created`):** Every invocation of `create_widget` or any `set_*` setter mutates an in-memory `HashMap<WidgetId, WidgetSpec>`. A `WidgetSpec` mirrors the full logical specification of a control—its `WidgetKind`, text, geometry, enabled flag, parent ID, accessibility attributes, and specialized state such as slider ranges or table items.
* **Shown set (`shown`):** A `Vec<WidgetId>` tracking every widget that has been made visible through `ui.show()`. Tests inspect `backend().shown` to confirm presentation states without inspecting platform window visibility flags.
* **Event queue (`events`):** A FIFO `VecDeque<UiEvent>` storing pending input events. Tests push synthetic events directly into this queue, and `Ui::dispatch_events` drains them through the exact same dispatch pipeline used in production.
* **Feature recording:** Interactions that do not map to tangible widget hierarchy changes are preserved in structured registries. Modal dialog invocations (`show_confirm_dialog`) record correlation tokens, titles, and messages in `confirm_requests`. Context menu attachments are recorded in `context_menus: HashMap<WidgetId, MenuId>`. Window close interception flags are preserved in `close_guards`.
* **Sandboxed data directory:** `MockBackend::data_dir()` returns `std::env::temp_dir()`. Any application feature relying on configuration directories or disk persistence can write and read cleanly isolated files during CI runs without altering developer home directories or requiring filesystem mocks.

We treat `MockBackend` as the **semantic oracle** of the library: when platform backends disagree on edge-case behavior, the `MockBackend` test suite defines the normative specification. If a platform backend deviates from the behavior observed on `MockBackend`, the platform backend contains a bug. By isolating logical contract verification from operating system quirks, `MockBackend` proves widget tree composition, validation guards, and application state machines in microseconds.

## The Three Test Levels

To maintain rigorous quality across 34 widget kinds and multiple operating systems, `native-gui` organizes its test suite into three structured tiers.

### L1 — Unit Tests

Level 1 tests reside in inline `#[cfg(test)]` modules throughout `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, and related modules. These tests execute directly against `MockBackend::default()` to verify property validation, boundary conditions, and typed error handling.

A key discipline of L1 tests is that they perform double duty: they verify both the happy path and the typed rejection path. Because `native-gui` guards its setters at runtime against incompatible `WidgetKind` variants, every setter must reject mismatched widgets with a descriptive `GuiError::UnsupportedWidget`:

```rust
#[test]
fn slider_range_rejects_label() {
    let mut ui = Ui::new(MockBackend::default());
    let label = ui.create(WidgetKind::Label, Some("hello")).unwrap();
    let result = ui.set_range(label, 0.0, 100.0);
    assert!(matches!(result, Err(GuiError::UnsupportedWidget { .. })));
}
```

These validation rules are not hand-coded in individual setter methods. Instead, they are derived from a single source of truth: the `WidgetProperty` table in `crates/native-gui-core/src/widgets.rs`. An automated property-matrix test runs every setter against every widget kind across all 59 properties, guaranteeing that no setter silently accepts an invalid control or returns an untyped error.

### L2 — Functional Flow Tests

Level 2 tests, located in `crates/native-gui/tests/functional_flow.rs`, construct non-trivial multi-widget trees and execute realistic lifecycle workflows: `create → attach → show → set_* → poll_event`. These tests ensure that parent-child attachments update reciprocal references, visibility changes propagate correctly, accessibility trees remain consistent, and event listeners trigger in the correct sequence.

The cornerstone of the L2 suite is the canary test `functional_all_widget_kinds_create_attach_show`:

```rust
#[test]
fn functional_all_widget_kinds_create_attach_show() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Matrix")).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, root).unwrap();

    // `ALL_KINDS` is the shared kind list; it must enumerate every
    // variant, so a new kind lands here and in the guard matrix at once.
    for &kind in ALL_KINDS {
        let id = ui.create(kind, Some("matrix")).unwrap();
        assert_eq!(ui.widget(id).map(|spec| spec.kind), Some(kind));
        if kind != WidgetKind::Window {
            ui.attach(root, id).unwrap();
            assert_eq!(ui.widget(id).and_then(|spec| spec.parent), Some(root));
        }
    }

    ui.show(window).unwrap();
    assert_eq!(ui.backend().shown, vec![window]);
    // One `window`, one `root` container, plus every kind created in the loop.
    assert_eq!(ui.widget_count(), ALL_KINDS.len() + 2);
}
```

This canary test explicitly loops over the `ALL_KINDS` array containing all 34 `WidgetKind` variants. If an engineer adds a new variant to `WidgetKind` (such as `Calendar` or `RichText`) without updating the array and implementing creation, attachment, and presentation semantics, the test suite immediately fails. The canary enforces honesty at compile time and CI time.

### L3 — Application Walkthroughs

The third testing level verifies full application scenarios. In `native-gui`, substantial examples are structured with a clean separation: the application state machine lives in an extracted core module (such as `apps/native-gui-examples/examples/common/text_editor_core.rs`), while the GUI frontend is implemented twice:
1. A graphical binary (e.g., `apps/native-gui-examples/examples/gui_text_editor.rs`) targeting the native OS backend.
2. A headless walkthrough binary (e.g., `apps/native-gui-examples/examples/mock_text_editor.rs`) running on `MockBackend`.

The headless walkthrough exercises the identical application core and widget routing as the graphical binary. It simulates real user workflows—creating documents, typing text bursts, triggering find-and-replace, testing bounded undo/redo history, and validating recent-file lists:

```
[pass] new document is empty and clean
[pass] typing marks document dirty
[pass] undo restores previous document state
[pass] find matches target query with wrap-around
[pass] recent files list updates atomically and deduplicates
```

If any scenario check fails, the walkthrough outputs a diagnostic line and exits with a non-zero process code. Because these walkthroughs depend only on `MockBackend`, `cargo test -p native-gui-examples --examples` executes dozens of complete, multi-step application scenarios in CI without touching a display driver.

## Event Injection and Dispatch Invariants

A common flaw in GUI mock libraries is simulating events by invoking callbacks directly. Bypassing the framework's runtime message loop invalidates the test: it fails to verify event deduplication, layout invalidation, task coordination, or re-entrancy protection.

In `native-gui`, tests inject events by pushing them into `MockBackend`'s internal FIFO queue:

```rust
let mut backend = MockBackend::default();
backend.push_event(UiEvent::Clicked { widget_id: button });
let mut ui = Ui::new(backend);

let mut seen = Vec::new();
ui.dispatch_events(|event| seen.push(event.clone())).unwrap();
assert_eq!(seen.len(), 1);
```

When `ui.dispatch_events()` or `ui.poll_event()` runs, injected events pass through the exact same five-stage dispatch pipeline that governs live OS events:

1. **Background task commands are drained:** Messages posted from worker threads via `UiProxy` are applied first. This guarantees that asynchronous background results never lose a race against the user action that prompted them.
2. **Layout recomputes:** If a window resize occurred and a layout root is configured, geometry calculations run before handlers inspect the tree.
3. **Focus bookkeeping synchronizes:** The internal focus model updates in response to `UiEvent::FocusChanged`.
4. **Registered lifecycle callbacks execute:** Handlers registered via `Ui::on_window_close`, `on_window_resize`, and `on_menu_item_selected` run in registration order.
5. **Application handlers execute:** The user's closure or `App::update` method receives the event.

To ensure multi-threaded testing behaves realistically, `MockBackend` includes a synchronization wake hook backed by an `Arc<(Mutex<()>, Condvar)>`. When a worker thread posts a command via `UiProxy`, `MockBackend` notifies the condition variable immediately. Calls to `ui.wait_event()` unpark synchronously without polling loops, arbitrary sleeps, or thread timing jitter.

## What Mock Proves — and What It Doesn't

A credible testing methodology requires an honest assessment of its boundaries. `MockBackend` is an architectural lever, not magic.

**What Mock proves:**
* **Widget tree integrity:** Parent-child associations, widget counts, attachment cycles, and disposal cascades.
* **Contract and guard correctness:** Verification that property setters validate argument domains, enforce bounds, and reject incompatible widget kinds across all 59 properties.
* **Event routing and pipeline order:** FIFO ordering, background task drain precedence, callback ordering, and menu accelerator delivery.
* **Application state machines:** Complex business logic, document dirty tracking, multi-phase transactional editing, and undo stacks.
* **Failure contracts:** Typed error propagation across all API boundaries.

**What Mock cannot prove:**
* **Native platform rendering:** Whether Win32's `CreateWindowExW` succeeded, whether GTK's CSS engine applied correct padding, or whether Cocoa's `NSView` hierarchy rendered cleanly.
* **Platform-specific input mechanics:** OS-level IME composition candidate windows, platform accelerator interception nuances (such as Windows Alt-key menu navigation), or shell file drag-and-drop protocols.
* **Visual layout and font metrics:** Text wrapping boundaries, DPI scaling behavior, system font fallback, and subpixel antialiasing.
* **OS focus styling:** Whether the window manager actively drew native focus rings or handled window activation signals.

Because Mock cannot verify visual pixels or platform FFI mechanics, the project maintains additional verification layers: Level 3 native smoke runs (launching real executables under automated harness scripts) and Level 4 screenshot tests (capturing framebuffers and running automated visual regression diffing via `scripts/visual_regression.py` against blessed golden baselines). Mock provides the semantic guarantee; native lanes verify the platform contract.

## The Continuous Integration Matrix

The practical payoff of this testing architecture is reflected in the project's continuous integration matrix:

| Lane | Platform | Backend | Scope |
|---|---|---|---|
| `mock-ubuntu` | Ubuntu Latest | Mock | L1 unit tests, L2 functional flows, Criterion benchmark smoke, DX metric checks |
| `mock-windows` | Windows Latest | Mock | Headless cross-verification of core library and example suites |
| `mock-macos` | macOS Latest | Mock | Headless cross-verification on Apple hardware |
| `gtk-ubuntu` | Ubuntu Latest | GTK4 | L1–L4 native tests, L3 headless smoke under `xvfb-run`, L4 screenshot capture with automated visual regression diffing |
| `win32-windows` | Windows Latest | Win32 | L1–L3 native tests with `native_test_guard` serialization, example smoke |
| `cocoa-macos` | macOS Latest | Cocoa | L0–L2 native compilation, headless unit/bridge suite, native AppKit contracts (`cocoa_contracts.rs`), and live Apple Silicon runtime verification |

Because the three `mock-*` lanes require no display server, no GUI libraries, and no hardware virtualization, they start instantaneously and complete in seconds. On native lanes, platform constraints are handled explicitly: Linux runs GTK under `Xvfb` with pixel-regression baselines, and Windows serializes native unit tests using a shared `OnceLock<Mutex<()>>` focus guard to eliminate window message station collisions.

By decoupling semantic verification from operating system displays, `MockBackend` transforms native GUI development from a manual testing chore into a deterministic engineering discipline.
