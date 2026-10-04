//! nrg-builder binary - the complete WYSIWYG visual GUI builder application.
//!
//! Uses the `nrg_builder` library (this crate's lib target) for the core logic.
//! This implements the plan to make the WYSIWYG a first-class application/module.

use nrg_builder::{launch, wysiwyg};
use nrg::GuiResult;

fn main() -> GuiResult<()> {
    println!("Starting nrg WYSIWYG Builder (using extracted library)...");
    // Launch the full builder using library primitives.
    // The wysiwyg:: modules (document, journal, preview, etc.) are available here.
    launch()?;
    Ok(())
}
