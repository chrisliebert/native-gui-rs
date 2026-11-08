//! Interaction state machine for the WYSIWYG canvas (design doc §4.5).
//!
//! Pure geometry and state transitions; the canvas backend only forwards
//! pointer events. A pointer move under the 3 px threshold counts as a
//! click, not a drag; once past it, moves and resizes emit coalescible
//! commands (the `History` layer collapses them per gesture).

use super::commands::{EditorCommand, Rect};
use super::document::{DesignDocument, DesignNode, LayoutProps, NodeId};
use native_gui::WidgetKind;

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
            let origin = match self.state {
                InteractionState::Moving { start, .. }
                | InteractionState::Resizing { start, .. } => start,
                _ => previous,
            };
            if Self::distance(origin, pos) < self.threshold_px {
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

/// Hierarchical paint key: z is sibling-relative, descendants follow their
/// ancestor, and a later sibling paints above the earlier sibling's subtree.
/// Node ids provide a deterministic tie-break for equal sibling z values.
pub fn stacking_key(doc: &DesignDocument, id: NodeId) -> Vec<(u32, NodeId)> {
    let mut path = Vec::new();
    let mut cursor = Some(id);
    while let Some(current) = cursor {
        if path.len() >= doc.nodes.len() {
            break;
        } // tolerate invalid cycles
        let Some(node) = doc.find_node(current) else {
            break;
        };
        path.push((node.z, node.id));
        cursor = node.parent;
    }
    path.reverse();
    path
}

/// Hit-test in the same hierarchical order as canvas and native preview.
pub fn hit_test(doc: &DesignDocument, pos: (i32, i32)) -> Option<NodeId> {
    doc.nodes
        .iter()
        .filter(|node| {
            node_layout(doc, node.id).is_some_and(|rect| {
                pos.0 >= rect.x
                    && pos.0 < rect.x + rect.width
                    && pos.1 >= rect.y
                    && pos.1 < rect.y + rect.height
            })
        })
        .max_by_key(|node| stacking_key(doc, node.id))
        .map(|node| node.id)
}

/// Normalize symbolic backend keys and Cocoa charactersIgnoringModifiers.
pub fn normalize_key(key: &str) -> String {
    match key {
        "\u{f702}" => "arrowleft",
        "\u{f703}" => "arrowright",
        "\u{f700}" => "arrowup",
        "\u{f701}" => "arrowdown",
        "\u{7f}" | "\u{8}" => "backspace",
        "\u{f728}" => "delete",
        "\u{1b}" => "escape",
        "\t" | "\u{19}" => "tab",
        "\u{f705}" => "f2",
        _ => return key.to_ascii_lowercase(),
    }
    .to_owned()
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

    // Include sibling/container edges and centers close to the active selection.
    // Keep grid guides, but do not quantize object edges away from their actual position.
    let rects: Vec<_> = selection
        .iter()
        .filter_map(|id| node_layout(doc, *id))
        .collect();
    for node in &doc.nodes {
        if selection.contains(&node.id) {
            continue;
        }
        let Some(r) = node_layout(doc, node.id) else {
            continue;
        };
        for x in [r.x, r.x + r.width / 2, r.x + r.width] {
            if rects.iter().any(|s| {
                [s.x, s.x + s.width / 2, s.x + s.width]
                    .iter()
                    .any(|v| (v - x).abs() <= grid.max(1))
            }) {
                push(&mut guides, &mut seen, GuideAxis::Vertical, x);
            }
        }
        for y in [r.y, r.y + r.height / 2, r.y + r.height] {
            if rects.iter().any(|s| {
                [s.y, s.y + s.height / 2, s.y + s.height]
                    .iter()
                    .any(|v| (v - y).abs() <= grid.max(1))
            }) {
                push(&mut guides, &mut seen, GuideAxis::Horizontal, y);
            }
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

/// Equalizes gaps in spatial order, retaining the two outer anchors. The
/// result preserves input order so callers can zip it with stable node IDs.
pub fn distribute_selection(rects: &[Rect], axis: Axis) -> Vec<Rect> {
    let mut result = rects.to_vec();
    if rects.len() < 3 {
        return result;
    }
    let position = |r: &Rect| match axis {
        Axis::Horizontal => r.x,
        Axis::Vertical => r.y,
    };
    let extent = |r: &Rect| match axis {
        Axis::Horizontal => r.width,
        Axis::Vertical => r.height,
    };
    let mut order: Vec<_> = (0..rects.len()).collect();
    order.sort_by_key(|i| position(&rects[*i]));
    let first = rects[order[0]];
    let last = rects[*order.last().unwrap()];
    let total: i64 = rects.iter().map(|r| i64::from(extent(r))).sum();
    let gap = (i64::from(position(&last)) + i64::from(extent(&last))
        - i64::from(position(&first))
        - total) as f64
        / (rects.len() - 1) as f64;
    let mut cursor = f64::from(position(&first));
    for i in order {
        match axis {
            Axis::Horizontal => result[i].x = cursor.round() as i32,
            Axis::Vertical => result[i].y = cursor.round() as i32,
        }
        cursor += f64::from(extent(&rects[i])) + gap;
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
        assert_eq!(distributed[1].x, 40, "two anchors are unchanged");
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
    #[test]
    fn distribution_preserves_spatial_endpoints_and_selection_order() {
        let rects = [
            Rect {
                x: 100,
                y: 0,
                width: 30,
                height: 10,
            },
            Rect {
                x: 0,
                y: 0,
                width: 20,
                height: 10,
            },
            Rect {
                x: 40,
                y: 0,
                width: 10,
                height: 10,
            },
        ];
        let result = distribute_selection(&rects, Axis::Horizontal);
        assert_eq!((result[0].x, result[1].x, result[2].x), (100, 0, 55));
    }
    #[test]
    fn sibling_guides_keep_exact_edges_instead_of_quantizing_them() {
        let mut doc = DesignDocument::new("Guides");
        let root = doc.window_node().unwrap().id;
        let a = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Button, Some(root)));
        let b = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Button, Some(root)));
        doc.find_node_mut(a).unwrap().layout = LayoutProps::Absolute {
            x: 32,
            y: 32,
            width: 80,
            height: 24,
        };
        doc.find_node_mut(b).unwrap().layout = LayoutProps::Absolute {
            x: 35,
            y: 96,
            width: 80,
            height: 24,
        };
        let guides = snap_guides_for_selection(&doc, &[a], DEFAULT_GRID_PX);
        assert!(guides
            .iter()
            .any(|g| g.axis == GuideAxis::Vertical && g.pos == 35));
        assert!(guides
            .iter()
            .any(|g| g.axis == GuideAxis::Vertical && g.pos == 75));
    }
}

#[cfg(test)]
mod cocoa_keys {
    use super::*;
    #[test]
    fn normalizes_cocoa_and_symbolic_command_keys() {
        for (cocoa, symbolic) in [
            ("\u{f702}", "ArrowLeft"),
            ("\u{f703}", "ArrowRight"),
            ("\u{f700}", "ArrowUp"),
            ("\u{f701}", "ArrowDown"),
            ("\u{7f}", "Backspace"),
            ("\u{f728}", "Delete"),
            ("\u{1b}", "Escape"),
            ("\t", "Tab"),
            ("\u{f705}", "F2"),
        ] {
            assert_eq!(normalize_key(cocoa), normalize_key(symbolic));
        }
        assert_eq!(normalize_key("C"), "c");
    }
}
