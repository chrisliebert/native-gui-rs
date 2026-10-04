//! Demo entry point for the WYSIWYG editor.
//!
//! Now uses the `nrg_builder` library (the complete application module) instead of
//! duplicating logic in examples/. The full featured builder is launched via `nrg-builder` binary.
//! This example demonstrates library usage with native backend.

use nrg_builder::launch;
use nrg::GuiResult;

fn main() -> GuiResult<()> {
    eprintln!("WYSIWYG editor demo launching full nrg_builder library...");
    launch()
}
