//! PropertyGrid typed property model (PG-001) — capability groups P1 and P2.
//!
//! A backend-agnostic, Rust-owned model for hierarchical typed properties:
//! stable [`PropertyId`]s, the portable value/editor vocabulary, categories
//! and nested children, expansion state, and categorized / category-free
//! projections. No widget, no backend method, and no editor rendering lives
//! here — the future `property-grid` facade (ADV-002 RFC, B-069) wraps this
//! model. See `docs/widget-expansion-roadmap.md` ("PropertyGrid typed
//! property model (PG-001, B-072)") for the design and evidence rules.

use std::collections::{BTreeSet, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::widgets::Color;

/// Stable identifier for one node in a [`PropertyModel`].
///
/// Ids are minted by the model, never reused, and stay valid across
/// expansion changes, projection modes, sibling removals, and serde round
/// trips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PropertyId(pub u64);

impl fmt::Display for PropertyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The portable property value set (capability group P1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropertyValue {
    /// Free-form single-line text.
    Text(String),
    /// Boolean state.
    Bool(bool),
    /// Signed integer.
    Int(i64),
    /// Unsigned integer.
    Uint(u64),
    /// Floating-point number (must be finite).
    Float(f64),
    /// One of a fixed option list; `selected` indexes `options`.
    Enum {
        /// Index of the selected option.
        selected: usize,
        /// Option labels, in display order.
        options: Vec<String>,
    },
    /// Any number of a fixed option list; `selected` holds sorted, unique
    /// indices into `options`.
    Flags {
        /// Sorted, unique indices of the selected options.
        selected: Vec<usize>,
        /// Option labels, in display order.
        options: Vec<String>,
    },
    /// RGB color (the shared [`Color`] type).
    Color(Color),
    /// ISO-8601 date text (`YYYY-MM-DD`).
    Date(String),
    /// Filesystem path text.
    Path(String),
    /// Editor-defined composite value, for example a range (`[Int, Int]`),
    /// a point (`[Float, Float]`), or a rectangle.
    Aggregate(Vec<PropertyValue>),
}

impl PropertyValue {
    /// Stable lowercase kind identifier used by diagnostics and errors.
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::Text(_) => "text",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Uint(_) => "uint",
            Self::Float(_) => "float",
            Self::Enum { .. } => "enum",
            Self::Flags { .. } => "flags",
            Self::Color(_) => "color",
            Self::Date(_) => "date",
            Self::Path(_) => "path",
            Self::Aggregate(_) => "aggregate",
        }
    }

    /// Whether this value can be edited by `editor`.
    ///
    /// Incompatible pairs are rejected at insertion and mutation time; a
    /// model never accepts a value its editor cannot represent.
    pub fn is_compatible(&self, editor: PropertyEditor) -> bool {
        matches!(
            (self, editor),
            (Self::Text(_), PropertyEditor::Text)
                | (Self::Bool(_), PropertyEditor::Checkbox)
                | (
                    Self::Int(_) | Self::Uint(_) | Self::Float(_),
                    PropertyEditor::Numeric
                )
                | (
                    Self::Int(_) | Self::Uint(_) | Self::Float(_),
                    PropertyEditor::Slider
                )
                | (
                    Self::Enum { .. } | Self::Flags { .. },
                    PropertyEditor::Choice
                )
                | (Self::Color(_), PropertyEditor::Color)
                | (Self::Date(_), PropertyEditor::Date)
                | (Self::Path(_), PropertyEditor::Path)
                | (Self::Aggregate(_), PropertyEditor::Composite)
        )
    }

    /// Checks the value's own invariants (indices, sorting, emptiness,
    /// finiteness). Runs on every insertion/mutation and from
    /// [`PropertyModel::validate`].
    pub fn validate(&self) -> PropertyResult<()> {
        match self {
            Self::Text(_) | Self::Bool(_) | Self::Int(_) | Self::Uint(_) | Self::Color(_) => Ok(()),
            Self::Float(value) => {
                if value.is_finite() {
                    Ok(())
                } else {
                    Err(PropertyError::InvalidValue {
                        kind: "float",
                        reason: "value must be finite",
                    })
                }
            }
            Self::Enum { selected, options } => {
                if options.is_empty() || *selected >= options.len() {
                    Err(PropertyError::InvalidValue {
                        kind: "enum",
                        reason: "selected index must be within the option list",
                    })
                } else {
                    Ok(())
                }
            }
            Self::Flags { selected, options } => {
                if options.is_empty() {
                    return Err(PropertyError::InvalidValue {
                        kind: "flags",
                        reason: "option list must not be empty",
                    });
                }
                if selected.windows(2).any(|pair| pair[0] >= pair[1]) {
                    return Err(PropertyError::InvalidValue {
                        kind: "flags",
                        reason: "selected indices must be sorted and unique",
                    });
                }
                if selected.iter().any(|index| *index >= options.len()) {
                    return Err(PropertyError::InvalidValue {
                        kind: "flags",
                        reason: "selected index must be within the option list",
                    });
                }
                Ok(())
            }
            Self::Date(text) => {
                if text.is_empty() {
                    Err(PropertyError::InvalidValue {
                        kind: "date",
                        reason: "date text must not be empty",
                    })
                } else {
                    Ok(())
                }
            }
            Self::Path(text) => {
                if text.is_empty() {
                    Err(PropertyError::InvalidValue {
                        kind: "path",
                        reason: "path text must not be empty",
                    })
                } else {
                    Ok(())
                }
            }
            Self::Aggregate(values) => {
                if values.is_empty() {
                    Err(PropertyError::InvalidValue {
                        kind: "aggregate",
                        reason: "aggregate must hold at least one value",
                    })
                } else {
                    values.iter().try_for_each(Self::validate)
                }
            }
        }
    }
}

/// Editor family compatible with a [`PropertyValue`] (capability groups P1/P3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropertyEditor {
    /// Single-line text editor.
    Text,
    /// Checkbox.
    Checkbox,
    /// Single-choice dropdown or radio list (`Enum`/`Flags` values).
    Choice,
    /// Numeric spinner/entry.
    Numeric,
    /// Slider.
    Slider,
    /// Color picker.
    Color,
    /// Date picker.
    Date,
    /// File/directory chooser.
    Path,
    /// Composite editor for `Aggregate` values.
    Composite,
}

impl PropertyEditor {
    /// Stable lowercase identifier used by diagnostics and errors.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Checkbox => "checkbox",
            Self::Choice => "choice",
            Self::Numeric => "numeric",
            Self::Slider => "slider",
            Self::Color => "color",
            Self::Date => "date",
            Self::Path => "path",
            Self::Composite => "composite",
        }
    }
}

/// What a node represents: a group row or an editable property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropertyNodeKind {
    /// Collapsible group row; carries no value.
    Category,
    /// Editable property with a value and an editor family.
    Property,
}

/// One node in a [`PropertyModel`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyNode {
    /// Stable identifier.
    pub id: PropertyId,
    /// Display label.
    pub label: String,
    /// Group row or editable property.
    pub kind: PropertyNodeKind,
    /// The value (properties only).
    pub value: Option<PropertyValue>,
    /// The editor family (properties only).
    pub editor: Option<PropertyEditor>,
    /// Parent node, `None` for roots.
    pub parent: Option<PropertyId>,
    /// Children in display order.
    pub children: Vec<PropertyId>,
}

/// How [`PropertyModel::rows`] projects the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ProjectionMode {
    /// Emit category group rows (the grouped inspector view).
    #[default]
    Categorized,
    /// Omit category rows; their children surface at the category's depth.
    CategoryFree,
}

/// One projected row produced by [`PropertyModel::rows`].
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyRow<'a> {
    /// Stable node id.
    pub id: PropertyId,
    /// Depth among the emitted rows (zero for top-level rows).
    pub depth: usize,
    /// Whether this row is a category group row.
    pub category: bool,
    /// Display label.
    pub label: &'a str,
    /// Value (properties only).
    pub value: Option<&'a PropertyValue>,
    /// Editor family (properties only).
    pub editor: Option<PropertyEditor>,
    /// Whether the node's children are currently shown.
    pub expanded: bool,
    /// Whether the node has children.
    pub has_children: bool,
}

/// Errors returned by the property model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyError {
    /// The referenced node does not exist.
    UnknownNode(PropertyId),
    /// A parent id was given that does not exist in the model.
    MissingParent(PropertyId),
    /// The same id appears more than once (only possible through a crafted
    /// deserialized document; the API mints unique ids).
    DuplicateId(PropertyId),
    /// A category was given a value (categories are group rows).
    CategoryHasNoValue(PropertyId),
    /// The value and editor cannot be paired.
    IncompatibleEditor {
        /// The editor family requested.
        editor: PropertyEditor,
        /// The value's kind identifier.
        value: &'static str,
    },
    /// The value violates its own invariants.
    InvalidValue {
        /// The value's kind identifier.
        kind: &'static str,
        /// Why the value is invalid.
        reason: &'static str,
    },
    /// The arena, parent links, and child lists do not agree.
    InconsistentStructure(&'static str),
}

impl fmt::Display for PropertyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode(id) => write!(f, "Property node not found: {id}"),
            Self::MissingParent(id) => write!(f, "Property parent not found: {id}"),
            Self::DuplicateId(id) => write!(f, "Duplicate property id: {id}"),
            Self::CategoryHasNoValue(id) => write!(f, "Property category {id} cannot hold a value"),
            Self::IncompatibleEditor { editor, value } => {
                write!(
                    f,
                    "Editor {} cannot edit a {} value",
                    editor.as_str(),
                    value
                )
            }
            Self::InvalidValue { kind, reason } => {
                write!(f, "Invalid {kind} value: {reason}")
            }
            Self::InconsistentStructure(reason) => {
                write!(f, "Inconsistent property model: {reason}")
            }
        }
    }
}

impl std::error::Error for PropertyError {}

/// Result type for property model operations.
pub type PropertyResult<T> = Result<T, PropertyError>;

/// Hierarchical typed property model (capability groups P1 and P2).
///
/// Construction is additive (`add_category` / `add_property`), removal is by
/// subtree, and every mutation validates value/editor compatibility. Default
/// expansion is expanded; collapse any node with `set_expanded(id, false)`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PropertyModel {
    nodes: Vec<PropertyNode>,
    roots: Vec<PropertyId>,
    next_id: u64,
    collapsed: BTreeSet<PropertyId>,
}

impl PropertyModel {
    /// Creates an empty model.
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            roots: Vec::new(),
            next_id: 1,
            collapsed: BTreeSet::new(),
        }
    }

    /// Number of nodes (categories and properties alike).
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the model holds no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Root ids in insertion order.
    pub fn roots(&self) -> &[PropertyId] {
        &self.roots
    }

    /// Looks a node up by id.
    pub fn get(&self, id: PropertyId) -> Option<&PropertyNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// The value of a property node, when present.
    pub fn value(&self, id: PropertyId) -> Option<&PropertyValue> {
        self.get(id).and_then(|node| node.value.as_ref())
    }

    /// Adds a category group row under `parent` (or at the root).
    pub fn add_category(
        &mut self,
        parent: Option<PropertyId>,
        label: impl Into<String>,
    ) -> PropertyResult<PropertyId> {
        self.insert(parent, label.into(), PropertyNodeKind::Category, None, None)
    }

    /// Adds an editable property under `parent` (or at the root).
    ///
    /// Rejects incompatible value/editor pairs and invalid values.
    pub fn add_property(
        &mut self,
        parent: Option<PropertyId>,
        label: impl Into<String>,
        editor: PropertyEditor,
        value: PropertyValue,
    ) -> PropertyResult<PropertyId> {
        if !value.is_compatible(editor) {
            return Err(PropertyError::IncompatibleEditor {
                editor,
                value: value.kind_name(),
            });
        }
        value.validate()?;
        self.insert(
            parent,
            label.into(),
            PropertyNodeKind::Property,
            Some(editor),
            Some(value),
        )
    }

    /// Replaces the value of a property node.
    ///
    /// Rejects categories, unknown ids, incompatible editors, and invalid
    /// values.
    pub fn set_value(&mut self, id: PropertyId, value: PropertyValue) -> PropertyResult<()> {
        let editor = {
            let node = self.get(id).ok_or(PropertyError::UnknownNode(id))?;
            if node.kind == PropertyNodeKind::Category {
                return Err(PropertyError::CategoryHasNoValue(id));
            }
            node.editor.ok_or(PropertyError::InconsistentStructure(
                "property is missing its editor",
            ))?
        };
        if !value.is_compatible(editor) {
            return Err(PropertyError::IncompatibleEditor {
                editor,
                value: value.kind_name(),
            });
        }
        value.validate()?;
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(PropertyError::UnknownNode(id))?;
        node.value = Some(value);
        Ok(())
    }

    /// Removes a node and its whole subtree.
    pub fn remove(&mut self, id: PropertyId) -> PropertyResult<()> {
        let Some(node) = self.get(id) else {
            return Err(PropertyError::UnknownNode(id));
        };
        let parent = node.parent;
        let mut doomed = Vec::new();
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            doomed.push(current);
            if let Some(node) = self.get(current) {
                stack.extend(node.children.iter().copied());
            }
        }
        match parent {
            Some(parent) => {
                if let Some(node) = self.nodes.iter_mut().find(|node| node.id == parent) {
                    node.children.retain(|child| *child != id);
                }
            }
            None => self.roots.retain(|root| *root != id),
        }
        self.nodes.retain(|node| !doomed.contains(&node.id));
        for id in &doomed {
            self.collapsed.remove(id);
        }
        Ok(())
    }

    /// Whether the node's children are currently shown (default: shown).
    pub fn is_expanded(&self, id: PropertyId) -> bool {
        !self.collapsed.contains(&id)
    }

    /// Sets the expansion state of a node.
    pub fn set_expanded(&mut self, id: PropertyId, expanded: bool) -> PropertyResult<()> {
        if self.get(id).is_none() {
            return Err(PropertyError::UnknownNode(id));
        }
        if expanded {
            self.collapsed.remove(&id);
        } else {
            self.collapsed.insert(id);
        }
        Ok(())
    }

    /// Projects the tree into display rows in document order.
    ///
    /// Collapsed subtrees are skipped in both modes; `CategoryFree` omits
    /// category rows and surfaces their children at the category's depth.
    pub fn rows(&self, mode: ProjectionMode) -> Vec<PropertyRow<'_>> {
        let mut rows = Vec::new();
        for root in &self.roots {
            self.push_rows(*root, 0, mode, &mut rows);
        }
        rows
    }

    fn push_rows<'a>(
        &'a self,
        id: PropertyId,
        depth: usize,
        mode: ProjectionMode,
        rows: &mut Vec<PropertyRow<'a>>,
    ) {
        let Some(node) = self.get(id) else {
            return;
        };
        let hidden_category =
            node.kind == PropertyNodeKind::Category && mode == ProjectionMode::CategoryFree;
        let child_depth = if hidden_category { depth } else { depth + 1 };
        if !hidden_category {
            rows.push(PropertyRow {
                id,
                depth,
                category: node.kind == PropertyNodeKind::Category,
                label: &node.label,
                value: node.value.as_ref(),
                editor: node.editor,
                expanded: self.is_expanded(id),
                has_children: !node.children.is_empty(),
            });
        }
        if self.is_expanded(id) {
            for child in &node.children {
                self.push_rows(*child, child_depth, mode, rows);
            }
        }
    }

    /// Verifies every structural and value invariant.
    ///
    /// This is the deserialization contract: duplicate ids, dangling
    /// parents, inconsistent child lists, unreachable nodes, cycles,
    /// category values, and invalid value/editor pairs are all rejected.
    pub fn validate(&self) -> PropertyResult<()> {
        let mut seen = HashSet::new();
        for node in &self.nodes {
            if !seen.insert(node.id) {
                return Err(PropertyError::DuplicateId(node.id));
            }
        }
        // Pass 1: every parent exists (or the node is a root), so a dangling
        // parent reports `MissingParent` before downstream link mismatches.
        for node in &self.nodes {
            match node.parent {
                Some(parent) => {
                    if self.get(parent).is_none() {
                        return Err(PropertyError::MissingParent(parent));
                    }
                }
                None => {
                    if !self.roots.contains(&node.id) {
                        return Err(PropertyError::InconsistentStructure(
                            "parentless node is not a root",
                        ));
                    }
                }
            }
        }
        // Pass 2: child lists agree, and every node's kind/value/editor
        // combination is legal.
        for node in &self.nodes {
            if let Some(parent) = node.parent {
                let parent_node = self
                    .get(parent)
                    .ok_or(PropertyError::MissingParent(parent))?;
                if !parent_node.children.contains(&node.id) {
                    return Err(PropertyError::InconsistentStructure(
                        "child is missing from its parent's children list",
                    ));
                }
            }
            for child in &node.children {
                let Some(child_node) = self.get(*child) else {
                    return Err(PropertyError::MissingParent(*child));
                };
                if child_node.parent != Some(node.id) {
                    return Err(PropertyError::InconsistentStructure(
                        "child does not point back to its parent",
                    ));
                }
            }
            match node.kind {
                PropertyNodeKind::Category => {
                    if node.value.is_some() || node.editor.is_some() {
                        return Err(PropertyError::CategoryHasNoValue(node.id));
                    }
                }
                PropertyNodeKind::Property => {
                    let (Some(value), Some(editor)) = (&node.value, node.editor) else {
                        return Err(PropertyError::InconsistentStructure(
                            "property is missing its value or editor",
                        ));
                    };
                    if !value.is_compatible(editor) {
                        return Err(PropertyError::IncompatibleEditor {
                            editor,
                            value: value.kind_name(),
                        });
                    }
                    value.validate()?;
                }
            }
        }
        for root in &self.roots {
            if self.get(*root).is_none() {
                return Err(PropertyError::MissingParent(*root));
            }
        }
        let mut reachable = HashSet::new();
        let mut stack = self.roots.clone();
        while let Some(id) = stack.pop() {
            if !reachable.insert(id) {
                return Err(PropertyError::InconsistentStructure(
                    "node reachable twice (cycle or duplicate child)",
                ));
            }
            if let Some(node) = self.get(id) {
                stack.extend(node.children.iter().copied());
            }
        }
        if reachable.len() != self.nodes.len() {
            return Err(PropertyError::InconsistentStructure(
                "orphan node is not reachable from any root",
            ));
        }
        Ok(())
    }

    fn insert(
        &mut self,
        parent: Option<PropertyId>,
        label: String,
        kind: PropertyNodeKind,
        editor: Option<PropertyEditor>,
        value: Option<PropertyValue>,
    ) -> PropertyResult<PropertyId> {
        if let Some(parent) = parent {
            if self.get(parent).is_none() {
                return Err(PropertyError::MissingParent(parent));
            }
        }
        let id = self.mint_id();
        self.nodes.push(PropertyNode {
            id,
            label,
            kind,
            value,
            editor,
            parent,
            children: Vec::new(),
        });
        match parent {
            Some(parent) => {
                if let Some(node) = self.nodes.iter_mut().find(|node| node.id == parent) {
                    node.children.push(id);
                }
            }
            None => self.roots.push(id),
        }
        Ok(id)
    }

    fn mint_id(&mut self) -> PropertyId {
        loop {
            let id = PropertyId(self.next_id);
            self.next_id = self.next_id.saturating_add(1);
            if self.get(id).is_none() {
                return id;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PropertyModel {
        let mut model = PropertyModel::new();
        let appearance = model.add_category(None, "Appearance").unwrap();
        model
            .add_property(
                Some(appearance),
                "Background",
                PropertyEditor::Color,
                PropertyValue::Color(Color::rgb(28, 105, 190)),
            )
            .unwrap();
        let layout = model.add_category(None, "Layout").unwrap();
        model
            .add_property(
                Some(layout),
                "Width",
                PropertyEditor::Numeric,
                PropertyValue::Int(320),
            )
            .unwrap();
        model
    }

    #[test]
    fn add_and_get_round_trip() {
        let model = sample();
        assert_eq!(model.len(), 4);
        assert_eq!(
            model.roots(),
            &[
                PropertyId(1), // Appearance
                PropertyId(3), // Layout
            ]
        );
        let appearance = model.get(PropertyId(1)).unwrap();
        assert_eq!(appearance.kind, PropertyNodeKind::Category);
        assert_eq!(appearance.children, vec![PropertyId(2)]);
        assert!(appearance.value.is_none());
        let background = model.get(PropertyId(2)).unwrap();
        assert_eq!(background.parent, Some(PropertyId(1)));
        assert_eq!(
            model.value(PropertyId(2)),
            Some(&PropertyValue::Color(Color::rgb(28, 105, 190)))
        );
        assert!(model.get(PropertyId(99)).is_none());
        model.validate().unwrap();
    }

    #[test]
    fn missing_parent_is_rejected() {
        let mut model = PropertyModel::new();
        assert_eq!(
            model.add_category(Some(PropertyId(41)), "Orphan"),
            Err(PropertyError::MissingParent(PropertyId(41)))
        );
        assert_eq!(
            model.add_property(
                Some(PropertyId(41)),
                "Orphan",
                PropertyEditor::Text,
                PropertyValue::Text("x".to_owned())
            ),
            Err(PropertyError::MissingParent(PropertyId(41)))
        );
        assert!(model.is_empty());
    }

    #[test]
    fn nested_properties_are_legal_under_properties() {
        let mut model = PropertyModel::new();
        let font = model
            .add_property(
                None,
                "Font",
                PropertyEditor::Composite,
                PropertyValue::Aggregate(vec![
                    PropertyValue::Text("Inter".to_owned()),
                    PropertyValue::Float(12.0),
                ]),
            )
            .unwrap();
        let size = model
            .add_property(
                Some(font),
                "Size",
                PropertyEditor::Numeric,
                PropertyValue::Float(12.0),
            )
            .unwrap();
        assert_eq!(model.get(size).unwrap().parent, Some(font));
        model.validate().unwrap();
    }

    #[test]
    fn ids_are_unique_and_survive_removal() {
        let mut model = PropertyModel::new();
        let first = model
            .add_property(
                None,
                "A",
                PropertyEditor::Text,
                PropertyValue::Text("a".to_owned()),
            )
            .unwrap();
        let second = model
            .add_property(
                None,
                "B",
                PropertyEditor::Text,
                PropertyValue::Text("b".to_owned()),
            )
            .unwrap();
        let third = model
            .add_property(
                None,
                "C",
                PropertyEditor::Text,
                PropertyValue::Text("c".to_owned()),
            )
            .unwrap();
        assert_ne!(first, second);
        assert_ne!(second, third);

        model.remove(second).unwrap();
        let remaining: Vec<PropertyId> = model
            .rows(ProjectionMode::Categorized)
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(remaining, vec![first, third]);

        // The removed id is never reused.
        let fourth = model
            .add_property(
                None,
                "D",
                PropertyEditor::Text,
                PropertyValue::Text("d".to_owned()),
            )
            .unwrap();
        assert_ne!(fourth, second);
        model.validate().unwrap();
    }

    #[test]
    fn remove_drops_the_whole_subtree() {
        let mut model = sample();
        let appearance = PropertyId(1);
        model.remove(appearance).unwrap();
        assert!(model.get(appearance).is_none());
        assert!(
            model.get(PropertyId(2)).is_none(),
            "child removed with parent"
        );
        assert_eq!(model.roots(), &[PropertyId(3)]);
        assert_eq!(
            model.remove(PropertyId(77)),
            Err(PropertyError::UnknownNode(PropertyId(77)))
        );
        model.validate().unwrap();
    }

    #[test]
    fn incompatible_value_editor_pairs_are_rejected() {
        let mut model = sample();
        assert_eq!(
            model.add_property(
                None,
                "Broken",
                PropertyEditor::Text,
                PropertyValue::Bool(true)
            ),
            Err(PropertyError::IncompatibleEditor {
                editor: PropertyEditor::Text,
                value: "bool",
            })
        );
        let background = PropertyId(2);
        assert_eq!(
            model.set_value(background, PropertyValue::Text("blue".to_owned())),
            Err(PropertyError::IncompatibleEditor {
                editor: PropertyEditor::Color,
                value: "text",
            })
        );
        // The failed mutation leaves the stored value untouched.
        assert_eq!(
            model.value(background),
            Some(&PropertyValue::Color(Color::rgb(28, 105, 190)))
        );
        model.validate().unwrap();
    }

    #[test]
    fn category_values_are_rejected() {
        let mut model = sample();
        let layout = PropertyId(3);
        assert_eq!(
            model.set_value(layout, PropertyValue::Int(1)),
            Err(PropertyError::CategoryHasNoValue(layout))
        );
    }

    #[test]
    fn value_invariants_are_enforced() {
        let mut model = PropertyModel::new();
        let cases = [
            PropertyValue::Enum {
                selected: 2,
                options: vec!["a".to_owned(), "b".to_owned()],
            },
            PropertyValue::Flags {
                selected: vec![1, 0],
                options: vec!["a".to_owned(), "b".to_owned()],
            },
            PropertyValue::Flags {
                selected: vec![3],
                options: vec!["a".to_owned(), "b".to_owned()],
            },
            PropertyValue::Float(f64::NAN),
            PropertyValue::Date(String::new()),
            PropertyValue::Path(String::new()),
            PropertyValue::Aggregate(Vec::new()),
        ];
        for value in cases {
            let kind = value.kind_name();
            let editor = match value {
                PropertyValue::Enum { .. } | PropertyValue::Flags { .. } => PropertyEditor::Choice,
                PropertyValue::Float(_) => PropertyEditor::Numeric,
                PropertyValue::Date(_) => PropertyEditor::Date,
                PropertyValue::Path(_) => PropertyEditor::Path,
                _ => PropertyEditor::Composite,
            };
            let error = model
                .add_property(None, "Bad", editor, value)
                .expect_err("invalid value rejected");
            assert!(
                matches!(error, PropertyError::InvalidValue { kind: k, .. } if k == kind),
                "unexpected error for {kind}: {error:?}"
            );
        }
        assert!(model.is_empty());
        model.validate().unwrap();
    }

    #[test]
    fn expansion_defaults_to_expanded_and_toggles() {
        let mut model = sample();
        let appearance = PropertyId(1);
        assert!(model.is_expanded(appearance));
        model.set_expanded(appearance, false).unwrap();
        assert!(!model.is_expanded(appearance));
        let ids: Vec<PropertyId> = model
            .rows(ProjectionMode::Categorized)
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(ids, vec![appearance, PropertyId(3), PropertyId(4)]);
        model.set_expanded(appearance, true).unwrap();
        let ids: Vec<PropertyId> = model
            .rows(ProjectionMode::Categorized)
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(
            ids,
            vec![PropertyId(1), PropertyId(2), PropertyId(3), PropertyId(4)]
        );
        assert_eq!(
            model.set_expanded(PropertyId(88), true),
            Err(PropertyError::UnknownNode(PropertyId(88)))
        );
    }

    #[test]
    fn category_free_projection_drops_group_rows() {
        let mut model = sample();
        let rows = model.rows(ProjectionMode::CategoryFree);
        let ids: Vec<PropertyId> = rows.iter().map(|row| row.id).collect();
        assert_eq!(ids, vec![PropertyId(2), PropertyId(4)]);
        assert!(rows.iter().all(|row| !row.category));
        assert!(
            rows.iter().all(|row| row.depth == 0),
            "categories drop out of the depth chain"
        );
        assert_eq!(rows[0].label, "Background");
        assert_eq!(
            rows[0].value,
            Some(&PropertyValue::Color(Color::rgb(28, 105, 190)))
        );

        let categorized = model.rows(ProjectionMode::Categorized);
        assert_eq!(categorized.len(), 4);
        assert_eq!(categorized[1].depth, 1);

        // Ids are stable across projection modes.
        model.set_expanded(PropertyId(1), false).unwrap();
        let collapsed: Vec<PropertyId> = model
            .rows(ProjectionMode::CategoryFree)
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(
            collapsed,
            vec![PropertyId(4)],
            "collapsed subtrees stay hidden"
        );
    }

    #[test]
    fn nested_collapse_hides_only_that_subtree() {
        let mut model = PropertyModel::new();
        let group = model.add_category(None, "Group").unwrap();
        let child = model
            .add_property(
                Some(group),
                "Child",
                PropertyEditor::Text,
                PropertyValue::Text("c".to_owned()),
            )
            .unwrap();
        let grandchild = model
            .add_property(
                Some(child),
                "Grandchild",
                PropertyEditor::Text,
                PropertyValue::Text("g".to_owned()),
            )
            .unwrap();
        model.set_expanded(child, false).unwrap();
        let ids: Vec<PropertyId> = model
            .rows(ProjectionMode::Categorized)
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(ids, vec![group, child]);
        model.set_expanded(child, true).unwrap();
        let ids: Vec<PropertyId> = model
            .rows(ProjectionMode::Categorized)
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(ids, vec![group, child, grandchild]);
        assert!(
            model.get(grandchild).is_some(),
            "collapse never removes nodes"
        );
    }

    #[test]
    fn serde_round_trip_preserves_the_model() {
        let mut model = sample();
        model.set_expanded(PropertyId(3), false).unwrap();
        let json = serde_json::to_string(&model).unwrap();
        let parsed: PropertyModel = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, model);
        parsed.validate().unwrap();
        assert_eq!(
            parsed.rows(ProjectionMode::Categorized),
            model.rows(ProjectionMode::Categorized)
        );
    }

    #[test]
    fn fixture_document_validates_and_projects() {
        let fixture = r#"{
            "nodes": [
                {"id": 1, "label": "Flags", "kind": "Category", "value": null, "editor": null, "parent": null, "children": [2]},
                {"id": 2, "label": "Options", "kind": "Property", "value": {"Flags": {"selected": [0, 2], "options": ["bold", "italic", "underline"]}}, "editor": "Choice", "parent": 1, "children": []}
            ],
            "roots": [1],
            "next_id": 3,
            "collapsed": []
        }"#;
        let model: PropertyModel = serde_json::from_str(fixture).unwrap();
        model.validate().unwrap();
        assert_eq!(model.len(), 2);
        assert_eq!(
            model.value(PropertyId(2)),
            Some(&PropertyValue::Flags {
                selected: vec![0, 2],
                options: vec![
                    "bold".to_owned(),
                    "italic".to_owned(),
                    "underline".to_owned()
                ],
            })
        );
        let rows = model.rows(ProjectionMode::CategoryFree);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, PropertyId(2));
    }

    #[test]
    fn crafted_duplicate_ids_are_rejected() {
        let model = sample();
        let mut json: serde_json::Value = serde_json::to_value(&model).unwrap();
        let nodes = json.get_mut("nodes").unwrap().as_array_mut().unwrap();
        nodes[1]["id"] = serde_json::json!(1);
        let crafted: PropertyModel = serde_json::from_value(json).unwrap();
        assert_eq!(
            crafted.validate(),
            Err(PropertyError::DuplicateId(PropertyId(1)))
        );
    }

    #[test]
    fn crafted_dangling_parent_is_rejected() {
        let model = sample();
        let mut json: serde_json::Value = serde_json::to_value(&model).unwrap();
        let nodes = json.get_mut("nodes").unwrap().as_array_mut().unwrap();
        nodes[1]["parent"] = serde_json::json!(999);
        let crafted: PropertyModel = serde_json::from_value(json).unwrap();
        assert_eq!(
            crafted.validate(),
            Err(PropertyError::MissingParent(PropertyId(999)))
        );
    }

    #[test]
    fn crafted_value_editor_mismatch_is_rejected() {
        let model = sample();
        let mut json: serde_json::Value = serde_json::to_value(&model).unwrap();
        let nodes = json.get_mut("nodes").unwrap().as_array_mut().unwrap();
        nodes[1]["value"] = serde_json::json!({"Text": "not a color"});
        let crafted: PropertyModel = serde_json::from_value(json).unwrap();
        assert_eq!(
            crafted.validate(),
            Err(PropertyError::IncompatibleEditor {
                editor: PropertyEditor::Color,
                value: "text",
            })
        );
    }
}
