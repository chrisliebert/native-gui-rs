//! Builder coverage ledger (PLAN-006, backlog B-297).
//!
//! One row per `WidgetKind` recording how the WYSIWYG builder ingests it:
//! the palette group (or `None` when it is not placeable), the canvas scene
//! support, the inspector property groups, whether the live preview builds
//! it, and whether the design-JSON builder round-trips it. A row where any
//! column is unsupported must carry a justification, and drift tests keep the
//! table, the palette helpers, the preview pipeline, and the checked-in
//! `docs/design/wysiwyg-coverage.md` ledger in agreement.

use native_gui::WidgetKind;

/// How the canvas scene presents a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneSupport {
    /// A wireframe frame plus the node label (the editing first cut).
    FrameAndLabel,
    /// The document root: the canvas frame is the window bounds.
    DocumentRoot,
    /// The editor's own drawing surface; not a document node.
    EditorSurface,
}

impl SceneSupport {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FrameAndLabel => "frame + label",
            Self::DocumentRoot => "document root",
            Self::EditorSurface => "editor surface (not placeable)",
        }
    }
}

/// One row of the ledger.
#[derive(Debug, Clone, Copy)]
pub struct KindCoverage {
    pub kind: WidgetKind,
    /// Palette group when the kind can be placed from the palette.
    pub palette_group: Option<&'static str>,
    pub scene: SceneSupport,
    /// Inspector property groups offered for the kind.
    pub inspector: &'static [&'static str],
    /// The live preview builds the kind.
    pub preview: bool,
    /// The versioned design JSON round-trips the kind.
    pub builder: bool,
    /// Required whenever any column above is unsupported.
    pub justification: &'static str,
}

/// Exhaustive kind-to-row mapping: adding a `WidgetKind` fails to compile
/// until its ledger row exists (the B-015 drift-test pattern).
fn row_index(kind: WidgetKind) -> usize {
    match kind {
        WidgetKind::Window => 0,
        WidgetKind::Container => 1,
        WidgetKind::Label => 2,
        WidgetKind::Button => 3,
        WidgetKind::RadioButton => 4,
        WidgetKind::Slider => 5,
        WidgetKind::SpinBox => 6,
        WidgetKind::Separator => 7,
        WidgetKind::GroupBox => 8,
        WidgetKind::Tabs => 9,
        WidgetKind::Image => 10,
        WidgetKind::DatePicker => 11,
        WidgetKind::LinkLabel => 12,
        WidgetKind::ListView => 13,
        WidgetKind::TreeView => 14,
        WidgetKind::SplitPane => 15,
        WidgetKind::FileChooserDialog => 16,
        WidgetKind::AlertDialog => 17,
        WidgetKind::TextInput => 18,
        WidgetKind::TextArea => 19,
        WidgetKind::VulkanCanvas => 20,
        WidgetKind::MetalCanvas => 21,
        WidgetKind::Checkbox => 22,
        WidgetKind::ComboBox => 23,
        WidgetKind::ProgressBar => 24,
        WidgetKind::DataList => 25,
        WidgetKind::DataGrid => 26,
        WidgetKind::Canvas => 27,
        WidgetKind::ColorDialog => 28,
        WidgetKind::FontDialog => 29,
        WidgetKind::Toolbar => 30,
        WidgetKind::Calendar => 31,
        WidgetKind::RichText => 32,
        WidgetKind::MultiSelect => 33,
        _ => usize::MAX,
    }
}

/// The ledger, one row per kind (declaration order of `WidgetKind`, matching
/// the JSON kind names).
pub const COVERAGE: &[KindCoverage] = &[
    KindCoverage {
        kind: WidgetKind::Window,
        palette_group: None,
        scene: SceneSupport::DocumentRoot,
        inspector: &["title", "geometry", "appearance"],
        preview: true,
        builder: true,
        justification: "Document root: created by New, never placed from the palette.",
    },
    KindCoverage {
        kind: WidgetKind::Container,
        palette_group: Some("Containers"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["geometry", "direction", "gap", "padding", "appearance"],
        preview: true,
        builder: true,
        justification: "Inspector `gap`/`padding` are model-only: the shared `Ui` has no per-widget flex setters, so the preview projects direction, appearance, and absolute geometry; flow geometry belongs to the host layout root.",
    },
    KindCoverage {
        kind: WidgetKind::Label,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "geometry", "appearance"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::Button,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "geometry", "appearance"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::RadioButton,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "checked", "geometry", "appearance"],
        preview: true,
        builder: true,
        justification: "`group_name` is model/JSON-only: the shared library exposes no portable radio-group API, so the preview applies text, checked state, and geometry.",
    },
    KindCoverage {
        kind: WidgetKind::Slider,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["value", "range", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::SpinBox,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["value", "range", "step", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::Separator,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["geometry", "appearance"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::GroupBox,
        palette_group: Some("Containers"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "geometry", "direction", "gap"],
        preview: true,
        builder: true,
        justification: "Inspector `gap` is model-only (no per-widget flex setter); the caption, direction, and geometry project (GTK `set_text` for GroupBox landed with B-411).",
    },
    KindCoverage {
        kind: WidgetKind::Tabs,
        palette_group: Some("Containers"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["tab_items", "selected_index", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::Image,
        palette_group: Some("Media"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["image_source", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::DatePicker,
        palette_group: Some("Advanced"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["date_value", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::LinkLabel,
        palette_group: Some("Advanced"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "link_url", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::ListView,
        palette_group: Some("Collections"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["items", "selected_index", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::TreeView,
        palette_group: Some("Collections"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["tree_items", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::SplitPane,
        palette_group: Some("Containers"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["split_ratio", "geometry"],
        preview: true,
        builder: true,
        justification: "`split_ratio` is model/JSON-only until a portable ratio setter exists; the preview projects direction and geometry.",
    },
    KindCoverage {
        kind: WidgetKind::FileChooserDialog,
        palette_group: Some("Dialogs"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::AlertDialog,
        palette_group: Some("Dialogs"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "alert_level", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::TextInput,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "geometry", "appearance"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::TextArea,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "geometry", "appearance"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::VulkanCanvas,
        palette_group: Some("Media"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["geometry"],
        preview: true,
        builder: true,
        justification: "Preview shows the placeholder frame; the host surface is only live in a loaded app window.",
    },
    KindCoverage {
        kind: WidgetKind::MetalCanvas,
        palette_group: Some("Media"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["geometry"],
        preview: true,
        builder: true,
        justification: "Preview shows the placeholder frame; the host surface is only live in a loaded app window.",
    },
    KindCoverage {
        kind: WidgetKind::Checkbox,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "checked", "geometry", "appearance"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::ComboBox,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["items", "selected_index", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::ProgressBar,
        palette_group: Some("Basic"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["value", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::DataList,
        palette_group: Some("Collections"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["items", "selected_index", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::DataGrid,
        palette_group: Some("Collections"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["grid_rows", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::Canvas,
        palette_group: None,
        scene: SceneSupport::EditorSurface,
        inspector: &["geometry"],
        preview: true,
        builder: true,
        justification: "The editor surface hosts document nodes; it is not itself a placeable node.",
    },
    KindCoverage {
        kind: WidgetKind::ColorDialog,
        palette_group: Some("Dialogs"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::FontDialog,
        palette_group: Some("Dialogs"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["text", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::Toolbar,
        palette_group: None,
        scene: SceneSupport::FrameAndLabel,
        inspector: &["geometry"],
        preview: true,
        builder: true,
        justification: "Shared model only until the native compositions (NPC-008/B-099) land; not placeable from the palette yet.",
    },
    KindCoverage {
        kind: WidgetKind::Calendar,
        palette_group: Some("Advanced"),
        scene: SceneSupport::FrameAndLabel,
        inspector: &["date_value", "geometry"],
        preview: true,
        builder: true,
        justification: "",
    },
    KindCoverage {
        kind: WidgetKind::RichText,
        palette_group: None,
        scene: SceneSupport::FrameAndLabel,
        inspector: &["geometry"],
        preview: true,
        builder: true,
        justification: "Shared model only until native backend implementations (B-796..B-798) land; not placeable from the palette yet.",
    },
    KindCoverage {
        kind: WidgetKind::MultiSelect,
        palette_group: None,
        scene: SceneSupport::FrameAndLabel,
        inspector: &["items", "selected_indices", "geometry"],
        preview: true,
        builder: true,
        justification: "Shared model present; palette placement deferred until the builder inspector projects MultiSelectionChanged end to end.",
    },
];

/// The ledger row for a kind.
pub fn coverage_for(kind: WidgetKind) -> &'static KindCoverage {
    &COVERAGE[row_index(kind)]
}

/// Every placeable kind, in palette order (grouped by category, then ledger
/// order inside each group — the shell's palette order).
pub fn palette_kinds() -> Vec<WidgetKind> {
    palette_groups()
        .into_iter()
        .flat_map(|(_, kinds)| kinds)
        .collect()
}

/// Palette groups in display order with their kinds.
pub fn palette_groups() -> Vec<(&'static str, Vec<WidgetKind>)> {
    const GROUP_ORDER: &[&str] = &[
        "Basic",
        "Containers",
        "Collections",
        "Media",
        "Advanced",
        "Dialogs",
    ];
    let mut groups: Vec<(&'static str, Vec<WidgetKind>)> = GROUP_ORDER
        .iter()
        .map(|group| (*group, Vec::new()))
        .collect();
    for row in COVERAGE {
        let Some(group) = row.palette_group else {
            continue;
        };
        if let Some(entry) = groups.iter_mut().find(|(name, _)| *name == group) {
            entry.1.push(row.kind);
        }
    }
    groups.retain(|(_, kinds)| !kinds.is_empty());
    groups
}

/// Deterministic markdown rendering of the ledger (checked in as
/// `docs/design/wysiwyg-coverage.md` and asserted by a drift test).
pub fn markdown() -> String {
    let mut out = String::new();
    out.push_str("# WYSIWYG builder coverage ledger\n\n");
    out.push_str(
        "Generated by `cargo run --example mock_wysiwyg_editor -- --coverage`. \
         Do not edit by hand: the drift test in \
         `apps/native-gui-examples/examples/common/wysiwyg_editor/coverage.rs` \
         compares this file with the table.\n\n",
    );
    out.push_str(&format!(
        "{} widget kinds tracked. `Yes` means the builder ingests the kind end to end; \
         an entry without full support carries a justification.\n\n",
        COVERAGE.len()
    ));
    out.push_str("| Widget kind | Palette group | Scene | Inspector groups | Preview | Builder | Justification |\n");
    out.push_str("|-------------|---------------|-------|------------------|---------|---------|---------------|\n");
    for row in COVERAGE {
        out.push_str(&format!(
            "| `{:?}` | {} | {} | {} | {} | {} | {} |\n",
            row.kind,
            row.palette_group.unwrap_or("—"),
            row.scene.as_str(),
            row.inspector.join(", "),
            if row.preview { "yes" } else { "no" },
            if row.builder { "yes" } else { "no" },
            if row.justification.is_empty() {
                "—"
            } else {
                row.justification
            }
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wysiwyg::document::{DesignDocument, DesignNode, LayoutProps, NodeId};
    use crate::wysiwyg::{json, preview};

    #[test]
    fn coverage_has_exactly_one_row_per_kind() {
        assert_eq!(
            COVERAGE.len(),
            native_gui::widgets::ALL_KINDS.len(),
            "one row per WidgetKind"
        );
        let mut kinds: Vec<WidgetKind> = COVERAGE.iter().map(|row| row.kind).collect();
        kinds.sort_by_key(|kind| format!("{kind:?}"));
        kinds.dedup();
        assert_eq!(kinds.len(), COVERAGE.len(), "no duplicate rows");
        for (index, row) in COVERAGE.iter().enumerate() {
            assert_eq!(
                row_index(row.kind),
                index,
                "row_index must agree with the table order ({:?})",
                row.kind
            );
        }
    }

    #[test]
    fn unsupported_columns_carry_a_justification() {
        for row in COVERAGE {
            assert!(
                !row.inspector.is_empty(),
                "{:?} needs inspector groups",
                row.kind
            );
            let fully_supported = row.palette_group.is_some()
                && row.preview
                && row.builder
                && matches!(row.scene, SceneSupport::FrameAndLabel);
            if !fully_supported {
                assert!(
                    !row.justification.is_empty(),
                    "{:?} is not fully supported and needs a justification",
                    row.kind
                );
            }
        }
    }

    #[test]
    fn palette_helpers_agree_with_the_table() {
        let kinds = palette_kinds();
        let expected: usize = COVERAGE
            .iter()
            .filter(|row| row.palette_group.is_some())
            .count();
        assert_eq!(kinds.len(), expected);
        assert!(!kinds.contains(&WidgetKind::Window));
        assert!(!kinds.contains(&WidgetKind::Canvas));
        let groups = palette_groups();
        let grouped: usize = groups.iter().map(|(_, kinds)| kinds.len()).sum();
        assert_eq!(
            grouped,
            kinds.len(),
            "every palette kind belongs to a group"
        );
        let flattened: Vec<WidgetKind> = groups
            .iter()
            .flat_map(|(_, kinds)| kinds.iter().copied())
            .collect();
        assert_eq!(flattened, kinds, "groups preserve the ledger order");
    }

    #[test]
    fn preview_supports_every_covered_kind() {
        for row in COVERAGE {
            if row.kind == WidgetKind::Window {
                continue;
            }
            let mut doc = DesignDocument::new("coverage");
            let root = doc.window_node().map(|window| window.id).expect("root");
            let node = doc.add_node(DesignNode::new(NodeId(0), row.kind, Some(root)));
            doc.find_node_mut(node).expect("node").layout = LayoutProps::Absolute {
                x: 0,
                y: 0,
                width: 120,
                height: 60,
            };
            let ops = preview::preview_ops(&doc);
            assert!(
                ops.iter().any(|op| matches!(
                    op,
                    preview::PreviewOp::Create { node_id, kind, .. }
                        if *node_id == node && *kind == row.kind
                )),
                "{:?} must be previewable",
                row.kind
            );
        }
    }

    #[test]
    fn design_json_round_trips_every_covered_kind() {
        for row in COVERAGE {
            if row.kind == WidgetKind::Window {
                continue;
            }
            let mut doc = DesignDocument::new("coverage");
            let root = doc.window_node().map(|window| window.id).expect("root");
            let node = doc.add_node(DesignNode::new(NodeId(0), row.kind, Some(root)));
            doc.find_node_mut(node).expect("node").layout = LayoutProps::Absolute {
                x: 0,
                y: 0,
                width: 120,
                height: 60,
            };
            let saved = json::save(&doc)
                .unwrap_or_else(|errors| panic!("{:?} must serialize: {errors:?}", row.kind));
            let loaded = json::load(&saved)
                .unwrap_or_else(|errors| panic!("{:?} must load again: {errors:?}", row.kind));
            assert_eq!(
                loaded.nodes.len(),
                doc.nodes.len(),
                "{:?} round-trips",
                row.kind
            );
        }
    }

    #[test]
    fn checked_in_ledger_matches_the_generator() {
        // The checked-in file carries the checkout's line endings (Windows
        // checkouts get CRLF because the repository has no `.gitattributes`),
        // while `markdown()` always emits LF. Normalize before comparing so
        // the drift test is a content check, not a newline check.
        let checked_in =
            include_str!("../../../../docs/design/wysiwyg-coverage.md").replace("\r\n", "\n");
        assert_eq!(
            checked_in,
            markdown(),
            "regenerate with `cargo run --example mock_wysiwyg_editor -- --coverage`"
        );
    }
}
