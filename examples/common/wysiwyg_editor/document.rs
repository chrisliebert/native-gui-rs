//! Design document model for the WYSIWYG editor (design doc §4.2).
//!
//! `DesignDocument` is the single source of truth: the canvas scene, the
//! live preview, and the JSON file are all projections of it. `NodeId`
//! values are document-local and stable within a document; they never alias
//! the `WidgetId` values owned by a preview `Ui`.

use native_gui_rs::{Color, WidgetKind};
use serde::{Deserialize, Serialize};

/// Document-local node identifier (never a library `WidgetId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub u64);

/// Current schema identifier and version of the on-disk format.
pub const SCHEMA_NAME: &str = "ngrs-design";
pub const SCHEMA_VERSION: u32 = 1;

/// Document-wide limits (design doc §4.6).
pub const MAX_NODES: usize = 10_000;
pub const MAX_TITLE_LEN: usize = 256;
pub const MAX_WINDOW_DIM: u32 = 16_384;

/// Container flow direction, mirroring the library `ContainerDirection`
/// (which has no serde derives); converts losslessly at the preview boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Vertical,
    Horizontal,
}

impl From<Direction> for native_gui_rs::ContainerDirection {
    fn from(value: Direction) -> Self {
        match value {
            Direction::Vertical => native_gui_rs::ContainerDirection::Vertical,
            Direction::Horizontal => native_gui_rs::ContainerDirection::Horizontal,
        }
    }
}

impl From<native_gui_rs::ContainerDirection> for Direction {
    fn from(value: native_gui_rs::ContainerDirection) -> Self {
        match value {
            native_gui_rs::ContainerDirection::Vertical => Direction::Vertical,
            native_gui_rs::ContainerDirection::Horizontal => Direction::Horizontal,
        }
    }
}

/// An RGB color triple mirroring the library `Color` (which has no serde
/// derives); converts losslessly in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl From<Rgb> for Color {
    fn from(value: Rgb) -> Self {
        Color::rgb(value.r, value.g, value.b)
    }
}

impl From<Color> for Rgb {
    fn from(value: Color) -> Self {
        Rgb {
            r: value.r,
            g: value.g,
            b: value.b,
        }
    }
}

/// Properties of the document's root window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowProps {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub background: Option<Rgb>,
}

impl Default for WindowProps {
    fn default() -> Self {
        Self {
            title: "Untitled".to_owned(),
            width: 640,
            height: 480,
            background: None,
        }
    }
}

/// Geometry of a node: absolute canvas rectangles or taffy flow styles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum LayoutProps {
    Absolute {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Flow {
        flex_direction: Option<Direction>,
        flex_grow: f32,
        gap: (f32, f32),
        padding: f32,
        margin: f32,
    },
}

impl Default for LayoutProps {
    fn default() -> Self {
        Self::Absolute {
            x: 0,
            y: 0,
            width: 120,
            height: 32,
        }
    }
}

/// Editable properties of a node, mirroring the `WidgetSpec` fields the
/// inspector can edit (design doc §3.3). JSON uses camelCase names.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct NodeProps {
    pub text: Option<String>,
    pub checked: Option<bool>,
    pub range: Option<(i32, i32)>,
    pub step: Option<i32>,
    pub value: Option<i32>,
    pub group_name: Option<String>,
    pub tab_items: Vec<String>,
    pub selected_index: Option<usize>,
    pub data_list_items: Vec<String>,
    pub data_grid_rows: Vec<Vec<String>>,
    pub image_source: Option<String>,
    pub date_value: Option<String>,
    pub link_url: Option<String>,
    pub split_ratio: Option<u8>,
    pub background_color: Option<Rgb>,
    pub container_direction: Option<Direction>,
    pub container_scroll_vertical: bool,
    pub container_scroll_horizontal: bool,
}

/// One design node. Serialization goes through the mirror types in `json`
/// (the library `WidgetKind` has no serde derives).
#[derive(Debug, Clone, PartialEq)]
pub struct DesignNode {
    pub id: NodeId,
    pub kind: WidgetKind,
    pub parent: Option<NodeId>,
    pub props: NodeProps,
    pub layout: LayoutProps,
    /// Stacking order within the sibling group; unique per sibling group.
    pub z: u32,
}

impl DesignNode {
    pub fn new(id: NodeId, kind: WidgetKind, parent: Option<NodeId>) -> Self {
        Self {
            id,
            kind,
            parent,
            props: NodeProps::default(),
            layout: LayoutProps::default(),
            z: 0,
        }
    }
}

/// The complete design document. Serialization goes through the mirror
/// types in `json` (the library `WidgetKind` has no serde derives).
#[derive(Debug, Clone, PartialEq)]
pub struct DesignDocument {
    pub schema: String,
    pub version: u32,
    pub window: WindowProps,
    pub nodes: Vec<DesignNode>,
    pub next_node_id: u64,
}

impl DesignDocument {
    /// A new, empty document with one `Window` root node.
    pub fn new(title: &str) -> Self {
        let mut doc = Self {
            schema: SCHEMA_NAME.to_owned(),
            version: SCHEMA_VERSION,
            window: WindowProps {
                title: title.to_owned(),
                ..WindowProps::default()
            },
            nodes: Vec::new(),
            next_node_id: 1,
        };
        let window_id = doc.mint_id();
        let mut window = DesignNode::new(window_id, WidgetKind::Window, None);
        window.layout = LayoutProps::Absolute {
            x: 0,
            y: 0,
            width: doc.window.width as i32,
            height: doc.window.height as i32,
        };
        doc.nodes.push(window);
        doc
    }

    /// Mints a fresh document-local node id.
    pub fn mint_id(&mut self) -> NodeId {
        let id = NodeId(self.next_node_id.max(1));
        self.next_node_id = self.next_node_id.max(1).saturating_add(1);
        id
    }

    pub fn find_node(&self, id: NodeId) -> Option<&DesignNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn find_node_mut(&mut self, id: NodeId) -> Option<&mut DesignNode> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn window_node(&self) -> Option<&DesignNode> {
        self.nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Window)
    }

    /// Adds a node, assigning the smallest unused `z` in its sibling group.
    pub fn add_node(&mut self, mut node: DesignNode) -> NodeId {
        let id = self.mint_id();
        node.id = id;
        node.z = self.next_z(node.parent);
        self.nodes.push(node);
        id
    }

    /// Removes a node and its whole subtree, returning the removed nodes.
    pub fn remove_subtree(&mut self, id: NodeId) -> Vec<DesignNode> {
        let to_remove = self.subtree_ids(id);
        let mut removed = Vec::new();
        self.nodes.retain(|node| {
            if to_remove.contains(&node.id) {
                removed.push(node.clone());
                false
            } else {
                true
            }
        });
        removed
    }

    /// The smallest unused stacking order for a new child of `parent` (one
    /// above the current maximum, so placements always stack cleanly).
    pub fn next_z(&self, parent: Option<NodeId>) -> u32 {
        self.nodes
            .iter()
            .filter(|node| node.parent == parent)
            .map(|node| node.z)
            .max()
            .map_or(0, |z| z.saturating_add(1))
    }

    /// Returns the set of node ids in the subtree rooted at `id`.
    pub fn subtree_ids(&self, id: NodeId) -> std::collections::HashSet<NodeId> {
        let mut ids = std::collections::HashSet::from([id]);
        loop {
            let before = ids.len();
            let children: Vec<NodeId> = self
                .nodes
                .iter()
                .filter(|node| node.parent.is_some_and(|parent| ids.contains(&parent)))
                .map(|node| node.id)
                .collect();
            ids.extend(children);
            if ids.len() == before {
                break;
            }
        }
        ids
    }
}

/// A single field-level validation problem with its JSON path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}

impl ValidationError {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

/// Checks the structural invariants of the document (design doc §4.2).
pub fn validate_structure(doc: &DesignDocument) -> Vec<ValidationError> {
    let mut errors = Vec::new();

    if doc.schema != SCHEMA_NAME {
        errors.push(ValidationError::new(
            "schema",
            format!("must equal \"{SCHEMA_NAME}\""),
        ));
    }
    if doc.version != SCHEMA_VERSION {
        errors.push(ValidationError::new(
            "version",
            format!(
                "unsupported version {} (expected {SCHEMA_VERSION})",
                doc.version
            ),
        ));
    }

    if doc.window.title.is_empty() {
        errors.push(ValidationError::new("window.title", "must not be empty"));
    }
    if doc.window.title.chars().count() > MAX_TITLE_LEN {
        errors.push(ValidationError::new(
            "window.title",
            format!("must be <= {MAX_TITLE_LEN} characters"),
        ));
    }
    for (field, value) in [
        ("window.width", doc.window.width),
        ("window.height", doc.window.height),
    ] {
        if !(1..=MAX_WINDOW_DIM).contains(&value) {
            errors.push(ValidationError::new(
                field,
                format!("must be in 1..={MAX_WINDOW_DIM}"),
            ));
        }
    }

    if doc.nodes.len() > MAX_NODES {
        errors.push(ValidationError::new(
            "nodes",
            format!("must have <= {MAX_NODES} entries"),
        ));
    }

    // Id uniqueness and non-zero.
    let mut seen = std::collections::HashSet::new();
    for node in &doc.nodes {
        if node.id.0 == 0 {
            errors.push(ValidationError::new("nodes[].id", "must be non-zero"));
        } else if !seen.insert(node.id) {
            errors.push(ValidationError::new(
                format!(
                    "nodes[{}].id",
                    doc.nodes.iter().position(|n| n.id == node.id).unwrap_or(0)
                ),
                format!("duplicate id {}", node.id.0),
            ));
        }
    }

    // Exactly one Window, with no parent; every other node has a valid parent.
    let windows: Vec<&DesignNode> = doc
        .nodes
        .iter()
        .filter(|node| node.kind == WidgetKind::Window)
        .collect();
    if windows.len() != 1 {
        errors.push(ValidationError::new(
            "nodes",
            format!("exactly one Window node required (found {})", windows.len()),
        ));
    }
    for node in &doc.nodes {
        match node.parent {
            None => {
                if node.kind != WidgetKind::Window {
                    errors.push(ValidationError::new(
                        format!("nodes[{}].parent", node_index(doc, node.id)),
                        "only the Window node may have no parent",
                    ));
                }
            }
            Some(parent) => {
                if node.parent == Some(node.id) {
                    errors.push(ValidationError::new(
                        format!("nodes[{}].parent", node_index(doc, node.id)),
                        "a node cannot be its own parent",
                    ));
                }
                if !seen.contains(&parent) {
                    errors.push(ValidationError::new(
                        format!("nodes[{}].parent", node_index(doc, node.id)),
                        format!("parent {} does not exist", parent.0),
                    ));
                }
            }
        }
    }

    // No parent cycles: walking parents must terminate at the Window.
    for node in &doc.nodes {
        let mut hops = 0usize;
        let mut cursor = Some(node.id);
        while let Some(id) = cursor {
            let Some(current) = doc.find_node(id) else {
                break;
            };
            cursor = current.parent;
            hops += 1;
            if hops > doc.nodes.len() {
                errors.push(ValidationError::new(
                    format!("nodes[{}].parent", node_index(doc, node.id)),
                    "parent cycle detected",
                ));
                break;
            }
        }
    }

    // `z` unique within each sibling group.
    let mut sibling_z: std::collections::HashMap<Option<NodeId>, Vec<u32>> =
        std::collections::HashMap::new();
    for node in &doc.nodes {
        let group = sibling_z.entry(node.parent).or_default();
        if group.contains(&node.z) {
            errors.push(ValidationError::new(
                format!("nodes[{}].z", node_index(doc, node.id)),
                format!("z {} duplicates a sibling's stacking order", node.z),
            ));
        } else {
            group.push(node.z);
        }
    }

    errors
}

/// Per-node validation: layout and per-kind property guards mirroring the
/// library's kind guards (design doc §3.3/§4.6).
pub fn validate_node(node: &DesignNode) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    let index = node.id.0; // used only for messages; paths rebuilt by caller

    match &node.layout {
        LayoutProps::Absolute { width, height, .. } => {
            if *width <= 0 || *height <= 0 {
                errors.push(ValidationError::new(
                    "layout.absolute",
                    "width and height must be > 0",
                ));
            }
        }
        LayoutProps::Flow {
            flex_grow,
            gap,
            padding,
            margin,
            ..
        } => {
            if !flex_grow.is_finite() || *flex_grow < 0.0 {
                errors.push(ValidationError::new("layout.flow.flexGrow", "must be >= 0"));
            }
            if gap.0 < 0.0 || gap.1 < 0.0 || !gap.0.is_finite() || !gap.1.is_finite() {
                errors.push(ValidationError::new("layout.flow.gap", "must be >= 0"));
            }
            if *padding < 0.0 || !padding.is_finite() {
                errors.push(ValidationError::new("layout.flow.padding", "must be >= 0"));
            }
            if *margin < 0.0 || !margin.is_finite() {
                errors.push(ValidationError::new("layout.flow.margin", "must be >= 0"));
            }
        }
    }

    let props = &node.props;
    let has_text = matches!(
        node.kind,
        WidgetKind::Window
            | WidgetKind::Label
            | WidgetKind::Button
            | WidgetKind::TextInput
            | WidgetKind::TextArea
            | WidgetKind::GroupBox
            | WidgetKind::Checkbox
            | WidgetKind::RadioButton
            | WidgetKind::LinkLabel
            | WidgetKind::FileChooserDialog
            | WidgetKind::AlertDialog
    );
    if props.text.is_some() && !has_text {
        errors.push(prop_error(
            index,
            "text",
            "not supported for this widget kind",
        ));
    }
    if props.checked.is_some()
        && !matches!(node.kind, WidgetKind::Checkbox | WidgetKind::RadioButton)
    {
        errors.push(prop_error(
            index,
            "checked",
            "not supported for this widget kind",
        ));
    }
    if props.range.is_some() && !matches!(node.kind, WidgetKind::Slider | WidgetKind::SpinBox) {
        errors.push(prop_error(
            index,
            "range",
            "not supported for this widget kind",
        ));
    }
    if let Some((min, max)) = props.range {
        if min > max {
            errors.push(ValidationError::new(
                format!("nodes[{index}].props.range"),
                "min must be <= max",
            ));
        }
    }
    if props.step.is_some() && !matches!(node.kind, WidgetKind::Slider | WidgetKind::SpinBox) {
        errors.push(prop_error(
            index,
            "step",
            "not supported for this widget kind",
        ));
    }
    if let Some(step) = props.step {
        if step <= 0 {
            errors.push(ValidationError::new(
                format!("nodes[{index}].props.step"),
                "must be > 0",
            ));
        }
    }
    if props.value.is_some()
        && !matches!(
            node.kind,
            WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::ProgressBar
        )
    {
        errors.push(prop_error(
            index,
            "value",
            "not supported for this widget kind",
        ));
    }
    if props.group_name.is_some() && node.kind != WidgetKind::RadioButton {
        errors.push(prop_error(
            index,
            "groupName",
            "not supported for this widget kind",
        ));
    }
    if !props.tab_items.is_empty() && node.kind != WidgetKind::Tabs {
        errors.push(prop_error(
            index,
            "tabItems",
            "not supported for this widget kind",
        ));
    }
    if props.selected_index.is_some()
        && !matches!(
            node.kind,
            WidgetKind::Tabs | WidgetKind::ComboBox | WidgetKind::DataList
        )
    {
        errors.push(prop_error(
            index,
            "selectedIndex",
            "not supported for this widget kind",
        ));
    }
    if !props.data_list_items.is_empty()
        && !matches!(node.kind, WidgetKind::DataList | WidgetKind::ListView)
    {
        errors.push(prop_error(
            index,
            "dataListItems",
            "not supported for this widget kind",
        ));
    }
    if !props.data_grid_rows.is_empty() && node.kind != WidgetKind::DataGrid {
        errors.push(prop_error(
            index,
            "dataGridRows",
            "not supported for this widget kind",
        ));
    }
    if props.image_source.is_some() && node.kind != WidgetKind::Image {
        errors.push(prop_error(
            index,
            "imageSource",
            "not supported for this widget kind",
        ));
    }
    if props.date_value.is_some() && node.kind != WidgetKind::DatePicker {
        errors.push(prop_error(
            index,
            "dateValue",
            "not supported for this widget kind",
        ));
    }
    if props.link_url.is_some() && node.kind != WidgetKind::LinkLabel {
        errors.push(prop_error(
            index,
            "linkUrl",
            "not supported for this widget kind",
        ));
    }
    if props.split_ratio.is_some() && node.kind != WidgetKind::SplitPane {
        errors.push(prop_error(
            index,
            "splitRatio",
            "not supported for this widget kind",
        ));
    }
    if props.container_direction.is_some()
        && !matches!(
            node.kind,
            WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
        )
    {
        errors.push(prop_error(
            index,
            "containerDirection",
            "not supported for this widget kind",
        ));
    }
    if (props.container_scroll_vertical || props.container_scroll_horizontal)
        && !matches!(
            node.kind,
            WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
        )
    {
        errors.push(prop_error(
            index,
            "containerScroll",
            "not supported for this widget kind",
        ));
    }

    errors
}

fn node_index(doc: &DesignDocument, id: NodeId) -> usize {
    doc.nodes.iter().position(|node| node.id == id).unwrap_or(0)
}

fn prop_error(index: u64, field: &str, message: &str) -> ValidationError {
    ValidationError::new(format!("nodes[{index}].props.{field}"), message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_document_has_one_window_root_and_mints_ids() {
        let mut doc = DesignDocument::new("Sign in");
        assert!(validate_structure(&doc).is_empty());

        let label = doc.add_node(DesignNode::new(
            NodeId(0), // replaced by add_node
            WidgetKind::Label,
            doc.window_node().map(|window| window.id),
        ));
        assert!(label.0 >= 1);
        let node = doc.find_node(label).unwrap();
        node_index(&doc, label);
        assert_eq!(node.parent, doc.window_node().map(|window| window.id));
        assert!(validate_structure(&doc).is_empty());
    }

    #[test]
    fn duplicate_ids_and_cycles_are_rejected() {
        let mut doc = DesignDocument::new("Bad");
        let mut second = doc.nodes[0].clone();
        second.kind = WidgetKind::Label;
        second.parent = None; // non-Window root is also invalid
        doc.nodes.push(second);
        let errors = validate_structure(&doc);
        assert!(errors.iter().any(|err| err.path.contains("parent")));

        let mut doc = DesignDocument::new("Cycle");
        let a = doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Container,
            doc.window_node().map(|w| w.id),
        ));
        let b = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Container, Some(a)));
        doc.find_node_mut(a).unwrap().parent = Some(b);
        assert!(validate_structure(&doc)
            .iter()
            .any(|err| err.message.contains("cycle")));
    }

    #[test]
    fn kind_guards_reject_mismatched_props() {
        let mut doc = DesignDocument::new("Props");
        let id = doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Label,
            doc.window_node().map(|w| w.id),
        ));
        let node = doc.find_node_mut(id).unwrap();
        node.props.checked = Some(true); // Checkbox-only
        node.props.range = Some((10, 1)); // Slider/SpinBox-only and min > max
        let errors = validate_node(node);
        assert!(errors.iter().any(|err| err.path.contains("checked")));
        assert!(errors.iter().any(|err| err.path.contains("range")));
    }

    #[test]
    fn remove_subtree_removes_children() {
        let mut doc = DesignDocument::new("Tree");
        let root = doc.window_node().map(|w| w.id).unwrap();
        let parent = doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Container,
            Some(root),
        ));
        let _child = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Label, Some(parent)));
        let removed = doc.remove_subtree(parent);
        assert_eq!(removed.len(), 2);
        assert!(doc.find_node(parent).is_none());
    }
}
