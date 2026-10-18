# Appendix E — Further Reading and Source Map

## Inside the repository

The docs map is `docs/README.md`; it states the source-of-truth rules and every
maintained entry point. The parts of it this book draws on most:

**Start here**
- `docs/README.md` — includes the copy-ready command for launching the Example
  Browser before you build an app.
- `docs/guides/tutorial.md` — the guided version of Part I's first app.
- `docs/guides/cookbook.md` — task recipes with code (bootstrap, routing, dialogs,
  persistence, background work, menus, theming, accessibility).
- `docs/examples-index.md` — text index of runnable examples and their
  headless twins (screenshots live in the gallery).
- `docs/reference/widget-reference.md` — the canonical per-widget reference (Appendix A's
  source).
- `docs/quality/test-plan.md`, `docs/quality/testing-matrix.md` — test levels, lanes, and live
  status (Chapter 24).

**Design and architecture**
- `docs/guides/backend-development.md` — the maintainer's guide to the lanes (Chapters
  19–21's source).
- `docs/design/wasm-dom-backend.md` — the WebAssembly/HTML5 DOM design (Chapter 41).
- `docs/design/tui-and-wasm-screenshot-contract.md` — the five-lane capture contract,
  settle hooks, and TUI degradation rules (Chapters 25 and 41).
- `docs/roadmaps/widget-expansion-roadmap.md` — doc-first designs for new widgets and
  capabilities (Chapter 23).
- `docs/design/canvas-api-rfc.md` — the drawing model (Chapter 14).
- `docs/design/wysiwyg-editor-design.md` + `docs/design/wysiwyg-coverage.md` — the builder
  (Chapter 32).
- `docs/roadmaps/advanced-controls-five-year-plan.md`, `docs/quality/advanced-controls-test-plan.md`,
  `docs/spikes/advanced-control-architecture-rfc.md` — the advanced program
  (Chapter 28).
- `docs/roadmaps/five-year-concurrent-execution-plan.md`,
  `docs/roadmaps/wysiwyg-builder-five-year-plan.md` — the horizon documents (Chapter 35).
- `docs/quality/testing-matrix.md` — live matrix cells and test levels.

**Product and evidence**
- `prd.md` + feature PRDs (`docs/prds/prd-file-manager.md`, `docs/prds/prd-paint-app.md`,
  `docs/prds/prd-photo-gallery.md`) — scope and acceptance criteria (Part V).
- `docs/benchmarks/benchmark-results.md`, `docs/benchmarks/comparison.md` — performance
  evidence with regeneration commands (Chapter 26).
- `docs/screenshot-gallery.md` — the single visual gallery
  (Chapter 25).
- `docs/backlog.md` — the authoritative work ledger; every `B-nnn` citation in this
  book resolves there.

**Reviews (why decisions were made)**
- `docs/defense/prd-critical-analysis.md`, `docs/defense/notepad-calculator-defense-analysis.md`,
  `docs/defense/phd-defense-review-board-remediation.md` — findings and remediations that
  Chapters 6 and 27 cite.
- `docs/audits/wxwidgets-sample-audit.md`, `docs/audits/qt-sample-audit.md`, `docs/audits/gtk-sample-audit.md`
  — toolkit coverage maps (Chapter 33).

## The book's own sources

- `book/meta/SOURCES.md` — chapter → repository-file mapping (the maintenance
  index).
- `book/meta/OUTLINE.md` — page targets and current progress.
- `book/meta/STYLE.md` — the style guide.
- `book/meta/polish-log.md` — every revision pass, newest maintenance entries first.

## External references

The platforms and crates this library builds on — read their docs for lane-level
mechanics:

- **CSS Flexbox and Grid Specifications** — W3C CSS Flexible Box Layout and CSS
  Grid Layout; the style vocabulary and semantics the owned layout engine implements.
- **GTK4 / gtk-rs** — `gtk4 0.11`; the GNOME developer documentation for control
  behavior and CSS.
- **windows-rs** — `windows 0.62`; the Win32 API bindings used by the Windows lane.
- **cocoa / objc (+ planned objc2)** — the Objective-C bridge crates for the macOS
  lane.
- **wasm-bindgen / web-sys** — the browser bindings behind `native-gui-web`
  (Chapter 41).
- **ash** — Vulkan bindings for the demo renderer (`vulkan-demo`).
- **serde / serde_json** — persistence and document formats (Chapters 16, 32).

## Regenerating the book's evidence

Every claim that can be regenerated has a command; the book points at it locally,
and here are the most-used ones in one place:

```bash
cargo test                                          # Mock gates
cargo check --examples                              # default-features type-check
cargo nextest run --profile ci                      # CI-shaped headless run
python scripts/check_example_coverage.py            # example/twin conformance
python scripts/check_backlog.py                     # backlog hygiene
bash scripts/run_mock_widget_examples.sh            # headless walkthroughs
bash scripts/run_widget_examples_headless.sh        # GTK smoke (Xvfb)
bash scripts/capture_gui_widget_screenshots.sh && \
bash scripts/verify_screenshot_manifest.sh          # captures + manifest check
cargo bench --features bench                            # Criterion suites
powershell -File scripts/benchmarks/run_comparison.ps1   # framework comparison
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend  # Cocoa L0
cargo test -p native-gui-web                        # Web host contracts
cargo check --target wasm32-unknown-unknown -p native-gui-web --tests --example web_demo  # Web L0
```

If a number in this book disagrees with a freshly regenerated one, the command wins;
update the book via the `book-update` skill and log the revision.

*Sources:* `docs/README.md` and the files listed; external crate versions from
`Cargo.toml`.

**See also:** Appendix F (how this book is maintained).
