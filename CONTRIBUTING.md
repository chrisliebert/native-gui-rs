# Contributing to native-gui-rs

Thank you for helping improve native-gui-rs.

## What to work on first

- Backend parity: implement or harden behavior that already exists on another backend.
- Widget parity: implement one shared widget across Mock, GTK, and Win32.
- Documentation: improve examples, tutorial clarity, and widget reference coverage.
- Tests: add Mock backend functional tests for new behavior.

## Good First Issues

If you're new to the project, look for issues tagged with the `good first issue` label on GitHub.
These are typically:
- Simple bug fixes or API cleanups
- Adding new properties to existing widgets (e.g., adding `set_text_color` to `Label`)
- Porting an existing widget from one backend to another
- Writing a new example in the `examples/` directory

Leave a comment on the issue saying you'd like to work on it, and the maintainers will help guide you!

## Development workflow

1. Open or reference an issue describing scope and expected behavior.
2. If introducing a widget or cross-platform API, update docs/widget-expansion-roadmap.md first.
3. Implement behavior in at least Mock plus one native backend, then complete parity.
4. Add or update examples under examples/.
5. Add tests under tests/ and run cargo test.
6. Update README.md and docs/ when user-facing behavior changes.
7. For user-visible changes, update the book (`book/`) via the `book-update` skill:
   the chapters that own the touched files (`book/meta/SOURCES.md`), the page counts
   in `book/meta/OUTLINE.md`, and a `book/meta/polish-log.md` entry.

## Backend work

Touching the Win32, GTK4, or Cocoa backends? Start with
`docs/backend-development.md` for the internal architecture, unsafe FFI
boundary rules, per-platform quirks, and the verification lanes — including the
cross-compile checks you can run without a Mac.

## Local validation

- Run all tests:

  cargo nextest run --profile ci   # or: cargo test

- Compile and lint everything:

  cargo check --examples
  cargo fmt --all -- --check
  cargo clippy --all-targets

- Run native examples:

  cargo run --features windows-backend --example gui_widget_button
  cargo run --features gtk-backend --example gui_widget_button
  bash scripts/run_widget_examples_headless.sh   # Linux, headless

- Validate repository hygiene (fast, no Rust build needed):

  python scripts/check_backlog.py            # backlog table: structure, ids, claims, references
  python scripts/check_backlog_test.py       # checker self-tests
  python scripts/check_example_coverage.py   # example twins and runner wiring
  python scripts/check_book.py               # book structure, skeletons, links, outline
  python scripts/check_book.py --self-test   # book checker fixtures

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
- [ ] Book updated for user-visible changes (book-update skill; `python scripts/check_book.py` passes).
- [ ] cargo nextest run --profile ci passes locally.
- [ ] python scripts/check_backlog.py, python scripts/check_backlog_test.py, and python scripts/check_example_coverage.py pass.

## Community and sponsorship

If your company depends on native-gui-rs, consider sponsoring maintenance and roadmap work. See docs/business/marketing-launch-kit.md for sponsor messaging and positioning collateral.
