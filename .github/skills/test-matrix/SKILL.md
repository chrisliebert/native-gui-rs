---
name: test-matrix
description: 'Figure out and run the Native GUI test matrix for the current platform, then decide the next testing action — all without asking the user. Use for "what should I test next", "run the test matrix", platform/backend detection, Mock/GTK/Win32/Cocoa coverage, test levels L0-L4, CI parity, or deciding the next course of action after a change.'
argument-hint: '(none — auto-detects platform)'
---

# Test Matrix Workflow

Determines which platform/backend matrix cells apply to the machine we are on, runs every level that is runnable locally, and reports the next course of action. **Do not ask the user questions — detect, run, and report.**

## Source of truth

- Source of truth: `docs/quality/testing-matrix.md` (live matrix `MATRIX-001`…`MATRIX-007` and test-level taxonomy `L0`–`L4`).
- Historical implementation tasks (`TASK-001`…`TASK-026`) are retained in `docs/archive/infrastructure-testing-matrix-1.md`.

## Step 1 — Detect platform

```bash
uname -s            # Linux | Darwin | MINGW* / MSYS* / CYGWIN*
rustc -vV | grep host   # target triple (e.g. x86_64-unknown-linux-gnu)
```

Map to OS: `Linux` → Linux, `Darwin` → macOS, `MINGW*`/`MSYS*`/`CYGWIN*` → Windows.

## Step 2 — Detect tooling and file state

```bash
for c in cargo nextest xvfb-run pkg-config magick convert timeout pwsh; do
  command -v "$c" >/dev/null 2>&1 && echo "$c=yes" || echo "$c=no"
done
pkg-config --exists gtk4 && echo gtk4=yes || echo gtk4=no
for f in .config/nextest.toml docs/quality/testing-matrix.md \
         scripts/run_widget_examples_headless.sh \
         scripts/capture_gui_widget_screenshots.sh \
         scripts/verify_screenshot_manifest.sh; do
  test -e "$f" && echo "$f=yes" || echo "$f=no"
done
```

## Step 3 — Map platform to matrix cells

| OS | Cells that apply |
|---|---|
| Linux | `MATRIX-001` Mock (L0–L2), `MATRIX-002` GTK4 X11 (L0–L4). `MATRIX-003` Wayland is deferred → skip |
| Windows | `MATRIX-004` Mock (L0–L2), `MATRIX-005` Win32 (L0–L3) |
| macOS | `MATRIX-006` Mock (L0–L2), `MATRIX-007` Cocoa (L0–L2 headless) |

Test levels: `L0` compile, `L1` unit tests, `L2` Mock functional tests, `L3` native backend smoke (compile + headless run), `L4` screenshot capture + manifest verify (GTK only).

Cells for a *different* OS are CI-only — do not run them locally; list them as `ci-only` in the report. A `ci-only` or skipped cell is never reported as a pass. A test that passes only on retry (nextest `ci` profile `retries = 1` marks it `FLAKY`) is reported as flaky.

## Step 4 — Pick the test runner (with fallback)

```bash
RUNNER="cargo test"                       # default
if command -v nextest >/dev/null 2>&1; then RUNNER="cargo nextest run --profile ci"; fi
```

## Step 5 — Run the runnable levels, in order

Stop at the first failure and record it; do not ask before continuing. Before marking backlog work done, also run the change's owning target and report it in the format of [`docs/guides/agent-verification-contract.md`](../../../docs/guides/agent-verification-contract.md) §2 and §11.

The same rules are encoded as data in `native-gui-mcp`: `verification_plan {changed_paths}` returns the applicable lanes for a change set and `run_lane`/`example_run`/`gallery_verify` run them with capped output (`cargo run -p native-gui-mcp -- --tool verification_plan --args-file plan.json`). The commands below stay the source of truth.

**Mock cell (all OSes)**
1. `$RUNNER` — L1+L2 (Mock backend; works headless). No feature flag.
2. `cargo check --examples` — L0 (default features).
3. `cargo test -p native-gui-examples --examples` — L2 `mock_*` walkthrough tests. Plain `cargo test` only compiles examples and never runs their `#[test]`s (CI runs `cargo test --examples`). For a single app, `--example mock_<app>`. A filter that reports `0 passed` ran nothing.

**Native cell on Linux (GTK, `MATRIX-002`)**
4. `cargo check --examples --features gtk` — L0.
5. `cargo test --no-default-features --features gtk` (or nextest equivalent) — L2 under the GTK feature.
6. L3 headless smoke — only if `xvfb-run=yes` **and** `scripts/run_widget_examples_headless.sh=yes`: `bash scripts/run_widget_examples_headless.sh`. Otherwise skip L3 and note `TASK-013` (script) + `xvfb` are pending; fall back to `cargo check --features gtk --lib` as the compile check.
7. L4 screenshots — only if `xvfb-run=yes` **and** `magick=yes`/`convert=yes` **and** the capture script exists: `bash scripts/capture_gui_widget_screenshots.sh` then `bash scripts/verify_screenshot_manifest.sh`. Otherwise skip L4 and note `TASK-014`/`TASK-015` + missing tooling.

**Native cell on Windows (Win32, `MATRIX-005`)**
- `cargo check --examples --features win32`
- `cargo test --no-default-features --features win32`
- L3: `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1`

**Native cell on macOS (Cocoa, `MATRIX-007`)**
- Cross-target L0 from any host — load the `macos-verify` skill for the full lane: `rustup target add aarch64-apple-darwin`, then `cargo check --target aarch64-apple-darwin --lib --features cocoa` and `cargo check --target aarch64-apple-darwin --examples --features cocoa` (both verified working from Windows; type-check only, no linking).
- On a macOS host: `cargo check --examples --features cocoa`; runtime behavior and L4 screenshots (`scripts/capture_macos_screenshots.sh`) need a real Mac.

## Step 6 — Decide the next course of action (no user input)

Apply these rules in priority order and state the result:

1. **Missing tooling** → next action is installing it, with exact commands:
   - `cargo install cargo-nextest --locked`
   - Linux GTK L3/L4: `sudo apt-get install -y xvfb imagemagick` (and create `scripts/run_widget_examples_headless.sh` per TASK-013).
2. **Any runnable level failed** → next action is fixing that cell; report the failing command and its error.
3. **All runnable levels pass** → next action is the plan's earliest unfinished task that is now unblocked:
   - If `docs/quality/testing-matrix.md` is missing → `TASK-001` (create the canonical matrix doc + gallery).
   - Then `TASK-013`/`TASK-014`/`TASK-015` (headless runner, manifest capture, manifest verify) and `TASK-018` (`.config/nextest.toml`) before the local matrix is fully reproducible.
   - Then `TASK-023`/`TASK-026` (local parity script + PR exercising all seven CI cells).
4. **Cross-OS cells remain** → they can only be verified by CI (`windows-latest`, `macos-latest`); the next action is the workflow rewrite (`TASK-010`) or a PR (`TASK-026`) if the workflow already exists.

## Report format

Always end with a summary table plus a one-line "Next action":

| Cell | Backend | Level | Result |
|---|---|---|---|
| MATRIX-001 | Mock | L1–L2 | pass/fail |
| MATRIX-001 | Mock | L0 | pass/fail |
| MATRIX-001 | Mock | L2 examples (`--examples`) | pass/fail (counts) |
| MATRIX-002 | GTK4 X11 | L0 | pass/fail |
| MATRIX-002 | GTK4 X11 | L2 | pass/fail |
| MATRIX-002 | GTK4 X11 | L3 | pass/fail/skipped (why) |
| MATRIX-002 | GTK4 X11 | L4 | pass/fail/skipped (why) |
| MATRIX-004/005/006/007 | other OS | — | ci-only |

`Next action: …` (one concrete sentence; never a question).
