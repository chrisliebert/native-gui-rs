# Release Checklist

Use this checklist before tagging a release.

## 1) Versioning and notes
- [ ] Confirm target version in `Cargo.toml`.
- [ ] Update `CHANGELOG.md` (`[Unreleased]` -> release version/date).
- [ ] Verify README/docs reflect current APIs and examples.
- [ ] If adding new widget families, update `docs/widget-expansion-roadmap.md` before code/examples/tests.
- [ ] Update `ADOPTERS.md` if new production adopters are known (PRD metric 7.2).

## 2) Local validation
- [ ] `cargo nextest run --profile ci`
- [ ] `cargo check --examples`
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets`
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
- [ ] Announce release notes using `CHANGELOG.md`.
