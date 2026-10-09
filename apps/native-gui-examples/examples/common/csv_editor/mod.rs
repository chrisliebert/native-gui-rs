//! Disk-backed CSV parsing, storage, and authoritative edit history.
//!
//! The source stays disk-backed and is opened read-only as a captured generation;
//! bounded reads verify the path and open handle before and after each operation.
//! Unix identity also includes device and inode. Other platforms use canonical
//! path, length, and modification time. This is a practical change detector,
//! not a filesystem lock or cryptographic identity guarantee. All owned buffers
//! and scratch bytes are capped by explicit limits. [`document::CsvEditorDocument`]
//! layers stable record identities and transactional cell undo/redo over the
//! immutable source; it does not rewrite files or claim measured large-file
//! performance.

#![allow(dead_code)]

pub mod document;
pub mod interaction;
pub mod parser;
pub mod persistence;
pub mod query;
pub mod shell;
pub mod storage;
