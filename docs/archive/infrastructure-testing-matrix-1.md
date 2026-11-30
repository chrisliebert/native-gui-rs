---
goal: Cross-Platform Testing Strategy and CI Test Matrix for Native GUI
version: 1.1
date_created: 2026-09-07
last_updated: 2026-09-07
owner: Native GUI maintainers
status: 'Archived'
tags: [infrastructure, testing, ci, feature]
---

> Archived implementation plan. The live matrix, status, and test-level taxonomy are maintained in [`docs/quality/testing-matrix.md`](../quality/testing-matrix.md); this file is retained as historical design provenance.

# Introduction

![Status: Planned](https://img.shields.io/badge/status-Planned-blue)

This plan establishes a well-defined, multi-level testing strategy for `Native GUI` and encodes it into the GitHub Actions pipeline as a platform/backend test matrix. The driving problem: code that passed on Windows failed on the GTK backend, and the current CI did not catch it because the Linux job only runs Mock-backend tests (`cargo test`) and `cargo check --examples` **without** any backend feature flag — so the GTK4 backend is never compiled or executed in CI.

The strategy has three pillars: (1) a single **testing matrix document** (`docs/quality/testing-matrix.md`) that lists every tested platform/backend cell **and embeds a screenshot for every widget/feature**; (2) an **automated screenshot capture step** in CI that produces one screenshot per feature and validates the set against a manifest; and (3) **removal of the Mock example binaries** — their coverage is promoted into unit tests and functional tests instead of duplicated example code.

## 1. Requirements & Constraints

- **REQ-001**: Every backend that can compile on GitHub-hosted runners must be compiled and executed on its native OS on every `push` to `main` and every `pull_request`.
- **REQ-002**: Test results (pass/fail per platform × backend × test level) must be machine-readable (JUnit XML) and surfaced in pull requests as check annotations, not just as terminal logs.
- **REQ-003**: The canonical testing matrix must live in a single Markdown file (`docs/quality/testing-matrix.md`) that contains the platform/backend matrix table **and one screenshot per widget/feature**, so each feature's visual state is auditable from the document itself.
- **REQ-004**: CI must include an automated screenshot-capture test that runs the GTK backend headlessly (Xvfb), captures one screenshot per `gui_widget_*` feature, writes a `manifest.json`, and fails if any feature is missing a screenshot.
- **REQ-005**: Mock-example binaries (`examples/mock_widget_*.rs`, `examples/mock_demo.rs`) and `scripts/run_mock_widget_examples.sh` are **removed**. Their coverage is promoted to unit tests (`#[cfg(test)]` modules) and functional tests (`tests/functional_flow.rs`) using `MockBackend`.
- **REQ-006**: The matrix must be extensible to the macOS Cocoa backend without restructuring the workflow.
- **REQ-007**: CI must remain green-verifiable locally via a single documented command sequence.
- **REQ-008**: The screenshot manifest and gallery must be machine-checkable: every `gui_widget_*` example must have exactly one screenshot entry, and every gallery image reference must resolve to a captured file.
- **SEC-001**: No secrets or self-hosted runners; use only GitHub-provided hosted runners and public marketplace actions pinned to major versions.
- **CON-001**: Linux GTK4 requires system packages (`pkg-config`, `libgtk-4-dev`, `libx11-dev`, `xvfb`, `imagemagick`) installed in the job.
- **CON-002**: Windows GUI examples cannot be screenshot-verified headlessly without an interactive desktop; Windows native smoke verification is limited to compile + launch-to-completion via PowerShell scripts.
- **CON-003**: macOS Cocoa is currently feature-gated as an empty `cocoa-backend` feature (`src/backend/macos_cocoa.rs` compiles under `#[cfg(target_os = "macos")]`), so a macOS job verifies compilation and Mock tests only until the backend is implemented.
- **CON-004**: Default `cargo test` must not require GUI libraries (preserve the portable Mock-backend default).
- **CON-005**: `run_widget_examples.sh` currently blocks until a window closes; headless CI execution requires per-example timeouts, not bare script invocation.
- **CON-006**: Removing Mock examples must not reduce coverage — the `tests/functional_flow.rs` table-driven test must exercise every `WidgetKind` variant through `MockBackend`.
- **GUD-001**: Use `fail-fast: false` so a failure on one OS does not hide results from other OSes.
- **GUD-002**: Use `cargo nextest` instead of `cargo test` for structured JUnit output and retries.
- **PAT-001**: Follow the existing doc-first convention: update `docs/quality/test-plan.md` and `README.md` whenever test behavior changes.

## 2. Implementation Steps

### Implementation Phase 1

- GOAL-001: Create the canonical testing matrix document that contains the matrix table and a per-feature screenshot gallery, and define the test-level taxonomy.

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-001 | Create `docs/quality/testing-matrix.md` with two mandatory parts: (a) the platform/backend matrix table below, and (b) a per-feature screenshot gallery table (columns: `Feature`, `Screenshot`, `Status`). | ✅ | 2026-09-07 |
| TASK-002 | Enumerate matrix cells `MATRIX-001` through `MATRIX-007` exactly as defined in the canonical matrix below. | ✅ | 2026-09-07 |
| TASK-003 | Define the test-level taxonomy: `L0` compile-only, `L1` unit tests, `L2` Mock functional tests, `L3` native backend smoke (compile + headless run), `L4` automated screenshot capture (one image per feature). Reference these levels in `docs/quality/test-plan.md`. | ✅ | 2026-09-07 |
| TASK-004 | Define the screenshot manifest schema consumed by `docs/quality/testing-matrix.md`: `docs/screenshots/widgets/manifest.json` with `{ "features": [ { "feature": "<example_name>", "screenshot": "screenshots/widgets/<example_name>.png", "status": "captured" } ] }`. The gallery table must embed `![<example_name>](screenshots/widgets/<example_name>.png)` per row. | ✅ | 2026-09-07 |
| TASK-005 | Add a "How to add a feature screenshot" procedure to `docs/quality/testing-matrix.md`: add a `gui_widget_<name>.rs` example, run `scripts/capture_gui_widget_screenshots.sh`, and regenerate the gallery row. | ✅ | 2026-09-07 |

**Canonical matrix (target state)**

| Matrix Cell ID | OS Runner | Backend | Feature Flag | Test Level | Commands | Artifact | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| MATRIX-001 | ubuntu-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | `target/nextest/ci/junit.xml` | Planned |
| MATRIX-002 | ubuntu-latest | GTK4 (X11) | `gtk-backend` | L0–L4 | `cargo check --examples --features gtk-backend`; `cargo nextest run --profile ci --no-default-features --features gtk-backend`; `bash scripts/run_widget_examples_headless.sh`; `bash scripts/capture_gui_widget_screenshots.sh`; `bash scripts/verify_screenshot_manifest.sh` | junit + `docs/screenshots/widgets/*.png` + `docs/screenshots/widgets/manifest.json` | Planned |
| MATRIX-003 | ubuntu-latest | GTK4 (Wayland) | `gtk-backend` | L0–L3 | `cargo check --examples --features gtk-backend` under `weston`/`wayland` headless | junit | Planned (deferred) |
| MATRIX-004 | windows-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Planned |
| MATRIX-005 | windows-latest | Win32 | `windows-backend` | L0–L3 | `cargo check --examples --features windows-backend`; `cargo nextest run --profile ci --no-default-features --features windows-backend`; `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1` | junit | Planned |
| MATRIX-006 | macos-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Planned |
| MATRIX-007 | macos-latest | Cocoa | `cocoa-backend` | L0 | `cargo check --examples --features cocoa-backend` | junit | Planned |

### Implementation Phase 2

- GOAL-002: Remove Mock example binaries and promote their coverage into unit tests and functional tests.

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-006 | Delete `examples/mock_demo.rs`, every `examples/mock_widget_*.rs` file, and `scripts/run_mock_widget_examples.sh`. Remove their references from `README.md`, `CONTRIBUTING.md`, `AGENTS.md`, and `docs/quality/test-plan.md`. |  |  |
| TASK-007 | Extend `tests/functional_flow.rs` with a table-driven test `functional_all_widget_kinds_create_attach_show` that iterates every `WidgetKind` variant (`Window`, `Container`, `Label`, `Button`, `Checkbox`, `RadioButton`, `Slider`, `SpinBox`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel`, `ListView`, `TreeView`, `SplitPane`, `TextInput`, `TextArea`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`, `BackgroundColors`, `FileChooserDialog`, `AlertDialog`, `VulkanCanvas`), calling `Ui::new(MockBackend::default())`, `create`, `attach`, `show`, and asserting `widget_count()` and `backend().shown`. | ✅ | 2026-09-07 |
| TASK-008 | Add `#[cfg(test)]` unit modules to `src/widgets.rs` and `src/ui.rs` covering `WidgetSpec` builder fields, `WidgetKind` abstractable list, and each `Ui::set_*` accessor (positive + `WidgetNotFound`/`UnsupportedWidget` error paths) on `MockBackend`. | ✅ | 2026-09-07 |
| TASK-009 | Verify `cargo nextest run --profile ci` covers the former Mock-example scenarios (one capability per widget) without any `mock_*` example binary existing. |  |  |

### Implementation Phase 3

- GOAL-003: Rewrite `.github/workflows/ci.yml` into a single matrix workflow where each cell compiles and exercises its backend on its native OS, and the GTK cell automatically captures one screenshot per feature.

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-010 | Replace `.github/workflows/ci.yml` with the matrix workflow in the reference below. Use `strategy.fail-fast: false` and `matrix.include` entries for `mock-ubuntu`, `mock-windows`, `mock-macos`, `gtk-ubuntu`, `win32-windows`, `cocoa-macos`. Do **not** include any Mock-example runner step. | ✅ | 2026-09-07 |
| TASK-011 | Add a Linux GTK step that installs `pkg-config libgtk-4-dev libx11-dev xvfb imagemagick` via `sudo apt-get`, guarded by `if: runner.os == 'Linux'`. | ✅ | 2026-09-07 |
| TASK-012 | Add the Linux GTK compile + test steps: `cargo check --examples --features gtk-backend` and `cargo nextest run --profile ci --no-default-features --features gtk-backend`, guarded by `if: matrix.backend == 'gtk'`. | ✅ | 2026-09-07 |
| TASK-013 | Create `scripts/run_widget_examples_headless.sh`: wrap each `gui_*` example in `timeout --signal=INT --kill-after=5s 20s cargo run --features gtk-backend --example <name>` under `xvfb-run -a`, treat exit code `124` (timeout) as success and any early non-zero exit as failure, and print a `[pass]`/`[fail]` line per example. Reuse the example list from `scripts/run_widget_examples.sh`. | ✅ | 2026-09-07 |
| TASK-014 | Extend `scripts/capture_gui_widget_screenshots.sh` to (a) write `docs/screenshots/widgets/manifest.json` with one entry per `gui_widget_*` example recording `feature`, `screenshot`, and `status`, and (b) exit non-zero if any feature lacks a captured PNG. | ✅ | 2026-09-07 |
| TASK-015 | Create `scripts/verify_screenshot_manifest.sh`: parse `docs/screenshots/widgets/manifest.json`, assert every `gui_widget_*.rs` example has exactly one `status == "captured"` entry, assert each PNG path exists, and assert every gallery image reference in `docs/quality/testing-matrix.md` resolves to a manifest entry. Exit non-zero on mismatch. | ✅ | 2026-09-07 |
| TASK-016 | Add the Windows Win32 steps: `cargo check --examples --features windows-backend`, `cargo nextest run --profile ci --no-default-features --features windows-backend`, and `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1`, guarded by `if: matrix.backend == 'win32'`. | ✅ | 2026-09-07 |
| TASK-017 | Add the macOS Cocoa step: `cargo check --examples --features cocoa-backend`, guarded by `if: matrix.backend == 'cocoa'`. Keep the job parameterized so MATRIX-007 upgrades to `cargo nextest run --profile ci --no-default-features --features cocoa-backend` when the Cocoa backend is implemented. | ✅ | 2026-09-07 |

**Reference: target `.github/workflows/ci.yml`**

```yaml
name: CI

on:
  push:
    branches: ["main"]
  pull_request:
    branches: ["main"]

permissions:
  contents: read
  checks: write
  pull-requests: write

env:
  CARGO_TERM_COLOR: always

jobs:
  test:
    name: ${{ matrix.name }}
    runs-on: ${{ matrix.os }}
    strategy:
      fail-fast: false
      matrix:
        include:
          - name: mock-ubuntu
            os: ubuntu-latest
            backend: mock
            features: ""
          - name: mock-windows
            os: windows-latest
            backend: mock
            features: ""
          - name: mock-macos
            os: macos-latest
            backend: mock
            features: ""
          - name: gtk-ubuntu
            os: ubuntu-latest
            backend: gtk
            features: "gtk-backend"
          - name: win32-windows
            os: windows-latest
            backend: win32
            features: "windows-backend"
          - name: cocoa-macos
            os: macos-latest
            backend: cocoa
            features: "cocoa-backend"

    steps:
      - name: Checkout
        uses: actions/checkout@v4

      - name: Install Rust toolchain
        uses: dtolnay/rust-toolchain@stable

      - name: Cache cargo artifacts
        uses: Swatinem/rust-cache@v2

      - name: Install nextest
        uses: taiki-e/install-action@nextest

      - name: Install Linux GTK dependencies
        if: runner.os == 'Linux'
        run: |
          sudo apt-get update
          sudo apt-get install -y pkg-config libgtk-4-dev libx11-dev xvfb imagemagick

      - name: Run tests (Mock)
        if: matrix.backend == 'mock'
        run: cargo nextest run --profile ci

      - name: Run tests (native feature)
        if: matrix.backend != 'mock'
        run: cargo nextest run --profile ci --no-default-features --features ${{ matrix.features }}

      - name: Check examples (default)
        run: cargo check --examples

      - name: Check examples (native feature)
        if: matrix.backend != 'mock'
        run: cargo check --examples --features ${{ matrix.features }}

      - name: Run GTK widget examples headless
        if: matrix.backend == 'gtk'
        run: bash scripts/run_widget_examples_headless.sh

      - name: Capture GTK widget screenshots
        if: matrix.backend == 'gtk'
        run: bash scripts/capture_gui_widget_screenshots.sh

      - name: Verify screenshot manifest
        if: matrix.backend == 'gtk'
        run: bash scripts/verify_screenshot_manifest.sh

      - name: Run Windows widget examples
        if: matrix.backend == 'win32'
        run: powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1

      - name: Upload test results
        if: always()
        uses: actions/upload-artifact@v4
        with:
          name: test-results-${{ matrix.name }}
          path: target/nextest/ci/junit.xml
          if-no-files-found: warn

      - name: Upload GUI screenshots
        if: matrix.backend == 'gtk' && always()
        uses: actions/upload-artifact@v4
        with:
          name: gui-widget-screenshots
          path: |
            docs/screenshots/widgets/*.png
            docs/screenshots/widgets/manifest.json
          if-no-files-found: warn

      - name: Publish test results
        if: always()
        uses: dorny/test-reporter@v1
        with:
          name: ${{ matrix.name }} results
          path: target/nextest/ci/junit.xml
          reporter: java-junit
```

### Implementation Phase 4

- GOAL-004: Make test results and the per-feature screenshot gallery first-class pipeline artifacts (JUnit XML + PR annotations + per-backend badges + gallery publication).

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-018 | Create `.config/nextest.toml` with a `ci` profile: `fail-fast = false`, `retries = 1`, and `[profile.ci.junit] path = "junit.xml"` (emits `target/nextest/ci/junit.xml`). | ✅ | 2026-09-07 |
| TASK-019 | Wire the `Publish test results` step to `dorny/test-reporter@v1` using `reporter: java-junit` and a per-matrix `name`, so every cell appears as an annotated check run on pull requests. | ✅ | 2026-09-07 |
| TASK-020 | Add the `Upload GUI screenshots` step using `actions/upload-artifact@v4` with paths `docs/screenshots/widgets/*.png` and `docs/screenshots/widgets/manifest.json`, guarded by `if: matrix.backend == 'gtk' && always()`. | ✅ | 2026-09-07 |
| TASK-021 | Add per-backend status badges to `README.md` (one shield per matrix cell: `mock-ubuntu`, `gtk-ubuntu`, `win32-windows`, `cocoa-macos`) plus a link to `docs/quality/testing-matrix.md` as the single source of truth for the live matrix and screenshot gallery. | ✅ | 2026-09-07 |
| TASK-022 | Update the README "CI coverage" section to list the full matrix (MATRIX-001..007) and note that screenshots per feature are captured automatically in the GTK cell and published to `docs/quality/testing-matrix.md`. | ✅ | 2026-09-07 |

**Reference: target `.config/nextest.toml`**

```toml
[profile.ci]
fail-fast = false
retries = 1

[profile.ci.junit]
path = "junit.xml"
```

**Reference: target `docs/screenshots/widgets/manifest.json` schema**

```json
{
  "features": [
    {
      "feature": "gui_widget_button",
      "screenshot": "screenshots/widgets/gui_widget_button.png",
      "status": "captured"
    }
  ]
}
```

### Implementation Phase 5

- GOAL-005: Provide local parity with the CI matrix and validate the workflow before merge.

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-023 | Create `scripts/run_local_test_matrix.sh` that runs, in order: `cargo nextest run --profile ci`, `cargo check --examples`, then `cargo check --examples --features gtk-backend` + `bash scripts/run_widget_examples_headless.sh` + `bash scripts/capture_gui_widget_screenshots.sh` + `bash scripts/verify_screenshot_manifest.sh` (Linux only), and on Windows/macOS the equivalent native-feature checks. Print a summary table of pass/fail per cell. |  |  |
| TASK-024 | Update `CONTRIBUTING.md` "Local validation" and "Pull request checklist" to reference `bash scripts/run_local_test_matrix.sh` and `docs/quality/testing-matrix.md`, and remove the Mock-example run command. |  |  |
| TASK-025 | Add a `docs/quality/testing-matrix.md` "How to add a new platform/backend" procedure: add a `matrix.include` entry, add native-feature compile/test steps, add a matrix row, add a screenshot gallery row, and link the new required status check. | ✅ | 2026-09-07 |
| TASK-026 | Validate `ci.yml` locally with `actionlint` and open a PR that exercises all seven matrix cells; require a green run before merge. |  |  |

## 3. Alternatives

- **ALT-001**: Keep a single Linux job with Mock-only tests and document native backends as manual smoke tests. Rejected: it is the exact gap that allowed the Windows-passes/GTK-fails regression to ship unnoticed.
- **ALT-002**: Add pixel-perfect cross-backend visual diff assertions. Rejected: diffs across GTK/Win32/Cocoa are flaky. This plan keeps automated screenshots on a single reference backend (GTK) as evidence, not as a cross-backend diff oracle.
- **ALT-003**: Keep Mock examples and just add more tests. Rejected: Mock examples duplicate what unit/functional tests already assert and add an extra build surface; converting them to tests removes redundancy without losing coverage.
- **ALT-004**: Use self-hosted Windows/macOS runners for richer native automation. Rejected: operational overhead and secret management for no immediate gain over hosted runners.
- **ALT-005**: Run `cargo test --all-features` on a single OS. Rejected: backend features are target-gated (`gtk-backend` deps only exist on Linux, `windows-backend` deps only on Windows), so `--all-features` is not portable.

## 4. Dependencies

- **DEP-001**: GitHub Actions hosted runners: `ubuntu-latest`, `windows-latest`, `macos-latest`.
- **DEP-002**: `cargo-nextest` (installed via `taiki-e/install-action@nextest`) for JUnit XML and retries.
- **DEP-003**: Linux system packages: `pkg-config`, `libgtk-4-dev`, `libx11-dev`, `xvfb`, `imagemagick`.
- **DEP-004**: `dorny/test-reporter@v1` (or `EnricoMi/publish-unit-test-result-action@v2`) for PR annotations.
- **DEP-005**: `actionlint` for local workflow validation.
- **DEP-006**: Existing scripts `scripts/capture_gui_widget_screenshots.sh` and `scripts/run_windows_widget_examples.ps1`; new scripts `scripts/run_widget_examples_headless.sh` and `scripts/verify_screenshot_manifest.sh`.

## 5. Files

- **FILE-001**: `.github/workflows/ci.yml` — rewrite into the platform/backend matrix workflow (no Mock-example step; adds screenshot capture + manifest verification).
- **FILE-002**: `docs/quality/testing-matrix.md` — new canonical matrix, test-level taxonomy, and per-feature screenshot gallery.
- **FILE-003**: `docs/screenshots/widgets/manifest.json` — generated screenshot manifest consumed by the gallery and the verification step.
- **FILE-004**: `.config/nextest.toml` — new nextest CI profile with JUnit output.
- **FILE-005**: `scripts/run_widget_examples_headless.sh` — new headless GTK example runner with per-example timeout.
- **FILE-006**: `scripts/verify_screenshot_manifest.sh` — new manifest-vs-gallery validation script.
- **FILE-007**: `scripts/capture_gui_widget_screenshots.sh` — extend to emit `manifest.json` and fail on missing screenshots.
- **FILE-008**: `scripts/run_local_test_matrix.sh` — new local matrix parity runner.
- **FILE-009**: `tests/functional_flow.rs` — add the table-driven all-`WidgetKind` Mock functional test.
- **FILE-010**: `src/widgets.rs` and `src/ui.rs` — add `#[cfg(test)]` unit modules for builder/setter parity.
- **FILE-011**: `examples/mock_demo.rs`, `examples/mock_widget_*.rs`, `scripts/run_mock_widget_examples.sh` — delete.
- **FILE-012**: `README.md` — update "CI coverage" section and badges; remove Mock-example references.
- **FILE-013**: `CONTRIBUTING.md` — update local validation and PR checklist; remove Mock-example references.
- **FILE-014**: `docs/quality/test-plan.md` — add test-level taxonomy (`L0`–`L4`) and note Mock examples are replaced by unit/functional tests.

## 6. Testing

- **TEST-001**: `cargo nextest run --profile ci` passes on `ubuntu-latest`, `windows-latest`, and `macos-latest` (Mock backend via unit + functional tests, no GUI, no Mock examples).
- **TEST-002**: `cargo nextest run --profile ci --no-default-features --features gtk-backend` passes on Linux, proving the GTK backend compiles and all Mock tests still pass under the feature.
- **TEST-003**: `bash scripts/run_widget_examples_headless.sh` exits 0 on Linux CI, with every `gui_*` example either running for the full timeout or exiting cleanly.
- **TEST-004**: `bash scripts/capture_gui_widget_screenshots.sh` produces exactly one PNG per `gui_widget_*` example and writes a `manifest.json` with `status == "captured"` for every feature.
- **TEST-005**: `bash scripts/verify_screenshot_manifest.sh` exits 0 and confirms every feature in `docs/quality/testing-matrix.md` has a resolving screenshot entry; it exits non-zero when a screenshot is missing or orphaned.
- **TEST-006**: `cargo nextest run --profile ci --no-default-features --features windows-backend` passes on Windows.
- **TEST-007**: `cargo check --examples --features cocoa-backend` passes on macOS.
- **TEST-008**: A pull request shows one annotated check per matrix cell via `dorny/test-reporter` and exposes `test-results-<cell>` and `gui-widget-screenshots` artifacts.
- **TEST-009**: `actionlint .github/workflows/ci.yml` reports no errors.
- **TEST-010**: The Windows-passes/GTK-fails regression scenario is reproduced: a change that breaks only `src/backend/linux_gtk.rs` fails the `gtk-ubuntu` cell while `win32-windows` remains green.
- **TEST-011**: `tests/functional_flow.rs::functional_all_widget_kinds_create_attach_show` enumerates every `WidgetKind` variant, replacing the coverage formerly provided by Mock examples.

## 7. Risks & Assumptions

- **RISK-001**: Headless GTK runs may be flaky under Xvfb (timing, theme warnings). Mitigation: `xvfb-run -a`, `retries = 1` in nextest, and a 20s per-example timeout with `--kill-after`.
- **RISK-002**: macOS hosted-runner availability or billing may block MATRIX-006/007. Mitigation: the workflow is parameterized so macOS cells can be temporarily disabled without restructuring.
- **RISK-003**: `run_windows_widget_examples.ps1` may hang on a dialog-driven example (file chooser). Mitigation: keep Windows native runs compile-focused and gate interactive examples individually.
- **RISK-004**: Backend feature-gating drift can cause a cell to compile a stale module. Mitigation: the native-feature `cargo check --examples` step compiles the exact gated backend module each run.
- **RISK-005**: Screenshot capture may produce a blank image if an example exits after capture but before rendering. Mitigation: the capture script already fails when the process exits before screenshot; add a non-blank pixel check to `verify_screenshot_manifest.sh` (file size > 1 KB).
- **RISK-006**: Deleting Mock examples may silently drop coverage if the replacement tests are incomplete. Mitigation: `TEST-011` requires enumeration of all `WidgetKind` variants, and `CON-006` gates the deletion on that coverage.
- **ASSUMPTION-001**: GitHub-hosted macOS runners are available on the target repository.
- **ASSUMPTION-002**: `cargo nextest` supports the pinned stable Rust toolchain.
- **ASSUMPTION-003**: The GTK4 system packages listed are sufficient for `gtk4` v0.11.4 and `gdk4-x11`/`gdk4-wayland` v0.11.4.

## 8. Related Specifications / Further Reading

- [docs/quality/testing-matrix.md](../docs/quality/testing-matrix.md)
- [docs/quality/test-plan.md](../docs/quality/test-plan.md)
- [docs/platforms/macos.md](../docs/platforms/macos.md) (Test Plan section)
- [README.md CI coverage](../README.md)
- [cargo-nextest JUnit documentation](https://nexte.st/docs/machine-readable/junit/)
- [dorny/test-reporter](https://github.com/dorny/test-reporter)
