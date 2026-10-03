---
name: dispatch-wave
description: 'Optimize docs/backlog.md into conflict-free workstream lanes and dispatch a verified wave of concurrent Antigravity subagents to complete them at maximum throughput. Covers lane design (disjoint file scopes), dispatch prerequisites, verified dispatch using `invoke_subagent`, sibling-session coordination, capture-run collision rules, and row-closing/verification conventions.'
argument-hint: 'Optional: lane count target (default 5) and rows to prioritize — e.g. "5 lanes, prioritize Win32"'
---

# Dispatch Wave — concurrent backlog workstreams

Turns the open backlog into N conflict-free lanes, dispatches one concurrent host session per lane, verifies each handoff by its first backlog claim, and keeps the wave coordinated through `docs/backlog.md`. The 2026-09-24 wave (five lanes, "Concurrent workstream dispatch" section in `docs/backlog.md`) is the reference run — read that section first; it is the living lane map, wave-2 roster, and gated-row list.

## When to Use

- "dispatch concurrent agents", "optimize backlog for concurrent workstreams", "maximum throughput", "run a wave"
- burning down a large open backlog with several agents in parallel without file conflicts
- resuming/extending an existing wave (start from its newest dispatch section; take the NEXT unclaimed queue item)

## Preconditions — check before designing anything

1. **Host dispatch mechanism**: Prefer the host's session-creation tool when available (`invoke_subagent` in Antigravity; Copilot's native session-creation tool). Use `code chat` only when no host session tool is available; verify `code chat --help` exposes the required prompt/mode flags. A missing CLI is not a blocker when the host session tool is available.
2. **Backlog state**: `python scripts/check_backlog.py` must be green (0 issues) before you touch the file; note open/claimed counts and the current highest `B-` id. `docs/backlog.md` is the only claimable source; `docs/archive/backlog-archive.md` contains completed history only. Never queue or claim archived rows. If the archive is missing/empty despite the active backlog saying history was moved, stop and report the mismatch; do not recreate historical rows.
3. **Wave size**: ~5 lanes on a 12-core/32 GB host. More lanes queue on the shared cargo target-dir lock and multiply model-rate pressure; fewer underuse the host.
4. **Terminal / pty host alive (CLI fallback only)**: If using `code chat`, `run_in_terminal` must actually execute a command — verify with a side-effect probe (write a scratch file, read it back). If every command returns "Command produced no output" and probe files are never created, the window's **pty host is dead**; see the section below. Do not use the CLI path on a dead terminal. Host session tools do not depend on the terminal pty.

## Terminal / pty host — when every command returns no output

If `run_in_terminal` (and `run_task`) return "Command produced no output" for every command, and a side-effect probe (e.g. `Set-Content`/`echo ... > file` to a scratch path) never creates the file, the window's **pty host process is dead** — commands are not executing at all. This diagnosis only blocks the CLI fallback, not a working host session-creation tool.

- **Confirm** in `~/.vscode/logs/<latest>/main.log` for `No ptyHost heartbeat after N seconds`, and in `terminal.log` for `Shell integration failed to add capabilities` / `Using 'none' execute strategy ... result.length 0`.
- **It is not a VS Code version regression.** The pty host death is a runtime state of a long-running window; other windows in the same install dispatch fine. Do not roll back the VS Code build to "fix" it.
- **Fix**: reload the window (`Developer: Reload Window`) or restart VS Code to restart the pty host, then re-run the side-effect probe to confirm before dispatching.
- **Preferred host-native dispatch.** Embed the complete self-contained lane brief in the prompt to the available session/subagent tool (`create_session` in Copilot; `invoke_subagent` in Antigravity); do not write scratch briefs to disk. Dispatch one lane at a time and verify its first-row claim before continuing.
- **CLI fallback — the `code chat` CLI.** In this workspace the working dispatch (2026-09-25 wave) was `code chat` run via `run_in_terminal`, one session per lane: `code chat "You are operating Lane L<n> of the <date> backlog wave. Read the workspace file target/dispatch/L<n>-<lane>.txt and follow it exactly as your full brief. Claim <first-row> first. Work unattended." -m agent`. It returns immediately; verify liveness by the lane's first row turning `claimed`. This path is launched through the terminal, so a dead pty host blocks it too.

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

## Step 2 — Prepare lane briefs

For host session/subagent tools, embed the full brief directly in the prompt and do not create scratch files. For CLI fallback, either embed the full brief or write it under `target/dispatch/` and use a short prompt that points to it.

Prepare self-contained lane briefs using the structure from [`./assets/lane-brief-template.txt`](./assets/lane-brief-template.txt):
- Lane identifier and role name
- Queue of rows (`B-xxx`) with clear scope and pointers
- Claim and completion protocol (`claimed` + name + UTC stamp + plan → implement → verify → `done` with dated result in `docs/backlog.md`)
- Explicit **file scope + DO-NOT-TOUCH list**
- Verification expectations and house rules (never run git write commands; re-read files before editing; ignore cross-lane noise)

## Step 3 — Dispatch one lane at a time and verify by claim

Use the host's native session-creation tool (`create_session` in Copilot or `invoke_subagent` in Antigravity) to dispatch one session per lane. Embed the complete self-contained brief directly in its prompt; do not write scratch briefs to disk.

- In Copilot, use `relationship: "currentSession"` so each lane shares this workspace and task lifecycle. Do not request a worktree unless the user explicitly asks for one.
- In Antigravity, use a distinct lane `Role` and the complete brief in `Prompt`.
- Dispatch one lane, then verify its first row is `claimed` by that lane before dispatching the next.

Hard-won mechanics:
- **Zero-disk brief delivery**: Embedding the brief in `invoke_subagent`'s `Prompt` eliminates disk scratch files, completely preventing editor tab clutter and "content of file is newer" save collisions.
- **Verify liveness by the backlog**: The lane's first row must turn `claimed` (with the expected claimant name). If a session reports a failure or hangs, send a follow-up through the host's session messaging tool; otherwise wait through the patience window and retry with a reworded prompt.
- **Time discipline:** never block the coordinator with long blind `sleep`s (at most ~60 s per wait). Between liveness checks, do lane-safe coordinator work: draft the next wave's briefs, gate rows that are already `done`, and review finished diffs. Rely on completion notifications where the harness provides them.
- **No host session tool?** Fall back to the `code chat` CLI path only if `code` is available and its help shows the prompt/mode flags.

## Step 4 — Operate the wave

- Dispatched sessions may interact with you. Treat them as collaborators — they take the **next unclaimed** queue item, and leave claimed rows alone.
- Status sweep (all in-flight lane claims at a glance):
  ```bash
  python -X utf8 -c "import re
  for l in open('docs/backlog.md',encoding='utf-8'):
      m=re.match(r'^\| (B-\d+) \|',l)
      if m:
          c=[x.strip() for x in l.strip().strip('|').split('|')]
          if c[4]!='done' and 'dispatch' in c[5]: print(m.group(1),'->',c[4],'|',c[5][:60])"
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
