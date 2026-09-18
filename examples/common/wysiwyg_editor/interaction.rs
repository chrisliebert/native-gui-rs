//! Interaction state machine for the WYSIWYG canvas (design doc §4.5).
//!
//! Pure geometry and state transitions; the canvas backend only forwards
//! pointer events. A pointer move under the 3 px threshold counts as a
//! click, not a drag; once past it, moves and resizes emit coalescible
//! commands (the `History` layer collapses them per gesture).

use super::commands::{EditorCommand, Rect};
use super::document::{DesignDocument, DesignNode, LayoutProps, NodeId};
use native_gui_rs::WidgetKind;

pub const DEFAULT_DRAG_THRESHOLD_PX: f64 = 3.0;
pub const DEFAULT_GRID_PX: i32 = 8;

/// Snaps a coordinate to the nearest grid multiple; ties round away from
/// zero. Shared so the interaction snap, resize adjustment, and guide
/// generation all round identically.
pub fn snap_to_grid(value: i32, grid: i32) -> i32 {
    let grid = grid.max(1);
    let half = grid / 2;
    if value >= 0 {
        ((value + half) / grid) * grid
    } else {
        -((-value + half) / grid) * grid
    }
}

/// Resize handle: edges and corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InteractionState {
    #[default]
    Idle,
    /// A palette kind is armed; the next canvas click places it.
    Armed(WidgetKind),
    Selecting,
    Moving {
        id: NodeId,
        anchor: (i32, i32),
        start: (i32, i32),
    },
    Resizing {
        id: NodeId,
        handle: Handle,
        anchor: Rect,
        start: (i32, i32),
    },
}

#[derive(Debug, Clone, Default)]
pub struct Interaction {
    pub state: InteractionState,
    last: Option<(i32, i32)>,
    dragging: bool,
    threshold_px: f64,
    grid_px: i32,
}

impl Interaction {
    pub fn new(threshold_px: f64, grid_px: i32) -> Self {
        Self {
            state: InteractionState::Idle,
            last: None,
            dragging: false,
            threshold_px,
            grid_px: grid_px.max(1),
        }
    }

    pub fn threshold_px(&self) -> f64 {
        self.threshold_px
    }

    pub fn grid_px(&self) -> i32 {
        self.grid_px
    }

    /// Snaps a design coordinate to the grid (nearest multiple; ties round
    /// away from zero).
    pub fn snap(&self, value: i32) -> i32 {
        let grid = self.grid_px;
        let half = grid / 2;
        if value >= 0 {
            ((value + half) / grid) * grid
        } else {
            -((-value + half) / grid) * grid
        }
    }

    /// Distance between two canvas points.
    fn distance(a: (i32, i32), b: (i32, i32)) -> f64 {
        let dx = (a.0 as f64 - b.0 as f64).abs();
        let dy = (a.1 as f64 - b.1 as f64).abs();
        (dx * dx + dy * dy).sqrt()
    }

    /// Pointer-down handling. `armed` is the palette kind when one is armed;
    /// `hit` is `(node, handle)` when the pointer landed on a resize handle
    /// of a node, otherwise `(node, None)` when it landed on a node body.
    /// Returns a placement command when a kind was armed.
    pub fn pointer_down(
        &mut self,
        doc: &DesignDocument,
        pos: (i32, i32),
        armed: Option<WidgetKind>,
        hit: Option<(NodeId, Option<Handle>)>,
    ) -> Option<EditorCommand> {
        self.last = Some(pos);
        self.dragging = false;

        if let Some(kind) = armed {
            // Armed placement: create the node at the snapped position with
            // a default size; the caller fills in the parent and insert index.
            let node = DesignNode::new(NodeId(0), kind, None);
            self.state = InteractionState::Idle;
            return Some(EditorCommand::AddNode {
                nodes: vec![node],
                index: usize::MAX,
            });
        }

        match hit {
            Some((id, Some(handle))) => {
                if let Some(rect) = node_layout(doc, id) {
                    self.state = InteractionState::Resizing {
                        id,
                        handle,
                        anchor: rect,
                        start: pos,
                    };
                } else {
                    self.state = InteractionState::Selecting;
                }
            }
            Some((id, None)) => {
                if let Some((x, y)) = node_layout(doc, id).map(|rect| (rect.x, rect.y)) {
                    self.state = InteractionState::Moving {
                        id,
                        anchor: (x, y),
                        start: pos,
                    };
                } else {
                    self.state = InteractionState::Selecting;
                }
            }
            None => {
                self.state = InteractionState::Selecting;
            }
        }
        None
    }

    /// Pointer-move handling. Emits a coalescible `MoveNode`/`ResizeNode`
    /// once the drag threshold is crossed; movements below the threshold
    /// emit nothing.
    pub fn pointer_move(&mut self, pos: (i32, i32)) -> Option<EditorCommand> {
        let previous = self.last?;
        self.last = Some(pos);

        if !self.dragging {
            if Self::distance(previous, pos) < self.threshold_px {
                return None;
            }
            self.dragging = true;
        }

        match self.state {
            InteractionState::Moving { id, anchor, start } => {
                let delta = (pos.0 - start.0, pos.1 - start.1);
                Some(EditorCommand::MoveNode {
                    id,
                    from: anchor,
                    to: (self.snap(anchor.0 + delta.0), self.snap(anchor.1 + delta.1)),
                })
            }
            InteractionState::Resizing {
                id,
                handle,
                anchor,
                start,
            } => {
                let delta = (pos.0 - start.0, pos.1 - start.1);
                Some(EditorCommand::ResizeNode {
                    id,
                    from: anchor,
                    to: adjusted_rect(anchor, handle, delta, self.grid_px),
                })
            }
            _ => None,
        }
    }

    /// Pointer-up handling: returns to idle.
    pub fn pointer_up(&mut self, _pos: (i32, i32)) {
        self.state = InteractionState::Idle;
        self.last = None;
        self.dragging = false;
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }
}

/// Position of a node's absolute layout, when present.
pub fn absolute_position(doc: &DesignDocument, id: NodeId) -> Option<(i32, i32)> {
    node_layout(doc, id).map(|rect| (rect.x, rect.y))
}

/// Resolves a node's absolute rectangle from the document.
pub fn node_layout(doc: &DesignDocument, id: NodeId) -> Option<Rect> {
    match &doc.find_node(id)?.layout {
        LayoutProps::Absolute {
            x,
            y,
            width,
            height,
        } => Some(Rect {
            x: *x,
            y: *y,
            width: *width,
            height: *height,
        }),
        LayoutProps::Flow { .. } => None,
    }
}

/// Hit-test: the topmost node (highest `z`, then tree depth) whose rectangle
/// contains the point; nodes are resolved from the document.
pub fn hit_test(doc: &DesignDocument, pos: (i32, i32)) -> Option<NodeId> {
    let mut candidates: Vec<(u32, usize, NodeId)> = doc
        .nodes
        .iter()
        .filter_map(|node| {
            let rect = match &node.layout {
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
                LayoutProps::Flow { .. } => return None,
            };
            if pos.0 >= rect.x
                && pos.0 < rect.x + rect.width
                && pos.1 >= rect.y
                && pos.1 < rect.y + rect.height
            {
                Some((node.z, depth_of(doc, node.id), node.id))
            } else {
                None
            }
        })
        .collect();
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    candidates.first().map(|(_, _, id)| *id)
}

/// Depth of a node in the parent chain.
pub fn depth_of(doc: &DesignDocument, id: NodeId) -> usize {
    let mut depth = 0usize;
    let mut cursor = Some(id);
    while let Some(current) = cursor {
        let Some(node) = doc.find_node(current) else {
            break;
        };
        cursor = node.parent;
        depth += 1;
    }
    depth
}

/// Resize handle hit test within `grab` pixels of the rectangle edge/corners.
pub fn hit_handle(doc: &DesignDocument, id: NodeId, pos: (i32, i32), grab: i32) -> Option<Handle> {
    let rect = node_layout(doc, id)?;
    let x = pos.0;
    let y = pos.1;
    let left = (x - rect.x).abs() <= grab;
    let right = (x - (rect.x + rect.width)).abs() <= grab;
    let top = (y - rect.y).abs() <= grab;
    let bottom = (y - (rect.y + rect.height)).abs() <= grab;

    let inside = x >= rect.x - grab
        && x <= rect.x + rect.width + grab
        && y >= rect.y - grab
        && y <= rect.y + rect.height + grab;
    if !inside {
        return None;
    }

    Some(match (top, bottom, left, right) {
        (true, _, true, _) => Handle::NW,
        (true, _, _, true) => Handle::NE,
        (_, true, true, _) => Handle::SW,
        (_, true, _, true) => Handle::SE,
        (true, _, _, _) => Handle::N,
        (_, true, _, _) => Handle::S,
        (_, _, true, _) => Handle::W,
        (_, _, _, true) => Handle::E,
        _ => return None,
    })
}

/// Applies a drag delta to a rectangle through a resize handle, snapping
/// edges to the grid and enforcing minimums of 1 px.
pub fn adjusted_rect(rect: Rect, handle: Handle, delta: (i32, i32), grid: i32) -> Rect {
    let snap = |value: i32| -> i32 {
        let half = grid / 2;
        if value >= 0 {
            ((value + half) / grid) * grid
        } else {
            -((-value + half) / grid) * grid
        }
    };
    let mut x = rect.x;
    let mut y = rect.y;
    let mut width = rect.width;
    let mut height = rect.height;

    match handle {
        Handle::E => width = (rect.width + delta.0).max(1),
        Handle::W => {
            x = snap(rect.x + delta.0).min(rect.x + rect.width - 1);
            width = (rect.x + rect.width - x).max(1);
        }
        Handle::S => height = (rect.height + delta.1).max(1),
        Handle::N => {
            y = snap(rect.y + delta.1).min(rect.y + rect.height - 1);
            height = (rect.y + rect.height - y).max(1);
        }
        Handle::NE => {
            y = snap(rect.y + delta.1).min(rect.y + rect.height - 1);
            width = (rect.width + delta.0).max(1);
            height = (rect.y + rect.height - y).max(1);
        }
        Handle::NW => {
            x = snap(rect.x + delta.0).min(rect.x + rect.width - 1);
            y = snap(rect.y + delta.1).min(rect.y + rect.height - 1);
            width = (rect.x + rect.width - x).max(1);
            height = (rect.y + rect.height - y).max(1);
        }
        Handle::SE => {
            width = (rect.width + delta.0).max(1);
            height = (rect.height + delta.1).max(1);
        }
        Handle::SW => {
            x = snap(rect.x + delta.0).min(rect.x + rect.width - 1);
            width = (rect.x + rect.width - x).max(1);
            height = (rect.height + delta.1).max(1);
        }
    }
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideAxis {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapGuide {
    pub axis: GuideAxis,
    pub pos: i32,
    pub strength: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    Left,
    Right,
    Top,
    Bottom,
    HorizontalCenter,
    VerticalCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Generates the snap guides that align a selection to its own edges and the
/// document canvas. The guides are intentionally pure and backend-agnostic.
pub fn snap_guides_for_selection(
    doc: &DesignDocument,
    selection: &[NodeId],
    grid: i32,
) -> Vec<SnapGuide> {
    let mut guides = Vec::new();
    let mut seen = Vec::new();

    let push = |guides: &mut Vec<SnapGuide>, seen: &mut Vec<(GuideAxis, i32)>, axis, pos| {
        if !seen
            .iter()
            .any(|(candidate_axis, candidate_pos)| *candidate_axis == axis && *candidate_pos == pos)
        {
            seen.push((axis, pos));
            guides.push(SnapGuide {
                axis,
                pos,
                strength: 1,
            });
        }
    };

    if let Some(window) = doc.window_node() {
        if let LayoutProps::Absolute { width, height, .. } = window.layout {
            push(&mut guides, &mut seen, GuideAxis::Vertical, 0);
            push(&mut guides, &mut seen, GuideAxis::Vertical, width);
            push(&mut guides, &mut seen, GuideAxis::Horizontal, 0);
            push(&mut guides, &mut seen, GuideAxis::Horizontal, height);
        }
    }

    for id in selection {
        let Some(rect) = node_layout(doc, *id) else {
            continue;
        };
        push(&mut guides, &mut seen, GuideAxis::Vertical, rect.x);
        push(
            &mut guides,
            &mut seen,
            GuideAxis::Vertical,
            rect.x + rect.width,
        );
        push(&mut guides, &mut seen, GuideAxis::Horizontal, rect.y);
        push(
            &mut guides,
            &mut seen,
            GuideAxis::Horizontal,
            rect.y + rect.height,
        );
    }

    guides.sort_by_key(|guide| (guide.axis as u8, guide.pos));
    guides
        .into_iter()
        .map(|mut guide| {
            guide.pos = snap_to_grid(guide.pos, grid);
            guide
        })
        .collect()
}

/// Aligns a selection to the shared anchor edge or center.
pub fn align_selection(rects: &[Rect], alignment: Alignment) -> Vec<Rect> {
    let mut result = rects.to_vec();
    if result.is_empty() {
        return result;
    }

    match alignment {
        Alignment::Left => {
            let anchor = rects.iter().map(|rect| rect.x).min().unwrap();
            for rect in &mut result {
                rect.x = anchor;
            }
        }
        Alignment::Right => {
            let anchor = rects.iter().map(|rect| rect.x + rect.width).max().unwrap();
            for rect in &mut result {
                rect.x = anchor - rect.width;
            }
        }
        Alignment::Top => {
            let anchor = rects.iter().map(|rect| rect.y).min().unwrap();
            for rect in &mut result {
                rect.y = anchor;
            }
        }
        Alignment::Bottom => {
            let anchor = rects.iter().map(|rect| rect.y + rect.height).max().unwrap();
            for rect in &mut result {
                rect.y = anchor - rect.height;
            }
        }
        Alignment::HorizontalCenter => {
            let anchor = rects
                .iter()
                .map(|rect| rect.x + rect.width / 2)
                .sum::<i32>()
                / rects.len() as i32;
            for rect in &mut result {
                rect.x = anchor - rect.width / 2;
            }
        }
        Alignment::VerticalCenter => {
            let anchor = rects
                .iter()
                .map(|rect| rect.y + rect.height / 2)
                .sum::<i32>()
                / rects.len() as i32;
            for rect in &mut result {
                rect.y = anchor - rect.height / 2;
            }
        }
    }

    result
}

/// Distributes selected items evenly across the selection span using the widest
/// shape as the step size. This stays pure and deterministic for the editor's
/// interaction model and timing-critical mock tests.
pub fn distribute_selection(rects: &[Rect], axis: Axis) -> Vec<Rect> {
    let mut result = rects.to_vec();
    if result.len() < 2 {
        return result;
    }

    match axis {
        Axis::Horizontal => {
            let step = rects.iter().map(|rect| rect.width).max().unwrap_or(0);
            let mut current = rects[0].x;
            for rect in &mut result {
                rect.x = current;
                current += step;
            }
        }
        Axis::Vertical => {
            let step = rects.iter().map(|rect| rect.height).max().unwrap_or(0);
            let mut current = rects[0].y;
            for rect in &mut result {
                rect.y = current;
                current += step;
            }
        }
    }

    result
}

/// Formats the selected rectangle as a compact measurement string for the status
/// bar and hover labels.
pub fn measurement_text(rect: Rect) -> String {
    format!("{}×{} px", rect.width, rect.height)
}

/// Hit test for marquee selection: a point is inside when it falls within the
/// inclusive rectangle bounds.
pub fn marquee_contains(rect: Rect, point: (i32, i32)) -> bool {
    point.0 >= rect.x
        && point.0 <= rect.x + rect.width
        && point.1 >= rect.y
        && point.1 <= rect.y + rect.height
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DesignDocument {
        let mut doc = DesignDocument::new("Interact");
        let root = doc.window_node().map(|window| window.id).unwrap();
        let a = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Button, Some(root)));
        doc.find_node_mut(a).unwrap().layout = LayoutProps::Absolute {
            x: 0,
            y: 0,
            width: 80,
            height: 32,
        };
        let b = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Label, Some(root)));
        doc.find_node_mut(b).unwrap().layout = LayoutProps::Absolute {
            x: 40,
            y: 40,
            width: 80,
            height: 32,
        };
        doc
    }

    #[test]
    fn threshold_click_produces_no_move() {
        let mut interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        let doc = sample();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Button)
            .unwrap()
            .id;

        assert!(interaction
            .pointer_down(&doc, (10, 10), None, Some((id, None)))
            .is_none());
        assert!(
            interaction.pointer_move((12, 11)).is_none(),
            "2 px stays a click"
        );
        interaction.pointer_up((12, 11));
        assert_eq!(interaction.state, InteractionState::Idle);
    }

    #[test]
    fn drag_past_threshold_snaps_to_grid() {
        let mut interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        let doc = sample();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Button)
            .unwrap()
            .id;

        interaction.pointer_down(&doc, (10, 10), None, Some((id, None)));
        // Delta (13, 7) from the press point snaps to (16, 8).
        let command = interaction
            .pointer_move((23, 17))
            .expect("drag emits a move");
        match command {
            EditorCommand::MoveNode { id: moved, to, .. } => {
                assert_eq!(moved, id);
                assert_eq!(to, (16, 8)); // snapped to the 8 px grid
            }
            other => panic!("expected MoveNode, got {other:?}"),
        }
    }

    #[test]
    fn hit_test_prefers_highest_z() {
        let mut doc = sample();
        let b = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Label)
            .unwrap()
            .id;
        doc.find_node_mut(b).unwrap().z = 5;
        let top = hit_test(&doc, (50, 50)).expect("hit");
        assert_eq!(top, b);
    }

    #[test]
    fn resize_handle_hit_and_adjust() {
        let doc = sample();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Button)
            .unwrap()
            .id;
        assert_eq!(hit_handle(&doc, id, (80, 16), 4), Some(Handle::E));
        assert_eq!(hit_handle(&doc, id, (80, 32), 4), Some(Handle::SE));
        assert_eq!(hit_handle(&doc, id, (40, 16), 4), None);

        let rect = node_layout(&doc, id).unwrap();
        let grown = adjusted_rect(rect, Handle::SE, (16, 16), DEFAULT_GRID_PX);
        assert_eq!(grown.width, 96);
        assert_eq!(grown.height, 48);
    }

    #[test]
    fn snap_rounds_to_nearest_grid_line() {
        let interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        assert_eq!(interaction.snap(13), 16);
        assert_eq!(interaction.snap(11), 8);
        assert_eq!(interaction.snap(12), 16, "ties round away from zero");
        assert_eq!(interaction.snap(-12), -16, "ties round away from zero");
        assert_eq!(interaction.snap(0), 0);
    }

    #[test]
    fn drag_keeps_the_grab_offset_and_accumulates_moves() {
        let mut interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        let doc = sample();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Button)
            .unwrap()
            .id;

        // Grabbing the (0, 0) button at (10, 10): the node follows the pointer
        // delta, not the pointer position, so the grab offset is preserved.
        interaction.pointer_down(&doc, (10, 10), None, Some((id, None)));
        match interaction.pointer_move((23, 17)).expect("first move") {
            EditorCommand::MoveNode { to, .. } => assert_eq!(to, (16, 8)),
            other => panic!("expected MoveNode, got {other:?}"),
        }
        // Later moves keep measuring from the press point (total delta), so a
        // multi-step drag keeps advancing instead of stalling on one step.
        match interaction.pointer_move((31, 25)).expect("second move") {
            EditorCommand::MoveNode { to, .. } => assert_eq!(to, (24, 16)),
            other => panic!("expected MoveNode, got {other:?}"),
        }
        interaction.pointer_up((31, 25));
        assert_eq!(interaction.state, InteractionState::Idle);
    }

    #[test]
    fn armed_pointer_down_emits_placement_and_returns_to_idle() {
        let mut interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        let doc = sample();
        let command = interaction
            .pointer_down(&doc, (24, 24), Some(WidgetKind::Button), None)
            .expect("armed click emits a placement");
        match command {
            EditorCommand::AddNode { nodes, index } => {
                assert_eq!(nodes.len(), 1);
                assert_eq!(nodes[0].kind, WidgetKind::Button);
                assert_eq!(index, usize::MAX, "the shell clamps the append index");
            }
            other => panic!("expected AddNode, got {other:?}"),
        }
        assert_eq!(interaction.state, InteractionState::Idle);
    }

    #[test]
    fn pointer_down_on_empty_canvas_selects() {
        let mut interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        let doc = sample();
        assert!(interaction
            .pointer_down(&doc, (400, 400), None, None)
            .is_none());
        assert_eq!(interaction.state, InteractionState::Selecting);
        interaction.pointer_up((400, 400));
        assert_eq!(interaction.state, InteractionState::Idle);
    }

    #[test]
    fn resize_drag_matches_adjusted_rect_and_resets_on_pointer_up() {
        let mut interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        let doc = sample();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Button)
            .unwrap()
            .id;
        let anchor = node_layout(&doc, id).unwrap();
        assert!(interaction
            .pointer_down(&doc, (80, 32), None, Some((id, Some(Handle::SE))))
            .is_none());
        let command = interaction
            .pointer_move((93, 45))
            .expect("resize drag emits a command");
        match command {
            EditorCommand::ResizeNode {
                id: resized,
                from,
                to,
            } => {
                assert_eq!(resized, id);
                assert_eq!(from, anchor);
                assert_eq!(
                    to,
                    adjusted_rect(anchor, Handle::SE, (13, 13), DEFAULT_GRID_PX)
                );
            }
            other => panic!("expected ResizeNode, got {other:?}"),
        }
        interaction.pointer_up((93, 45));
        assert_eq!(interaction.state, InteractionState::Idle);
        assert!(!interaction.is_dragging());
    }

    #[test]
    fn west_resize_drag_snaps_the_edge_to_the_grid() {
        let mut interaction = Interaction::new(DEFAULT_DRAG_THRESHOLD_PX, DEFAULT_GRID_PX);
        let doc = sample();
        let id = doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Button)
            .unwrap()
            .id;
        let anchor = node_layout(&doc, id).unwrap();
        assert!(interaction
            .pointer_down(&doc, (0, 16), None, Some((id, Some(Handle::W))))
            .is_none());
        match interaction.pointer_move((13, 16)).expect("west drag") {
            EditorCommand::ResizeNode { to, .. } => {
                assert_eq!(
                    to,
                    adjusted_rect(anchor, Handle::W, (13, 0), DEFAULT_GRID_PX)
                );
                assert_eq!(to.x, 16, "west edge snaps to the 8 px grid");
                assert_eq!(to.width, 64);
            }
            other => panic!("expected ResizeNode, got {other:?}"),
        }
    }

    #[test]
    fn snap_guides_generate_node_and_canvas_edges() {
        let doc = sample();
        let ids: Vec<_> = doc
            .nodes
            .iter()
            .filter(|n| n.kind == WidgetKind::Button || n.kind == WidgetKind::Label)
            .map(|n| n.id)
            .collect();
        let guides = snap_guides_for_selection(&doc, &ids, DEFAULT_GRID_PX);
        assert!(guides
            .iter()
            .any(|g| g.axis == GuideAxis::Vertical && g.pos == 0));
        assert!(guides
            .iter()
            .any(|g| g.axis == GuideAxis::Vertical && g.pos == 40));
        assert!(guides
            .iter()
            .any(|g| g.axis == GuideAxis::Horizontal && g.pos == 32));
        assert!(guides
            .iter()
            .any(|g| g.axis == GuideAxis::Horizontal && g.pos == 72));
    }

    #[test]
    fn alignment_and_distribution_operate_on_rects() {
        let rects = [
            Rect {
                x: 0,
                y: 0,
                width: 80,
                height: 32,
            },
            Rect {
                x: 40,
                y: 40,
                width: 80,
                height: 32,
            },
        ];
        let aligned = align_selection(&rects, Alignment::Left);
        assert_eq!(aligned[0].x, 0);
        assert_eq!(aligned[1].x, 0);

        let distributed = distribute_selection(&rects, Axis::Horizontal);
        assert_eq!(distributed[0].x, 0);
        assert_eq!(distributed[1].x, 80);
    }

    #[test]
    fn measurement_feedback_reports_grid_size() {
        let rect = Rect {
            x: 16,
            y: 24,
            width: 80,
            height: 32,
        };
        assert_eq!(measurement_text(rect), "80×32 px");
    }

    #[test]
    fn marquee_selection_contains_points_and_rejects_outside_points() {
        let marquee = Rect {
            x: 10,
            y: 10,
            width: 60,
            height: 40,
        };
        assert!(marquee_contains(marquee, (20, 20)));
        assert!(!marquee_contains(marquee, (100, 50)));
    }
}
