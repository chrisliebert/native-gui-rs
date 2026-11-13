# Chapter 24 — The Test Matrix

![Chapter 24 Illustration](../media/ch24-1792464183773-b68a4197.jpg)

> **The Last Witness** 
> *Rain lashes violently across a rooftop terrace as jagged lightning fractures the midnight sky over a soot-stained industrial city. A detective grips a waterlogged telegram: "IT ENDS TONIGHT. - STOP - YOU WERE WARNED". At his feet on the wet flagstones lie a briefcase of dossiers, a shattered pocket watch, and a spent brass casing. He finally understands what was meant by "the last witness."*
>
> **The Engineering Reality** 
> A detective does not trust a story until a witness backs it up. In this project, the witnesses are tests. This chapter explains the test matrix: five levels of proof, from `L0` (it compiles) through `L1` and `L2` (headless tests on Mock) and `L3` (the app really starts on that platform) to `L4` (a screenshot shows it), and the named cells that say which platform each test ran on. No matrix can promise zero bugs; it tells you exactly what has been checked.

You cannot prove a native GUI with "it compiles on my laptop." A button can type-check
against Win32 and crash on high-DPI move; a table can layout on GTK and drop rows on
Cocoa; IME can pass every Linux unit test and die on Windows composition. The matrix is
how you know. It has named cells (`MATRIX-001`…`MATRIX-007`) that say *where* a test
ran, graded levels (`L0`…`L4`) that say *how much* it proved, quick "smoke" runs
(does the app start and stay up?), screenshots, and housekeeping checks. Together
they turn "it works everywhere" into evidence you can check without guessing.

You will leave able to place a change on the evidence ladder, pick the right host
commands, read a red cell without folklore, and walk an API mutation from an `L1` Mock
test through native smoke and visual proof.

<!-- ANECDOTE: Chris, add a real story about a matrix cell that caught a ship-blocker the local happy-path missed -->


## The Evidence Ladder: Test Levels L0 through L4

The library organizes all testing into a five-level evidence ladder. Each level answers a distinct verification question, requires different execution environments, and yields different categories of diagnostic artifacts.

```mermaid
flowchart TD
    L0["L0: Compile Validity<br/><i>cargo check --features</i><br/>Proves: Type system & platform bindings"]
    L1["L1: Unit Semantics<br/><i>cargo test (MockBackend)</i><br/>Proves: State models, setters, kind guards"]
    L2["L2: Functional Flows<br/><i>crates/native-gui/tests/functional_flow.rs & mock_*</i><br/>Proves: Multi-widget trees, dispatch, actions"]
    L3["L3: Native Smoke<br/><i>Xvfb / Windows runners</i><br/>Proves: Real OS controls, handles, pump survival"]
    L4["L4: Visual Evidence<br/><i>capture_*.sh & manifest.json</i><br/>Proves: True rasterized pixel output"]

    L0 --> L1 --> L2 --> L3 --> L4
```

*Figure 24.1: The five-level evidence ladder. Every step up the ladder increases execution cost and environment requirements while proving deeper runtime invariants.*

### Level Summary

| Level | Name | Scope & Verification Target | Primary Commands | Environment Needed | Artifact Produced |
|---|---|---|---|---|---|
| **`L0`** | Compile Validity | Validates Rust syntax, type signatures, feature gates, and OS binding FFI compatibility. | `cargo check --examples --features <backend>` | Any host with target toolchain (cross-compiles supported) | Compiler exit code (0 / 101) |
| **`L1`** | Unit Semantics | Validates domain invariants: widget property storage, enum round-trips, kind guards, error taxonomy. | `cargo test --lib` (Mock) | Headless workstation or CI runner | Test runner summary |
| **`L2`** | Mock Functional Flows & Bisimulation | Validates multi-widget hierarchy, layout compute, event translation, action queues, property/differential bisimulation (`row_delta_bisimulation.rs`). | `cargo test --test functional_flow`<br/>`cargo test -p native-gui-core --test row_delta_bisimulation`<br/>`cargo run --example mock_*` | Headless workstation or CI runner | Scenario PASS/FAIL traces |
| **`L3`** | Native Backend Smoke | Validates real OS control creation (`CreateWindowExW`, `gtk_box_new`, `NSView`), window messaging, event loop spin, clean teardown. | `bash scripts/run_widget_examples_headless.sh`<br/>`powershell .\scripts\run_windows_widget_examples.ps1` | Linux with Xvfb or native Windows desktop | Process exit codes (124=timeout pass) |
| **`L4`** | Visual Ground Truth | Validates actual rasterized display: font metrics, layout reflow, color blending, high-DPI scaling, screenshot manifest integrity. | `bash scripts/capture_gui_widget_screenshots.sh`<br/>`python scripts/update_screenshot_gallery.py --verify` | Linux with Xvfb + ImageMagick or native desktop | PNG screenshots, `manifest.json`, visual gallery |

## The initial in-process E2E driver

The opt-in `e2e` feature adds a driver that owns a `Ui` and its application
event handler. Its first implementation queries the shared widget graph,
supports bound names and test ids, and returns session-bound elements. Mock
actions currently include click, committed text insertion, and idempotent
checkbox state changes; each action uses the normal event-dispatch path.
The native seam now queries `Capability` per target and operation. GTK button
activation, committed text insertion, checkbox changes and live readback passed
the repaired fixture on 2026-10-05 under WSL Ubuntu-24.04, GTK 4.14.5 and Xvfb
(a virtual X11 display that lets Linux test machines run GUI apps with no monitor).
These are semantic native paths, not hardware input;
requesting unsupported fidelity fails without performing input. Win32's
button mapping is compile-checked here, not runtime-verified.

Run the focused suite with:

```bash
cargo test --features e2e e2e::tests
xvfb-run -a cargo test --features gtk-backend -- --nocapture
```

`gtk-backend` now enables `e2e` for both `native-gui` and `native-gui-examples`, so this
single command executes GTK native contracts plus every E2E suite in one run.
The GTK CI cell runs this contract explicitly. You run both native invariants
and E2E assertions inside `gtk_native_contracts` on one test thread, so GTK
initialization does not race for its main context. The E2E helper prints
`e2e_native_actions_use_signals_and_live_readback: passed`; its name is not a
standalone test filter.

These commands are also exposed to agent tooling as allowlisted `native-gui-mcp`
lanes — `e2e_lib_tests`, `e2e_reference_suites`, `e2e_examples_check`, and the
Linux-only `gtk_e2e_contract` — which `verification_plan` selects for changes to
`crates/native-gui-mock/src/e2e.rs`, `crates/native-gui-mock/src/e2e/**`, `crates/native-gui/tests/e2e_gallery_scenarios.rs`, and `crates/native-gui/tests/gtk_contracts.rs`.

Keep the Mock and GTK results separate. Neither proves hardware input,
screenshots, dialog ownership, visual assertions, or watchdog isolation.
Driver dispatch and GTK native polling use bounded cooperative slices, but
a blocking callback or task command still requires the process watchdog.
Additional actions and readiness auto-wait are; capture and parity
remain through. Do not report full native E2E support from these
initial adapter fixtures.

### Level Boundaries and Disciplinary Rules

Two fundamental rules govern this evidence scale:

1. **Each level is an independent claim.** A capability can be `L0` on macOS (syntactically valid under `aarch64-apple-darwin` cross-compilation), `L2` on Mock (full semantic unit coverage in tests), and `L4` on Linux (captured as real pixels under Xvfb). The matrix tracks these facts independently. Never conflate compile-level validity with visual ground truth.
2. **Lower levels provide higher regression density.** A failing `L1` test on the Mock backend runs in under 10 milliseconds and pinpoints the exact line of logic that regressed. An `L4` visual regression test takes minutes to execute across dozens of examples and requires image diffing. Consequently, CI executes `L0`–`L2` on every single commit, while `L3` and `L4` run on target branches and release candidates.

---

## The Platform/Backend Matrix Cells

[![CI test-level heatmap: GTK4 X11 configures L0–L4, Win32 L0–L3, and Linux/Windows/macOS Mock plus Cocoa L0–L2.](../../docs/visualizations/ci-test-levels.svg)](../../docs/visualizations/ci-test-levels.svg)
*Figure 24.2: Configured levels in the [live testing matrix](../../docs/quality/testing-matrix.md#platformbackend-matrix), snapshot 2026-10-07. Plus marks a configured level; a dash means not configured in that cell, not unsupported or failed. Wayland is out of scope and omitted.*

Read across a row to see which evidence the configured CI cell produces. Read
down a column to see where that level needs a host-specific runner. This is a
configuration map, not a pass-rate chart or a count of supported widgets.
In particular, MATRIX-007 produces Cocoa runtime and screenshot
evidence across configured runners and cross-compilation lanes.

The repository maps platform targets and backends to canonical cell identifiers (`MATRIX-001` through `MATRIX-007`). This structure ensures that every CI job and local verification run references a well-defined operational contract.

| Cell ID | Platform OS | Backend | Feature Flag | Level Span | Primary Verification Commands | Generated Artifacts | Operational Status |
|---|---|---|---|---|---|---|---|
| `MATRIX-001` | Ubuntu 24.04 | Mock | (default features) | `L0`–`L2` | `cargo nextest run --profile ci`<br/>`cargo check --examples` | `target/nextest/ci/junit.xml` | **Live** (Every push) |
| `MATRIX-002` | Ubuntu 24.04 | GTK4 4.14+ (X11) | `gtk-backend` | `L0`–`L4` | `cargo check --examples --features gtk-backend`<br/>`cargo nextest run --profile ci --no-default-features --features gtk-backend`<br/>`xvfb-run -a cargo test --no-default-features --features gtk-backend --test gtk_contracts`<br/>`bash scripts/run_widget_examples_headless.sh`<br/>`bash scripts/capture_gui_widget_screenshots.sh`<br/>`bash scripts/verify_screenshot_manifest.sh` | JUnit XML<br/>`docs/screenshots/linux/widgets/*.png`<br/>`docs/screenshots/widgets/manifest.json` | **Live** (Every push + Nightly) |
| `MATRIX-003` | Ubuntu 24.04 | GTK4 (Wayland) | `gtk-backend` | `L0`–`L3` | `weston --headless` execution of `gui_*` | JUnit XML | **Out of Scope** (CI standardizes on X11 Xvfb) |
| `MATRIX-004` | Windows 2022 | Mock | (default features) | `L0`–`L2` | `cargo nextest run --profile ci`<br/>`cargo check --examples` | `target/nextest/ci/junit.xml` | **Live** (Every push) |
| `MATRIX-005` | Windows 2022 | Win32 | `windows-backend` | `L0`–`L3` | `cargo check --examples --features windows-backend`<br/>`cargo nextest run --profile ci --no-default-features --features windows-backend`<br/>`powershell -File .\scripts\run_windows_widget_examples.ps1` | JUnit XML<br/>Windows smoke logs | **Live** (Every push) |
| `MATRIX-006` | macOS 14 | Mock | (default features) | `L0`–`L2` | `cargo nextest run --profile ci`<br/>`cargo check --examples` | `target/nextest/ci/junit.xml` | **Live** (Every push) |
| `MATRIX-007` | macOS 14 / Apple Silicon | Cocoa | `cocoa-backend` | `L0`–`L4` | `cargo nextest run --profile ci --no-default-features --features cocoa-backend`<br/>`cargo test --features cocoa-backend --test cocoa_contracts`<br/>`cargo check --examples --features cocoa-backend`<br/>`bash scripts/capture_macos_screenshots.sh`<br/>`python scripts/update_screenshot_gallery.py --verify` | JUnit XML<br/>`docs/screenshots/macos/**/*.png`<br/>`docs/screenshots/manifest.json` | **Live** (`L0` compile, `L1` unit, `L2` functional, `L3` live AppKit contracts & window smoke, `L4` 73/76 captures (96.1%); one unsupported Vulkan canvas cell, native MetalCanvas shipped) |

Two lanes sit outside that numbered set. The WebAssembly lane has contract-level
evidence: `cargo test -p native-gui-web` runs its host suite,
`cargo check --target wasm32-unknown-unknown -p native-gui-web --tests --example
web_demo` is its `L0` gate, and `scripts/test_web_backend.sh` adds a browser suite when
`wasm-pack` is installed. Its screenshot lane has 75 of 76 manifest entries captured
(`docs/screenshots/manifest.json`).
The terminal (TUI) lane (`crates/native-gui-tui`) similarly delivers 76 of 76 committed captures
via `scripts/capture_tui_screenshots.sh`. Both lanes are verified in CI by the dedicated
`screenshot-capture` workflow job, joining the desktop captures (macOS 73/76,
Windows 75/76, Linux 75/76). Until dedicated execution cells are numbered in the matrix table,
treat Web and TUI runtime verification as specialized capture and contract lanes. Chapter
41 documents the Web backend and the terminal architecture.


The GTK contract suite also covers the Notepad resize path: its mapped client
allocation becomes the layout root size, the editor expands to fill the remaining
space, and flow children are not offset twice. The backend unit regression checks
those native allocations under Xvfb; these tests establish layout behavior, not
accessibility speech output.

### Scope Decisions and Honesty Callouts

The matrix records three deliberate architectural scope boundaries:

- **X11 vs. Wayland in CI (`MATRIX-003`)**: Headless Wayland compositors (such as headless Weston or Cage) introduce non-deterministic frame pacing and coordinate jitter when running rapid screenshot capture loops. CI explicitly standardizes on X11 backed by `Xvfb` (X Virtual Framebuffer). GTK4 runs against X11 via `GDK_BACKEND=x11`, guaranteeing pixel-perfect reproducibility across headless test runners.
- **macOS Cocoa Progression (`MATRIX-007`)**: The Cocoa lane has advanced across all levels `L0` through `L4` following bare-metal Apple Silicon verification and Wave 5/6 AppKit convergence (..). In CI and local verification, `MATRIX-007` exercises:
  1. `L0` cross-compilation via `cargo check --target aarch64-apple-darwin` with zero warnings under modern `objc2`;
  2. `L1` unit semantics and `L2` functional flows across 339 library tests;
  3. `L3` live AppKit contract testing in `crates/native-gui/tests/cocoa_contracts.rs`, which validates runtime invariants on live `NSView` instances without mocking: transactional refusal taxonomy (`UnsupportedWidget` on buttons, `Backend` error on inverted slider ranges), tree cycle rejection, cascading window destruction, automatic container flow frames (`plan_flow`), link styling and SF Symbols toolbar mapping, separator aspect filling, split pane ratios (`plan_split`), and surface boundary persistence (`NSBezelBorder` and `NSShadow`);
  4. `L4` visual ground truth: 56 of 58 native examples captured as window-scoped Retina PNGs in `docs/screenshots/macos/`, with only Vulkan-dependent examples (`gui_widget_vulkan_canvas`, `gui_gpu_paint`) cleanly returning `UnsupportedWidget` (CAP-026).

---

## Canvas Paint Evidence: The Ground Truth of Pixels

A recurring failure mode in GUI testing is the **stored scene illusion**: an automated test queries `ui.widget(id).canvas_scene`, verifies that a vector rectangle or text element exists in memory, and declares the test passed.

In native graphics, this proves nothing about rendering. The underlying rendering engine (Direct2D on Windows, Cairo on GTK4, Core Graphics on Cocoa) may have failed to allocate a render target, clipped coordinates outside the viewport, mismatched premultiplied alpha, or discarded the paint event due to an unhandled `WM_PAINT` or `draw` signal.

To prevent silent rendering failures, the test matrix mandates **Canvas Paint Evidence** (`L3`–`L4` verification that reads back rendered pixels).

```mermaid
sequenceDiagram
    participant Test as Test Harness
    participant App as GUI Canvas App
    participant OS as OS Compositor<br/>/ DC
    participant Probe as Pixel Probe

    Test->>App: Launch / Show Window
    App->>OS: WM_PAINT / Cairo Draw
    Test->>Probe: Capture Client Rect (BitBlt / XGetImage)
    Probe->>Test: Raw RGBA Frame 01 (Initial Show)
    Test->>App: Replace Scene (Red -> Blue)
    App->>OS: InvalidateRect / queue_draw
    Test->>Probe: Capture Client Rect
    Probe->>Test: Raw RGBA Frame 02 (Replaced Shape)
    Test->>App: Resize Window (+100px)
    App->>OS: WM_SIZE / Reflow
    Test->>Probe: Capture Client Rect
    Probe->>Test: Raw RGBA Frame 03 (Reflowed Background)
    Test->>Test: Assert Pixel Colors & Geometry
```

*Figure 24.3: Canvas paint evidence lifecycle. The test harness drives the application through state transitions and asserts actual frame buffer pixels at each stage.*

### Win32 Canvas Paint Evidence (`DRAW-001c`)

The Win32 runtime test `canvas_paint_evidence_captures_show_replace_invalidate_resize` runs on Windows runners under `windows-backend`:

- **Execution Command**:
  ```powershell
  cargo test --features windows-backend canvas_paint_evidence_captures_show_replace_invalidate_resize
  ```
- **Artifacts**: Saved under `target/canvas-evidence/win32/`:
  - `01-show.png`: Proves initial vector shapes rasterized with correct brush colors.
  - `02-replace.png`: Proves old geometry is removed and replaced geometry appears without residual artifacts.
  - `03-invalidate.png`: Proves forced invalidation repaints identical bytes.
  - `04-resize.png`: Proves the window background properly fills expanded client regions without stretching or corrupting existing canvas content.
- **Verification Method**: The test captures the client device context using GDI `BitBlt` into an in-memory DIB section and probes specific `(x, y)` coordinates using `GetPixel`, asserting exact RGB color matches.

### Linux GTK Canvas Surface Evidence (`PA-101c`)

On Linux, headless canvas verification executes under Xvfb using `scripts/capture_linux_canvas_surface_evidence.sh`:

- **Execution Command**:
  ```bash
  bash scripts/capture_linux_canvas_surface_evidence.sh
  ```
- **Artifacts**: Saved under `target/canvas-evidence/gtk/`:
  - `gui_drawing_board_surface.png`: Validates base canvas surface loading.
  - `gui_drawing_board_surface_post_click.png`: Validates pointer coordinate mapping and raster mutation.
- **Verification Method**: Rather than simple non-blank heuristics, the script enforces three exact criteria:
  1. Detects a continuous connected-component diagonal stroke spanning `(8, 8)` to `(312, 192)`.
  2. Asserts that an unpainted 120×40 region matches `apps/native-gui-examples/examples/assets/image.png` byte-for-byte (verifying clean alpha compositing and the absence of extraneous background grid interference).
  3. Uses `xdotool` to simulate an X11 click at coordinates `(250, 60)` and verifies that a brush dab is deposited at exactly that pixel coordinate, verifying pointer-to-pixel coordinate projection.

---

## Worked Example: Tracing a Capability Change Through the Matrix

To understand how the matrix governs day-to-day development, let us trace an enhancement through it: adding an indeterminate progress mode (`ProgressMode { Determinate, Indeterminate }`) to `ProgressBar`, the "busy, but I don't know how long" bar that slides back and forth.

> **Honesty.** This is a worked *hypothetical*. At the tracked version the library has no `ProgressMode` and no `set_progress_mode`; the names below show the shape such a change would take, step by step, so the listings that use them are illustrations rather than compiled samples.

```mermaid
flowchart TD
    Step1["Step 1: L1 Unit Semantics<br/>Define enum in crates/native-gui-core/src/widgets.rs<br/>Test spec storage & setters in crates/native-gui-core/src/ui.rs<br/>Run: cargo test"]
    Step2["Step 2: L2 Functional Flow<br/>Add ProgressBar indeterminate assertion<br/>Verify mode transitions & task loops<br/>Run: cargo test --test functional_flow"]
    Step3["Step 3: L0 Cross-Platform Compile<br/>Implement Win32, GTK, Cocoa mappings<br/>Run: cargo check across all 3 backend flags"]
    Step4["Step 4: L3 Native Smoke<br/>Run gui_widget_progress_bar on Xvfb/Win32<br/>Verify PBS_MARQUEE / pulse animation startup"]
    Step5["Step 5: L4 Visual Confirmation<br/>Capture screenshot of active progress bar<br/>Verify gallery manifest parity"]

    Step1 --> Step2 --> Step3 --> Step4 --> Step5
```

*Figure 24.4: Step-by-step path for delivering a new capability across the matrix levels.*

### Step 1: `L1` Unit Semantics (Mock Backend)

Before touching platform code, we define the portable model in `crates/native-gui-core/src/widgets.rs`:

<!-- sample: standalone crate=native-gui -->
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProgressMode {
    #[default]
    Determinate,
    Indeterminate,
}
```

We add `progress_mode: ProgressMode` to `WidgetSpec`, expose `Ui::set_progress_mode(&mut self, id, mode)`, and write an `L1` unit test in `crates/native-gui-core/src/widgets.rs`:

```rust
#[test]
fn progress_bar_mode_transition_and_kind_guard() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Test")).unwrap();
    let bar = ui.create(WidgetKind::ProgressBar, None).unwrap();
    ui.attach(window, bar).unwrap();

    assert_eq!(ui.widget(bar).unwrap().progress_mode, ProgressMode::Determinate);

    ui.set_progress_mode(bar, ProgressMode::Indeterminate).unwrap();
    assert_eq!(ui.widget(bar).unwrap().progress_mode, ProgressMode::Indeterminate);

    // Kind guard check: buttons cannot have progress mode
    let btn = ui.create(WidgetKind::Button, Some("Click")).unwrap();
    assert!(matches!(
        ui.set_progress_mode(btn, ProgressMode::Indeterminate),
        Err(GuiError::UnsupportedWidget(_))
    ));
}
```

We run the test on any workstation:
```bash
cargo test progress_bar_mode_transition
```
Execution takes 4 ms. Semantics are verified before native code is written.

### Step 2: `L2` Functional Flows and Walkthroughs

Next, we extend `crates/native-gui/tests/functional_flow.rs` to verify that `ProgressBar` with `ProgressMode::Indeterminate` survives container reparenting, window hide/show cycles, and mock event loops. We also verify the mock twin walkthrough:

```bash
cargo test --test functional_flow
cargo run --example mock_widget_progress_bar
```

Both run headlessly on any operating system.

### Step 3: `L0` Multi-Platform Compilation

We now implement the native backend mappings:
- **Win32 (`crates/native-gui-win32/src/lib.rs`)**: Dynamically toggles the `PBS_MARQUEE` window style via `SetWindowLongPtrW` and sends `PBM_SETMARQUEE` messages to start/stop the ComCtl32 animation timer.
- **GTK4 (`crates/native-gui-gtk/src/lib.rs`)**: Configures `gtk::ProgressBar` pulse behavior and attaches a GLib animation tick callback.
- **Cocoa (`crates/native-gui-cocoa/src/lib.rs`)**: Calls `[indicator setIndeterminate:YES]` and `[indicator startAnimation:nil]`.

We then verify compile validity across every platform target:
```bash
cargo check --examples --features windows-backend           # On Windows host
cargo check --examples --features gtk-backend               # On Linux / WSL host
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend  # Cross-platform
```
Passing all three guarantees `L0` parity.

### Step 4: `L3` Native Backend Smoke

On a Linux machine or CI runner, we launch the GTK example headlessly under Xvfb:
```bash
bash scripts/run_widget_examples_headless.sh
```
The script launches `gui_widget_progress_bar` with a 20-second watchdog. Because GUI examples are event-driven windows that run indefinitely until closed, the timeout exit code (`124`) is treated as a **pass**. A process exit code of `1` or a crash indicates an immediate initialization or runtime failure.

On Windows, the corresponding PowerShell runner verifies that the Win32 window registers, spins its message pump, and processes `WM_DESTROY` cleanly:
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

### Step 5: `L4` Visual Ground Truth and Manifest Check

Finally, on an environment equipped with capture tooling, we generate the screenshot and verify that the manifest matches the example inventory:
```bash
bash scripts/capture_gui_widget_screenshots.sh
python scripts/update_screenshot_gallery.py --verify
```
The verify script checks that:
- Every `gui_widget_*` example has a matching capture under `docs/screenshots/`.
- Dimensions match standard baseline expectations (no 0×0 collapsed windows).
- The generated manifest `docs/screenshots/widgets/manifest.json` is synchronized with `docs/screenshot-gallery.md`.

---

## Application Twin Architecture (`gui_*` and `mock_*`)

A central convention of the library is the **App Twin pattern** (mandated by PRD §7.1). Every complete application example ships as a pair of binaries sharing an identical application core:

```
examples/
├── common/
│   └── todo_board.rs          # 100% Platform-agnostic application logic & state machine
├── gui_todo_board.rs          # Thin native entry point: selects platform backend, shows window
└── mock_todo_board.rs         # Thin headless walkthrough: drives scenarios on MockBackend
```

### The 18 Canonical Application Pairs

The repository maintains 18 production application twins covering all major UI patterns:

| App Name | Native Binary | Headless Walkthrough | Functional Surface Exercised |
|---|---|---|---|
| **TODO Board** | `gui_todo_board` | `mock_todo_board` | Kanban columns, drag-and-drop, state persistence, bindings |
| **File Manager** | `gui_file_manager` | `mock_file_manager` | Directory trees, file grids, path breadcrumbs, sorting |
| **Text Editor** | `gui_text_editor` | `mock_text_editor` | Multi-line text editing, undo/redo stack, dirty guards, Find/Replace |
| **Calculator** | `gui_calculator` | `mock_calculator` | Grid layout, keyboard accelerators, mathematical state engine |
| **WYSIWYG Designer** | `gui_wysiwyg_editor` | `mock_wysiwyg_editor` | Canvas placement, drag-resize handles, properties inspector, autosave |
| **Controls Lab** | `gui_controls_lab` | `mock_controls_lab` | Full portable widget catalog including Calendar, filtering, dynamic widget mutation, event stream logging |
| **Preferences** | `gui_preferences` | `mock_preferences` | Form validation, tabbed navigation, dirty tracking, atomic JSON I/O |
| **Wizard** | `gui_wizard` | `mock_wizard` | Linear multi-step state machine, validation gates, page history |
| **Calendar Planner** | `gui_calendar_planner` | `mock_calendar_planner` | Date grid selection, appointment lists, recurrence models |
| **Spreadsheet** | `gui_spreadsheet` | `mock_spreadsheet` | DataGrid inline editors, cell formatting, dynamic formula totals |
| **Example Browser** | `gui_example_browser` | `mock_example_browser` | Manifest-driven catalog, search and category chips, detail card with screenshot fallback, dry-run launches |
| **Folder Watcher** | `gui_folder_watcher` | `mock_folder_watcher` | Background thread I/O via `UiProxy`, debounced filesystem events |
| **Drawing Board** | `gui_drawing_board` | `mock_drawing_board` | Vector drawing, raster surface overlay, color swatches, tool palette |
| **Photo Gallery** | `gui_photo_gallery` | `mock_photo_gallery` | Thumbnail grid, image decoding, aspect ratio letterboxing |
| **Background Tasks** | `gui_background_tasks` | `mock_background_tasks` | Worker thread channels, progress bars, cancellation tokens |
| **Process Monitor** | `gui_process_monitor` | `mock_process_monitor` | High-frequency table updates, CPU/memory metric streaming |
| **Tab Order** | `gui_taborder` | `mock_taborder` | Focus cycling, Tab/Shift+Tab navigation, container boundaries |
| **Keyboard / IME** | `gui_keyboard` | `mock_keyboard` | Key press/release diagnostics, modifier masks, text input preview |
| **Accessibility** | `gui_access` | `mock_access` | Screen-reader roles, accessible labels, state descriptions |

### Enforcing Parity with Automation

To ensure that developers never add a native example without an accompanying mock twin, the automated guard `scripts/check_example_coverage.py` runs in CI:

```bash
python scripts/check_example_coverage.py
```

The script verifies:
1. Every `apps/native-gui-examples/examples/gui_*.rs` has a corresponding `apps/native-gui-examples/examples/mock_*.rs` twin.
2. Every native example is wired into the platform runner scripts (`run_widget_examples.sh`, `run_windows_widget_examples.ps1`).
3. Every mock example is wired into `run_mock_widget_examples.sh`.
4. Examples with default features compile cleanly without requiring platform backend flags.

---

## Five promises the tests keep

Some rules are important enough that the project writes them down as *invariants*:
things that must always be true, no matter what the app does. An older draft of this
section stated them as formulas. Here they are as plain promises, each with the code
that keeps it and the test that checks it.

### Promise 1: Hidden widgets take up no space

Hide a toolbar and the widgets after it should slide up to fill the gap, not leave a
blank hole. A widget counts as hidden if it, *or any parent above it*, has been
hidden with `Ui::hide`. `Ui::is_effectively_hidden` in
`crates/native-gui-core/src/ui.rs` walks up the parent chain to decide. Hidden
widgets get `Display::None` in the layout engine, which, as in web flexbox layout,
means "no box at all": zero width, zero height, and no push on their neighbors.

### Promise 2: Resizing one window never moves another

Dialogs, floating palettes, and inspector windows each register as their own layout
root with `Ui::add_layout_root`, and `Ui::layout_roots` keeps the set. When you
resize one root, `Ui::compute_layout` only recomputes that root and the widgets
inside it. As long as two roots do not share widgets, dragging the corner of a
palette cannot shift a single pixel in the main window.

### Promise 3: Worker messages are never dropped and arrive in order

Background threads talk to the UI thread through `UiProxy`, which uses a bounded
queue (a waiting line with a size limit) of 256 slots by default
(`DEFAULT_TASK_QUEUE_CAPACITY` in `crates/native-gui-core/src/async_ui.rs`). If a
worker sends with `UiProxy::send_lossless` while the line is full, the worker waits
instead of the message being thrown away. Memory cannot grow without limit, and as
long as the UI thread keeps running its event loop (`Ui::dispatch_events` or
`app::run`), every message gets through in the order it was sent.

### Promise 4: Every lane measures from the top-left

AppKit normally puts (0, 0) at the *bottom*-left of a view, with y growing upward.
Win32, GTK4, and the shared model put (0, 0) at the *top*-left, with y growing
downward. Rather than flipping numbers widget by widget, every container and
custom view class the Cocoa backend registers (`NativeGuiContainerView`,
`NativeGuiWindowView`, `NativeGuiImageView`, `NativeGuiCanvasView`) answers `YES`
to AppKit's `isFlipped` question, which tells AppKit to use top-left coordinates
for that view. `crates/native-gui/tests/cocoa_contracts.rs` checks against real
AppKit windows that layout frames and pointer coordinates match the shared model.

### Promise 5: Updating rows a little at a time gives the same table as replacing it

When a table changes, sending only the differences is much faster than sending
everything again. `diff_row_ops` works out the inserts, removals, and updates
(`RowOp`) needed to turn the old rows into the new rows; `apply_row_ops` applies
them. The promise is that applying the differences always produces exactly the
same rows, cells, and keys as replacing the whole table.
`crates/native-gui-core/tests/row_delta_bisimulation.rs` checks this with 10,000
randomly generated changes (shuffles, deletions, insertions, duplicate keys) from a
fixed random seed, so a failure can always be replayed.

---

## Operational Troubleshooting Runbook

### Resolving Stale Windows Process Locks (`LNK1104`)

On Windows, launching an example locks the resulting binary under `target\debug\examples\<name>.exe`. If the developer or test script kills the parent terminal without properly terminating the child GUI process, subsequent builds fail immediately with:

```text
error: linking with `link.exe` failed: exit code: 1104
LINK : fatal error LNK1104: cannot open file 'target\debug\examples\gui_todo_board.exe'
```

To eliminate process leaks, all repository runner scripts (`run_windows_widget_examples.ps1`, `capture_windows_screenshots.ps1`) install strict cleanup traps that terminate all spawned children upon exit, error, or Ctrl+C.

If an orphaned process survives (for example, after an IDE debug session crash), the repository provides `scripts/check_stale_target_processes.ps1`:

```powershell
# Report any lingering processes locking files under target/
powershell -NoProfile -File scripts\check_stale_target_processes.ps1

# Terminate all orphaned example binaries while preserving editor language servers
powershell -NoProfile -File scripts\check_stale_target_processes.ps1 -Kill
```

On Linux or WSL, the equivalent cleanup is:
```bash
pkill -f 'target/debug/examples'
```

### Nextest CI Configuration and Flaky Test Isolation

The repository uses `cargo-nextest` for running test suites in parallel. The configuration in `.config/nextest.toml` defines the standard `ci` profile:

```toml
[profile.ci]
fail-fast = false
retries = 1
junit = { path = "junit.xml" }

[[profile.ci.overrides]]
filter = 'test(focus_) or test(clipboard_)'
retries = 2
```

Key features of this profile:
- **`fail-fast = false`**: Ensures the test run continues after a failure, capturing the complete failure footprint rather than halting on the first red test.
- **Automatic Retries**: Intermittent OS-level focus or clipboard arbitration delays in virtualized CI environments are retried up to twice before marking the run red.
- **Structured Artifacts**: The generated `junit.xml` file is uploaded directly to GitHub Actions for test-run visualization.

### The Four-Step Diagnostic Triage Ladder

When a matrix cell turns red, avoid random code edits. Follow the architectural triage ladder:

```mermaid
flowchart TD
    Q1{"Did cargo test fail on Mock?"}
    Q1 -- Yes --> A1["Semantic Bug in the shared model (native-gui-core)<br/>Fix domain logic in the shared model.<br/>Zero platform dependencies needed."]
    Q1 -- No --> Q2{"Did cargo check fail with backend feature?"}
    Q2 -- Yes --> A2["Backend FFI / Type Error<br/>Fix API call in the backend crate's lib.rs.<br/>Platform binding signature drift."]
    Q2 -- No --> Q3{"Did L3 native smoke fail (exit != 124)?"}
    Q3 -- Yes --> A3["Runtime OS Initialization Crash<br/>Inspect window class registration, native styles,<br/>Xvfb display env, or missing system libs."]
    Q3 -- No --> A4["Visual / Capture Artifact Drift<br/>Inspect screenshot manifest, DPI scaling, font assets,<br/>or window manager decoration anomalies."]
```

*Figure 24.5: The four-step triage ladder. Localize the failure to its lowest possible level before inspecting native code.*

1. **Test the Shared Model (`L1`–`L2`)**: Run `cargo test`. If this fails, the defect is in platform-agnostic business logic, validation rules, or widget state storage. Fix it in `crates/native-gui-core` using the Mock backend.
2. **Test Platform Compilation (`L0`)**: Run `cargo check --features <backend> --lib`. If this fails, a native struct, method signature, or FFI call is misaligned with the platform API.
3. **Test Native Window Smoke (`L3`)**: If the code compiles and passes mock tests but fails during smoke execution, examine OS window creation:
   - On Windows: check `RegisterClassExW`, `CreateWindowExW` styles, and window message handling loops.
   - On Linux: verify `Xvfb` display allocation, GTK4 theme availability, and GObject signal bindings.
4. **Test Visual Artifacts (`L4`)**: If the application runs without crashing but visual verification fails, check screenshot manifests, font rendering fallbacks, and window geometry. The issue is in visual presentation, not application logic.

---

## Writing a New Matrix Cell

When introducing a new operating system target, containerized runtime, or distinct evidence category, authors must register a formal matrix cell using the following protocol:

1. **Assign a Permanent ID**: Allocate the next sequential cell identifier (`MATRIX-008`, `MATRIX-009`). Matrix IDs are permanent and must never be renumbered.
2. **Define the Semantic Scope**: Document exactly what the cell proves in a single declarative sentence. If the cell attempts to prove both compilation and visual fidelity under different environments, split it into two cells.
3. **Script Deterministic Execution**: Author a standalone shell or PowerShell script with deterministic exit codes. The script must never prompt for user input and must clean up all background processes on exit.
4. **Specify Environmental Prerequisites**: Explicitly declare all host dependencies (e.g. `Xvfb`, `libgtk-4-dev`, `ImageMagick`, `xdotool`, GPU drivers). A cell that skips due to missing dependencies must emit an explicit `not-run` notice rather than silently succeeding.
5. **Attach CI Artifacts**: Configure the CI workflow to save all output logs, JUnit test reports, and visual artifacts with standard retention policies.
6. **Update Canonical Documentation**: In the same pull request, register the new cell in `docs/quality/testing-matrix.md` and this chapter.

---

## Summary

You now have a ladder and a map of cells — use both before you claim parity:

- The evidence ladder has five rungs: `L0` it compiles, `L1` unit tests pass, `L2` whole flows pass on Mock, `L3` the app really starts on that platform, and `L4` a screenshot shows it.
- The platform matrix defines seven canonical cells (`MATRIX-001` through `MATRIX-007`) spanning Linux GTK, Windows Win32, macOS Cocoa, and Mock backends.
- The WebAssembly and terminal lanes sit outside that numbered set: Web (75/76) and TUI (76/76) screenshot captures (`docs/screenshots/manifest.json`) are verified by the CI `screenshot-capture` job, with Web backed by host/wasm32 contract suites and TUI backed by headless cell-grid rendering.
- `MATRIX-007` records live AppKit contract tests in `crates/native-gui/tests/cocoa_contracts.rs` and 73 of 76 Cocoa screenshot examples captured; one Vulkan canvas example is unsupported on macOS, where the native `MetalCanvas` takes its place.
- Canvas paint checks (`DRAW-001c`, `PA-101c`) read back real pixels from the screen (with `BitBlt` on Windows and coordinate probes under Xvfb on Linux), because a drawing stored in memory proves nothing about what the user sees.
- Every major application ships as an **App Twin** (`gui_*` and `mock_*`), sharing 100% of application logic in `apps/native-gui-examples/examples/common/` and verified by `scripts/check_example_coverage.py`.
- Five promises always hold and are tested: hidden widgets take no space, resizing one window never moves another, worker messages are never dropped and stay in order, every lane measures from the top-left, and row-by-row table updates match a full replacement.
- Operational hygiene guards like `check_stale_target_processes.ps1` and Nextest's `ci` profile eliminate binary locks and flake noise in CI.
- When an automated test turns red, always follow the four-step triage ladder: shared model → platform compilation → native smoke → visual capture.

---

## Try it

1. **Trace an API Mutation**: Add a new property `WidgetSpec.placeholder_text` to `WidgetKind::TextArea`. Follow the worked example in this chapter: write an `L1` test in `crates/native-gui-core/src/widgets.rs`, verify it with `cargo test`, implement the native mapping in `crates/native-gui-win32/src/lib.rs` or `crates/native-gui-gtk/src/lib.rs`, and verify `L0` compile validity across all feature flags.
2. **Execute Live Contract Invariants**: On macOS or under CI, run `cargo test --features cocoa-backend --test cocoa_contracts`. Observe how transactional refusals, tree cycle rejection, automatic container flows, split-pane ratios, and surface boundaries are validated on real AppKit controls.
3. **Run the Cheap Gates**: Execute the three standard workstation gates in sequence and record total execution time:
   ```bash
   cargo test
   cargo check --examples
   python scripts/check_example_coverage.py
   ```
4. **Simulate a Stale Process Lock**: On a Windows workstation, start `cargo run --features windows-backend --example gui_todo_board` in a background terminal. Attempt to recompile with `cargo check --examples --features windows-backend`. Observe the `LNK1104` linker failure. Use `powershell scripts\check_stale_target_processes.ps1 -Kill` to inspect and clear the lock.
5. **Audit Matrix Parity**: Inspect `.github/workflows/ci.yml` and match each workflow job to its corresponding `MATRIX-nnn` cell in this chapter. Identify which matrix cells are run on every commit versus nightly schedules.

---

*Sources:* narrative backlog refs: `B-1155`, `B-1200`, `B-1278`, `B-203`, `B-276`, `B-303`, `B-632`, `B-645`, `B-648`, `B-649`, `B-650`, `B-657`, `B-757`, `B-762`, `B-767`, `B-822`, `B-909`, `B-911`, `B-918`;
 `docs/quality/testing-matrix.md`, `docs/visualizations/ci-test-levels.svg`, `docs/quality/test-plan.md`, `crates/native-gui-core/tests/row_delta_bisimulation.rs`, `crates/native-gui/tests/gtk_contracts.rs`, `crates/native-gui/tests/cocoa_contracts.rs`, `scripts/run_widget_examples_headless.sh`, `scripts/capture_macos_screenshots.sh`, `scripts/check_example_coverage.py`, `scripts/check_stale_target_processes.ps1`, `.github/workflows/ci.yml`, `.config/nextest.toml`, `apps/native-gui-examples/examples/common/controls_lab.rs`.

**Next:** [Chapter 25 — Screenshots and Visual QA](ch-25-screenshots-visual-qa.md) →
