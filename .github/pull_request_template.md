## Summary

<!-- What changed and why. -->

Advances: <!-- B-nnn (the claimed backlog row) -->

## Protocol checklist

- [ ] The work was claimed in `docs/backlog.md` via `backlog_claim` before starting (row `B-___`), and the row is closed with the commands/artifacts you ran in its Notes.
- [ ] `verification_plan` was run for the changed paths and the applicable lanes were run (`run_lane` / `example_run`); failures and unavailable lanes are explained, not hidden. If the MCP server was unavailable, the raw commands and that fact are recorded in the row.
- [ ] `python scripts/check_backlog.py` passes if the table changed; `python scripts/check_mojibake.py` passes for docs edits.
- [ ] Generated files were regenerated, not hand-edited (`docs/screenshot-gallery.md`, `docs/example-gallery.md`, `docs/screenshots/manifest.json`).
- [ ] `CHANGELOG.md` covers the user-visible changes, and claim wording matches the evidence tier (compile vs unit vs runtime vs screenshot).
