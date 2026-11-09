//! Shared editor shell reducer (B-411).
//!
//! The pointer, selection, inspector, undo/redo, and save/load logic behind
//! both the native editor (`examples/gui_wysiwyg_editor.rs`) and the headless
//! walkthrough (`examples/mock_wysiwyg_editor.rs`). Extracting it into the
//! core means the walkthrough exercises the *shipped* interaction state
//! machine and command history instead of a parallel test-only path — the
//! gap the post-M16 critical review flagged.
//!
//! Everything here is pure Rust over the design model; the native shell only
//! forwards `UiEvent`s and renders `scene()`.

use std::path::{Path, PathBuf};

use native_gui::{CanvasPrimitive, CanvasRect, CanvasScene, Color, WidgetKind};

use super::commands::{EditorCommand, History, PropField, PropValue, DEFAULT_HISTORY_CAP};
use super::document::{DesignDocument, DesignNode, LayoutProps, NodeId};
use super::interaction::{
    hit_handle, hit_test, Handle, Interaction, DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX,
};
use super::journal::{Autosave, Snapshot};
use super::preview::PreviewBatch;

/// Canvas extent in design units (must match the shell's canvas size).
pub const SCENE_WIDTH: i32 = 720;
/// Canvas extent in design units.
pub const SCENE_HEIGHT: i32 = 480;
/// Grab radius around a resize handle, in design units.
pub const HANDLE_GRAB_PX: i32 = 6;
/// Default size of a freshly placed node, in design units.
pub const PLACED_SIZE: (i32, i32) = (120, 32);

/// What the last shell operation did; the native shell turns these into
/// status-line text and dirty flags.
#[derive(Debug, Clone, PartialEq)]
pub enum ShellNotice {
    /// A palette kind was placed at the click point.
    Placed(NodeId),
    /// The selection changed (`None` clears it).
    Selected(Option<NodeId>),
    /// A drag moved a node.
    Moved(NodeId),
    /// A drag resized a node.
    Resized(NodeId),
    /// Undo applied.
    Undone,
    /// Redo applied.
    Redone,
    /// The inspector changed one of a node's properties.
    PropEdited(NodeId),
    /// A design was loaded from disk.
    Loaded,
    /// The document was adopted from the autosave journal (PLAN-003).
    Recovered,
    /// A fresh document replaced the current one.
    Reset,
}

/// The backend-agnostic editor state machine.
pub struct EditorShell {
    pub doc: DesignDocument,
    pub history: History,
    pub interaction: Interaction,
    pub selected: Option<NodeId>,
    /// Palette kind armed for the next canvas click.
    pub armed: Option<WidgetKind>,
    /// Autosave journal state when enabled (PLAN-003 / B-294).
    pub autosave: Option<Autosave>,
    /// Applied-command delta since the last preview refresh (PLAN-004 /
    /// B-295): every committed change is recorded, the preview drains it.
    preview_batch: PreviewBatch,
    /// Committed-edit counter; bumps on every document change.
    checkpoint: u64,
    /// Checkpoint value at the last save/load (dirty guard baseline).
    saved_checkpoint: u64,
    notice: Option<ShellNotice>,
}

impl EditorShell {
    /// A fresh shell with an empty document.
    pub fn new(title: &str) -> Self {
        Self {
            doc: DesignDocument::new(title),
            history: History::new(DEFAULT_HISTORY_CAP),
            interaction: Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX),
            selected: None,
            armed: None,
            autosave: None,
            preview_batch: PreviewBatch::default(),
            checkpoint: 0,
            saved_checkpoint: 0,
            notice: None,
        }
    }

    /// Arms a palette kind: the next canvas click places it (design §4.5).
    pub fn arm(&mut self, kind: WidgetKind) {
        self.armed = Some(kind);
    }

    /// The last operation, for status text.
    pub fn notice(&self) -> Option<&ShellNotice> {
        self.notice.as_ref()
    }

    /// Enables the autosave journal (PLAN-003 / B-294). `debounce_ms`
    /// coalesces rapid commits while a gesture is active; the editor flushes
    /// at rest through [`Self::autosave_flush`].
    pub fn enable_autosave(
        &mut self,
        path: PathBuf,
        design_path: Option<PathBuf>,
        debounce_ms: u64,
    ) {
        self.autosave = Some(Autosave::new(path, design_path, debounce_ms));
    }

    /// Committed-edit counter (increments on every document change).
    pub fn checkpoint(&self) -> u64 {
        self.checkpoint
    }

    /// True when committed edits exist since the last save or load
    /// (dirty-guard baseline for New/Open/Exit).
    pub fn is_dirty(&self) -> bool {
        self.checkpoint != self.saved_checkpoint
    }

    /// True when no drag/resize gesture is in flight.
    pub fn interaction_idle(&self) -> bool {
        matches!(
            self.interaction.state,
            super::interaction::InteractionState::Idle
        )
    }

    /// Records one committed document change: bumps the checkpoint and marks
    /// the autosave journal dirty.
    fn commit(&mut self) {
        self.checkpoint += 1;
        if let Some(autosave) = self.autosave.as_mut() {
            autosave.mark_dirty();
        }
    }

    /// Records one applied command for the preview's diffed refresh
    /// (PLAN-004 / B-295).
    fn record_preview(&mut self, command: &EditorCommand) {
        self.preview_batch.commands.push(command.clone());
    }

    /// Marks the preview for a full rebuild instead of a diff: the document
    /// was replaced wholesale, so the recorded commands no longer describe it.
    fn mark_preview_rebuild(&mut self) {
        self.preview_batch = PreviewBatch {
            rebuild: true,
            ..PreviewBatch::default()
        };
    }

    /// Drains the applied-command delta since the previous call (PLAN-004 /
    /// B-295). An open preview applies it as coalesced diffed `set_*`
    /// operations; a `rebuild` batch means the full build must run again.
    pub fn take_preview_batch(&mut self) -> PreviewBatch {
        std::mem::take(&mut self.preview_batch)
    }

    fn autosave_snapshot(&self) -> Snapshot {
        Snapshot {
            document: self.doc.clone(),
            design_path: self
                .autosave
                .as_ref()
                .and_then(|autosave| autosave.design_path().map(Path::to_path_buf)),
            checkpoint: self.checkpoint,
        }
    }

    /// Debounced journal tick: writes only when the debounce window elapsed.
    /// `None` = nothing due; `Some(Err)` keeps the journal pending.
    pub fn autosave_tick(&mut self, now_ms: u64) -> Option<Result<(), String>> {
        if !self.autosave.as_ref()?.due(now_ms) {
            return None;
        }
        let snapshot = self.autosave_snapshot();
        self.autosave.as_mut()?.flush(&snapshot, now_ms, false)
    }

    /// Forced journal write, called when the editor is at rest so a crash
    /// can never lose a committed edit once the user stops interacting.
    pub fn autosave_flush(&mut self, now_ms: u64) -> Option<Result<(), String>> {
        self.autosave.as_ref()?;
        let snapshot = self.autosave_snapshot();
        self.autosave.as_mut()?.flush(&snapshot, now_ms, true)
    }

    /// Adopts a document recovered from the journal (PLAN-003): history and
    /// selection reset, the document stays dirty (the file on disk differs),
    /// and the journal stays enabled so later edits keep recovering.
    pub fn adopt(&mut self, document: DesignDocument) {
        self.open_unsaved(document);
        self.notice = Some(ShellNotice::Recovered);
    }

    /// Adopts an unsaved design that no file backs — a first-run template
    /// (PLAN-008) or an imported document: history and selection reset, the
    /// document counts as dirty, and the journal keeps protecting it.
    pub fn open_unsaved(&mut self, document: DesignDocument) {
        self.doc = document;
        self.history = History::new(DEFAULT_HISTORY_CAP);
        self.interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        self.selected = None;
        self.armed = None;
        self.mark_preview_rebuild();
        self.commit();
        self.notice = Some(ShellNotice::Loaded);
    }

    /// Pointer-down: placement, handle grab, node selection, or marquee
    /// start, decided by the shared interaction state machine.
    ///
    /// Returns the placement command when a kind was armed.
    pub fn pointer_down(&mut self, pos: (i32, i32)) -> Option<EditorCommand> {
        let hit = self.hit(pos);
        let command = self
            .interaction
            .pointer_down(&self.doc, pos, self.armed.take(), hit);
        match hit {
            Some((id, _)) => self.selected = Some(id),
            None => self.selected = None,
        }

        if let Some(command) = command {
            let command = self.prepare_placement(command, pos);
            command.apply(&mut self.doc);
            self.history.push(command.clone(), false);
            self.record_preview(&command);
            self.commit();
            if let EditorCommand::AddNode { nodes, .. } = &command {
                if let Some(node) = nodes.first() {
                    self.selected = Some(node.id);
                    self.notice = Some(ShellNotice::Placed(node.id));
                }
            }
            return Some(command);
        }

        self.notice = Some(ShellNotice::Selected(self.selected));
        None
    }

    /// Pointer-move: emits (and applies) a coalesced move/resize once the
    /// drag threshold is crossed.
    pub fn pointer_move(&mut self, pos: (i32, i32)) -> Option<EditorCommand> {
        let command = self.interaction.pointer_move(pos)?;
        command.apply(&mut self.doc);
        self.history.push(command.clone(), true);
        self.record_preview(&command);
        self.commit();
        self.notice = Some(match &command {
            EditorCommand::MoveNode { id, .. } => ShellNotice::Moved(*id),
            EditorCommand::ResizeNode { id, .. } => ShellNotice::Resized(*id),
            _ => ShellNotice::Selected(self.selected),
        });
        Some(command)
    }

    /// Pointer-up: returns the interaction state machine to idle.
    pub fn pointer_up(&mut self, pos: (i32, i32)) {
        self.interaction.pointer_up(pos);
    }

    /// The resize handle under `pos` when the selected node has one, else the
    /// node body hit by the topmost-node rule.
    pub fn hit(&self, pos: (i32, i32)) -> Option<(NodeId, Option<Handle>)> {
        if let Some(id) = self.selected {
            if let Some(handle) = hit_handle(&self.doc, id, pos, HANDLE_GRAB_PX) {
                return Some((id, Some(handle)));
            }
        }
        hit_test(&self.doc, pos).map(|id| (id, None))
    }

    /// Selects a node explicitly (widget-tree clicks, post-undo sync).
    pub fn select(&mut self, id: Option<NodeId>) {
        if let Some(id) = id {
            if self.doc.find_node(id).is_none() {
                return;
            }
        }
        self.selected = id;
        self.notice = Some(ShellNotice::Selected(id));
    }

    /// Undo; returns `false` when the history is empty.
    pub fn undo(&mut self) -> bool {
        let Some(applied) = self.history.undo(&mut self.doc) else {
            return false;
        };
        self.record_preview(&applied);
        self.sync_selection();
        self.commit();
        self.notice = Some(ShellNotice::Undone);
        true
    }

    /// Redo; returns `false` when the redo stack is empty.
    pub fn redo(&mut self) -> bool {
        let Some(applied) = self.history.redo(&mut self.doc) else {
            return false;
        };
        self.record_preview(&applied);
        self.sync_selection();
        self.commit();
        self.notice = Some(ShellNotice::Redone);
        true
    }

    /// Replaces the document with a fresh empty one (the caller owns the
    /// dirty-guard prompt); the fresh document is dirty and journaled.
    pub fn reset(&mut self, title: &str) {
        self.doc = DesignDocument::new(title);
        self.history = History::new(DEFAULT_HISTORY_CAP);
        self.interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        self.selected = None;
        self.armed = None;
        self.mark_preview_rebuild();
        self.commit();
        self.notice = Some(ShellNotice::Reset);
    }

    /// Inspector text edit (`PropField::Text`). Returns `true` when the
    /// document changed (a no-op edit records no history entry).
    pub fn set_text(&mut self, id: NodeId, text: Option<String>) -> bool {
        self.set_prop(id, PropField::Text, text.map(PropValue::Text))
    }

    /// Inspector checked toggle (`PropField::Checked`).
    pub fn set_checked(&mut self, id: NodeId, checked: bool) -> bool {
        self.set_prop(id, PropField::Checked, Some(PropValue::Checked(checked)))
    }

    /// Applies one typed property change through the command history.
    pub fn set_prop(&mut self, id: NodeId, field: PropField, new: Option<PropValue>) -> bool {
        let Some(node) = self.doc.find_node(id) else {
            return false;
        };
        let old = current_value(node, field);
        if old == new {
            return false;
        }
        let command = EditorCommand::SetProp {
            id,
            field,
            old,
            new,
        };
        command.apply(&mut self.doc);
        self.record_preview(&command);
        self.history.push(command, false);
        self.commit();
        self.notice = Some(ShellNotice::PropEdited(id));
        true
    }

    /// Applies an assistant edit atomically through the same undo, preview,
    /// dirty-state and autosave paths as direct manipulation. Invalid model
    /// output cannot leave a half-applied document behind.
    pub fn apply_command(&mut self, command: EditorCommand) -> Result<(), String> {
        let mut candidate = self.doc.clone();
        command.apply(&mut candidate);
        if let Some(max_id) = candidate.nodes.iter().map(|node| node.id.0).max() {
            candidate.next_node_id = candidate.next_node_id.max(max_id.saturating_add(1));
        }
        super::json::save(&candidate).map_err(format_errors)?;
        self.doc = candidate;
        self.record_preview(&command);
        self.history.push(command, false);
        self.sync_selection();
        self.commit();
        Ok(())
    }

    /// Saves the design as versioned JSON (the File > Save path). A
    /// successful save clears the autosave journal: the file is now the
    /// committed state.
    pub fn save_to(&mut self, path: &Path) -> Result<(), String> {
        let json = super::json::save(&self.doc).map_err(format_errors)?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
        }
        std::fs::write(path, json).map_err(|error| format!("{}: {error}", path.display()))?;
        self.saved_checkpoint = self.checkpoint;
        if let Some(autosave) = self.autosave.as_mut() {
            autosave.clear();
        }
        Ok(())
    }

    /// Loads a design from disk (the File > Open path), resetting history and
    /// selection so undo cannot reach across files.
    pub fn load_from(&mut self, path: &Path) -> Result<(), String> {
        let source = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let doc = super::json::load(&source).map_err(format_errors)?;
        self.doc = doc;
        self.history = History::new(DEFAULT_HISTORY_CAP);
        self.interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        self.selected = None;
        self.armed = None;
        self.mark_preview_rebuild();
        self.commit();
        self.saved_checkpoint = self.checkpoint;
        if let Some(autosave) = self.autosave.as_mut() {
            autosave.clear();
        }
        self.notice = Some(ShellNotice::Loaded);
        Ok(())
    }

    /// The canvas scene for the current document and selection: grid, node
    /// frames with labels, and the eight resize handles on the selection.
    pub fn scene(&self) -> CanvasScene {
        let mut scene = CanvasScene::new(SCENE_WIDTH as f32, SCENE_HEIGHT as f32);
        let grid = Color::rgb(226, 230, 235);
        for x in (8..SCENE_WIDTH).step_by(8) {
            scene.primitives.push(CanvasPrimitive::Line {
                from: (x, 0),
                to: (x, SCENE_HEIGHT),
                color: grid,
                width: 1,
            });
        }
        for y in (8..SCENE_HEIGHT).step_by(8) {
            scene.primitives.push(CanvasPrimitive::Line {
                from: (0, y),
                to: (SCENE_WIDTH, y),
                color: grid,
                width: 1,
            });
        }
        for node in self.doc.nodes.iter().filter(|node| node.parent.is_some()) {
            let LayoutProps::Absolute {
                x,
                y,
                width,
                height,
            } = node.layout
            else {
                continue;
            };
            let is_selected = self.selected == Some(node.id);
            scene.primitives.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    x,
                    y,
                    width,
                    height,
                },
                fill: is_selected.then(|| Color::rgb(225, 239, 255)),
                stroke: Some(if is_selected {
                    Color::rgb(28, 105, 190)
                } else {
                    Color::rgb(90, 105, 120)
                }),
                stroke_width: if is_selected { 2 } else { 1 },
            });
            if node.kind != WidgetKind::Separator && height > 14 {
                let text_y = y + ((height - 12) / 2).clamp(2, 8);
                scene.primitives.push(CanvasPrimitive::Text {
                    pos: (x + 6, text_y),
                    text: format!("{:?} #{}", node.kind, node.id.0),
                    color: Color::rgb(30, 40, 52),
                    size: 12,
                });
            }
            if is_selected {
                for (handle_x, handle_y) in [
                    (x, y),
                    (x + width / 2, y),
                    (x + width, y),
                    (x, y + height / 2),
                    (x + width, y + height / 2),
                    (x, y + height),
                    (x + width / 2, y + height),
                    (x + width, y + height),
                ] {
                    scene.primitives.push(CanvasPrimitive::Rect {
                        rect: CanvasRect {
                            x: handle_x - 3,
                            y: handle_y - 3,
                            width: 6,
                            height: 6,
                        },
                        fill: Some(Color::rgb(255, 255, 255)),
                        stroke: Some(Color::rgb(28, 105, 190)),
                        stroke_width: 1,
                    });
                }
            }
        }
        scene
    }

    /// The node a tree-row index refers to (document order), for tree click
    /// routing.
    pub fn node_at_row(&self, index: usize) -> Option<NodeId> {
        self.doc.nodes.get(index).map(|node| node.id)
    }

    /// Detaches the selection when undo removed the node.
    fn sync_selection(&mut self) {
        if let Some(id) = self.selected {
            if self.doc.find_node(id).is_none() {
                self.selected = None;
            }
        }
    }

    /// Fills a placement command with a minted id, the window parent, the
    /// snapped click position, and the document index so `apply`/`invert`
    /// stay exact.
    fn prepare_placement(&mut self, command: EditorCommand, pos: (i32, i32)) -> EditorCommand {
        let EditorCommand::AddNode { mut nodes, .. } = command else {
            return command;
        };
        let root = self
            .doc
            .window_node()
            .map(|window| window.id)
            .unwrap_or(NodeId(1));
        let index = self.doc.nodes.len();
        let snapped = (
            self.interaction.snap(pos.0).max(0),
            self.interaction.snap(pos.1).max(0),
        );
        for node in &mut nodes {
            // The interaction machine creates the placeholder with `NodeId(0)`;
            // the document mints the real, never-reused id.
            if node.id.0 == 0 {
                node.id = self.doc.mint_id();
            }
            if node.parent.is_none() {
                node.parent = Some(root);
            }
            node.layout = LayoutProps::Absolute {
                x: snapped.0,
                y: snapped.1,
                width: PLACED_SIZE.0,
                height: PLACED_SIZE.1,
            };
            // The placeholder carries `z: 0`; sibling placements must stack,
            // or the document (and its JSON/journal) fails validation.
            node.z = self.doc.next_z(node.parent);
        }
        EditorCommand::AddNode { nodes, index }
    }
}

/// Reads one property field from a node, mirroring `PropField` exactly.
pub(super) fn current_value(node: &DesignNode, field: PropField) -> Option<PropValue> {
    let props = &node.props;
    match field {
        PropField::Text => props.text.clone().map(PropValue::Text),
        PropField::Checked => props.checked.map(PropValue::Checked),
        PropField::Range => props.range.map(|(min, max)| PropValue::Range(min, max)),
        PropField::Step => props.step.map(PropValue::Step),
        PropField::Value => props.value.map(PropValue::Value),
        PropField::GroupName => props.group_name.clone().map(PropValue::GroupName),
        PropField::TabItems => {
            (!props.tab_items.is_empty()).then(|| PropValue::TabItems(props.tab_items.clone()))
        }
        PropField::SelectedIndex => props.selected_index.map(PropValue::SelectedIndex),
        PropField::DataListItems => (!props.data_list_items.is_empty())
            .then(|| PropValue::DataListItems(props.data_list_items.clone())),
        PropField::DataGridRows => (!props.data_grid_rows.is_empty())
            .then(|| PropValue::DataGridRows(props.data_grid_rows.clone())),
        PropField::ImageSource => props.image_source.clone().map(PropValue::ImageSource),
        PropField::DateValue => props.date_value.clone().map(PropValue::DateValue),
        PropField::LinkUrl => props.link_url.clone().map(PropValue::LinkUrl),
        PropField::SplitRatio => props.split_ratio.map(PropValue::SplitRatio),
        PropField::BackgroundColor => props.background_color.map(PropValue::BackgroundColor),
        PropField::ContainerDirection => {
            props.container_direction.map(PropValue::ContainerDirection)
        }
        PropField::ContainerScrollVertical => Some(PropValue::ContainerScrollVertical(
            props.container_scroll_vertical,
        )),
        PropField::ContainerScrollHorizontal => Some(PropValue::ContainerScrollHorizontal(
            props.container_scroll_horizontal,
        )),
    }
}

fn format_errors(errors: Vec<super::document::ValidationError>) -> String {
    errors
        .iter()
        .map(|error| format!("{}: {}", error.path, error.message))
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell_with_button() -> (EditorShell, NodeId) {
        let mut shell = EditorShell::new("Shell");
        let root = shell.doc.window_node().map(|window| window.id).unwrap();
        let button = shell
            .doc
            .add_node(DesignNode::new(NodeId(0), WidgetKind::Button, Some(root)));
        shell.doc.find_node_mut(button).unwrap().layout = LayoutProps::Absolute {
            x: 32,
            y: 32,
            width: 96,
            height: 32,
        };
        (shell, button)
    }

    #[test]
    fn placement_snaps_and_records_history() {
        let mut shell = EditorShell::new("Place");
        shell.arm(WidgetKind::Label);
        let command = shell.pointer_down((19, 23)).expect("placement command");
        let EditorCommand::AddNode { nodes, index } = command else {
            panic!("expected AddNode");
        };
        let placed = nodes[0].id;
        assert!(placed.0 != 0, "placement mints a real document id");
        assert_eq!(index, shell.doc.nodes.len() - 1);
        match shell.doc.find_node(placed).unwrap().layout {
            LayoutProps::Absolute { x, y, .. } => {
                assert_eq!((x, y), (16, 24), "click snaps to the 8 px grid");
            }
            _ => panic!("placement is absolute"),
        }
        assert_eq!(shell.selected, Some(placed));
        assert!(shell.undo(), "placement is undoable");
        assert!(shell.doc.find_node(placed).is_none());
        assert!(shell.redo());
        assert!(shell.doc.find_node(placed).is_some());
    }

    #[test]
    fn drag_moves_once_per_gesture_and_snaps() {
        let (mut shell, button) = shell_with_button();
        assert_eq!(shell.pointer_down((40, 40)), None, "body click selects");
        assert_eq!(shell.selected, Some(button));
        assert!(shell.pointer_move((42, 40)).is_none(), "under threshold");
        let move_command = shell.pointer_move((42 + 40, 48)).expect("drag moves");
        assert!(matches!(move_command, EditorCommand::MoveNode { .. }));
        let undo_len = shell.history.undo_len();
        shell.pointer_move((42 + 80, 48));
        assert_eq!(
            shell.history.undo_len(),
            undo_len,
            "moves coalesce into one gesture"
        );
        shell.pointer_up((124, 48));
        match shell.doc.find_node(button).unwrap().layout {
            LayoutProps::Absolute { x, y, .. } => {
                assert_eq!(x % 8, 0, "moves snap to the grid");
                assert_eq!(y % 8, 0, "moves snap to the grid");
            }
            _ => panic!("absolute layout"),
        }
    }

    #[test]
    fn resize_uses_the_selected_nodes_handle() {
        let (mut shell, button) = shell_with_button();
        shell.select(Some(button));
        // South-east corner of the 96x32 rect at (32, 32).
        assert_eq!(shell.pointer_down((128, 64)), None);
        assert!(matches!(
            shell.interaction.state,
            super::super::interaction::InteractionState::Resizing { .. }
        ));
        let command = shell.pointer_move((144, 72)).expect("resize emits");
        assert!(matches!(command, EditorCommand::ResizeNode { .. }));
        shell.pointer_up((144, 72));
        match shell.doc.find_node(button).unwrap().layout {
            LayoutProps::Absolute { width, height, .. } => {
                assert!(width > 96 && height > 32, "resize grew the node");
            }
            _ => panic!("absolute layout"),
        }
        assert!(shell.undo(), "resize is undoable");
        match shell.doc.find_node(button).unwrap().layout {
            LayoutProps::Absolute { width, height, .. } => {
                assert_eq!((width, height), (96, 32));
            }
            _ => panic!("absolute layout"),
        }
    }

    #[test]
    fn inspector_edits_are_undoable_and_silent_on_noops() {
        let (mut shell, button) = shell_with_button();
        assert!(!shell.set_text(button, None), "no-op records nothing");
        assert!(shell.set_text(button, Some("Renamed".to_owned())));
        assert_eq!(
            shell.doc.find_node(button).unwrap().props.text.as_deref(),
            Some("Renamed")
        );
        assert!(shell.undo());
        assert_eq!(shell.doc.find_node(button).unwrap().props.text, None);
    }

    #[test]
    fn save_and_load_round_trip_a_design() {
        let (mut shell, _) = shell_with_button();
        let path = std::env::temp_dir().join(format!(
            "native-gui-shell-test-{}.native-gui-design.json",
            std::process::id()
        ));
        shell.save_to(&path).expect("save");
        shell.reset("Scratch");
        assert!(shell.doc.nodes.len() == 1, "reset leaves the window root");
        shell.load_from(&path).expect("load");
        assert_eq!(shell.doc.nodes.len(), 2);
        assert!(!shell.undo(), "load resets the history");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn sibling_placements_stack_and_save() {
        let mut shell = EditorShell::new("Stack");
        shell.arm(WidgetKind::Label);
        let first = shell.pointer_down((16, 16)).expect("first placement");
        shell.arm(WidgetKind::Label);
        let second = shell.pointer_down((48, 16)).expect("second placement");
        let (first_id, second_id) = match (&first, &second) {
            (EditorCommand::AddNode { nodes: a, .. }, EditorCommand::AddNode { nodes: b, .. }) => {
                (a[0].id, b[0].id)
            }
            _ => panic!("placements emit AddNode"),
        };
        assert_ne!(first_id, second_id);
        assert_ne!(
            shell.doc.find_node(first_id).unwrap().z,
            shell.doc.find_node(second_id).unwrap().z,
            "sibling placements get distinct stacking order"
        );
        // Regression (found by the B-294 journal): two sibling placements used
        // to share `z: 0`, which made `json::save` — and therefore Save and the
        // journal — refuse the document.
        let path = std::env::temp_dir().join(format!(
            "native-gui-shell-stack-{}.native-gui-design.json",
            std::process::id()
        ));
        shell.save_to(&path).expect("two sibling placements save");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn checkpoint_tracks_dirty_saves_loads_and_recovery() {
        let (mut shell, button) = shell_with_button();
        assert!(!shell.is_dirty(), "a fresh shell has nothing to save");

        // Committed edits move the checkpoint.
        assert!(shell.set_text(button, Some("Draft".to_owned())));
        assert!(shell.is_dirty());
        let after_edit = shell.checkpoint();

        // Save is the dirty baseline.
        let path = std::env::temp_dir().join(format!(
            "native-gui-shell-dirty-{}.native-gui-design.json",
            std::process::id()
        ));
        shell.save_to(&path).expect("save");
        assert!(!shell.is_dirty());
        assert_eq!(shell.checkpoint(), after_edit, "save does not edit");

        // Undo/redo and adopt are commits too.
        assert!(shell.undo());
        assert!(shell.is_dirty());
        assert!(shell.redo());
        let mut adopted = shell.doc.clone();
        let adopted_root = adopted.window_node().map(|window| window.id).unwrap();
        adopted.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Label,
            Some(adopted_root),
        ));
        shell.adopt(adopted);
        assert!(shell.is_dirty(), "a recovered design differs from the file");
        assert!(matches!(shell.notice(), Some(ShellNotice::Recovered)));
        assert!(!shell.undo(), "adopt resets the history");

        // Loading a file is the new baseline.
        shell.load_from(&path).expect("load");
        assert!(!shell.is_dirty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn preview_batch_records_commands_and_rebuilds_on_replacement() {
        let (mut shell, button) = shell_with_button();
        assert!(shell.take_preview_batch().is_empty());

        assert!(shell.set_text(button, Some("Hi".to_owned())));
        let batch = shell.take_preview_batch();
        assert_eq!(batch.commands.len(), 1);
        assert!(matches!(batch.commands[0], EditorCommand::SetProp { .. }));
        assert!(!batch.rebuild, "an edit never asks for a rebuild");
        assert!(shell.take_preview_batch().is_empty(), "the batch drains");

        assert!(shell.undo());
        let batch = shell.take_preview_batch();
        assert_eq!(batch.commands.len(), 1, "undo records the applied inverse");
        assert!(matches!(batch.commands[0], EditorCommand::SetProp { .. }));

        shell.arm(WidgetKind::Label);
        assert!(shell.pointer_down((16, 16)).is_some());
        let batch = shell.take_preview_batch();
        assert_eq!(batch.commands.len(), 1, "a placement is recorded");
        assert!(matches!(batch.commands[0], EditorCommand::AddNode { .. }));

        shell.reset("Fresh");
        let batch = shell.take_preview_batch();
        assert!(batch.rebuild, "a replaced document needs a full rebuild");
        assert!(batch.commands.is_empty());
    }
}
