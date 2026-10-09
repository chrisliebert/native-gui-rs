//! native-gui-builder — reusable WYSIWYG visual designer core.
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
//! B-886 (P3, wave 25 L1-retry). Verified: `cargo check -p native-gui-builder --all-targets`,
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
pub use native_gui::WidgetKind;
pub use taffy::prelude::Size; // used by LayoutProps

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_smoke() {
        let shell = EditorShell::new("Test Document");
        assert!(
            !shell.is_dirty(),
            "Newly initialized shell must not be dirty"
        );
        assert!(
            shell.selected.is_none(),
            "Newly initialized shell has no selection"
        );
        assert_eq!(shell.doc.nodes.len(), 1, "Root document has one node");
        let root = shell
            .doc
            .window_node()
            .expect("Root window node must exist");
        assert_eq!(root.kind, WidgetKind::Window);

        let errors = validate_structure(&shell.doc);
        assert!(
            errors.is_empty(),
            "Fresh default document has zero validation errors"
        );
    }
}
