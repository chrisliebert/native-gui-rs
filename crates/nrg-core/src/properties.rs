//! PropertyGrid typed property model (PG-001/PG-002) — capability groups
//! P1, P2, P4, and P5.
//!
//! A backend-agnostic, Rust-owned model for hierarchical typed properties:
//! stable [`PropertyId`]s, the portable value/editor vocabulary, categories
//! and nested children, expansion state, and categorized / category-free
//! projections (PG-001), plus the mutation/lookup surface, the staged
//! [`PropertyEvent::Changing`] veto protocol with default-deny answers, the
//! ordered [`PropertyEvent`] log, and per-node dirty/validation state
//! (PG-002). No widget, no backend method, and no editor rendering lives
//! here — the future `property-grid` facade (ADV-002 RFC, B-069) wraps this
//! model. See `docs/widget-expansion-roadmap.md` ("PropertyGrid typed
//! property model (PG-001, B-072)" and its PG-002 paragraphs) for the design
//! and evidence rules.
//!
//! # Edit paths
//!
//! [`PropertyModel::set_value`] is the programmatic path: it applies
//! immediately, is blocked only by `read_only`, emits exactly one
//! [`PropertyEvent::Changed`] per real value change, and emits nothing (and
//! marks nothing dirty) for a no-op set. The user-edit path is two-phase:
//! [`PropertyModel::request_change`] stages a [`PendingChange`] and emits
//! [`PropertyEvent::Changing`]; exactly one of [`PropertyModel::commit_change`]
//! (applies, emits `Changed`) or a denial
//! ([`PropertyModel::deny_change`], [`PropertyModel::timeout_change`],
//! [`PropertyModel::resolve_change`], supersede, or withdrawal) follows, and
//! a denied proposal never touches the stored value.

use std::collections::{BTreeSet, HashSet};
use std::fmt;


use crate::widgets::Color;

/// Stable identifier for one node in a [`PropertyModel`].
///
/// Ids are minted by the model, never reused, and stay valid across
/// expansion changes, projection modes, sibling removals, and serde round
/// trips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PropertyId(pub u64);

impl fmt::Display for PropertyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The portable property value set (capability group P1).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PropertyNodeKind {
    /// Collapsible group row; carries no value.
    Category,
    /// Editable property with a value and an editor family.
    Property,
}

/// One node in a [`PropertyModel`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    /// Whether the node accepts user edits (default true). The programmatic
    /// [`PropertyModel::set_value`] path still applies to disabled nodes.
    #[cfg_attr(feature = "serde", serde(default = "default_enabled"))]
    pub enabled: bool,
    /// Whether the node and its subtree are omitted from projections
    /// (default false).
    #[cfg_attr(feature = "serde", serde(default))]
    pub hidden: bool,
    /// Whether both edit paths reject value changes (default false).
    #[cfg_attr(feature = "serde", serde(default))]
    pub read_only: bool,
    /// Dirty marker set by a real value change; cleared by the application
    /// through [`PropertyModel::clear_modified`].
    #[cfg_attr(feature = "serde", serde(default))]
    pub modified: bool,
    /// Application-facing validation message (`None` when the value is
    /// considered valid).
    #[cfg_attr(feature = "serde", serde(default))]
    pub validation: Option<String>,
}

/// Serde default for [`PropertyNode::enabled`].
#[cfg_attr(not(feature = "serde"), allow(dead_code))]
const fn default_enabled() -> bool {
    true
}

/// How [`PropertyModel::rows`] projects the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    /// Whether the row accepts user edits (disabled rows stay visible).
    pub enabled: bool,
    /// Whether both edit paths reject value changes for this row.
    pub read_only: bool,
    /// Whether the row carries unsaved changes.
    pub modified: bool,
    /// Whether this row is the model's current selection.
    pub selected: bool,
    /// Application-facing validation message, when set.
    pub validation: Option<&'a str>,
}

/// One-shot handle for a staged [`PropertyModel::request_change`] decision
/// (PG-002/P5).
///
/// The model mints the token, the application answers it exactly once, and an
/// unanswered, superseded, or withdrawn token can never apply the change —
/// the same default-deny shape as the ADV-002
/// [`DecisionToken`](crate::advanced::DecisionToken) vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChangeToken(pub u64);

impl fmt::Display for ChangeToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Why a staged change was discarded (PG-002/P5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DenialReason {
    /// The application vetoed the edit ([`PropertyModel::deny_change`]).
    Vetoed,
    /// The decision timed out ([`PropertyModel::timeout_change`]).
    TimedOut,
    /// No explicit decision was given ([`PropertyModel::resolve_change`]).
    DefaultDenied,
    /// A newer [`PropertyModel::request_change`] replaced this one.
    Superseded,
    /// The node was removed (or the model cleared) while staged.
    Withdrawn,
}

impl DenialReason {
    /// Stable lowercase identifier used by diagnostics and tests.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vetoed => "vetoed",
            Self::TimedOut => "timed_out",
            Self::DefaultDenied => "default_denied",
            Self::Superseded => "superseded",
            Self::Withdrawn => "withdrawn",
        }
    }
}

/// A staged user edit awaiting a one-shot decision (PG-002/P5).
///
/// Nothing has been applied while a change is pending: `previous` is still
/// the stored value, so a denial is a pure rollback that emits no `Changed`
/// event.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingChange {
    /// One-shot decision handle.
    pub token: ChangeToken,
    /// The property being edited.
    pub id: PropertyId,
    /// The value still stored (the rollback target).
    pub previous: PropertyValue,
    /// The value a commit would install.
    pub proposed: PropertyValue,
}

/// One ordered model event (PG-002/P5).
///
/// Events are appended in the exact order transitions happen and are drained
/// with [`PropertyModel::drain_events`]; rejected operations emit nothing at
/// all, so a typed error is always the only signal for a rejected edit.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyEvent {
    /// A node was appended or inserted.
    Added {
        /// The new node.
        id: PropertyId,
    },
    /// A subtree was removed: the root first, then descendants in display
    /// order.
    Removed {
        /// Every removed id, root first.
        ids: Vec<PropertyId>,
    },
    /// [`PropertyModel::clear`] dropped every node.
    Cleared {
        /// How many nodes were removed.
        removed: usize,
    },
    /// A user edit was staged and awaits a decision; nothing changed yet.
    Changing {
        /// One-shot decision handle.
        token: ChangeToken,
        /// The property being edited.
        id: PropertyId,
        /// The value still stored.
        previous: PropertyValue,
        /// The value a commit would install.
        proposed: PropertyValue,
    },
    /// A value change was applied (programmatic path or committed edit).
    Changed {
        /// The property that changed.
        id: PropertyId,
        /// The value before the change.
        previous: PropertyValue,
        /// The value after the change.
        current: PropertyValue,
    },
    /// A staged change was discarded instead of applied.
    ChangeDenied {
        /// The token that was answered.
        token: ChangeToken,
        /// The property the edit targeted.
        id: PropertyId,
        /// Why the edit was discarded.
        reason: DenialReason,
    },
    /// The single selection moved (`current: None` clears it).
    SelectionChanged {
        /// The previous selection.
        previous: Option<PropertyId>,
        /// The new selection.
        current: Option<PropertyId>,
    },
    /// [`PropertyModel::activate`] fired (programmatic double-click/Enter).
    Activated {
        /// The activated node.
        id: PropertyId,
    },
    /// A node expanded or collapsed.
    ExpansionChanged {
        /// The node whose expansion state changed.
        id: PropertyId,
        /// The new expansion state.
        expanded: bool,
    },
    /// The validation message of a node changed.
    ValidationChanged {
        /// The affected node.
        id: PropertyId,
        /// The new message (`None` clears the error state).
        message: Option<String>,
    },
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
    /// A read-only node rejected a value change.
    ReadOnly(PropertyId),
    /// A disabled node rejected a user edit.
    Disabled(PropertyId),
    /// A hidden node rejected an edit, selection, or reveal attempt.
    Hidden(PropertyId),
    /// The change token is unknown, already decided, or stale.
    StaleChange(ChangeToken),
    /// An insertion index is past the end of the sibling list.
    InvalidIndex {
        /// The requested index.
        index: usize,
        /// The current sibling count.
        len: usize,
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
            Self::ReadOnly(id) => write!(f, "Property {id} is read-only"),
            Self::Disabled(id) => write!(f, "Property {id} is disabled"),
            Self::Hidden(id) => write!(f, "Property {id} is hidden"),
            Self::StaleChange(token) => write!(f, "Property change token {token} is stale"),
            Self::InvalidIndex { index, len } => {
                write!(
                    f,
                    "Insertion index {index} is out of range (siblings: {len})"
                )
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

/// Hierarchical typed property model (capability groups P1, P2, P4, P5).
///
/// Construction is additive (`add_category` / `add_property` /
/// `insert_property`), removal is by subtree, and every mutation validates
/// value/editor compatibility. Default expansion is expanded; collapse any
/// node with `set_expanded(id, false)`. Value edits take either the
/// programmatic path (`set_value`) or the vetoable user path
/// (`request_change` → `commit_change`/denial); every transition is recorded
/// in the ordered [`PropertyModel::events`] log.
///
/// Equality compares durable state (arena, roots, id counter, collapse set,
/// selection); the transient event log and any pending change are excluded.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PropertyModel {
    nodes: Vec<PropertyNode>,
    roots: Vec<PropertyId>,
    next_id: u64,
    collapsed: BTreeSet<PropertyId>,
    /// Single stable-id selection (persisted).
    #[cfg_attr(feature = "serde", serde(default))]
    selected: Option<PropertyId>,
    /// Ordered event log; transient and never persisted.
    #[cfg_attr(feature = "serde", serde(skip))]
    events: Vec<PropertyEvent>,
    /// The staged user edit, when one is awaiting a decision.
    #[cfg_attr(feature = "serde", serde(skip))]
    pending: Option<PendingChange>,
    /// Counter for [`ChangeToken`]s; transient and never reused.
    #[cfg_attr(feature = "serde", serde(skip))]
    next_change_token: u64,
}

impl PartialEq for PropertyModel {
    fn eq(&self, other: &Self) -> bool {
        self.nodes == other.nodes
            && self.roots == other.roots
            && self.next_id == other.next_id
            && self.collapsed == other.collapsed
            && self.selected == other.selected
    }
}

impl PropertyModel {
    /// Creates an empty model.
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            roots: Vec::new(),
            next_id: 1,
            collapsed: BTreeSet::new(),
            selected: None,
            events: Vec::new(),
            pending: None,
            next_change_token: 1,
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
        let index = self.sibling_count(parent)?;
        self.insert(
            parent,
            index,
            label.into(),
            PropertyNodeKind::Category,
            None,
            None,
        )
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
        let index = self.sibling_count(parent)?;
        self.insert_property(parent, index, label, editor, value)
    }

    /// Inserts an editable property at `index` among the siblings of
    /// `parent` (or among the roots).
    ///
    /// Appends when `index` equals the sibling count; larger indices are the
    /// typed `InvalidIndex`. Rejects incompatible value/editor pairs and
    /// invalid values without mutating the model.
    pub fn insert_property(
        &mut self,
        parent: Option<PropertyId>,
        index: usize,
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
            index,
            label.into(),
            PropertyNodeKind::Property,
            Some(editor),
            Some(value),
        )
    }

    /// Drops every node, resolving dependent state first: a staged change is
    /// withdrawn, a selection is cleared, and the collapse set resets.
    ///
    /// `next_id` never rewinds, so cleared ids are never reused. Returns how
    /// many nodes were removed; `Cleared` is emitted only for a non-empty
    /// model.
    pub fn clear(&mut self) -> usize {
        let removed = self.nodes.len();
        self.withdraw_pending_for_subtree(None);
        self.set_selection_internal(None);
        self.nodes.clear();
        self.roots.clear();
        self.collapsed.clear();
        if removed > 0 {
            self.events.push(PropertyEvent::Cleared { removed });
        }
        removed
    }

    /// The model's single selection, when one is set.
    pub fn selected(&self) -> Option<PropertyId> {
        self.selected
    }

    /// Moves the selection; `None` clears it.
    ///
    /// Unknown ids are `UnknownNode` and hidden nodes — or nodes under a
    /// hidden ancestor — are `Hidden`; an unchanged selection emits nothing.
    pub fn set_selected(&mut self, id: Option<PropertyId>) -> PropertyResult<()> {
        if let Some(id) = id {
            if self.get(id).is_none() {
                return Err(PropertyError::UnknownNode(id));
            }
            if let Some(hidden) = self.hidden_hint(id) {
                return Err(PropertyError::Hidden(hidden));
            }
        }
        self.set_selection_internal(id);
        Ok(())
    }

    /// Fires the programmatic activation signal (double-click / Enter on the
    /// chosen row). Hidden nodes — or nodes under a hidden ancestor — are
    /// `Hidden`, disabled nodes `Disabled`, unknown ids `UnknownNode`.
    pub fn activate(&mut self, id: PropertyId) -> PropertyResult<()> {
        if self.get(id).is_none() {
            return Err(PropertyError::UnknownNode(id));
        }
        if let Some(hidden) = self.hidden_hint(id) {
            return Err(PropertyError::Hidden(hidden));
        }
        if !self.is_enabled(id) {
            return Err(PropertyError::Disabled(id));
        }
        self.events.push(PropertyEvent::Activated { id });
        Ok(())
    }

    /// Whether the node accepts user edits (unknown ids read as enabled).
    pub fn is_enabled(&self, id: PropertyId) -> bool {
        self.get(id).map(|node| node.enabled).unwrap_or(true)
    }

    /// Enables or disables user edits on a node. Disabling resolves a
    /// staged change on that node as `Withdrawn`.
    pub fn set_enabled(&mut self, id: PropertyId, enabled: bool) -> PropertyResult<()> {
        if !enabled {
            self.withdraw_pending_for(id);
        }
        self.node_mut(id)?.enabled = enabled;
        Ok(())
    }

    /// Whether the node is hidden from projections (unknown ids read as
    /// visible).
    pub fn is_hidden(&self, id: PropertyId) -> bool {
        self.get(id).map(|node| node.hidden).unwrap_or(false)
    }

    /// Hides or reveals a node and its subtree. Hiding clears a selection
    /// inside the subtree and resolves a staged change there as `Withdrawn`.
    pub fn set_hidden(&mut self, id: PropertyId, hidden: bool) -> PropertyResult<()> {
        if hidden {
            self.withdraw_pending_for_subtree(Some(id));
            if let Some(selected) = self.selected {
                if self.subtree_contains(id, selected) {
                    self.set_selection_internal(None);
                }
            }
        }
        self.node_mut(id)?.hidden = hidden;
        Ok(())
    }

    /// Whether both edit paths reject value changes (unknown ids read as
    /// editable).
    pub fn is_read_only(&self, id: PropertyId) -> bool {
        self.get(id).map(|node| node.read_only).unwrap_or(false)
    }

    /// Marks a node read-only (or editable again). Marking read-only
    /// resolves a staged change on that node as `Withdrawn`. Read-only is
    /// editability state, so setting the flag itself is never blocked.
    pub fn set_read_only(&mut self, id: PropertyId, read_only: bool) -> PropertyResult<()> {
        if read_only {
            self.withdraw_pending_for(id);
        }
        self.node_mut(id)?.read_only = read_only;
        Ok(())
    }

    /// Expands every ancestor of `id` (root-most first) so its row can
    /// appear in a projection.
    ///
    /// Emits one `ExpansionChanged` per ancestor that actually expands. A
    /// node hidden itself — or under a hidden ancestor — is the typed
    /// `Hidden` error, which names the hidden node.
    pub fn ensure_visible(&mut self, id: PropertyId) -> PropertyResult<()> {
        if self.get(id).is_none() {
            return Err(PropertyError::UnknownNode(id));
        }
        if let Some(hidden) = self.hidden_hint(id) {
            return Err(PropertyError::Hidden(hidden));
        }
        let mut ancestors = Vec::new();
        let mut current = self.get(id).and_then(|node| node.parent);
        while let Some(parent) = current {
            ancestors.push(parent);
            current = self.get(parent).and_then(|node| node.parent);
        }
        ancestors.reverse();
        for ancestor in ancestors {
            if !self.is_expanded(ancestor) {
                self.set_expanded(ancestor, true)?;
            }
        }
        Ok(())
    }

    /// The application-facing validation message for a node, when set.
    pub fn validation(&self, id: PropertyId) -> Option<&str> {
        self.get(id).and_then(|node| node.validation.as_deref())
    }

    /// Sets or clears ([`None`]) the validation message of a node.
    ///
    /// Emits `ValidationChanged` only when the message actually changes; an
    /// unchanged message emits nothing.
    pub fn set_validation(
        &mut self,
        id: PropertyId,
        message: Option<String>,
    ) -> PropertyResult<()> {
        if self.get(id).is_none() {
            return Err(PropertyError::UnknownNode(id));
        }
        if self.validation(id).map(str::to_owned) == message {
            return Ok(());
        }
        self.node_mut(id)?.validation = message.clone();
        self.events
            .push(PropertyEvent::ValidationChanged { id, message });
        Ok(())
    }

    /// Whether the node carries unsaved changes (unknown ids read as
    /// unmodified).
    pub fn is_modified(&self, id: PropertyId) -> bool {
        self.get(id).map(|node| node.modified).unwrap_or(false)
    }

    /// How many nodes carry unsaved changes.
    pub fn modified_count(&self) -> usize {
        self.nodes.iter().filter(|node| node.modified).count()
    }

    /// Clears the dirty marker of one node.
    pub fn clear_modified(&mut self, id: PropertyId) -> PropertyResult<()> {
        self.node_mut(id)?.modified = false;
        Ok(())
    }

    /// Clears every dirty marker and reports how many were set.
    pub fn clear_all_modified(&mut self) -> usize {
        let mut cleared = 0;
        for node in &mut self.nodes {
            if node.modified {
                node.modified = false;
                cleared += 1;
            }
        }
        cleared
    }

    /// Stages a user edit and returns its one-shot [`ChangeToken`].
    ///
    /// Applies the user-path gates (hidden — the node itself or an ancestor,
    /// then disabled, then read-only), the category guard, and the
    /// compatibility/value invariants; a rejection mutates nothing and emits
    /// nothing. On success the proposal is staged, `Changing` is emitted, and
    /// exactly one decision must follow. A request staged while another is
    /// pending resolves the first as `Superseded`.
    pub fn request_change(
        &mut self,
        id: PropertyId,
        proposed: PropertyValue,
    ) -> PropertyResult<ChangeToken> {
        if self.get(id).is_none() {
            return Err(PropertyError::UnknownNode(id));
        }
        if let Some(hidden) = self.hidden_hint(id) {
            return Err(PropertyError::Hidden(hidden));
        }
        let (editor, previous) = {
            let node = self.get(id).ok_or(PropertyError::UnknownNode(id))?;
            if node.kind == PropertyNodeKind::Category {
                return Err(PropertyError::CategoryHasNoValue(id));
            }
            if !node.enabled {
                return Err(PropertyError::Disabled(id));
            }
            if node.read_only {
                return Err(PropertyError::ReadOnly(id));
            }
            let editor = node.editor.ok_or(PropertyError::InconsistentStructure(
                "property is missing its editor",
            ))?;
            let previous = node
                .value
                .clone()
                .ok_or(PropertyError::InconsistentStructure(
                    "property is missing its value",
                ))?;
            (editor, previous)
        };
        if !proposed.is_compatible(editor) {
            return Err(PropertyError::IncompatibleEditor {
                editor,
                value: proposed.kind_name(),
            });
        }
        proposed.validate()?;
        if let Some(pending) = self.pending.take() {
            self.events.push(PropertyEvent::ChangeDenied {
                token: pending.token,
                id: pending.id,
                reason: DenialReason::Superseded,
            });
        }
        let token = ChangeToken(self.next_change_token);
        self.next_change_token = self.next_change_token.saturating_add(1);
        self.pending = Some(PendingChange {
            token,
            id,
            previous: previous.clone(),
            proposed: proposed.clone(),
        });
        self.events.push(PropertyEvent::Changing {
            token,
            id,
            previous,
            proposed,
        });
        Ok(token)
    }

    /// The staged change, when one awaits a decision.
    pub fn pending_change(&self) -> Option<&PendingChange> {
        self.pending.as_ref()
    }

    /// Applies a staged change (the `Changing` → `Changed` path).
    ///
    /// A commit whose value already equals the stored value emits nothing;
    /// replaying a decided or unknown token is `StaleChange`.
    pub fn commit_change(&mut self, token: ChangeToken) -> PropertyResult<()> {
        let pending = self.take_pending(token)?;
        let changed = {
            let node = self
                .nodes
                .iter_mut()
                .find(|node| node.id == pending.id)
                .ok_or(PropertyError::UnknownNode(pending.id))?;
            if node.value.as_ref() == Some(&pending.proposed) {
                false
            } else {
                node.value = Some(pending.proposed.clone());
                node.modified = true;
                true
            }
        };
        if changed {
            self.events.push(PropertyEvent::Changed {
                id: pending.id,
                previous: pending.previous,
                current: pending.proposed,
            });
        }
        Ok(())
    }

    /// Vetoes a staged change; the stored value is untouched.
    pub fn deny_change(&mut self, token: ChangeToken) -> PropertyResult<()> {
        self.deny_pending(token, DenialReason::Vetoed)
    }

    /// Resolves a staged change as timed out (default deny).
    pub fn timeout_change(&mut self, token: ChangeToken) -> PropertyResult<()> {
        self.deny_pending(token, DenialReason::TimedOut)
    }

    /// Resolves a staged change with no explicit answer (default deny).
    pub fn resolve_change(&mut self, token: ChangeToken) -> PropertyResult<()> {
        self.deny_pending(token, DenialReason::DefaultDenied)
    }

    /// The ordered event log (oldest first).
    pub fn events(&self) -> &[PropertyEvent] {
        &self.events
    }

    /// Takes every recorded event, leaving the log empty.
    pub fn drain_events(&mut self) -> Vec<PropertyEvent> {
        std::mem::take(&mut self.events)
    }

    /// Discards the recorded events without returning them.
    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    /// Replaces the value of a property node — the documented programmatic
    /// edit path.
    ///
    /// Applies immediately and is blocked only by `read_only` (typed
    /// `ReadOnly`); categories, unknown ids, incompatible editors, and
    /// invalid values are rejected without mutation. Exactly one `Changed`
    /// event is emitted per real value change and the node is marked
    /// `modified`; a no-op set emits nothing and marks nothing.
    pub fn set_value(&mut self, id: PropertyId, value: PropertyValue) -> PropertyResult<()> {
        let (editor, read_only, previous) = {
            let node = self.get(id).ok_or(PropertyError::UnknownNode(id))?;
            if node.kind == PropertyNodeKind::Category {
                return Err(PropertyError::CategoryHasNoValue(id));
            }
            let editor = node.editor.ok_or(PropertyError::InconsistentStructure(
                "property is missing its editor",
            ))?;
            let previous = node
                .value
                .clone()
                .ok_or(PropertyError::InconsistentStructure(
                    "property is missing its value",
                ))?;
            (editor, node.read_only, previous)
        };
        if read_only {
            return Err(PropertyError::ReadOnly(id));
        }
        if !value.is_compatible(editor) {
            return Err(PropertyError::IncompatibleEditor {
                editor,
                value: value.kind_name(),
            });
        }
        value.validate()?;
        if previous == value {
            return Ok(());
        }
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(PropertyError::UnknownNode(id))?;
        node.value = Some(value.clone());
        node.modified = true;
        self.events.push(PropertyEvent::Changed {
            id,
            previous,
            current: value,
        });
        Ok(())
    }

    /// Removes a node and its whole subtree.
    ///
    /// Dependent state resolves before the structural event: a staged change
    /// under the subtree is `Withdrawn`, a selection inside it is cleared
    /// (`SelectionChanged`), and one `Removed` event then lists every removed
    /// id, root first.
    pub fn remove(&mut self, id: PropertyId) -> PropertyResult<()> {
        let Some(node) = self.get(id) else {
            return Err(PropertyError::UnknownNode(id));
        };
        let parent = node.parent;
        // Pre-order: the root first, then each child's subtree in display order.
        let mut doomed = Vec::new();
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            doomed.push(current);
            if let Some(node) = self.get(current) {
                for child in node.children.iter().rev() {
                    stack.push(*child);
                }
            }
        }
        self.withdraw_pending_for_subtree(Some(id));
        if let Some(selected) = self.selected {
            if doomed.contains(&selected) {
                self.set_selection_internal(None);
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
        self.events.push(PropertyEvent::Removed { ids: doomed });
        Ok(())
    }

    /// Whether the node's children are currently shown (default: shown).
    pub fn is_expanded(&self, id: PropertyId) -> bool {
        !self.collapsed.contains(&id)
    }

    /// Sets the expansion state of a node.
    ///
    /// Emits `ExpansionChanged` only when the state actually changes.
    pub fn set_expanded(&mut self, id: PropertyId, expanded: bool) -> PropertyResult<()> {
        if self.get(id).is_none() {
            return Err(PropertyError::UnknownNode(id));
        }
        let changed = if expanded {
            self.collapsed.remove(&id)
        } else {
            self.collapsed.insert(id)
        };
        if changed {
            self.events
                .push(PropertyEvent::ExpansionChanged { id, expanded });
        }
        Ok(())
    }

    /// Projects the tree into display rows in document order.
    ///
    /// Hidden nodes and their subtrees are omitted in both modes; collapsed
    /// subtrees are skipped; `CategoryFree` omits category rows and surfaces
    /// their children at the category's depth.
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
        if node.hidden {
            return;
        }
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
                enabled: node.enabled,
                read_only: node.read_only,
                modified: node.modified,
                selected: self.selected == Some(id),
                validation: node.validation.as_deref(),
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
        if let Some(selected) = self.selected {
            if self.get(selected).is_none() {
                return Err(PropertyError::UnknownNode(selected));
            }
        }
        Ok(())
    }

    fn insert(
        &mut self,
        parent: Option<PropertyId>,
        index: usize,
        label: String,
        kind: PropertyNodeKind,
        editor: Option<PropertyEditor>,
        value: Option<PropertyValue>,
    ) -> PropertyResult<PropertyId> {
        let len = self.sibling_count(parent)?;
        if index > len {
            return Err(PropertyError::InvalidIndex { index, len });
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
            enabled: true,
            hidden: false,
            read_only: false,
            modified: false,
            validation: None,
        });
        match parent {
            Some(parent) => {
                if let Some(node) = self.nodes.iter_mut().find(|node| node.id == parent) {
                    node.children.insert(index, id);
                }
            }
            None => self.roots.insert(index, id),
        }
        self.events.push(PropertyEvent::Added { id });
        Ok(id)
    }

    /// Number of siblings the insertion index refers to; also validates the
    /// parent.
    fn sibling_count(&self, parent: Option<PropertyId>) -> PropertyResult<usize> {
        match parent {
            Some(parent) => self
                .get(parent)
                .map(|node| node.children.len())
                .ok_or(PropertyError::MissingParent(parent)),
            None => Ok(self.roots.len()),
        }
    }

    fn node_mut(&mut self, id: PropertyId) -> PropertyResult<&mut PropertyNode> {
        self.nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(PropertyError::UnknownNode(id))
    }

    /// Moves the selection and records the transition; an unchanged
    /// selection emits nothing.
    fn set_selection_internal(&mut self, next: Option<PropertyId>) {
        if self.selected != next {
            let previous = self.selected;
            self.selected = next;
            self.events.push(PropertyEvent::SelectionChanged {
                previous,
                current: next,
            });
        }
    }

    /// Whether `root`'s subtree contains `id` (the root itself included).
    fn subtree_contains(&self, root: PropertyId, id: PropertyId) -> bool {
        let mut stack = vec![root];
        while let Some(current) = stack.pop() {
            if current == id {
                return true;
            }
            if let Some(node) = self.get(current) {
                stack.extend(node.children.iter().copied());
            }
        }
        false
    }

    /// The hidden node that hides `id` from projections: `id` itself or its
    /// nearest hidden ancestor, when one exists.
    fn hidden_hint(&self, id: PropertyId) -> Option<PropertyId> {
        let mut current = Some(id);
        while let Some(node_id) = current {
            let node = self.get(node_id)?;
            if node.hidden {
                return Some(node_id);
            }
            current = node.parent;
        }
        None
    }

    /// Withdraws a staged change targeting exactly `id`.
    fn withdraw_pending_for(&mut self, id: PropertyId) {
        if let Some(pending) = self.pending.take() {
            if pending.id == id {
                self.events.push(PropertyEvent::ChangeDenied {
                    token: pending.token,
                    id: pending.id,
                    reason: DenialReason::Withdrawn,
                });
            } else {
                self.pending = Some(pending);
            }
        }
    }

    /// Withdraws a staged change targeting a node inside `root`'s subtree
    /// (`None` matches anywhere in the model).
    fn withdraw_pending_for_subtree(&mut self, root: Option<PropertyId>) {
        if let Some(pending) = self.pending.take() {
            let inside = match root {
                Some(root) => self.subtree_contains(root, pending.id),
                None => true,
            };
            if inside {
                self.events.push(PropertyEvent::ChangeDenied {
                    token: pending.token,
                    id: pending.id,
                    reason: DenialReason::Withdrawn,
                });
            } else {
                self.pending = Some(pending);
            }
        }
    }

    /// Takes the staged change matching `token`; stale tokens never resolve
    /// anything.
    fn take_pending(&mut self, token: ChangeToken) -> PropertyResult<PendingChange> {
        match self.pending.take() {
            Some(pending) if pending.token == token => Ok(pending),
            other => {
                self.pending = other;
                Err(PropertyError::StaleChange(token))
            }
        }
    }

    fn deny_pending(&mut self, token: ChangeToken, reason: DenialReason) -> PropertyResult<()> {
        let pending = self.take_pending(token)?;
        self.events.push(PropertyEvent::ChangeDenied {
            token,
            id: pending.id,
            reason,
        });
        Ok(())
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
    #[cfg(feature = "serde")]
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
    #[cfg(feature = "serde")]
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
    #[cfg(feature = "serde")]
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
    #[cfg(feature = "serde")]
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
    #[cfg(feature = "serde")]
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

    // --- PG-002 (B-073): P4 mutation/lookup and P5 validation/events ---

    fn text_property(model: &mut PropertyModel, label: &str, text: &str) -> PropertyId {
        model
            .add_property(
                None,
                label,
                PropertyEditor::Text,
                PropertyValue::Text(text.to_owned()),
            )
            .unwrap()
    }

    fn text_property_under(
        model: &mut PropertyModel,
        parent: PropertyId,
        label: &str,
        text: &str,
    ) -> PropertyId {
        model
            .add_property(
                Some(parent),
                label,
                PropertyEditor::Text,
                PropertyValue::Text(text.to_owned()),
            )
            .unwrap()
    }

    fn text_value(text: &str) -> PropertyValue {
        PropertyValue::Text(text.to_owned())
    }

    fn text_of(model: &PropertyModel, id: PropertyId) -> String {
        match model.value(id) {
            Some(PropertyValue::Text(text)) => text.clone(),
            other => panic!("expected a text value for {id}, got {other:?}"),
        }
    }

    #[test]
    fn pg_p4_001_append_and_insert_keep_sibling_order() {
        let mut model = PropertyModel::new();
        let first = text_property(&mut model, "First", "1");
        let last = text_property(&mut model, "Last", "2");
        let middle = model
            .insert_property(None, 1, "Middle", PropertyEditor::Text, text_value("3"))
            .unwrap();
        assert_eq!(model.roots(), &[first, middle, last]);

        let group = model.add_category(None, "Group").unwrap();
        let child_b = text_property_under(&mut model, group, "B", "b");
        let child_a = model
            .insert_property(Some(group), 0, "A", PropertyEditor::Text, text_value("a"))
            .unwrap();
        assert_eq!(model.get(group).unwrap().children, vec![child_a, child_b]);

        assert_eq!(
            model.events(),
            &[
                PropertyEvent::Added { id: first },
                PropertyEvent::Added { id: last },
                PropertyEvent::Added { id: middle },
                PropertyEvent::Added { id: group },
                PropertyEvent::Added { id: child_b },
                PropertyEvent::Added { id: child_a },
            ]
        );

        // Past-the-end indices are typed and mutate nothing.
        assert_eq!(
            model.insert_property(None, 99, "Nope", PropertyEditor::Text, text_value("x")),
            Err(PropertyError::InvalidIndex { index: 99, len: 4 })
        );
        assert_eq!(model.len(), 6);
        model.validate().unwrap();
    }

    #[test]
    fn pg_p4_002_remove_reports_ids_and_rejects_stale_ones() {
        let mut model = PropertyModel::new();
        let group = model.add_category(None, "Group").unwrap();
        let child = text_property_under(&mut model, group, "Child", "c");
        let grandchild = text_property_under(&mut model, child, "Grandchild", "g");
        model.clear_events();
        model.remove(group).unwrap();
        assert_eq!(
            model.events(),
            &[PropertyEvent::Removed {
                ids: vec![group, child, grandchild],
            }]
        );
        assert!(model.is_empty());
        assert_eq!(
            model.remove(grandchild),
            Err(PropertyError::UnknownNode(grandchild))
        );
        assert!(model.events().len() == 1, "stale removal emits nothing");
    }

    #[test]
    fn pg_p4_003_clear_resets_state_without_reusing_ids() {
        let mut model = sample();
        let old_root = model.roots()[0];
        model.set_selected(Some(old_root)).unwrap();
        model.clear_events();
        assert_eq!(model.clear(), 4);
        assert!(model.is_empty());
        assert_eq!(model.selected(), None);
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::SelectionChanged {
                    previous: Some(old_root),
                    current: None,
                },
                PropertyEvent::Cleared { removed: 4 },
            ]
        );

        // Clearing an empty model is silent.
        model.clear_events();
        assert_eq!(model.clear(), 0);
        assert!(model.events().is_empty());

        // Cleared ids are retired: the counter never rewinds.
        let fresh = model.add_category(None, "Fresh").unwrap();
        assert!(fresh.0 > old_root.0);
        model.validate().unwrap();
    }

    #[test]
    fn pg_p4_004_get_and_set_cover_the_lookup_surface() {
        let mut model = sample();
        let background = PropertyId(2);
        assert_eq!(
            model.get(background).map(|node| node.label.as_str()),
            Some("Background")
        );
        assert_eq!(
            model.value(background),
            Some(&PropertyValue::Color(Color::rgb(28, 105, 190)))
        );
        assert!(
            model.value(PropertyId(1)).is_none(),
            "categories carry no value"
        );
        assert_eq!(model.value(PropertyId(77)), None);

        model.clear_events();
        model
            .set_value(background, PropertyValue::Color(Color::rgb(1, 2, 3)))
            .unwrap();
        assert_eq!(
            model.events(),
            &[PropertyEvent::Changed {
                id: background,
                previous: PropertyValue::Color(Color::rgb(28, 105, 190)),
                current: PropertyValue::Color(Color::rgb(1, 2, 3)),
            }]
        );

        // A repeated identical set is a no-op: no event.
        model.clear_events();
        model
            .set_value(background, PropertyValue::Color(Color::rgb(1, 2, 3)))
            .unwrap();
        assert!(model.events().is_empty());
        model.validate().unwrap();
    }

    #[test]
    fn pg_p4_005_disabled_nodes_reject_user_edits_only() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.set_enabled(id, false).unwrap();
        assert!(!model.is_enabled(id));
        assert_eq!(
            model.request_change(id, text_value("b")),
            Err(PropertyError::Disabled(id))
        );
        // The programmatic path still applies to disabled nodes.
        model.set_value(id, text_value("b")).unwrap();
        assert_eq!(text_of(&model, id), "b");

        // Activation needs an enabled node.
        assert_eq!(model.activate(id), Err(PropertyError::Disabled(id)));
        model.set_enabled(id, true).unwrap();
        assert!(model.is_enabled(id));
        model.activate(id).unwrap();

        // Disabling resolves a staged change on that node as withdrawn.
        let token = model.request_change(id, text_value("c")).unwrap();
        model.clear_events();
        model.set_enabled(id, false).unwrap();
        assert_eq!(
            model.events(),
            &[PropertyEvent::ChangeDenied {
                token,
                id,
                reason: DenialReason::Withdrawn,
            }]
        );
        assert_eq!(text_of(&model, id), "b");
        model.validate().unwrap();
    }

    #[test]
    fn pg_p4_006_hidden_subtrees_leave_the_projection() {
        let mut model = sample();
        let appearance = PropertyId(1);
        let background = PropertyId(2);
        model.set_selected(Some(background)).unwrap();
        model.clear_events();
        model.set_hidden(appearance, true).unwrap();
        assert!(model.is_hidden(appearance));
        // Hiding a category drops its whole subtree from both projections.
        assert_eq!(
            model
                .rows(ProjectionMode::CategoryFree)
                .iter()
                .map(|row| row.id)
                .collect::<Vec<_>>(),
            vec![PropertyId(4)]
        );
        // The selection inside the hidden subtree is cleared first.
        assert_eq!(
            model.events(),
            &[PropertyEvent::SelectionChanged {
                previous: Some(background),
                current: None,
            }]
        );
        assert_eq!(model.selected(), None);

        // Hidden nodes — and nodes under a hidden ancestor — reject user
        // edits, selection, and activation; the error names the hidden node.
        assert_eq!(
            model.request_change(background, PropertyValue::Color(Color::rgb(0, 0, 0))),
            Err(PropertyError::Hidden(appearance))
        );
        assert_eq!(
            model.set_selected(Some(background)),
            Err(PropertyError::Hidden(appearance))
        );
        assert_eq!(
            model.activate(background),
            Err(PropertyError::Hidden(appearance))
        );
        assert_eq!(
            model.set_selected(Some(appearance)),
            Err(PropertyError::Hidden(appearance))
        );
        // The programmatic path still applies.
        model
            .set_value(background, PropertyValue::Color(Color::rgb(0, 0, 0)))
            .unwrap();

        // Revealing restores visibility without touching the value.
        model.set_hidden(appearance, false).unwrap();
        assert!(!model.is_hidden(appearance));
        assert_eq!(model.rows(ProjectionMode::CategoryFree).len(), 2);
        assert_eq!(
            model.value(background),
            Some(&PropertyValue::Color(Color::rgb(0, 0, 0)))
        );
        model.validate().unwrap();
    }

    #[test]
    fn pg_p4_007_read_only_blocks_both_edit_paths() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.set_read_only(id, true).unwrap();
        assert!(model.is_read_only(id));
        let recorded = model.events().len();
        assert_eq!(
            model.set_value(id, text_value("b")),
            Err(PropertyError::ReadOnly(id))
        );
        assert_eq!(
            model.request_change(id, text_value("b")),
            Err(PropertyError::ReadOnly(id))
        );
        assert_eq!(text_of(&model, id), "a");
        assert_eq!(
            model.events().len(),
            recorded,
            "rejected edits emit no events"
        );

        // The flag itself can always be toggled; a staged change on a node
        // that becomes read-only is withdrawn.
        model.set_read_only(id, false).unwrap();
        let token = model.request_change(id, text_value("b")).unwrap();
        model.clear_events();
        model.set_read_only(id, true).unwrap();
        assert_eq!(
            model.events(),
            &[PropertyEvent::ChangeDenied {
                token,
                id,
                reason: DenialReason::Withdrawn,
            }]
        );
        assert_eq!(text_of(&model, id), "a");

        // Read-only rows stay visible and carry their state.
        let rows = model.rows(ProjectionMode::Categorized);
        assert!(rows[0].read_only);
        assert!(rows[0].enabled);
        model.validate().unwrap();
    }

    #[test]
    fn pg_p4_008_ensure_visible_expands_ancestors_root_first() {
        let mut model = PropertyModel::new();
        let outer = model.add_category(None, "Outer").unwrap();
        let inner = model.add_category(Some(outer), "Inner").unwrap();
        let leaf = text_property_under(&mut model, inner, "Leaf", "l");
        model.set_expanded(outer, false).unwrap();
        model.set_expanded(inner, false).unwrap();
        model.clear_events();
        model.ensure_visible(leaf).unwrap();
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::ExpansionChanged {
                    id: outer,
                    expanded: true,
                },
                PropertyEvent::ExpansionChanged {
                    id: inner,
                    expanded: true,
                },
            ]
        );

        // Already-visible nodes emit nothing.
        model.clear_events();
        model.ensure_visible(leaf).unwrap();
        assert!(model.events().is_empty());

        // Unknown ids and hidden ancestors are typed errors.
        assert_eq!(
            model.ensure_visible(PropertyId(99)),
            Err(PropertyError::UnknownNode(PropertyId(99)))
        );
        model.set_hidden(inner, true).unwrap();
        assert_eq!(
            model.ensure_visible(leaf),
            Err(PropertyError::Hidden(inner))
        );
        assert_eq!(
            model.ensure_visible(inner),
            Err(PropertyError::Hidden(inner))
        );
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_001_changing_precedes_changed() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.clear_events();
        let token = model.request_change(id, text_value("b")).unwrap();
        assert_eq!(
            model.pending_change(),
            Some(&PendingChange {
                token,
                id,
                previous: text_value("a"),
                proposed: text_value("b"),
            })
        );
        // Nothing is applied while the change is pending.
        assert_eq!(text_of(&model, id), "a");
        assert_eq!(
            model.events(),
            &[PropertyEvent::Changing {
                token,
                id,
                previous: text_value("a"),
                proposed: text_value("b"),
            }]
        );

        model.commit_change(token).unwrap();
        assert_eq!(text_of(&model, id), "b");
        assert!(model.pending_change().is_none());
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::Changing {
                    token,
                    id,
                    previous: text_value("a"),
                    proposed: text_value("b"),
                },
                PropertyEvent::Changed {
                    id,
                    previous: text_value("a"),
                    current: text_value("b"),
                },
            ]
        );
        assert!(model.is_modified(id));

        // Tokens are one-shot.
        assert_eq!(
            model.commit_change(token),
            Err(PropertyError::StaleChange(token))
        );
        assert_eq!(
            model.deny_change(token),
            Err(PropertyError::StaleChange(token))
        );
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_002_timeout_rolls_back_without_changed_event() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.clear_events();
        let token = model.request_change(id, text_value("b")).unwrap();
        model.timeout_change(token).unwrap();
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::Changing {
                    token,
                    id,
                    previous: text_value("a"),
                    proposed: text_value("b"),
                },
                PropertyEvent::ChangeDenied {
                    token,
                    id,
                    reason: DenialReason::TimedOut,
                },
            ]
        );
        assert_eq!(text_of(&model, id), "a");
        assert!(!model.is_modified(id));
        assert!(model.pending_change().is_none());
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_003_veto_rolls_back_without_changed_event() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.clear_events();
        let token = model.request_change(id, text_value("b")).unwrap();
        model.deny_change(token).unwrap();
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::Changing {
                    token,
                    id,
                    previous: text_value("a"),
                    proposed: text_value("b"),
                },
                PropertyEvent::ChangeDenied {
                    token,
                    id,
                    reason: DenialReason::Vetoed,
                },
            ]
        );
        assert!(
            !model
                .events()
                .iter()
                .any(|event| matches!(event, PropertyEvent::Changed { .. })),
            "a vetoed edit never emits Changed"
        );
        assert_eq!(text_of(&model, id), "a");
        assert!(!model.is_modified(id));
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_004_default_deny_and_supersede_resolve_stale_tokens() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.clear_events();
        let undecided = model.request_change(id, text_value("b")).unwrap();
        model.resolve_change(undecided).unwrap();
        assert_eq!(
            model.events().last(),
            Some(&PropertyEvent::ChangeDenied {
                token: undecided,
                id,
                reason: DenialReason::DefaultDenied,
            })
        );
        assert_eq!(text_of(&model, id), "a");

        // Staging a second request supersedes the first.
        let first = model.request_change(id, text_value("b")).unwrap();
        model.clear_events();
        let second = model.request_change(id, text_value("c")).unwrap();
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::ChangeDenied {
                    token: first,
                    id,
                    reason: DenialReason::Superseded,
                },
                PropertyEvent::Changing {
                    token: second,
                    id,
                    previous: text_value("a"),
                    proposed: text_value("c"),
                },
            ]
        );
        // A stale token resolves nothing — the live proposal survives.
        assert_eq!(
            model.commit_change(first),
            Err(PropertyError::StaleChange(first))
        );
        assert!(model.pending_change().is_some());
        model.commit_change(second).unwrap();
        assert_eq!(text_of(&model, id), "c");
        assert!(model.is_modified(id));
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_005_rejected_edits_emit_no_events() {
        let mut model = sample();
        let background = PropertyId(2);
        let when = model
            .add_property(
                None,
                "When",
                PropertyEditor::Date,
                PropertyValue::Date("2026-01-01".to_owned()),
            )
            .unwrap();
        model.clear_events();

        assert_eq!(
            model.request_change(background, text_value("not a color")),
            Err(PropertyError::IncompatibleEditor {
                editor: PropertyEditor::Color,
                value: "text",
            })
        );
        assert_eq!(
            model.request_change(when, PropertyValue::Date(String::new())),
            Err(PropertyError::InvalidValue {
                kind: "date",
                reason: "date text must not be empty",
            })
        );
        assert_eq!(
            model.request_change(PropertyId(77), text_value("x")),
            Err(PropertyError::UnknownNode(PropertyId(77)))
        );
        assert_eq!(
            model.request_change(PropertyId(1), PropertyValue::Int(1)),
            Err(PropertyError::CategoryHasNoValue(PropertyId(1)))
        );
        assert_eq!(
            model.commit_change(ChangeToken(99)),
            Err(PropertyError::StaleChange(ChangeToken(99)))
        );
        assert_eq!(
            model.deny_change(ChangeToken(99)),
            Err(PropertyError::StaleChange(ChangeToken(99)))
        );

        assert!(
            model.events().is_empty(),
            "rejected operations emit nothing"
        );
        assert_eq!(
            model.value(background),
            Some(&PropertyValue::Color(Color::rgb(28, 105, 190)))
        );
        assert!(model.pending_change().is_none());
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_006_programmatic_set_follows_its_documented_rule() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.clear_events();
        assert_eq!(model.modified_count(), 0);

        // One Changed per real value change.
        model.set_value(id, text_value("b")).unwrap();
        assert_eq!(
            model.events(),
            &[PropertyEvent::Changed {
                id,
                previous: text_value("a"),
                current: text_value("b"),
            }]
        );
        assert_eq!(model.modified_count(), 1);
        assert!(model.is_modified(id));

        // A no-op set emits nothing and does not re-dirty a saved node.
        assert_eq!(model.clear_all_modified(), 1);
        model.clear_events();
        model.set_value(id, text_value("b")).unwrap();
        assert!(model.events().is_empty());
        assert_eq!(model.modified_count(), 0);

        // Dirty tracking clears per node or model-wide.
        model.set_value(id, text_value("c")).unwrap();
        assert_eq!(model.modified_count(), 1);
        model.clear_modified(id).unwrap();
        assert!(!model.is_modified(id));
        assert_eq!(
            model.clear_modified(PropertyId(77)),
            Err(PropertyError::UnknownNode(PropertyId(77)))
        );
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_007_selection_activation_and_expansion_order_is_exact() {
        let mut model = sample();
        model.clear_events();
        model.set_selected(Some(PropertyId(4))).unwrap();
        model.set_selected(Some(PropertyId(4))).unwrap();
        model.activate(PropertyId(4)).unwrap();
        model.set_expanded(PropertyId(3), false).unwrap();
        model.set_expanded(PropertyId(3), false).unwrap();
        model.set_selected(None).unwrap();
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::SelectionChanged {
                    previous: None,
                    current: Some(PropertyId(4)),
                },
                PropertyEvent::Activated { id: PropertyId(4) },
                PropertyEvent::ExpansionChanged {
                    id: PropertyId(3),
                    expanded: false,
                },
                PropertyEvent::SelectionChanged {
                    previous: Some(PropertyId(4)),
                    current: None,
                },
            ]
        );

        // Unknown ids are typed on every interaction path.
        assert_eq!(
            model.set_selected(Some(PropertyId(88))),
            Err(PropertyError::UnknownNode(PropertyId(88)))
        );
        assert_eq!(
            model.activate(PropertyId(88)),
            Err(PropertyError::UnknownNode(PropertyId(88)))
        );
        assert_eq!(model.selected(), None);
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_008_validation_and_dirty_state_are_observable() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.clear_events();

        model
            .set_validation(id, Some("must not be empty".to_owned()))
            .unwrap();
        assert_eq!(model.validation(id), Some("must not be empty"));
        // Re-setting the same message emits nothing.
        model
            .set_validation(id, Some("must not be empty".to_owned()))
            .unwrap();
        model.set_validation(id, None).unwrap();
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::ValidationChanged {
                    id,
                    message: Some("must not be empty".to_owned()),
                },
                PropertyEvent::ValidationChanged { id, message: None },
            ]
        );
        assert_eq!(model.validation(id), None);
        assert_eq!(
            model.set_validation(PropertyId(77), None),
            Err(PropertyError::UnknownNode(PropertyId(77)))
        );

        // Rows carry the interactive state a renderer needs.
        model
            .set_validation(id, Some("check this".to_owned()))
            .unwrap();
        model.set_selected(Some(id)).unwrap();
        model.set_value(id, text_value("b")).unwrap();
        let rows = model.rows(ProjectionMode::Categorized);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].selected);
        assert!(rows[0].modified);
        assert_eq!(rows[0].validation, Some("check this"));

        // A committed edit dirties the node exactly like the programmatic path.
        let token = model.request_change(id, text_value("c")).unwrap();
        assert_eq!(model.modified_count(), 1);
        model.commit_change(token).unwrap();
        assert!(model.is_modified(id));
        model.clear_all_modified();
        assert_eq!(model.modified_count(), 0);
        model.validate().unwrap();
    }

    #[test]
    fn pg_p5_009_removal_and_clear_resolve_pending_state_first() {
        let mut model = PropertyModel::new();
        let group = model.add_category(None, "Group").unwrap();
        let child = text_property_under(&mut model, group, "Child", "c");
        let grandchild = text_property_under(&mut model, child, "Grandchild", "g");
        model.set_selected(Some(child)).unwrap();
        let token = model.request_change(child, text_value("changed")).unwrap();
        model.clear_events();

        model.remove(group).unwrap();
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::ChangeDenied {
                    token,
                    id: child,
                    reason: DenialReason::Withdrawn,
                },
                PropertyEvent::SelectionChanged {
                    previous: Some(child),
                    current: None,
                },
                PropertyEvent::Removed {
                    ids: vec![group, child, grandchild],
                },
            ]
        );
        assert_eq!(
            model.commit_change(token),
            Err(PropertyError::StaleChange(token))
        );
        assert!(model.is_empty());

        // `clear` follows the same rule.
        let fresh = text_property(&mut model, "Fresh", "f");
        model.set_selected(Some(fresh)).unwrap();
        let token = model.request_change(fresh, text_value("g")).unwrap();
        model.clear_events();
        assert_eq!(model.clear(), 1);
        assert_eq!(
            model.events(),
            &[
                PropertyEvent::ChangeDenied {
                    token,
                    id: fresh,
                    reason: DenialReason::Withdrawn,
                },
                PropertyEvent::SelectionChanged {
                    previous: Some(fresh),
                    current: None,
                },
                PropertyEvent::Cleared { removed: 1 },
            ]
        );
        assert_eq!(
            model.commit_change(token),
            Err(PropertyError::StaleChange(token))
        );
        model.validate().unwrap();
    }

    #[test]
    #[cfg(feature = "serde")]
    fn pg_p5_010_events_drain_and_state_survives_serde() {
        let mut model = PropertyModel::new();
        let id = text_property(&mut model, "Name", "a");
        model.set_validation(id, Some("warn".to_owned())).unwrap();
        model.set_read_only(id, true).unwrap();
        model.set_selected(Some(id)).unwrap();
        model.set_value(id, text_value("b")).unwrap_err(); // read-only: rejected

        let drained = model.drain_events();
        assert_eq!(
            drained,
            vec![
                PropertyEvent::Added { id },
                PropertyEvent::ValidationChanged {
                    id,
                    message: Some("warn".to_owned()),
                },
                PropertyEvent::SelectionChanged {
                    previous: None,
                    current: Some(id),
                },
            ]
        );
        assert!(model.events().is_empty());

        // Durable state round-trips; the transient log and pending change do not.
        let json = serde_json::to_string(&model).unwrap();
        let parsed: PropertyModel = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, model);
        assert!(parsed.events().is_empty());
        assert!(parsed.pending_change().is_none());
        assert!(parsed.is_read_only(id));
        assert_eq!(parsed.selected(), Some(id));
        assert_eq!(parsed.validation(id), Some("warn"));
        parsed.validate().unwrap();
    }
}
