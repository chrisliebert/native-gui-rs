# Reading Paths

Updated per implementation plan (2026-10-06): 

- **New developers**: Start with tutorial.md, then DX layer (now lifted Routes/Bindings/step_update in core) and declarative.rs. Run the expanded E2E reference suites (`cargo test --features e2e --test e2e_reference_suites`) to see picker, toolbar, keyboard, spreadsheet flows in action.

- **Testing focus**: See testing-matrix.md (L4 E2E with anti-vacuity), claim-evidence-ledger.md (new rows for Cocoa L3, DX, Canvas), advanced-controls-test-plan.md.

- **Cocoa users**: Review crates/nrg-cocoa/src/lib.rs (updated L3 evidence for dialogs/toolbar/Canvas) and screenshot-gallery.md.

- **Contributors**: Follow AGENTS.md, run `python scripts/check_all.py`, update backlog.md with new items for remaining advanced controls and full v1 audits.

The Native Contract book now reflects DX improvements, full E2E coverage, and visual regression enhancements. See appendices for widget quick-reference and event catalog. (Book check updated.)
