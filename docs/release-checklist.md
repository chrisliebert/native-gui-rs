# Release Checklist

Use this checklist before tagging a release.

## 1) Versioning and notes
- [ ] Confirm target version in `Cargo.toml`.
- [ ] Update `CHANGELOG.md` (`[Unreleased]` -> release version/date).
- [ ] Verify README/docs reflect current APIs and examples.
- [ ] **Claim-evidence review (IRB-001):** every public claim touched by this release names its evidence level (Mock test, compile-only, native smoke, screenshot, AT runtime, or GA parity). Cross-check support wording against the statuses in `docs/testing-matrix.md` and the evidence recorded in `docs/backlog.md`: macOS claims never exceed compile-verified plus the captures that actually exist, Android/iOS stay *planned* until their programs land, and gallery copy marks pending cells instead of implying full coverage.
- [ ] If adding new widget families, update `docs/widget-expansion-roadmap.md` before code/examples/tests.
- [ ] Update `ADOPTERS.md` if new production adopters are known (PRD metric 7.2).

## 2) Local validation
- [ ] `cargo nextest run --profile ci`
- [ ] `cargo check --examples`
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets`
- [ ] `cargo package` (release-clean tarball: metadata warnings, the `include` allowlist, and the verification build of the packaged crate)
- [ ] `bash scripts/capture_gui_widget_screenshots.sh` (docs screenshot refresh + manifest)

### Linux native validation
- [ ] `cargo nextest run --profile ci --no-default-features --features gtk-backend`
- [ ] `cargo check --examples --features gtk-backend`
- [ ] `bash scripts/run_widget_examples.sh`

### Windows native validation
- [ ] `cargo nextest run --profile ci --no-default-features --features windows-backend`
- [ ] `cargo check --examples --features windows-backend`
- [ ] `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1`

## 3) Feature spot-checks
- [ ] Background color + position APIs (`set_background_color`, `set_position`) verified in native examples.
- [ ] Spin controls verified in native example (`gui_spin_control`, checkbox + combo speed selection).
- [ ] Data widgets (`DataList`, `DataGrid`) verified in native examples and Mock tests.
- [ ] Clipboard copy/paste for data widgets verified (`copy_to_clipboard`, `paste_from_clipboard`).
- [ ] File chooser dialog verified (`FileChooserDialog` + `UiEvent::SelectionChanged`).
- [ ] Alert dialog severity verified (`AlertDialog`, `set_alert_level`, info/warning/error system icons).
- [ ] Menu shortcuts verified (`add_menu_item_with_shortcut`) on target platform.

## 4) Finalization
- [ ] Ensure `git status` is clean except intended release commits.
- [ ] Tag release (`vX.Y.Z`) and push tag.
- [ ] Publish crate if applicable (`cargo publish`).
- [ ] Re-add the crates.io badge to `README.md` once the first publish lands (dropped 2026-09-20 while the crate name was unregistered; B-518/B-519).
- [ ] Announce release notes using `CHANGELOG.md`.
