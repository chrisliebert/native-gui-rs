# File Manager Sprint Plan — Sprint 1 (Phase 1: Browsing Core)

> Archived implementation plan. For current scope and status, use the file-manager PRD and active backlog.

Sprint plan for the file manager epic (`docs/prds/prd-file-manager.md`, backlog epic `B-022`). Sprint 1 delivers the P0 scope; Sprint 2 covers P1 (Phase 2) and Sprint 3 covers P2 (Phase 3).

## 1. Sprint goal

Ship a daily-usable v0.1 file manager on GTK4 (Linux) and Win32 (Windows) plus a fully testable headless core: browse, navigate, open, new folder, rename, trash delete, copy/move, filter, places, breadcrumbs, status bar, and menu shortcuts — with `mock_file_manager` proving the whole workflow headlessly in CI.

## 2. Inputs

- PRD: `docs/prds/prd-file-manager.md` (approved 2026-09-07), stories `GH-020`–`GH-034`.
- Backlog: `docs/backlog.md` — epic `B-022`, workstreams `B-023`–`B-028` (claiming rules at the bottom of that file).
- Conventions: `AGENTS.md` (Mock-first parity, `gui_*`/`mock_*` example pairs, shared app core in `examples/common/`).

## 3. Scope

In scope (P0): GH-020 (browse/navigate), GH-021 (open), GH-022 (create/rename/trash), GH-023 (copy/move), GH-024 filter, GH-025 (places/breadcrumb/status), GH-033 (headless testability), GH-034 (cross-platform check).

Out of scope until Sprint 2: tabs (GH-026), folder tree (GH-027), multi-select metadata (GH-028), properties (GH-029), context menus (GH-030), drag-and-drop (GH-031), recursive search and copy progress polish. Designs for those library gaps are produced doc-first in Sprint 1 by FS-006 so Phase 2 can start immediately.

## 4. Concurrent workstreams

| Workstream | Backlog | Scope | Stories | Depends on | Status |
|------------|---------|-------|---------|------------|--------|
| FS-001 core model | B-023 | `Fs` trait, `RealFs`, `MockFs`, `FileManagerModel`, unit tests, dev-deps, example skeletons | GH-021, GH-023, GH-033 | — | done (backlog-dev) |
| FS-003 GUI shell | B-024 | `gui_file_manager.rs`: window, menu bar, split-pane layout, breadcrumbs, path/filter inputs, status label, event loop wiring | GH-020, GH-025, GH-032 | FS-001 | open |
| FS-004 ops UI | B-025 | `examples/common/file_manager_ops.rs`: open, prompts, trash confirm + permanent fallback, copy/cut/paste with progress, collision dialog, hidden toggle, sorting | GH-021–GH-024 | FS-001 (UI merge after FS-003) | open |
| FS-005 headless walkthrough + tests | B-026 | Full `mock_file_manager.rs` walkthrough, ≥10 core scenarios | GH-033 | FS-001 | open |
| FS-006 doc-first library gaps | B-027 | Roadmap designs for tree data, multi-select, context menus, drag-and-drop | GH-027, GH-028, GH-030, GH-031 | — | open |
| FS-007 docs & CI | B-028 | README table, screenshot gallery, script lists, reference sync | GH-034 | FS-003 (gallery) | open |

Four agents can work fully in parallel right now: FS-003, FS-004, FS-005, FS-006 (plus FS-007 after FS-003). FS-004 and FS-003 both touch the GUI, so they split by file: FS-003 owns `gui_file_manager.rs`, FS-004 owns `examples/common/file_manager_ops.rs` and integrates after B-024 lands.

## 5. Dependency graph

```mermaid
graph TD
    FS001[FS-001 core model + Fs trait] --> FS003[FS-003 GUI shell]
    FS001 --> FS004[FS-004 file ops UI]
    FS001 --> FS005[FS-005 mock walkthrough + tests]
    FS006[FS-006 doc-first library gaps] -. designs gate Sprint 2 .-> FS004
    FS003 --> FS007[FS-007 docs & CI]
```

## 6. Frozen core API contract (FS-001)

- `Fs` trait: `list`, `exists`, `is_dir`, `create_dir`, `rename`, `trash`, `copy(from, to, &mut dyn FnMut(u64, u64))`, `remove_permanently`, `open_with_default`, `home_dir`.
- `FileManagerModel::new(fs: Box<dyn Fs>)`, `current_dir()`, `entries()`, `selection()`, `visible_entries() -> Vec<(usize, &Entry)>`, `set_filter`, `set_show_hidden`, `navigate_to`, `up`, `back`, `forward`, `select(Vec<usize>)`, `selected_entries`, `selection_size`, `open_selected -> OpenOutcome`, `new_folder`, `rename_selected`, `delete_selected -> DeleteOutcome`, `delete_selected_permanently`, `copy_selected`, `cut_selected`, `paste(overwrite, &mut dyn FnMut(u64,u64))`, `status_text`, `last_action`, `human_size`.
- FS-003 additions (confirm-flow variants): `show_hidden`, `go_home`, `rename_path`, `delete_paths`, `delete_paths_permanently`.
- Selection stores indices into `entries()` (the sorted, unfiltered listing); `visible_entries` returns those indices so UI code can map filtered rows back.
- Errors: `FsError::{Io, NotFound, NotADir, AlreadyExists, InvalidName, TrashFailed, NothingSelected}`.

Do not change these signatures without updating the contract here and the `B-023` notes; every other workstream codes against them.

## 7. File ownership & conflict rules

- FS-003 owns `examples/gui_file_manager.rs`. FS-004 must not edit it until B-024 is done.
- FS-004 owns `examples/common/file_manager_ops.rs` (new).
- FS-005 owns `examples/mock_file_manager.rs`.
- FS-006 owns `docs/roadmaps/widget-expansion-roadmap.md` (+ `docs/reference/widget-reference.md` if API sketches land).
- FS-007 owns README, `docs/screenshot-gallery.md`, and script example lists.
- Claim exactly one row at a time via `docs/backlog.md`; re-read before claiming; never edit another agent's claimed row.

## 8. Definition of done

- `cargo check --examples` passes with default features (0 new warnings).
- `cargo check --examples --features gtk-backend` passes on Linux.
- `cargo test` passes; core unit tests cover ≥10 file-manager scenarios.
- `mock_file_manager` runs headlessly and prints a PASS summary.
- `gui_file_manager` smoke-runs under GTK (Xvfb) when available.
- Backlog rows marked done with verification notes.

## 9. Verification commands

- `cargo check --examples`
- `cargo check --examples --features gtk-backend`
- `cargo test`
- `cargo run --example mock_file_manager`
- `cargo run --features gtk-backend --example gui_file_manager` (needs GTK4 dev libs + display)
- `bash scripts/run_widget_examples_headless.sh` (after FS-007 adds the example to the list)

## 10. Risks & mitigations

- Coordinator session has no terminal; CI and the claiming agents run the verification commands above.
- FS-003/FS-004 overlap: mitigated by file ownership and the frozen API contract.
- Windows-only review for Win32 parity: any agent finishing a workstream must note Win32 caveats in the backlog result, matching the project's parity gate.
- Dependency versions (`open` 5, `trash` 5, `dirs` 6) are unverified locally; if resolution fails, bump versions and note it on B-023.

## 11. Sprint 2/3 preview

Sprint 2 (Phase 2): tabs, folder tree via `set_tree_items`, multi-select, recursive search, properties, hidden-file toggle polish — library additions gated by FS-006 designs at Mock + GTK + Win32 parity. Sprint 3 (Phase 3): context menus, drag-and-drop, dual pane, bookmarks, native icons, gallery and launch material refresh.
