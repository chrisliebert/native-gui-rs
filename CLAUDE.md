# Claude Code instructions

Read `AGENTS.md` first — it is the single source of truth for conventions, commands,
and gotchas in this repository. `docs/mcp.md` is the guide to the repository's own MCP
server.

The `native-gui-rs` MCP server is configured in `.mcp.json`; use it for the shared
workflow:

- `backlog_board` / `backlog_query` / `backlog_claim` / `backlog_update` — claim a
  backlog row before starting (agent = name + UTC timestamp), keep its Plan and Notes
  truthful, and close it with the evidence you ran. Never hand-edit `docs/backlog.md`.
- `verification_plan` → `run_lane` (`example_run` for `mock_*`) — plan and run the test
  lanes for your changed paths instead of re-deriving them from prose.
- `widget_props` / `widget_catalog` / `ui_snippet` / `new_example_pair` /
  `new_widget_scaffold` / `docs_lookup` — widget facts, code generation, scaffolding,
  and doc lookup.

The repository skills (add-widget, test-matrix, gallery-review, book-update,
macos-verify, cocoa-backend) are served as MCP prompts with the same names.
