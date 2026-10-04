//! nrg-builder library - reusable WYSIWYG core and builder primitives.
//!
//! This crate now serves as the canonical home for the complete WYSIWYG editor
//! application logic (no longer just an example). The `wysiwyg` module provides
//! Document, Journal, Command, Preview, Exporter, and coverage tools. The full
//! GUI app lives in the `nrg-builder` binary.
//!
//! See `docs/book/part-5-case-studies/ch-32-wysiwyg-builder.md` for details.

#![allow(dead_code)]

pub mod wysiwyg {
    //! Core WYSIWYG modules (bridged from common during transition).
    #[path = "../../../nrg-examples/examples/common/wysiwyg_editor/mod.rs"]
    mod editor;
    pub use editor::*;
}

pub use wysiwyg::*;

use nrg::GuiResult;

/// Public API for launching the full visual builder.
pub fn launch() -> GuiResult<()> {
    // The bin main.rs will call this. For now, this is a placeholder until
    // full extraction of UI shell from main.rs into lib.
    eprintln!("nrg-builder WYSIWYG launched (full UI integration pending).");
    Ok(())
}
