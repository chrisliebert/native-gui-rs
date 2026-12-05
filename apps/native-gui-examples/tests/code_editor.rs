//! Runs the unit tests of the shared code-editor core (`examples/common/code_editor`).
//!
//! The module has no example binary of its own, so without this target its
//! tests were never compiled. Wall-clock caps in it go through
//! `native_gui::test_budget`: tight on a developer machine, wider in CI.

#[path = "../examples/common/code_editor/mod.rs"]
#[allow(dead_code, unused_imports)]
mod code_editor;
