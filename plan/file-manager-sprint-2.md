# File Manager Sprint Plan — Sprint 2 (Phase 2) + Sprint 3 (Phase 3)

Follows `plan/file-manager-sprint-1.md` (Sprint 1 is complete: core model, GUI shell, ops helpers, headless walkthrough, Phase-2 designs, docs/CI).

## Sprint 2 goal (Phase 2, P1)

Daily-driver capabilities: folder tree sidebar (GH-027), multi-select bulk operations (GH-028), multi-tab browsing (GH-026), recursive search (GH-024), properties dialog (GH-029), and wiring the Sprint-1 ops helpers (new folder/rename/trash/copy-paste with progress and collisions) into the shell (GH-022/023).

## Sprint 3 goal (Phase 3, P2)

Replacement polish: context menus (GH-030), drag-and-drop (GH-031), dual-pane mode, bookmarks persistence, native file-type icons, gallery/launch material refresh.

## Workstreams

| Workstream | Backlog | Scope | Stories | Depends on |
|------------|---------|-------|---------|------------|
| FS-201 tree library | B-039 | `TreeItem` + `Ui::set_tree_items`; first cut renders selectable indented rows (Mock/GTK/Win32 parity), per the roadmap reduced-first-cut caveat | GH-027 | FS-006 designs |
| FS-202 multi-select library | B-040 | `selected_indices` + `Ui::set_selected_indices` + `UiEvent::MultiSelectionChanged` (Mock/GTK/Win32) | GH-028 | B-017 index work |
| FS-203 tree sidebar | B-041 | Folder tree sidebar in `gui_file_manager` (places + expandable folders, selection syncs the grid) | GH-027 | FS-201 |
| FS-204 tabs | B-042 | Multi-tab browsing via `Tabs` + per-tab state in the app | GH-026 | shell (B-024) |
| FS-205 search | B-043 | Recursive search in the core model + results view with progress and cancel | GH-024 | FS-001 |
| FS-206 properties | B-044 | Properties dialog (name, path, type, size, modified; folder item counts) | GH-029 | shell |
| FS-208 ops wiring | B-045 | Wire `file_manager_ops.rs` into the shell: prompts, trash confirm + permanent fallback, copy/cut/paste with progress, collision dialog | GH-022/023 | FS-004, shell |
| FS-301 context-menu library | B-046 | `Ui::attach_context_menu` + popup at pointer (Mock/GTK/Win32) | GH-030 | FS-006 designs |
| FS-302 drag-and-drop library | B-047 | `DragStarted`/`Dropped` row-payload events (Mock/GTK; Win32 in-app first cut) | GH-031 | FS-006 designs |
| FS-303 context menus + dnd in app | B-048 | Right-click actions + drag rows onto folders to move | GH-030/031 | FS-301/302 |
| FS-304 polish | B-049 | Dual-pane mode, bookmarks persistence, native file-type icons, gallery/launch refresh | P2 | shell |

## Execution order

FS-201 → FS-202 (library, independent) → FS-203 → FS-208 → FS-204 → FS-205 → FS-206 → FS-301 → FS-302 → FS-303 → FS-304.

## Status (2026-09-08)

Sprint 2 COMPLETE: FS-201 (B-039 done), FS-202 (B-040 done), FS-203 (B-041 done), FS-204 (B-042 done), FS-205 (B-043 done), FS-206 (B-044 done), FS-208 (B-045 done).

Sprint 3 remaining: FS-301 (B-046), FS-302 (B-047), FS-303 (B-048), FS-304 (B-049). These are library additions with Win32 popup/drag-event plumbing (`WM_CONTEXTMENU`/`TrackPopupMenu`, in-app drag messages) that should be compile-verified on Windows CI before they land; the GTK popover path (`PopoverMenu::from_model` + secondary-button gesture) likewise needs a compile pass. See the FS-006 designs in `docs/widget-expansion-roadmap.md` sections 3 and 4 for the full API sketches.

## File ownership

- Library files (`src/widgets.rs`, `src/ui.rs`, `src/events.rs`, `src/backend/*`) — one claim at a time via the backlog. For FS-301/FS-302, Mock-first then GTK then Win32, and mark Win32 compile-verified on CI in the result note.
- `examples/gui_file_manager.rs` — the agent implementing FS-203/204/205/206/208/303/304 (one claim at a time).
- `examples/common/file_manager_core.rs` / `file_manager_ops.rs` — additive edits only; update the frozen contract section in `plan/file-manager-sprint-1.md` for every signature change.
- `examples/mock_file_manager.rs` — owned by FS-005 (done); new scenarios go into core unit tests.

## Definition of done (per workstream)

- Mock + GTK + Win32 parity for every library addition (Win32 compile-verified on CI).
- `cargo test` / `cargo check --examples` / gtk-backend gates green.
- Backlog row done with verification notes; roadmap/reference docs updated for library changes.
