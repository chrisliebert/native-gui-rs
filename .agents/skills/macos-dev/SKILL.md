---
name: macos-dev
description: 'Plan and execute native macOS/Cocoa work in native-gui-rs. Use when a Mac becomes available, choosing the next macOS issue, modernizing the Objective-C bindings to objc2, implementing AppKit backend work, or running live Cocoa verification and screenshots.'
argument-hint: '[optional focus: ObjC2 migration, backlog triage, runtime smoke, or screenshots]'
---

# macOS Development

Use this workflow for a real macOS session. It selects work from the live backlog, prioritizes modernizing the deprecated Objective-C stack, and distinguishes cross-target compilation from actual AppKit runtime evidence.

## Sources Of Truth

- `docs/backlog.md` is the only source for active, open, and claimed work. Read it before selecting a task and re-read immediately before claiming.
- `docs/archive/backlog-archive.md` is completed-item and dispatch history only. Never claim, dispatch, reopen, or count an archived row as active. Search it to understand prior decisions and avoid duplicate work.
- If the active backlog says completed rows were archived but the archive file is missing or empty, report the inconsistency. Do not infer old row status from references, recreate historical rows, or claim an archived ID.
- `docs/platforms/macos.md` is the Cocoa runbook and platform mapping. Reconcile its dated snapshots with the live backlog and source before acting.
- Use [cocoa-backend](../cocoa-backend/SKILL.md) for backend implementation details and [macos-verify](../macos-verify/SKILL.md) for off-Mac checks and CI boundaries. Use [add-widget](../add-widget/SKILL.md) for shared widget/API work.

## Work Priority

1. Resolve an active P0 that blocks the Mac build or required verification.
2. Make the Objective-C 2 migration the first strategic Cocoa work item. Inspect `Cargo.toml` and `src/backend/macos_cocoa.rs`; do not treat the old deprecation-lint workaround or an archived decision as a completed migration. If no active ObjC2 migration row exists, file a focused P1 row, re-read the backlog, and claim it before implementation.
3. After the migration is completed or explicitly blocked with evidence, select the highest-priority eligible open macOS row. Respect dependencies and platform gates; do not choose a parent tracker or work outside its acceptance criteria.
4. Do not mix the ObjC2 migration with an unrelated runtime smoke, widget port, or screenshot repair. Keep each backlog item independently verifiable.

At the 2026-10-02 repository inspection, `Cargo.toml` still used optional `cocoa = 0.26.1` and `objc = 0.2`. Re-check the live files at session start; this is a dated observation, not an assumed current state.

## ObjC2 Currency And Migration Gate

Before selecting versions or changing dependencies, verify the current stable releases and APIs from official/upstream sources: crates.io and docs.rs for `objc2`, `objc2-app-kit`, and `objc2-foundation`; the objc2 project migration documentation; Apple AppKit documentation; and the current Rust/Xcode release notes. Do not copy version numbers from older repository notes or simply choose an incompatible newest release.

Record the selected versions and verify:

- The objc2 crate family is mutually compatible, actively maintained, and supports the repository's Rust MSRV and macOS deployment target.
- Required AppKit/Foundation APIs and features exist in the selected versions; target-specific optional dependencies remain behind `cocoa-backend`.
- `Retained<T>`, `MainThreadMarker`, `define_class!`, selector declarations, and callback/delegate ownership fit the backend's lifetime and main-thread model.
- Objective-C unsafe blocks are minimized and locally justified; retain/release ownership, weak AppKit targets, event queue callbacks, and teardown paths are covered.
- The crate graph no longer depends on deprecated `cocoa`/`objc` for the Cocoa backend, unless a specific documented blocker keeps one temporarily. Do not count warning suppression as migration.

Run the migration as a focused, staged change. Establish a baseline first, migrate the smallest compileable layer, then proceed through backend callbacks and widget mappings. Do not begin new Cocoa parity features until the migration has either passed its gates or has an evidence-backed blocker recorded in the active backlog.

## Session Procedure

1. **Check repository state and live task state.** Run `git status --short` and `python scripts/check_backlog.py`. Read the active backlog, confirm the archive state, check dependencies, then claim exactly one eligible row with a UTC timestamp and short verification plan. Never claim from the archive.
2. **Record the host.** Capture `sw_vers`, `xcodebuild -version`, `xcode-select -p`, `rustc -Vv`, `cargo -V`, `rustup show`, and the display scale. Keep the output with the backlog result or session evidence.
3. **Establish a clean baseline.** Run `cargo test`, `cargo check --examples`, `cargo test --features cocoa-backend`, and `cargo build --features cocoa-backend --examples`. Record existing failures before changing code.
4. **Run focused checks during implementation.** Use the narrowest target/example/test command first. Keep all AppKit calls on the main thread, preserve structured unsupported errors, and update `docs/platforms/macos.md` when behavior or support mappings change.
5. **Verify native behavior on the Mac.** Exercise the task's actual acceptance criteria: launch the relevant example, inspect native controls and layout, test events/menus/dialogs/resize/close as applicable, and record OS plus results. A cross-target `cargo check` is not runtime evidence.
6. **Capture only when acceptance requires it.** Use `scripts/capture_macos_screenshots.sh`; it captures window-scoped assets. Do not crop fresh captures. Run `python scripts/update_screenshot_gallery.py --verify` after capture changes.
7. **Close the active row only after evidence.** Record exact pass/fail commands and any Mac-only observations in `docs/backlog.md`, then follow the repository's current archive procedure. Preserve IDs. If archiving would leave the active backlog's archive claim unverifiable, stop and report rather than silently moving or deleting rows.

## Verification Matrix

On the Mac, use the relevant subset of:

```bash
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend
cargo check --target aarch64-apple-darwin --tests --features cocoa-backend
cargo clippy --target aarch64-apple-darwin --all-targets --features cocoa-backend -- -D warnings
cargo test --features cocoa-backend
cargo build --features cocoa-backend --examples
python scripts/update_screenshot_gallery.py --verify
```

For changes to shared code, also run `cargo test` and `cargo check --examples`; use the test-matrix skill for affected native lanes. Record cross-target compilation separately from linking, runtime, accessibility, and screenshots. Mark any behavior that was not actually exercised as unverified.

## Completion Report

Report the claimed active ID, the priority decision (including ObjC2 status), files changed, exact verification results, Mac-only evidence, remaining limitations, and whether any backlog/archive integrity issue remains. Do not describe a completed archived row as open or claimable.