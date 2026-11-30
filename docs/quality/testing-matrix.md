# Testing Matrix

This page shows what `native-gui` tests on each platform and backend: which kinds of test run, the commands to run them yourself, what CI runs on its own, and what still has to be checked by hand. The live definition is [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml); when this page and the workflow disagree, the workflow is right and this page needs fixing.

Screenshots are not embedded here. Every capture across the desktop, web and terminal lanes is in the [Screenshot Gallery](../screenshot-gallery.md), generated from `docs/screenshots/manifest.json`. For how tests are planned and written, see the [Test Plan](test-plan.md); for which product claims are backed by which evidence, see the [claim-to-evidence ledger](claim-evidence-ledger.md).

## Test levels

| Level | Name | What it verifies |
|---|---|---|
| L0 | Compile | `cargo check`: the crates and examples compile with the cell's feature set |
| L1 | Unit tests | `#[cfg(test)]` modules in `src/` |
| L2 | Mock functional tests | Integration tests such as `crates/native-gui/tests/functional_flow.rs` against the headless `MockBackend`, plus the `mock_*` example walkthroughs |
| L3 | Native backend smoke | The native feature builds, and `gui_*` examples launch and run to completion on the real toolkit |
| L4 | Screenshot capture | One screenshot per `gui_widget_*` example, checked against the manifest |

## Platform and backend matrix

| Cell | CI job | Runner | Backend | Features | Levels in CI | Main commands |
|---|---|---|---|---|---|---|
| MATRIX-001 | `mock-ubuntu` | ubuntu-latest | Mock | default | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples`; `bash scripts/run_mock_widget_examples.sh` |
| MATRIX-002 | `gtk-ubuntu` | ubuntu-latest | GTK 4 on X11 (Xvfb) | `gtk-backend,e2e` | L0–L4 | `xvfb-run -a cargo nextest run --profile ci --no-default-features --features gtk-backend,e2e`; `bash scripts/run_widget_examples_headless.sh`; `bash scripts/capture_gui_widget_screenshots.sh`; `bash scripts/verify_screenshot_manifest.sh` |
| MATRIX-003 | none | — | GTK 4 on Wayland | `gtk-backend` | not run | Out of scope: desktop CI targets X11 through Xvfb so display and capture stay deterministic |
| MATRIX-004 | `mock-windows` | windows-latest | Mock | default | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` |
| MATRIX-005 | `win32-windows` | windows-latest | Win32 | `windows-backend` | L0–L3 | `cargo nextest run --profile ci --no-default-features --features windows-backend`; `cargo test -p native-gui-win32 --lib`; `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1` |
| MATRIX-006 | `mock-macos` | macos-latest | Mock | default | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` |
| MATRIX-007 | `cocoa-macos` | macos-latest | Cocoa (AppKit) | `cocoa-backend` | L0–L2 | `cargo nextest run --profile ci --no-default-features --features cocoa-backend`; `cargo test --features cocoa-backend` |

Every native cell also runs `cargo check --examples --features <features>`, Clippy with `-D warnings`, and rustdoc with warnings as errors for its backend crate.

The `cocoa-macos` cell stays headless. Cocoa runtime behaviour (L3) and macOS screenshots are run by hand on an Apple Silicon Mac:

```bash
cargo test -p native-gui-cocoa --all-features --lib
cargo test -p native-gui --features cocoa-backend,e2e --test cocoa_contracts
cargo run -p native-gui-cocoa --example <smoke>     # smoke binaries in crates/native-gui-cocoa/examples/
bash scripts/capture_macos_screenshots.sh
```

![Configured CI levels: Linux GTK4 X11 L0–L4, Win32 L0–L3, and the three Mock cells plus Cocoa L0–L2.](../visualizations/ci-test-levels.svg)
*Figure 1: Test levels configured in each CI cell. A plus means the level runs in that cell; a dash means CI does not run it there, not that it is unsupported or failing. Host-run Cocoa checks are not shown. MATRIX-003 is omitted because it is out of scope.*

## What CI runs

`ci.yml` runs on every push and pull request to `main`, nightly at 05:17 UTC, and on demand from the Actions tab. All jobs run on every trigger except `screenshot-capture`, which only runs nightly or when started by hand with `screenshot_capture` set.

| Job | What it does |
|---|---|
| `test` (the six cells above) | Builds, tests and lints each backend. The Mock cells also run the `native-gui-core` and `native-gui-builder` tests, the example tests, the E2E suites (`cargo test --features e2e`), doctests, the doc drift check and a Criterion smoke run. The GTK cell also runs the GTK contracts and E2E suites under Xvfb, the raw-window-handle smoke, the canvas paint evidence scripts and the L4 capture. |
| `fmt` | `cargo fmt --all -- --check` |
| `safety-miri` | `cargo miri test --lib` on nightly for the core and Mock unit tests |
| `bench-budgets` | `bash scripts/benchmarks/check_bench_budgets.sh`: fails when the Mock engine benchmarks exceed the PRD performance budgets |
| `visual-regression` | `python3 scripts/visual_regression.py`: compares committed captures with their blessed baselines |
| `screenshot-capture` | Nightly or manual only: captures the Web and TUI lanes fresh and verifies the gallery |
| `hygiene` | The repository checkers: backlog, example coverage, encoding, content corruption, claim ledger, skill parity, agent guidance, `SAFETY` comments, and shell and Python syntax |
| `mcp` | `cargo test -p native-gui-mcp`, a stdio smoke test and backlog validation through the MCP tool |
| `coverage` | `cargo llvm-cov` over the Mock backend |
| `msrv` | `cargo check --lib` with the minimum supported Rust version |

The separate [`screenshots.yml`](../../.github/workflows/screenshots.yml) workflow re-captures the gallery on every backend and builds a comparison report. It never runs on push or pull request; start it by hand as described in the [Visual Regression Policy](visual-regression.md#fresh-captures-on-every-backend-manual-workflow).

## Running the tests locally

Most of CI can be reproduced from a checkout. On Linux:

```bash
cargo nextest run --profile ci                          # L1 + L2 on Mock
cargo check --examples                                  # L0, default features
cargo test --features e2e                               # E2E suites on Mock
bash scripts/run_mock_widget_examples.sh                # mock_* walkthroughs
cargo check --examples --features gtk-backend           # L0 GTK
xvfb-run -a cargo nextest run --profile ci --no-default-features --features gtk-backend,e2e -j 1   # L2 GTK
xvfb-run -a cargo test --features gtk-backend,e2e -- --nocapture                                  # GTK contracts + E2E
bash scripts/run_widget_examples_headless.sh            # L3 (needs Xvfb)
bash scripts/capture_gui_widget_screenshots.sh          # L4 (needs Xvfb, ImageMagick, xdotool or wmctrl)
bash scripts/verify_screenshot_manifest.sh              # L4 verify
python3 scripts/check_all.py                            # the repository checkers
```

GTK tests need process isolation, not only `--test-threads=1`: GTK must be initialised and used on one thread per test process. Nextest gives each test its own process, and `-j 1` keeps display-sensitive tests from overlapping.

On Windows, run the Win32 cell's commands from the matrix above. Native runtime and capture checks need the matching host: Windows for Win32, Linux with Xvfb for GTK 4, and a Mac for Cocoa. Installed Rust cross-targets can still check the libraries, examples and tests from another machine, but that only proves the code compiles.

### Stale example processes on Windows

A `gui_*` example that is still running holds `target\debug\examples\<name>.exe`, and the next build fails with `LNK1104: cannot open file`. The walkthrough runners and the Windows capture script close every example they start, including on failure and Ctrl+C. If one survives anyway (for example after an editor's stop button):

```powershell
powershell -NoProfile -File scripts\check_stale_target_processes.ps1          # report; exits 1 while blocked
powershell -NoProfile -File scripts\check_stale_target_processes.ps1 -Kill    # stop example blockers, keep editor servers
```

The checker lists every process whose executable lives under `target/` and spares editor-started `native-gui-mcp` servers unless `-IncludeEditorServers` is passed. On Linux, `pkill -f 'target/debug/examples'` does the same job.

## In-process E2E driver

The opt-in `e2e` feature adds an in-process driver: locators over the shared widget graph, session-bound handles, per-operation capabilities, and a refusal when an action cannot be performed with the requested input fidelity. On Mock, actions are reported as `Simulated`. On GTK, button clicks, committed text and checkbox changes go through the native controls and signals and are reported as `SemanticNative`. Win32 supports button clicks only, Cocoa returns explicit unsupported errors, and hardware input is not supported. See the [E2E guide](../guides/e2e-guide.md) for writing scenarios.

`gtk-backend` turns on `e2e` for the examples package, so one GTK test run covers both the GTK contracts and the E2E suites. The `gtk_native_contracts` test in `crates/native-gui/tests/gtk_contracts.rs` runs the native invariants and the E2E signal check on one thread so that two GTK main contexts never compete.

The same commands are available to agent tooling as `native-gui-mcp` lanes: `e2e_lib_tests`, `e2e_reference_suites`, `e2e_examples_check` and the Linux-only `gtk_e2e_contract`.

## Example walkthroughs

Every app example ships as a pair: a native `gui_*` shell and a headless `mock_*` walkthrough that drives the same app code on Mock. A walkthrough must exercise the workflows its native shell offers and exit non-zero when an assertion fails, so the docs cannot describe behaviour the examples never run. `python3 scripts/check_example_coverage.py` checks that every pair exists and is wired into the runners, and the Linux Mock cell runs every walkthrough with `scripts/run_mock_widget_examples.sh`. The [Examples Index](../examples-index.md) lists the pairs.

To check one app by hand:

```bash
cargo check --example gui_<app> --features gtk-backend   # or windows-backend / cocoa-backend
cargo run --example mock_<app>
```

A few native demos have no walkthrough because each shows a single feature already covered elsewhere; the coverage checker reports them as warnings rather than errors.

### Action showcase

A launch screenshot shows only an app's first frame. The action showcase gives each user-facing action its own capture, on sample data rich enough to show the result.

- **Tours.** Each showcased app declares a tour in `apps/native-gui-examples/examples/common/showcase_<app>.rs`: ordered steps with a trigger, an input script and an optional expected-text check. The runner in `common/showcase.rs` turns the inputs into the same `UiEvent`s a user would produce.
- **Headless check (L2).** `cargo test -p native-gui-examples --test showcase_tours` replays every step on Mock, fails when a menu item, button or file chooser has no step, and keeps `docs/screenshots/showcase.json` in sync (bless with `NATIVE_GUI_SHOWCASE_BLESS=1`).
- **Native capture (L3).** `NATIVE_GUI_SHOWCASE_LIST=1 <binary>` prints the step ids and `NATIVE_GUI_SHOWCASE_STEP=<id> <binary>` starts in that step's result. `bash scripts/capture_macos_screenshots.sh --showcase` captures every step into `docs/screenshots/macos/showcase/<app>/<step>.png`; add `--example <app> --step <id>` to re-capture single steps. `scripts/capture_linux_screenshots.sh` takes the same options, and the Windows script takes `-Showcase` and `-Step`.
- **Docs.** `python3 scripts/update_screenshot_gallery.py` renders [docs/showcase/](../showcase/README.md), one page per app.

## Rendering and GPU surfaces

### Canvas paint evidence

A stored canvas scene does not prove anything was drawn. These checks read back real pixels across show, replace, invalidate and resize:

| Backend | Command | Output | Runs in CI |
|---|---|---|---|
| Win32 | `cargo test -p native-gui-win32 --lib canvas_paint_evidence_captures_show_replace_invalidate_resize` | `target/canvas-evidence/win32/` | Yes, `win32-windows` |
| GTK scene | `bash scripts/capture_linux_canvas_scene_evidence.sh` | `target/canvas-evidence/gtk-scene/` | Yes, `gtk-ubuntu` |
| GTK CanvasSurface | `bash scripts/capture_linux_canvas_surface_evidence.sh` | `target/canvas-evidence/gtk/` | Yes, `gtk-ubuntu` |

The CanvasSurface check builds `gui_drawing_board` under Xvfb and checks an exact-colour stroke, a region that must match `apps/native-gui-examples/examples/assets/image.png` pixel for pixel, and an `xdotool` click that must paint at exactly the clicked pixel.

### GPU surface capability status

`VulkanCanvas` hosts a native Vulkan surface on Win32 and GTK 4; on macOS, `MetalCanvas` provides native Metal rendering. Capability discovery, diagnostic placeholders and the 2D fallback follow the [CAP-026 decision record](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-026-gpu-surface-contract.md). Applications call `Ui::gpu_surface_capabilities(...)` to see which GPU surface kinds a backend offers. See the [Vulkan surface guide](../guides/vulkan-surface.md) for usage.

## Screenshots and visual regression

| Lane | Capture command | Host |
|---|---|---|
| Linux / GTK 4 | `bash scripts/capture_linux_screenshots.sh` (apps) and `bash scripts/capture_gui_widget_screenshots.sh` (widgets) | Linux with Xvfb |
| Windows / Win32 | `powershell -ExecutionPolicy Bypass -File .\scripts\capture_windows_screenshots.ps1` | Windows |
| macOS / Cocoa | `bash scripts/capture_macos_screenshots.sh` | Mac |
| Web | `bash scripts/capture_web_screenshots.sh` | headless Firefox, WebAssembly build |
| TUI | `bash scripts/capture_tui_screenshots.sh` | any |

The app capture scripts accept `--example <name>` (`-Example` on Windows) to re-capture one example. The Web and TUI lanes follow the [TUI and Web screenshot capture contract](../design/tui-and-wasm-screenshot-contract.md). A missing TUI capture stays a pending cell; never copy a Web or desktop PNG into `docs/screenshots/tui/`.

After capturing, regenerate and verify the gallery:

```bash
python3 scripts/update_screenshot_gallery.py            # never hand-edit gallery rows
python3 scripts/update_screenshot_gallery.py --verify
bash scripts/verify_screenshot_manifest.sh
```

Two checks guard the screenshots:

- **Existence and integrity.** `scripts/verify_screenshot_manifest.sh` checks `docs/screenshots/widgets/manifest.json`: every `gui_widget_*.rs` example has exactly one entry, every captured entry has a valid PNG, and every gallery reference resolves. Only `gui_widget_color_dialog` and `gui_widget_font_dialog` may stay `pending`, because GTK has no native equivalent. The deliberately bare `gui_widget_window` capture may be a blank 640x480 frame.
- **Content drift.** The `visual-regression` job compares each committed capture with its blessed baseline in `docs/screenshots/baselines/`. The [Visual Regression Policy](visual-regression.md) covers thresholds, how to re-bless after an intended change, and local use.

### Adding a widget screenshot

1. Add `apps/native-gui-examples/examples/gui_widget_<name>.rs` (backend-feature-gated, with a fallback `main()`) and its `mock_widget_<name>.rs` twin.
2. Run `bash scripts/capture_gui_widget_screenshots.sh`. It needs GTK 4 development libraries, Xvfb, ImageMagick and `xdotool` or `wmctrl`, refuses to run outside Xvfb, and captures only the example's own window, so no other window can leak into the image. It writes the PNG and updates the manifest.
3. Run `python3 scripts/update_screenshot_gallery.py`, then `bash scripts/verify_screenshot_manifest.sh` until it passes.

## Accessibility

- **Automated.** The `mock_access` walkthrough checks roles, accessible names and descriptions, derived state and actions on Mock. On GTK, `xvfb-run -a cargo test -p native-gui --features gtk-backend,e2e --test gtk_contracts -- --nocapture` queries the AT-SPI tree with PyAT-SPI and checks text, value, focus and announcement events. This shows what the accessibility tree contains, not what a screen reader says.
- **Manual.** What Orca, VoiceOver and NVDA actually speak is checked by hand with the protocol and results in the [Screen reader audit](../screen-reader-audit.md).

## High-DPI

Scaling is checked by hand at 100%, 150% and 200% (and 125% where possible) on each platform. The [High-DPI guide](../guides/high-dpi.md#how-to-test) has the steps for each platform and what to look for. The committed gallery is captured at 100% on Windows and at 2x Retina on macOS.

## Benchmarks

- **In CI.** The `bench-budgets` job enforces the PRD performance budgets for the Mock engine, and the Mock cell runs `cargo bench --features bench --benches -- --test` as a smoke test.
- **By hand.** Startup, memory, binary size and data grid comparisons with other toolkits run on dedicated machines with the scripts in `scripts/benchmarks/`. Results and methods are in [BENCHMARKS.md](../../BENCHMARKS.md) and [docs/benchmarks/](../benchmarks/benchmark-results.md).

## Application host services

The optional `host` feature of `native-gui-web` adds the browser `AppHost` bridge. It is off by default; the base WebAssembly lane does not compile it.

| Check | Command |
|---|---|
| Host seam contracts | `cargo test -p native-gui-host` |
| Web bridge | `cargo test -p native-gui-web --features host` |
| WebAssembly host build | `cargo check --target wasm32-unknown-unknown -p native-gui-web --features host --example web_host_demo` |
| JavaScript adapters | `node --test crates/native-gui-web/web/host.test.mjs` |

The design is in the [HOST-001 decision record](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/host-001-app-host-service-seam.md).

## What is checked by hand

CI does not cover these, so they are run on real machines before a release:

- Cocoa runtime contracts, smoke binaries and macOS screenshots (MATRIX-007, above).
- Interactive Win32 behaviour beyond the scripted example runs.
- Windows and Linux app screenshots and the action showcase.
- Screen reader output on each platform.
- High-DPI scaling.
- Cross-toolkit benchmarks.
- GTK on Wayland (out of scope for CI).

## Adding a platform or backend

1. Add a `matrix.include` entry to the `test` job in `.github/workflows/ci.yml` (name, os, backend, features).
2. Add the backend's compile and test steps, guarded by its `matrix.backend` condition.
3. Add a `MATRIX-xxx` row to the table above with its test levels, and update Figure 1.
4. If the backend can capture screenshots, add its capture script and an output directory under `docs/screenshots/<platform>/`; the gallery generator picks the files up.
5. Add the new job as a required status check in the repository settings.
