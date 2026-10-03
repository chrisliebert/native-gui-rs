//! Disk-backed building blocks for CSV document layers.
//!
//! The source stays disk-backed and is opened read-only as a captured generation;
//! bounded reads verify the path and open handle before and after each operation.
//! Unix identity also includes device and inode. Other platforms use canonical
//! path, length, and modification time. This is a practical change detector,
//! not a filesystem lock or cryptographic identity guarantee. All owned buffers
//! and scratch bytes are capped by explicit limits; this module does not
//! implement CSV parsing, document editing, native rendering, or measured
//! large-file performance.

pub mod storage;
