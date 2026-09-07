---
goal: Cross-Platform Testing Strategy and CI Test Matrix for native-gui-rs
version: 1.0
date_created: 2026-09-07
last_updated: 2026-09-07
owner: native-gui-rs maintainers
status: 'Planned'
tags: [infrastructure, testing, ci, feature]
---

# Introduction

![Status: Planned](https://img.shields.io/badge/status-Planned-blue)

This plan establishes a well-defined, multi-level testing strategy for `native-gui-rs` and encodes it into the GitHub Actions pipeline as a platform/backend test matrix. The driving problem: code that passed on Windows failed on the GTK backend, and the current CI did not catch it because the Linux job only runs Mock-backend tests (`cargo test`) and `cargo check --examples` **without** any backend feature flag — so the GTK4 backend is never compiled or executed in CI. This plan makes every backend that can run on hosted runners a first-class matrix cell, and makes pass/fail results machine-readable and visible in pull requests.

## 1. Requirements & Constraints

- **REQ-001**: Every backend that can compile on GitHub-hosted runners must be compiled and executed on its native OS on every `push` to `main` and every `pull_request`.
- **REQ-002**: Test results (pass/fail per platform × backend × test level) must be machine-readable (JUnit XML) and surfaced in pull requests as check annotations, not just as terminal logs.
- **REQ-003**: A canonical testing matrix document must enumerate every tested cell (OS runner, backend, feature flag, test level, commands, artifact, status).
- **REQ-004**: A Linux GTK4 job must compile **and run** GTK examples headlessly (Xvfb), so Windows-to-GTK regressions are caught automatically.
- **REQ-005**: Mock-backend tests remain portable and run on all three OS runners (Linux, Windows, macOS) with no GUI dependencies.
- **REQ-006**: The matrix must be extensible to the macOS Cocoa backend without restructuring the workflow.
- **REQ-007**: CI must remain green-verifiable locally via a single documented command sequence.
- **SEC-001**: No secrets or self-hosted runners; use only GitHub-provided hosted runners and public marketplace actions pinned to major versions.
- **CON-001**: Linux GTK4 requires system packages (`pkg-config`, `libgtk-4-dev`, `libx11-dev`, `xvfb`, `imagemagick`) installed in the job.
- **CON-002**: Windows GUI examples cannot be screenshot-verified headlessly without an interactive desktop; Windows native smoke verification is limited to compile + launch-to-completion via PowerShell scripts.
- **CON-003**: macOS Cocoa is currently feature-gated as an empty `cocoa-backend` feature (`src/backend/macos_cocoa.rs` compiles under `#[cfg(target_os = "macos")]`), so a macOS job verifies compilation and Mock tests only until the backend is implemented.
- **CON-004**: Default `cargo test` must not require GUI libraries (preserve the portable Mock-backend default).
- **CON-005**: `run_widget_examples.sh` currently blocks until a window closes; headless CI execution requires per-example timeouts, not bare script invocation.
- **GUD-001**: Use `fail-fast: false` so a failure on one OS does not hide results from other OSes.
- **GUD-002**: Use `cargo nextest` instead of `cargo test` for structured JUnit output and retries.
- **PAT-001**: Follow the existing doc-first convention: update `docs/test-plan.md` and `README.md` whenever test behavior changes.

## 2. Implementation Steps

### Implementation Phase 1

- GOAL-001: Create the canonical testing matrix document and fix the documented test levels so the strategy is auditable and unambiguous.

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-001 | Create `docs/testing-matrix.md` with the canonical matrix table (columns: `Matrix Cell ID`, `OS Runner`, `Backend`, `Feature Flag`, `Test Level`, `Commands`, `Artifact`, `Status`). |  |  |
| TASK-002 | Enumerate matrix cells `MATRIX-001` through `MATRIX-007` exactly as defined in the canonical matrix below. |  |  |
| TASK-003 | Define the test-level taxonomy: `L0` compile-only, `L1` unit tests, `L2` Mock functional tests, `L3` native backend smoke (compile + headless run), `L4` visual screenshot capture. Reference these levels in `docs/test-plan.md`. |  |  |
| TASK-004 | Add a "CI test matrix" row/column mapping in `docs/testing-matrix.md` linking each cell to its GitHub Actions job name and required status check. |  |  |

**Canonical matrix (target state)**

| Matrix Cell ID | OS Runner | Backend | Feature Flag | Test Level | Commands | Artifact | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| MATRIX-001 | ubuntu-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples`; `bash scripts/run_mock_widget_examples.sh` | `target/nextest/ci/junit.xml` | Planned |
| MATRIX-002 | ubuntu-latest | GTK4 (X11) | `gtk-backend` | L0–L4 | `cargo check --examples --features gtk-backend`; `cargo nextest run --profile ci --no-default-features --features gtk-backend`; `bash scripts/run_widget_examples_headless.sh`; `bash scripts/capture_gui_widget_screenshots.sh` | junit + `docs/screenshots/widgets/*.png` | Planned |
| MATRIX-003 | ubuntu-latest | GTK4 (Wayland) | `gtk-backend` | L0–L3 | `cargo check --examples --features gtk-backend` under `weston`/`wayland` headless | junit | Planned (deferred) |
| MATRIX-004 | windows-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Planned |
| MATRIX-005 | windows-latest | Win32 | `windows-backend` | L0–L3 | `cargo check --examples --features windows-backend`; `cargo nextest run --profile ci --no-default-features --features windows-backend`; `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1` | junit | Planned |
| MATRIX-006 | macos-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Planned |
| MATRIX-007 | macos-latest | Cocoa | `cocoa-backend` | L0 | `cargo check --examples --features cocoa-backend` | junit | Planned |

### Implementation Phase 2

- GOAL-002: Rewrite `.github/workflows/ci.yml` into a single matrix workflow where each cell compiles and exercises its backend on its native OS.

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-005 | Replace `.github/workflows/ci.yml` with the matrix workflow defined in the reference below. Use `strategy.fail-fast: false` and `matrix.include` entries for `mock-ubuntu`, `mock-windows`, `mock-macos`, `gtk-ubuntu`, `win32-windows`, `cocoa-macos`. |  |  |
| TASK-006 | Add a Linux GTK step that installs `pkg-config libgtk-4-dev libx11-dev xvfb imagemagick` via `sudo apt-get`, guarded by `if: runner.os == 'Linux'`. |  |  |
| TASK-007 | Add the Linux GTK compile + test steps: `cargo check --examples --features gtk-backend` and `cargo nextest run --profile ci --no-default-features --features gtk-backend`, guarded by `if: matrix.backend == 'gtk'`. |  |  |
| TASK-008 | Create `scripts/run_widget_examples_headless.sh`: wrap each `gui_*` example in `timeout --signal=INT --kill-after=5s 20s cargo run --features gtk-backend --example <name>` under `xvfb-run -a`, treat exit code `124` (timeout) as success and any early non-zero exit as failure, and print a `[pass]`/`[fail]` line per example. Reuse the example list from `scripts/run_widget_examples.sh`. |  |  |
| TASK-009 | Add the Windows Win32 steps: `cargo check --examples --features windows-backend`, `cargo nextest run --profile ci --no-default-features --features windows-backend`, and `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1`, guarded by `if: matrix.backend == 'win32'`. |  |  |
| TASK-010 | Add the macOS Cocoa step: `cargo check --examples --features cocoa-backend`, guarded by `if: matrix.backend == 'cocoa'`. Keep the job parameterized so MATRIX-007 upgrades to `cargo nextest run --profile ci --no-default-features --features cocoa-backend` when the Cocoa backend is implemented. |  |  |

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

      - name: Run mock widget examples
        if: matrix.backend == 'mock' && runner.os == 'Linux'
        run: bash scripts/run_mock_widget_examples.sh

      - name: Run GTK widget examples headless
        if: matrix.backend == 'gtk'
        run: bash scripts/run_widget_examples_headless.sh

      - name: Capture GTK widget screenshots
        if: matrix.backend == 'gtk'
        run: bash scripts/capture_gui_widget_screenshots.sh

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
          path: docs/screenshots/widgets/*
          if-no-files-found: warn

      - name: Publish test results
        if: always()
        uses: dorny/test-reporter@v1
        with:
          name: ${{ matrix.name }} results
          path: target/nextest/ci/junit.xml
          reporter: java-junit
```

### Implementation Phase 3

- GOAL-003: Make test results a first-class pipeline artifact (JUnit XML + PR annotations + per-backend badges).

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-011 | Create `.config/nextest.toml` with a `ci` profile: `fail-fast = false`, `retries = 1`, and `[profile.ci.junit] path = "junit.xml"` (emits `target/nextest/ci/junit.xml`). |  |  |
| TASK-012 | Wire the `Publish test results` step to `dorny/test-reporter@v1` using `reporter: java-junit` and a per-matrix `name`, so every cell appears as an annotated check run on pull requests. |  |  |
| TASK-013 | Add the `Upload test results` step using `actions/upload-artifact@v4` with per-cell names `test-results-${{ matrix.name }}` and `if-no-files-found: warn`. |  |  |
| TASK-014 | Add per-backend status badges to `README.md` (one shield per matrix cell: `mock-ubuntu`, `gtk-ubuntu`, `win32-windows`, `cocoa-macos`) using the `actions/workflows/ci.yml/badge.svg?job=test` pattern is insufficient — use `runs-on`-based per-job badges only if jobs are split; otherwise document a single CI badge plus the live matrix table link. |  |  |
| TASK-015 | Update the README "CI coverage" section to list the full matrix (MATRIX-001..007) and the exact commands each cell runs, replacing the current Linux/Windows two-bullet description. |  |  |

**Reference: target `.config/nextest.toml`**

```toml
[profile.ci]
fail-fast = false
retries = 1

[profile.ci.junit]
path = "junit.xml"
```

### Implementation Phase 4

- GOAL-004: Provide local parity with the CI matrix and validate the workflow before merge.

| Task     | Description           | Completed | Date |
| -------- | --------------------- | --------- | ---- |
| TASK-016 | Create `scripts/run_local_test_matrix.sh` that runs, in order: `cargo nextest run --profile ci`, `cargo check --examples`, `bash scripts/run_mock_widget_examples.sh`, then `cargo check --examples --features gtk-backend` + `bash scripts/run_widget_examples_headless.sh` (Linux only), and on Windows/macOS the equivalent native-feature checks. Print a summary table of pass/fail per cell. |  |  |
| TASK-017 | Update `CONTRIBUTING.md` "Local validation" and "Pull request checklist" to reference `bash scripts/run_local_test_matrix.sh` and the matrix document. |  |  |
| TASK-018 | Add a `docs/testing-matrix.md` "How to add a new platform/backend" procedure: add a `matrix.include` entry, add native-feature compile/test steps, add a matrix row, and link the new required status check. |  |  |
| TASK-019 | Validate `ci.yml` locally with `actionlint` and open a PR that exercises all seven matrix cells; require a green run before merge. |  |  |

## 3. Alternatives

- **ALT-001**: Keep a single Linux job with Mock-only tests and document native backends as manual smoke tests. Rejected: it is the exact gap that allowed the Windows-passes/GTK-fails regression to ship unnoticed.
- **ALT-002**: Add visual diff/screenshot-based assertions across backends. Rejected: pixel-perfect cross-platform diffs are flaky and explicitly out of scope in `docs/test-plan.md`.
- **ALT-003**: Use self-hosted Windows/macOS runners for richer native automation. Rejected: operational overhead and secret management for no immediate gain over hosted runners.
- **ALT-004**: Run `cargo test --all-features` on a single OS. Rejected: backend features are target-gated (`gtk-backend` deps only exist on Linux, `windows-backend` deps only on Windows), so `--all-features` is not portable.

## 4. Dependencies

- **DEP-001**: GitHub Actions hosted runners: `ubuntu-latest`, `windows-latest`, `macos-latest`.
- **DEP-002**: `cargo-nextest` (installed via `taiki-e/install-action@nextest`) for JUnit XML and retries.
- **DEP-003**: Linux system packages: `pkg-config`, `libgtk-4-dev`, `libx11-dev`, `xvfb`, `imagemagick`.
- **DEP-004**: `dorny/test-reporter@v1` (or `EnricoMi/publish-unit-test-result-action@v2`) for PR annotations.
- **DEP-005**: `actionlint` for local workflow validation.
- **DEP-006**: Existing scripts `scripts/run_mock_widget_examples.sh`, `scripts/capture_gui_widget_screenshots.sh`, `scripts/run_windows_widget_examples.ps1`.

## 5. Files

- **FILE-001**: `.github/workflows/ci.yml` — rewrite into the platform/backend matrix workflow.
- **FILE-002**: `docs/testing-matrix.md` — new canonical matrix and test-level taxonomy.
- **FILE-003**: `.config/nextest.toml` — new nextest CI profile with JUnit output.
- **FILE-004**: `scripts/run_widget_examples_headless.sh` — new headless GTK example runner with per-example timeout.
- **FILE-005**: `scripts/run_local_test_matrix.sh` — new local matrix parity runner.
- **FILE-006**: `README.md` — update "CI coverage" section and badges.
- **FILE-007**: `CONTRIBUTING.md` — update local validation and PR checklist.
- **FILE-008**: `docs/test-plan.md` — add test-level taxonomy (`L0`–`L4`) cross-reference.

## 6. Testing

- **TEST-001**: `cargo nextest run --profile ci` passes on `ubuntu-latest`, `windows-latest`, and `macos-latest` (Mock backend, no GUI).
- **TEST-002**: `cargo nextest run --profile ci --no-default-features --features gtk-backend` passes on Linux, proving the GTK backend compiles and all Mock tests still pass under the feature.
- **TEST-003**: `bash scripts/run_widget_examples_headless.sh` exits 0 on Linux CI, with every `gui_*` example either running for the full timeout or exiting cleanly.
- **TEST-004**: `cargo nextest run --profile ci --no-default-features --features windows-backend` passes on Windows.
- **TEST-005**: `cargo check --examples --features cocoa-backend` passes on macOS.
- **TEST-006**: A pull request shows one annotated check per matrix cell via `dorny/test-reporter` and exposes `test-results-<cell>` artifacts.
- **TEST-007**: `actionlint .github/workflows/ci.yml` reports no errors.
- **TEST-008**: The Windows-passes/GTK-fails regression scenario is reproduced: a change that breaks only `src/backend/linux_gtk.rs` fails the `gtk-ubuntu` cell while `win32-windows` remains green.

## 7. Risks & Assumptions

- **RISK-001**: Headless GTK runs may be flaky under Xvfb (timing, theme warnings). Mitigation: `xvfb-run -a`, `retries = 1` in nextest, and a 20s per-example timeout with `--kill-after`.
- **RISK-002**: macOS hosted-runner availability or billing may block MATRIX-006/007. Mitigation: the workflow is parameterized so macOS cells can be temporarily disabled without restructuring.
- **RISK-003**: `run_windows_widget_examples.ps1` may hang on a dialog-driven example (file chooser). Mitigation: keep Windows native runs compile-focused and gate interactive examples individually.
- **RISK-004**: Backend feature-gating drift can cause a cell to compile a stale module. Mitigation: the native-feature `cargo check --examples` step compiles the exact gated backend module each run.
- **ASSUMPTION-001**: GitHub-hosted macOS runners are available on the target repository.
- **ASSUMPTION-002**: `cargo nextest` supports the pinned stable Rust toolchain.
- **ASSUMPTION-003**: The GTK4 system packages listed are sufficient for `gtk4` v0.11.4 and `gdk4-x11`/`gdk4-wayland` v0.11.4.

## 8. Related Specifications / Further Reading

- [docs/test-plan.md](../../docs/test-plan.md)
- [docs/macos-test-plan.md](../../docs/macos-test-plan.md)
- [README.md CI coverage](../../README.md)
- [cargo-nextest JUnit documentation](https://nexte.st/docs/configuration/junit/)
- [dorny/test-reporter](https://github.com/dorny/test-reporter)
