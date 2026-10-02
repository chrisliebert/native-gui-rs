---
name: dispatch-wave
description: 'Optimize docs/backlog.md into conflict-free workstream lanes and dispatch a verified wave of concurrent Antigravity subagents to complete them at maximum throughput. Covers lane design (disjoint file scopes), dispatch prerequisites, verified dispatch using `invoke_subagent`, sibling-session coordination, capture-run collision rules, and row-closing/verification conventions.'
argument-hint: 'Optional: lane count target (default 5) and rows to prioritize — e.g. "5 lanes, prioritize Win32"'
---

# Dispatch Wave — concurrent backlog workstreams

Turns the open backlog into N conflict-free lanes, dispatches one concurrent Antigravity subagent per lane, verifies each handoff by its first backlog claim, and keeps the wave coordinated through `docs/backlog.md`. The 2026-09-24 wave (five lanes, "Concurrent workstream dispatch" section in `docs/backlog.md`) is the reference run — read that section first; it is the living lane map, wave-2 roster, and gated-row list.

## When to Use

- "dispatch concurrent agents", "optimize backlog for concurrent workstreams", "maximum throughput", "run a wave"
- burning down a large open backlog with several agents in parallel without file conflicts
- resuming/extending an existing wave (start from its newest dispatch section; take the NEXT unclaimed queue item)

## Preconditions — check before designing anything

1. **Host dispatch mechanism**: You must have access to the `invoke_subagent` tool.
2. **Backlog state**: `python scripts/check_backlog.py` must be green (0 issues) before you touch the file; note open/claimed counts and the current highest `B-` id. `docs/backlog.md` is the only claimable source; `docs/archive/backlog-archive.md` contains completed history only. Never queue or claim archived rows. If the archive is missing/empty despite the active backlog saying history was moved, stop and report the mismatch; do not recreate historical rows.
3. **Wave size**: ~5 lanes on a 12-core/32 GB host. More lanes queue on the shared cargo target-dir lock and multiply model-rate pressure; fewer underuse the host.
4. **Terminal / pty host alive**: `run_in_terminal` must actually execute a command — verify with a side-effect probe (write a scratch file, read it back). If every command returns "Command produced no output" and probe files are never created, the window's **pty host is dead**; see the section below. Do not design or dispatch a wave on a dead terminal: every verification gate and the `code chat` CLI dispatch path go through it.

## Terminal / pty host — when every command returns no output

If `run_in_terminal` (and `run_task`) return "Command produced no output" for every command, and a side-effect probe (e.g. `Set-Content`/`echo ... > file` to a scratch path) never creates the file, the window's **pty host process is dead** — commands are not executing at all. This is worse than a shell-integration timeout (where the command runs but its output is not captured).

- **Confirm** in `~/.vscode/logs/<latest>/main.log` for `No ptyHost heartbeat after N seconds`, and in `terminal.log` for `Shell integration failed to add capabilities` / `Using 'none' execute strategy ... result.length 0`.
- **It is not a VS Code version regression.** The pty host death is a runtime state of a long-running window; other windows in the same install dispatch fine. Do not roll back the VS Code build to "fix" it.
- **Fix**: reload the window (`Developer: Reload Window`) or restart VS Code to restart the pty host, then re-run the side-effect probe to confirm before dispatching.
- **Proven dispatch mechanism — the `code chat` CLI.** In this workspace the working dispatch (2026-09-25 wave) was the `code chat` CLI run via `run_in_terminal`, one background session per lane: `code chat "You are operating Lane L<n> of the <date> backlog wave. Read the workspace file target/dispatch/L<n>-<lane>.txt and follow it exactly as your full brief. Claim <first-row> first. Work unattended." -m agent`. It returns immediately and the session runs in the background; verify liveness by the lane's first row turning `claimed`. This path is launched through the terminal, so a dead pty host blocks it too.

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
- Queue only rows that are `open` and session-sized; strict order inside a lane; 3–7 items per lane (one session completes a few items, not twenty).
- Skip parent/epic trackers; skip rows whose dependencies are not landed.
- **Cross-cutting rows go to wave 2** (they need files from two scopes — e.g. a new widget touching every backend). Never give them to a lane.
- Maintain an explicit **gated list** of rows that cannot run on this host (macOS runtime evidence, AT tooling, benchmark hardware) so nobody claims them.
- Pick the **next free `B-xxx` id** for anything you split; re-read the file's max id immediately before filing.
- Record everything in a `## Concurrent workstream dispatch (YYYY-MM-DD)` section in `docs/backlog.md`: lane map (scope + queue), wave-2 roster, gated list, house rules, and the confirmed-claim summary. Write it as **bullets, not tables** — `check_backlog.py` enforces one contiguous data table and a second table risks confusing it. Finish with `python scripts/check_backlog.py` and `git diff --check`.

## Step 2 — Prepare lane briefs (Zero-disk-brief policy)

**Never write scratch brief files to disk (such as `target/dispatch/`)**. In Antigravity IDE / VS Code, creating or opening files on disk causes the editor to automatically open them as active tabs. When subsequent waves or concurrent subagents rewrite those files, background auto-save causes file collision warnings (`Failed to save: The content of the file is newer`).

Instead, prepare self-contained lane briefs directly in memory using the structure from [`./assets/lane-brief-template.txt`](./assets/lane-brief-template.txt):
- Lane identifier and role name
- Queue of rows (`B-xxx`) with clear scope and pointers
- Claim and completion protocol (`claimed` + name + UTC stamp + plan → implement → verify → `done` with dated result in `docs/backlog.md`)
- Explicit **file scope + DO-NOT-TOUCH list**
- Verification expectations and house rules (never run git write commands; re-read files before editing; ignore cross-lane noise)

## Step 3 — Dispatch subagents with embedded briefs

Use the `invoke_subagent` tool to dispatch the concurrent agents. Pass an array of subagents with the self-contained brief embedded directly in the `Prompt` parameter:

- `TypeName`: `self` (inherits your full capabilities)
- `Role`: `Lane L<n> - <lane name>`
- `Prompt`: The complete, self-contained lane brief text (including queue, file scope, verification commands, and completion reporting protocol).

Hard-won mechanics:
- **Zero-disk brief delivery**: Embedding the brief in `invoke_subagent`'s `Prompt` eliminates disk scratch files, completely preventing editor tab clutter and "content of file is newer" save collisions.
- **Verify liveness by the backlog**: The lane's first row must turn `claimed` (with the expected claimant name). If a subagent reports a failure or hangs, you can use `send_message` with their ConversationId to prompt them to retry.
- **No `invoke_subagent` in the toolset?** Fall back to the `code chat` CLI path: `code chat "<brief>" -m agent` per lane via `run_in_terminal`.

## Step 4 — Operate the wave

- Subagents may interact with you. Treat them as collaborators — they take the **next unclaimed** queue item, and leave claimed rows alone.
- Status sweep (all in-flight lane claims at a glance):
  ```bash
  python -X utf8 -c "import re
  for l in open('docs/backlog.md',encoding='utf-8'):
      m=re.match(r'^\| (B-\d+) \|',l)
      if m:
          c=[x.strip() for x in l.strip().strip('|').split('|')]
          if c[4]!='done' and 'agent' in c[5]: print(m.group(1),'->',c[4],'|',c[5][:60])"
  ```
- **Never run two screenshot-capture runs concurrently** — the subjects' windows can overlap and cross-contaminate frames.
- Large concurrent edits to `docs/backlog.md` can drop your dispatch section. If it vanishes, re-add it (per-row claims are the durable coordination record) and note the loss in your report.
- Close items exactly as the briefs say: `done` + dated one-line result + real verification output. Split off any half that needs another lane's files into a new row (next free id) instead of stretching scope.

## Step 5 — Verify before declaring the wave done

- Per lane: the brief's verification commands, with recorded output in the row.
- Capture lanes: freshness sweep (every file dated today, zero stale) + image-level comparison of changed cells against the example source.
- Repo-wide: `python scripts/check_backlog.py` (0 issues), `git diff --check`, and the wave section updated with confirmed claims, retries, and any session-handoff notes.

## Related skills and assets

- [`./assets/lane-brief-template.txt`](./assets/lane-brief-template.txt) — the lane brief skeleton used by wave 1.
- `test-matrix` — per-platform verification cells the briefs reference.
- `gallery-review` — capture-defect triage conventions for capture-heavy lanes.
- `book-update` — the docs/book lane's maintenance duties.
