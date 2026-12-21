---
name: dispatch-wave
description: 'Drain all host-dispatchable backlog items through conflict-free concurrent agent-session lanes, continuously refilling freed slots with newly added or unblocked work. Covers scope reservations, claim-verified handoffs, rolling refill, serialized cross-cutting work, verification, and explicit blocked-work reporting.'
argument-hint: 'Optional: concurrent lane limit (default 5), priority preference, or explicit single-batch mode — e.g. "10 lanes, prioritize Win32"'
---

# Dispatch Wave — Concurrent Backlog Workstreams

Drains the live backlog through at most N conflict-free concurrent lanes. As a lane finishes, verify it and refill its slot from the latest backlog without waiting for unrelated lanes. Newly added rows and newly satisfied dependencies join the same run. By default, continue until all host-dispatchable work is verified complete, not just the initial queues. Read the newest dispatch section first; the 2026-09-24 archived wave is historical reference, not a current queue.

`N` is a concurrency ceiling, not a total lane or batch count. Priority preferences change ordering, not the drain scope unless the user explicitly limits it. There is no default batch cap. `single-batch` is an explicit opt-out for callers such as `dev-cycle` that own between-batch gates.

## When to Use

- "dispatch concurrent agents", "optimize backlog for concurrent workstreams", "maximum throughput", "run a wave"
- burning down a large open backlog with several agents in parallel without file conflicts
- resuming/extending an existing wave (start from its newest dispatch section; take the NEXT unclaimed queue item)

## Preconditions — Check Before Designing Anything

1. **Host dispatch mechanism**: Prefer the host's session-creation tool when available (`invoke_subagent`, `create_session`, or the host's equivalent). Use `code chat` only when no host session tool is available; verify `code chat --help` exposes the required prompt/mode flags. A missing CLI is not a blocker when the host session tool is available.
   - **CLI-only approval prerequisites** (fallback path only; keep them in `.vscode/settings.json` so future waves inherit them): `"chat.permissions.default": "autopilot"` is the critical one — `code chat`-spawned sessions never inherit the parent chat's permission picker and there is no CLI flag to override it; `"chat.defaultConfiguration": { "approvals": "allowAll" }` covers delegated/background sessions; `"chat.agent.maxRequests": 400` stops the default (50) truncating multi-item lanes.
   - **Probe the CLI pipeline before the real wave** (three disposable prompts, each verified in the session record): session creation; a terminal command (`git rev-parse --short HEAD`); a file write to `target/dispatch/`. The probes prove the pipeline but not the permission level — confirm the spawned request's level is `autopilot`, because `git log` and tiny writes pass even at Default.
   - **Hard-won CLI mechanics**: keep the bootstrap prompt short and single-line; invoke `code chat` directly from the terminal (wrapping it in a `.ps1` silently no-ops); `-m agent` and `-m backlog-dev` both work; never use `-n` (it opens an empty window with no workspace files). Verify liveness by the lane's first row turning `claimed`, never by session or transcript metadata.
2. **Backlog state**: If `NATIVE_GUI_PLANNING_DIR` is not set in the environment, **prompt the user for the planning directory path** before reading the backlog. Then `python scripts/check_backlog.py` must be green (0 issues) before you touch the file; note open/claimed counts, linked GitHub issues (`--github-issue` / MCP `github_issues`), and the current highest `B-` id. `$NATIVE_GUI_PLANNING_DIR/backlog.md` is the only claimable source; `$NATIVE_GUI_PLANNING_DIR/backlog-archive.md` contains completed history only. Never queue or claim archived rows. If the archive is missing/empty despite the active backlog saying history was moved, stop and report the mismatch; do not recreate historical rows.
3. **Concurrent lane limit**: default ~5 on a 12-core/32 GB host, or the user's requested limit. Count launching, running, stopping, and verifying lanes against it. Never fabricate work to fill slots; reduce concurrency when resources or file scopes require it.
4. **Terminal / pty host alive (CLI fallback only)**: If using `code chat`, `run_in_terminal` must actually execute a command — verify with a side-effect probe (write a scratch file, read it back). If every command returns "Command produced no output" and probe files are never created, the window's **pty host is dead**; see the section below. Do not use the CLI path on a dead terminal. Host session tools do not depend on the terminal pty.
5. **Clean working tree**: `git status` must be clean before starting a wave. Never launch concurrent lanes when the workspace has uncommitted or dirty files; uncommitted local changes risk agent clashes and leave the user's editor with unsaved buffers prompting "Do you want to save...".

## Terminal / PTY Host — When Every Command Returns No Output

If `run_in_terminal` (and `run_task`) return "Command produced no output" for every command, and a side-effect probe (e.g. `Set-Content`/`echo ... > file` to a scratch path) never creates the file, the window's **pty host process is dead** — commands are not executing at all. This diagnosis only blocks the CLI fallback, not a working host session-creation tool.

- **Confirm** in `~/.vscode/logs/<latest>/main.log` for `No ptyHost heartbeat after N seconds`, and in `terminal.log` for `Shell integration failed to add capabilities` / `Using 'none' execute strategy ... result.length 0`.
- **It is not a VS Code version regression.** The pty host death is a runtime state of a long-running window; other windows in the same install dispatch fine. Do not roll back the VS Code build to "fix" it.
- **Fix**: reload the window (`Developer: Reload Window`) or restart VS Code to restart the pty host, then re-run the side-effect probe to confirm before dispatching.
- **Preferred host-native dispatch.** Embed the complete self-contained lane brief in the prompt to the available session/subagent tool (`create_session`, `invoke_subagent`, or the host's equivalent); do not write scratch briefs to disk. Dispatch one lane at a time and verify its first-row claim before continuing.
- **CLI fallback — the `code chat` CLI.** In this workspace the working dispatch (2026-09-25 wave) was `code chat` run via `run_in_terminal`, one session per lane: `code chat "You are operating Lane L<n> of the <date> backlog wave. Read the workspace file target/dispatch/L<n>-<lane>.txt and follow it exactly as your full brief. Claim <first-row> first. Work unattended." -m agent`. It returns immediately; verify liveness by the lane's first row turning `claimed`. This path is launched through the terminal, so a dead pty host blocks it too.

## Step 1 — Design Conflict-Free Lanes

The invariant: **no two lanes ever edit the same file.** Partition open rows by their primary file scope:

| Lane (example) | File scope | Verification environment |
|---|---|---|
| L1 win32 | `crates/native-gui-win32/src/lib.rs`, Windows capture script/assets | native Windows (`cargo test`, `--features win32`) |
| L2 gtk | `crates/native-gui-gtk/src/lib.rs`, Linux captures | WSL (`wsl.exe -d Ubuntu-24.04 bash -lc "cd /mnt/c/... && cargo check --features gtk ..."`) |
| L3 app examples | `apps/native-gui-examples/examples/common/<app>_*.rs`, `apps/native-gui-examples/examples/gui_<app>.rs` | native default + `mock_*` walkthroughs |
| L4 core | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui/tests/` | native all gates |
| L5 docs/CI | `.github/**`, `docs/**` prose, `Cargo.toml` (top-level version fields only) | python checkers + `git diff --check` |

Rules:
- Queue only rows that are `open` and session-sized; strict order inside a lane; up to 3–7 items per batch (one item is fine). Batch size never limits the whole drain.
- Skip parent/epic trackers; skip rows whose dependencies are not landed.
- **Cross-cutting rows need the union of their file scopes** (e.g. a new widget touching every backend). Keep them pending until those scopes are free, then dispatch a dedicated lane, or an exclusive single-lane batch if isolation requires it. Stop refilling conflicting scopes when such a ready row is waiting so it cannot starve.
- Maintain an explicit **gated list** of rows that cannot run on this host (macOS runtime evidence, AT tooling, benchmark hardware) so nobody claims them.
- Pick the **next free `B-xxx` id** for anything you split; re-read the file's max id immediately before filing.
- Record everything in a `## Concurrent workstream dispatch (YYYY-MM-DD)` section in `$NATIVE_GUI_PLANNING_DIR/backlog.md`: mode and concurrency limit; lane/batch IDs, session owners, reserved scopes and queues; pending cross-cutting work; gated/dependency-blocked rows with reasons; confirmed claims; verification and refill history; stop reason. Write it as **bullets, not tables** — `check_backlog.py` enforces one contiguous data table and a second table risks confusing it. Finish with `python scripts/check_backlog.py` and `git diff --check`.
- Reserve the full edit scope, including tests, examples, documentation, and generated files, before launch. Coordinator edits must also stay outside reserved scopes. Backlog row operations are the sole shared-write exception: use the lock-backed `backlog_claim`, `backlog_update`, and `backlog_append` tools when available; never rewrite the whole backlog to change a claim. A row claim alone does not protect files used by another row.

## Step 2 — Prepare Lane Briefs

For host session/subagent tools, embed the full brief directly in the prompt and do not create scratch files. For CLI fallback, either embed the full brief or write it under `target/dispatch/` and use a short prompt that points to it.

Prepare self-contained lane briefs using the structure from [`./assets/lane-brief-template.txt`](./assets/lane-brief-template.txt):
- Lane identifier and role name
- Queue of rows (`B-xxx`) with clear scope and pointers
- Claim and completion protocol (`claimed` + name + UTC stamp + plan → implement → verify → `done` with dated result in `$NATIVE_GUI_PLANNING_DIR/backlog.md`)
- Explicit **file scope + DO-NOT-TOUCH list**
- Verification expectations and house rules (never run git write commands; re-read files before editing; ignore cross-lane noise)

## Step 3 — Dispatch One Lane at a Time and Verify by Claim

Use the host's native session-creation tool (`create_session`, `invoke_subagent`, or the host's equivalent) to dispatch one session per lane. Embed the complete self-contained brief directly in its prompt; do not write scratch briefs to disk.

- In Copilot, use `relationship: "currentSession"` so each lane shares this workspace and task lifecycle. Do not request a worktree unless the user explicitly asks for one.
- In the host's agent sessions, use a distinct lane `Role` and the complete brief in `Prompt`.
- Dispatch one lane, then verify its first row is `claimed` by that lane before dispatching the next.

Hard-won mechanics:
- **Zero-disk brief delivery**: Embedding the brief in `invoke_subagent`'s `Prompt` eliminates disk scratch files, completely preventing editor tab clutter and "content of file is newer" save collisions.
- **Zero dirty editor buffers & clean file writes**: Subagents must write complete, atomically valid files to disk without leaving open editor tabs dirty or unsaved. Never leave partial, unverified, or broken syntax edits open in the workspace.
- **Verify liveness by the backlog**: The lane's first row must turn `claimed` (with the expected claimant name). If a session reports a failure or hangs, send a follow-up through the host's session messaging tool; otherwise wait through the patience window and retry with a reworded prompt.
- **Time discipline:** never block the coordinator with long blind `sleep`s (at most ~60 s per wait). Between liveness checks, do lane-safe coordinator work: draft the next wave's briefs, gate rows that are already `done`, and review finished diffs. Rely on completion notifications where the harness provides them.
- **No host session tool?** Fall back to the `code chat` CLI path only if `code` is available and its help shows the prompt/mode flags.
- **Retries must not create duplicate writers.** Keep an unconfirmed launch's scope reserved: lack of a claim is not proof the session stopped. Send a same-task follow-up to the known session first. Before replacement, obtain confirmation that the old session stopped or acknowledged cancellation. If that cannot be established, mark the handoff blocked and retain its reservation. Include lane, batch, and distinct session labels in claimants; a late duplicate must stop, not skip to another row in that scope.

## Step 4 — Operate a Rolling Drain

Repeat this scheduler loop on lane completion, row release/blocker, or handoff failure; also refresh the backlog during short status checks while agents run. Do not wait for all initial lanes to finish before checking for refill.

1. **Refresh the live backlog.** Re-read all active `open` and `claimed` rows. Paginate queries to exhaustion when supported; `backlog_query` has a result limit but no pagination, so use a complete read of the active backlog if a query reaches its limit. Reconcile known sessions and scope reservations with claims. Include rows added since the last sweep and dependencies that just became `done`; never infer completion from a count decrease or a higher max ID alone.
2. **Classify every unfinished row.** Ready = open, session-sized, not a tracker, runnable on this host, prerequisites verified done. Separate ready-but-scope-conflicting rows from host-gated, dependency-blocked, externally claimed, and failed/undelivered rows. Keep reasons and the next unblock action explicit. Do not reclaim a live sibling's row or treat a temporary file conflict as a permanent gate.
3. **Retire finished lanes safely.** A `done` row is evidence to inspect, not a free-slot signal. Obtain the lane's completion/stop report, ensure it has no outstanding claims or further writes, inspect its scoped diff, and run its required targeted verification. Reject the lane when any of these holds:
   - its tests ran a target that does not own the change (example code verified without `--example mock_<app>` / `--examples`);
   - its diff edits an asserted value, snapshot or baseline the row did not ask to change;
   - it reports a platform or a picture as verified that it could not run.
   (See `docs/guides/agent-verification-contract.md` §2–§5.) Keep its slot and scope reserved until this passes. A failure becomes an explicit repair item; prioritize repair and pause affected scopes instead of marking the lane accepted. If a lane fails, is aborted, or clashes, immediately discard its partial uncommitted edits (`git restore <paths>`) — never allow broken syntax or partial edits to sit dirty in the workspace.
4. **Refill every available slot.** Repartition the latest ready rows by priority, dependency order, and disjoint scopes against *all* remaining reservations, including live siblings, unconfirmed launches, and the coordinator. Prepare a fresh bounded brief with a new batch ID and dispatch using Step 3. Re-read row status before launch and atomically claim before work. Use a fresh session for a new independent batch; do not recycle an idle agent as a generic worker. Record the accepted completion and replacement in the dispatch section.
5. **Wait only when nothing safe fits.** If capacity remains but every ready row conflicts, wait for the relevant owner; unrelated running lanes need not finish. Give pending cross-cutting rows their reserved turn. Prefer completion notifications, perform lane-safe coordinator work between checks, and use waits no longer than about 60 s when necessary.
6. **Check quiescence, not an initial roster.** When no owned lanes are launching, running, stopping, or verifying, run Step 5's final gates and rescan the entire backlog. If new or unblocked dispatchable work exists, refill and continue. Success requires zero ready rows and zero scope-waiting rows; list remaining trackers, gates, dependency blockers, and external claims separately. Never announce all work complete while another owner is still working on an in-scope prerequisite.

Example: with a limit of 10, if five lanes finish and pass verification while five still run, dispatch up to five replacement batches whose scopes do not overlap those five active lanes. Newly filed rows participate immediately; the original ten-lane roster is not a barrier.

**Stop conditions:** default drain mode has no wave cap. An explicit user cap, cancellation, unresolved verification failure, undeliverable handoff, or lack of progress may stop the run, but that is a partial result, not success. Do not repeatedly redispatch the same released failing row: record its blocker and attempted remedy, continue independent runnable work, and report/ask for the needed decision once no safe progress remains. `single-batch` stops after its initial queues and final gates, reporting newly discovered work for its caller.

- Sibling sessions must respect scope ownership, not just row ownership. Only the confirmed owner may edit a lane's reserved files. A collaborator requests an explicit ownership transfer after the previous owner stops; it must not take the next row while the same scope is still active.
- Status sweep (all in-flight lane claims at a glance):
  ```bash
  python -X utf8 -c "import re,sys; sys.path.insert(0,'scripts'); from planning_dir import backlog_path
  for l in open(backlog_path(),encoding='utf-8'):
      m=re.match(r'^\| (B-\d+) \|',l)
      if m:
          c=[x.strip() for x in l.strip().strip('|').split('|')]
          if c[4]!='done' and 'dispatch' in c[5]: print(m.group(1),'->',c[4],'|',c[5][:60])"
  ```
- **Never run two screenshot-capture runs concurrently** — the subjects' windows can overlap and cross-contaminate frames.
- Large concurrent edits to `$NATIVE_GUI_PLANNING_DIR/backlog.md` can drop your dispatch section. If it vanishes, re-add it (per-row claims are the durable coordination record) and note the loss in your report.
- Close items exactly as the briefs say: `done` + dated one-line result + real verification output. When closing a row linked to GitHub issue(s) on a branch other than `main` (MCP `backlog_update` returns `github_issue_follow_up`), the coordinator posts a comment with the platform verification matrix on each linked issue via `python scripts/report_issue_resolution.py --backlog-id <B-xxx> ... --post` and records the URL(s) in `Notes / Result`. Split off any half that needs another lane's files into a new row (next free id) instead of stretching scope.

## Step 5 — Verify Before Declaring the Drain Done

- Per lane: the brief's verification commands, with recorded output in the row (exact command, target, passed/failed/ignored; `not run (<reason>)` for skipped platforms).
- Capture lanes: freshness sweep (every file dated today, zero stale) + image-level comparison of changed cells against the example source.
- Repo-wide: `python scripts/check_backlog.py` (0 issues), `git diff --check`, and the wave section updated with confirmed claims, retries, and any session-handoff notes.
- **Clean working tree**: `git status` must be clean. Every accepted change must be cleanly finalized or committed; any scratch files or clash debris must be cleaned up (`git restore`). The coordinator must NEVER declare the drain done while leaving uncommitted local changes that cause open editor tabs to prompt the user to save.
- Run the applicable repo-wide verification lanes for the accumulated changed paths (`verification_plan` / `screenshot-review`) once writers have quiesced. A failing gate returns the scheduler to repair work or an explicit blocked partial result; it never produces a success report.
- After gates pass, perform Step 4's final full rescan. Report batches completed, rows verified closed/released/added, final concurrency state, and each remaining row's reason. State clearly whether this was a complete host-dispatchable drain or an early stop.

## Quality Gates

- [ ] All live/reserved lanes have disjoint full file scopes; cross-cutting rows receive a conflict-free turn.
- [ ] Every dispatched lane was claim-confirmed, or explicitly reported as undelivered with its reservation retained until stopped.
- [ ] Freed slots were refilled from fresh, complete backlog scans while unrelated lanes remained active.
- [ ] Newly added/unblocked rows were included; no dispatchable rows remain after final gates and rescan (unless an explicit partial stop is reported).
- [ ] Stopped owners and successful verification, not row claims alone, released scope reservations.
- [ ] Gated rows and stop reason are recorded; checkers pass; no lane committed or edited another owner's files.
- [ ] Working tree is clean (`git status` reports nothing to commit); no lane left dirty uncommitted files or open unsaved editor buffers.

## Related Skills and Assets

- [`./assets/lane-brief-template.txt`](./assets/lane-brief-template.txt) — the lane brief skeleton used by wave 1.
- `screenshot-review` — per-platform verification cells (`L0`–`L4`), capture delta scan, and visual-defect triage conventions for wave lanes and gates.
