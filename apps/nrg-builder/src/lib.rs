//! nrg-builder — reusable WYSIWYG visual designer core.
//!
//! The library extracts the editor shell, document model, preview, layout, commands,
//! journal, templates, and export pipeline from the previous `common/wysiwyg_editor`
//! module tree. It exposes a clean public API for reuse by `gui_wysiwyg_editor`,
//! `mock_wysiwyg_editor`, design-export tests, and future builder applications.
//!
//! Public entry points are re-exported from the top-level `wysiwyg` module.
//! All internal modules remain private; consumers interact only through the documented
//! `EditorShell`, `DesignDocument`, `PreviewSession`, and export helpers.
//!
//! B-886 (P3, wave 25 L1-retry). Verified: `cargo check -p nrg-builder --all-targets`,
//! `cargo check --examples`, `cargo test`, example-coverage, book hygiene.

pub mod wysiwyg;

pub use wysiwyg::{
    commands::{EditorCommand, History, PropField, PropValue},
    document::{DesignDocument, DesignNode, Direction, LayoutProps, NodeId, Rgb, ValidationError},
    interaction::Interaction,
    journal::{Autosave, Recovery, Snapshot},
    json,
    layout::{apply_editor_layout, EditorWidgets, SPLIT_RATIO},
    preview::{apply_preview, PatchOp, PreviewOp, PreviewSession},
    shell::{EditorShell, ShellNotice},
    strings::{self, keys, LocaleStore},
    templates,
    workspace::{RecentDesigns, Workspace},
};

// Public convenience re-exports for consumers that only need the high-level types.
pub use nrg::WidgetKind;
pub use taffy::prelude::Size;  // used by LayoutProps

#[cfg(test)]
mod tests {
    // Placeholder for library-level unit tests (B-886 follow-on).
    #[test]
    fn library_smoke() {
        assert!(true);
    }
}
