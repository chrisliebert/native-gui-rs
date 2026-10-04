# Chapter 32 — Case Study: The WYSIWYG Builder

The WYSIWYG builder is the project's most ambitious **application** (now housed in `apps/nrg-builder` with a reusable library target `nrg_builder`). It is no longer solely an example. The visual designer for the widget vocabulary is built with the library it designs for. It is also the case study that most repays study, because every hard problem in application architecture — typed commands, undo/redo, gesture state machines, document formats, incremental adoption — appears in it at least once, solved and tested.

**Current structure (post-refactor):**
- `apps/nrg-builder`: full binary + `nrg_builder` lib (core `wysiwyg` module with Document, Journal, Commands, Preview, JSON exporter, coverage).
- `apps/nrg-examples/examples/gui_wysiwyg_editor.rs` and `mock_wysiwyg_editor.rs`: thin demos that use the library.
- Shared logic lives in the library (no more heavy duplication in `common/wysiwyg_editor` for new code).

See `apps/nrg-builder/src/lib.rs` and the design doc for details. The full editor shell, palette, live preview, and command journal are in the nrg-builder binary. Run with `cargo run -p nrg-builder`.

(The original common/wysiwyg_editor/ remains as a bridge during this transition.)
