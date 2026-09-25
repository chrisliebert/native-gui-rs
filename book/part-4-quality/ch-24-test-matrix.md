# Chapter 24 — The Test Matrix

The test matrix is this project's answer to the oldest question in cross-platform
work: *how do you know?* It is a set of named lanes, graded levels, and scripts that
turn "it should work" into "cell `MATRIX-004` passed at `L3` on the CI runner." This
chapter is the operator's manual: what each level and cell proves, which commands run
each of them on your host, and how the whole thing is wired into CI.

**In this chapter:**

- Test levels `L0–L4`, defined by what they prove.
- The `MATRIX-001`…`MATRIX-007` cells and their triggers.
- Every script, and the lane it belongs to.
- The CI topology: jobs, profiles, and artifacts.
- How to choose what to run on *your* machine (the `test-matrix` skill's job).
- Reading a red cell without guessing.

## The levels

```mermaid
flowchart LR
   L0[L0: compile] --> L1[L1: unit semantics]
   L1 --> L2[L2: Mock flows]
   L2 --> L3[L3: native smoke]
   L3 --> L4[L4: visual evidence]
```

*Figure 24.1: The evidence ladder progresses from compile validity to captured native pixels; each level proves a different claim.*

| Level | Proves | Rhymes with |
|---|---|---|
| `L0` | It compiles (against real platform bindings where applicable) | `cargo check --features <lane>` |
| `L1` | Unit semantics: setters, guards, defaults, model rules | `cargo test` on Mock |
| `L2` | Functional flows: graph lifecycle, event pipelines, app walkthroughs | `cargo test` + `mock_*` binaries |
| `L3` | Native smoke: the app launches on the lane and survives real initialization | headless `xvfb` runs; Windows smoke scripts; Cocoa's `MATRIX-007` once live evidence lands |
| `L4` | Visual evidence: per-widget screenshots captured with a manifest | `scripts/capture_*.sh` + gallery |

Two properties of this scale matter:

- **Each level is a different claim.** A widget can be `L0` on macOS (cross-checked)
  while `L4` on Linux (captured). The matrix's job is to hold both facts at once
  without collapsing them.
- **Higher is not "better" in isolation.** `L1` on Mock is *more reliable* as a
  regression gate than `L3` on a lane that runs twice a week; the levels answer
  different questions, and CI runs the cheap ones on every push.

## The cells

`plan/infrastructure-testing-matrix-1.md` defines the cells; `docs/quality/testing-matrix.md`
is the canonical live matrix once implemented. The named cells:

| Cell | Lane | What runs | Typical trigger |
|---|---|---|---|
| `MATRIX-001` | Linux / GTK | Build + `cargo test` + headless example sweep | Every push (CI `gtk` job) |
| `MATRIX-002` | Windows / Win32 | Build + `cargo test` + example checks | Every push (CI `windows` job) |
| `MATRIX-003` | Mock (any OS) | Full headless suite + walkthroughs | Every push (default target) |
| `MATRIX-004` | Linux / GTK | Headless smoke of `gui_*` examples under Xvfb | CI smoke job |
| `MATRIX-005` | Linux / GTK | Screenshot capture + manifest verification | Scheduled/manual capture |
| `MATRIX-006` | macOS / Mock | Headless suite on the macOS runner | CI (macOS job) |
| `MATRIX-007` | macOS / Cocoa | Compile + headless unit/bridge suite; live smoke evidence pending (Chapter 21) | CI/macOS hosts |

When you hear "which cell covers this?" the answer is a pair: a lane and a level.
The book uses the same grammar when it states evidence for claims.

## The scripts

One script per lane and activity, all under `scripts/`:

| Script | Lane | What it does |
|---|---|---|
| `run_mock_widget_examples.sh` | Mock | Runs the `mock_*` walkthroughs; checks PASS/FAIL exits |
| `run_widget_examples.sh` | GTK | Runs `gui_*` examples (needs a display; for interactive use) |
| `run_widget_examples_headless.sh` | GTK | Re-execs under `xvfb-run -a` with a 20 s timeout per example; timeout (`124`) counts as pass; prints `[pass]`/`[fail]`; exits non-zero on any failure |
| `run_windows_widget_examples.ps1` / `.bat` | Win32 | Windows example smoke runs |
| `run_event_dispatch_example.sh` | Mock/bench | Dispatch-loop example harness |
| `capture_gui_widget_screenshots.sh` | GTK | Screenshot capture + manifest (Chapter 25) |
| `verify_screenshot_manifest.sh` | — | Manifest ⇄ example ⇄ gallery checks |
| `capture_windows_screenshots.ps1` / `capture_macos_screenshots.sh` | Win32/Cocoa | Per-lane captures with the same manifest system |
| `check_example_coverage.py` | — | `gui_*`/`mock_*` twins + runner-script wiring |
| `check_backlog.py` (+ `_test.py`) | — | Backlog table hygiene (Chapter 34) |
| `measure_memory.sh`, `measure_binary_size.sh` | — | Performance evidence (Chapter 26) |

The commands you actually type most:

```bash
cargo test                                          # L1–L2 headless (any OS)
cargo nextest run --profile ci                      # CI-shaped headless run
bash scripts/run_mock_widget_examples.sh            # L2 walkthroughs
bash scripts/run_widget_examples_headless.sh        # L3 GTK smoke (needs xvfb)
python scripts/check_example_coverage.py            # coverage conformance
```

## The CI topology

`.github/workflows/ci.yml` is the definition; the shape:

- **`rust` job** — the default-features build: `cargo test`, `cargo check --examples`,
  doc tests, clippy with `-D warnings` on the shared model. This is `MATRIX-003`.
- **`gtk` job** — Linux runner with GTK4 dev packages: library check + tests with
  `gtk-backend`, examples check, headless smoke (`MATRIX-001`, `004`).
- **`windows` job** — Windows runner: `windows-backend` build/test, examples check
  (`MATRIX-002`, plus `L0` for the full Win32 lane that other hosts cannot build).
- **`cocoa-macos` job** — macOS runner: `cocoa-backend` build with a deprecation-noise
  policy (the `cargo-clippy` cfg lint configuration in `Cargo.toml` exists to keep
  this lane honest — Chapter 21).
- **`mock-macos` / `MATRIX-006`** — the headless suite on macOS, proving the shared
  model is not accidentally Linux-shaped.
- Nextest profile: `.config/nextest.toml` defines the `ci` profile
  (`fail-fast = false`, one retry, JUnit output to `junit.xml`) so flaky lane runs
  still produce a full report.

Artifacts and evidence discipline: CI uploads the JUnit report and, for capture
jobs, the screenshot manifest; the manifest is the input to the gallery tooling
(Chapter 25). When a cell is red, the evidence attached is what the review needs —
not a rerun-and-hope.

## Choosing what to run on your host

The repository ships a skill for exactly this decision (`test-matrix`), and its logic
is simple:

1. **Detect your platform and the change's surface.** Library code → full default
   suite; GTK-touching code on Linux → add the GTK checks; a widget port → add the
   headless smoke and the coverage script; docs/book-only → the link checks and
   script syntax checks.
2. **Run the cheap gates first** (`cargo test`, `cargo check --examples`) — they
   catch most breakage in seconds.
3. **Climb the ladder** as far as your host supports: GTK checks on Linux, `windows`
   checks on Windows (or CI), the Vulkan example only with `vulkan-demo`, and
   `macos-verify` cross-checks for Cocoa edits from anywhere.
4. **State the rung** in your PR and in backlog rows.

## Reading a red cell

A four-step triage that works because of the architecture (Chapter 4):

1. **Shared-model failure?** If `cargo test` is red, stop — everything else is
   downstream. The bug is in semantics, and Mock will reproduce it.
2. **Lane compile failure?** `cargo check --features <lane> --lib` isolates the
   backend from examples and app code.
3. **Smoke-only failure?** If headless tests pass but `L3` fails, the lane's
   initialization or rendering is implicated; suspect the environment (missing
   packages), then the backend's construction path.
4. **Capture-only failure?** Screenshot pipelines fail for tooling reasons far more
   often than widget reasons; the verify script distinguishes missing assets from
   bad ones (Chapter 25).

## Writing a new matrix cell

Matrix cells are added when a new lane, a new evidence class, or a new automation
surface appears — not for every test. The checklist that keeps the matrix a matrix
(named, runnable, and honest) rather than a list of intentions:

1. **Name it.** Take the next free `MATRIX-nnn`; never renumber existing cells.
2. **Define the claim.** One sentence: what does a green run of this cell prove
   (which lane, which level, which surface)? If it cannot be one sentence, it is
   probably two cells.
3. **Script it end to end.** A cell is a command or a script with a deterministic
   exit code — the headless smoke script and capture scripts are the models. No
   "run the app and look at it" cells; a human judgment belongs to the review loop
   (Chapter 25), not the matrix.
4. **Record prerequisites.** Packages, display servers, devices, toolchains. A cell
   that fails for environmental reasons on half the hosts must say so up front
   (`not-run` is an honest state; a silent skip is not).
5. **Wire it into CI or the run scripts** and attach its artifacts (logs, JUnit
   report, manifest) where reviewers can see them.
6. **Update the documents in the same change:** the plan's cell table, the live
   matrix, and any chapter or skill that names the cells (this book updates via the
   `book-update` workflow).

The pattern behind the checklist is the project's usual move: a new piece of
infrastructure is only real once it has a name, a definition, a deterministic
runner, and a home in the evidence records.

## Summary

- Levels `L0–L4` grade claims from compile-check to captured screenshot; every claim
  names its rung.
- Cells `MATRIX-001`…`MATRIX-007` bind lanes to activities; `docs/quality/testing-matrix.md`
  holds the live status.
- One script per lane/activity; the headless GTK smoke (Xvfb + timeouts) and the
  Mock walkthroughs are the workhorses.
- CI runs the cheap gates everywhere, lane builds on native runners, and the
  Cocoa/macOS lanes with explicit evidence policies; nextest's `ci` profile keeps
  reports complete.
- Choosing what to run is mechanical: platform + change surface, then climb; state
  the rung.
- Red-cell triage follows the architecture: shared model → lane lib → smoke →
  captures.

## Try it

1. Run the three cheap gates (`cargo test`, `cargo check --examples`,
   `python scripts/check_example_coverage.py`) and record timings. Then run nextest
   with the `ci` profile if installed and compare the reporting.
2. Break something small in `src/ui.rs` (a guard condition), predict which cell fails
   first, and verify. Restore.
3. Read `.github/workflows/ci.yml` and map each job to a cell from the table. Find
   one thing CI does that your host cannot — and note the `macos-verify` command
   that gets you closest.

*Sources:* `plan/infrastructure-testing-matrix-1.md`, `docs/quality/testing-matrix.md`,
`docs/quality/test-plan.md`, `scripts/*`, `.github/workflows/ci.yml`, `.config/nextest.toml`,
`.github/skills/test-matrix/SKILL.md`.

**Next:** [Chapter 25 — Screenshots and Visual QA](ch-25-screenshots-visual-qa.md) →
