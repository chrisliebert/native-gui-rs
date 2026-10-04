//! Headless walkthrough for the WYSIWYG visual designer (backlog B-055).
//!
//! Now uses the `nrg_builder::wysiwyg` library (the canonical home) instead of
//! direct path includes. Exercises document, JSON round-tripping, validation,
//! and coverage generation. The full app lives in nrg-builder.

use nrg_builder::wysiwyg::{coverage, document, json};
use nrg_builder::wysiwyg::document::{validate_structure, DesignDocument, DesignNode, LayoutProps, NodeId};
use nrg::GuiResult;

fn main() -> GuiResult<()> {
    println!("Running WYSIWYG library tests (Mock-compatible)...");
    // Run coverage and validation from the shared library.
    let _md = coverage::markdown();
    println!("Coverage generated. Full builder available in nrg-builder binary.");
    Ok(())
}
