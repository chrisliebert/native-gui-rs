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
2. If introducing a widget or cross-platform API, update docs/roadmaps/widget-expansion-roadmap.md first.
3. Implement behavior in at least Mock plus one native backend, then complete parity.
4. Add or update examples under examples/.
5. Add tests under tests/ and run cargo test.
6. Update README.md and docs/ when user-facing behavior changes.
7. For user-visible changes, update the book (`book/`) via the `book-update` skill:
   the chapters that own the touched files (`book/meta/SOURCES.md`), the page counts
   in `book/meta/OUTLINE.md`, and a `book/meta/polish-log.md` entry.

## The widget model is closed — extend it on purpose

`WidgetKind` (`src/widgets.rs`) is a deliberately closed enum — 30 variants today,
listed in `ALL_KINDS` — and the Mock oracle is only sound because that set is finite
and known (the book's Closed-World Soundness Theorem, Chapter 5). Adding or extending
a widget does not break that assumption; bypassing the model does.

- **Adding a widget is a model change, not a per-backend patch.** Add the variant and
  its metadata first (`WidgetSpec`, the `WidgetProperty` applicability rows, and the
  `ALL_KINDS` entry), then implement Mock and the native lanes — see
  `docs/roadmaps/widget-expansion-roadmap.md` and the `add-widget` skill. The property table
  tests and the `functional_all_widget_kinds_create_attach_show` Mock sweep walk
  `ALL_KINDS`, so a kind added there is immediately covered instead of silently stale.
  New APIs also need the `gui_widget_*`/`mock_widget_*` example pair that
  `scripts/check_example_coverage.py` enforces.
- **Custom controls compose from existing primitives.** Because the Mock backend can
  only exhaustively prove property layout, interaction routing, and cross-platform
  equivalence over known kinds, application-visible custom controls must be expressed
  in shared-model terms — `Canvas` scenes plus `Container`s and the existing widgets —
  not with FFI-injected custom HWNDs, GObjects, or NSViews. Lane-specific handles have
  no Mock analogue, so they silently leave the proven envelope.
- **The escape hatch is explicit and non-portable.** When a control genuinely cannot
  be expressed in the portable model, use the advanced-control substrate
  (`src/advanced.rs`, Chapter 28): the `host_advanced_control` hook, its capability
  records, and feature-gated extension traits such as `PropertyGridBackend`. These are
  opt-in and typed — a lane without the family returns
  `GuiError::UnsupportedCapability` rather than approximating — and the book documents
  them as explicitly non-portable. Prefer them over quietly diverging per lane.

## Backend work

Touching the Win32, GTK4, or Cocoa backends? Start with
`docs/guides/backend-development.md` for the internal architecture, unsafe FFI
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
- [ ] New kinds/properties follow the closed widget model (`ALL_KINDS`, `WidgetSpec`,
      applicability rows) with the Mock sweep green.
- [ ] Documentation updated.
- [ ] Book updated for user-visible changes (book-update skill; `python scripts/check_book.py` passes).
- [ ] cargo nextest run --profile ci passes locally.
- [ ] python scripts/check_backlog.py, python scripts/check_backlog_test.py, and python scripts/check_example_coverage.py pass.

## Community and sponsorship

If your company depends on native-gui-rs, consider sponsoring maintenance and roadmap work. See docs/business/marketing-launch-kit.md for sponsor messaging and positioning collateral.
