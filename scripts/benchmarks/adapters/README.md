# BENCH-003 / BENCH-004 Benchmark Task Adapters

This package contains deterministic workload/protocol fixtures for the competitive
Rust GUI benchmark suite ([`BENCH-001/1.0.0`](../../../docs/prds/competitive-task-benchmarks/contract-v1.md)).
It does not implement native form, table or log applications. The framework
metadata below describes intended substrates, not verified adapter support.
Native W1-W3 adapters remain an implementation prerequisite for B-775/B-780.

All Python fixtures require `--synthetic` or a start request with the exact
JSON boolean `"synthetic": true`. The five standalone form entrypoints also
require that request. Missing, false or malformed requests fail before emitting
markers or writing output. Synthetic presentation is labeled
`synthetic-fixture`, never compositor-confirmed/external evidence, so these
fixtures cannot enter scored native results (B-1067).

The [shared Rust W1 core](../task-core/README.md) (B-1069) supplies typed form
computation for native-adapter development. Its diagnostic process matches
every frozen checkpoint against this package's independent Python oracle.
It does not provide native controls, file durability or measurement evidence;
the five form entrypoints remain fixture-only until those are implemented.

## Intended Frameworks and Native Dependencies

| Framework | Backend | Renderer | Linux System Dependencies | UI Implementation Path | Missing Capability Cells |
|---|---|---|---|---|---|
| **native-gui** | `gtk4` | `native-gtk` | `libgtk-4-dev`, `glib-2.0`, `gobject-2.0` | `native_gui::Ui<Backend>` manager with native GTK4 controls | None in W1 form |
| **egui** (`eframe`) | `glow` | `immediate-opengl` | `libx11-dev`, `libwayland-dev`, `libgl-dev` | `eframe` window + `egui::Context` immediate-mode frame | Native OS controls, native accessibility tree on Linux |
| **iced** | `tiny-skia` / `wgpu` | `software-skia` | `libx11-dev`, `libwayland-dev`, `libxkbcommon-dev` | Elm-architecture retained widget tree | Native OS controls, native window focus traversal hook |
| **slint** | `winit` | `femtovg` | `fontconfig`, `libx11-dev`, `libxkbcommon-dev` | Slint markup property binding and components | Native OS controls on Linux (custom FemtoVG renderer) |
| **fltk-rs** | `fltk-sys` | `x11-cairo` | `libx11-dev`, `libxext-dev`, `libxft-dev`, `cairo`, `pango` | FLTK C++ widget tree (`Input`, `CheckButton`, `Choice`, etc.) | Modern Wayland native subsurfaces, system dark mode without XSettings |
| **tauri** | `webkit2gtk-4.1` | `webkitgtk` | `libwebkit2gtk-4.1-dev`, `javascriptcoregtk-4.1` | Webview DOM form with IPC command bridge | Zero-cost in-process widget layout, direct compositor sync |

## Workload Adapters

### W1: Settings Form (`form_adapter.py`)
- 40 fields across 10 groups: text, checkbox, integer, choice (A/B/C).
- Validation: text trimmed and non-empty (`"required"`), integer 0..100 (`"range"`), Save button enabled iff all valid.
- Trace: 1,000 edits (checking validation at each step), 20 repairs, focus, 40 tab transitions, shift-tab, resizes, save.
- Output: atomic JSON file write with `fsync`, verifying durable output and exact agreement with `w1_oracle_final()`.
- Fingerprint: `742fc84974d9cfeb` (1,065 semantic records).

### W2: Data Table Browser (`table_adapter.py`)
- 10k and 100k row scales x 8 columns, resident profile, seed 770.
- Operations: filter (`r % 10 == 0`), multi-column stable sort, 1,000 sequential scrolls, 1,000 jumps, select, 100 cell edits, full export.
- Verifies full row digests, exact viewport access, and visible `"Exported <M>"`.

### W3: Live Log Viewer (`log_adapter.py`)
- 100k and 1m initial lines, seed 771.
- Operations: 600 batches of 100 lines at 100 ms period, FIFO queue capacity 10, interleaved W1 probes, searches for `"ERROR"`, scrolls, and zero-drop verification.

## Tauri Task Adapters & Webview Provenance (BENCH-010 / B-780)

Standalone comparator adapters for Tauri 2.x are implemented under `scripts/benchmarks/apps/`:
- `tauri-min`: Bare-window startup and memory comparator (`W5`/`W6`).
- `tauri-form`: Settings form adapter with 40 fields across 10 groups, real-time validation, and atomic fsync output (`W1`).
- `tauri-table`: Bounded viewport browser with 8 columns, stable multi-column sort, row filtering, and CSV export (`W2`).
- `tauri-log`: Live streaming log viewer with ring buffer, level filtering, and pattern search (`W3`).

### Webview Provenance and Substrate Architecture
- **Pinned Framework Versions**: Tauri `2.11.5`, `tauri-build` `2.6.3`, `tao` `0.35.3`, `wry` `0.55.1`.
- **System Engines**:
  - Windows: Microsoft Edge WebView2 via `webview2-com` `0.38.2` (system evergreen runtime `Microsoft.EdgeWebView2`).
  - Linux: WebKitGTK 4.1 (`libwebkit2gtk-4.1-dev`, `javascriptcoregtk-4.1`).
  - macOS: Apple WebKit (`WKWebView`).
- **Asset Protocol Bundling**: Static production frontend assets in `dist/` embedded directly via `tauri.conf.json` asset protocol (`custom-protocol`). No localhost dev server, devtools, or remote `devUrl`.
- **Bounded Data Transfer**: Viewport slicing and chunked updates prevent full-dataset serialization over the webview IPC bridge.

## Execution via Runner

```bash
# Form adapter direct execution
python3 -m scripts.benchmarks.adapters.form_adapter --synthetic --framework native-gui
python3 -m scripts.benchmarks.adapters.form_adapter --synthetic --framework tauri

# Table adapter direct execution
python3 -m scripts.benchmarks.adapters.table_adapter --synthetic --framework native-gui --rows 10000 --columns 8
python3 -m scripts.benchmarks.adapters.table_adapter --synthetic --framework tauri --rows 10000 --columns 8

# Live log viewer direct execution
python3 -m scripts.benchmarks.adapters.log_adapter --synthetic --framework native-gui --initial-lines 100000
python3 -m scripts.benchmarks.adapters.log_adapter --synthetic --framework tauri --initial-lines 100000

# Discover all compiled adapter binaries
python3 scripts/benchmarks/runner/runner.py discover-adapters

# Manifest execution via BENCH-002 runner
python3 scripts/benchmarks/runner/runner.py run --manifest manifest.json --output raw/run.json --synthetic
```
