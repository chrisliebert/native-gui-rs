# Adversarial Technical Review & Pre-Publish Release Audit

> [!NOTE]
> **Adversarial Engineering Review Notice:** Conducted under [`.agents/skills/technical-review/SKILL.md`](../../.agents/skills/technical-review/SKILL.md) across four independent engineering review lenses (**Systems Architecture & OS Runtimes**, **Concurrency & Formal Invariants**, **HCI & Accessibility**, and **Native Platform Engineering**). Every check result, line citation, and finding below reflects commands and file inspections executed directly on `aarch64-apple-darwin` at `HEAD f0dfad09`.

**Audit Date:** 2026-11-27 (`dev-cycle` Phase 1)  
**Target Baseline:** `HEAD f0dfad09` (`chrisliebert/native-gui-rs`, workspace version `1.0.0`, post-Wave 228 + skill consolidation + Cocoa `SpinBox` repair)  
**Host Environment:** Apple Silicon macOS (`aarch64-apple-darwin`); native GTK4 (`pkg-config=no`, `xvfb-run=no`) and native Win32 (`pwsh=no`) runtimes are off-host and evaluated via cross-target compilation/static inspection where supported, never claimed as runtime-verified here.

---

## Review Panel (Four Engineering Lenses)

| Lens | Focus Area | Primary Audit Surface on `HEAD f0dfad09` |
|---|---|---|
| **1. Systems Architecture & OS Runtimes** | Packaging, feature graphs, `docs.rs` builds, CI coverage, FFI boundaries | `crates/*/Cargo.toml`, `rustdoc` default-feature builds across all 10 publishable crates, `.github/workflows/ci.yml`, `go_live_status.py` |
| **2. Concurrency & Formal Invariants** | Feature-slice completeness, isolated test fixtures, clamping/determinism | `native-gui-cocoa` `--no-default-features` + 9 slices (`b112c320`), `SpinBox` parse/clamp/step math (`f0dfad09`), `IsolatedTempDir` suites |
| **3. HCI & Accessibility** | Keyboard editing semantics, affordances, documentation & claim truthfulness | `NativeGuiSpinBoxDelegate`, `docs/reference/widget-reference.md`, `docs/quality/claim-evidence-ledger.md`, `docs/quality/v1-release-readiness-audit.md` |
| **4. Native Platform Engineering** | AppKit control composition, Retina capture baselines, cross-target parity | `compose_spin_box` (`crates/native-gui-cocoa/src/lib.rs`), `cocoa_contracts` (13 suites), 4 Cocoa smoke binaries, `wasm32`/`msvc` cross-checks |

---

# Part I: Empirical Verification Matrix (Baseline at `HEAD f0dfad09`)

All measurements below were run on `aarch64-apple-darwin` prior to wave execution:

| Surface / Gate | Command | Observed Result | Scope / Condition |
|---|---|---|---|
| Hygiene & Backlog | `python3 scripts/check_all.py` | **27/27 PASS** (`check_backlog.py`: 25 active done, 1599 archive, 0 issues; `check_safety_comments.py`: 0 missing across Cocoa/GTK/Win32; `check_claims.py`: 40 claims valid) | Static + self-tests |
| Visual Baselines & Glitches | `python3 scripts/visual_regression.py` · `audit_visual_glitches.py --lane all` · `update_screenshot_gallery.py --verify` | **619/619 PASS** (`linux: 76`, `windows: 279`, `macos: 111`, `web: 76`, `tui: 77`); **0** visual glitches; gallery valid (`75/76` Desktop, `76/76` Web/TUI) | Checks committed frames; pre-Phase-2 capture |
| Core, Mock, TUI, Examples, MCP, Builder | `cargo test -p native-gui-core -p native-gui-mock -p native-gui` · `native-gui-tui --all-features --lib` · `native-gui-examples --examples` · `native-gui-examples --features tui-backend --examples` · `native-gui-builder` · `native-gui-mcp` · `scripts/run_mock_widget_examples.sh` · `scripts/mcp_stdio_smoke.py` | **PASS** (461 core+integration + 35/0/2 doctests + 13/0/0 + 42/0/2 `e2e` doctests; TUI `68+...` unit + examples pass; builder `136+4`; MCP `73+8+2`; `mcp_stdio_smoke` 38/0) | Mock/TUI/Host CPU runtime |
| Cocoa Native Unit & Contract Suites | `cargo test -p native-gui-cocoa --all-features --lib` · `--no-default-features` + all 9 single-feature slices · `native-gui --features cocoa-backend,e2e --test cocoa_contracts -- --nocapture` · `cargo clippy --all-targets --features bench,cocoa-backend -- -D warnings` | **PASS** (`85/0/0` lib; `62/0/0` no-default; 9/9 feature slices compile; 13/13 Cocoa AppKit contract groups PASS; clippy clean) | Live Apple Silicon AppKit |
| Cocoa Standalone Native Smokes | `cargo run -p native-gui-cocoa --example {grid_column_refresh_smoke,shared_layout_smoke,dynamic_menu_smoke,toolbar_accessibility_smoke,tray_live_smoke}` | **PASS** (all 5 standalone main-thread AppKit binaries pass) | Live Apple Silicon AppKit |
| Cross-Target Compile & Clippy | `cargo clippy -p native-gui-web --target wasm32-unknown-unknown --all-targets -- -D warnings` · `cargo check -p native-gui-win32 --target x86_64-pc-windows-msvc --all-targets` · `cargo check -p native-gui --target x86_64-pc-windows-msvc --no-default-features --features windows-backend` | **PASS** (clean compile & wasm32 clippy) | **compile-only** (`wasm32`, `win32`) |
| Rustdoc (`docs.rs` Default Features & `-D warnings`) | `cargo doc --no-deps` on `default-members` vs per-crate `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p <crate>` | **PASS on `default-members` (`native-gui` CI call); FAILS on 5/10 publishable crates + 2 tools (`native-gui-core`, `native-gui-tui`, `native-gui-cocoa`, `native-gui-web`, `native-gui-win32`, `native-gui-builder`, `native-gui-mcp`)** | **F1 (`P1`) defect exposed** |
| Go-Live Offline Readiness | `python3 scripts/go_live_status.py --offline --verbose` · `check_package_allowlist.py` · `check_doc_drift.py` · `check_dx_metrics.py --run` | `allowlist: ok (10 crates, 126 files)`; `doc_drift: ok`; `dx_metrics: 4/4`; `go-live: Phase 1` (`.github/workflows/ci.yml:4-8` commented) | Pre-public local readiness |

---

# Part II: Adversarial Examination Across the Four Engineering Lenses

## Lens 1: Systems Architecture & OS Runtimes

### 1.1 Default-Feature `docs.rs` Compilation Failures Masked by `default-members` CI Scope

**Critique:** `.github/workflows/ci.yml:248-252` executes `RUSTDOCFLAGS=-D warnings cargo doc --no-deps` on the workspace `default-members` (`native-gui`, `native-gui-mock`, `native-gui-host`, `native-gui-examples`). Because `--no-deps` excludes non-default crates from warning/error checks unless explicitly named, **five of the ten crates scheduled for `1.0.0` publication on crates.io fail `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`** — and `native-gui-core` fails **even without `-D warnings`**:

1. **`native-gui-core` (root dependency crate, published #1):**
   - Plain `cargo doc --no-deps -p native-gui-core` exits `101` under default features because `#![deny(rustdoc::broken_intra_doc_links)]` (`crates/native-gui-core/src/lib.rs:56`) flags unresolved links to `[`Ui::window_handle`]` (`crates/native-gui-core/src/ui.rs:2234`) and `[`crate::Ui::window_handle`]` / `[`UiWindowHandle`]` (`crates/native-gui-core/src/window_handle.rs:5-6`), both of which are gated behind the optional `raw-window-handle` feature (excluded from `default`/`full` in `crates/native-gui-core/Cargo.toml:32-54`).
   - With `RUSTDOCFLAGS="-D warnings"` (even under `--all-features`), `crates/native-gui-core/src/layout/grid.rs:24` fails `rustdoc::private-intra-doc-links` by linking public crate-root docs to `[`super::tree::LayoutTree::solve_node_depth`]`.
2. **`native-gui-tui`:** Under default features, `crates/native-gui-tui/src/lib.rs:19, 1443, 1487, 1518` link to `[`e2e::settle`]`, which is gated on `#[cfg(feature = "e2e")]` (4 unresolved link warnings -> hard error under `-D warnings`).
3. **`native-gui-cocoa`:** `crates/native-gui-cocoa/src/lib.rs:13634` and `:13637` link public trait method docs (`set_min_size`) to private items `[`Self::preferred_size`]` and `[`plan_flow`]`.
4. **`native-gui-web` (`--target wasm32-unknown-unknown`):** `crates/native-gui-web/src/showcase.rs:31` links `[`docs/design/tui-and-wasm-screenshot-contract.md`]` as a Rust intra-doc path, and `crates/native-gui-web/src/lib.rs:4910` links `[`run_web_with_host`](crate::host::run_web_with_host)` while `mod host` is gated behind `#[cfg(feature = "host")]`.
5. **`native-gui-win32` (`--target x86_64-pc-windows-msvc`):** `crates/native-gui-win32/src/lib.rs:10161` links to private `CompletionEnumerator` and `:11053` links to private `Self::layout_plan`.
6. **Non-published workspace crates (`native-gui-builder`, `native-gui-mcp`):** `apps/native-gui-builder/src/wysiwyg/workspace.rs:65` (`Self::persist`), `apps/native-gui-builder/src/wysiwyg/ai_chat.rs:10, 14, 16` (`EditorCommand`, `EditorShell::apply_command`, `ChatSession`, `WorkerEvent`), and `tools/mcp/src/lib.rs:19, 21, 23, 26, 28` (5 private module links) also fail `-D warnings`.

**Assessment:** `Cargo.toml` manifests lack `[package.metadata.docs.rs]`, and docs.rs builds crates with default features unless configured otherwise. Publishing `native-gui-core 1.0.0` as-is guarantees an immediate docs.rs build failure (`E` on broken intra-doc link in `ui.rs` / `window_handle.rs`). Filed as `B-1730` (crates) and `B-1731` (builder, MCP, and CI multi-crate doc gate).

### 1.2 Feature-Slice Isolation (`b112c320`) & Pre-Public Go-Live Workflow State

- Verified `native-gui-cocoa` under `--no-default-features` (`62/0/0` lib tests passing) and across all 9 single-feature slices (`widgets-range`, `widgets-text`, `widgets-canvas`, `widgets-containers`, `widgets-data`, `widgets-choice`, `widgets-media`, `widgets-pickers`, `e2e`) plus `native-gui --no-default-features` and `native-gui --no-default-features --features "cocoa-backend,widgets-range"`. All compile cleanly after `b112c320` and `f0dfad09`.
- `go_live_status.py --offline --verbose` reports Phase 1 readiness complete except `.github/workflows/ci.yml:4-8` (`# push:` / `# pull_request:` temporarily commented out). Per `.agents/skills/go-live/SKILL.md` guardrails, re-enabling CI triggers on push/PR is intentionally paired with making the repo public and requires explicit maintainer confirmation (`B-1734`, `gated`).
- `cargo package --list` matches `scripts/package-allowlist.txt` across all 10 publishable crates (`126 files`).

---

## Lens 2: Concurrency & Formal Invariants

### 2.1 `SpinBox` Parsing, Clamping, and Step Arithmetic (`f0dfad09`)

Examined the Cocoa `SpinBox` delegate and clamping implementation added in `crates/native-gui-cocoa/src/lib.rs:4348-4582`:
- `parse_spin_box_text` trims whitespace and requires an exact `i64` parse (`text.trim().parse::<i64>().ok()`), rejecting trailing garbage or non-numeric strings cleanly rather than coercing via `NSTextField::integerValue` (which silently returns `0` for `"abc"` or parses prefixes like `"12foo"`).
- `clamp_spin_box_value` rounds finite bounds, preserves `max_i = max.round().max(min_i)` against inverted ranges, and clamps to `[i32::MIN, i32::MAX]`, preventing overflow or narrowing casts.
- `step_spin_box_value` uses `saturating_add` and `saturating_mul` over `i64` with `inc >= 1`, avoiding integer overflow when holding Up/Down arrows near extreme `min`/`max` bounds.
- Non-echo discipline: `sync_spin_box_on_text_change` updates `stepper`'s `doubleValue` without rewriting the live `field` text mid-edit, allowing users to type intermediate prefix digits toward larger multi-digit bounds; `commit_spin_box_field` reconciles and normalizes the text field on Return or focus loss (`controlTextDidEndEditing:`), emitting `UiEvent::ValueChanged` only when `committed != prev`.

### 2.2 Test Fixture Isolation (`29504cba`, `b112c320`)

- Workspace unit/example test suites (`native-gui-examples --examples` across mock and TUI backends, `native-gui-builder`, `native-gui-mcp`) pass cleanly under default parallel test execution after replacing fixed temporary paths with isolated `IsolatedTempDir` harnesses.

---

## Lens 3: HCI, Accessibility & Documentation Truthfulness

### 3.1 Cocoa Accessibility & Keyboard Interaction on Composite `SpinBox`

- `NativeGuiSpinBoxDelegate` (`crates/native-gui-cocoa/src/lib.rs:4418-4582`) intercepts `moveUp:` and `moveDown:` commands on the embedded `NSTextField` editor and selects the updated number (`selectAll:`), matching native macOS numeric stepper keyboard affordances as well as Win32 `UDS_ARROWKEYS` and GTK `GtkSpinButton`.
- Wait-free teardown (`detach_handlers`) clears both `field`'s `delegate`/`target` and `stepper`'s target on removal, avoiding dangling ObjC pointers during focus transitions.

### 3.2 Serious Claim, Dependency & Parity Count Drift in Active Quality & Reference Docs

An empirical grep audit across `README.md`, `CONTRIBUTING.md`, `docs/quality/`, `docs/reference/`, `docs/platforms/`, and `docs/guides/` uncovered multiple false or obsolete statements presented as live truth in pre-launch audit and reference documents:

1. **Stale `v1-release-readiness-audit.md` (`B-1732`):**
   - Lines 97–98 claim `- Layout: taffy (pure Rust flexbox/grid engine)` and `- Images: image (pure Rust decoder/encoder)` inside the core audit; `taffy` was removed completely in `B-1100`/`B-1119` (`crates/native-gui-core/Cargo.toml` has zero external layout or `image` dependencies).
   - Lines 16, 23, 74, 117 refer to **31/31** widgets (or a post-audit `34` footnote), while lines 56–57 state `ColorDialog` and `FontDialog` return `Native Refusal (Typed)` on Linux GTK4 and macOS Cocoa, contradicting native dialog implementations and `docs/reference/widget-reference.md:40`.
2. **Stale `v1-security-and-sbom-audit.md` (`B-1732`):**
   - SBOM diagram & inventory table (`lines 43, 63–64, 77, 85–86, 105–107`) still inventory removed crates `taffy v0.14.0`, `cocoa v0.26.1 (servo)`, and `objc v0.2` (actually `objc2 0.6.4` / `objc2-foundation 0.3.2` / `objc2-app-kit 0.3.2`, zero `taffy`), cite pre-split module paths `windows_win32.rs`/`macos_cocoa.rs`/`linux_gtk.rs` (line 19), and cite `31`-variant enum/examples (lines 123, 133, 502).
3. **Stale `claim-evidence-ledger.md` (`B-1732`):**
   - `CL-004` still marks macOS Cocoa partial on `B-696` (archived done); `CL-007` (`ColorDialog`) and `CL-008` (`FontDialog`) still say `(unit-tested, no example/screenshot)` citing archived `B-095`/`B-097` despite committed `gui_widget_color_dialog.png` and `gui_widget_font_dialog.png` captures across lanes; `CL-040` states `"all 33 WidgetKind variants"` when `ALL_KINDS` has **34** (`crates/native-gui-core/src/widgets.rs:95-241`).
4. **Stale `testing-matrix.md` & `platforms/macos.md` (`B-1732`, `B-1733`):**
   - `docs/quality/testing-matrix.md:68` still describes `MATRIX-007` at `71/73 window-scoped screenshot examples captured as of 2026-10-07, B-976` (`75/76` currently in gallery), and line 229 states `macOS stays Mac-gated until the capture lane lands`.
   - `docs/platforms/macos.md:152` cites `71 of 73` and line 426 describes `shared_layout_smoke` as comparing `"with its shared Taffy frame"`.
5. **Stale `widget-reference.md` & Developer Guides (`B-1733`):**
   - `docs/reference/widget-reference.md:4` states `"all 33 shared WidgetKind variants in native-gui (verified against ALL_KINDS ...)"`, whereas `ALL_KINDS` actually contains **34** variants (including `MultiSelect`, which already has its own section heading!).
   - `widget-reference.md:1230` cites closed `B-670`, and lines 1270–1271 still claim the native tray `pixel-update path is not implemented (B-1007)` and `AppKit runtime evidence stays host/CI-gated (B-978)`, contradicting archived completion of `B-1007`/`B-978` and the live `tray_live_smoke` pass observed in Part I (`PASS set_tray_icon_icon replaces the live image pixels`).
   - `docs/guides/embedding-native-gui.md:203` still lists `"Taffy Layout Engine | ~30%"`, and `docs/guides/custom-canvas-drawing-recipe.md:93` and `docs/guides/custom-widget-authoring-recipe.md:82, 1055` still tell readers `Taffy` computes widget layout (`docs/design/wasm-dom-backend.md:29` also says `33 WidgetKind variants`).

---

## Lens 4: Native Platform Engineering

- Live AppKit runtime checks (`85` lib unit tests, `13/13` `cocoa_contracts` suites, and all 5 standalone smoke executables `grid_column_refresh_smoke`, `shared_layout_smoke`, `dynamic_menu_smoke`, `toolbar_accessibility_smoke`, and `tray_live_smoke`) confirm AppKit lifecycle, table/outline data sources, shared layout frame preservation against `NSSplitView` dividers, accessible labels, and live tray pixel swapping on macOS Apple Silicon.
- Visual capture freshness for recent commits (`f0dfad09` `SpinBox` on Cocoa; Phase 2 full serialized macOS capture sweep) cannot be ratified until Phases 2–3 (`screenshot-review`) re-capture and inspect actual PNGs on host.
- Native Win32 and Linux GTK4 runtime paths compile cleanly under cross-target checks (`x86_64-pc-windows-msvc`), while live pixel/runtime behavior remains off-host (`not run (macOS host)`).

---

# Part III: Consolidated Defect Taxonomy & Remediation Plan

| ID | Severity | Lens | Summary | Scope / Dispatchability |
|---|---|---|---|---|
| `B-1730` | **P1** (Go-Live / `docs.rs` Blocker) | Systems / Packaging | Default-feature `cargo doc --no-deps` errors (`native-gui-core`) and `RUSTDOCFLAGS="-D warnings"` failures (`native-gui-core`, `native-gui`, `native-gui-tui`, `native-gui-cocoa`, `native-gui-web` wasm32, `native-gui-win32` msvc) due to feature-gated/private intra-doc links | **Open (`crates/`) — Host-dispatchable (Lane A)** |
| `B-1731` | **P2** | Systems / CI | Resolve `RUSTDOCFLAGS="-D warnings"` doc-link failures in `apps/native-gui-builder` and `tools/mcp`, and expand `.github/workflows/ci.yml` Rustdoc gate beyond `default-members` to test publishable library crates (while keeping `push`/`pull_request` triggers disabled until public flip) | **Open (`apps/native-gui-builder/`, `tools/mcp/`, `.github/workflows/ci.yml`) — Host-dispatchable (Lane B)** |
| `B-1732` | **P2** | HCI / Quality Truthfulness | Reconcile `docs/quality/{v1-release-readiness-audit,v1-security-and-sbom-audit,claim-evidence-ledger,testing-matrix}.md` against shipped `HEAD` (remove stale `taffy`/`cocoa 0.26`/`objc 0.2`/`31`-widget/`Native Refusal` claims; close archived `B-095`/`B-097`/`B-696` refs; update `CL-040` to 34 kinds & `MATRIX-007` to 75/76) | **Open (`docs/quality/`) — Host-dispatchable (Lane C)** |
| `B-1733` | **P2** | Native Platform / Docs | Reconcile `docs/reference/widget-reference.md` (34 variants, archived `B-670`/`B-1007`/`B-978` tray pixel status), `docs/platforms/macos.md` (75/76 captures & owned layout), `docs/guides/{embedding-native-gui,custom-canvas-drawing-recipe,custom-widget-authoring-recipe}.md`, and `docs/design/wasm-dom-backend.md` | **Open (`docs/reference/`, `docs/platforms/`, `docs/guides/`, `docs/design/`) — Host-dispatchable (Lane D)** |
| `B-1734` | **P2** (Go-Live Final Gate) | Systems / Release | Uncomment `push:` and `pull_request:` triggers in `.github/workflows/ci.yml:4-8` (`go_live_status.py --offline` Phase 1 remaining check) | **Gated** — awaits explicit maintainer public-flip confirmation per `go-live` skill |

## Verdict

**Conditional Pass — Open Items Required Prior to `crates.io` / `docs.rs` Publish:**  
All runtime test suites, feature-slice compiles, and Cocoa native contracts pass cleanly at `HEAD f0dfad09`, but pre-publish `cargo doc --no-deps` verification exposes an immediate `docs.rs` failure in `native-gui-core` (and 4 sibling publishable crates) alongside stale `taffy`/SBOM/widget-count claims across active `docs/quality/`, `docs/platforms/macos.md`, and `docs/reference/widget-reference.md`. All four remediation rows `B-1730`–`B-1733` are scoped with disjoint file ownership for parallel dispatch after Phases 2–3 visual capture review.
