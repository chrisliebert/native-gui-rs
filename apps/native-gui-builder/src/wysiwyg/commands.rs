//! Undo/redo command model for the WYSIWYG editor (design doc §4.5).
//!
//! `apply` and `invert` mirror each other exactly: `invert` is `apply` over
//! the swapped fields, so undo/redo can never drift from the document.

use super::document::{DesignDocument, DesignNode, Direction, LayoutProps, NodeId, Rgb};

/// A rectangle in design coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The editable property fields (design doc §3.3 inspector table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropField {
    Text,
    Checked,
    Range,
    Step,
    Value,
    GroupName,
    TabItems,
    SelectedIndex,
    DataListItems,
    DataGridRows,
    ImageSource,
    DateValue,
    LinkUrl,
    SplitRatio,
    BackgroundColor,
    ContainerDirection,
    ContainerScrollVertical,
    ContainerScrollHorizontal,
}

/// Typed property value.
#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    Text(String),
    Checked(bool),
    Range(i32, i32),
    Step(i32),
    Value(i32),
    GroupName(String),
    TabItems(Vec<String>),
    SelectedIndex(usize),
    DataListItems(Vec<String>),
    DataGridRows(Vec<Vec<String>>),
    ImageSource(String),
    DateValue(String),
    LinkUrl(String),
    SplitRatio(u8),
    BackgroundColor(Rgb),
    ContainerDirection(Direction),
    ContainerScrollVertical(bool),
    ContainerScrollHorizontal(bool),
}

/// One reversible editing operation.
#[derive(Debug, Clone, PartialEq)]
pub enum EditorCommand {
    /// Atomic multi-node edit; inverse runs children in reverse order.
    EditGroup(Vec<EditorCommand>),
    /// Inserts the contiguous node snapshot at `index` (document order).
    AddNode {
        nodes: Vec<DesignNode>,
        index: usize,
    },
    /// Removes the subtree carried as `nodes` (root first, document order);
    /// `index` is the position of the subtree's first element in
    /// `DesignDocument::nodes`. Carrying the full subtree keeps `invert`
    /// exact, so undo restores every removed descendant (design doc §4.5
    /// derives the history cap from this payload shape).
    RemoveNode {
        nodes: Vec<DesignNode>,
        index: usize,
    },
    MoveNode {
        id: NodeId,
        from: (i32, i32),
        to: (i32, i32),
    },
    ResizeNode {
        id: NodeId,
        from: Rect,
        to: Rect,
    },
    SetProp {
        id: NodeId,
        field: PropField,
        old: Option<PropValue>,
        new: Option<PropValue>,
    },
    ReparentNode {
        id: NodeId,
        old_parent: Option<NodeId>,
        new_parent: Option<NodeId>,
        old_z: u32,
        new_z: u32,
    },
    ReorderZ {
        id: NodeId,
        old_z: u32,
        new_z: u32,
    },
    SetLayout {
        id: NodeId,
        old: LayoutProps,
        new: LayoutProps,
    },
}

impl EditorCommand {
    /// Applies the command to the document.
    pub fn apply(&self, doc: &mut DesignDocument) {
        match self {
            EditorCommand::EditGroup(commands) => {
                for command in commands {
                    command.apply(doc);
                }
            }
            EditorCommand::AddNode { nodes, index } => {
                let at = (*index).min(doc.nodes.len());
                for (offset, node) in nodes.iter().enumerate() {
                    doc.nodes
                        .insert((at + offset).min(doc.nodes.len()), node.clone());
                }
            }
            EditorCommand::RemoveNode { nodes, .. } => {
                let ids: Vec<_> = nodes
                    .iter()
                    .flat_map(|node| doc.subtree_ids(node.id))
                    .collect();
                doc.nodes.retain(|candidate| !ids.contains(&candidate.id));
            }
            EditorCommand::MoveNode { id, to, .. } => {
                if let Some(node) = doc.find_node_mut(*id) {
                    if let super::document::LayoutProps::Absolute { x, y, .. } = &mut node.layout {
                        *x = to.0;
                        *y = to.1;
                    }
                }
            }
            EditorCommand::ResizeNode { id, to, .. } => {
                if let Some(node) = doc.find_node_mut(*id) {
                    if let super::document::LayoutProps::Absolute {
                        x,
                        y,
                        width,
                        height,
                    } = &mut node.layout
                    {
                        *x = to.x;
                        *y = to.y;
                        *width = to.width;
                        *height = to.height;
                    }
                }
            }
            EditorCommand::SetProp { id, field, new, .. } => {
                if let Some(node) = doc.find_node_mut(*id) {
                    set_prop(&mut node.props, *field, new.clone());
                }
            }
            EditorCommand::ReparentNode {
                id,
                new_parent,
                new_z,
                ..
            } => {
                if let Some(node) = doc.find_node_mut(*id) {
                    node.parent = *new_parent;
                    node.z = *new_z;
                }
            }
            EditorCommand::ReorderZ { id, new_z, .. } => {
                if let Some(node) = doc.find_node_mut(*id) {
                    node.z = *new_z;
                }
            }
            EditorCommand::SetLayout { id, new, .. } => {
                if let Some(node) = doc.find_node_mut(*id) {
                    node.layout = new.clone();
                }
            }
        }
    }

    /// Returns the exact inverse command.
    pub fn invert(&self) -> EditorCommand {
        match self {
            EditorCommand::EditGroup(commands) => {
                EditorCommand::EditGroup(commands.iter().rev().map(EditorCommand::invert).collect())
            }
            EditorCommand::AddNode { nodes, index } => EditorCommand::RemoveNode {
                nodes: nodes.clone(),
                index: *index,
            },
            EditorCommand::RemoveNode { nodes, index } => EditorCommand::AddNode {
                nodes: nodes.clone(),
                index: *index,
            },
            EditorCommand::MoveNode { id, from, to } => EditorCommand::MoveNode {
                id: *id,
                from: *to,
                to: *from,
            },
            EditorCommand::ResizeNode { id, from, to } => EditorCommand::ResizeNode {
                id: *id,
                from: *to,
                to: *from,
            },
            EditorCommand::SetProp {
                id,
                field,
                old,
                new,
            } => EditorCommand::SetProp {
                id: *id,
                field: *field,
                old: new.clone(),
                new: old.clone(),
            },
            EditorCommand::ReparentNode {
                id,
                old_parent,
                new_parent,
                old_z,
                new_z,
            } => EditorCommand::ReparentNode {
                id: *id,
                old_parent: *new_parent,
                new_parent: *old_parent,
                old_z: *new_z,
                new_z: *old_z,
            },
            EditorCommand::ReorderZ { id, old_z, new_z } => EditorCommand::ReorderZ {
                id: *id,
                old_z: *new_z,
                new_z: *old_z,
            },
            EditorCommand::SetLayout { id, old, new } => EditorCommand::SetLayout {
                id: *id,
                old: new.clone(),
                new: old.clone(),
            },
        }
    }
}

fn set_prop(props: &mut super::document::NodeProps, field: PropField, value: Option<PropValue>) {
    match field {
        PropField::Text => {
            props.text = value.and_then(|v| match v {
                PropValue::Text(text) => Some(text),
                _ => None,
            })
        }
        PropField::Checked => {
            props.checked = value.and_then(|v| match v {
                PropValue::Checked(checked) => Some(checked),
                _ => None,
            })
        }
        PropField::Range => {
            props.range = value.and_then(|v| match v {
                PropValue::Range(min, max) => Some((min, max)),
                _ => None,
            })
        }
        PropField::Step => {
            props.step = value.and_then(|v| match v {
                PropValue::Step(step) => Some(step),
                _ => None,
            })
        }
        PropField::Value => {
            props.value = value.and_then(|v| match v {
                PropValue::Value(number) => Some(number),
                _ => None,
            })
        }
        PropField::GroupName => {
            props.group_name = value.and_then(|v| match v {
                PropValue::GroupName(name) => Some(name),
                _ => None,
            })
        }
        PropField::TabItems => {
            props.tab_items = value
                .and_then(|v| match v {
                    PropValue::TabItems(items) => Some(items),
                    _ => None,
                })
                .unwrap_or_default()
        }
        PropField::SelectedIndex => {
            props.selected_index = value.and_then(|v| match v {
                PropValue::SelectedIndex(index) => Some(index),
                _ => None,
            })
        }
        PropField::DataListItems => {
            props.data_list_items = value
                .and_then(|v| match v {
                    PropValue::DataListItems(items) => Some(items),
                    _ => None,
                })
                .unwrap_or_default()
        }
        PropField::DataGridRows => {
            props.data_grid_rows = value
                .and_then(|v| match v {
                    PropValue::DataGridRows(rows) => Some(rows),
                    _ => None,
                })
                .unwrap_or_default()
        }
        PropField::ImageSource => {
            props.image_source = value.and_then(|v| match v {
                PropValue::ImageSource(source) => Some(source),
                _ => None,
            })
        }
        PropField::DateValue => {
            props.date_value = value.and_then(|v| match v {
                PropValue::DateValue(date) => Some(date),
                _ => None,
            })
        }
        PropField::LinkUrl => {
            props.link_url = value.and_then(|v| match v {
                PropValue::LinkUrl(url) => Some(url),
                _ => None,
            })
        }
        PropField::SplitRatio => {
            props.split_ratio = value.and_then(|v| match v {
                PropValue::SplitRatio(ratio) => Some(ratio),
                _ => None,
            })
        }
        PropField::BackgroundColor => {
            props.background_color = value.and_then(|v| match v {
                PropValue::BackgroundColor(color) => Some(color),
                _ => None,
            })
        }
        PropField::ContainerDirection => {
            props.container_direction = value.and_then(|v| match v {
                PropValue::ContainerDirection(direction) => Some(direction),
                _ => None,
            })
        }
        PropField::ContainerScrollVertical => {
            props.container_scroll_vertical = value
                .and_then(|v| match v {
                    PropValue::ContainerScrollVertical(scroll) => Some(scroll),
                    _ => None,
                })
                .unwrap_or(false)
        }
        PropField::ContainerScrollHorizontal => {
            props.container_scroll_horizontal = value
                .and_then(|v| match v {
                    PropValue::ContainerScrollHorizontal(scroll) => Some(scroll),
                    _ => None,
                })
                .unwrap_or(false)
        }
    }
}

/// Bounded undo/redo history (design doc §4.5).
#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<EditorCommand>,
    redo: Vec<EditorCommand>,
    cap: usize,
}

pub const DEFAULT_HISTORY_CAP: usize = 200;

impl History {
    pub fn new(cap: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            cap: cap.max(1),
        }
    }

    /// Records a command, truncating the redo tail. When `coalesce` is set
    /// (one pointer gesture), consecutive `MoveNode`/`ResizeNode` commands
    /// for the same node collapse into one (first `from`, last `to`).
    pub fn push(&mut self, command: EditorCommand, coalesce: bool) {
        if coalesce {
            if let Some(last) = self.undo.last_mut() {
                match (&*last, &command) {
                    (
                        EditorCommand::MoveNode { id, .. },
                        EditorCommand::MoveNode { id: new_id, to, .. },
                    ) if id == new_id => {
                        if let EditorCommand::MoveNode { to: old_to, .. } = last {
                            *old_to = *to;
                        }
                        self.redo.clear();
                        return;
                    }
                    (
                        EditorCommand::ResizeNode { id, .. },
                        EditorCommand::ResizeNode { id: new_id, to, .. },
                    ) if id == new_id => {
                        if let EditorCommand::ResizeNode { to: old_to, .. } = last {
                            *old_to = *to;
                        }
                        self.redo.clear();
                        return;
                    }
                    _ => {}
                }
            }
        }

        self.undo.push(command);
        if self.undo.len() > self.cap {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Undoes the most recent command and returns it (already inverted onto
    /// the document). Returns `None` when the undo stack is empty.
    pub fn undo(&mut self, doc: &mut DesignDocument) -> Option<EditorCommand> {
        let command = self.undo.pop()?;
        let inverse = command.invert();
        inverse.apply(doc);
        self.redo.push(command);
        Some(inverse)
    }

    /// Redoes the most recently undone command.
    pub fn redo(&mut self, doc: &mut DesignDocument) -> Option<EditorCommand> {
        let command = self.redo.pop()?;
        command.apply(doc);
        self.undo.push(command.clone());
        Some(command)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Number of undoable entries (for tests and status displays).
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }
}

#[cfg(test)]
mod tests {
    use super::super::document::LayoutProps;
    use super::*;
    use native_gui::WidgetKind;

    fn sample_doc() -> DesignDocument {
        let mut doc = DesignDocument::new("Commands");
        let root = doc.window_node().map(|window| window.id).unwrap();
        let label = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Label, Some(root)));
        doc.find_node_mut(label).unwrap().layout = LayoutProps::Absolute {
            x: 10,
            y: 20,
            width: 100,
            height: 24,
        };
        doc
    }

    fn position(doc: &DesignDocument, id: NodeId) -> (i32, i32) {
        match &doc.find_node(id).unwrap().layout {
            LayoutProps::Absolute { x, y, .. } => (*x, *y),
            LayoutProps::Flow { .. } => panic!("expected absolute layout"),
        }
    }

    fn rect_of(doc: &DesignDocument, id: NodeId) -> Rect {
        match &doc.find_node(id).unwrap().layout {
            LayoutProps::Absolute {
                x,
                y,
                width,
                height,
            } => Rect {
                x: *x,
                y: *y,
                width: *width,
                height: *height,
            },
            LayoutProps::Flow { .. } => panic!("expected absolute layout"),
        }
    }

    #[test]
    fn move_apply_and_invert_round_trip() {
        let mut doc = sample_doc();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Label)
            .unwrap()
            .id;
        let command = EditorCommand::MoveNode {
            id,
            from: (10, 20),
            to: (64, 80),
        };
        command.apply(&mut doc);
        assert_eq!(position(&doc, id), (64, 80));
        command.invert().apply(&mut doc);
        assert_eq!(position(&doc, id), (10, 20));
    }

    #[test]
    fn set_prop_apply_and_invert_round_trip() {
        let mut doc = sample_doc();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Label)
            .unwrap()
            .id;
        let command = EditorCommand::SetProp {
            id,
            field: PropField::Text,
            old: None,
            new: Some(PropValue::Text("Hello".to_owned())),
        };
        command.apply(&mut doc);
        assert_eq!(
            doc.find_node(id).unwrap().props.text.as_deref(),
            Some("Hello")
        );
        command.invert().apply(&mut doc);
        assert_eq!(doc.find_node(id).unwrap().props.text, None);
    }

    #[test]
    fn add_remove_round_trip_and_subtree_removal() {
        let mut doc = sample_doc();
        let root = doc.window_node().map(|window| window.id).unwrap();
        let node = DesignNode::new(NodeId(0), WidgetKind::Button, Some(root));
        let index = doc.nodes.len();
        let command = EditorCommand::AddNode {
            nodes: vec![node],
            index,
        };
        command.apply(&mut doc);
        assert_eq!(doc.nodes.len(), 3);

        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Button)
            .unwrap()
            .id;
        // Give the added node a child so the inverse must remove the whole
        // subtree, not just its root.
        let child = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Label, Some(id)));
        assert_eq!(doc.nodes.len(), 4);

        command.invert().apply(&mut doc);
        assert!(doc.find_node(id).is_none());
        assert!(doc.find_node(child).is_none());
        assert_eq!(doc.nodes.len(), 2);
    }

    #[test]
    fn remove_snapshot_restores_the_whole_subtree_on_undo() {
        let mut doc = sample_doc();
        let root = doc.window_node().map(|window| window.id).unwrap();
        let container = doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Container,
            Some(root),
        ));
        doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Label,
            Some(container),
        ));
        doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::TextInput,
            Some(container),
        ));

        // A removal command carries the full subtree snapshot (design §4.5),
        // so its inverse restores every descendant, not just the root.
        let before = doc.nodes.clone();
        let index = doc
            .nodes
            .iter()
            .position(|node| node.id == container)
            .expect("container present");
        let removed = doc.remove_subtree(container);
        assert_eq!(removed.len(), 3);
        let command = EditorCommand::RemoveNode {
            nodes: removed,
            index,
        };

        command.invert().apply(&mut doc);
        assert_eq!(doc.nodes, before, "undo restores the exact node list");

        command.apply(&mut doc);
        assert_eq!(doc.nodes.len(), 2, "redo removes the same subtree again");
        assert!(doc.find_node(container).is_none());
    }

    #[test]
    fn resize_apply_and_invert_round_trip() {
        let mut doc = sample_doc();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Label)
            .unwrap()
            .id;
        // `ResizeNode` edits width/height; the origin is owned by `MoveNode`.
        let from = Rect {
            x: 10,
            y: 20,
            width: 100,
            height: 24,
        };
        let to = Rect {
            x: 10,
            y: 20,
            width: 120,
            height: 32,
        };
        let command = EditorCommand::ResizeNode { id, from, to };
        command.apply(&mut doc);
        assert_eq!(rect_of(&doc, id), to);
        command.invert().apply(&mut doc);
        assert_eq!(rect_of(&doc, id), from);
    }

    #[test]
    fn reparent_apply_and_invert_round_trip() {
        let mut doc = sample_doc();
        let root = doc.window_node().map(|window| window.id).unwrap();
        let label = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Label)
            .unwrap()
            .id;
        let container = doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Container,
            Some(root),
        ));

        let command = EditorCommand::ReparentNode {
            id: label,
            old_parent: Some(root),
            new_parent: Some(container),
            old_z: 0,
            new_z: 7,
        };
        command.apply(&mut doc);
        let node = doc.find_node(label).unwrap();
        assert_eq!(node.parent, Some(container));
        assert_eq!(node.z, 7);
        command.invert().apply(&mut doc);
        let node = doc.find_node(label).unwrap();
        assert_eq!(node.parent, Some(root));
        assert_eq!(node.z, 0);
    }

    #[test]
    fn reorder_z_apply_and_invert_round_trip() {
        let mut doc = sample_doc();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Label)
            .unwrap()
            .id;
        let command = EditorCommand::ReorderZ {
            id,
            old_z: 1,
            new_z: 9,
        };
        command.apply(&mut doc);
        assert_eq!(doc.find_node(id).unwrap().z, 9);
        command.invert().apply(&mut doc);
        assert_eq!(doc.find_node(id).unwrap().z, 1);
    }

    #[test]
    fn history_undo_redo_replays_move_and_remove() {
        let mut doc = sample_doc();
        let mut history = History::new(DEFAULT_HISTORY_CAP);
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Label)
            .unwrap()
            .id;
        let before = position(&doc, id);

        // App-style discipline: the edit reaches the document first, then the
        // command is recorded; undo applies the inverse, redo re-applies.
        let move_command = EditorCommand::MoveNode {
            id,
            from: before,
            to: (48, 96),
        };
        move_command.apply(&mut doc);
        history.push(move_command, false);
        assert_eq!(position(&doc, id), (48, 96));
        history.undo(&mut doc).expect("undo move");
        assert_eq!(position(&doc, id), before);
        history.redo(&mut doc).expect("redo move");
        assert_eq!(position(&doc, id), (48, 96));

        let index = doc
            .nodes
            .iter()
            .position(|node| node.id == id)
            .expect("label present");
        let removed = doc.remove_subtree(id);
        history.push(
            EditorCommand::RemoveNode {
                nodes: removed,
                index,
            },
            false,
        );
        assert!(doc.find_node(id).is_none());
        history.undo(&mut doc).expect("undo remove");
        assert_eq!(position(&doc, id), (48, 96));
        history.redo(&mut doc).expect("redo remove");
        assert!(doc.find_node(id).is_none());
    }

    #[test]
    fn history_caps_at_200_and_truncates_redo() {
        let mut doc = sample_doc();
        let mut history = History::new(DEFAULT_HISTORY_CAP);
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Label)
            .unwrap()
            .id;

        for step in 0..220i32 {
            history.push(
                EditorCommand::MoveNode {
                    id,
                    from: (step, 0),
                    to: (step + 1, 0),
                },
                false,
            );
        }
        assert_eq!(history.undo.len(), DEFAULT_HISTORY_CAP);

        history.undo(&mut doc).expect("undo");
        assert!(history.can_redo());
        history.push(
            EditorCommand::MoveNode {
                id,
                from: (0, 0),
                to: (1, 0),
            },
            false,
        );
        assert!(!history.can_redo(), "new command truncates the redo tail");
    }

    #[test]
    fn gesture_coalesces_moves_into_one_command() {
        let mut history = History::new(DEFAULT_HISTORY_CAP);
        let id = NodeId(7);
        for step in 0..5 {
            history.push(
                EditorCommand::MoveNode {
                    id,
                    from: (step * 8, 0),
                    to: ((step + 1) * 8, 0),
                },
                true,
            );
        }
        assert_eq!(history.undo.len(), 1);
        let merged = history.undo.pop().expect("one merged command");
        match merged {
            EditorCommand::MoveNode { from, to, .. } => {
                assert_eq!(from, (0, 0));
                assert_eq!(to, (40, 0));
            }
            other => panic!("expected MoveNode, got {other:?}"),
        }
    }

    #[test]
    fn gesture_coalesces_resizes_into_one_command() {
        let mut history = History::new(DEFAULT_HISTORY_CAP);
        let id = NodeId(3);
        for step in 0..4i32 {
            history.push(
                EditorCommand::ResizeNode {
                    id,
                    from: Rect {
                        x: 0,
                        y: 0,
                        width: 40 + step,
                        height: 20 + step,
                    },
                    to: Rect {
                        x: 0,
                        y: 0,
                        width: 41 + step,
                        height: 21 + step,
                    },
                },
                true,
            );
        }
        assert_eq!(history.undo.len(), 1);
        let merged = history.undo.pop().expect("one merged command");
        match merged {
            EditorCommand::ResizeNode { from, to, .. } => {
                assert_eq!(from.width, 40);
                assert_eq!(from.height, 20);
                assert_eq!(to.width, 44);
                assert_eq!(to.height, 24);
            }
            other => panic!("expected ResizeNode, got {other:?}"),
        }
    }

    #[test]
    fn set_layout_apply_and_invert_round_trip() {
        let mut doc = DesignDocument::new("Layout");
        let id = doc.add_node(DesignNode::new(
            NodeId(0),
            native_gui::WidgetKind::Button,
            doc.window_node().map(|w| w.id),
        ));
        let old_layout = LayoutProps::Absolute {
            x: 10,
            y: 20,
            width: 100,
            height: 30,
        };
        let new_layout = LayoutProps::Flow {
            flex_direction: Some(Direction::Horizontal),
            flex_grow: 1.0,
            gap: (8.0, 8.0),
            padding: 4.0,
            margin: 2.0,
        };
        doc.find_node_mut(id).unwrap().layout = old_layout.clone();

        let cmd = EditorCommand::SetLayout {
            id,
            old: old_layout.clone(),
            new: new_layout.clone(),
        };
        cmd.apply(&mut doc);
        assert_eq!(doc.find_node(id).unwrap().layout, new_layout);

        let inv = cmd.invert();
        inv.apply(&mut doc);
        assert_eq!(doc.find_node(id).unwrap().layout, old_layout);
    }
}
