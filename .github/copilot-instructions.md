# Copilot instructions for native-gui-rs

The full project guidance is `AGENTS.md` — read it before working here. It is the
single source of truth for conventions, build/test commands, and gotchas. This file
is the short version that applies to every session.

## Default workflow (do these in order)

1. **Claim before you work.** `docs/backlog.md` is the shared work table and several
   agents edit it concurrently. Call the `ngrs-mcp` MCP tools (configured in
   `.vscode/mcp.json`): `backlog_board` (WIP with claim ages, stale/takeover-eligible
   claims, next ready rows), `backlog_query` (id/status/priority/`claimed_by=`/
   `text=`), `backlog_claim` (takes a row; agent = name + UTC timestamp; one winner),
   `backlog_update` (progress + close with the evidence you ran). Never hand-edit the
   table.
2. **Plan verification before running it.** Call `verification_plan` with your
   repository-relative changed paths, then run the lanes it returns with `run_lane`
   (`example_run` for `mock_*` walkthroughs, `gallery_verify` for screenshots). Do not
   re-derive lanes from prose while the tool is available; a `timeout` status is not a
   pass.
3. **Look up facts instead of guessing.** `widget_catalog` / `widget_props` for the
   widget model, `ui_snippet` to turn a widget tree into `ui!` code, `new_example_pair`
   / `new_widget_scaffold` for scaffolding, `docs_lookup` + `resources/read` for the
   canonical section of any doc, `prompts/get` for the repository skills
   (add-widget, test-matrix, gallery-review, book-update, macos-verify, cocoa-backend).

## Rules that CI enforces

- The backlog table must stay well-formed (`scripts/check_backlog.py`, the `mcp` CI
  job runs `backlog_validate` on every push).
- Every example must compile with default features (`cargo check --examples`), and
  `gui_*`/`mock_*` pairs plus the runner-script wiring are checked by
  `scripts/check_example_coverage.py`.
- Docs on the reading path must be valid UTF-8 (`scripts/check_mojibake.py`).
- Generated files (`docs/screenshot-gallery.md`, `docs/example-gallery.md`,
  `docs/screenshots/manifest.json`) are regenerated, never hand-edited.

If the `ngrs-mcp` server is not running, follow the same protocol with the raw
commands (the cargo lanes and `python scripts/check_*.py`) and say so in your notes —
see `docs/mcp.md` ("When the server is not available"). Never invent a shortcut around
the backlog table.

Guide: `docs/mcp.md` · conventions: `AGENTS.md` · contributing: `CONTRIBUTING.md`.
