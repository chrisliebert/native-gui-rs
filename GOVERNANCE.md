# Project Governance

Native GUI (`native-gui`) uses a maintainer-led open-source governance model designed to protect API stability, cross-platform native fidelity, and headless oracle soundness.

## Roles

- **Project Lead / Maintainer:** Chris Liebert (`@chrisliebert`) holds repository administration, crates.io publishing authority, and final sign-off on breaking API changes, release tags, and roadmap priorities.
- **Contributors:** Anyone submitting bug fixes, documentation improvements, tests, or backend parity work via pull requests.

## How Decisions Are Made

1. **Bug fixes & parity improvements:** Handled via standard pull requests reviewed against tests and platform parity expectations.
2. **Closed-world model changes (`WidgetKind`, `WidgetProperty`, `UiEvent`):** Because the shared `WidgetKind` model guarantees exhaustive `MockBackend` testability and cross-backend parity across Windows, Linux, macOS, Web, and TUI, new widget variants or shared capabilities follow the design-first process described in [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`docs/guides/backend-development.md`](docs/guides/backend-development.md), with public API contracts documented in [`docs/reference/widget-reference.md`](docs/reference/widget-reference.md).
3. **SemVer & Crate Releases:** Workspace crates follow Semantic Versioning (`1.0.x`). Public API breaking changes require a major version increment; `unsafe` additions require `// SAFETY:` documentation audited in CI.

## Verification Standards

Changes merged to `main` are expected to satisfy:

- `cargo test` (core + Mock + host crates) and `cargo test --doc`
- `cargo clippy --all-targets -- -D warnings`
- `python3 scripts/check_all.py` (backlog, claim-evidence, safety comments, mojibake, content shrink, skill parity, agent guidance, and example coverage), plus `python3 scripts/check_doc_drift.py` and `python3 scripts/check_package_allowlist.py`
- Platform compilation/runtime verification for affected native backends per [`docs/quality/testing-matrix.md`](docs/quality/testing-matrix.md).
