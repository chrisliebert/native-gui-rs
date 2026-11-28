# Testing Matrix

Canonical current platform/backend test matrix for `native-gui`. This document is the single source of truth for what the desktop CI currently runs. Screenshots are not embedded here: every capture across the desktop, web, and terminal lanes lives in the single [Screenshot Gallery](../screenshot-gallery.md), generated from `docs/screenshots/manifest.json`. The [archived implementation plan](../archive/infrastructure-testing-matrix-1.md) records the matrix's original design; the live workflow is `.github/workflows/ci.yml`. Wayland headless execution (MATRIX-003) is out of scope as desktop CI explicitly targets X11 via Xvfb for deterministic display and capture harness support.

## Test levels

| Level | Name | What it verifies |
|---|---|---|
| L0 | Compile | `cargo check` — the crate and examples compile with the cell's feature set |
| L1 | Unit tests | `#[cfg(test)]` modules in `src/` |
| L2 | Mock functional tests | `crates/native-gui/tests/functional_flow.rs` against `MockBackend` (headless) |
| L3 | Native backend smoke | Compile with the native feature + headless launch-to-completion of `gui_*` examples |
| L4 | Screenshot capture | One screenshot per `gui_widget_*` feature, validated against the manifest |

## In-process E2E driver

The opt-in `e2e` feature provides shared-graph locators, session-bound handles,
per-operation capabilities and exact input-fidelity refusal. Mock actions
remain `Simulated`. GTK button clicks, committed text insertion and checkbox
changes report `SemanticNative` against native controls/signals. The repaired
adapter and facade feature wiring (B-909/B-918) passed the contract below on
2026-10-05 under WSL Ubuntu-24.04, GTK 4.14.5 and Xvfb (B-911).
Editable observations read live controls, not stale shared metadata. Win32 currently
implements button `BM_CLICK` only (cross-target compilation, runtime pending).
Cocoa and unmapped operations return explicit unsupported errors. Hardware
input is not supported; readiness failures currently error without auto-wait.
`gtk-backend` now enables `e2e` for both `native-gui` and `native-gui-examples`, so one
`cargo test --features gtk-backend` run executes the GTK contracts and every
E2E suite together.

```bash
cargo test --features e2e e2e::tests
xvfb-run -a cargo test --features gtk-backend -- --nocapture
```

The same commands are exposed to agent tooling as allowlisted `native-gui-mcp`
lanes: `e2e_lib_tests` (`cargo test --features e2e --lib`),
`e2e_reference_suites` (`cargo test --features e2e --test e2e_reference_suites`),
`e2e_examples_check` (`cargo check --examples --features e2e`), and the
Linux-only `gtk_e2e_contract` (the Xvfb GTK fixture above). `verification_plan`
routes `crates/native-gui-mock/src/e2e.rs`/`crates/native-gui-mock/src/e2e/**` and `crates/native-gui/tests/e2e_*.rs` to them, and
`run_lane` executes one with a pinned cwd, timeout, and capped output.

The GTK CI cell explicitly runs this command. The single `gtk_native_contracts`
test runs native invariants and `e2e_native_actions_use_signals_and_live_readback`
on one thread, preventing competing GTK main-context initialization. The latter
prints its named pass result under `--nocapture`; do not filter by that helper's
name, which is no longer a standalone Rust test.

Run the selected GTK fixture in its own process. Driver event slices are
limited to 64 events/5 ms and GTK polls use bounded GLib iterations; continuously
enqueued Mock events no longer prevent a wait deadline from expiring.
These cooperative bounds cannot preempt a blocking callback, task command,
or native signal handler. The watchdog/main-thread harness remains B-762.
Capture, dialogs, visual assertions and remaining actions remain
B-757 through B-767 and B-822; this is not complete native E2E parity.

## Platform/backend matrix

| Matrix Cell ID | OS Runner | Backend | Feature Flag | Test Level | Commands | Artifact | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| MATRIX-001 | ubuntu-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | `target/nextest/ci/junit.xml` | Live |
| MATRIX-002 | ubuntu-latest | GTK4 (X11) | `gtk-backend` | L0–L4 | `cargo check --examples --features gtk-backend`; `cargo nextest run --profile ci --no-default-features --features gtk-backend`; `bash scripts/run_widget_examples_headless.sh`; `bash scripts/capture_gui_widget_screenshots.sh`; `bash scripts/verify_screenshot_manifest.sh`; `bash scripts/capture_linux_canvas_scene_evidence.sh` | junit + `docs/screenshots/linux/widgets/*.png` + `docs/screenshots/widgets/manifest.json` | Live |
| MATRIX-003 | ubuntu-latest | GTK4 (Wayland) | `gtk-backend` | L0–L3 | `cargo check --examples --features gtk-backend` under `weston`/`wayland` headless | junit | Out of scope (desktop CI targets X11) |
| MATRIX-004 | windows-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Live |
| MATRIX-005 | windows-latest | Win32 | `windows-backend` | L0–L3 | `cargo check --examples --features windows-backend`; `cargo nextest run --profile ci --no-default-features --features windows-backend`; `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1` | junit | Live |
| MATRIX-006 | macos-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Live |
| MATRIX-007 | macos-latest | Cocoa (`objc2 0.6.4+`) | `cocoa-backend` | L0–L2 (CI); L0–L3 (macOS host) | `cargo nextest run --profile ci --no-default-features --features cocoa-backend`; `cargo test --features cocoa-backend` (headless unit/bridge suite + doctests, B-463); `cargo check --examples --features cocoa-backend`; host: `cargo test -p native-gui-cocoa --all-features --lib`, `cargo test -p native-gui --features cocoa-backend,e2e --test cocoa_contracts`, `cargo run -p native-gui-cocoa --example <smoke>`, `bash scripts/capture_macos_screenshots.sh` | junit + `docs/screenshots/macos/**/*.png` + `docs/screenshots/manifest.json` | Live (CI runs L0–L2; Apple Silicon macOS host runtime-verified across `native-gui-cocoa` unit/feature slices, `cocoa_contracts`, and 5 main-thread smoke binaries under `crates/native-gui-cocoa/examples/`; window-scoped Retina captures at 75/76 gallery examples — 98.7%, `gui_widget_vulkan_canvas` explicitly unsupported, `gui_widget_metal_canvas` captured — plus action showcase captures; parity & showcase recapture open under `B-1735`–`B-1738`) |

![Configured CI levels: Linux GTK4 X11 L0–L4, Win32 L0–L3, and the three Mock cells plus Cocoa L0–L2.](../visualizations/ci-test-levels.svg)
*Figure 1: Configured CI job levels from the matrix table (CI snapshot; host-run Cocoa L3 smoke/contracts and window-scoped captures are recorded in the MATRIX-007 Status column). A plus means configured in that CI cell; a dash means not configured in CI, not unsupported or failed.*

The heatmap summarizes the configured **CI job levels**, not all host-run evidence in the
**Status** column. Host-run Cocoa runtime contracts, standalone smoke executables,
and window-scoped Retina captures (`75/76` gallery examples) are valid Apple Silicon
native evidence tracked in MATRIX-007, while the GitHub Actions `cocoa-macos` cell
stays L0–L2 headless (and `.github/workflows/ci.yml:4-8` `push`/`pull_request` triggers remain gated under `B-1734`).
MATRIX-003 (Wayland) is omitted because it is out of scope. Keep the table as
the source of truth; update this snapshot when configured CI levels change.

### Label alignment and wrapping

The shared setters and Mock state are covered by
`functional_setter_guard_matrix_follows_applicability_table` and the
transactional refusal test. GTK's native mapping is exercised under Xvfb,
including mode persistence across `set_size`. Win32 uses measured GDI line
breaks and cross-target compilation, but its interactive behavior still needs
Windows runtime verification. Cocoa returns typed `GuiError::UnsupportedCapability` for `label_alignment` and
`label_wrap`; cross-platform layouts use standard container and text alignment.

### GPU surface capability status

The `VulkanCanvas` host-surface API provides native Vulkan paths on Win32 and
GTK4, while Cocoa provides native Apple Metal rendering via `MetalCanvas`.
Capability discovery, typed GPU-surface capability reporting, automatic
diagnostic placeholders, and 2D fallback follow the CAP-026 contract (delivered in B-719);
see the [CAP-026 decision record](../decisions/cap-026-gpu-surface-contract.md).
Applications query `Ui::gpu_surface_capabilities(...)` to inspect available GPU surface kinds per backend.

### Canvas paint evidence

A stored canvas scene is not render evidence. Canvas paint evidence verifies real pixel rendering across state transitions and surfaces through runtime harnesses and capture scripts.

#### Win32 canvas paint evidence (DRAW-001c / B-203)

- **Command**: `cargo test --features windows-backend canvas_paint_evidence_captures_show_replace_invalidate_resize`
- **Artifact directory**: `target/canvas-evidence/win32/` (`01-show.png`, `02-replace.png`, `03-invalidate.png`, `04-resize.png`)
- **Assertion**: Asserts painted colors per stage via `BitBlt` capture — scene present after show, replaced shape gone, invalidation byte-identical, and background filling enlarged client area.

<details>
<summary>Win32 execution details</summary>

Defined in `crates/native-gui-win32/src/lib.rs` (DRAW-001c / B-203): the runtime harness drives Canvas through show, scene replacement, forced invalidation, and resize, capturing real pixels to verify the Win32 painting lifecycle without relying on stored heuristics.
</details>

#### GTK scene paint evidence (DRAW-001d / B-356)

- **Command**: `bash scripts/capture_linux_canvas_scene_evidence.sh`
- **Artifact directory**: `target/canvas-evidence/gtk-scene/` (`01-show-red.png`, `02-replace-blue.png`, `03-invalidate-blue.png`, `04-resize-blue.png`)
- **Assertion**: Asserts expected color per stage under Xvfb (polling each expected color before asserting) so a stored scene cannot silently pass as render evidence.

<details>
<summary>GTK scene execution details</summary>

Owned by DRAW-001d (B-356, runtime-verified on Ubuntu 24.04 / GTK 4.14.5): builds the WYSIWYG fixture under Xvfb and produces the comparable MATRIX-002 artifacts to Win32. The CI `gtk` cell runs this script next to the CanvasSurface evidence step.
</details>

#### GTK CanvasSurface paint evidence (PA-101c / B-303)

- **Command**: `bash scripts/capture_linux_canvas_surface_evidence.sh`
- **Artifact directory**: `target/canvas-evidence/gtk/` (`gui_drawing_board_surface.png`, `gui_drawing_board_surface_post_click.png`)
- **Assertion**: Deterministic pixel validation against `NATIVE_GUI_PAINT_SELF_DEMO` fixture — stroke connected component spanning (8,8)..(312,192), 120x40 region pixel-identical to `apps/native-gui-examples/examples/assets/image.png`, and pointer-to-dab mapping at (250,60).

<details>
<summary>GTK CanvasSurface execution details</summary>

Owned by PA-101c (B-303): builds `gui_drawing_board` with `gtk-backend` and launches under Xvfb. Instead of a non-blank heuristic, it verifies:
1. Exact-colour connected component stroke spanning image (8,8)..(312,192), which also locates the canvas.
2. Diagonal-free 120x40 canvas region matching `apps/native-gui-examples/examples/assets/image.png` pixel-for-pixel (catches injected editor grid, scaling, or stale surface).
3. X11 `xdotool` click at image (250,60) paints dab at exactly that pixel (pointer-to-pixel mapping). The post-click frame is saved beside the base capture (`gui_drawing_board_surface_post_click.png`). Run by the `gtk-ubuntu` CI cell with `xdotool`.
</details>

### Local parity

Reproduce the runnable cells on this machine in order:

```bash
cargo nextest run --profile ci                          # L1+L2 Mock
cargo check --examples                                  # L0 (default)
cargo check --examples --features gtk-backend           # L0 GTK
xvfb-run -a cargo nextest run --profile ci --no-default-features --features gtk-backend -j 1  # L2 GTK
bash scripts/run_widget_examples_headless.sh            # L3 (needs xvfb)
bash scripts/capture_gui_widget_screenshots.sh          # L4 (needs xvfb + ImageMagick + xdotool/wmctrl)
bash scripts/verify_screenshot_manifest.sh              # L4 verify
```

GTK tests require **process isolation**, not merely `cargo test
-- --test-threads=1`: GTK initialization and widget access must stay on one
thread per test process. Nextest provides that isolation; `-j 1` also keeps
display-sensitive native interactions serialized.

Windows, Linux GTK4, and macOS Cocoa runtime/capture cells require their respective native hosts (`windows-latest` / Windows for Win32, `ubuntu-latest` / Linux Xvfb for GTK4, Apple Silicon macOS for Cocoa), and live Web browser captures require headless Firefox + WebDriver BiDi (`scripts/capture_web_screenshots.sh`). Installed Rust cross-targets can check libraries, examples, and tests off-host (`compile-only`), which never establishes native event, rendering, or screenshot evidence on an off-host machine.

### Stale example processes (LNK1104 class)

A `gui_*` example left running holds `target\debug\examples\<name>.exe` and makes the next link step fail with `LNK1104: cannot open file` (B-481). The walkthrough runners (`scripts/run_widget_examples.sh`, `run_widget_examples_headless.sh`, `run_mock_widget_examples.sh`) and the Windows capture script tear down every example they spawn on all exit paths — normal completion, a failing example, Ctrl+C, SIGTERM/HUP — so an interrupted run no longer leaves one behind (B-566).

Recover a process that survived anyway (an editor stop button, a killed shell):

```powershell
powershell -NoProfile -File scripts\check_stale_target_processes.ps1          # report; exits 1 while blocked
powershell -NoProfile -File scripts\check_stale_target_processes.ps1 -Kill    # stop example blockers, keep editor servers
```

The checker reports every process whose executable lives under `target/`, classifies it (example, editor server, other), and spares editor-spawned `native-gui-mcp` servers unless `-IncludeEditorServers` is also passed. On WSL/Linux the equivalents are `pkill -f 'target/debug/examples'` or `fuser -k` on the binary path; then re-run the blocked link step.

## App-style example coverage

App examples ship as `gui_*`/`mock_*` pairs (PRD §7.1). The headless `mock_*` twins run under default features in CI via `scripts/run_mock_widget_examples.sh`; the `gui_*` entries run in L3 via the native run scripts.

| App | Native | Mock walkthrough |
|---|---|---|
| TODO board | `gui_todo_board` | `mock_todo_board` |
| File manager | `gui_file_manager` | `mock_file_manager` |
| Text Editor | `gui_text_editor` | `mock_text_editor` |
| Calculator | `gui_calculator` | `mock_calculator` |
| WYSIWYG designer | `gui_wysiwyg_editor` | `mock_wysiwyg_editor` |
| Controls lab | `gui_controls_lab` | `mock_controls_lab` |
| Preferences | `gui_preferences` | `mock_preferences` |
| Wizard | `gui_wizard` | `mock_wizard` |
| Calendar planner | `gui_calendar_planner` | `mock_calendar_planner` |
| Spreadsheet | `gui_spreadsheet` | `mock_spreadsheet` |
| Example browser | `gui_example_browser` | `mock_example_browser` |
| Folder watcher | `gui_folder_watcher` | `mock_folder_watcher` |
| Drawing Board | `gui_drawing_board` | `mock_drawing_board` |
| Photo gallery | `gui_photo_gallery` | `mock_photo_gallery` |
| Background tasks | `gui_background_tasks` | `mock_background_tasks` |
| Process monitor | `gui_process_monitor` | `mock_process_monitor` |
| Tab order | `gui_taborder` | `mock_taborder` |
| Keyboard / IME | `gui_keyboard` | `mock_keyboard` |
| Accessibility | `gui_access` | `mock_access` |

The WYSIWYG pair specifically covers the editor loop: select a palette row,
place the armed widget on the Canvas, select an existing node by hit-test,
render its selection frame and handles, undo/redo the document command,
crash-recover the committed design through the autosave journal (PLAN-003),
and round-trip the result through `.native-gui-design.json`. The focused checks are:

```bash
cargo check --example gui_wysiwyg_editor --features gtk-backend
cargo run --example mock_wysiwyg_editor
```

### Builder capture evidence (PLAN-011 / B-302)

The builder (`gui_wysiwyg_editor`) owes a per-release evidence pair (builder
plan Bet 5): an editor plus preview screenshot on every lane that can run it,
refreshed with the release and view-checked against the polish registry
(`docs/roadmaps/wysiwyg-builder-five-year-plan.md` section 6.3). Editor captures are the
standard lane cells and refresh like any other app:

```bash
# Windows (native; the script builds with the backend feature itself)
powershell -ExecutionPolicy Bypass -File .\scripts\capture_windows_screenshots.ps1 -Example gui_wysiwyg_editor
# macOS (native Apple Silicon / Cocoa; window-scoped CGID capture)
bash scripts/capture_macos_screenshots.sh --example gui_wysiwyg_editor
# Linux (Xvfb; on the project's WSL lane export CARGO_TARGET_DIR=/root/native-gui-target first)
bash scripts/capture_linux_screenshots.sh --example gui_wysiwyg_editor
```

macOS requires a real macOS host (`scripts/capture_macos_screenshots.sh`); the window-scoped capture lane is live (`75/76` gallery examples captured, including `docs/screenshots/macos/apps/gui_wysiwyg_editor.png`), while off-Mac hosts remain compile-only.

The preview window (`View > Run Preview` opens a second native window rendered
from the same design) has no capture hook yet. A scripted run can open and
capture it: on Win32, walk the menu bar for the item whose label contains
`Run Preview` and post its `WM_COMMAND` (posting a `File > Templates` entry
first seeds a non-empty design so the preview shows real content); on GTK the
`View` popup is a real X window (`Run Preview` is its first item) reachable
with coordinate clicks. Both routes were proven in scratch probes on
2026-09-25; runner support is B-577. Until it lands, capture the preview
window manually on each lane and keep the pair with the release evidence.

Viewer checks before signing a release (apply to both captures):

- every workspace pane is present (palette, tree, canvas, inspector, tab strip) and none is clipped or collapsed (shell-layout registry item, closed on Win32 by B-252);
- text is not cut off at pane or window edges and panes do not overlap;
- themed foreground/background pairs stay token-correct (contrast registry item B-253);
- the frame matches the current example (workspace shell, tab count, status line `n node(s)`) rather than a pre-release state (stale-screenshot item B-254);
- finish with `bash scripts/verify_screenshot_manifest.sh` and `python scripts/update_screenshot_gallery.py --verify`.

Current evidence: editor cells are captured across Windows, macOS (`docs/screenshots/macos/apps/gui_wysiwyg_editor.png`), and Linux; the separate `gui_wysiwyg_editor_preview.png` evidence pairs exist on Windows and Linux until B-577 extends preview hooks.

The controls-lab pair covers catalog filtering (search + category), row selection,
preview state changes (text/value/enabled/visible), event-log formatting, and
widget lifecycle on the shared API. The focused checks are:

```bash
cargo check --example gui_controls_lab --features gtk-backend
cargo run --example mock_controls_lab
```

The example-browser pair covers catalog loading from this checkout (manifest
merge, category partition, search, doc-header and About dedupe, text wrapping,
cross-platform screenshot fallback, launch command lines including
`vulkan-demo`) and drives the same `App` on Mock in dry-run mode: filter chips,
search, row selection, the detail card, single-launch on activation, and the
empty-search card. GTK runtime was verified under Xvfb (single launch per
activation, "closed." status after a graceful child close); interactive automated
E2E testing expansion across Win32 and Cocoa is tracked in the backlog (B-1476).

```bash
cargo check --example gui_example_browser --features gtk-backend
cargo run --example mock_example_browser
```

The preferences pair covers defaults, per-field validation, reset/revert, dirty
tracking, atomic save/load under `Ui::app_data_dir()`, foreign schema versions,
and failed writes. The focused checks are:

```bash
cargo check --example gui_preferences --features gtk-backend
cargo run --example mock_preferences
cargo check --example gui_calendar_planner --features gtk-backend
cargo run --example mock_calendar_planner
```

The spreadsheet pair covers the DataGrid inline editors: per-column cell editors
(text, number, boolean), Enter-commit and Escape-cancel semantics, read-only
header/totals cells, header and totals formatting, and derived row/grand totals.
The focused checks are:

```bash
cargo check --example gui_spreadsheet --features gtk-backend
cargo run --example mock_spreadsheet
```

The folder-watcher pair covers background streaming through `UiProxy`: classified
change events, per-path debouncing (coalesce, replace, cancel), pause as a drop
policy, teardown stale rejection, and the std-only snapshot source. The focused
checks are:

```bash
cargo check --example gui_folder_watcher --features gtk-backend
cargo run --example mock_folder_watcher
```

The wizard pair covers the composition-only multi-step flow: per-page validation
(each reason), blocked forward navigation that keeps the answers, conditional
routing (paid plans visit billing, free plans skip it), Back mirroring the route,
the review gate and commit, cancellation, and the masked summary. The focused
checks are:

```bash
cargo check --example gui_wizard --features gtk-backend
cargo run --example mock_wizard
```

The background-tasks pair covers the `UiProxy` contract: FIFO command
application, bounded-queue overflow and recovery, cancellation before and
mid-run, `Progress`/`Finished` lifecycle events, duplicate completion,
stale-widget rejection, and teardown (posts fail closed, workers exit
quietly). The focused checks are:

```bash
cargo check --example gui_background_tasks --features gtk-backend
cargo run --example mock_background_tasks
```

The tab-order pair covers the CAP-002 focus contract: creation-order
traversal, wrap-around in both directions, disabled-widget and
disabled-subtree skipping, `set_focusable` overrides, focus gain/loss events,
focus removal, and the rendered status/order/log lines. The keyboard pair
covers the CAP-002c event contract: `KeyDown` → `Char` → `KeyUp` ordering,
modifier strokes without commits, the IME preedit lifecycle
(`CompositionChanged(Some)` … commit … `None`), the guard rules (duplicate end
marker, stray `KeyUp`), log capping, and rendered counters. The focused
checks are:

```bash
cargo check --example gui_taborder --features gtk-backend
cargo check --example gui_keyboard --features gtk-backend
cargo run --example mock_taborder
cargo run --example mock_keyboard
```

The accessibility pair covers the CAP-001 metadata contract: portable role
mapping for every control, accessible name/description round trips, the
derived `enabled`/`checked`/`selected` state, the role action vocabulary, the
live inspector readout, and the state flip when the Disable-Delete checkbox
drives `set_enabled`. GTK4 dynamic accessibility is covered separately in
`crates/native-gui/tests/gtk_contracts.rs`: under GTK 4.14+ and Xvfb, PyAT-SPI queried the updated
text and values and observed text-change, accessible-value, focused-state, and
announcement events. This is protocol-level evidence, not verification of
spoken output from Orca. The focused checks are:

```bash
cargo check --example gui_access --features gtk-backend
cargo run --example mock_access
xvfb-run -a cargo test --no-default-features --features gtk-backend --test gtk_contracts
```

The notepad pair covers the document lifecycle on the shared API: New/Open/
Save/Save As with the dirty guard, bounded undo/redo whose edit groups commit at
command boundaries (a typing burst is one step), content-based dirty tracking
that clears on undoing back to the saved text and restores on redo, find/replace
(wrap-around search, case sensitivity, non-overlapping counts, replace-all
results), and the versioned recent-files MRU (dedupe, cap, persistence, foreign
schema rejection). The focused checks are:

```bash
cargo check --example gui_text_editor --features gtk-backend
cargo run --example mock_text_editor
cargo test --example mock_text_editor -- text_editor_core
xvfb-run -a cargo test --no-default-features --features gtk-backend --lib computed_notepad_layout_expands_editor_without_flow_offset
```

The GTK contract test also covers the mapped Notepad allocation: the first
frame's actual client size replaces the seed layout, and the text editor grows
with that allocation without receiving a duplicate flow-position margin.
`WindowResized` is emitted for the initial mapped size and later allocation
changes; it is not evidence of Orca speech.
After these regressions passed, the canonical Linux Notepad capture was
refreshed and visually compared with the Windows and macOS captures. The editor
fills the GTK client area; platform-specific capture dimensions are not a
pixel-parity claim.

The photo gallery pair covers the PG-113/PG-114 flow on the shipped shell:
folder scan with asynchronous thumbnails, paged grid navigation and tile
selection, filters/search/sorts, ratings and favorites persisted through the
versioned store, the full-area viewer (fit/1:1, wrap navigation), and the
slideshow machine — the Mock walkthrough is the CI oracle. The focused checks
are:

```bash
cargo check --example gui_photo_gallery --features gtk-backend
cargo run --example mock_photo_gallery
```

Screenshot runs must pin the scanned folder with `NATIVE_GUI_GALLERY_FOLDER=<dir>`;
the shell otherwise falls back to the machine's personal `Pictures` folder.
The Windows capture script does this automatically (GALLERY-013 / B-363): it
seeds a deterministic 12-image sample set under `target/capture-samples/`,
pins `APPDATA` to `target/capture-appdata/` (so persisted ratings/settings
stay out of the real profile), and restores both afterwards. The same script
seeds a `native-gui-capture-fixture` tree under the shared `Public` profile and
points `gui_file_manager` at it with `NATIVE_GUI_FILE_MANAGER_FOLDER` (GALLERY-016 /
B-366) — no personal user name appears in the breadcrumb or path input — and
deletes it after the capture.

### The example contract

App pairs are contracts, not showcases (IRB-006 / B-432): a `mock_*` walkthrough
must exercise the workflows its native shell exposes and exit non-zero when an
assertion fails, so the matrices, PRDs, and galleries cannot describe behavior the
examples do not execute. Generated enforcement: `python
scripts/check_example_coverage.py` checks twin existence and runner wiring, and
CI's `Run Mock example walkthroughs (B-432)` step executes
`scripts/run_mock_widget_examples.sh` on the Linux Mock cell.

Walkthrough inventory re-verified 2026-09-23 (B-432 audit; counts are each
walkthrough's own PASS/FAIL totals, run with default features):

| Walkthrough | Scenarios | Notes |
|---|---:|---|
| `mock_access` | 19 | |
| `mock_artprov` | 21 | |
| `mock_background_tasks` | 39 | |
| `mock_calculator` | 14 | |
| `mock_calendar_planner` | 9 | |
| `mock_example_browser` | 29 | added 2026-10-03 with the Example Browser |
| `mock_controls_lab` | 34 | the audit's one live find: the stale "six layout widgets" assertion now checks the seven Layout names (`Toolbar` joined the catalog) |
| `mock_file_manager` | 15 | the last two scenarios drive real worker threads through the `UiProxy`/`TaskToken` pipeline (`B-487`) |
| `mock_folder_watcher` | 8 | |
| `mock_keyboard` | 30 | |
| `mock_notepad` | 15 | |
| `mock_paint` | 24 | |
| `mock_photo_gallery` | 32 | |
| `mock_preferences` | 24 | |
| `mock_process_monitor` | 33 | |
| `mock_spreadsheet` | 10 | |
| `mock_taborder` | 28 | |
| `mock_todo_board` | summary-only | internal asserts plus a `flow OK` line; exits non-zero on failure |
| `mock_wizard` | 56 | |
| `mock_wysiwyg_editor` | 21 | |

Demo-only natives without a headless twin — `gui_declarative_demo`,
`gui_event_dispatch`, `gui_menu_example`, `gui_multi_widget`, `gui_spin_control`,
and `gui_gpu_paint` — are reported by the coverage checker as warnings, not
errors: each renders a single feature and is covered by the widget/feature
walkthroughs it points at. PRD §7.1's pairing metric counts widget examples plus
the app pairs listed above; it is not a blanket claim over every `gui_*` binary.

## Screenshots

Per-widget captures are not embedded here. Every `gui_widget_*` capture — with
its per-lane status and the rest of the five-platform matrix — lives in the
single [Screenshot Gallery](../screenshot-gallery.md#core-widget-matrix),
generated from `docs/screenshots/manifest.json`. To add or re-capture one, see
[How to add a feature screenshot](#how-to-add-a-feature-screenshot).

Two tracked PNGs live under `docs/screenshots/` deliberately outside the
manifest: they are evidence pairs rather than lane cells, and the generator's
example catalogue has no id for them. The two
`apps/gui_wysiwyg_editor_preview.png` captures (Linux and Windows) are the
B-577 builder-preview half of the PLAN-011 pair described in
[Builder capture evidence](#builder-capture-evidence-plan-011--b-302).
The former Linux alternate `gui_widget_background_colors_000.png` was
removed (B-1596). `update_screenshot_gallery.py --verify` neither requires
nor lists the remaining preview captures; `docs/screenshots/blog/*.png` (book
and blog illustrations) is out of the gallery for the same reason.

## Application host services (`HOST-001`)

The optional `native-gui-web/host` feature adds the browser `AppHost` bridge.
It is off by default; the base WASM lane does not compile it and `run_web`
remains host-free.

| Lane | Command | What it proves |
|---|---|---|
| Host seam contracts | `cargo test -p native-gui-host` | `AppHost`, `LocalHost`, `MockHost`, `HostRunner`, command queue, capability gating on Mock |
| Web bridge | `cargo test -p native-gui-web --features host` | JS-host stub and runner wiring compile and pass off-browser |
| WASM host compile | `cargo check --target wasm32-unknown-unknown -p native-gui-web --features host --example web_host_demo` | The opt-in bridge and host demo compile for wasm32 |
| JS adapters | `node --test crates/native-gui-web/web/host.test.mjs` | Local host and MCP Streamable HTTP (JSON/SSE), session header, allowlist, and error mapping |

MCP is a service provider, not a `Backend`. The adapters run in the page; a
full-stack lane is completed when a fixture BFF/MCP server and a browser
settle signal are wired (the transport and settle design is in
[HOST-001](../decisions/host-001-app-host-service-seam.md) and the
[Web backend spec](../design/wasm-dom-backend.md#8-application-host-services-and-full-stack-mode-host-001)).

### Web and TUI capture commands

The Web and TUI lanes capture bare-mode, fixed-viewport frames and share the
settle and serialization rules in the
[TUI and Web screenshot capture contract](../design/tui-and-wasm-screenshot-contract.md).
Both scripts read example ids from `docs/screenshots/manifest.json`:

```bash
./scripts/capture_web_screenshots.sh   # Web: headless browser, real WASM example mount
./scripts/capture_tui_screenshots.sh   # TUI: headless cell-grid runner -> PNG (B-1190)
```

A missing TUI capture is marked as a pending cell; never copy a Web
or desktop PNG into `docs/screenshots/tui/`. Regenerate and verify the gallery
with `python scripts/update_screenshot_gallery.py` and
`python scripts/update_screenshot_gallery.py --verify`.

Both lanes are content-drift checked against committed baselines, and both run
by default alongside the platform lanes. The Web baseline
(`docs/screenshots/baselines/web.json`) keeps the platform tolerance of 6/64
bits because it is a real browser render; the TUI baseline
(`docs/screenshots/baselines/tui.json`) uses 0/64 bits because the runner
rasterizes a deterministic 80x24 cell grid (640x384) with an embedded bitmap
font, so identical pixels are expected. Re-bless only after an intentional,
reviewed re-capture, following the update review flow in the
[Visual Regression Policy](visual-regression.md):

```bash
python3 scripts/visual_regression.py --lanes web,tui            # check both lanes
python3 scripts/visual_regression.py --update --lanes web,tui   # bless from committed captures
```

### Action showcase (one screenshot per action, B-1037/B-1038)

A launch screenshot shows an app's first frame only. The action showcase
documents **every** user-facing action with its own capture, on sample data
rich enough to make the result legible (for example, *View › ER Diagram* in
SQLite Explorer gets a screenshot of just the diagram).

- **Tours.** Each showcased app declares a tour in
  `apps/native-gui-examples/examples/common/showcase_<app>.rs`: an ordered list of
  steps (id, title, trigger, description, an input script, and an optional
  expected-text check), plus the sample data the app opens. The runner,
  `common/showcase.rs`, turns inputs into the same `UiEvent`s a user produces
  and dispatches them through the app's own handler — no test-only code path.
- **Headless proof (L2).** `cargo test -p native-gui-examples --test showcase_tours`
  replays every step on Mock and asserts its expectation. It also fails when a
  menu item, button, or file-chooser has no step (toolbar buttons that duplicate
  a menu command must leave identical visible state, and are checked as
  *twins*), and keeps the catalog `docs/screenshots/showcase.json` in sync
  (bless with `NATIVE_GUI_SHOWCASE_BLESS=1`).
- **Native capture (L3).** `NATIVE_GUI_SHOWCASE_LIST=1 <binary>` prints the step ids;
  `NATIVE_GUI_SHOWCASE_STEP=<id> <binary>` starts in that step's result state.
  `bash scripts/capture_macos_screenshots.sh --showcase` captures every step of
  every tour-enabled example into
  `docs/screenshots/macos/showcase/<app>/<step>.png`; add
  `--example <app> --step <id>` (repeatable) to re-capture single steps.
  GTK and Win32 lanes are
  tracked by B-1042.
- **Docs.** `python scripts/update_screenshot_gallery.py` renders
  [docs/showcase/](../showcase/README.md), one page per app with every action
  and its per-platform capture or an explicit pending marker; `--verify`
  fails on stale pages, orphan captures, and corrupt PNGs.

SQLite Explorer (21 actions, Northwind Outfitters sample database) and CSV
Workbench (15 actions, bundled `sales_pipeline.csv`) are the pilots; the
remaining apps are tracked by B-1039–B-1043.

## Screenshot manifest

`docs/screenshots/widgets/manifest.json` records one entry per feature. Schema:

```json
{
  "features": [
    {
      "feature": "gui_widget_button",
      "screenshot": "screenshots/linux/widgets/gui_widget_button.png",
      "status": "captured"
    }
  ]
}
```

Rules:

- Every `gui_widget_*.rs` example has exactly one manifest entry. After the L4 step, all GTK-supported cells are `captured` with an existing PNG.
- The GTK-unsupported `gui_widget_color_dialog` and `gui_widget_font_dialog` cells may remain `pending` without an image; no other pending cell is accepted.
- The intentionally bare `gui_widget_window` capture may be uniform or smaller than 200 bytes only when its decoded PNG dimensions are exactly 640x480.
- Every image reference in the [Screenshot Gallery](../screenshot-gallery.md) must resolve to a manifest entry.
- `scripts/verify_screenshot_manifest.sh` enforces these exceptions and all other manifest checks strictly.
- Content drift (a capture that still exists but no longer matches its blessed baseline) is enforced separately by the [Visual Regression Policy](visual-regression.md) and the `visual-regression` CI job (`scripts/visual_regression.py`).

## How to add a feature screenshot

1. Add the example `apps/native-gui-examples/examples/gui_widget_<name>.rs` (native, backend-feature-gated, fallback `main()`).
2. Run `bash scripts/capture_gui_widget_screenshots.sh` — requires GTK4 dev libraries, `xvfb`, ImageMagick, and `xdotool` (or `wmctrl`). The script refuses to run outside Xvfb and captures only the launched example's own window (located by PID), so editor/desktop windows can never leak into a capture. It writes the PNG and updates `manifest.json`.
3. Regenerate the gallery and manifests with `python scripts/update_screenshot_gallery.py` so the new capture is picked up automatically; never hand-edit gallery rows.
4. Re-run `bash scripts/verify_screenshot_manifest.sh` until it passes.

## How to add a new platform/backend

1. Add a `matrix.include` entry to `.github/workflows/ci.yml` (name, os, backend, features).
2. Add the native-feature compile/test steps for that backend, guarded by the backend's matrix condition.
3. Add a new `MATRIX-xxx` row to the matrix table above with its test levels.
4. If the backend is a capture lane, add its capture script and output directory under `docs/screenshots/<platform>/`; the generator picks captured files up automatically.
5. Link the new job as a required status check in the repository settings.

## 2026-10-03 continuation evidence

Wave 15 and Wave 16 passed default tests/examples and process-isolated GTK
nextest (final591/591). Focused CSV parser24/24 and designer export75/75 cover
real-file and generated-project workflows, not complete CSV/log/rename apps.
Both Linux capture scripts ran serially; gallery and legacy manifest verify.
Win32 strict unsafe-operation and Cocoa lib/examples/tests cross-checks plus
Cocoa all-target clippy passed at the Wave15 gate; these are not native runtime
evidence. New CSV dev dependencies have not had a final cross-target rerun.

Further compilation is resource-gated by B-752: only about1.3GiB remains free
on this shared filesystem. Preserve source changes and existing caches until
dedicated capacity or a named cleanup scope is approved. Huge CSV stress
fixtures remain separately consent/capacity-gated by B-707/B-708.
