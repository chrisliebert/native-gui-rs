//! Focus and tab-order model (CAP-002).
//!
//! Portable focusability (per-kind defaults plus a `WidgetSpec` override),
//! the deterministic traversal order used by [`crate::Ui::focus_next`] /
//! [`crate::Ui::focus_previous`], and the predicate behind the
//! `UiEvent::FocusChanged` contract that keeps `Ui`'s focus record in sync
//! with native focus changes.
//!
//! Native application lands in B-224 (GTK `grab_focus`, Win32 `SetFocus`,
//! Cocoa `makeFirstResponder`); the `Backend` defaults return the typed
//! capability error until then, so a request is never silently ignored. See
//! `docs/widget-expansion-roadmap.md` ("Focus, tab order, and keyboard
//! semantics (CAP-002)") for the design and evidence rules.

use crate::widgets::{WidgetKind, WidgetSpec};

/// Whether a widget kind is keyboard-focusable by default.
///
/// Layout, decoration, and static display kinds are not focusable;
/// interactive controls are. The match is exhaustive on purpose: adding a
/// `WidgetKind` fails to compile until its default has been chosen.
pub fn default_focusable(kind: WidgetKind) -> bool {
    match kind {
        WidgetKind::Window
        | WidgetKind::Container
        | WidgetKind::Label
        | WidgetKind::Separator
        | WidgetKind::GroupBox
        | WidgetKind::Image
        | WidgetKind::ProgressBar
        | WidgetKind::SplitPane
        | WidgetKind::VulkanCanvas
        | WidgetKind::Toolbar => false,
        WidgetKind::Button
        | WidgetKind::Checkbox
        | WidgetKind::RadioButton
        | WidgetKind::Slider
        | WidgetKind::SpinBox
        | WidgetKind::ComboBox
        | WidgetKind::TextInput
        | WidgetKind::TextArea
        | WidgetKind::ListView
        | WidgetKind::TreeView
        | WidgetKind::DataList
        | WidgetKind::DataGrid
        | WidgetKind::Tabs
        | WidgetKind::DatePicker
        | WidgetKind::LinkLabel
        | WidgetKind::FileChooserDialog
        | WidgetKind::AlertDialog
        | WidgetKind::ColorDialog
        | WidgetKind::FontDialog
        | WidgetKind::Canvas
        | WidgetKind::Calendar => true,
    }
}

/// Resolves a widget's focusability: the explicit `WidgetSpec.focusable`
/// override when present, otherwise the per-kind default.
pub fn is_focusable(spec: &WidgetSpec) -> bool {
    spec.focusable
        .unwrap_or_else(|| default_focusable(spec.kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::{abstractable_widget_types, WidgetId};

    #[test]
    fn default_focusable_covers_every_widget_kind() {
        let expected = [
            (WidgetKind::Window, false),
            (WidgetKind::Container, false),
            (WidgetKind::Label, false),
            (WidgetKind::Button, true),
            (WidgetKind::RadioButton, true),
            (WidgetKind::Slider, true),
            (WidgetKind::SpinBox, true),
            (WidgetKind::Separator, false),
            (WidgetKind::GroupBox, false),
            (WidgetKind::Tabs, true),
            (WidgetKind::Image, false),
            (WidgetKind::DatePicker, true),
            (WidgetKind::LinkLabel, true),
            (WidgetKind::ListView, true),
            (WidgetKind::TreeView, true),
            (WidgetKind::SplitPane, false),
            (WidgetKind::FileChooserDialog, true),
            (WidgetKind::AlertDialog, true),
            (WidgetKind::TextInput, true),
            (WidgetKind::TextArea, true),
            (WidgetKind::VulkanCanvas, false),
            (WidgetKind::Checkbox, true),
            (WidgetKind::ComboBox, true),
            (WidgetKind::ProgressBar, false),
            (WidgetKind::DataList, true),
            (WidgetKind::DataGrid, true),
            (WidgetKind::Canvas, true),
            (WidgetKind::ColorDialog, true),
            (WidgetKind::FontDialog, true),
            (WidgetKind::Toolbar, false),
        ];

        // Canary: the table must stay in lockstep with the abstractable set.
        assert_eq!(expected.len(), abstractable_widget_types().len());
        for (kind, focusable) in expected {
            assert_eq!(default_focusable(kind), focusable, "default for {kind:?}");
        }
    }

    #[test]
    fn explicit_override_wins_over_the_per_kind_default() {
        let mut label = WidgetSpec::new(WidgetId(1), WidgetKind::Label);
        assert!(!is_focusable(&label));
        label.focusable = Some(true);
        assert!(is_focusable(&label));

        let mut button = WidgetSpec::new(WidgetId(2), WidgetKind::Button);
        assert!(is_focusable(&button));
        button.focusable = Some(false);
        assert!(!is_focusable(&button));
    }
}
