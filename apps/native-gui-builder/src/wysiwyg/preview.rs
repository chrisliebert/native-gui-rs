//! Preview pipeline for the WYSIWYG designer (design doc §4.7).
//!
//! Two paths lower a `DesignDocument` into operations applied to a real
//! `Ui<B>`, and they must agree:
//!
//! - [`apply_preview`] is the full rebuild: create every node (parents before
//!   children), apply the `set_*` property calls, attach children, and show
//!   the window. It is the fallback oracle the incremental path is tested
//!   against.
//! - [`PreviewSession`] keeps the `NodeId` → `WidgetId` projection of an open
//!   preview and refreshes it from the applied-command batch of each edit
//!   ([`patch_ops`], PLAN-004 / B-295): only the nodes a batch touched are
//!   re-projected, coalesced to one operation per node and field, so a drag
//!   across a hundred pointer moves becomes a single `set_position` call and
//!   widget identity survives.
//!
//! The same operation lists drive the native live preview and the headless
//! mock assertions, so the two can never disagree about widget graphs.

use std::collections::{HashMap, HashSet};

use native_gui::{Backend, Color, GuiResult, Ui, WidgetId, WidgetKind};

use super::commands::{EditorCommand, PropField};
use super::document::{DesignDocument, DesignNode, LayoutProps, NodeId};

/// One preview operation, resolved against a `Ui<B>`.
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewOp {
    /// Create the widget for `node_id` (kind + initial text).
    Create {
        node_id: NodeId,
        kind: WidgetKind,
        text: Option<String>,
    },
    /// Apply a `set_*` call; the string is the operation name for errors.
    Apply {
        node_id: NodeId,
        operation: &'static str,
    },
    /// Attach `node_id` under its document parent.
    Attach { node_id: NodeId, parent: NodeId },
    /// Show the window node.
    Show { node_id: NodeId },
}

/// Parents-first topological order of the document nodes.
pub fn topo_order(doc: &DesignDocument) -> Vec<NodeId> {
    let mut ordered = Vec::with_capacity(doc.nodes.len());
    let mut placed: std::collections::HashSet<NodeId> = std::collections::HashSet::new();
    while placed.len() < doc.nodes.len() {
        let before = placed.len();
        for node in &doc.nodes {
            if placed.contains(&node.id) {
                continue;
            }
            let parent_ready = node.parent.is_none_or(|parent| placed.contains(&parent));
            if parent_ready {
                placed.insert(node.id);
                ordered.push(node.id);
            }
        }
        if placed.len() == before {
            // Cycle or dangling parent: append the rest in document order so
            // the preview still degrades to something inspectable.
            for node in &doc.nodes {
                if !placed.contains(&node.id) {
                    placed.insert(node.id);
                    ordered.push(node.id);
                }
            }
            break;
        }
    }
    ordered
}

/// Parents before children; siblings attach in z order so a full preview
/// honors Arrange stacking even on backends without a native z-order setter.
fn stacking_order(doc: &DesignDocument) -> Vec<NodeId> {
    let mut ids = topo_order(doc);
    ids.sort_by_key(|id| {
        (
            super::interaction::depth_of(doc, *id),
            doc.find_node(*id).map_or(0, |n| n.z),
        )
    });
    ids
}

/// Builds the ordered operation list (design doc §4.7).
pub fn preview_ops(doc: &DesignDocument) -> Vec<PreviewOp> {
    let mut ops = Vec::new();
    for node_id in stacking_order(doc) {
        let Some(node) = doc.find_node(node_id) else {
            continue;
        };
        ops.push(PreviewOp::Create {
            node_id: node.id,
            kind: node.kind,
            text: node.props.text.clone(),
        });
        ops.push(PreviewOp::Apply {
            node_id: node.id,
            operation: "props",
        });
        if let Some(parent) = node.parent {
            ops.push(PreviewOp::Attach {
                node_id: node.id,
                parent,
            });
        } else {
            ops.push(PreviewOp::Show { node_id: node.id });
        }
    }
    ops
}

/// Applies the full preview operation list to `ui`, returning the
/// `NodeId` → `WidgetId` mapping. This is the full-rebuild path and the
/// fallback oracle the diffed refresh ([`PreviewSession`]) is tested against.
pub fn apply_preview<B: Backend>(
    ui: &mut Ui<B>,
    doc: &DesignDocument,
) -> GuiResult<HashMap<NodeId, WidgetId>> {
    let mut ids: HashMap<NodeId, WidgetId> = HashMap::new();

    for node_id in stacking_order(doc) {
        let Some(node) = doc.find_node(node_id) else {
            continue;
        };
        let widget = ui.create(node.kind, node.props.text.as_deref())?;
        ids.insert(node.id, widget);
        apply_props(ui, widget, node)?;
        // The document root carries its own `WindowProps` (title, size,
        // background): project them after the node-era defaults so the window
        // the user designed is the window the preview shows (B-411).
        if node.kind == WidgetKind::Window {
            apply_window_props(ui, widget, doc)?;
        }
    }

    for node_id in stacking_order(doc) {
        let Some(node) = doc.find_node(node_id) else {
            continue;
        };
        let Some(widget) = ids.get(&node.id).copied() else {
            continue;
        };
        if let Some(parent) = node.parent {
            if let Some(parent_widget) = ids.get(&parent).copied() {
                ui.attach(parent_widget, widget)?;
            }
        }
    }

    apply_preview_layout(ui, doc, &ids)?;
    if let Some(window) = doc.window_node() {
        if let Some(widget) = ids.get(&window.id).copied() {
            ui.show(widget)?;
        }
    }
    Ok(ids)
}

/// Design rectangles are canvas-space; native widget positions are relative
/// to their parent's content host. Reparenting must not add the new parent's
/// origin to an already-absolute design position.
fn parent_local_position(doc: &DesignDocument, node: &DesignNode, pos: (i32, i32)) -> (i32, i32) {
    let origin = node
        .parent
        .and_then(|id| super::interaction::absolute_position(doc, id))
        .unwrap_or((0, 0));
    (pos.0 - origin.0, pos.1 - origin.1)
}

/// Measures flow nodes, then restores document-owned absolute rectangles:
/// `Ui::set_position` alone does not opt a node out of the flow layout pass.
fn apply_preview_layout<B: Backend>(
    ui: &mut Ui<B>,
    doc: &DesignDocument,
    ids: &HashMap<NodeId, WidgetId>,
) -> GuiResult<()> {
    if let Some(window) = doc.window_node() {
        if let Some(widget) = ids.get(&window.id).copied() {
            ui.compute_layout(widget, doc.window.width as f32, doc.window.height as f32)?;
        }
    }
    for node_id in stacking_order(doc) {
        let Some(node) = doc.find_node(node_id) else {
            continue;
        };
        if node.kind == WidgetKind::Window {
            continue;
        }
        if let LayoutProps::Absolute {
            x,
            y,
            width,
            height,
        } = node.layout
        {
            if let Some(widget) = ids.get(&node.id).copied() {
                let (x, y) = parent_local_position(doc, node, (x, y));
                if ui
                    .widget(widget)
                    .is_some_and(|spec| spec.position != Some((x, y)))
                {
                    ui.set_position(widget, x, y)?;
                }
                if ui
                    .widget(widget)
                    .is_some_and(|spec| spec.size != Some((width, height)))
                {
                    ui.set_size(widget, width, height)?;
                }
            }
        }
    }
    Ok(())
}

/// Projects the document root's [`WindowProps`](super::document::WindowProps)
/// onto the preview window (B-411).
fn apply_window_props<B: Backend>(
    ui: &mut Ui<B>,
    widget: WidgetId,
    doc: &DesignDocument,
) -> GuiResult<()> {
    ui.set_text(widget, &doc.window.title)?;
    ui.set_size(widget, doc.window.width as i32, doc.window.height as i32)?;
    if let Some(background) = doc.window.background {
        ui.set_background_color(widget, Color::rgb(background.r, background.g, background.b))?;
    }
    Ok(())
}

/// Maps a node's editable properties onto the library `set_*` surface.
/// Fields without a library setter yet (`group_name`, `split_ratio`) are
/// justified in the coverage ledger and applied by neither lane; flow-layout
/// geometry is measured by the host layout root, so the preview projects
/// explicit absolute rectangles only.
fn apply_props<B: Backend>(
    ui: &mut Ui<B>,
    widget: WidgetId,
    node: &super::document::DesignNode,
) -> GuiResult<()> {
    let props = &node.props;

    if let Some(text) = &props.text {
        ui.set_text(widget, text)?;
    }
    if let Some(checked) = props.checked {
        ui.set_checked(widget, checked)?;
    }
    if let Some((min, max)) = props.range {
        ui.set_range(widget, min, max)?;
    }
    if let Some(step) = props.step {
        ui.set_step(widget, step)?;
    }
    if let Some(value) = props.value {
        ui.set_value(widget, value)?;
    }
    if let Some(index) = props.selected_index {
        ui.set_selected_index(widget, index)?;
    }
    if !props.tab_items.is_empty() {
        ui.set_tab_items(widget, &props.tab_items)?;
    }
    if !props.data_list_items.is_empty() {
        ui.set_data_list_items(widget, &props.data_list_items)?;
    }
    if !props.data_grid_rows.is_empty() {
        ui.set_data_grid_rows(widget, &props.data_grid_rows)?;
    }
    if let Some(source) = &props.image_source {
        ui.set_image_source(widget, source)?;
    }
    if let Some(date) = &props.date_value {
        ui.set_date_value(widget, date)?;
    }
    if let Some(url) = &props.link_url {
        ui.set_link_url(widget, url)?;
    }
    if let Some(color) = props.background_color {
        ui.set_background_color(widget, Color::rgb(color.r, color.g, color.b))?;
    }
    if let Some(direction) = props.container_direction {
        let direction: native_gui::ContainerDirection = direction.into();
        ui.set_container_direction(widget, direction)?;
    }
    if props.container_scroll_vertical || props.container_scroll_horizontal {
        ui.set_container_scroll(
            widget,
            props.container_scroll_vertical,
            props.container_scroll_horizontal,
        )?;
    }

    // Geometry: absolute nodes get explicit positions/sizes; flow nodes let
    // the library's layout engine do the measuring.
    if let super::document::LayoutProps::Absolute {
        x,
        y,
        width,
        height,
    } = node.layout
    {
        ui.set_position(widget, x, y)?;
        ui.set_size(widget, width, height)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Diffed auto-refresh (PLAN-004 / B-295)
// ---------------------------------------------------------------------------

/// The applied-command delta since the last preview refresh.
///
/// The shell records every committed command in order; the preview drains the
/// batch, so "per edit batch" is exactly "all commands since the previous
/// refresh tick".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PreviewBatch {
    /// Applied commands, in commit order. A gesture contributes one command
    /// per emitted step; the batch is where coalescing happens.
    pub commands: Vec<EditorCommand>,
    /// The document was replaced wholesale (New/Open/Recover): an open
    /// preview must run the full rebuild instead of diffing.
    pub rebuild: bool,
}

impl PreviewBatch {
    /// True when there is nothing for a preview to apply.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty() && !self.rebuild
    }
}

/// One diffed refresh operation, coalesced per node and field.
///
/// Values are not baked in: each operation reads the node's final state from
/// the document when it is applied, so the operation list stays a pure
/// function of the commands while the projected result matches the
/// full-rebuild oracle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchOp {
    /// Build the widget for a node the batch added (properties and geometry
    /// included).
    Create { node_id: NodeId },
    /// Remove the widget subtree for a node the batch removed.
    Remove { node_id: NodeId },
    /// Attach a freshly created node under its document parent.
    Attach { node_id: NodeId },
    /// Move an existing node's widget under its new document parent.
    Reparent { node_id: NodeId },
    /// `set_text` (window nodes project the window title).
    SetText { node_id: NodeId },
    /// `set_checked`.
    SetChecked { node_id: NodeId },
    /// `set_range`.
    SetRange { node_id: NodeId },
    /// `set_step`.
    SetStep { node_id: NodeId },
    /// `set_value`.
    SetValue { node_id: NodeId },
    /// `set_selected_index`.
    SetSelectedIndex { node_id: NodeId },
    /// `set_tab_items`.
    SetTabItems { node_id: NodeId },
    /// `set_data_list_items`.
    SetDataListItems { node_id: NodeId },
    /// `set_data_grid_rows`.
    SetDataGridRows { node_id: NodeId },
    /// `set_image_source`.
    SetImageSource { node_id: NodeId },
    /// `set_date_value`.
    SetDateValue { node_id: NodeId },
    /// `set_link_url`.
    SetLinkUrl { node_id: NodeId },
    /// `set_background_color`.
    SetBackgroundColor { node_id: NodeId },
    /// `set_container_direction`.
    SetContainerDirection { node_id: NodeId },
    /// `set_container_scroll` (both axes from the node's final state).
    SetContainerScroll { node_id: NodeId },
    /// `set_position` for an absolute-layout node.
    SetPosition { node_id: NodeId },
    /// `set_size` for an absolute-layout node.
    SetSize { node_id: NodeId },
}

/// Coalesces one applied-command batch into the minimal refresh operation
/// list (PLAN-004 / B-295).
///
/// Coalescing rules, applied in order:
///
/// - repeated commands for the same node and property collapse into one
///   operation (a drag emits a `MoveNode` per pointer move);
/// - operations on nodes the batch created collapse into their `Create`
///   (applying it re-reads the final document state);
/// - operations on nodes the batch removed collapse into their `Remove`;
/// - a node both removed and re-added inside the batch (an undo/redo pair)
///   leaves the live widget untouched and cancels both operations.
///
/// `z` reorders and the model-only fields (`group_name`, `split_ratio`) have
/// no library setter and are not projected; the full-build path ignores them
/// too, so the two paths stay in agreement.
pub fn patch_ops(commands: &[EditorCommand]) -> Vec<PatchOp> {
    let mut creates: Vec<(NodeId, Option<NodeId>)> = Vec::new();
    let mut create_ids: HashSet<NodeId> = HashSet::new();
    let mut remove_roots: Vec<NodeId> = Vec::new();
    let mut removed_ids: HashSet<NodeId> = HashSet::new();
    let mut removed_parents = HashMap::new();
    let mut sets: Vec<PatchOp> = Vec::new();
    let mut set_keys: HashSet<(NodeId, u8)> = HashSet::new();
    let mut reparents: Vec<NodeId> = Vec::new();
    let mut reparent_seen: HashSet<NodeId> = HashSet::new();

    fn flatten<'a>(commands: &'a [EditorCommand], out: &mut Vec<&'a EditorCommand>) {
        for command in commands {
            if let EditorCommand::EditGroup(children) = command {
                flatten(children, out);
            } else {
                out.push(command);
            }
        }
    }
    let mut flat = Vec::new();
    flatten(commands, &mut flat);
    for command in flat {
        match command {
            EditorCommand::EditGroup(_) => unreachable!("flattened above"),
            EditorCommand::AddNode { nodes, .. } => {
                for node in nodes {
                    if create_ids.insert(node.id) {
                        creates.push((node.id, node.parent));
                    }
                }
            }
            EditorCommand::RemoveNode { nodes, .. } => {
                for node in nodes {
                    remove_roots.push(node.id);
                    removed_parents.insert(node.id, node.parent);
                    removed_ids.insert(node.id);
                }
            }
            EditorCommand::MoveNode { id, .. } => {
                push_set(
                    &mut sets,
                    &mut set_keys,
                    PatchOp::SetPosition { node_id: *id },
                );
            }
            EditorCommand::ResizeNode { id, .. } => {
                push_set(
                    &mut sets,
                    &mut set_keys,
                    PatchOp::SetPosition { node_id: *id },
                );
                push_set(&mut sets, &mut set_keys, PatchOp::SetSize { node_id: *id });
            }
            EditorCommand::SetProp { id, field, .. } => {
                if let Some(op) = field_op(*field, *id) {
                    push_set(&mut sets, &mut set_keys, op);
                }
            }
            EditorCommand::ReparentNode {
                id,
                old_parent,
                new_parent,
                ..
            } => {
                if old_parent != new_parent && reparent_seen.insert(*id) {
                    reparents.push(*id);
                }
            }
            // There is no native z setter. The shell requests a full preview
            // rebuild for ReorderZ, using stacking_order above.
            EditorCommand::ReorderZ { .. } => {}
            EditorCommand::SetLayout {
                id,
                new: LayoutProps::Absolute { .. },
                ..
            } => {
                push_set(
                    &mut sets,
                    &mut set_keys,
                    PatchOp::SetPosition { node_id: *id },
                );
                push_set(&mut sets, &mut set_keys, PatchOp::SetSize { node_id: *id });
            }
            // Flow-layout metadata has no corresponding shared Ui setter yet.
            EditorCommand::SetLayout { .. } => {}
        }
    }

    // A node removed and re-added inside the batch never left the widget
    // graph: an undo/redo pair collapses to nothing.
    let cancelled: HashSet<NodeId> = removed_ids.intersection(&create_ids).copied().collect();

    let mut ops = Vec::new();
    for id in &remove_roots {
        if create_ids.contains(id)
            || cancelled.contains(id)
            || removed_parents
                .get(id)
                .copied()
                .flatten()
                .is_some_and(|p| removed_ids.contains(&p) && !cancelled.contains(&p))
        {
            continue;
        }
        ops.push(PatchOp::Remove { node_id: *id });
    }
    for (id, parent) in order_creates(&creates) {
        if cancelled.contains(&id) {
            continue;
        }
        ops.push(PatchOp::Create { node_id: id });
        if parent.is_some() {
            ops.push(PatchOp::Attach { node_id: id });
        }
    }
    for op in sets {
        let id = op_node_id(&op);
        if create_ids.contains(&id) || removed_ids.contains(&id) {
            continue;
        }
        ops.push(op);
    }
    for id in reparents {
        if create_ids.contains(&id) || removed_ids.contains(&id) {
            continue;
        }
        ops.push(PatchOp::Reparent { node_id: id });
    }
    ops
}

/// Orders created nodes parents-first (a payload is normally already in
/// document order; the walk keeps a hand-built batch safe).
fn order_creates(creates: &[(NodeId, Option<NodeId>)]) -> Vec<(NodeId, Option<NodeId>)> {
    let ids: HashSet<NodeId> = creates.iter().map(|(id, _)| *id).collect();
    let mut ordered = Vec::with_capacity(creates.len());
    let mut placed: HashSet<NodeId> = HashSet::new();
    loop {
        let mut progressed = false;
        for entry in creates {
            if placed.contains(&entry.0) {
                continue;
            }
            let parent_ready = entry
                .1
                .is_none_or(|parent| !ids.contains(&parent) || placed.contains(&parent));
            if parent_ready {
                placed.insert(entry.0);
                ordered.push(*entry);
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    for entry in creates {
        if !placed.contains(&entry.0) {
            ordered.push(*entry);
        }
    }
    ordered
}

/// Maps one editable field to its refresh operation. `group_name` and
/// `split_ratio` are model-only (the shared `Ui` has no setter), so neither
/// preview path projects them; the coverage ledger justifies the gap.
fn field_op(field: PropField, node_id: NodeId) -> Option<PatchOp> {
    Some(match field {
        PropField::Text => PatchOp::SetText { node_id },
        PropField::Checked => PatchOp::SetChecked { node_id },
        PropField::Range => PatchOp::SetRange { node_id },
        PropField::Step => PatchOp::SetStep { node_id },
        PropField::Value => PatchOp::SetValue { node_id },
        PropField::SelectedIndex => PatchOp::SetSelectedIndex { node_id },
        PropField::TabItems => PatchOp::SetTabItems { node_id },
        PropField::DataListItems => PatchOp::SetDataListItems { node_id },
        PropField::DataGridRows => PatchOp::SetDataGridRows { node_id },
        PropField::ImageSource => PatchOp::SetImageSource { node_id },
        PropField::DateValue => PatchOp::SetDateValue { node_id },
        PropField::LinkUrl => PatchOp::SetLinkUrl { node_id },
        PropField::BackgroundColor => PatchOp::SetBackgroundColor { node_id },
        PropField::ContainerDirection => PatchOp::SetContainerDirection { node_id },
        PropField::ContainerScrollVertical | PropField::ContainerScrollHorizontal => {
            PatchOp::SetContainerScroll { node_id }
        }
        PropField::GroupName | PropField::SplitRatio => return None,
    })
}

/// Adds one set operation unless the batch already carries the same
/// (node, property) pair.
fn push_set(sets: &mut Vec<PatchOp>, keys: &mut HashSet<(NodeId, u8)>, op: PatchOp) {
    if keys.insert((op_node_id(&op), op_tag(&op))) {
        sets.push(op);
    }
}

/// The node every operation targets.
fn op_node_id(op: &PatchOp) -> NodeId {
    match *op {
        PatchOp::Create { node_id }
        | PatchOp::Remove { node_id }
        | PatchOp::Attach { node_id }
        | PatchOp::Reparent { node_id }
        | PatchOp::SetText { node_id }
        | PatchOp::SetChecked { node_id }
        | PatchOp::SetRange { node_id }
        | PatchOp::SetStep { node_id }
        | PatchOp::SetValue { node_id }
        | PatchOp::SetSelectedIndex { node_id }
        | PatchOp::SetTabItems { node_id }
        | PatchOp::SetDataListItems { node_id }
        | PatchOp::SetDataGridRows { node_id }
        | PatchOp::SetImageSource { node_id }
        | PatchOp::SetDateValue { node_id }
        | PatchOp::SetLinkUrl { node_id }
        | PatchOp::SetBackgroundColor { node_id }
        | PatchOp::SetContainerDirection { node_id }
        | PatchOp::SetContainerScroll { node_id }
        | PatchOp::SetPosition { node_id }
        | PatchOp::SetSize { node_id } => node_id,
    }
}

/// Stable tag per operation kind, for (node, kind) coalescing.
fn op_tag(op: &PatchOp) -> u8 {
    match op {
        PatchOp::Create { .. } => 0,
        PatchOp::Remove { .. } => 1,
        PatchOp::Attach { .. } => 2,
        PatchOp::Reparent { .. } => 3,
        PatchOp::SetText { .. } => 4,
        PatchOp::SetChecked { .. } => 5,
        PatchOp::SetRange { .. } => 6,
        PatchOp::SetStep { .. } => 7,
        PatchOp::SetValue { .. } => 8,
        PatchOp::SetSelectedIndex { .. } => 9,
        PatchOp::SetTabItems { .. } => 10,
        PatchOp::SetDataListItems { .. } => 11,
        PatchOp::SetDataGridRows { .. } => 12,
        PatchOp::SetImageSource { .. } => 13,
        PatchOp::SetDateValue { .. } => 14,
        PatchOp::SetLinkUrl { .. } => 15,
        PatchOp::SetBackgroundColor { .. } => 16,
        PatchOp::SetContainerDirection { .. } => 17,
        PatchOp::SetContainerScroll { .. } => 18,
        PatchOp::SetPosition { .. } => 19,
        PatchOp::SetSize { .. } => 20,
    }
}

/// Applies a coalesced patch to a live preview `Ui`. Operations read the
/// node's final state from `doc`; `ids` stays the authoritative projection
/// (a removal prunes the ids of the vanished subtree).
pub fn apply_patch<B: Backend>(
    ui: &mut Ui<B>,
    doc: &DesignDocument,
    ids: &mut HashMap<NodeId, WidgetId>,
    ops: &[PatchOp],
) -> GuiResult<()> {
    for op in ops {
        match *op {
            PatchOp::Create { node_id } => {
                let Some(node) = doc.find_node(node_id) else {
                    continue;
                };
                let widget = ui.create(node.kind, node.props.text.as_deref())?;
                apply_props(ui, widget, node)?;
                if node.kind == WidgetKind::Window {
                    apply_window_props(ui, widget, doc)?;
                    ui.show(widget)?;
                }
                ids.insert(node_id, widget);
            }
            PatchOp::Remove { node_id } => {
                let Some(widget) = ids.remove(&node_id) else {
                    continue;
                };
                ui.remove(widget)?;
                // Do not prune unrelated removed roots until every native
                // removal ran; otherwise the next root's widget leaks.
            }
            _ => {
                let node_id = op_node_id(op);
                let Some(node) = doc.find_node(node_id) else {
                    continue;
                };
                let Some(widget) = ids.get(&node_id).copied() else {
                    continue;
                };
                apply_prop_op(ui, doc, ids, node, widget, *op)?;
            }
        }
    }
    ids.retain(|id, _| doc.find_node(*id).is_some());
    if !ops.is_empty() {
        apply_preview_layout(ui, doc, ids)?;
    }
    Ok(())
}

/// Applies one property or attachment operation from the node's final state.
fn apply_prop_op<B: Backend>(
    ui: &mut Ui<B>,
    doc: &DesignDocument,
    ids: &HashMap<NodeId, WidgetId>,
    node: &DesignNode,
    widget: WidgetId,
    op: PatchOp,
) -> GuiResult<()> {
    let props = &node.props;
    match op {
        PatchOp::Attach { .. } => {
            if let Some(parent) = node.parent {
                if let Some(parent_widget) = ids.get(&parent).copied() {
                    ui.attach(parent_widget, widget)?;
                }
            }
        }
        PatchOp::Reparent { .. } => {
            if let Some(parent) = node.parent {
                if let Some(parent_widget) = ids.get(&parent).copied() {
                    ui.reparent(widget, parent_widget)?;
                }
            }
        }
        PatchOp::SetText { .. } => {
            // Window nodes project their `WindowProps` title, exactly as the
            // full rebuild does (B-411).
            if node.kind == WidgetKind::Window {
                ui.set_text(widget, &doc.window.title)?;
            } else {
                ui.set_text(widget, props.text.as_deref().unwrap_or_default())?;
            }
        }
        PatchOp::SetChecked { .. } => {
            if let Some(checked) = props.checked {
                ui.set_checked(widget, checked)?;
            }
        }
        PatchOp::SetRange { .. } => {
            if let Some((min, max)) = props.range {
                ui.set_range(widget, min, max)?;
            }
        }
        PatchOp::SetStep { .. } => {
            if let Some(step) = props.step {
                ui.set_step(widget, step)?;
            }
        }
        PatchOp::SetValue { .. } => {
            if let Some(value) = props.value {
                ui.set_value(widget, value)?;
            }
        }
        PatchOp::SetSelectedIndex { .. } => {
            if let Some(index) = props.selected_index {
                ui.set_selected_index(widget, index)?;
            }
        }
        PatchOp::SetTabItems { .. } => {
            if !props.tab_items.is_empty() {
                ui.set_tab_items(widget, &props.tab_items)?;
            }
        }
        PatchOp::SetDataListItems { .. } => {
            if !props.data_list_items.is_empty() {
                ui.set_data_list_items(widget, &props.data_list_items)?;
            }
        }
        PatchOp::SetDataGridRows { .. } => {
            if !props.data_grid_rows.is_empty() {
                ui.set_data_grid_rows(widget, &props.data_grid_rows)?;
            }
        }
        PatchOp::SetImageSource { .. } => {
            if let Some(source) = &props.image_source {
                ui.set_image_source(widget, source)?;
            }
        }
        PatchOp::SetDateValue { .. } => {
            if let Some(date) = &props.date_value {
                ui.set_date_value(widget, date)?;
            }
        }
        PatchOp::SetLinkUrl { .. } => {
            if let Some(url) = &props.link_url {
                ui.set_link_url(widget, url)?;
            }
        }
        PatchOp::SetBackgroundColor { .. } => {
            if let Some(color) = props.background_color {
                ui.set_background_color(widget, Color::rgb(color.r, color.g, color.b))?;
            }
        }
        PatchOp::SetContainerDirection { .. } => {
            if let Some(direction) = props.container_direction {
                let direction: native_gui::ContainerDirection = direction.into();
                ui.set_container_direction(widget, direction)?;
            }
        }
        PatchOp::SetContainerScroll { .. } => {
            ui.set_container_scroll(
                widget,
                props.container_scroll_vertical,
                props.container_scroll_horizontal,
            )?;
        }
        PatchOp::SetPosition { .. } => {
            if let LayoutProps::Absolute { x, y, .. } = node.layout {
                let (x, y) = parent_local_position(doc, node, (x, y));
                ui.set_position(widget, x, y)?;
            }
        }
        PatchOp::SetSize { .. } => {
            if let LayoutProps::Absolute { width, height, .. } = node.layout {
                ui.set_size(widget, width, height)?;
            }
        }
        PatchOp::Create { .. } | PatchOp::Remove { .. } => {}
    }
    Ok(())
}

/// A live preview of one document: the projected widget graph plus the
/// `NodeId` → `WidgetId` mapping the diffed refresh path updates in place.
#[derive(Debug, Default)]
pub struct PreviewSession {
    ids: HashMap<NodeId, WidgetId>,
}

impl PreviewSession {
    /// Opens a preview with the full-rebuild path (the fallback oracle) and
    /// records the projection so later refreshes can diff.
    pub fn open<B: Backend>(ui: &mut Ui<B>, doc: &DesignDocument) -> GuiResult<Self> {
        let ids = apply_preview(ui, doc)?;
        Ok(Self { ids })
    }

    /// The widget a node projects to.
    pub fn widget_id(&self, node_id: NodeId) -> Option<WidgetId> {
        self.ids.get(&node_id).copied()
    }

    /// The widget of the document's window root.
    pub fn window_widget(&self, doc: &DesignDocument) -> Option<WidgetId> {
        doc.window_node()
            .and_then(|window| self.widget_id(window.id))
    }

    /// Number of projected nodes.
    pub fn node_count(&self) -> usize {
        self.ids.len()
    }

    /// Applies one applied-command batch as coalesced diffed operations and
    /// returns the operations that ran. Widget identity survives: only nodes
    /// the batch added or removed create or destroy widgets.
    pub fn refresh<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        doc: &DesignDocument,
        commands: &[EditorCommand],
    ) -> GuiResult<Vec<PatchOp>> {
        let ops = patch_ops(commands);
        apply_patch(ui, doc, &mut self.ids, &ops)?;
        Ok(ops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::WidgetId;

    fn sign_in_doc() -> DesignDocument {
        let mut doc = DesignDocument::new("Sign in");
        let root = doc.window_node().map(|window| window.id).unwrap();
        let container = doc.add_node(super::super::document::DesignNode::new(
            NodeId(0),
            WidgetKind::Container,
            Some(root),
        ));
        doc.find_node_mut(container).unwrap().layout =
            super::super::document::LayoutProps::Absolute {
                x: 0,
                y: 0,
                width: 480,
                height: 360,
            };
        let label = doc.add_node(super::super::document::DesignNode::new(
            NodeId(0),
            WidgetKind::Label,
            Some(container),
        ));
        doc.find_node_mut(label).unwrap().props.text = Some("Username".to_owned());
        doc
    }

    #[test]
    fn topo_order_puts_parents_first() {
        let doc = sign_in_doc();
        let order = topo_order(&doc);
        let root = doc.window_node().map(|window| window.id).unwrap();
        let positions: HashMap<NodeId, usize> = order
            .iter()
            .enumerate()
            .map(|(index, id)| (*id, index))
            .collect();
        for node in &doc.nodes {
            if let Some(parent) = node.parent {
                assert!(
                    positions[&parent] < positions[&node.id],
                    "parent must precede child"
                );
            }
        }
        assert_eq!(order[0], root);
    }

    #[test]
    fn preview_ops_cover_create_attach_and_show() {
        let doc = sign_in_doc();
        let ops = preview_ops(&doc);
        assert!(ops.iter().any(|op| matches!(op, PreviewOp::Show { .. })));
        assert!(
            ops.iter()
                .filter(|op| matches!(op, PreviewOp::Attach { .. }))
                .count()
                == 2
        );
        assert!(
            ops.iter()
                .filter(|op| matches!(op, PreviewOp::Create { .. }))
                .count()
                == 3
        );
    }

    #[test]
    fn apply_preview_builds_the_widget_graph_on_mock() {
        let doc = sign_in_doc();
        let mut ui = Ui::new(MockBackend::default());
        let ids = apply_preview(&mut ui, &doc).expect("preview applies");

        let root = doc.window_node().map(|window| window.id).unwrap();
        let window_widget: WidgetId = ids[&root];
        assert!(ui.backend().shown.contains(&window_widget));

        // 3 nodes, 2 attaches, all created.
        assert_eq!(ui.widget_count(), 3);
        for node in &doc.nodes {
            let widget = ids[&node.id];
            let spec = ui.widget(widget).expect("widget exists");
            assert_eq!(spec.kind, node.kind);
            assert!(spec.parent.is_some() || node.parent.is_none());
        }
    }

    /// B-411: the window the preview shows carries the designed title, size,
    /// and background instead of the node-era defaults.
    #[test]
    fn window_props_project_title_size_and_background() {
        use super::super::document::Rgb;

        let mut doc = DesignDocument::new("Projected");
        doc.window.width = 800;
        doc.window.height = 600;
        doc.window.background = Some(Rgb {
            r: 10,
            g: 20,
            b: 30,
        });

        let mut ui = Ui::new(MockBackend::default());
        let ids = apply_preview(&mut ui, &doc).expect("preview applies");
        let window = doc.window_node().map(|node| node.id).unwrap();
        let spec = ui.widget(ids[&window]).expect("window spec exists");
        assert_eq!(spec.text.as_deref(), Some("Projected"));
        assert_eq!(spec.size, Some((800, 600)));
        assert_eq!(spec.background_color, Some(Color::rgb(10, 20, 30)));
    }

    /// B-411: `Tabs` pages are projected instead of being skipped.
    #[test]
    fn tab_items_project_to_the_tabs_widget() {
        use super::super::document::DesignNode;

        let mut doc = DesignDocument::new("Tabbed");
        let root = doc.window_node().map(|window| window.id).unwrap();
        let tabs = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Tabs, Some(root)));
        doc.find_node_mut(tabs).unwrap().props.tab_items = vec!["One".to_owned(), "Two".to_owned()];

        let mut ui = Ui::new(MockBackend::default());
        let ids = apply_preview(&mut ui, &doc).expect("preview applies");
        let spec = ui.widget(ids[&tabs]).expect("tabs spec exists");
        assert_eq!(spec.tab_items, vec!["One".to_owned(), "Two".to_owned()]);
    }

    // --- PLAN-004 / B-295: diffed auto-refresh ---------------------------

    use super::super::commands::{PropValue, Rect};
    use super::super::document::Direction;

    /// Places a node the way the shell does: mint an id, fix the geometry and
    /// stacking, apply the matching `AddNode` command, and hand both back.
    fn place_node(
        doc: &mut DesignDocument,
        kind: WidgetKind,
        x: i32,
        y: i32,
    ) -> (NodeId, EditorCommand) {
        let root = doc.window_node().map(|window| window.id).unwrap();
        let id = doc.mint_id();
        let mut node = DesignNode::new(id, kind, Some(root));
        node.layout = LayoutProps::Absolute {
            x,
            y,
            width: 120,
            height: 32,
        };
        node.z = doc.next_z(Some(root));
        let command = EditorCommand::AddNode {
            nodes: vec![node],
            index: doc.nodes.len(),
        };
        command.apply(doc);
        (id, command)
    }

    #[test]
    fn patch_ops_place_a_node_as_create_and_attach() {
        let mut doc = DesignDocument::new("Patch");
        let (id, command) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        assert_eq!(
            patch_ops(&[command]),
            vec![
                PatchOp::Create { node_id: id },
                PatchOp::Attach { node_id: id },
            ]
        );
    }

    #[test]
    fn patch_ops_coalesce_a_drag_into_one_set_position() {
        let mut doc = DesignDocument::new("Patch");
        let (id, _) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        let commands: Vec<EditorCommand> = (1..=8)
            .map(|step| EditorCommand::MoveNode {
                id,
                from: ((step - 1) * 8, 0),
                to: (step * 8, 0),
            })
            .collect();
        assert_eq!(
            patch_ops(&commands),
            vec![PatchOp::SetPosition { node_id: id }],
            "the whole gesture is one set_position"
        );
    }

    #[test]
    fn patch_ops_project_absolute_set_layout_changes() {
        let mut doc = DesignDocument::new("Patch");
        let (id, _) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        let command = EditorCommand::SetLayout {
            id,
            old: LayoutProps::Absolute {
                x: 16,
                y: 16,
                width: 120,
                height: 32,
            },
            new: LayoutProps::Absolute {
                x: 24,
                y: 28,
                width: 140,
                height: 40,
            },
        };

        assert_eq!(
            patch_ops(&[command]),
            vec![
                PatchOp::SetPosition { node_id: id },
                PatchOp::SetSize { node_id: id },
            ]
        );
    }

    #[test]
    fn patch_ops_coalesce_repeated_property_edits() {
        let mut doc = DesignDocument::new("Patch");
        let (id, _) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        let commands = vec![
            EditorCommand::SetProp {
                id,
                field: PropField::Text,
                old: None,
                new: Some(PropValue::Text("A".to_owned())),
            },
            EditorCommand::SetProp {
                id,
                field: PropField::Text,
                old: Some(PropValue::Text("A".to_owned())),
                new: Some(PropValue::Text("B".to_owned())),
            },
            EditorCommand::SetProp {
                id,
                field: PropField::Checked,
                old: None,
                new: Some(PropValue::Checked(true)),
            },
        ];
        assert_eq!(
            patch_ops(&commands),
            vec![
                PatchOp::SetText { node_id: id },
                PatchOp::SetChecked { node_id: id },
            ],
            "one operation per node and field"
        );
    }

    #[test]
    fn patch_ops_map_each_projected_field_and_skip_model_only_fields() {
        let mut doc = DesignDocument::new("Patch");
        let (id, _) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        let op = |field: PropField| {
            patch_ops(&[EditorCommand::SetProp {
                id,
                field,
                old: None,
                new: None,
            }])
            .into_iter()
            .next()
        };
        assert_eq!(op(PropField::Text), Some(PatchOp::SetText { node_id: id }));
        assert_eq!(
            op(PropField::Checked),
            Some(PatchOp::SetChecked { node_id: id })
        );
        assert_eq!(
            op(PropField::Range),
            Some(PatchOp::SetRange { node_id: id })
        );
        assert_eq!(op(PropField::Step), Some(PatchOp::SetStep { node_id: id }));
        assert_eq!(
            op(PropField::Value),
            Some(PatchOp::SetValue { node_id: id })
        );
        assert_eq!(
            op(PropField::SelectedIndex),
            Some(PatchOp::SetSelectedIndex { node_id: id })
        );
        assert_eq!(
            op(PropField::TabItems),
            Some(PatchOp::SetTabItems { node_id: id })
        );
        assert_eq!(
            op(PropField::DataListItems),
            Some(PatchOp::SetDataListItems { node_id: id })
        );
        assert_eq!(
            op(PropField::DataGridRows),
            Some(PatchOp::SetDataGridRows { node_id: id })
        );
        assert_eq!(
            op(PropField::ImageSource),
            Some(PatchOp::SetImageSource { node_id: id })
        );
        assert_eq!(
            op(PropField::DateValue),
            Some(PatchOp::SetDateValue { node_id: id })
        );
        assert_eq!(
            op(PropField::LinkUrl),
            Some(PatchOp::SetLinkUrl { node_id: id })
        );
        assert_eq!(
            op(PropField::BackgroundColor),
            Some(PatchOp::SetBackgroundColor { node_id: id })
        );
        assert_eq!(
            op(PropField::ContainerDirection),
            Some(PatchOp::SetContainerDirection { node_id: id })
        );
        assert_eq!(
            op(PropField::ContainerScrollVertical),
            Some(PatchOp::SetContainerScroll { node_id: id })
        );
        assert_eq!(
            op(PropField::ContainerScrollHorizontal),
            Some(PatchOp::SetContainerScroll { node_id: id })
        );
        // Model-only fields and `z` have no library setter: neither preview
        // path projects them (coverage ledger).
        assert_eq!(op(PropField::GroupName), None);
        assert_eq!(op(PropField::SplitRatio), None);
        assert!(patch_ops(&[EditorCommand::ReorderZ {
            id,
            old_z: 0,
            new_z: 3
        }])
        .is_empty());
    }

    #[test]
    fn patch_ops_cancel_remove_then_add_pairs() {
        let mut doc = DesignDocument::new("Patch");
        let (_, add) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        let EditorCommand::AddNode { nodes, .. } = add.clone() else {
            panic!("placement emits AddNode");
        };
        let remove = EditorCommand::RemoveNode { nodes, index: 1 };
        // remove(X) then add(X) (an undo/redo pair inside one batch) and
        // add(X) then remove(X) both leave the live widget untouched.
        assert!(patch_ops(&[remove.clone(), add.clone()]).is_empty());
        assert!(patch_ops(&[add, remove]).is_empty());
    }

    #[test]
    fn patch_ops_drop_work_for_nodes_the_batch_removed() {
        let mut doc = DesignDocument::new("Patch");
        let (id, add) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        let EditorCommand::AddNode { nodes, .. } = add else {
            panic!("placement emits AddNode");
        };
        let remove = EditorCommand::RemoveNode { nodes, index: 1 };
        let moved = EditorCommand::MoveNode {
            id,
            from: (16, 16),
            to: (64, 64),
        };
        assert_eq!(
            patch_ops(&[moved, remove]),
            vec![PatchOp::Remove { node_id: id }],
            "a set for a removed node collapses into the removal"
        );
    }

    #[test]
    fn patch_ops_order_creates_parents_first() {
        let mut doc = DesignDocument::new("Patch");
        let root = doc.window_node().map(|window| window.id).unwrap();
        let parent_id = doc.mint_id();
        let child_id = doc.mint_id();
        let mut parent = DesignNode::new(parent_id, WidgetKind::Container, Some(root));
        parent.layout = LayoutProps::Absolute {
            x: 0,
            y: 0,
            width: 200,
            height: 120,
        };
        let mut child = DesignNode::new(child_id, WidgetKind::Label, Some(parent_id));
        child.layout = LayoutProps::Absolute {
            x: 8,
            y: 8,
            width: 80,
            height: 20,
        };
        // The payload is deliberately child-first: the coalescer restores the
        // parents-first order the create path needs.
        let command = EditorCommand::AddNode {
            nodes: vec![child, parent],
            index: 1,
        };
        assert_eq!(
            patch_ops(&[command]),
            vec![
                PatchOp::Create { node_id: parent_id },
                PatchOp::Attach { node_id: parent_id },
                PatchOp::Create { node_id: child_id },
                PatchOp::Attach { node_id: child_id },
            ]
        );
    }

    #[test]
    fn refresh_updates_props_in_place_without_rebuilding() {
        let mut doc = DesignDocument::new("Refresh");
        let (id, _) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        let mut ui = Ui::new(MockBackend::default());
        let mut session = PreviewSession::open(&mut ui, &doc).expect("open");
        let widget = session.widget_id(id).expect("projected");
        let count = ui.widget_count();

        let command = EditorCommand::SetProp {
            id,
            field: PropField::Text,
            old: None,
            new: Some(PropValue::Text("Launch".to_owned())),
        };
        command.apply(&mut doc);
        let ops = session.refresh(&mut ui, &doc, &[command]).expect("refresh");
        assert_eq!(ops, vec![PatchOp::SetText { node_id: id }]);
        assert_eq!(ui.widget_count(), count, "no widget was created or removed");
        assert_eq!(session.widget_id(id), Some(widget), "identity is stable");
        assert_eq!(ui.widget(widget).unwrap().text.as_deref(), Some("Launch"));
    }

    #[test]
    fn refresh_coalesces_a_drag_and_keeps_widget_identity() {
        let mut doc = DesignDocument::new("Refresh");
        let (id, _) = place_node(&mut doc, WidgetKind::Button, 16, 16);
        let mut ui = Ui::new(MockBackend::default());
        let mut session = PreviewSession::open(&mut ui, &doc).expect("open");
        let widget = session.widget_id(id).expect("projected");
        let count = ui.widget_count();

        let mut from = (16, 16);
        let mut commands = Vec::new();
        for step in 1..=6 {
            let to = (16 + step * 8, 16 + step * 4);
            commands.push(EditorCommand::MoveNode { id, from, to });
            from = to;
        }
        for command in &commands {
            command.apply(&mut doc);
        }
        let ops = session.refresh(&mut ui, &doc, &commands).expect("refresh");
        assert_eq!(ops, vec![PatchOp::SetPosition { node_id: id }]);
        assert_eq!(ui.widget_count(), count, "a drag creates nothing");
        assert_eq!(session.widget_id(id), Some(widget));
        assert_eq!(ui.widget(widget).unwrap().position, Some(from));
    }

    #[test]
    fn refresh_removes_a_subtree_and_prunes_the_projection() {
        let mut doc = DesignDocument::new("Refresh");
        let (container, _) = place_node(&mut doc, WidgetKind::Container, 0, 0);
        let mut ui = Ui::new(MockBackend::default());
        let mut session = PreviewSession::open(&mut ui, &doc).expect("open");
        assert_eq!(ui.widget_count(), 2, "window + container");

        let mut child = DesignNode::new(doc.mint_id(), WidgetKind::Label, Some(container));
        child.layout = LayoutProps::Absolute {
            x: 8,
            y: 8,
            width: 80,
            height: 20,
        };
        let child_id = child.id;
        let add_child = EditorCommand::AddNode {
            nodes: vec![child],
            index: doc.nodes.len(),
        };
        add_child.clone().apply(&mut doc);
        session
            .refresh(&mut ui, &doc, &[add_child])
            .expect("child refresh");
        assert_eq!(ui.widget_count(), 3);

        let removed = doc.remove_subtree(container);
        let remove = EditorCommand::RemoveNode {
            nodes: removed,
            index: 1,
        };
        let ops = session.refresh(&mut ui, &doc, &[remove]).expect("refresh");
        assert_eq!(ops, vec![PatchOp::Remove { node_id: container }]);
        assert_eq!(ui.widget_count(), 1, "the cascade removed the child too");
        assert!(session.widget_id(container).is_none(), "root pruned");
        assert!(session.widget_id(child_id).is_none(), "descendant pruned");
    }

    #[test]
    fn refresh_reparents_a_widget_between_containers() {
        let mut doc = DesignDocument::new("Refresh");
        let (left, _) = place_node(&mut doc, WidgetKind::Container, 0, 0);
        let (right, _) = place_node(&mut doc, WidgetKind::Container, 200, 0);
        let mut child = DesignNode::new(doc.mint_id(), WidgetKind::Label, Some(left));
        child.layout = LayoutProps::Absolute {
            x: 8,
            y: 8,
            width: 80,
            height: 20,
        };
        let child_id = child.id;
        let add = EditorCommand::AddNode {
            nodes: vec![child],
            index: doc.nodes.len(),
        };

        let mut ui = Ui::new(MockBackend::default());
        let mut session = PreviewSession::open(&mut ui, &doc).expect("open");
        add.clone().apply(&mut doc);
        session.refresh(&mut ui, &doc, &[add]).expect("refresh");
        let child_widget = session.widget_id(child_id).expect("projected");
        let right_widget = session.widget_id(right).expect("projected");
        assert_eq!(
            ui.widget(child_widget).unwrap().parent,
            session.widget_id(left)
        );

        let reparent = EditorCommand::ReparentNode {
            id: child_id,
            old_parent: Some(left),
            new_parent: Some(right),
            old_z: 0,
            new_z: 1,
        };
        reparent.clone().apply(&mut doc);
        let ops = session
            .refresh(&mut ui, &doc, &[reparent])
            .expect("refresh");
        assert_eq!(ops, vec![PatchOp::Reparent { node_id: child_id }]);
        assert_eq!(ui.widget(child_widget).unwrap().parent, Some(right_widget));
        assert_eq!(
            session.widget_id(child_id),
            Some(child_widget),
            "identity survives a reparent"
        );
    }

    /// The incremental path must converge on what a from-scratch build
    /// produces: same kinds, effective text, geometry, and parent structure
    /// for every node, after several batches of mixed edits.
    #[test]
    fn incremental_refresh_converges_to_the_full_rebuild_oracle() {
        let mut doc = DesignDocument::new("Converge");
        let mut ui = Ui::new(MockBackend::default());
        let mut session = PreviewSession::open(&mut ui, &doc).expect("open");

        // Batch 1: two placements in one frame.
        let (container, add_container) = place_node(&mut doc, WidgetKind::Container, 0, 0);
        let (button, add_button) = place_node(&mut doc, WidgetKind::Button, 32, 48);
        session
            .refresh(&mut ui, &doc, &[add_container, add_button])
            .expect("placements");

        // Batch 2: property and geometry edits.
        let commands = vec![
            EditorCommand::SetProp {
                id: container,
                field: PropField::ContainerDirection,
                old: None,
                new: Some(PropValue::ContainerDirection(Direction::Vertical)),
            },
            EditorCommand::SetProp {
                id: button,
                field: PropField::Text,
                old: None,
                new: Some(PropValue::Text("Go".to_owned())),
            },
            EditorCommand::MoveNode {
                id: button,
                from: (32, 48),
                to: (48, 64),
            },
            EditorCommand::ResizeNode {
                id: button,
                from: Rect {
                    x: 48,
                    y: 64,
                    width: 120,
                    height: 32,
                },
                to: Rect {
                    x: 48,
                    y: 64,
                    width: 160,
                    height: 40,
                },
            },
        ];
        for command in &commands {
            command.apply(&mut doc);
        }
        session.refresh(&mut ui, &doc, &commands).expect("edits");

        let mut placed_oracle_ui = Ui::new(MockBackend::default());
        let placed_oracle_ids = apply_preview(&mut placed_oracle_ui, &doc).expect("placed oracle");
        for node in &doc.nodes {
            let live_spec = ui.widget(session.widget_id(node.id).unwrap()).unwrap();
            let oracle_spec = placed_oracle_ui
                .widget(placed_oracle_ids[&node.id])
                .unwrap();
            assert_eq!(live_spec.position, oracle_spec.position);
            assert_eq!(live_spec.size, oracle_spec.size);
            if node.kind != WidgetKind::Window {
                if let LayoutProps::Absolute {
                    x,
                    y,
                    width,
                    height,
                } = node.layout
                {
                    assert_eq!(live_spec.position, Some((x, y)));
                    assert_eq!(live_spec.size, Some((width, height)));
                }
            }
        }

        // Batch 3: delete the button subtree again.
        let removed = doc.remove_subtree(button);
        let remove = EditorCommand::RemoveNode {
            nodes: removed,
            index: 1,
        };
        session.refresh(&mut ui, &doc, &[remove]).expect("removal");

        let mut oracle_ui = Ui::new(MockBackend::default());
        let oracle_ids = apply_preview(&mut oracle_ui, &doc).expect("oracle build");
        assert_eq!(session.node_count(), doc.nodes.len());
        for node in &doc.nodes {
            let live = session.widget_id(node.id).expect("projected node");
            let live_spec = ui.widget(live).expect("live spec");
            let oracle_spec = oracle_ui.widget(oracle_ids[&node.id]).expect("oracle spec");
            assert_eq!(live_spec.kind, oracle_spec.kind, "kind #{}", node.id.0);
            assert_eq!(
                live_spec.text.as_deref().unwrap_or_default(),
                oracle_spec.text.as_deref().unwrap_or_default(),
                "text #{}",
                node.id.0
            );
            assert_eq!(live_spec.position, oracle_spec.position, "position");
            assert_eq!(live_spec.size, oracle_spec.size, "size");
            match node.parent {
                Some(parent) => assert_eq!(live_spec.parent, session.widget_id(parent)),
                None => assert_eq!(live_spec.parent, None),
            }
        }
    }
}
