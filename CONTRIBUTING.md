# Contributing to native-gui-rs

Thank you for helping improve native-gui-rs.

## What to work on first

- Backend parity: implement or harden behavior that already exists on another backend.
- Widget parity: implement one shared widget across Mock, GTK, and Win32.
- Documentation: improve examples, tutorial clarity, and widget reference coverage.
- Tests: add Mock backend functional tests for new behavior.

## Development workflow

1. Open or reference an issue describing scope and expected behavior.
2. If introducing a widget or cross-platform API, update docs/widget-expansion-roadmap.md first.
3. Implement behavior in at least Mock plus one native backend, then complete parity.
4. Add or update examples under examples/.
5. Add tests under tests/ and run cargo test.
6. Update README.md and docs/ when user-facing behavior changes.

## Local validation

- Run all tests:

  cargo test

- Run examples:

  cargo run --example mock_demo
  cargo run --features windows-backend --example gui_widget_button
  cargo run --features gtk-backend --example gui_widget_button

## Code style

- Keep public API additions small and backend-agnostic.
- Prefer additive changes over breaking changes.
- Keep examples focused on one capability per file.
- Keep docs and behavior in sync.

## Pull request checklist

- [ ] Scope is documented and linked to an issue.
- [ ] Tests added or updated.
- [ ] Native and Mock examples updated when relevant.
- [ ] Documentation updated.
- [ ] cargo test passes locally.

## Community and sponsorship

If your company depends on native-gui-rs, consider sponsoring maintenance and roadmap work. See docs/marketing-launch-kit.md for sponsor messaging and positioning collateral.
