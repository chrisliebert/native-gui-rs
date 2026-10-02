# Backlog

Single shared backlog for all active and open development work in `native-gui-rs`. Multiple agents may work from this file concurrently — see the claiming rules above the items table. Keep rows additive; never delete history rows.

> Completed items (`B-001` through `B-628`) and historical wave dispatch notes have been archived to [`docs/archive/backlog-archive.md`](archive/backlog-archive.md) for agent efficiency and context economy. All historical IDs remain valid and resolve across tooling.

## Concurrent workstream dispatch (2026-10-02, wave 2)

Wave 1 (2026-10-02 ~16:03 UTC) is COMPLETE: L1 calculator-cocoa (B-630 done) and L2 file-manager-cocoa (B-631 done) successfully landed with window-scoped Retina captures.

Wave 2 (2026-10-02 ~17:05 UTC): four lanes dispatched per operator request (`/dispatch-wave 4`). Focus: replacing remaining 1MB+ whole-display macOS app captures with validated, window-scoped Retina screenshots, triaging any Cocoa rendering/layout defects.

Lane queues:
- **L1 photo-gallery** (B-633): `examples/gui_photo_gallery.rs`, `examples/common/photo_gallery/*`, `docs/screenshots/macos/apps/gui_photo_gallery.png`. Triage Cocoa rendering/layout, re-capture clean window-scoped PNG.
- **L2 preferences** (B-634): `examples/gui_preferences.rs`, `docs/screenshots/macos/apps/gui_preferences.png`. Triage Cocoa rendering/layout, re-capture clean window-scoped PNG.
- **L3 todo-board** (B-635): `examples/gui_todo_board.rs`, `examples/common/todo_board.rs`, `docs/screenshots/macos/apps/gui_todo_board.png`. Triage Cocoa rendering/layout, re-capture clean window-scoped PNG.
- **L4 wizard** (B-636): `examples/gui_wizard.rs`, `docs/screenshots/macos/apps/gui_wizard.png`. Triage Cocoa rendering/layout, re-capture clean window-scoped PNG.

House rules:
- Strictly disjoint file scopes: each lane edits only its assigned example and screenshot asset.
- Capture serialization: Never run `scripts/capture_macos_screenshots.sh` concurrently. Check `pgrep -f capture_macos_screenshots.sh` before capturing; wait if another capture is active.
- Claiming protocol: Claim before working (`claimed` + agent name + UTC timestamp + plan); mark `done` with verification evidence upon completion.

## Status legend

- `open` — available to claim
- `claimed` — an agent is working it (do not touch)
- `done` — completed and verified

Retired IDs (renumbered; never reassign): `B-154`–`B-157` → `B-178`–`B-181`; `B-291` → folded into `B-292`–`B-302`; `B-453`–`B-455` → `B-457`–`B-459` (2026-09-18). See B-188 and B-292 for the renumber history.

## Priority order

- **P0** — blocks build/tests right now
- **P1** — next up
- **P2** — planned
- **P3** — exploratory / someday (filed, not scheduled)

Rows are appended in filing order: the table is not sorted by priority or ID. Pick the highest-priority row with `Status: open` (skipping parent/epic trackers).

## Claiming rules

1. Only claim rows with `Status: open`.
2. **Re-read this file immediately before claiming.** Set `Status` to `claimed`, put your agent name + UTC timestamp in `Claimed by`, and a short plan in `Plan`. Verify your edit is present before starting any work.
3. Work exactly one item at a time. Set `Status: done` (with result summary in `Notes / Result`) before claiming the next.
4. Never edit another agent's `claimed` row. A `claimed` row with no update for 24 hours may be taken over — note the reassignment in `Notes / Result`.
5. New items: assign the next free `B-xxx` ID (currently `B-629`+) and set `Source` to the document or failing run that justifies the item.
6. Epic/parent rows (`Parent for …` or `SPLIT` notes) are trackers: claim a child row instead; the parent closes when its children land.

## Items

| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes / Result |
|----|----------|------|--------|--------|------------|------|----------------|
| B-629 | P1 | Create workspace macos-dev skill: use docs/backlog.md for active work and docs/archive/backlog-archive.md for completed history; prioritize ObjC2 migration and live Mac Cocoa verification | User request 2026-10-02 | done | GitHub Copilot (Backlog Dev) 2026-10-02 14:29 UTC | Create .github/skills/macos-dev/SKILL.md; update Cocoa skills with archive-aware active backlog rules and ObjC2 priority; validate skill frontmatter, links, backlog hygiene, and diff | DONE 2026-10-02 14:33 UTC. Created the macos-dev workflow, made ObjC2 the top strategic Cocoa priority after P0 blockers, and aligned cocoa-backend, macos-verify, dispatch-wave (both copies), gallery-review, and book-update with active-backlog/archive handling. Verified skill diagnostics and backlog structure (1 row, 0 issues). Archive caveat: docs/archive/backlog-archive.md is 0 bytes despite the active backlog stating B-001 through B-628 were archived; left it untouched and recorded the integrity gap. |
| B-631 | P1 | Fix macOS Cocoa rendering/layout of gui_file_manager: screenshot docs/screenshots/macos/apps/gui_file_manager.png is visibly broken; triage defects, fix in the Cocoa backend or example, then re-capture | User request 2026-10-02 | done | Antigravity (Lane L2 file-manager-cocoa) 2026-10-02 16:05 UTC | Run examples/gui_file_manager.rs live on macOS, triage crashes/rendering defects, fix Cocoa backend and layout, re-capture screenshot and verify gallery. | DONE 2026-10-02 16:38 UTC. Fixed root causes for broken/missing window: (1) Fixed NRGTableBridge ivar mismatch ("ngrsWidgetId" -> "nrgWidgetId") across table datasource/delegate callbacks and Canvas/Image set_ivar which crashed on startup; (2) Implemented natural_size for AppKit views with (0,0) for window-owned NSToolbar placeholder views and [view fittingSize] for leaves; (3) Added top-down AppKit child frame propagation in apply_frame; (4) Added setOutlineTableColumn for NSOutlineView (TreeView) and fixed NSSplitView divider position tracking for child panes in apply_frame; (5) Fixed toolbarDefaultItemIdentifiers selector on NGRSToolbarDelegate and autorelease return type in make_toolbar_item; (6) Safely guarded taffy remove_child in detach_child_edge; (7) Adjusted file_manager left_col/right_area to 0.28/0.72 flex_grow and wired WindowResized recompute. Re-captured clean window-scoped screenshot (window 3287, 960x666pt Retina). Verified: cargo check --examples, 326 unit tests passed, 37 functional flow tests passed, gallery verification passed with 0 failures, check_backlog passed. |
| B-630 | P1 | Fix macOS Cocoa rendering/layout of gui_calculator: screenshot docs/screenshots/macos/apps/gui_calculator.png is visibly broken; triage defects, fix in the Cocoa backend or example, then re-capture | User request 2026-10-02 | done | Antigravity (Lane L1 calculator-cocoa) 2026-10-02 16:25 UTC | Remove debug logs; adjust calculator layout/window height for clean button rhythm; verify capture with scripts/capture_macos_screenshots.sh; update manifest and mark done. | DONE 2026-10-02 16:35 UTC. Fixed Cocoa backend CALayer CGColor return type mismatch panic in apply_view_background / clear_view_background; fixed infinite loop in pump_native_events by dequeuing events; added [app finishLaunching]; enhanced scripts/capture_macos_screenshots.sh with Swift CoreGraphics window discovery (.optionAll) and prioritized CG window ID discovery before AX fallback to guarantee window-scoped captures immune to background window/cursor bleed; re-captured docs/screenshots/macos/apps/gui_calculator.png cleanly (636x708 Retina, window 3259, 52KB vs former 1.3MB full desktop grab). Updated manifest and gallery. Verified: cargo check --examples, 326 unit tests passed, 39 functional tests passed, and check_backlog passed. |
| B-632 | P1 | Modernize macOS Cocoa backend to objc2 0.6+, objc2-foundation 0.3.2, and objc2-app-kit 0.3.2, removing deprecated cocoa and objc dependencies | macos-dev skill priority / user request 2026-10-02 | done | Antigravity 2026-10-02 15:50 UTC | Modernize src/backend/macos_cocoa.rs to objc2/objc2-foundation/objc2-app-kit; update msg_send! calls; eliminate deprecated cocoa/objc deps from Cargo.toml; pass cargo test --features cocoa-backend and clippy | DONE 2026-10-02 15:58 UTC. Successfully migrated src/backend/macos_cocoa.rs to modern objc2 (0.6.4), objc2-foundation (0.3.2), and objc2-app-kit (0.3.2). Completely removed deprecated cocoa 0.26 and objc 0.2 dependencies from Cargo.toml. Cleaned up unexpected_cfgs lint. Verified: 326 unit tests passed, cocoa_contracts passed, 37 functional flow tests passed, 11 doc tests passed (375+ total tests). cargo check --examples and cargo clippy --all-targets --features cocoa-backend -- -D warnings pass with 0 warnings. |
| B-633 | P1 | Fix macOS Cocoa rendering/layout of gui_photo_gallery: screenshot docs/screenshots/macos/apps/gui_photo_gallery.png is an unisolated 1.3MB full desktop grab; triage defects, verify AppKit rendering, re-capture window-scoped PNG | User request 2026-10-02 | open |  | Run examples/gui_photo_gallery.rs live on macOS, triage layout/rendering, re-capture with scripts/capture_macos_screenshots.sh --example gui_photo_gallery, verify window-scoped PNG. | Currently a 1.3MB full desktop grab. Replace with validated window capture. |
| B-634 | P1 | Fix macOS Cocoa rendering/layout of gui_preferences: screenshot docs/screenshots/macos/apps/gui_preferences.png is an unisolated 1.1MB full desktop grab; triage defects, verify AppKit rendering, re-capture window-scoped PNG | User request 2026-10-02 | claimed | Antigravity (cli-dispatch L2 preferences) 2026-10-02 17:05 UTC | Inspect current screenshot, run gui_preferences live, triage layout/rendering, coordinate and re-capture window-scoped PNG with capture_macos_screenshots.sh, verify. | Currently a 1.1MB full desktop grab. Replace with validated window capture. |
| B-635 | P1 | Fix macOS Cocoa rendering/layout of gui_todo_board: screenshot docs/screenshots/macos/apps/gui_todo_board.png is an unisolated 1.35MB full desktop grab; triage defects, verify AppKit rendering, re-capture window-scoped PNG | User request 2026-10-02 | claimed | Antigravity (cli-dispatch L3 todo-board) 2026-10-02 17:05 UTC | Inspect current screenshot, run gui_todo_board live, triage layout/rendering, coordinate and re-capture window-scoped PNG with capture_macos_screenshots.sh, verify. | Currently a 1.35MB full desktop grab. Replace with validated window capture. |
| B-636 | P1 | Fix macOS Cocoa rendering/layout of gui_wizard: screenshot docs/screenshots/macos/apps/gui_wizard.png is an unisolated 1.27MB full desktop grab; triage defects, verify AppKit rendering, re-capture window-scoped PNG | User request 2026-10-02 | claimed | Antigravity (cli-dispatch L4 wizard) 2026-10-02 17:05 UTC | Inspect gui_wizard on Cocoa, triage AppKit layout/rendering, capture clean window-scoped PNG via scripts/capture_macos_screenshots.sh --example gui_wizard, update manifest/gallery. | Currently a 1.27MB full desktop grab. Replace with validated window capture. |
| B-637 | P1 | Fix macOS gui_photo_gallery capture: docs/screenshots/macos/apps/gui_photo_gallery.png looks broken because capture_macos_screenshots.sh does not get a pinned sample folder on macOS | User request 2026-10-02 | open |  | Make prepare_gallery_fixture call scripts/make_gallery_samples.py (already written) instead of ImageMagick convert. Replace the XDG_DATA_HOME/XDG_CONFIG_HOME env with HOME=target/capture-appdata/macos-home. Add about 3 s extra capture delay for thumbnails. Run bash -n, then capture with --example gui_photo_gallery and check the gallery. | Diagnosis from source only; the screenshot has not been inspected visually. The script now sets NGRS_GALLERY_FOLDER, but its fixture step calls ImageMagick convert, which stock macOS lacks. Under set -e that likely aborts the capture run. XDG_* is ignored by the macOS app-data path, so saved ratings and folders still leak into the capture. |
