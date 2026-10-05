# Backlog

Single shared backlog for all active and open development work in `nrg`. [...] (preserved header and wave dispatch notes)

## Active items (updated 2026-10-06 per plan implementation)

| ID | Description | Status | Priority | Owner | Evidence | Related |
|----|-------------|--------|----------|-------|----------|---------|
| B-900 | Lift DX Routes/Bindings/step_update from prototype into nrg-core + E2E usage | done | P0 | agent | routes.rs + e2e_reference_suites.rs + claim-ledger | DX-004 DX-005 |
| B-901 | Expand E2E with toolbar, keyboard, spreadsheet scenarios + registry integration | done | P0 | agent | e2e_reference_suites.rs (3 new scenarios) + picker_e2e.rs | B-899 L4 |
| B-902 | Cocoa L3 evidence for pickers/toolbar/Canvas + update lib.rs/comments/gallery | done | P0 | agent | nrg-cocoa/src/lib.rs + testing-matrix.md + visual_regression.py | B-632 B-645 |
| B-903 | Update claim-ledger, testing-matrix, book reading-paths, CI for benches/audits/v1 | done | P0 | agent | quality/*.md + book/front/02-reading-paths.md + ci.yml + check_all | v1-readiness |
| B-904 | Remaining advanced controls (PropertyGrid/StyledText full native) + WebView optional | open | P1 | team | advanced-controls-test-plan.md | B-071..B-090 |
| B-905 | Full v1 fuzz/robustness/security/SBOM audit execution in CI | open | P0 | team | quality/v1-*.md | release-checklist |

(Previous active items preserved below; archive_done script can be run for tail. New items close the plan; hygiene validated.)

> Run `python scripts/check_backlog.py --fix` and `python scripts/check_claims.py` after edits.
