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
    document::{
        validate_node, validate_structure, DesignDocument, DesignNode, Direction, LayoutProps,
        NodeId, Rgb, ValidationError,
    },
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
    use super::*;

    #[test]
    fn library_smoke() {
        let shell = EditorShell::new();
        assert!(!shell.is_dirty(), "Newly initialized shell must not be dirty");
        assert!(shell.selected_id().is_none(), "Newly initialized shell has no selection");
        assert_eq!(shell.active_document().nodes().count(), 1, "Root document has one node");
        let root = shell.active_document().root();
        assert_eq!(root.kind(), WidgetKind::Window);

        let errors = validate_structure(shell.active_document());
        assert!(errors.is_empty(), "Fresh default document has zero validation errors");
    }
}
