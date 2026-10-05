# Chapter 32 — Case Study: The WYSIWYG Builder

The WYSIWYG builder is the project's most ambitious **application** (now housed in `apps/nrg-builder` with a reusable library target `nrg_builder`). It is no longer solely an example. The visual designer for the widget vocabulary is built with the library it designs for. It is also the case study that most repays study, because every hard problem in application architecture — typed commands, undo/redo, gesture state machines, document formats, incremental adoption — appears in it at least once, solved and tested.

**Current structure (post-refactor):**
- `apps/nrg-builder`: full binary + `nrg_builder` lib (core `wysiwyg` module with Document, Journal, Commands, Preview, JSON exporter, coverage).
- `apps/nrg-examples/examples/gui_wysiwyg_editor.rs` and `mock_wysiwyg_editor.rs`: thin demos that use the library.
- Shared logic lives in the library (no more heavy duplication in `common/wysiwyg_editor` for new code).

See `apps/nrg-builder/src/lib.rs` and the design doc for details. The full editor shell, palette, live preview, and command journal are in the nrg-builder binary. Run with `cargo run -p nrg-builder`.

(The original common/wysiwyg_editor/ remains as a bridge during this transition.)

The refactor (completed in dev-cycle wave 1) extracted the core editor engine into a reusable crate so that other tools and downstream apps can embed a widget designer or form builder without copying the 2k+ LOC of command, journal, and preview logic. The library exposes `WysiwygDocument`, `Command`, `Journal`, `PreviewRenderer`, serialization round-trips, and a `Bindings` integration layer. The binary wires the native UI (palette of WidgetKind buttons, live preview pane using the real `nrg::Ui`, property inspector, undo stack viewer).

This chapter walks through the typed command pattern, the journal's invertible patch model, how the preview uses the Mock backend for instant feedback, the JSON persistence format that survives schema evolution, and how the self-hosting nature (the builder edits its own widget palette) creates powerful dogfooding.

---

## Summary

The WYSIWYG builder proves that complex, production-grade desktop tools can be built on top of `nrg` with full Mock-based test coverage, zero web tech, and a clean separation between reusable engine and platform shell. The library extraction makes the editor's core available as `nrg_builder` for other projects. All major widget kinds are represented in the palette; live preview uses the exact same widget tree that production apps would; the command journal guarantees perfect undo/redo and persistent undo across sessions.

## Try it

From the repository root:

```bash
# Full builder (recommended)
cargo run -p nrg-builder

# Or the thin demo wrappers (uses the library)
cargo run --example gui_wysiwyg_editor --features gtk   # Linux
cargo run --example gui_wysiwyg_editor --features win32  # Windows
cargo run --example mock_wysiwyg_editor                  # Headless test mode
```

The builder supports drag-to-reorder in the tree, property editing, export to Rust code snippet, and full undo history.

*Sources:*
- `apps/nrg-builder/src/lib.rs` — reusable `wysiwyg` core (Document, Journal, Command enum, Preview, serde roundtrip)
- `apps/nrg-builder/src/main.rs` — native shell, palette wiring, live preview pane, inspector
- `apps/nrg-examples/examples/gui_wysiwyg_editor.rs` — thin native demo delegating to the library
- `apps/nrg-examples/examples/mock_wysiwyg_editor.rs` — headless test harness
- `apps/nrg-builder/Cargo.toml` — dual [[bin]] + [lib] with proper dependencies
- `docs/design/wysiwyg-architecture.md` (and backlog items B-340–B-370, B-512)
- `book/part-5-case-studies/ch-32-wysiwyg-builder.md` (this chapter)

See also the [Example Browser](../part-2-building-applications/ch-06-notepad-walkthrough.md#example-browser) and the claim-evidence ledger for runtime verification of the widget palette coverage.
