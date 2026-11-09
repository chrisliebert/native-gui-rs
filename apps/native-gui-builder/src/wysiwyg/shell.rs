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

use super::commands::{EditorCommand, History, PropField, PropValue, Rect, DEFAULT_HISTORY_CAP};
use super::document::{DesignDocument, DesignNode, LayoutProps, NodeId};
use super::interaction::{
    align_selection, distribute_selection, hit_handle, hit_test, marquee_contains, node_layout,
    snap_guides_for_selection, Alignment, Axis, GuideAxis, Handle, Interaction, InteractionState,
    DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX,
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
    /// Ordered selection; the last node is primary (resize handles/inspector).
    pub selected: Vec<NodeId>,
    zoom: f32,
    clipboard: Vec<DesignNode>,
    marquee: Option<((i32, i32), (i32, i32))>,
    marquee_base: Vec<NodeId>,
    anchors: Vec<(NodeId, Rect)>,
    gesture: Vec<EditorCommand>,
    pub drop_target: Option<NodeId>,
    click_selection: Option<NodeId>,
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
            selected: Vec::new(),
            zoom: 1.0,
            clipboard: Vec::new(),
            marquee: None,
            marquee_base: Vec::new(),
            anchors: Vec::new(),
            gesture: Vec::new(),
            drop_target: None,
            click_selection: None,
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
        self.marquee.is_none()
            && matches!(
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
        fn changes_stacking(command: &EditorCommand) -> bool {
            match command {
                EditorCommand::ReorderZ { .. } => true,
                EditorCommand::EditGroup(commands) => commands.iter().any(changes_stacking),
                _ => false,
            }
        }
        self.preview_batch.rebuild |= changes_stacking(command);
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
        self.finish_gesture();
        self.doc = document;
        self.history = History::new(DEFAULT_HISTORY_CAP);
        self.interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        self.selected.clear();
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
        self.pointer_down_modified(pos, false)
    }

    /// Pointer coordinates are canvas logical pixels; zoom is inverted here.
    pub fn pointer_down_modified(&mut self, pos: (i32, i32), shift: bool) -> Option<EditorCommand> {
        let pos = self.design_point(pos);
        self.finish_gesture();
        let hit = self
            .hit(pos)
            .filter(|(id, _)| self.doc.find_node(*id).is_some_and(|n| n.parent.is_some()));
        let command = self
            .interaction
            .pointer_down(&self.doc, pos, self.armed.take(), hit);
        if let Some(command) = command {
            let command = self.prepare_placement(command, pos);
            self.apply_edit(command.clone());
            if let EditorCommand::AddNode { nodes, .. } = &command {
                if let Some(node) = nodes.first() {
                    self.selected = vec![node.id];
                    self.notice = Some(ShellNotice::Placed(node.id));
                }
            }
            return Some(command);
        }
        match hit {
            Some((id, _)) => {
                if shift {
                    if self.selected.contains(&id) {
                        self.selected.retain(|n| *n != id);
                    } else {
                        self.selected.push(id);
                    }
                    self.interaction.pointer_up(pos);
                } else if !self.selected.contains(&id) {
                    self.selected = vec![id];
                } else if self.selected.len() > 1 {
                    self.click_selection = Some(id);
                }
            }
            None => {
                self.marquee_base = if shift {
                    self.selected.clone()
                } else {
                    Vec::new()
                };
                self.selected = self.marquee_base.clone();
                self.marquee = Some((pos, pos));
            }
        }
        self.anchors = self.moving_rects();
        self.notice = Some(ShellNotice::Selected(self.primary()));
        None
    }

    /// Applies live gesture deltas, deferring the one atomic history entry until release.
    pub fn pointer_move(&mut self, pos: (i32, i32)) -> Option<EditorCommand> {
        let pos = self.design_point(pos);
        if let Some((start, _)) = self.marquee {
            self.marquee = Some((start, pos));
            let rect = marquee_rect(start, pos);
            self.selected = self.marquee_base.clone();
            for node in &self.doc.nodes {
                if node.parent.is_some()
                    && node_layout(&self.doc, node.id).is_some_and(|r| {
                        marquee_contains(rect, (r.x, r.y))
                            || (r.x <= rect.x + rect.width
                                && r.x + r.width >= rect.x
                                && r.y <= rect.y + rect.height
                                && r.y + r.height >= rect.y)
                    })
                    && !self.selected.contains(&node.id)
                {
                    self.selected.push(node.id);
                }
            }
            return None;
        }
        let command = self.interaction.pointer_move(pos)?;
        let commands = if let EditorCommand::MoveNode { from, to, .. } = command {
            self.drop_target = self.container_at(pos);
            self.anchors
                .iter()
                .map(|(id, r)| EditorCommand::MoveNode {
                    id: *id,
                    from: (r.x, r.y),
                    to: (r.x + to.0 - from.0, r.y + to.1 - from.1),
                })
                .collect::<Vec<_>>()
        } else {
            vec![command.clone()]
        };
        for edit in &commands {
            edit.apply(&mut self.doc);
            self.record_preview(edit);
        }
        self.gesture = commands;
        self.commit();
        self.notice = Some(match &command {
            EditorCommand::MoveNode { id, .. } => ShellNotice::Moved(*id),
            EditorCommand::ResizeNode { id, .. } => ShellNotice::Resized(*id),
            _ => ShellNotice::Selected(self.primary()),
        });
        Some(command)
    }

    pub fn pointer_up(&mut self, pos: (i32, i32)) {
        if self.marquee.is_some() {
            self.pointer_move(pos);
        }
        if !self.gesture.is_empty()
            && matches!(self.interaction.state, InteractionState::Moving { .. })
        {
            if let Some(parent) = self.drop_target {
                for id in self.selection_roots() {
                    if let Some(command) = self.reparent_command(id, parent) {
                        command.apply(&mut self.doc);
                        self.record_preview(&command);
                        self.gesture.push(command);
                        self.commit();
                    }
                }
            }
        }
        if !self.interaction.is_dragging() && self.marquee.is_none() {
            if let Some(id) = self.click_selection {
                self.select(Some(id));
            }
        }
        self.finish_gesture();
        self.interaction.pointer_up(self.design_point(pos));
    }

    fn finish_gesture(&mut self) {
        if !self.gesture.is_empty() {
            let commands: Vec<_> = std::mem::take(&mut self.gesture)
                .into_iter()
                .filter(|command| match command {
                    EditorCommand::MoveNode { from, to, .. } => from != to,
                    EditorCommand::ResizeNode { from, to, .. } => from != to,
                    _ => true,
                })
                .collect();
            if !commands.is_empty() {
                self.history.push(group(commands), false);
            }
        }
        self.marquee = None;
        self.drop_target = None;
        self.click_selection = None;
        self.anchors.clear();
        self.interaction.pointer_up((0, 0));
    }

    /// The resize handle under `pos` when the selected node has one, else the
    /// node body hit by the topmost-node rule.
    pub fn hit(&self, pos: (i32, i32)) -> Option<(NodeId, Option<Handle>)> {
        if let Some(id) = self.primary() {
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
        self.selected = id.into_iter().collect();
        self.notice = Some(ShellNotice::Selected(id));
    }

    /// Undo; returns `false` when the history is empty.
    pub fn undo(&mut self) -> bool {
        self.finish_gesture();
        self.interaction.pointer_up((0, 0));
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
        self.finish_gesture();
        self.doc = DesignDocument::new(title);
        self.history = History::new(DEFAULT_HISTORY_CAP);
        self.interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        self.selected.clear();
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
        self.finish_gesture();
        self.doc = doc;
        self.history = History::new(DEFAULT_HISTORY_CAP);
        self.interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        self.selected.clear();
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
        let mut scene = CanvasScene::new(
            SCENE_WIDTH as f32 * self.zoom,
            SCENE_HEIGHT as f32 * self.zoom,
        );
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
        let mut nodes: Vec<_> = self
            .doc
            .nodes
            .iter()
            .filter(|node| node.parent.is_some())
            .collect();
        nodes.sort_by_key(|node| super::interaction::stacking_key(&self.doc, node.id));
        for node in nodes {
            let LayoutProps::Absolute {
                x,
                y,
                width,
                height,
            } = node.layout
            else {
                continue;
            };
            let is_selected = self.selected.contains(&node.id);
            scene.primitives.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    x,
                    y,
                    width,
                    height,
                },
                fill: node
                    .props
                    .background_color
                    .map(Color::from)
                    .or_else(|| is_selected.then(|| Color::rgb(225, 239, 255))),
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
            if self.primary() == Some(node.id) {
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
        if let Some((start, end)) = self.marquee {
            let r = marquee_rect(start, end);
            scene.primitives.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                },
                fill: None,
                stroke: Some(Color::rgb(28, 105, 190)),
                stroke_width: 1,
            });
        }
        if let Some(rect) = self.drop_target.and_then(|id| node_layout(&self.doc, id)) {
            scene.primitives.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                },
                fill: None,
                stroke: Some(Color::rgb(0, 160, 90)),
                stroke_width: 3,
            });
        }
        if self.interaction.is_dragging() {
            for guide in snap_guides_for_selection(&self.doc, &self.selected, DEFAULT_GRID_PX) {
                let (from, to) = match guide.axis {
                    GuideAxis::Vertical => ((guide.pos, 0), (guide.pos, SCENE_HEIGHT)),
                    GuideAxis::Horizontal => ((0, guide.pos), (SCENE_WIDTH, guide.pos)),
                };
                scene.primitives.push(CanvasPrimitive::Line {
                    from,
                    to,
                    color: Color::rgb(210, 70, 150),
                    width: 1,
                });
            }
        }
        let scale = |v: i32| (v as f32 * self.zoom).round() as i32;
        for primitive in &mut scene.primitives {
            match primitive {
                CanvasPrimitive::Rect { rect, .. } => {
                    rect.x = scale(rect.x);
                    rect.y = scale(rect.y);
                    rect.width = scale(rect.width);
                    rect.height = scale(rect.height);
                }
                CanvasPrimitive::Line { from, to, .. } => {
                    *from = (scale(from.0), scale(from.1));
                    *to = (scale(to.0), scale(to.1));
                }
                CanvasPrimitive::Text { pos, size, .. } => {
                    *pos = (scale(pos.0), scale(pos.1));
                    *size = scale(*size as i32).max(1) as _;
                }
                _ => {}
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
        self.selected.retain(|id| self.doc.find_node(*id).is_some());
    }

    /// Last selected node owns handles and the inspector's initial value.
    pub fn primary(&self) -> Option<NodeId> {
        self.selected.last().copied()
    }

    /// Current canvas magnification, independent of document geometry.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }
    pub fn set_zoom(&mut self, zoom: f32) {
        if zoom.is_finite() && self.interaction_idle() {
            self.zoom = zoom.clamp(0.25, 4.0);
        }
    }
    pub fn design_point(&self, pos: (i32, i32)) -> (i32, i32) {
        (
            (pos.0 as f32 / self.zoom).round() as i32,
            (pos.1 as f32 / self.zoom).round() as i32,
        )
    }

    /// Escape also closes any active gesture before clearing its selection.
    pub fn clear_selection(&mut self) {
        self.finish_gesture();
        self.interaction.pointer_up((0, 0));
        self.select(None);
    }

    pub fn cycle_selection(&mut self, backwards: bool) {
        let ids: Vec<_> = super::preview::topo_order(&self.doc)
            .into_iter()
            .filter(|id| self.doc.find_node(*id).is_some_and(|n| n.parent.is_some()))
            .collect();
        if ids.is_empty() {
            self.select(None);
            return;
        }
        let index = self
            .primary()
            .and_then(|id| ids.iter().position(|n| *n == id));
        let next = match (index, backwards) {
            (Some(i), true) => (i + ids.len() - 1) % ids.len(),
            (Some(i), false) => (i + 1) % ids.len(),
            (None, true) => ids.len() - 1,
            (None, false) => 0,
        };
        self.select(Some(ids[next]));
    }

    fn apply_edit(&mut self, command: EditorCommand) {
        self.finish_gesture();
        command.apply(&mut self.doc);
        self.record_preview(&command);
        self.history.push(command, false);
        self.commit();
    }

    fn apply_group(&mut self, commands: Vec<EditorCommand>) -> bool {
        if commands.is_empty() {
            return false;
        }
        self.apply_edit(group(commands));
        true
    }

    /// Field intersection for a heterogeneous inspector. Missing values are
    /// supported for text/color; checked is meaningful only on toggles.
    pub fn common_field(&self, field: PropField) -> bool {
        !self.selected.is_empty()
            && self.selected.iter().all(|id| {
                self.doc.find_node(*id).is_some_and(|n| match field {
                    PropField::Text => matches!(
                        n.kind,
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
                    ),
                    PropField::Checked => {
                        matches!(n.kind, WidgetKind::Checkbox | WidgetKind::RadioButton)
                    }
                    PropField::BackgroundColor => true,
                    _ => current_value(n, field).is_some(),
                })
            })
    }

    /// One inspector operation = one undo, even across different old values.
    pub fn set_selection_prop(&mut self, field: PropField, new: Option<PropValue>) -> bool {
        if !self.common_field(field) {
            return false;
        }
        let commands = self
            .selected
            .iter()
            .filter_map(|id| {
                let old = current_value(self.doc.find_node(*id)?, field);
                (old != new).then(|| EditorCommand::SetProp {
                    id: *id,
                    field,
                    old,
                    new: new.clone(),
                })
            })
            .collect();
        self.apply_group(commands)
    }

    fn selection_rects(&self) -> Vec<(NodeId, Rect)> {
        self.selected
            .iter()
            .filter_map(|id| {
                self.doc.find_node(*id).filter(|n| n.parent.is_some())?;
                node_layout(&self.doc, *id).map(|r| (*id, r))
            })
            .collect()
    }

    fn arrange(&mut self, transform: impl FnOnce(&[Rect]) -> Vec<Rect>) -> bool {
        let nodes = self.selection_rects();
        if nodes.len() < 2 {
            return false;
        }
        let rects: Vec<_> = nodes.iter().map(|(_, r)| *r).collect();
        let result = transform(&rects);
        self.apply_group(
            nodes
                .iter()
                .zip(result)
                .filter_map(|((id, from), to)| {
                    ((from.x, from.y) != (to.x, to.y)).then_some(EditorCommand::MoveNode {
                        id: *id,
                        from: (from.x, from.y),
                        to: (to.x, to.y),
                    })
                })
                .collect(),
        )
    }
    pub fn align(&mut self, alignment: Alignment) -> bool {
        self.arrange(|r| align_selection(r, alignment))
    }
    pub fn distribute(&mut self, axis: Axis) -> bool {
        self.arrange(|r| distribute_selection(r, axis))
    }

    /// Arrows nudge; Shift uses the grid; Ctrl+arrows resize the bottom/right.
    pub fn nudge(&mut self, delta: (i32, i32), grid: bool, resize: bool) -> bool {
        let step = if grid { DEFAULT_GRID_PX } else { 1 };
        let rects = if resize {
            self.selection_rects()
        } else {
            self.moving_rects()
        };
        self.apply_group(
            rects
                .into_iter()
                .filter_map(|(id, from)| {
                    if resize {
                        let to = Rect {
                            width: (from.width + delta.0 * step).max(8),
                            height: (from.height + delta.1 * step).max(8),
                            ..from
                        };
                        (from != to).then_some(EditorCommand::ResizeNode { id, from, to })
                    } else {
                        let to = (from.x + delta.0 * step, from.y + delta.1 * step);
                        ((from.x, from.y) != to).then_some(EditorCommand::MoveNode {
                            id,
                            from: (from.x, from.y),
                            to,
                        })
                    }
                })
                .collect(),
        )
    }

    /// Translate the union of selected subtrees once, in document order.
    /// Coordinates are canvas-space even for children of native containers.
    fn moving_rects(&self) -> Vec<(NodeId, Rect)> {
        let ids: std::collections::HashSet<_> = self
            .selection_roots()
            .into_iter()
            .flat_map(|id| self.doc.subtree_ids(id))
            .collect();
        self.doc
            .nodes
            .iter()
            .filter(|node| ids.contains(&node.id))
            .filter_map(|node| node_layout(&self.doc, node.id).map(|r| (node.id, r)))
            .collect()
    }

    fn selection_roots(&self) -> Vec<NodeId> {
        self.selected
            .iter()
            .copied()
            .filter(|id| {
                self.doc.find_node(*id).is_some_and(|n| n.parent.is_some())
                    && !self
                        .selected
                        .iter()
                        .any(|other| other != id && self.doc.subtree_ids(*other).contains(id))
            })
            .collect()
    }

    /// Copies complete selected subtrees, with shared descendants only once.
    pub fn copy(&mut self) -> bool {
        let ids: Vec<_> = self
            .selection_roots()
            .into_iter()
            .flat_map(|id| self.doc.subtree_ids(id))
            .collect();
        if ids.is_empty() {
            return false;
        }
        self.clipboard = self
            .doc
            .nodes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .cloned()
            .collect();
        true
    }
    pub fn cut(&mut self) -> bool {
        if self.copy() {
            self.delete_selection()
        } else {
            false
        }
    }
    pub fn duplicate(&mut self) -> bool {
        let clipboard = self.clipboard.clone();
        let changed = self.copy() && self.paste();
        self.clipboard = clipboard;
        changed
    }
    pub fn paste(&mut self) -> bool {
        if self.clipboard.is_empty() {
            return false;
        }
        let mut nodes = self.clipboard.clone();
        let map: std::collections::HashMap<_, _> =
            nodes.iter().map(|n| (n.id, self.doc.mint_id())).collect();
        let root = self.doc.window_node().map(|n| n.id);
        let mut reserved: Vec<(Option<NodeId>, u32)> = Vec::new();
        let mut selection = Vec::new();
        for node in &mut nodes {
            node.id = map[&node.id];
            if let Some(parent) = node.parent.and_then(|id| map.get(&id)).copied() {
                node.parent = Some(parent);
            } else {
                node.parent = node
                    .parent
                    .filter(|id| self.doc.find_node(*id).is_some())
                    .or(root);
                let z = reserved
                    .iter()
                    .filter(|(p, _)| *p == node.parent)
                    .map(|(_, z)| z + 1)
                    .max()
                    .unwrap_or_else(|| self.doc.next_z(node.parent));
                node.z = z;
                reserved.push((node.parent, z));
                selection.push(node.id);
            }
            // LayoutProps::Absolute is explicitly canvas-space, not parent-local.
            if let LayoutProps::Absolute { x, y, .. } = &mut node.layout {
                *x += 16;
                *y += 16;
            }
        }
        self.apply_edit(EditorCommand::AddNode {
            nodes,
            index: self.doc.nodes.len(),
        });
        self.selected = selection;
        true
    }
    pub fn delete_selection(&mut self) -> bool {
        let ids: Vec<_> = self
            .selection_roots()
            .into_iter()
            .flat_map(|id| self.doc.subtree_ids(id))
            .collect();
        // Individual reverse-index removals preserve exact document order even
        // when a subtree's descendants are interleaved with other branches.
        let commands = self
            .doc
            .nodes
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, n)| ids.contains(&n.id))
            .map(|(index, n)| EditorCommand::RemoveNode {
                nodes: vec![n.clone()],
                index,
            })
            .collect();
        let changed = self.apply_group(commands);
        self.sync_selection();
        changed
    }

    fn reparent_command(&self, id: NodeId, parent: NodeId) -> Option<EditorCommand> {
        let node = self.doc.find_node(id)?;
        if node.parent.is_none()
            || node.parent == Some(parent)
            || self.doc.subtree_ids(id).contains(&parent)
            || !self
                .doc
                .find_node(parent)
                .is_some_and(|n| is_container(n.kind))
        {
            return None;
        }
        Some(EditorCommand::ReparentNode {
            id,
            old_parent: node.parent,
            new_parent: Some(parent),
            old_z: node.z,
            new_z: self.doc.next_z(Some(parent)),
        })
    }
    pub fn reparent_selection(&mut self, parent: NodeId) -> bool {
        let mut commands = Vec::new();
        for id in self.selection_roots() {
            if let Some(command) = self.reparent_command(id, parent) {
                command.apply(&mut self.doc); // reserve unique z values for the next child
                commands.push(command);
            }
        }
        for command in commands.iter().rev() {
            command.invert().apply(&mut self.doc);
        }
        self.apply_group(commands)
    }
    fn container_at(&self, pos: (i32, i32)) -> Option<NodeId> {
        let target = self
            .doc
            .nodes
            .iter()
            .filter(|n| {
                is_container(n.kind)
                    && !self.selected.contains(&n.id)
                    && node_layout(&self.doc, n.id).is_some_and(|r| marquee_contains(r, pos))
            })
            .max_by_key(|n| super::interaction::stacking_key(&self.doc, n.id))?;
        // Refuse a descendant, rather than accidentally falling through to a
        // valid ancestor and reparenting out of the current container.
        (!self
            .selected
            .iter()
            .any(|id| self.doc.subtree_ids(*id).contains(&target.id)))
        .then_some(target.id)
    }
    /// Reassign a contiguous sibling z sequence atomically; no duplicate z's.
    pub fn reorder_selection(&mut self, front: bool) -> bool {
        let mut commands = Vec::new();
        let mut parents = Vec::new();
        for id in &self.selected {
            if let Some(parent) = self.doc.find_node(*id).and_then(|n| n.parent) {
                if !parents.contains(&parent) {
                    parents.push(parent);
                }
            }
        }
        for parent in parents {
            let mut siblings: Vec<_> = self
                .doc
                .nodes
                .iter()
                .filter(|n| n.parent == Some(parent))
                .collect();
            siblings.sort_by_key(|n| {
                (
                    if front {
                        self.selected.contains(&n.id)
                    } else {
                        !self.selected.contains(&n.id)
                    },
                    n.z,
                )
            });
            for (z, node) in siblings.into_iter().enumerate() {
                if node.z != z as u32 {
                    commands.push(EditorCommand::ReorderZ {
                        id: node.id,
                        old_z: node.z,
                        new_z: z as u32,
                    });
                }
            }
        }
        self.apply_group(commands)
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

fn group(mut commands: Vec<EditorCommand>) -> EditorCommand {
    if commands.len() == 1 {
        commands.remove(0)
    } else {
        EditorCommand::EditGroup(commands)
    }
}
fn marquee_rect(a: (i32, i32), b: (i32, i32)) -> Rect {
    Rect {
        x: a.0.min(b.0),
        y: a.1.min(b.1),
        width: (a.0 - b.0).abs(),
        height: (a.1 - b.1).abs(),
    }
}
fn is_container(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Window
            | WidgetKind::Container
            | WidgetKind::GroupBox
            | WidgetKind::SplitPane
            | WidgetKind::Tabs
    )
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
        assert_eq!(shell.primary(), Some(placed));
        assert!(shell.undo(), "placement is undoable");
        assert!(shell.doc.find_node(placed).is_none());
        assert!(shell.redo());
        assert!(shell.doc.find_node(placed).is_some());
    }

    #[test]
    fn drag_moves_once_per_gesture_and_snaps() {
        let (mut shell, button) = shell_with_button();
        assert_eq!(shell.pointer_down((40, 40)), None, "body click selects");
        assert_eq!(shell.primary(), Some(button));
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
    fn add_rect(shell: &mut EditorShell, kind: WidgetKind, parent: NodeId, r: Rect) -> NodeId {
        let id = shell
            .doc
            .add_node(DesignNode::new(NodeId(0), kind, Some(parent)));
        shell.doc.find_node_mut(id).unwrap().layout = LayoutProps::Absolute {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        };
        id
    }

    #[test]
    fn shift_toggle_marquee_and_primary_handles() {
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let b = add_rect(
            &mut shell,
            WidgetKind::Label,
            root,
            Rect {
                x: 160,
                y: 40,
                width: 80,
                height: 32,
            },
        );
        shell.pointer_down((50, 45));
        shell.pointer_up((50, 45));
        shell.pointer_down_modified((180, 52), true);
        shell.pointer_up((180, 52));
        assert_eq!(shell.selected, vec![a, b]);
        assert_eq!(shell.primary(), Some(b));
        shell.pointer_down_modified((50, 45), true);
        shell.pointer_up((50, 45));
        assert_eq!(shell.selected, vec![b]);
        shell.pointer_down((8, 8));
        shell.pointer_move((244, 80));
        shell.pointer_up((244, 80));
        assert_eq!(shell.selected, vec![a, b]);
        // Two selection frames, but just eight handle squares on the primary.
        let handles = shell
            .scene()
            .primitives
            .into_iter()
            .filter(|p| {
                matches!(
                    p,
                    CanvasPrimitive::Rect {
                        rect: CanvasRect {
                            width: 6,
                            height: 6,
                            ..
                        },
                        ..
                    }
                )
            })
            .count();
        assert_eq!(handles, 8);
        shell.clear_selection();
        assert!(shell.selected.is_empty());
    }

    #[test]
    fn multi_move_is_atomic_and_separate_gestures_do_not_merge() {
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let b = add_rect(
            &mut shell,
            WidgetKind::Label,
            root,
            Rect {
                x: 160,
                y: 40,
                width: 80,
                height: 32,
            },
        );
        shell.selected = vec![a, b];
        let before = shell.doc.clone();
        shell.pointer_down((50, 45));
        shell.pointer_move((82, 61));
        shell.pointer_move((98, 77));
        shell.pointer_up((98, 77));
        assert_eq!(shell.history.undo_len(), 1);
        assert_eq!(node_layout(&shell.doc, a).unwrap().x, 80);
        assert_eq!(node_layout(&shell.doc, b).unwrap().x, 208);
        let moved = shell.doc.clone();
        shell.pointer_down((100, 78));
        shell.pointer_move((116, 86));
        shell.pointer_up((116, 86));
        assert_eq!(shell.history.undo_len(), 2);
        shell.undo();
        assert_eq!(shell.doc, moved);
        shell.undo();
        assert_eq!(shell.doc, before);
        shell.redo();
        assert_eq!(shell.doc, moved);
    }

    #[test]
    fn gesture_return_to_origin_and_northwest_resize() {
        let (mut shell, a) = shell_with_button();
        let before = shell.doc.clone();
        shell.pointer_down((50, 45));
        shell.pointer_move((82, 61));
        shell.pointer_move((50, 45));
        shell.pointer_up((50, 45));
        assert_eq!(shell.doc, before);
        assert_eq!(shell.history.undo_len(), 0);
        shell.select(Some(a));
        shell.pointer_down((32, 32));
        shell.pointer_move((16, 16));
        shell.pointer_up((16, 16));
        let r = node_layout(&shell.doc, a).unwrap();
        assert_eq!((r.x, r.y, r.width, r.height), (16, 16, 112, 48));
        shell.undo();
        assert_eq!(shell.doc, before);
    }

    #[test]
    fn align_distribute_and_inspector_are_grouped_commands() {
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let b = add_rect(
            &mut shell,
            WidgetKind::Label,
            root,
            Rect {
                x: 160,
                y: 80,
                width: 80,
                height: 32,
            },
        );
        let c = add_rect(
            &mut shell,
            WidgetKind::Label,
            root,
            Rect {
                x: 400,
                y: 180,
                width: 40,
                height: 24,
            },
        );
        shell.selected = vec![a, b, c];
        let before = shell.doc.clone();
        assert!(shell.align(Alignment::Left));
        assert_eq!(node_layout(&shell.doc, b).unwrap().x, 32);
        shell.undo();
        assert_eq!(shell.doc, before);
        assert!(shell.distribute(Axis::Horizontal));
        assert_eq!(shell.history.undo_len(), 1);
        shell.undo();
        assert_eq!(shell.doc, before);
        assert!(shell.common_field(PropField::Text));
        assert!(!shell.common_field(PropField::Checked));
        assert!(shell.set_selection_prop(PropField::Text, Some(PropValue::Text("Shared".into()))));
        assert_eq!(
            shell.doc.find_node(b).unwrap().props.text.as_deref(),
            Some("Shared")
        );
        shell.undo();
        assert_eq!(shell.doc, before);
        shell.redo();
        assert_eq!(
            shell.doc.find_node(a).unwrap().props.text.as_deref(),
            Some("Shared")
        );
    }

    #[test]
    fn clipboard_multiple_subtrees_fresh_ids_and_exact_document_order() {
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let container = add_rect(
            &mut shell,
            WidgetKind::Container,
            root,
            Rect {
                x: 240,
                y: 80,
                width: 120,
                height: 100,
            },
        );
        // Interleave another branch between the parent and descendant.
        let other = add_rect(
            &mut shell,
            WidgetKind::Label,
            root,
            Rect {
                x: 400,
                y: 40,
                width: 80,
                height: 32,
            },
        );
        let child = add_rect(
            &mut shell,
            WidgetKind::Label,
            container,
            Rect {
                x: 250,
                y: 90,
                width: 80,
                height: 32,
            },
        );
        shell.selected = vec![a, container, child];
        let before = shell.doc.clone();
        assert!(shell.copy());
        assert!(shell.paste());
        let pasted = shell.selected.clone();
        assert_eq!(pasted.len(), 2);
        assert!(pasted
            .iter()
            .all(|id| ![a, container, child, other].contains(id)));
        assert_eq!(shell.doc.subtree_ids(pasted[1]).len(), 2);
        assert!(super::super::document::validate_structure(&shell.doc).is_empty());
        shell.undo();
        assert_eq!(shell.doc.nodes, before.nodes);
        shell.redo();
        assert!(pasted.iter().all(|id| shell.doc.find_node(*id).is_some()));
        shell.undo();
        shell.selected = vec![container, child];
        assert!(shell.cut());
        assert!(shell.doc.find_node(child).is_none());
        shell.undo();
        assert_eq!(shell.doc.nodes, before.nodes);
        shell.selected = vec![a];
        assert!(shell.duplicate());
        assert_ne!(shell.primary(), Some(a));
    }

    #[test]
    fn keyboard_nudge_resize_and_selection_cycle() {
        let (mut shell, a) = shell_with_button();
        shell.select(Some(a));
        shell.nudge((1, -1), false, false);
        let r = node_layout(&shell.doc, a).unwrap();
        assert_eq!((r.x, r.y), (33, 31));
        shell.nudge((1, 0), true, false);
        assert_eq!(node_layout(&shell.doc, a).unwrap().x, 41);
        shell.nudge((1, -1), false, true);
        let r = node_layout(&shell.doc, a).unwrap();
        assert_eq!((r.width, r.height), (97, 31));
        shell.cycle_selection(false);
        assert_eq!(shell.primary(), Some(a));
        shell.cycle_selection(true);
        assert_eq!(shell.primary(), Some(a));
        shell.clear_selection();
        shell.cycle_selection(true);
        assert_eq!(shell.primary(), Some(a));
    }

    #[test]
    fn drag_reparent_preserves_canvas_rect_and_undoes_with_move() {
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let target = add_rect(
            &mut shell,
            WidgetKind::Container,
            root,
            Rect {
                x: 240,
                y: 160,
                width: 160,
                height: 120,
            },
        );
        let before = shell.doc.clone();
        shell.pointer_down((50, 45));
        shell.pointer_move((274, 189));
        assert_eq!(shell.drop_target, Some(target));
        shell.pointer_up((274, 189));
        assert_eq!(shell.doc.find_node(a).unwrap().parent, Some(target));
        assert_eq!(node_layout(&shell.doc, a).unwrap().x, 256);
        assert!(super::super::document::validate_structure(&shell.doc).is_empty());
        assert_eq!(shell.history.undo_len(), 1);
        shell.undo();
        assert_eq!(shell.doc, before);
        shell.select(Some(target));
        let descendant = add_rect(
            &mut shell,
            WidgetKind::GroupBox,
            target,
            Rect {
                x: 280,
                y: 180,
                width: 100,
                height: 80,
            },
        );
        assert!(!shell.reparent_selection(descendant));
        assert!(!shell.reparent_selection(target));
        assert_eq!(shell.doc.find_node(target).unwrap().parent, Some(root));
    }

    #[test]
    fn z_order_is_unique_and_hit_test_matches_rendering() {
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let rect = node_layout(&shell.doc, a).unwrap();
        let b = add_rect(&mut shell, WidgetKind::Label, root, rect);
        shell.select(Some(a));
        let before = shell.doc.clone();
        assert_eq!(hit_test(&shell.doc, (50, 45)), Some(b));
        assert!(shell.reorder_selection(true));
        assert_eq!(hit_test(&shell.doc, (50, 45)), Some(a));
        assert!(super::super::document::validate_structure(&shell.doc).is_empty());
        shell.undo();
        assert_eq!(shell.doc, before);
        shell.redo();
        assert!(shell.reorder_selection(false));
        assert_eq!(hit_test(&shell.doc, (50, 45)), Some(b));
    }

    #[test]
    fn zoom_inverts_pointer_placement_and_clamps_without_editing() {
        let mut shell = EditorShell::new("Zoom");
        shell.set_zoom(2.0);
        assert_eq!(shell.design_point((64, 96)), (32, 48));
        shell.arm(WidgetKind::Label);
        shell.pointer_down((64, 96));
        let id = shell.primary().unwrap();
        assert_eq!(node_layout(&shell.doc, id).unwrap().x, 32);
        assert_eq!(shell.scene().logical_width, 1440.0);
        let checkpoint = shell.checkpoint();
        shell.set_zoom(100.0);
        assert_eq!(shell.zoom(), 4.0);
        shell.set_zoom(0.0);
        assert_eq!(shell.zoom(), 0.25);
        shell.set_zoom(f32::NAN);
        assert_eq!(shell.zoom(), 0.25);
        assert_eq!(shell.checkpoint(), checkpoint);
    }

    #[test]
    fn group_preview_and_shared_color_are_undoable() {
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let b = add_rect(
            &mut shell,
            WidgetKind::Label,
            root,
            Rect {
                x: 160,
                y: 40,
                width: 80,
                height: 32,
            },
        );
        shell.selected = vec![a, b];
        let color = super::super::document::Rgb {
            r: 10,
            g: 20,
            b: 30,
        };
        assert!(shell.set_selection_prop(
            PropField::BackgroundColor,
            Some(PropValue::BackgroundColor(color))
        ));
        let batch = shell.take_preview_batch();
        assert_eq!(super::super::preview::patch_ops(&batch.commands).len(), 2);
        assert_eq!(
            shell.doc.find_node(b).unwrap().props.background_color,
            Some(color)
        );
        shell.undo();
        assert_eq!(shell.doc.find_node(a).unwrap().props.background_color, None);
    }
    #[test]
    fn multi_root_preview_removal_destroys_every_native_widget() {
        use super::super::preview::PreviewSession;
        use native_gui::{backend::mock::MockBackend, Ui};
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let container = add_rect(
            &mut shell,
            WidgetKind::Container,
            root,
            Rect {
                x: 240,
                y: 80,
                width: 120,
                height: 100,
            },
        );
        let child = add_rect(
            &mut shell,
            WidgetKind::Label,
            container,
            Rect {
                x: 250,
                y: 90,
                width: 80,
                height: 32,
            },
        );
        shell.selected = vec![a, container];
        shell.copy();
        shell.paste();
        shell.take_preview_batch();
        let mut ui = Ui::new(MockBackend::default());
        let mut preview = PreviewSession::open(&mut ui, &shell.doc).unwrap();
        let count = ui.widget_count();
        let pasted_widgets: Vec<_> = shell
            .selected
            .iter()
            .flat_map(|id| shell.doc.subtree_ids(*id))
            .map(|id| preview.widget_id(id).unwrap())
            .collect();
        shell.undo();
        let batch = shell.take_preview_batch();
        preview
            .refresh(&mut ui, &shell.doc, &batch.commands)
            .unwrap();
        assert_eq!(ui.widget_count(), count - 3);
        assert!(pasted_widgets.iter().all(|id| ui.widget(*id).is_none()));
        shell.selected = vec![a, container, child];
        shell.delete_selection();
        let batch = shell.take_preview_batch();
        preview
            .refresh(&mut ui, &shell.doc, &batch.commands)
            .unwrap();
        assert_eq!(ui.widget_count(), 1);
        shell.undo();
        let batch = shell.take_preview_batch();
        preview
            .refresh(&mut ui, &shell.doc, &batch.commands)
            .unwrap();
        assert_eq!(ui.widget_count(), 4);
    }

    #[test]
    fn simple_click_collapses_but_drag_retains_multi_selection() {
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let b = add_rect(
            &mut shell,
            WidgetKind::Label,
            root,
            Rect {
                x: 160,
                y: 40,
                width: 80,
                height: 32,
            },
        );
        shell.selected = vec![a, b];
        shell.pointer_down((50, 45));
        assert_eq!(shell.selected.len(), 2, "wait to distinguish a drag");
        shell.pointer_up((50, 45));
        assert_eq!(shell.selected, vec![a]);
    }

    #[test]
    fn drop_over_descendant_is_refused_not_retargeted_to_window() {
        let (mut shell, _) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let outer = add_rect(
            &mut shell,
            WidgetKind::Container,
            root,
            Rect {
                x: 0,
                y: 0,
                width: 400,
                height: 300,
            },
        );
        let moving = add_rect(
            &mut shell,
            WidgetKind::GroupBox,
            outer,
            Rect {
                x: 160,
                y: 160,
                width: 80,
                height: 80,
            },
        );
        let child = add_rect(
            &mut shell,
            WidgetKind::Container,
            moving,
            Rect {
                x: 260,
                y: 180,
                width: 80,
                height: 80,
            },
        );
        shell.select(Some(moving));
        assert_eq!(shell.container_at((280, 200)), None);
        assert!(!shell.reparent_selection(child));
        assert_eq!(shell.doc.find_node(moving).unwrap().parent, Some(outer));
    }
    #[test]
    fn preview_reparent_keeps_canvas_position_in_native_parent_coordinates() {
        use super::super::preview::PreviewSession;
        use native_gui::{backend::mock::MockBackend, Ui};
        let (mut shell, a) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let container = add_rect(
            &mut shell,
            WidgetKind::Container,
            root,
            Rect {
                x: 16,
                y: 16,
                width: 200,
                height: 160,
            },
        );
        let mut ui = Ui::new(MockBackend::default());
        let mut preview = PreviewSession::open(&mut ui, &shell.doc).unwrap();
        let widget = preview.widget_id(a).unwrap();
        shell.select(Some(a));
        shell.reparent_selection(container);
        let batch = shell.take_preview_batch();
        preview
            .refresh(&mut ui, &shell.doc, &batch.commands)
            .unwrap();
        assert_eq!(ui.widget(widget).unwrap().position, Some((16, 16)));
        assert_eq!(node_layout(&shell.doc, a).unwrap().x, 32);
        shell.undo();
        let batch = shell.take_preview_batch();
        preview
            .refresh(&mut ui, &shell.doc, &batch.commands)
            .unwrap();
        assert_eq!(ui.widget(widget).unwrap().position, Some((32, 32)));
        shell.reorder_selection(true);
        assert!(
            shell.take_preview_batch().rebuild,
            "stacking uses a full preview rebuild"
        );
    }
    #[test]
    fn reparented_child_is_above_parent_but_below_later_sibling() {
        use super::super::interaction::{hit_test, stacking_key};
        let (mut shell, child) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let parent = add_rect(
            &mut shell,
            WidgetKind::Container,
            root,
            Rect {
                x: 16,
                y: 16,
                width: 240,
                height: 200,
            },
        );
        shell.doc.find_node_mut(parent).unwrap().z = 1;
        shell.select(Some(child));
        assert!(shell.reparent_selection(parent));
        assert_eq!(shell.doc.find_node(child).unwrap().z, 0);
        assert_eq!(hit_test(&shell.doc, (50, 45)), Some(child));
        assert!(stacking_key(&shell.doc, child) > stacking_key(&shell.doc, parent));
        let sibling = add_rect(
            &mut shell,
            WidgetKind::Label,
            root,
            Rect {
                x: 32,
                y: 32,
                width: 96,
                height: 32,
            },
        );
        shell.doc.find_node_mut(sibling).unwrap().z = 2;
        assert_eq!(hit_test(&shell.doc, (50, 45)), Some(sibling));
        // A large child z must not jump above its parent's next sibling.
        shell.doc.find_node_mut(child).unwrap().z = 99;
        assert_eq!(hit_test(&shell.doc, (50, 45)), Some(sibling));
    }

    #[test]
    fn container_nudge_and_drag_translate_subtree_once_and_undo_atomically() {
        let (mut shell, child) = shell_with_button();
        let root = shell.doc.window_node().unwrap().id;
        let parent = add_rect(
            &mut shell,
            WidgetKind::Container,
            root,
            Rect {
                x: 16,
                y: 16,
                width: 240,
                height: 200,
            },
        );
        shell.doc.find_node_mut(child).unwrap().parent = Some(parent);
        shell.selected = vec![parent, child];
        assert!(shell.nudge((1, 0), false, false));
        assert_eq!(node_layout(&shell.doc, parent).unwrap().x, 17);
        assert_eq!(node_layout(&shell.doc, child).unwrap().x, 33);
        assert!(shell.undo());
        assert_eq!(node_layout(&shell.doc, parent).unwrap().x, 16);
        assert_eq!(node_layout(&shell.doc, child).unwrap().x, 32);
        shell.select(Some(parent));
        shell.pointer_down((200, 160));
        shell.pointer_move((216, 168));
        shell.pointer_move((224, 176));
        shell.pointer_up((224, 176));
        assert_eq!(node_layout(&shell.doc, parent).unwrap().x, 40);
        assert_eq!(node_layout(&shell.doc, child).unwrap().x, 56);
        assert_eq!(node_layout(&shell.doc, child).unwrap().y, 48);
        assert!(shell.undo());
        assert_eq!(node_layout(&shell.doc, parent).unwrap().x, 16);
        assert_eq!(node_layout(&shell.doc, child).unwrap().x, 32);
        assert!(shell.redo());
        assert_eq!(node_layout(&shell.doc, child).unwrap().x, 56);
    }
}
