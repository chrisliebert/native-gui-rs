//! Backend-agnostic core of the WYSIWYG visual designer (backlog B-029/B-055).
//!
//! Pure-Rust design model (`document`) and versioned JSON round-trip (`json`)
//! per `docs/design/wysiwyg-editor-design.md` §4.2/§4.6. Nothing in this module
//! touches native handles; every editing operation must stay testable
//! headlessly.

#![allow(dead_code)]

pub mod commands;
pub mod coverage;
pub mod document;
pub mod interaction;
pub mod journal;
pub mod json;
pub mod preview;
pub mod shell;
pub mod strings;
pub mod templates;
pub mod workspace;
pub mod layout;
