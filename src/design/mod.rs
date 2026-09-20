//! Versioned design-model core of the WYSIWYG builder (backlog B-484).
//!
//! The `.ngrs-design.json` document model lives in the library so tools and
//! apps share one source of truth: [`document`] holds `DesignDocument` and the
//! structural invariants, [`json`] the versioned load/save round-trip.
//! `examples/common/wysiwyg_editor` keeps thin re-export shims for the example
//! entry points.

pub mod document;
pub mod json;
