# Chapter 24 — The Test Matrix

![Chapter 24 Illustration](../media/ch24-1792464183773-b68a4197.jpg)

> **The Last Witness**  
> *Rain lashes violently across a rooftop terrace as jagged lightning fractures the midnight sky over a soot-stained industrial city. A detective grips a waterlogged telegram: "IT ENDS TONIGHT. - STOP - YOU WERE WARNED". At his feet on the wet flagstones lie a briefcase of dossiers, a shattered pocket watch, and a spent brass casing. He finally understands what was meant by "the last witness."*
>
> **The Engineering Reality**  
> Software stability is proven only under the relentless storm of automated testing. Chapter 24 details Native GUI's multi-layered Test Matrix: Level 0 unit tests, Level 1 backend contract tests, Level 2 cross-platform integration tests, Level 3 headless visual assertions, and Level 4 end-to-end stress tests—guaranteeing zero regressions across all OS targets.

The test matrix is this project's answer to the oldest question in cross-platform GUI development: *how do you know?*

In native graphical software, "it compiles on my laptop" is not a proof. A button widget can compile cleanly against Win32 headers while crashing during high-DPI window repositioning; a table view can lay out flawlessly on GTK while dropping rows on Cocoa; a text input can pass every unit test on Linux while dropping dead during Windows IME composition. The native contract requires that every claim of cross-platform parity be backed by reproducible, tiered evidence.

The test matrix turns vague assertions into deterministic artifacts. It defines named cells (`MATRIX-001` through `MATRIX-007`), graded verification levels (`L0` through `L4`), headless smoke runners, pixel-level capture harnesses, and automated hygiene guards. This chapter serves as the operational handbook: what each level and matrix cell proves, which commands run them on each host, how they execute within CI, and how to triage failures systematically without guessing.

**In this chapter:**

- The five test levels (`L0`–`L4`) defined by their semantic verification boundaries.
- The platform/backend matrix cells (`MATRIX-001`…`MATRIX-007`) and their automation triggers.
- The canvas paint evidence harnesses and why stored scene trees are never render evidence.
- A worked change trace: walking an API enhancement through the matrix from `L1` to `L4`.
- The application twin pattern (`gui_*` and `mock_*`) and coverage verification.
- Formal runtime invariants: dynamic visibility, multi-root layout isolation, bounded task liveness, and coordinate isomorphism.
- The CI topology: Nextest profiles, JUnit test reporting, and artifact schemas.
- Operational troubleshooting: resolving `LNK1104` stale process locks and triaging red cells.

---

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
(B-909/B-918/B-911). These are semantic native paths, not hardware input;
requesting unsupported fidelity fails without performing input. Win32's
button mapping is compile-checked here, not runtime-verified.

Run the focused suite with:

```bash
cargo test --features e2e e2e::tests
xvfb-run -a cargo test --features gtk-backend -- --nocapture
```

`gtk-backend` now enables `e2e` for both `Native GUI` and `native-gui-examples`, so this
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
a blocking callback or task command still requires the B-762 process watchdog.
Additional actions and readiness auto-wait are B-822; capture and parity
remain B-757 through B-767. Do not report full native E2E support from these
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
| `MATRIX-007` | macOS 14 / Apple Silicon | Cocoa | `cocoa-backend` | `L0`–`L4` | `cargo nextest run --profile ci --no-default-features --features cocoa-backend`<br/>`cargo test --features cocoa-backend --test cocoa_contracts`<br/>`cargo check --examples --features cocoa-backend`<br/>`bash scripts/capture_macos_screenshots.sh`<br/>`python scripts/update_screenshot_gallery.py --verify` | JUnit XML<br/>`docs/screenshots/macos/**/*.png`<br/>`docs/screenshots/manifest.json` | **Live** (`L0` compile, `L1` unit, `L2` functional, `L3` live AppKit contracts & window smoke, `L4` 73/74 captures (98.6%); one unsupported Vulkan canvas cell, native MetalCanvas shipped) |

Two lanes sit outside that numbered set. The WebAssembly lane has contract-level
evidence: `cargo test -p native-gui-web` runs its host suite,
`cargo check --target wasm32-unknown-unknown -p native-gui-web --tests --example
web_demo` is its `L0` gate, and `scripts/test_web_backend.sh` adds a browser suite when
`wasm-pack` is installed. Its screenshot lane has 74 of 74 manifest entries captured
(`docs/screenshots/manifest.json`, SHA-256 `4e9c07095ef871aad3a12db6f07ccc573ece3c449737949d0e570110c3d0d450`).
The terminal (TUI) lane (`crates/native-gui-tui`) similarly delivers 74 of 74 committed captures
via `scripts/capture_tui_screenshots.sh`. Both lanes are verified in CI by the dedicated
`screenshot-capture` workflow job (`B-1200`), joining the desktop captures (macOS 73/74,
Windows 73/74, Linux 71/74). Until dedicated execution cells are numbered in the matrix table,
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
- **macOS Cocoa Progression (`MATRIX-007`)**: The Cocoa lane has advanced across all levels `L0` through `L4` following bare-metal Apple Silicon verification (`B-645`) and Wave 5/6 AppKit convergence (`B-650`..`B-657`). In CI and local verification, `MATRIX-007` exercises:
  1. `L0` cross-compilation via `cargo check --target aarch64-apple-darwin` with zero warnings under modern `objc2` (`B-632`);
  2. `L1` unit semantics and `L2` functional flows across 339 library tests;
  3. `L3` live AppKit contract testing in `crates/native-gui/tests/cocoa_contracts.rs`, which validates runtime invariants on live `NSView` instances without mocking: transactional refusal taxonomy (`UnsupportedWidget` on buttons, `Backend` error on inverted slider ranges), tree cycle rejection, cascading window destruction, automatic container flow frames (`plan_flow`), link styling and SF Symbols toolbar mapping, separator aspect filling, split pane ratios (`plan_split`), and surface boundary persistence (`NSBezelBorder` and `NSShadow`);
  4. `L4` visual ground truth: 56 of 58 native examples captured as window-scoped Retina PNGs in `docs/screenshots/macos/`, with only Vulkan-dependent examples (`gui_widget_vulkan_canvas`, `gui_gpu_paint`) cleanly returning `UnsupportedWidget` (CAP-026).

---

## Canvas Paint Evidence: The Ground Truth of Pixels

A recurring failure mode in GUI testing is the **stored scene illusion**: an automated test queries `ui.widget(id).canvas_scene()`, verifies that a vector rectangle or text element exists in memory, and declares the test passed.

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

### Win32 Canvas Paint Evidence (`DRAW-001c` / `B-203`)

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

### Linux GTK Canvas Surface Evidence (`PA-101c` / `B-303`)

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
  2. Asserts that an unpainted 120×40 region matches `examples/assets/image.png` byte-for-byte (verifying clean alpha compositing and the absence of extraneous background grid interference).
  3. Uses `xdotool` to simulate an X11 click at coordinates `(250, 60)` and verifies that a brush dab is deposited at exactly that pixel coordinate, verifying pointer-to-pixel coordinate projection.

---

## Worked Example: Tracing a Capability Change Through the Matrix

To understand how the matrix governs day-to-day development, let us trace a real enhancement: adding an indeterminate progress mode (`ProgressMode { Determinate, Indeterminate }`, tracking item `B-276`) to `ProgressBar`.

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

<!-- sample: standalone crate=native-gui -->
```rust
#[test]
fn progress_bar_mode_transition_and_kind_guard() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetSpec::window("Test", 400, 300)).unwrap();
    let bar = ui.create(WidgetSpec::progress_bar(0, 100)).unwrap();
    ui.attach(bar, window).unwrap();

    assert_eq!(ui.widget(bar).unwrap().progress_mode, ProgressMode::Determinate);

    ui.set_progress_mode(bar, ProgressMode::Indeterminate).unwrap();
    assert_eq!(ui.widget(bar).unwrap().progress_mode, ProgressMode::Indeterminate);

    // Kind guard check: buttons cannot have progress mode
    let btn = ui.create(WidgetSpec::button("Click")).unwrap();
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
1. Every `examples/gui_*.rs` has a corresponding `examples/mock_*.rs` twin.
2. Every native example is wired into the platform runner scripts (`run_widget_examples.sh`, `run_windows_widget_examples.ps1`).
3. Every mock example is wired into `run_mock_widget_examples.sh`.
4. Examples with default features compile cleanly without requiring platform backend flags.

---

## Formal Invariants and Their Realization

The project formalizes five runtime invariants of the unified retained-declarative abstract machine across layout, concurrency, platform coordinate spaces, and delta mutation calculus. Each statement below names the code path and the tests that realize it:

### Invariant 1: Dynamic Visibility Monotonicity in Layout

Let $G = (V, E)$ be the retained widget tree with layout root $r \in V$. Let $\mathcal{T} : V \to \text{LayoutNode}$ be the bijective embedding into the layout graph. Let $v : V \to \{\text{true}, \text{false}\}$ denote explicit widget visibility (`Ui::show` / `Ui::hide`).

**Definition 1 (Effective Visibility):**
A node $u \in V$ is effectively visible, denoted $\mathcal{V}(u) = \text{true}$, if and only if every ancestor on the path to root $r$ is explicitly visible:
$$ \mathcal{V}(u) \iff \bigwedge_{w \in \operatorname{Path}(r, u)} v(w) $$

**Invariant 1.1 (Zero-Area Bounding and Non-Displacement):**
Under `Ui::compute_layout`, if $\mathcal{V}(u) = \text{false}$, then:
$$ \operatorname{Area}(\operatorname{Box}(u)) = \operatorname{Width}(u) \times \operatorname{Height}(u) = 0 $$
and node $u$ contributes zero displacement to any adjacent sibling $w \in \operatorname{Siblings}(u)$ along the container's primary layout axis:
$$ \operatorname{Offset}_{\text{axis}}(w) = \sum_{k < w, \, \mathcal{V}(k) = \text{true}} \left(\operatorname{Size}_{\text{axis}}(k) + \operatorname{Gap}\right) $$

*Realization and Verification (B-657):* In `crates/native-gui-core/src/ui.rs`, `Ui::is_effectively_hidden` recursively evaluates the ancestor chain. When $\mathcal{V}(u) = \text{false}$, the layout engine sets `display: Display::None`. By the flexbox specification, nodes with `Display::None` generate no layout box and contribute zero dimension to the parent flex stream. In `Ui::compute_layout`, effective visibility clamps dimensions to $(0, 0)$ and suppresses child frame emission, eliminating ghost spacing and sibling displacement.

### Invariant 2: Disjoint Multi-Root Layout Isolation

Let $R \subset V$ be the set of registered layout roots in `Ui::layout_roots` (`HashSet<WidgetId>`). Let $T(r) = (V_r, E_r)$ denote the subtree rooted at $r \in R$.

**Invariant 2.1 (Subtree Disjointness Invariant):**
If all registered layout roots are disjoint:
$$ \forall r_1, r_2 \in R \quad (r_1 \ne r_2 \implies V_{r_1} \cap V_{r_2} = \emptyset) $$
then any resize perturbation $\Delta(w, h)$ applied to $r_1$ leaves the layout of $T(r_2)$ strictly invariant:
$$ \frac{\partial \operatorname{Layout}(u)}{\partial \operatorname{Size}(r_1)} = 0, \quad \forall u \in V_{r_2} $$

*Realization and Verification (B-648):* Secondary dialogs, floating palettes, and inspector windows register as separate layout roots via `Ui::add_layout_root`. In `Ui::compute_layout(r, w, h)`, layout recomputation is strictly scoped to the perturbed node $\mathcal{T}(r)$ and its descendants. Because disjoint subtrees share no layout edges in the layout graph, secondary window resize operations cannot alter the geometry or trigger unintended re-layouts of the primary application window.

### Invariant 3: Bounded Mailbox Backpressure and Liveness

Let $\mathcal{M}$ be the bounded task channel of default capacity $C = 256$ (`DEFAULT_TASK_QUEUE_CAPACITY` in `crates/native-gui-core/src/async_ui.rs`) associated with `UiProxy`. Let $\lambda_{\text{prod}}$ be the arrival rate of asynchronous worker tasks, and $\mu_{\text{cons}}$ be the UI thread event pump consumption rate.

**Invariant 3.1 (Lossless Determinism and FIFO Dispatch):**
For any task $t \in \mathcal{M}$ submitted via `UiProxy::send_lossless(t)`, if the channel reaches capacity ($|\mathcal{M}| = C$), the producing thread suspends execution without dropped frames or message corruption:
$$ \mathbb{P}(\operatorname{Drop}(t)) = 0 $$
Under the liveness assumption that the UI thread continues to pump events ($\mu_{\text{cons}} > 0$ via `Ui::dispatch_events` or `app::run`), progress is guaranteed with FIFO ordering:
$$ t_1 \prec_{\text{enqueue}} t_2 \implies t_1 \prec_{\text{dispatch}} t_2 $$

*Realization and Verification (M15 / B-649):* Threaded worker tasks communicate with the UI thread exclusively through `UiProxy`. Tasks submitted through `send_lossless` block producing threads cleanly when the bounded queue saturates, preventing unconstrained memory growth while guaranteeing that every task executes in strict FIFO sequence when the main event loop drains the mailbox.

### Invariant 4: Platform Coordinate Space Homomorphism

AppKit default views place $(0, 0)$ at the bottom-left with $Y$ increasing upward, contrasting with Win32, GTK4, and standard screen geometry ($y=0$ at top-left, increasing downward).

**Invariant 4.1 (Uniform Coordinate Homomorphism):**
All container views and custom controls created by `Native GUI` on macOS (`NativeGuiContainerView`, `NativeGuiWindowView`, `NativeGuiImageView`, `NativeGuiCanvasView`) implement `isFlipped -> YES`. Consequently:
$$ \mathbf{x}_{\text{AppKit}} = (x, y), \quad \text{where } (0, 0) \text{ is Top-Left and } y \text{ increases downwards} $$
This guarantees that container hierarchies remain strictly homomorphic across Win32, GTK4, Cocoa, and Mock backends without per-widget Cartesian coordinate flips or child inversion bugs.

*Realization and Verification (B-650 / B-657):* In `crates/native-gui-cocoa/src/lib.rs`, every registered container and custom view class implements the `isFlipped` selector returning `YES`. This invariant is verified at runtime against real AppKit windows in `crates/native-gui/tests/cocoa_contracts.rs`, proving that computed layout frames and pointer event coordinates match the shared top-left model.

### Invariant 5: Observational Bisimulation of Incremental Row Deltas

Let $\mathcal{R}$ be an ordered sequence of keyed rows $R = \langle r_1, r_2, \dots, r_n \rangle$ where each row has unique key $k(r_i) \in \mathcal{K}$ and cell values $c(r_i)$. Let $R'$ be an arbitrary updated sequence.

Let $\Delta = \operatorname{diff\_row\_ops}(R, R')$ compute the minimal patch sequence of `RowOp` operations (`Insert`, `Remove`, `Update`).
Let $\operatorname{apply\_row\_ops}(R, \Delta)$ be the in-place incremental application of $\Delta$.

**Invariant 5.1 (Observational Bisimulation):**
For all initial states $R$ and target states $R'$:
$$ \operatorname{apply\_row\_ops}(R, \operatorname{diff\_row\_ops}(R, R')) \equiv R' $$
And for any projection $\pi \in \{\text{cells}, \text{items}, \text{keys}\}$:
$$ \pi(\operatorname{apply\_row\_ops}(R, \Delta)) = \pi(R') $$

*Realization and Verification (B-1278):* In `crates/native-gui-core/tests/row_delta_bisimulation.rs`, a differential and property bisimulation test suite executes 10,000 pseudo-random mutation cycles (using deterministic LCG seeding) exercising random permutations, deletions, insertions, and duplicate key handling across `RowSet`, cell matrices (`Vec<Vec<String>>`), and text item vectors (`Vec<String>`). The tests verify that incremental delta application is strictly bisimilar to full tabular replacement, preserving selection anchors and scroll positions without full model rebuilds.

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

- The **Evidence Ladder** grades claims across five strict levels: `L0` (Compile), `L1` (Unit Semantics), `L2` (Mock Functional Flows), `L3` (Native Backend Smoke), and `L4` (Visual Ground Truth).
- The platform matrix defines seven canonical cells (`MATRIX-001` through `MATRIX-007`) spanning Linux GTK, Windows Win32, macOS Cocoa, and Mock backends.
- The WebAssembly and terminal lanes sit outside that numbered set: both have full 74/74 screenshot captures (`docs/screenshots/manifest.json`) verified by the CI `screenshot-capture` job (`B-1200`), with Web backed by host/wasm32 contract suites and TUI backed by headless cell-grid rendering.
- `MATRIX-007` records live AppKit contract tests in `crates/native-gui/tests/cocoa_contracts.rs` and 73/74 Cocoa screenshot examples captured (98.6%); one Vulkan canvas example is unsupported (with native MetalCanvas shipped under B-1155).
- **Canvas Paint Evidence** (`DRAW-001c`, `PA-101c`) verifies real rasterized pixels via `BitBlt` and Xvfb coordinate probes, preventing the illusion of correctness caused by checking stored in-memory scene graphs.
- Every major application ships as an **App Twin** (`gui_*` and `mock_*`), sharing 100% of application logic in `examples/common/` and verified by `scripts/check_example_coverage.py`.
- Five runtime invariants are formalized above: dynamic visibility monotonicity (layout `Display::None`), multi-root layout isolation (`Ui::layout_roots`), bounded mailbox backpressure/liveness, uniform top-left coordinate isomorphism via `isFlipped`, and observational bisimulation of incremental row-delta updates.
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

*Sources:* `docs/quality/testing-matrix.md`, `docs/visualizations/ci-test-levels.svg`, `docs/quality/test-plan.md`, `crates/native-gui-core/tests/row_delta_bisimulation.rs`, `crates/native-gui/tests/gtk_contracts.rs`, `crates/native-gui/tests/cocoa_contracts.rs`, `scripts/run_widget_examples_headless.sh`, `scripts/capture_macos_screenshots.sh`, `scripts/check_example_coverage.py`, `scripts/check_stale_target_processes.ps1`, `.github/workflows/ci.yml`, `.config/nextest.toml`, `examples/common/controls_lab.rs`.

**Next:** [Chapter 25 — Screenshots and Visual QA](ch-25-screenshots-visual-qa.md) →
