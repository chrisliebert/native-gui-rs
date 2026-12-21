---
name: dev-cycle
description: 'Run the full composite development cycle for Native GUI end to end, incorporating every workspace skill: preflight matrix & core hygiene baseline (`screenshot-review`, `security-audit-core`), adversarial `technical-review`, serialized screenshot collection & 5-lane visual triage (`screenshot-review`), backlog triage, bounded concurrent `dispatch-wave` execution (routing widgets to `add-widget`, visuals to `screenshot-review`, and unsafe/FFI work to `security-audit-core`), between-wave gates, a post-wave regression hunt + `security-audit-core` + adversarial `pen-test` pass, re-capture & `go-live` offline launch-readiness closeout, optional `technical-review` re-examination, and final blocker resolution. Use for "run the dev cycle", "full development loop", "review then burn down the backlog", or "drive the backlog to zero". Accepts an iteration count (for example "10") to run sequentially.'
argument-hint: 'Optional: iteration count, review scope, lane count, wave cap, phase controls — e.g. "iterations: 10", "scope: Cocoa layout; 4 lanes; max 6 waves; skip review", or "resume"'
---

# Composite Development Cycle

An orchestration skill combining **every active workspace skill** into one sequenced release loop. It owns **ordering, gates, and termination**; each phase delegates mechanics to the owning skill. Load and follow the linked component skills rather than reinventing their procedures.

```mermaid
flowchart TD
    P0["0. Preflight (screenshot-review matrix + security-audit-core baseline)"] --> P1["1. /technical-review"]
    P1 --> P2["2. Serialized capture & delta scan (screenshot-review)"]
    P2 --> P3["3. 5-lane visual sweep (screenshot-review)"]
    P3 --> P4["4. Backlog triage & gating"]
    P4 --> P5{"Dispatchable open rows?"}
    P5 -- yes --> W["5. /dispatch-wave (single-batch; add-widget, Cocoa docs, screenshot-review)"]
    W --> G["6. Between-wave gate (screenshot-review + security-audit-core)"]
    G --> P5
    P5 -- "no / stalled / cap" --> B["7. Bug hunt + security-audit-core + /pen-test"]
    B --> C["8. Re-capture & go-live readiness closeout"]
    C --> R["9. Re-examination (technical-review, optional)"]
    R --> FB["10. Fix blockers"]
    FB --> Q{"Iterations left?"}
    Q -- yes --> P0
    Q -- "no / nothing fixable" --> Z["Report"]
```

## Git Discipline (Non-Negotiable)

The cycle **never mutates git state**. It reviews, builds, and reports; the operator commits. This holds in every phase and every lane:

- **Never commit or push.** No `git commit`, `git push`, `git tag`, or force-push.
- **Never rewrite history or discard work.** No `git reset`, `git rebase`, `git merge`, `git cherry-pick`, `git revert`, `git checkout`, `git switch`, `git restore`, `git stash`, `git clean`, `git rm`, or `git branch -D` — and never discard another session's uncommitted work.
- **Read-only git is expected**: `git status`, `git log`, `git show`, `git diff`, `git blame`, `git grep`, `git ls-files`, `git rev-parse`.
- **Repair without git writes.** To restore a corrupted file, *read* the good bytes from a revision (`git show <rev>:<path>`) and write the file back with the normal file-write path; do not use `git restore`/`checkout`/`reset`.
- **Clean up only your own debris**, with non-git means; if a lane left conflicting changes, release its claim and report rather than resetting.

When a phase seems to need a git write, stop and report it as a blocker.

## Inputs and Defaults

| Input | Default | Notes |
|---|---|---|
| Iterations | 1 | Complete cycles to run sequentially (Phase 0→9 each); early-stops on a blocker or when nothing is left to do |
| Review scope | Whole project, weighted to work landed since the newest `$NATIVE_GUI_PLANNING_DIR/defense/` record | Passed to `technical-review` |
| Lanes per wave | `dispatch-wave` default (~5; fewer when scopes overlap) | Never fabricate lanes to hit a count |
| Wave cap | 8 waves | Hard stop against runaway loops; the user may raise it |
| Stall limit | 2 consecutive waves that close zero rows | Stop and report blockers |
| Phase controls | all phases on | `skip review`, `skip captures`, `skip gallery`, `skip bug hunt`, `skip blockers`, `waves only`, `resume` |

Do not ask the user for these — use defaults, record them in the cycle section (Phase 0), and proceed. Ask only when a stop condition needs a human decision (see Termination).

## Sequential Iterations

When `Iterations = N > 1`, run `N` complete cycles **sequentially**, one Phase 0→9 pass after another. The count is a parameter (`/dev-cycle 10`, `iterations: 10`, `10x`); the default is `1`.

- **Each iteration is a full cycle.** Start every iteration at Phase 0 — a fresh preflight (host/matrix, repo state, backlog health, the corruption guard, stale processes). Never reuse the previous iteration's baseline.
- **Handoff at the boundary.** The cycle still never commits (see *Git discipline*). The previous iteration's changes stay in the tree as a reviewable diff; the operator may commit between iterations. Do not revert, reset, or stash another iteration's work to "start clean".
- **Per-iteration controls are independent.** The wave cap and stall limit apply **inside** each iteration; the outer loop decides whether to run the next one.
- **Advance only after a clean stop.** Begin iteration `k+1` only when iteration `k`'s wave loop terminated normally (dispatchable set empty, or only gated rows remain) and no lane is still running. If iteration `k` stopped for a human decision (stall, wave cap, unrestorable baseline), stop the whole run and report — do not silently continue.
- **Stop early when there is nothing to do.** If an iteration finds an empty dispatchable set and files no new findings, report "no further work" and stop the run rather than spinning empty iterations.

**Record.** Keep one `## Development cycle (YYYY-MM-DD)` section in `$NATIVE_GUI_PLANNING_DIR/backlog.md`, with a `### Iteration k of N` bullet block per iteration (stop reason, waves, rows closed/filed) — never a table.

## Cycle Record

The cycle's durable state lives in `$NATIVE_GUI_PLANNING_DIR/backlog.md` as a `## Development cycle (YYYY-MM-DD)` section placed above the items table, written as **bullets, never a table** (`check_backlog.py` enforces one contiguous data table). Track: inputs, phase status with UTC timestamps, IDs filed per phase, wave numbers with their dispatch section names, gated list, bug-hunt findings/fixes and their verification, the Phase 10 blocker audit (each blocker, its class, what was fixed and the residue with its closing lane), and the stop reason. Each wave still writes its own `dispatch-wave` section; the cycle section only links them. `resume` means: read this section, find the first incomplete phase, and continue from there.

## Phase 0 — Preflight and Baseline

1. **Host + matrix (`screenshot-review`).** Load `screenshot-review` Part A; detect the OS and run every locally runnable cell (Mock `L0`–`L2` everywhere; native cells for this host; macOS cross-target `--target aarch64-apple-darwin` check when Cocoa or shared traits are in scope). A red baseline is fixed or filed **before** review — otherwise every later phase inherits noise.
2. **Repo state.** `git --no-pager status --short` and `git --no-pager log --oneline -5`. Note uncommitted work from sibling sessions; never stash, reset, revert, restore, or clean it (see *Git discipline*).
3. **Backlog health.** If `NATIVE_GUI_PLANNING_DIR` is not set in the environment, **prompt the user for the planning directory path** before running checks or filing rows. Then run `python scripts/check_backlog.py` (must report 0 issues). Record open/claimed counts, linked GitHub issues, and the highest `B-` id. If rows are `claimed` by a live sibling wave, **do not start a parallel cycle** — join or wait (see `dispatch-wave` Step 4). Claims older than 24 h are flagged by the checker; release them with a note only when the owner is clearly gone.
4. **Core security & hygiene baseline (`security-audit-core`).** Run `python scripts/check_all.py` (or individually `check_corruption.py`, `check_content_shrink.py`, `check_mojibake.py`, `check_claims.py`, `check_example_coverage.py`, `check_safety_comments.py`, `check_skill_parity.py`, `check_agent_guidance.py`, `update_screenshot_gallery.py --verify`). A corruption or shrink finding is a **P0** — repair it (see *Corruption guard and repair*) before review. Pre-existing failures become backlog rows, not silent fixes.
5. **Stale processes.** No running example binaries or capture scripts (`pgrep -fl "capture_|gui_"` on Unix; `scripts/check_stale_target_processes.ps1` on Windows). Leftover windows contaminate captures.
6. Write the cycle section with inputs and `Phase 0 done`.

`native-gui-mcp` shortcuts: `backlog_validate`, `backlog_query {status: open}`, `verification_plan`, `run_lane`.

## Corruption Guard and Repair (Every Iteration)

An agent file write can silently replace a file's body with a "summary" that promises the real content is still there - or with plausible prose that promises nothing at all. Both guards below run at Phase 0 and after **every** wave, before the tree is trusted for the next one.

1. **Detect signatures.** `python scripts/check_corruption.py` — fails on placeholder signatures in tracked text files (a bracketed promise that the full original content survives, an ellipsis-only `// ...` comment, a claim that previous rows were retained, an assertion that nothing was lost), and on ellipsis placeholder comments left in Rust source. A finding is a **P0**: stop, do not gate, repair first.
2. **Detect content mass.** `python scripts/check_content_shrink.py` — catches what signatures cannot: a commit that deletes most of a file and replaces it with ordinary-looking prose. It scans the newest commit (or `--scan-last N`) for tracked text files that lost more than half their lines with no rename and no matching rewrite while still present in the tree; already-triaged history is reported as `known` from `scripts/content-shrink-allowlist.txt`. A new finding is a **P0**, same repair path. The manual sweep is equivalent: `git log --numstat --format='%h %s' -40`, flagging any file that shrank by more than half with no matching rewrite — especially `.rs`, `.md`, `.json`. Commit messages lie ("normalize line endings", "reorganize book"), so trust the numbers, not the subject; and note that a shallow clone makes the script's scan vacuous (CI sets `fetch-depth: 0`).
3. **Contain.** `python scripts/recover_worktree.py --auto --dry-run` prints the plan - each damaged path, the healthy revision it would come from, and the line delta - and writes nothing; drop `--dry-run` to perform the repair. It resolves the source revision itself, skips paths whose only finding is allow-listed, and re-runs both guards afterwards. Pin a source explicitly with `--from <rev> <path>...`. The manual recipe is step 4, and is what the tool automates.
4. **Repair without git writes.** Read the good bytes from the revision that predates the corrupting commit - never the corrupting commit, never HEAD - with a read-only command (for example `git show <corrupting_commit>^:<path>`), and write the file back through the normal file-write path. Never `git restore`, `git checkout`, or `git reset` (see *Git discipline*). Confirm the restored file is the real content (line count, `cargo check`, and the checker that owns it — `check_claims.py`, `check_backlog.py`), then record the corrupting commit and the source revision in the cycle section. Beware the shell: inside `cmd /c "..."` a `^` in `9c14dea^:path` is an escape character and silently resolves to the corrupting commit instead of its parent - resolve the parent with `git rev-parse <commit>~1` first.
5. **Re-verify.** Re-run the guard plus the phase's other checkers; only then resume the cycle.

### Concurrent Destructive Writers (Live Containment)

Damage is not always left in the working tree by a dead process. On 2026-10-05 one unnamed session gutted the WYSIWYG builder, the CSV editor, the paint application and the claim-evidence ledger across six commits, including commits whose messages read as ordinary feature work ("fix(core): revive unit tests after backend crate split", "feat(paint): integrate canvas commands and layer tools", "test(paint): expand headless end-to-end example coverage").

1. **Probe before you fight.** Establish whether the writer is still active: re-run both guards, compare `git log --oneline -3` with what you saw minutes ago, and read the mtimes of the damaged files. A restore that is overwritten within seconds means the writer is live (in the incident above, a restore of `csv_editor/shell.rs` was gone in 30 seconds).
2. **Never trade blows with a live writer.** One restore attempt, then stop. Do not keep restoring file-by-file: each pass tramples a live session's work and buys nothing. Do not commit, and do not stage, while the tree is being written to - a staged corrupt version can be swept into the other session's commit.
3. **Record and escalate.** File a `P0` row naming the offending commits, the per-file byte deltas, the intact revision for each file, and the exact restore command, so the repair is mechanical later. Then report the live writer, its newest commit hash and the affected paths in the cycle section. Stopping a concurrent session is an operator action; the cycle cannot do it, and must not pretend that reporting it is the same as fixing it.
4. **Repair once it is quiet.** `python scripts/recover_worktree.py --auto` restores every flagged path from its last healthy revision - including damage that has already been committed - and re-runs both guards. Then add an allowlist entry for each triaged commit the shrink guard will keep seeing, with its reason. Allow-listing is per commit, which is coarse: `d8e9baf` mixed a legitimate `native-gui-mock` test move with a ledger gutting in one commit, so its entry records both halves and says explicitly that it is not proof the commit was safe.

Never "fix" corruption by editing the stub or deleting the file — that erases both the evidence and the content. Corrupting commits stay in history; the repair is a normal forward commit.

## Phase 1 — Adversarial Review (`technical-review`)

Load `technical-review` and run its full seven-step workflow on the chosen scope, using the Phase 0 matrix output as the empirical evidence. Required outputs:

- `$NATIVE_GUI_PLANNING_DIR/defense/technical-review-<YYYY-MM-DD>.md`, with the review-panel notice, indexed in `$NATIVE_GUI_PLANNING_DIR/defense/README.md`.
- New backlog rows (next free IDs, 8-cell format), each with target files, concrete actions, measurable success criteria, and `Source: technical-review <date>`.

Before filing, query `$NATIVE_GUI_PLANNING_DIR/backlog.md` **and** `$NATIVE_GUI_PLANNING_DIR/backlog-archive.md` for duplicates; extend an existing open row instead of opening a twin. Record filed IDs in the cycle section.

## Phase 2 — Screenshot Collection & Regression Filtering (`screenshot-review`)

Capture fresh evidence for every lane this host can produce, **serially** — one capture run at a time, never alongside another session's capture. Fresh screenshots must be collected whenever UI components, widgets, layout calculus, or examples are modified or evaluated. Running this cycle without `skip captures` counts as the request for a canonical recapture. Outside the cycle, captures go to `target/` scratch unless the user asked for a recapture (`AGENTS.md`).

| Host | Command | Notes |
|---|---|---|
| macOS | `bash scripts/capture_macos_screenshots.sh --category all` | Window-scoped and size-validated; needs Screen Recording permission for the terminal |
| Linux | `bash scripts/capture_linux_screenshots.sh` (apps/demos) and `bash scripts/capture_gui_widget_screenshots.sh` (widgets) | Re-execs under Xvfb; needs GTK4 dev libs, `xvfb`, ImageMagick |
| Windows | `powershell -ExecutionPolicy Bypass -File scripts\capture_windows_screenshots.ps1` | Window-scoped; never desktop |

Rules:
- Check for an active capture first (process list + fresh writes under `docs/screenshots/**`). If one is live, wait it out.
- Capture into the canonical `docs/screenshots/<platform>/` tree here — this phase intentionally refreshes the gallery so Phase 3 judges current code. (Scratch triage during review still uses `target/screenshot-review`.)
- Follow `screenshot-review` Part B: run `python scripts/inspect_screenshots.py --discard-unchanged` (recollect/normalize client areas, discard unchanged frames against `HEAD`, and flag blank containers, unrendered preview blocks, or frozen tour steps) and `python scripts/audit_visual_glitches.py --lane all`.
- A capture failure for a single example is a finding, not a reason to abort; record it and continue.
- Afterwards: `python scripts/update_screenshot_gallery.py` then `--verify` (and `bash scripts/verify_screenshot_manifest.sh` on Linux). Lanes for other OSes stay as-is and are reported as `lane-pending`.

## Phase 3 — Visual Triage (`screenshot-review`)

Load `screenshot-review` (Parts C–D) and run the 5-lane visual sweep over freshly captured and peer lanes. For every example captured on this host, inspect it at actual size alongside stored captures from peer platforms (`docs/screenshots/windows/`, `docs/screenshots/linux/`, `docs/screenshots/macos/`, `docs/screenshots/web/`, `docs/screenshots/tui/`). Apply the discriminator from `screenshot-review`:
- **True Platform Differences** (native HIG conventions, system font metrics, OS window decorations, native control affordances like macOS pill buttons or Win32 classic dropdowns) are verified and preserved for native fidelity.
- **Layout Glitches / Parity Bugs** (container collapse, clipped text/descenders, crushed 0px heights, dead zones, unpainted gutters, missing child widgets, placeholder cop-outs) are classified as bugs and filed as evidence-backed rows in `$NATIVE_GUI_PLANNING_DIR/backlog.md` with screenshot paths and root causes.

Because Phase 2 just re-captured, defects on this host's lane are presumptively **current-code** defects; other lanes keep the stale-vs-current triage. File grouped-by-root-cause rows with asset paths and evidence, de-duplicated against Phase 1 rows (link with `Depends on …` when a visual defect is the symptom of a review finding). Dispatchable layout glitches on this host are routed directly into the Phase 4/5 wave loop so they are fixed and re-verified.

## Phase 4 — Backlog Triage and Gating

Prepare the backlog so `dispatch-wave` can partition it cleanly:

1. **Validate.** `python scripts/check_backlog.py --fix`, then a clean run.
2. **Normalize priority.** P0 = broken build/tests or data loss; P1 = user-visible defect or false claim; P2 = parity/feature gap; P3 = polish.
3. **Size.** Split any row too large for one session into ordered children (next free IDs) and mark the parent as a tracker; dispatch only the children.
4. **Dependencies.** Make `Depends on B-xxx` explicit so lanes never get a row whose prerequisite has not landed.
5. **Gated list.** Mark rows this host cannot complete (other-OS runtime evidence, AT tooling, benchmark hardware, human sign-off) as gated in the cycle section, with the host or CI lane that can close them. Gated rows never block termination; they are reported.
6. **Dispatchable set** = open ∧ not gated ∧ dependencies done ∧ not a tracker. Record its size.

## Phase 5 — Wave Loop (`dispatch-wave`)

While the dispatchable set is non-empty and no stop condition fires:

1. Load `dispatch-wave` with explicit **`single-batch` mode** and run one bounded wave over the current dispatchable set. Standalone `dispatch-wave` defaults to a rolling drain; this caller deliberately retains its wave cap, stall accounting, and repo-wide gate between batches. Its preconditions, disjoint-scope lane design, per-lane briefs, and claim-verified dispatch still apply. Route rows to the specialist skill and reference inside each lane brief:
   - new widget or widget parity → `add-widget`
   - Cocoa/AppKit backend → `docs/guides/macos-cocoa.md`, `docs/guides/backend-development.md`, and `screenshot-review` Part A (`cocoa-backend` runtime on macOS or cross-target `cargo check` off-Mac)
   - capture, matrix checks, or visual re-verification → `screenshot-review` conventions; captures stay serialized across lanes
   - `unsafe`, FFI, core surface, dependencies, or claims changes → `security-audit-core` gates (`check_safety_comments.py`, `check_claims.py`)
   - launch-readiness or crate packaging changes → `go-live` offline readiness checks (never triggering external visibility or publish actions)
2. Wait for every lane to finish or release its rows. Do not start the next wave while any lane row is still `claimed` by a live session. **Wait productively, never blindly** (see *Time discipline* below).
3. Run the **between-wave gate** (Phase 6) before computing the next dispatchable set.
4. Append the wave's result to the cycle section: rows closed, rows released, new rows split off, gate result.

**Cross-cutting rows** (multiple lane scopes) need their union of scopes free; give them a dedicated single-lane wave once their siblings land, so they do not starve. Rows discovered during a `single-batch` wave are recorded for triage after Phase 6, not silently pulled past the gate.

### Time Discipline (While Lanes Run)

The coordinator's wall-clock time is the scarcest resource in a cycle. Idle blocking is a defect.

- **No long blind sleeps.** Never `sleep` for more than ~60 s in one command, and never chain sleeps just to pass time. A status check is one fast backlog sweep (`native-gui-backlog_query` or the `dispatch-wave` sweep one-liner), not a timed wait.
- **Do coordinator work between checks.** These are all lane-safe because they touch files outside the lane scopes:
  - run the Phase 6 gate incrementally on rows already `done`;
  - draft the next wave's lane briefs and dependency splits;
  - review finished lanes' diffs (`git diff -- <lane scope>`);
  - stage `CHANGELOG.md` notes for closed rows;
  - triage rows filed mid-cycle.
- **Prefer notifications to polling.** If the harness delivers completion notifications for sessions or background shells, start long commands (tests, captures) as background/async and continue working. Re-check the backlog only when you run out of independent work.
- **Bounded patience.** For claim confirmation, check at about 2 min and about 4 min. Follow up with silent lanes using a reworded prompt; launch a replacement only after the old owner confirms it has stopped, as required by `dispatch-wave`. Do not wait out a lane's whole runtime in one call.
- **If truly nothing is left to do,** use short waits of 60 s or less. Report progress to the user between them so they can redirect.

## Phase 6 — Between-Wave Gate

Every wave must leave the tree green before the next one starts.

- `screenshot-review` Part A runnable cells for this host (at minimum `cargo test` and `cargo check --examples`; native `--features` checks for the backends touched by the wave). Use `verification_plan` with the wave's changed paths to pick lanes.
- `python scripts/check_backlog.py`, `python scripts/check_mojibake.py`, `python scripts/check_corruption.py`, `python scripts/check_content_shrink.py`, `git diff --check`.
- **Corruption guards**: `check_corruption.py` and `check_content_shrink.py` must both be clean; a finding from either is a **P0** — restore from the pre-corruption revision (`python scripts/recover_worktree.py --auto` performs that restore mechanically), never patch the stub.
- **Security hygiene (`security-audit-core`):** when the wave modified `unsafe`, FFI, dependencies, or docs/claims/examples, run `python scripts/check_safety_comments.py`, `check_claims.py`, `check_example_coverage.py`, `check_skill_parity.py`, and `check_dx_metrics.py --run` as relevant.
- **Clean working tree**: `git status` must be clean; no stray uncommitted files or dirty modifications from finished or aborted lanes.
- If the wave touched captures: `update_screenshot_gallery.py --verify`.
- **Per-row acceptance** ([`docs/guides/agent-verification-contract.md`](../../../docs/guides/agent-verification-contract.md)):
  - every row closed in the wave ran its owning target (`cargo test -p native-gui-examples --examples` when examples changed);
  - the wave diff changes no asserted value, snapshot, baseline or threshold unless the row asked for it (`git diff -- '*test*' '*mock_*' docs/screenshots/baselines`);
  - rows whose acceptance needs another platform or a picture are left `code fixed, visual pending` or split, not closed;
  - if the branch is not `main` and a closed row has linked GitHub issue(s), each issue has a resolution comment with the platform verification matrix (`python scripts/report_issue_resolution.py --backlog-id <B-xxx> ... --post`) and its URL recorded in `Notes / Result`.
  A violation reopens the row as P0 for the next wave.
- A regression introduced by the wave becomes a **P0 row** at the head of the next wave; never paper over it by reverting another lane's work.

## Termination

Stop the loop when the first of these holds, and record the reason:

| Condition | Action |
|---|---|
| Dispatchable set is empty | Success — proceed to Phase 7 |
| Only gated rows remain open | Success for this host — list each gated row with the host/CI lane that can close it |
| Stall: two consecutive waves closed zero rows | Stop; summarize blockers per row; ask the user how to proceed |
| Wave cap reached | Stop; report remaining dispatchable rows; ask whether to continue |
| Baseline cannot be restored green after a wave | Stop; report the failing cell and the suspect rows |

These terminate a **single iteration**. With `Iterations > 1`, the outer loop advances to the next iteration only after a normal single-iteration stop (`dispatchable set empty` or `only gated rows remain`); any other stop ends the whole run.

Waves routinely discover follow-on work, so the open count can rise between waves. That is expected; the stall rule — not the open count — measures progress.

## Phase 7 — Post-Wave Bug Hunt and Fixes

Run this once after the wave loop reaches a termination condition and before
closeout. It is a focused final regression hunt over the work this cycle
actually touched, not another architecture review or screenshot review.

1. Confirm every wave lane has finished or released its claim. Review the
   cumulative cycle diff and wave verification output; identify changed
   source, tests, examples and contracts that deserve an independent
   edge-case check. Do not edit another live lane's claimed scope.
2. Query open P0/P1 backlog rows and compare them with the changed surfaces.
   Check for concrete missed regressions, stale assumptions or incomplete
   fixes; avoid speculative cleanup and duplicate findings already filed by
   `technical-review`, `screenshot-review` or wave lanes.
3. For each actionable bug found (including visual/layout glitches spotted during
   triage), record or extend a backlog row, claim it before editing, add a regression
   test or scratch visual capture where practical, make the smallest complete fix,
   and run the targeted test plus the applicable `screenshot-review` Part A lanes. Mark the row done
   only with the actual verification result and the contract §11 report
   fields (commands with counts, per-platform state, visual evidence). Process fixes serially so each has a
   clear owner and green gate.
4. If a finding needs another host, human evidence, broad cross-lane work or
   unavailable resources, leave it open with the exact blocker and closing
   host/lane. Do not fabricate a fix or reopen a full dispatch wave at
   closeout. New work that cannot be completed in this bounded pass remains
   queued for the next cycle.
5. **Security audit & penetration testing.** Run both security skills scoped to
   the surfaces this cycle changed:
   - Load **`security-audit-core`**: verify `check_all.py`, all `check_safety_comments.py` backend lanes, `check_claims.py`, FFI/unsafe invariants, and absence of secrets or unintended network calls in core crates.
   - Load **`pen-test`**: run adversarial checks (asset ingestion, IPC/message handling, clipboard/DnD, resource exhaustion, MCP tooling), run the named adversarial tests where present, audit changed backend code, and file findings as `$NATIVE_GUI_PLANNING_DIR/backlog.md` rows using the pentest format (category, severity, repro, remediation). Fix actionable P0/P1 findings in this pass with a regression test each; leave host-gated findings open with their closing host/CI lane. If skipped, record why.
6. Finish with the relevant verification gate for all paths changed by this
   phase, `git diff --check`, and a clean backlog check. Record the inspected
   scope, findings filed/fixed or gated, commands and results in the cycle
   section. If explicitly skipped, record that and why.

## Phase 8 — Re-Capture, Closeout, and Launch Readiness (`screenshot-review` + `go-live`)

1. **Re-capture & visual verification (`screenshot-review`).** Recollect the lanes on this host whose examples or backend files changed during the waves (serial, Phase 2 rules), run `python scripts/inspect_screenshots.py --discard-unchanged` and `python scripts/audit_visual_glitches.py --lane all`, then regenerate and `--verify` the gallery (`python scripts/update_screenshot_gallery.py --verify`). Spot-check changed captures visually at actual size against the defects they were meant to fix, cross-comparing peer platforms to confirm parity while preserving native platform fidelity. Re-read every documentation caption and count that describes a changed frame, and correct any claim the picture contradicts. Record each frame's capture date and source commit in the closing row.
2. **External docs.** Ensure repository guides, README tables, and crate-level docs stay synchronized with any user-visible API or UI change.
3. **Claims.** Add or update `docs/quality/claim-evidence-ledger.md` rows for any support/parity claim that changed; `python scripts/check_claims.py`.
4. **Status docs.** Sync `docs/quality/testing-matrix.md`, the widget reference/README widget table (when widgets changed), and roadmap status — never overstate capability.
5. **Release notes.** Add `CHANGELOG.md` `[Unreleased]` entries for meaningful work; review `README.md` messaging for accuracy.
6. **Launch-readiness gate (`go-live` offline checks).** Load `go-live` and run its read-only readiness verification without executing external or git-mutating actions: `python scripts/go_live_status.py --offline --verbose`, `python scripts/check_package_allowlist.py`, `python scripts/check_doc_drift.py`, and confirm public-launch blockers are either fixed cleanly or recorded as open rows. (Interactive visibility flips and `cargo publish` always remain operator-confirmed inside `/go-live`.)
7. **Backlog & skill hygiene.** All cycle rows are `done` with dated verification evidence or are explicitly gated/open with a blocker note; follow the archive convention noted at the top of `$NATIVE_GUI_PLANNING_DIR/backlog.md` if the done tail is being archived. Ensure `.agents/skills/` and `.github/skills/` parity (`python scripts/check_skill_parity.py`) and `python scripts/check_backlog.py` clean.
8. **No commits.** The cycle never commits or runs any destructive git command (see *Git discipline*). Leave the work as a reviewable diff and hand off to the operator, who commits.
9. **Clean handoff.** `git status` shows only the cycle's intended changes — no broken fragments, scratch files, or dirty editor buffers. Do not commit, reset, or clean to tidy up; report anything that would need it.

## Phase 9 — Re-Examination (Optional)

If the cycle closed P0/P1 review findings, run a short `technical-review` re-examination scoped to those rows (precedent: `native-gui-docs/defense/defense-reexamination-2026-09-16.md`) to confirm each finding is resolved with evidence; any unresolved finding re-opens as a row for the next cycle.

## Phase 10 — Fix Blockers

The last working phase. A cycle that ends by *listing* blockers it could have resolved has under-delivered: spend this pass on the blockers themselves, then report the residue. This phase never overrides *Git discipline* and never edits a row another live session holds.

1. **Enumerate.** Sweep `$NATIVE_GUI_PLANNING_DIR/backlog.md` for every row whose `Plan` or `Notes` cell records a blocker — "Blocked", "Depends on B-nnn", "pending verification", "needs <tool>" — plus every row this run marked gated, and every blocker named in the cycle record. Capture the asserted cause **verbatim**: blockers are frequently stale.
2. **Classify each one** into exactly one of four buckets:
   - **Resolvable now** — the cause is a missing fact, a missing tool, or a missing check. Fixing it is this phase's job.
   - **Stale** — the cited dependency no longer exists (closed, archived, renumbered, or superseded). Clear the reference and record what actually remains.
   - **Host/CI-gated** — needs another OS, real hardware, a display, or a human sign-off. Name the exact closing host or CI lane.
   - **External** — a live concurrent writer, a missing credential, or a blocked upstream. Not fixable from the cycle; record evidence and escalate.
3. **Fix what is fixable**, one blocker at a time, claiming the row first per the backlog protocol:
   - **Open contract question** ("the documented contract does not specify X") — answer it from the authoritative source: the official documentation, the crate's own source, or a targeted experiment. Then implement, or re-file the row carrying the answer.
   - **Missing tooling** — install it, then *prove the recorded gate command actually runs*. A tool that is present but never invoked is not an unblock.
   - **Missing verification** — write the check and run it; a claim with no reproducible command is itself the blocker.
   - **Stale reference** — correct the row's `Plan` and add a dated blocker-audit note explaining the reclassification.
4. **Leave other agents' rows alone.** A blocker held by a claimed row is reported, never edited — the same rule that governs Phase 5.
5. **Verify each fix** with its own gate: a targeted test where one exists, the applicable `screenshot-review` Part A lane, `git diff --check`, and `python scripts/check_backlog.py` clean.
6. **Report the residue** with its class, the evidence that it is not fixable here, and the host/CI lane that can close it. "Nothing is blocked" is a valid and useful result — state it explicitly rather than leaving the reader to infer it.

## Final Report

- **Inputs and stop reason** (with iteration count and total wave count)
- **Iterations**: per iteration — stop reason and headline (waves, rows closed, findings filed)
- **Phase results**: review document path + IDs filed; lanes captured; visual review IDs filed; go-live readiness status
- **Waves**: per wave — lanes, rows closed/released/split, gate result
- **Post-wave bug hunt, security audit & pen-test**: inspected scope, bugs/security findings fixed/filed/gated (`security-audit-core` + `pen-test`), regression tests and verification
- **Blockers**: what Phase 10 classified, what it fixed (with the verification command), and the residue with its closing host/CI lane — or an explicit statement that nothing is blocked
- **Remaining**: gated rows (with closing host/CI lane), open rows if stopped early
- **Verification**: final matrix cells and checker results (`check_all.py`)
- **Suggested next cycle**: highest-value follow-ups and any library-level API gaps noticed along the way

## Quality Gates

- [ ] Baseline green (`screenshot-review` matrix + `security-audit-core` hygiene) or failures filed before review began.
- [ ] Corruption guard ran at Phase 0 and after every wave; findings repaired from the pre-corruption revision and recorded.
- [ ] Review document archived and indexed; every finding maps to a row.
- [ ] Captures ran serially; `inspect_screenshots.py` delta scan + gallery regenerated and `--verify` clean.
- [ ] Every wave's lanes were claim-verified and finished before the next wave.
- [ ] Between-wave gate green after every wave.
- [ ] Every row closed this cycle met the verification contract (owning target, no weakened expectations, platform claims backed by a native run, visual claims backed by an actual-size frame); otherwise it stayed open or was split.
- [ ] Post-wave bug hunt, `security-audit-core` audit, and `pen-test` pass ran over changed surfaces (or were explicitly skipped with a reason); findings fixed with regression coverage or left gated/open with evidence.
- [ ] `go-live` offline launch-readiness checks (`go_live_status.py --offline`, `check_package_allowlist.py`, `check_doc_drift.py`) recorded in Phase 8.
- [ ] Stop reason recorded; gated rows listed with their closing lane.
- [ ] Phase 10 ran: every recorded blocker was classified, the resolvable and stale ones were fixed with dated evidence, and each remaining blocker names its class and closing host/CI lane (or the report states explicitly that nothing is blocked).
- [ ] No row claimed by another live session was edited while fixing blockers.
- [ ] Claims ledger, changelog, and status docs synchronized; all checkers green.
- [ ] Every requested iteration ran its own Phase 0 preflight (including the corruption guard), and the run advanced only after a normal single-iteration stop — or stopped early with a recorded blocker / "no further work".
- [ ] The cycle committed nothing and ran no destructive git command; `git status` shows only the cycle's intended changes, with no dirty editor buffers or debris (see *Git discipline*).

## Incorporated Skills (Complete Workspace Skill Roster)

- `screenshot-review` — Phase 0 baseline matrix, Phase 2 capture & delta scan, Phase 3 5-lane visual sweep, Phase 6 wave gates, Phase 7/10 fix verification, and Phase 8 re-capture.
- `technical-review` — Phase 1 adversarial review and optional Phase 9 re-examination.
- `dispatch-wave` — Phase 5 concurrent `single-batch` wave orchestration.
- `add-widget` — routed from Phase 5 lane briefs for new widgets or parity fixes.
- `security-audit-core` — Phase 0 hygiene baseline, Phase 6 unsafe/claims checks, and Phase 7 core/FFI/SAFETY audit.
- `pen-test` — Phase 7 adversarial penetration testing pass over changed surfaces.
- `go-live` — Phase 8 read-only release-readiness checks (`go_live_status.py --offline`, packaging allowlist, doc drift) prior to interactive publish.
