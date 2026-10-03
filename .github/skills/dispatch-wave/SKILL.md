---
name: dispatch-wave
description: 'Drain all host-dispatchable backlog items through conflict-free concurrent agent lanes, continuously refilling freed slots with newly added or unblocked work. Use for dispatching concurrent agents, parallelizing backlog work, running a multi-agent wave, or maximizing backlog throughput in nrg. Covers scope reservations, claim-verified handoffs, rolling refill, serialized cross-cutting work, verification, and explicit blocked-work reporting.'
argument-hint: 'Optional: concurrent lane limit (default 5), priority preference, or explicit single-batch mode — e.g. "10 lanes, prioritize Win32"'
---

# Dispatch Wave — concurrent backlog workstreams

Drains the live backlog through at most N conflict-free concurrent lanes. As a lane finishes, verify it and refill its slot from the latest backlog without waiting for unrelated lanes. Newly added rows and newly satisfied dependencies join the same run. By default, continue until all host-dispatchable work is verified complete, not just the initial queues. Read the newest dispatch section first; the 2026-09-24 archived wave is historical reference, not a current queue.

`N` is a concurrency ceiling, not a total lane or batch count. Priority preferences change ordering, not the drain scope unless the user explicitly limits it. There is no default batch cap. `single-batch` is an explicit opt-out for callers such as `dev-cycle` that own between-batch gates.

## When to Use

- "dispatch concurrent agents", "optimize backlog for concurrent workstreams", "maximum throughput", "run a wave"
- burning down a large open backlog with several agents in parallel without file conflicts
- resuming/extending an existing wave (start from its newest dispatch section; take the NEXT unclaimed queue item)

## Preconditions — check before designing anything

1. **Host dispatch mechanism**: Prefer the host's session-creation tool when available (`create_session` in Copilot; `invoke_subagent` in Antigravity). Use `code chat` only when no host session tool is available; for that route, `code` must be on PATH and `code chat --help` must show the prompt/mode flags. A missing CLI is not a blocker when the host session tool is available.
2. **CLI-only approval prerequisites** in `.vscode/settings.json` (workspace scope; working-tree edits take effect immediately — keep them in the repo so future CLI waves inherit them):
   - `"chat.permissions.default": "autopilot"` — **the critical one. `code chat`-spawned sessions do not inherit the parent chat's permission picker**; every new session starts at the `chat.permissions.default` level (enum: `"default"` | `"autoApprove"` | `"autopilot"`, default `"default"`). Without it, lanes get Default permissions and stall on tool approvals; there is no CLI flag to override it (`code chat --help` lists none).
   - `"chat.defaultConfiguration": { "approvals": "allowAll" }` — delegated/background agent sessions only (schema: `approvals` ∈ `manual|assisted|allowAll`, `mode` ∈ `interactive|plan|autopilot`). Add `"mode": "autopilot"` there too if those sessions should run at Autopilot.
   - `"chat.agent.maxRequests": 400` — the default (50) truncates multi-item lanes mid-work.
3. **Probe the CLI pipeline only when using `code chat`** with three disposable prompts before the real wave (each verified via the session store, not assumptions):
   - `code chat "Reply with exactly PROBE_OK." -m ask` — proves session creation.
   - `code chat "Run this exact command in a terminal: git rev-parse --short HEAD. Reply PROBE_OK <hash>." -m agent` — proves terminal auto-approval.
   - `code chat "Create the file target/dispatch/w1.txt containing the single line W1_OK, then reply W1_OK." -m agent` — proves edit auto-approval.
   - Sanity note: those probes prove the pipeline but **not** the permission level — `git log` and tiny file writes can pass via built-in default auto-approve rules even at Default. To assert the level, inspect the host's session record and confirm the spawned request's permission level is `"autopilot"`; `"default"` means the CLI approval prerequisite above is missing.
   - When using a host session tool, skip CLI probes and `.vscode/settings.json` CLI approval checks; verify each dispatched lane by its first backlog claim instead.
4. **Backlog state**: `python scripts/check_backlog.py` must be green (0 issues) before you touch the file; note open/claimed counts and the current highest `B-` id. `docs/backlog.md` is the only claimable source; `docs/archive/backlog-archive.md` contains completed history only. Never queue or claim archived rows. If the archive is missing/empty despite the active backlog saying history was moved, stop and report the mismatch; do not recreate historical rows.
5. **Concurrent lane limit**: default ~5 on a 12-core/32 GB host, or the user's requested limit. Count launching, running, stopping, and verifying lanes against it. Never fabricate work to fill slots; reduce concurrency when resources or file scopes require it.

## Step 1 — Design conflict-free lanes

The invariant: **no two lanes ever edit the same file.** Partition open rows by their primary file scope:

| Lane (example) | File scope | Verification environment |
|---|---|---|
| L1 win32 | `src/backend/windows_win32.rs`, Windows capture script/assets | native Windows (`cargo test`, `--features windows-backend`) |
| L2 gtk | `src/backend/linux_gtk.rs`, Linux captures | WSL (`wsl.exe -d Ubuntu-24.04 bash -lc "cd /mnt/c/... && cargo check --features gtk-backend ..."`) |
| L3 app examples | `examples/common/<app>_*.rs`, `examples/gui_<app>.rs` | native default + `mock_*` walkthroughs |
| L4 core | `src/ui.rs`, `src/async_ui.rs`, `src/widgets.rs`, `tests/` | native all gates |
| L5 docs/book/CI | `book/**`, `.github/**`, `docs/**` prose, `Cargo.toml` (top-level version fields only) | python checkers + `git diff --check` |

Rules:
- Queue only rows that are `open` and session-sized; strict order inside a lane; up to 3–7 items per batch (one item is fine). Batch size never limits the whole drain.
- Skip parent/epic trackers; skip rows whose dependencies are not landed.
- **Cross-cutting rows need the union of their file scopes** (e.g. a new widget touching every backend). Keep them pending until those scopes are free, then dispatch a dedicated lane, or an exclusive single-lane batch if isolation requires it. Stop refilling conflicting scopes when such a ready row is waiting so it cannot starve.
- Maintain an explicit **gated list** of rows that cannot run on this host (macOS runtime evidence, AT tooling, benchmark hardware) so nobody claims them.
- Pick the **next free `B-xxx` id** for anything you split; re-read the file's max id immediately before filing.
- Record everything in a `## Concurrent workstream dispatch (YYYY-MM-DD)` section in `docs/backlog.md`: mode and concurrency limit; lane/batch IDs, session owners, reserved scopes and queues; pending cross-cutting work; gated/dependency-blocked rows with reasons; confirmed claims; verification and refill history; stop reason. Write it as **bullets, not tables** — `check_backlog.py` enforces one contiguous data table and a second table risks confusing it. Finish with `python scripts/check_backlog.py` and `git diff --check`.
- Reserve the full edit scope, including tests, examples, documentation, book updates, and generated files, before launch. Coordinator edits must also stay outside reserved scopes. Backlog row operations are the sole shared-write exception: use the lock-backed `backlog_claim`, `backlog_update`, and `backlog_append` tools when available; never rewrite the whole backlog to change a claim. A row claim alone does not protect files used by another row.

## Step 2 — Prepare a self-contained lane brief per lane

Use [`./assets/lane-brief-template.txt`](./assets/lane-brief-template.txt) to prepare the complete brief. Each brief must contain: queue with per-item pointers, claim protocol (`claimed` + name + UTC stamp + plan → implement → verify → `done` with dated result), **file scope + explicit DO-NOT-TOUCH list**, lane verification commands, and house rules (one item at a time; release a row back to `open` with a progress note if you cannot finish; no `git commit`/`push`/`checkout`/`reset`/`stash`; re-read files before editing; note cross-lane build noise instead of fixing other lanes' files).

When using a host session tool, embed the full brief directly in the session prompt; do not create scratch files. When using `code chat`, either embed the full brief or write it to `target/dispatch/` and use a short prompt that points to it. Briefs remain self-contained if custom skill modes fail to load.

## Step 3 — Dispatch one lane at a time and verify by claim

**Copilot host session tool (`create_session`)**:
- Create one session per lane with `relationship: "currentSession"` so it shares this workspace and task lifecycle. Do not use `independent` or request a worktree unless the user explicitly asks for one.
- Set a descriptive lane title and put the complete brief in `prompt`. Ask the lane to claim its first row before doing other work.
- Dispatch one lane, then confirm its first backlog row is `claimed` by the expected lane before dispatching the next. Session creation alone does not prove the handoff succeeded.

**Antigravity host subagent (`invoke_subagent`)**:
- Dispatch one subagent per lane with the complete brief in `Prompt`, a distinct lane `Role`, and the host's self-contained agent type. Verify each first-row claim before proceeding.

**VS Code CLI fallback (`code chat`)**:
```
code chat "Lane L<n> of the <date> backlog wave. Read the workspace file target/dispatch/L<n>-<lane>.txt and follow it exactly as your full brief. Claim <first-row> first. Work unattended." -m agent
```

Hard-won mechanics (all observed in the 2026-09-24 wave):

- For CLI dispatch, **keep the bootstrap prompt short and single-line; point at the brief file.** Host session tools receive the full brief directly.
- **CLI-spawned sessions take their permission level from `chat.permissions.default`, never from the parent session's picker** (the setting behind the "Autopilot (Preview)" chip). If a CLI lane shows Default permissions or stops on approvals, fix that workspace setting before launching more CLI sessions; in-flight sessions keep the level they started with. Host session tools follow their own permission model.
- **Invoke CLI `code chat` directly from the terminal, one command per lane.** Wrapping it in a PowerShell script (`& code chat $prompt | Out-Null` inside a `.ps1`) silently no-ops — 0 sessions from 20 scripted invocations vs most succeeding when invoked directly.
- `-m agent` and `-m backlog-dev` both work. Do **not** use `-n` (new-window) for lane work: it opens an empty window whose chat has no workspace files.
- **Verify liveness by the backlog, never by session metadata**: the lane's first row must turn `claimed` (with the expected claimant name) within ~2–4 minutes. Session/transcript indexing may lag, so do not use transcript searches as claim confirmation.
- **Time discipline:** never block the coordinator with long blind `sleep`s (at most ~60 s per wait). Between liveness checks, do lane-safe coordinator work: draft the next wave's briefs, gate rows that are already `done`, and review finished diffs. Rely on completion notifications where the harness provides them.
- Handoffs drop silently roughly a third of the time, and late deliveries are real (a session can claim minutes after dispatch). Wait out the patience window before a **reworded** follow-up ("Execute the lane brief stored in target/dispatch/… and carry out its instructions; start by claiming …"). A replacement launch additionally requires the stopped-owner check below.
- **Retries must not create duplicate writers.** Keep an unconfirmed launch's scope reserved: lack of a claim is not proof the session stopped. Send a same-task follow-up to the known session first. Before replacement, obtain confirmation that the old session stopped or acknowledged cancellation. If that cannot be established, mark the handoff blocked and retain its reservation. Include lane, batch, and distinct session labels in claimants; a late duplicate must stop, not skip to another row in that scope.

## Step 4 — Operate a rolling drain

Repeat this scheduler loop on lane completion, row release/blocker, or handoff failure; also refresh the backlog during short status checks while agents run. Do not wait for all initial lanes to finish before checking for refill.

1. **Refresh the live backlog.** Re-read all active `open` and `claimed` rows. Paginate queries to exhaustion when supported; `backlog_query` has a result limit but no pagination, so use a complete read of the active backlog if a query reaches its limit. Reconcile known sessions and scope reservations with claims. Include rows added since the last sweep and dependencies that just became `done`; never infer completion from a count decrease or a higher max ID alone.
2. **Classify every unfinished row.** Ready = open, session-sized, not a tracker, runnable on this host, prerequisites verified done. Separate ready-but-scope-conflicting rows from host-gated, dependency-blocked, externally claimed, and failed/undelivered rows. Keep reasons and the next unblock action explicit. Do not reclaim a live sibling's row or treat a temporary file conflict as a permanent gate.
3. **Retire finished lanes safely.** A `done` row is evidence to inspect, not a free-slot signal. Obtain the lane's completion/stop report, ensure it has no outstanding claims or further writes, inspect its scoped diff, and run its required targeted verification. Keep its slot and scope reserved until this passes. A failure becomes an explicit repair item; prioritize repair and pause affected scopes instead of marking the lane accepted.
4. **Refill every available slot.** Repartition the latest ready rows by priority, dependency order, and disjoint scopes against *all* remaining reservations, including live siblings, unconfirmed launches, and the coordinator. Prepare a fresh bounded brief with a new batch ID and dispatch using Step 3. Re-read row status before launch and atomically claim before work. Use a fresh session for a new independent batch; do not recycle an idle agent as a generic worker. Record the accepted completion and replacement in the dispatch section.
5. **Wait only when nothing safe fits.** If capacity remains but every ready row conflicts, wait for the relevant owner; unrelated running lanes need not finish. Give pending cross-cutting rows their reserved turn. Prefer completion notifications, perform lane-safe coordinator work between checks, and use waits no longer than about 60 s when necessary.
6. **Check quiescence, not an initial roster.** When no owned lanes are launching, running, stopping, or verifying, run Step 5's final gates and rescan the entire backlog. If new or unblocked dispatchable work exists, refill and continue. Success requires zero ready rows and zero scope-waiting rows; list remaining trackers, gates, dependency blockers, and external claims separately. Never announce all work complete while another owner is still working on an in-scope prerequisite.

Example: with a limit of 10, if five lanes finish and pass verification while five still run, dispatch up to five replacement batches whose scopes do not overlap those five active lanes. Newly filed rows participate immediately; the original ten-lane roster is not a barrier.

**Stop conditions:** default drain mode has no wave cap. An explicit user cap, cancellation, unresolved verification failure, undeliverable handoff, or lack of progress may stop the run, but that is a partial result, not success. Do not repeatedly redispatch the same released failing row: record its blocker and attempted remedy, continue independent runnable work, and report/ask for the needed decision once no safe progress remains. `single-batch` stops after its initial queues and final gates, reporting newly discovered work for its caller.

- Sibling sessions must respect scope ownership, not just row ownership. Only the confirmed owner may edit a lane's reserved files. A collaborator requests an explicit ownership transfer after the previous owner stops; it must not take the next row while the same scope is still active.
- Status sweep (all in-flight lane claims at a glance):
  ```bash
  python -X utf8 -c "import re
  for l in open('docs/backlog.md',encoding='utf-8'):
      m=re.match(r'^\| (B-\d+) \|',l)
      if m:
          c=[x.strip() for x in l.strip().strip('|').split('|')]
          if c[4]!='done' and 'dispatch' in c[5]: print(m.group(1),'->',c[4],'|',c[5][:60])"
  ```
- **Never run two screenshot-capture runs concurrently** — the subjects' windows can overlap and cross-contaminate frames. Before capturing, check for fresh writes under `docs/screenshots/**` and running example processes; if a sibling's capture is live, wait it out and re-capture only what is stale afterward.
- Some sessions in this repo commit the whole tree liberally. Your uncommitted lane work may be committed by someone else — that is acceptable; never run destructive git commands, and record cross-lane noise instead of reverting others.
- Large concurrent edits to `docs/backlog.md` can drop your dispatch section. If it vanishes, re-add it (per-row claims are the durable coordination record) and note the loss in your report.
- Close items exactly as the briefs say: `done` + dated one-line result + real verification output. Split off any half that needs another lane's files into a new row (next free id) instead of stretching scope.

## Step 5 — Verify before declaring the drain done

- Per lane: the brief's verification commands, with recorded output in the row.
- Capture lanes: freshness sweep (every file dated today, zero stale) + image-level comparison of changed cells against the example source. Extract the committed baseline binary-safely for comparison: `cmd /c "git show HEAD:<path> > target\old.png"` then compare with `view_image`.
- Repo-wide: `python scripts/check_backlog.py` (0 issues), `git diff --check`, and the wave section updated with confirmed claims, retries, and any session-handoff notes.
- Run the applicable repo-wide verification lanes for the accumulated changed paths (`verification_plan` / `test-matrix`) once writers have quiesced. A failing gate returns the scheduler to repair work or an explicit blocked partial result; it never produces a success report.
- After gates pass, perform Step 4's final full rescan. Report batches completed, rows verified closed/released/added, final concurrency state, and each remaining row's reason. State clearly whether this was a complete host-dispatchable drain or an early stop.

## Quality gates

- [ ] All live/reserved lanes have disjoint full file scopes; cross-cutting rows receive a conflict-free turn.
- [ ] Dispatch prerequisites passed for the selected path: session-tool handoffs verified by claims, or CLI settings/probes verified before CLI dispatch.
- [ ] Every dispatched lane confirmed by a `claimed` row — unconfirmed lanes followed up safely or reported as undelivered with reservations retained until stopped.
- [ ] Gated list published so no session claims host-impossible rows.
- [ ] Wave section present, bullet-formatted, current; checkers green.
- [ ] No lane session ran commits or touched another lane's files.
- [ ] Freed slots were refilled from fresh, complete backlog scans while unrelated lanes remained active.
- [ ] Newly added/unblocked rows were included; no dispatchable rows remain after final gates and rescan (unless an explicit partial stop is reported).
- [ ] Stopped owners and successful verification, not row claims alone, released scope reservations.

## Related skills and assets

- [`./assets/lane-brief-template.txt`](./assets/lane-brief-template.txt) — the lane brief skeleton used by wave 1.
- `test-matrix` — per-platform verification cells the briefs reference.
- `gallery-review` — capture-defect triage conventions for capture-heavy lanes.
- `book-update` — the docs/book lane's maintenance duties.
