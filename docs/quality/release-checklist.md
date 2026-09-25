# Release Checklist

Use this checklist before tagging a release.

## 1) Versioning and notes
- [ ] Confirm target version in `Cargo.toml`.
- [ ] Update `CHANGELOG.md` (`[Unreleased]` -> release version/date).
- [ ] Verify README/docs reflect current APIs and examples.
- [ ] **Claim-evidence review (IRB-001):** every public claim touched by this release names its evidence level (Mock test, compile-only, native smoke, screenshot, AT runtime, or GA parity). Cross-check support wording against the statuses in `docs/quality/testing-matrix.md` and the evidence recorded in `docs/backlog.md`: macOS claims never exceed the evidence `MATRIX-007` records (compile plus the headless unit/bridge suite; live runtime evidence where it exists) plus the captures that actually exist, Android/iOS stay *planned* until their programs land, and gallery copy marks pending cells instead of implying full coverage.
- [ ] If adding new widget families, update `docs/roadmaps/widget-expansion-roadmap.md` before code/examples/tests.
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

### Builder evidence (PLAN-011 / B-302)
- [ ] Refresh the builder's editor captures on every lane you can run: `powershell -ExecutionPolicy Bypass -File .\scripts\capture_windows_screenshots.ps1 -Example gui_wysiwyg_editor` (Windows) and `bash scripts/capture_linux_screenshots.sh --example gui_wysiwyg_editor` (Linux/Xvfb); macOS stays Mac-gated.
- [ ] Capture the builder preview on each lane (`View > Run Preview` opens a second window) and keep the editor + preview pair with the release evidence; runner support for a scripted preview capture is B-577 (procedure: `docs/quality/testing-matrix.md`, "Builder capture evidence").
- [ ] View-check every builder capture against the polish registry (`docs/roadmaps/wysiwyg-builder-five-year-plan.md` section 6.3): panes visible/resizable/DPI-correct, token-correct contrast, no stale frame.
- [ ] `python scripts/update_screenshot_gallery.py --verify` after the builder captures.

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
