//! Backend-agnostic core of the WYSIWYG visual designer (backlog B-029/B-055).
//!
//! The design model (`document`) and versioned JSON round-trip (`json`) moved
//! into the library as `native_gui_rs::design` (B-484); the submodules of the
//! same name below are re-export shims so existing paths keep working. Nothing
//! in this module touches native handles; every editing operation must stay
//! testable headlessly.

#![allow(dead_code)]

pub mod commands;
pub mod coverage;
pub mod interaction;
pub mod preview;
pub mod shell;

/// Re-export shim for the design model, which now lives in the library as
/// `native_gui_rs::design::document` (B-484).
pub mod document {
    pub use native_gui_rs::design::document::*;
}

/// Re-export shim for the versioned JSON round-trip, which now lives in the
/// library as `native_gui_rs::design::json` (B-484).
pub mod json {
    pub use native_gui_rs::design::json::*;
}
