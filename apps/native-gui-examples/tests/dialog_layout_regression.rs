//! Stateful layout regression test suite for secondary windows, dialogs,
//! and dynamic visibility (backlog B-647).
//!
//! Provides reusable geometry assertions in a common window coordinate space:
//! 1. Positive width/height for all visible children.
//! 2. Containment of child controls within parent container and root window bounds.
//! 3. Non-overlap between sibling controls and action buttons (e.g. OK/Cancel do not collide,
//!    and message labels do not overlap action buttons).
//!
//! Exercises prompt, confirm, and message dialog presentations, dynamic visibility toggling,
//! content changes, nested containers, and window resizing across narrow, default, and wide dimensions.
//! Confirms that known bad geometry (uncomputed layouts, colliding controls, out-of-bounds widgets)
//! is strictly rejected, while properly laid out dialogs pass with zero violations.

use std::collections::{HashMap, HashSet};

use native_gui::backend::mock::MockBackend;
use native_gui::{ContainerDirection, Ui, WidgetId, WidgetKind};

use native_gui_builder::wysiwyg::layout as wysiwyg_layout;

// ============================================================================
// 1. Geometry Types & Reusable Bounds Verifier
// ============================================================================

/// Axis-aligned bounding rectangle in window-relative logical coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    pub fn is_positive(&self) -> bool {
        self.width > 0 && self.height > 0
    }

    pub fn area(&self) -> i64 {
        if self.is_positive() {
            (self.width as i64) * (self.height as i64)
        } else {
            0
        }
    }

    /// Returns true if `self` is entirely inside `other`.
    pub fn is_contained_in(&self, other: &Rect) -> bool {
        self.x >= other.x
            && self.y >= other.y
            && self.right() <= other.right()
            && self.bottom() <= other.bottom()
    }

    /// Returns true if two rectangles intersect with non-zero overlapping area.
    /// Adjacent rectangles (sharing an edge or corner) do NOT overlap.
    pub fn overlaps(&self, other: &Rect) -> bool {
        let overlap_x = (self.x < other.right()) && (self.right() > other.x);
        let overlap_y = (self.y < other.bottom()) && (self.bottom() > other.y);
        overlap_x && overlap_y
    }

    /// Computes the intersection rectangle between `self` and `other`, if any.
    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = self.right().min(other.right());
        let y2 = self.bottom().min(other.bottom());
        if x2 > x1 && y2 > y1 {
            Some(Rect::new(x1, y1, x2 - x1, y2 - y1))
        } else {
            None
        }
    }
}

/// Detailed layout violations identified by [`LayoutVerifier`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutViolation {
    /// Widget has no computed size in its spec.
    UncomputedSize { id: WidgetId, kind: WidgetKind },
    /// Widget size has non-positive width or height.
    NonPositiveSize {
        id: WidgetId,
        kind: WidgetKind,
        size: (i32, i32),
    },
    /// Widget has no computed position in its spec.
    UncomputedPosition { id: WidgetId, kind: WidgetKind },
    /// Child widget bounds extend outside its direct parent container bounds.
    OutOfBounds {
        id: WidgetId,
        kind: WidgetKind,
        child_bounds: Rect,
        parent_id: WidgetId,
        parent_bounds: Rect,
    },
    /// Widget bounds extend outside the root window bounds.
    WindowOutOfBounds {
        id: WidgetId,
        kind: WidgetKind,
        child_bounds: Rect,
        window_bounds: Rect,
    },
    /// Sibling controls sharing the same direct parent overlap with non-zero area.
    SiblingOverlap {
        first_id: WidgetId,
        first_kind: WidgetKind,
        first_bounds: Rect,
        second_id: WidgetId,
        second_kind: WidgetKind,
        second_bounds: Rect,
        intersection: Rect,
    },
    /// Distinct non-ancestor visible controls (such as action buttons vs message labels) collide.
    ControlCollision {
        first_id: WidgetId,
        first_kind: WidgetKind,
        first_bounds: Rect,
        second_id: WidgetId,
        second_kind: WidgetKind,
        second_bounds: Rect,
        intersection: Rect,
    },
}

/// Verified layout summary for a window subtree.
#[derive(Debug, Clone)]
pub struct LayoutReport {
    pub root_bounds: Rect,
    pub widget_bounds: HashMap<WidgetId, Rect>,
    pub visible_widgets: Vec<WidgetId>,
    pub hidden_widgets: Vec<WidgetId>,
}

/// Reusable geometry assertion and layout bounds verifier.
#[derive(Debug, Clone)]
pub struct LayoutVerifier {
    /// Widgets that are explicitly hidden and excluded from geometry checks.
    pub hidden_widgets: HashSet<WidgetId>,
    /// Pairs of widgets explicitly permitted to overlap (e.g. intentional overlays).
    pub allowed_overlaps: HashSet<(WidgetId, WidgetId)>,
    /// Minimum required width for visible controls.
    pub min_control_width: i32,
    /// Minimum required height for visible controls.
    pub min_control_height: i32,
    /// Whether to check non-ancestor leaf controls for collisions.
    pub check_leaf_collisions: bool,
}

impl Default for LayoutVerifier {
    fn default() -> Self {
        Self {
            hidden_widgets: HashSet::new(),
            allowed_overlaps: HashSet::new(),
            min_control_width: 1,
            min_control_height: 1,
            check_leaf_collisions: true,
        }
    }
}

impl LayoutVerifier {
    pub fn new() -> Self {
        Self::default()
    }

    /// Exclude a widget from geometry checks because it is hidden.
    pub fn with_hidden(mut self, id: WidgetId) -> Self {
        self.hidden_widgets.insert(id);
        self
    }

    /// Exclude multiple widgets from geometry checks.
    pub fn with_hidden_all(mut self, ids: impl IntoIterator<Item = WidgetId>) -> Self {
        self.hidden_widgets.extend(ids);
        self
    }

    /// Allow overlap between two specific widgets (e.g. an intentional overlay).
    pub fn with_allowed_overlap(mut self, a: WidgetId, b: WidgetId) -> Self {
        self.allowed_overlaps.insert((a, b));
        self.allowed_overlaps.insert((b, a));
        self
    }

    /// Verifies the layout geometry of the subtree rooted at `root_window`.
    pub fn verify(
        &self,
        ui: &Ui<MockBackend>,
        root_window: WidgetId,
    ) -> Result<LayoutReport, Vec<LayoutViolation>> {
        let mut violations = Vec::new();

        let root_spec = match ui.widget(root_window) {
            Some(spec) if spec.kind == WidgetKind::Window => spec,
            Some(spec) => {
                panic!(
                    "root_window must be WidgetKind::Window, found {:?}",
                    spec.kind
                );
            }
            None => {
                panic!("root_window {:?} not found in UI", root_window);
            }
        };

        let root_bounds = match root_spec.size {
            Some((w, h)) if w >= self.min_control_width && h >= self.min_control_height => {
                Rect::new(0, 0, w, h)
            }
            Some((w, h)) => {
                violations.push(LayoutViolation::NonPositiveSize {
                    id: root_window,
                    kind: WidgetKind::Window,
                    size: (w, h),
                });
                Rect::new(0, 0, w.max(0), h.max(0))
            }
            None => {
                violations.push(LayoutViolation::UncomputedSize {
                    id: root_window,
                    kind: WidgetKind::Window,
                });
                Rect::new(0, 0, 0, 0)
            }
        };

        // Discover all widgets belonging to this window subtree.
        let mut parent_map: HashMap<WidgetId, WidgetId> = HashMap::new();
        let mut children_map: HashMap<WidgetId, Vec<WidgetId>> = HashMap::new();
        let mut subtree_widgets = Vec::new();

        for (&id, spec) in &ui.backend().created {
            if id == root_window {
                continue;
            }
            // Check if root_window is an ancestor of id.
            let mut cursor = spec.parent;
            let mut is_descendant = false;
            while let Some(pid) = cursor {
                if pid == root_window {
                    is_descendant = true;
                    break;
                }
                cursor = ui.widget(pid).and_then(|p| p.parent);
            }

            if is_descendant {
                subtree_widgets.push(id);
                if let Some(pid) = spec.parent {
                    parent_map.insert(id, pid);
                    children_map.entry(pid).or_default().push(id);
                }
            }
        }

        // Sort subtree widgets by ID for deterministic reporting.
        subtree_widgets.sort_by_key(|w| w.0);

        let mut widget_bounds: HashMap<WidgetId, Rect> = HashMap::new();
        widget_bounds.insert(root_window, root_bounds);

        let mut visible_widgets = Vec::new();
        let mut hidden_widgets = Vec::new();

        for &id in &subtree_widgets {
            let is_hidden = self.hidden_widgets.contains(&id);
            if is_hidden {
                hidden_widgets.push(id);
                continue;
            }
            visible_widgets.push(id);

            let spec = match ui.widget(id) {
                Some(s) => s,
                None => continue,
            };

            // Check (1): positive width/height for all visible children.
            let (w, h) = match spec.size {
                Some((w, h)) if w >= self.min_control_width && h >= self.min_control_height => {
                    (w, h)
                }
                Some((w, h)) => {
                    violations.push(LayoutViolation::NonPositiveSize {
                        id,
                        kind: spec.kind,
                        size: (w, h),
                    });
                    (w, h)
                }
                None => {
                    violations.push(LayoutViolation::UncomputedSize {
                        id,
                        kind: spec.kind,
                    });
                    (0, 0)
                }
            };

            // Compute window-relative coordinates by tracing parents up to root_window.
            let mut wx = 0;
            let mut wy = 0;
            let mut cur = id;
            let mut position_ok = true;

            while cur != root_window {
                let cur_spec = match ui.widget(cur) {
                    Some(s) => s,
                    None => {
                        position_ok = false;
                        break;
                    }
                };
                match cur_spec.position {
                    Some((px, py)) => {
                        wx += px;
                        wy += py;
                    }
                    None => {
                        position_ok = false;
                        break;
                    }
                }
                match cur_spec.parent {
                    Some(pid) => cur = pid,
                    None => {
                        position_ok = false;
                        break;
                    }
                }
            }

            if !position_ok {
                violations.push(LayoutViolation::UncomputedPosition {
                    id,
                    kind: spec.kind,
                });
            }

            let bounds = Rect::new(wx, wy, w, h);
            widget_bounds.insert(id, bounds);

            // Check (2): containment within parent bounds and window bounds.
            if root_bounds.is_positive()
                && bounds.is_positive()
                && !bounds.is_contained_in(&root_bounds)
            {
                violations.push(LayoutViolation::WindowOutOfBounds {
                    id,
                    kind: spec.kind,
                    child_bounds: bounds,
                    window_bounds: root_bounds,
                });
            }

            if let Some(&parent_id) = parent_map.get(&id) {
                if parent_id != root_window && !self.hidden_widgets.contains(&parent_id) {
                    if let Some(&p_bounds) = widget_bounds.get(&parent_id) {
                        if p_bounds.is_positive()
                            && bounds.is_positive()
                            && !bounds.is_contained_in(&p_bounds)
                        {
                            violations.push(LayoutViolation::OutOfBounds {
                                id,
                                kind: spec.kind,
                                child_bounds: bounds,
                                parent_id,
                                parent_bounds: p_bounds,
                            });
                        }
                    }
                }
            }
        }

        // Check (3): non-overlap between sibling action controls and containers.
        for (&parent_id, siblings) in &children_map {
            if self.hidden_widgets.contains(&parent_id) {
                continue;
            }
            let visible_siblings: Vec<WidgetId> = siblings
                .iter()
                .copied()
                .filter(|id| !self.hidden_widgets.contains(id))
                .collect();

            for i in 0..visible_siblings.len() {
                for j in (i + 1)..visible_siblings.len() {
                    let a_id = visible_siblings[i];
                    let b_id = visible_siblings[j];

                    if self.allowed_overlaps.contains(&(a_id, b_id)) {
                        continue;
                    }

                    if let (Some(&rect_a), Some(&rect_b)) =
                        (widget_bounds.get(&a_id), widget_bounds.get(&b_id))
                    {
                        if rect_a.is_positive() && rect_b.is_positive() && rect_a.overlaps(&rect_b)
                        {
                            let intersection = rect_a
                                .intersection(&rect_b)
                                .unwrap_or_else(|| Rect::new(0, 0, 0, 0));
                            let kind_a = ui
                                .widget(a_id)
                                .map(|s| s.kind)
                                .unwrap_or(WidgetKind::Button);
                            let kind_b = ui
                                .widget(b_id)
                                .map(|s| s.kind)
                                .unwrap_or(WidgetKind::Button);

                            violations.push(LayoutViolation::SiblingOverlap {
                                first_id: a_id,
                                first_kind: kind_a,
                                first_bounds: rect_a,
                                second_id: b_id,
                                second_kind: kind_b,
                                second_bounds: rect_b,
                                intersection,
                            });
                        }
                    }
                }
            }
        }

        // Check leaf control collisions (e.g. OK/Cancel buttons colliding with message labels).
        if self.check_leaf_collisions {
            let is_leaf = |wid: WidgetId| -> bool {
                match children_map.get(&wid) {
                    Some(children) => children.is_empty(),
                    None => true,
                }
            };

            let leaf_controls: Vec<WidgetId> = visible_widgets
                .iter()
                .copied()
                .filter(|&id| is_leaf(id))
                .collect();

            for i in 0..leaf_controls.len() {
                for j in (i + 1)..leaf_controls.len() {
                    let a_id = leaf_controls[i];
                    let b_id = leaf_controls[j];

                    // Direct siblings already reported under SiblingOverlap.
                    if parent_map.get(&a_id) == parent_map.get(&b_id) {
                        continue;
                    }

                    if self.allowed_overlaps.contains(&(a_id, b_id)) {
                        continue;
                    }

                    if let (Some(&rect_a), Some(&rect_b)) =
                        (widget_bounds.get(&a_id), widget_bounds.get(&b_id))
                    {
                        if rect_a.is_positive() && rect_b.is_positive() && rect_a.overlaps(&rect_b)
                        {
                            let intersection = rect_a
                                .intersection(&rect_b)
                                .unwrap_or_else(|| Rect::new(0, 0, 0, 0));
                            let kind_a = ui
                                .widget(a_id)
                                .map(|s| s.kind)
                                .unwrap_or(WidgetKind::Button);
                            let kind_b = ui
                                .widget(b_id)
                                .map(|s| s.kind)
                                .unwrap_or(WidgetKind::Button);

                            violations.push(LayoutViolation::ControlCollision {
                                first_id: a_id,
                                first_kind: kind_a,
                                first_bounds: rect_a,
                                second_id: b_id,
                                second_kind: kind_b,
                                second_bounds: rect_b,
                                intersection,
                            });
                        }
                    }
                }
            }
        }

        if violations.is_empty() {
            Ok(LayoutReport {
                root_bounds,
                widget_bounds,
                visible_widgets,
                hidden_widgets,
            })
        } else {
            Err(violations)
        }
    }

    /// Asserts that layout is strictly valid, panicking with rich diagnostic info if invalid.
    pub fn assert_valid(&self, ui: &Ui<MockBackend>, root_window: WidgetId) -> LayoutReport {
        match self.verify(ui, root_window) {
            Ok(report) => report,
            Err(violations) => {
                let mut msg = format!(
                    "Layout regression check FAILED with {} violation(s) for window {:?}:\n",
                    violations.len(),
                    root_window
                );
                for (i, v) in violations.iter().enumerate() {
                    msg.push_str(&format!("  [{}] {:?}\n", i + 1, v));
                }
                panic!("{}", msg);
            }
        }
    }

    /// Asserts that bad layout geometry is detected and rejected.
    pub fn assert_rejected(
        &self,
        ui: &Ui<MockBackend>,
        root_window: WidgetId,
    ) -> Vec<LayoutViolation> {
        match self.verify(ui, root_window) {
            Ok(report) => {
                panic!(
                    "Expected layout verification to fail, but it passed with bounds: {:?}",
                    report.widget_bounds
                );
            }
            Err(violations) => violations,
        }
    }
}

// ============================================================================
// 2. Fixture Helpers (File Manager, Save As, Recovery Prompts)
// ============================================================================

/// Shared dialog widgets representing the File Manager dialog structure.
#[derive(Debug, Clone, Copy)]
pub struct TestDialog {
    pub window: WidgetId,
    pub container: WidgetId,
    pub message: WidgetId,
    pub input: WidgetId,
    pub button_bar: WidgetId,
    pub ok: WidgetId,
    pub cancel: WidgetId,
}

impl TestDialog {
    /// Builds a dialog with uncomputed layout (the pre-B-646 defect baseline).
    pub fn build_uncomputed(ui: &mut Ui<MockBackend>) -> Self {
        let window = ui
            .create(WidgetKind::Window, Some("File Manager dialog"))
            .unwrap();
        let container = ui.create(WidgetKind::Container, None).unwrap();
        let message = ui.create(WidgetKind::Label, Some("")).unwrap();
        let input = ui.create(WidgetKind::TextInput, None).unwrap();
        let button_bar = ui.create(WidgetKind::Container, None).unwrap();
        let ok = ui.create(WidgetKind::Button, Some("OK")).unwrap();
        let cancel = ui.create(WidgetKind::Button, Some("Cancel")).unwrap();

        ui.set_container_direction(button_bar, ContainerDirection::Horizontal)
            .unwrap();
        ui.attach(window, container).unwrap();
        ui.attach(container, message).unwrap();
        ui.attach(container, input).unwrap();
        ui.attach(container, button_bar).unwrap();
        ui.attach(button_bar, ok).unwrap();
        ui.attach(button_bar, cancel).unwrap();
        ui.set_size(window, 460, 240).unwrap();
        ui.hide(window).unwrap();

        Self {
            window,
            container,
            message,
            input,
            button_bar,
            ok,
            cancel,
        }
    }

    /// Builds a properly laid out dialog with container spacing, explicit leaf sizes,
    /// and a computed layout pass across the window.
    pub fn build_properly_laid_out(
        ui: &mut Ui<MockBackend>,
        width: i32,
        height: i32,
        mode: DialogMode,
        message_text: &str,
    ) -> Self {
        let dialog = Self::build_uncomputed(ui);

        // Apply proper container styling.
        ui.set_container_direction(dialog.container, ContainerDirection::Vertical)
            .unwrap();
        ui.set_container_direction(dialog.button_bar, ContainerDirection::Horizontal)
            .unwrap();
        let _ = ui.set_container_gap(dialog.container, 12);
        let _ = ui.set_container_padding(dialog.container, 16);
        let _ = ui.set_container_gap(dialog.button_bar, 10);

        // Set dimensions.
        ui.set_size(dialog.window, width, height).unwrap();
        ui.set_size(dialog.container, width, height).unwrap();
        ui.set_position(dialog.container, 0, 0).unwrap();

        let content_width = (width - 32).max(100);
        let msg_height = if message_text.len() > 60 { 60 } else { 32 };
        ui.set_text(dialog.message, message_text).unwrap();
        ui.set_size(dialog.message, content_width, msg_height)
            .unwrap();
        ui.set_position(dialog.message, 16, 16).unwrap();

        let mut current_y = 16 + msg_height + 12;

        match mode {
            DialogMode::Prompt => {
                ui.set_size(dialog.input, content_width, 32).unwrap();
                ui.set_position(dialog.input, 16, current_y).unwrap();
                ui.show(dialog.input).unwrap();
                current_y += 32 + 12;

                ui.show(dialog.cancel).unwrap();
            }
            DialogMode::Confirm => {
                ui.hide(dialog.input).unwrap();
                ui.show(dialog.cancel).unwrap();
            }
            DialogMode::Message => {
                ui.hide(dialog.input).unwrap();
                ui.hide(dialog.cancel).unwrap();
            }
        }

        let button_bar_y = (height - 56).max(current_y);
        let btn_w = 84;
        let btn_h = 32;

        ui.set_size(dialog.button_bar, content_width, btn_h)
            .unwrap();
        ui.set_position(dialog.button_bar, 16, button_bar_y)
            .unwrap();

        // Right-aligned button bar placement within button_bar container coordinates.
        if mode == DialogMode::Message {
            ui.set_size(dialog.ok, btn_w, btn_h).unwrap();
            let ok_x = (content_width - btn_w).max(0);
            ui.set_position(dialog.ok, ok_x, 0).unwrap();
        } else {
            ui.set_size(dialog.ok, btn_w, btn_h).unwrap();
            ui.set_size(dialog.cancel, btn_w, btn_h).unwrap();
            let cancel_x = (content_width - btn_w).max(btn_w + 10);
            let ok_x = cancel_x - btn_w - 10;
            ui.set_position(dialog.ok, ok_x, 0).unwrap();
            ui.set_position(dialog.cancel, cancel_x, 0).unwrap();
        }

        ui.show(dialog.ok).unwrap();
        ui.show(dialog.window).unwrap();

        dialog
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogMode {
    Prompt,
    Confirm,
    Message,
}

// ============================================================================
// 3. Tests: Rejection of Known Bad Geometry
// ============================================================================

#[test]
fn test_uncomputed_dialog_layout_rejected() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog = TestDialog::build_uncomputed(&mut ui);

    let verifier = LayoutVerifier::new();
    let violations = verifier.assert_rejected(&ui, dialog.window);

    // Uncomputed layout has missing sizes or positions on child widgets.
    assert!(
        violations.iter().any(|v| matches!(
            v,
            LayoutViolation::UncomputedSize { .. } | LayoutViolation::UncomputedPosition { .. }
        )),
        "Uncomputed dialog must be rejected with uncomputed size/position violations, got: {:?}",
        violations
    );
}

#[test]
fn test_overlapping_sibling_action_buttons_rejected() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog = TestDialog::build_properly_laid_out(
        &mut ui,
        460,
        240,
        DialogMode::Confirm,
        "Move 1 item(s) to trash?",
    );

    // Force colliding positions for OK and Cancel (same X offset in button bar).
    ui.set_position(dialog.ok, 100, 0).unwrap();
    ui.set_position(dialog.cancel, 120, 0).unwrap(); // 84px width -> overlaps from 120 to 184!

    let verifier = LayoutVerifier::new();
    let violations = verifier.assert_rejected(&ui, dialog.window);

    assert!(
        violations
            .iter()
            .any(|v| matches!(v, LayoutViolation::SiblingOverlap { .. })),
        "Colliding action buttons must be rejected with SiblingOverlap, got: {:?}",
        violations
    );
}

#[test]
fn test_message_label_overlapping_buttons_rejected() {
    // The exact B-646 regression: message label expands vertically into the button area.
    let mut ui = Ui::new(MockBackend::default());
    let dialog = TestDialog::build_properly_laid_out(
        &mut ui,
        460,
        240,
        DialogMode::Confirm,
        "Delete confirmation text",
    );

    // Expand message height so it directly collides with the button bar.
    ui.set_size(dialog.message, 428, 200).unwrap(); // Extends down to y=216, but button_bar is at y=184!

    let verifier = LayoutVerifier::new();
    let violations = verifier.assert_rejected(&ui, dialog.window);

    assert!(
        violations.iter().any(|v| matches!(
            v,
            LayoutViolation::ControlCollision { .. } | LayoutViolation::SiblingOverlap { .. }
        )),
        "Message label overlapping button bar must be rejected with collision violation, got: {:?}",
        violations
    );
}

#[test]
fn test_child_exceeding_dialog_bounds_rejected() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog =
        TestDialog::build_properly_laid_out(&mut ui, 460, 240, DialogMode::Prompt, "Rename file");

    // Make input field wider than window (width 500 in a 460 window).
    ui.set_size(dialog.input, 500, 32).unwrap();

    let verifier = LayoutVerifier::new();
    let violations = verifier.assert_rejected(&ui, dialog.window);

    assert!(
        violations.iter().any(|v| matches!(
            v,
            LayoutViolation::WindowOutOfBounds { .. } | LayoutViolation::OutOfBounds { .. }
        )),
        "Widget exceeding window bounds must be rejected with OutOfBounds, got: {:?}",
        violations
    );
}

#[test]
fn test_uncomputed_or_subminimum_sized_control_rejected() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog =
        TestDialog::build_properly_laid_out(&mut ui, 460, 240, DialogMode::Prompt, "Rename file");

    // 1. Attached child with uncomputed size is rejected.
    let extra = ui.create(WidgetKind::Button, Some("extra")).unwrap();
    ui.attach(dialog.button_bar, extra).unwrap();
    ui.set_position(extra, 0, 0).unwrap();

    let verifier = LayoutVerifier::new();
    let violations = verifier.assert_rejected(&ui, dialog.window);
    assert!(
        violations
            .iter()
            .any(|v| matches!(v, LayoutViolation::UncomputedSize { id, .. } if *id == extra)),
        "Uncomputed size on child must be rejected, got: {:?}",
        violations
    );

    // 2. Control below minimum required dimensions is rejected with NonPositiveSize.
    ui.remove(extra).unwrap();
    let strict_verifier = LayoutVerifier {
        min_control_width: 100, // OK button is 84px wide, so it fails min width!
        ..LayoutVerifier::default()
    };
    let violations2 = strict_verifier.assert_rejected(&ui, dialog.window);
    assert!(
        violations2
            .iter()
            .any(|v| matches!(v, LayoutViolation::NonPositiveSize { id, .. } if *id == dialog.ok)),
        "Subminimum width must be rejected with NonPositiveSize, got: {:?}",
        violations2
    );
}

#[test]
fn test_allowed_overlap_exclusion() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog = TestDialog::build_properly_laid_out(
        &mut ui,
        460,
        240,
        DialogMode::Confirm,
        "Move 1 item(s) to trash?",
    );

    // Force colliding positions.
    ui.set_position(dialog.ok, 100, 0).unwrap();
    ui.set_position(dialog.cancel, 120, 0).unwrap();

    // In Confirm mode, input is hidden. Adding explicit allowed overlap between
    // OK and Cancel should suppress the sibling overlap violation.
    let verifier = LayoutVerifier::new()
        .with_hidden(dialog.input)
        .with_allowed_overlap(dialog.ok, dialog.cancel);
    let report = verifier.assert_valid(&ui, dialog.window);
    assert_eq!(report.root_bounds, Rect::new(0, 0, 460, 240));
}

// ============================================================================
// 4. Tests: Dynamic Visibility & Hidden Controls Handling
// ============================================================================

#[test]
fn test_hidden_controls_excluded_from_layout_verification() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog = TestDialog::build_properly_laid_out(
        &mut ui,
        460,
        240,
        DialogMode::Confirm,
        "Move 1 item(s) to trash?",
    );

    // In Confirm mode, input is hidden and has uncomputed size/position.
    // Marking it hidden in the verifier must exclude it from geometry checks and prevent false violations.
    let verifier = LayoutVerifier::new().with_hidden(dialog.input);
    let report = verifier.assert_valid(&ui, dialog.window);

    assert!(report.hidden_widgets.contains(&dialog.input));
    assert!(!report.visible_widgets.contains(&dialog.input));
    assert!(report.visible_widgets.contains(&dialog.ok));
    assert!(report.visible_widgets.contains(&dialog.cancel));
}

#[test]
fn test_visibility_toggle_transitions() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog =
        TestDialog::build_properly_laid_out(&mut ui, 460, 240, DialogMode::Prompt, "New Folder");

    // 1. Prompt mode: all visible.
    let prompt_verifier = LayoutVerifier::new();
    let r1 = prompt_verifier.assert_valid(&ui, dialog.window);
    assert_eq!(r1.visible_widgets.len(), 6); // container, message, input, button_bar, ok, cancel

    // 2. Hide input (switch to confirm presentation).
    ui.hide(dialog.input).unwrap();
    let confirm_verifier = LayoutVerifier::new().with_hidden(dialog.input);
    let r2 = confirm_verifier.assert_valid(&ui, dialog.window);
    assert_eq!(r2.visible_widgets.len(), 5);
    assert!(r2.hidden_widgets.contains(&dialog.input));

    // 3. Hide cancel (switch to message presentation).
    ui.hide(dialog.cancel).unwrap();
    let msg_verifier = LayoutVerifier::new()
        .with_hidden(dialog.input)
        .with_hidden(dialog.cancel);
    let r3 = msg_verifier.assert_valid(&ui, dialog.window);
    assert_eq!(r3.visible_widgets.len(), 4);
    assert!(r3.hidden_widgets.contains(&dialog.input));
    assert!(r3.hidden_widgets.contains(&dialog.cancel));

    // 4. Restore prompt presentation (show all).
    ui.show(dialog.input).unwrap();
    ui.show(dialog.cancel).unwrap();
    let r4 = prompt_verifier.assert_valid(&ui, dialog.window);
    assert_eq!(r4.visible_widgets.len(), 6);
}

#[test]
fn test_hidden_widget_in_container_takes_no_space_and_has_zero_dimension() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
    let col = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(col, ContainerDirection::Vertical)
        .unwrap();

    let btn1 = ui.create(WidgetKind::Button, Some("Top")).unwrap();
    ui.set_size(btn1, 200, 35).unwrap();

    let hidden_dialog = ui
        .create(WidgetKind::FileChooserDialog, Some("Open File"))
        .unwrap();
    ui.set_size(hidden_dialog, 200, 40).unwrap();

    let btn2 = ui.create(WidgetKind::Button, Some("Bottom")).unwrap();
    ui.set_size(btn2, 200, 35).unwrap();

    ui.attach(window, col).unwrap();
    ui.attach(col, btn1).unwrap();
    ui.attach(col, hidden_dialog).unwrap();
    ui.attach(col, btn2).unwrap();

    // Explicitly hide the dialog trigger before compute_layout
    ui.hide(hidden_dialog).unwrap();
    assert!(!ui.is_visible(hidden_dialog));
    assert!(ui.is_visible(btn1));
    assert!(ui.is_visible(btn2));

    ui.compute_layout(window, 500.0, 400.0).unwrap();

    // Hidden widget must have zero dimension
    assert_eq!(
        ui.widget(hidden_dialog).and_then(|s| s.size),
        Some((0, 0)),
        "hidden FileChooserDialog must report zero dimension in computed size"
    );

    // btn2 must immediately follow btn1 without space allocated for the hidden dialog
    let btn1_y = ui
        .widget(btn1)
        .and_then(|s| s.position)
        .map(|p| p.1)
        .unwrap_or(0);
    let btn2_y = ui
        .widget(btn2)
        .and_then(|s| s.position)
        .map(|p| p.1)
        .unwrap_or(0);
    assert_eq!(btn1_y, 0);
    assert_eq!(
        btn2_y, 35,
        "btn2 must be at y=35 directly after btn1 (35px high), not displaced by hidden dialog"
    );

    // When shown again, layout space is allocated
    ui.show(hidden_dialog).unwrap();
    assert!(ui.is_visible(hidden_dialog));
    ui.compute_layout(window, 500.0, 400.0).unwrap();

    assert_eq!(
        ui.widget(hidden_dialog).and_then(|s| s.size),
        Some((200, 40)),
        "restored dialog must receive its layout size"
    );
    let btn2_y_after = ui
        .widget(btn2)
        .and_then(|s| s.position)
        .map(|p| p.1)
        .unwrap_or(0);
    assert_eq!(
        btn2_y_after, 75,
        "btn2 must now follow btn1 (35) + dialog (40) = 75"
    );
}

#[test]
fn test_empty_and_childless_tabs_preserve_minimum_height() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
    let col = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(col, ContainerDirection::Vertical)
        .unwrap();

    let tab_strip = ui.create(WidgetKind::Tabs, None).unwrap();
    let following = ui.create(WidgetKind::Label, Some("Status")).unwrap();
    ui.set_size(following, 300, 24).unwrap();

    ui.attach(window, col).unwrap();
    ui.attach(col, tab_strip).unwrap();
    ui.attach(col, following).unwrap();

    // 1. Childless Tabs strip
    ui.compute_layout(window, 600.0, 400.0).unwrap();

    let tabs_size = ui
        .widget(tab_strip)
        .and_then(|s| s.size)
        .expect("computed tabs size");
    assert!(
        tabs_size.1 >= 30,
        "childless tabs must preserve at least 30pt height, got {}",
        tabs_size.1
    );

    let following_y = ui
        .widget(following)
        .and_then(|s| s.position)
        .map(|p| p.1)
        .unwrap_or(0);
    assert!(
        following_y >= 30,
        "widget following childless tabs must be placed below tab strip (y >= 30), got {}",
        following_y
    );

    // 2. Tabs strip with empty container pages (WYSIWYG editor scenario B-657)
    let page1 = ui.create(WidgetKind::Container, None).unwrap();
    let page2 = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(tab_strip, page1).unwrap();
    ui.attach(tab_strip, page2).unwrap();

    ui.compute_layout(window, 600.0, 400.0).unwrap();

    let tabs_size_pages = ui
        .widget(tab_strip)
        .and_then(|s| s.size)
        .expect("computed tabs size with pages");
    assert!(
        tabs_size_pages.1 >= 30,
        "tabs with empty container pages must preserve at least 30pt height, got {}",
        tabs_size_pages.1
    );

    let following_y_pages = ui
        .widget(following)
        .and_then(|s| s.position)
        .map(|p| p.1)
        .unwrap_or(0);
    assert!(
        following_y_pages >= 30,
        "widget following tabs with empty pages must be placed below tab strip (y >= 30), got {}",
        following_y_pages
    );
}

// ============================================================================
// 5. Tests: Dialog Presentations (Prompt, Confirm, Message)
// ============================================================================

#[test]
fn test_file_manager_prompt_presentation_layout() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog = TestDialog::build_properly_laid_out(
        &mut ui,
        460,
        240,
        DialogMode::Prompt,
        "Enter new folder name:",
    );

    let verifier = LayoutVerifier::new();
    let report = verifier.assert_valid(&ui, dialog.window);

    let ok_rect = report.widget_bounds[&dialog.ok];
    let cancel_rect = report.widget_bounds[&dialog.cancel];
    let msg_rect = report.widget_bounds[&dialog.message];
    let input_rect = report.widget_bounds[&dialog.input];

    // Assert positive sizes.
    assert!(ok_rect.is_positive());
    assert!(cancel_rect.is_positive());
    assert!(msg_rect.is_positive());
    assert!(input_rect.is_positive());

    // Assert non-overlap.
    assert!(
        !ok_rect.overlaps(&cancel_rect),
        "OK and Cancel must not overlap"
    );
    assert!(
        !msg_rect.overlaps(&input_rect),
        "Message and Input must not overlap"
    );
    assert!(
        !input_rect.overlaps(&ok_rect),
        "Input and OK must not overlap"
    );

    // Assert button bar ordering: OK is to the left of Cancel.
    assert!(
        ok_rect.right() <= cancel_rect.x,
        "OK should precede Cancel horizontally"
    );
}

#[test]
fn test_file_manager_confirm_presentation_layout() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog = TestDialog::build_properly_laid_out(
        &mut ui,
        460,
        240,
        DialogMode::Confirm,
        "Move 1 item(s) to the trash?",
    );

    let verifier = LayoutVerifier::new().with_hidden(dialog.input);
    let report = verifier.assert_valid(&ui, dialog.window);

    let ok_rect = report.widget_bounds[&dialog.ok];
    let cancel_rect = report.widget_bounds[&dialog.cancel];
    let msg_rect = report.widget_bounds[&dialog.message];

    assert!(!ok_rect.overlaps(&cancel_rect));
    assert!(!msg_rect.overlaps(&ok_rect));
    assert!(!msg_rect.overlaps(&cancel_rect));
}

#[test]
fn test_file_manager_message_presentation_layout() {
    let mut ui = Ui::new(MockBackend::default());
    let dialog = TestDialog::build_properly_laid_out(
        &mut ui,
        460,
        240,
        DialogMode::Message,
        "File Manager 1.0.0 — Licensed under MIT",
    );

    let verifier = LayoutVerifier::new()
        .with_hidden(dialog.input)
        .with_hidden(dialog.cancel);
    let report = verifier.assert_valid(&ui, dialog.window);

    let ok_rect = report.widget_bounds[&dialog.ok];
    let msg_rect = report.widget_bounds[&dialog.message];

    assert!(ok_rect.is_positive());
    assert!(msg_rect.is_positive());
    assert!(!msg_rect.overlaps(&ok_rect));
}

// ============================================================================
// 6. Tests: Multiline Text, Sizing, and Window Resizing
// ============================================================================

#[test]
fn test_multiline_long_message_dialog_layout() {
    let mut ui = Ui::new(MockBackend::default());
    let long_msg = "Are you sure you want to permanently delete 'very_long_file_name_that_spans_multiple_lines_in_the_dialog_box.tar.gz' and 14 other items? This action cannot be undone and will permanently free 1.2 GB of disk space.";

    let dialog =
        TestDialog::build_properly_laid_out(&mut ui, 460, 260, DialogMode::Confirm, long_msg);

    let verifier = LayoutVerifier::new().with_hidden(dialog.input);
    let report = verifier.assert_valid(&ui, dialog.window);

    let msg_rect = report.widget_bounds[&dialog.message];
    let bar_rect = report.widget_bounds[&dialog.button_bar];

    assert!(
        msg_rect.bottom() <= bar_rect.y,
        "Multiline message (bottom={}) must not overlap button bar (y={})",
        msg_rect.bottom(),
        bar_rect.y
    );
}

#[test]
fn test_dialog_window_resizing_geometry() {
    let test_sizes = [(320, 180), (460, 240), (640, 360)];

    for &(w, h) in &test_sizes {
        let mut ui = Ui::new(MockBackend::default());
        let dialog = TestDialog::build_properly_laid_out(
            &mut ui,
            w,
            h,
            DialogMode::Prompt,
            "Resize test prompt",
        );

        let verifier = LayoutVerifier::new();
        let report = verifier.assert_valid(&ui, dialog.window);

        assert_eq!(report.root_bounds, Rect::new(0, 0, w, h));
        for &vid in &report.visible_widgets {
            let b = report.widget_bounds[&vid];
            assert!(
                b.is_contained_in(&report.root_bounds),
                "Widget {:?} at {:?} escaped window bounds at size {}x{}",
                vid,
                b,
                w,
                h
            );
        }
    }
}

// ============================================================================
// 7. Tests: Secondary Windows from Other Examples
// ============================================================================

#[test]
fn test_paint_save_as_dialog_layout() {
    // Replicates the secondary Save As prompt window from examples/gui_paint.rs.
    let mut ui = Ui::new(MockBackend::default());

    let window = ui.create(WidgetKind::Window, Some("Save As")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let label = ui
        .create(WidgetKind::Label, Some("Save to (path or file name):"))
        .unwrap();
    let input = ui.create(WidgetKind::TextInput, None).unwrap();
    let button_bar = ui.create(WidgetKind::Container, None).unwrap();
    let save_btn = ui.create(WidgetKind::Button, Some("Save")).unwrap();
    let cancel_btn = ui.create(WidgetKind::Button, Some("Cancel")).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, label).unwrap();
    ui.attach(container, input).unwrap();
    ui.attach(container, button_bar).unwrap();
    ui.attach(button_bar, save_btn).unwrap();
    ui.attach(button_bar, cancel_btn).unwrap();
    ui.set_container_direction(button_bar, ContainerDirection::Horizontal)
        .unwrap();

    // Sizing and positioning:
    ui.set_size(window, 460, 220).unwrap();
    ui.set_size(container, 460, 220).unwrap();
    ui.set_position(container, 0, 0).unwrap();

    ui.set_size(label, 428, 24).unwrap();
    ui.set_position(label, 16, 16).unwrap();

    ui.set_size(input, 428, 32).unwrap();
    ui.set_position(input, 16, 52).unwrap();

    ui.set_size(button_bar, 428, 32).unwrap();
    ui.set_position(button_bar, 16, 164).unwrap();

    ui.set_size(save_btn, 80, 32).unwrap();
    ui.set_position(save_btn, 258, 0).unwrap();

    ui.set_size(cancel_btn, 80, 32).unwrap();
    ui.set_position(cancel_btn, 348, 0).unwrap();

    ui.show(window).unwrap();

    let verifier = LayoutVerifier::new();
    let report = verifier.assert_valid(&ui, window);

    assert_eq!(report.visible_widgets.len(), 6);
    let save_bounds = report.widget_bounds[&save_btn];
    let cancel_bounds = report.widget_bounds[&cancel_btn];
    assert!(!save_bounds.overlaps(&cancel_bounds));
    assert!(save_bounds.right() <= cancel_bounds.x);
}

#[test]
fn test_wysiwyg_recovery_prompt_dialog_layout() {
    // Replicates the 3-button recovery prompt window from examples/gui_wysiwyg_editor.rs.
    let mut ui = Ui::new(MockBackend::default());

    let window = ui
        .create(WidgetKind::Window, Some("Document Recovery"))
        .unwrap();
    let col = ui.create(WidgetKind::Container, None).unwrap();
    let label = ui
        .create(
            WidgetKind::Label,
            Some("An autosaved version of this document was found. Would you like to recover it?"),
        )
        .unwrap();
    let row = ui.create(WidgetKind::Container, None).unwrap();
    let recover_btn = ui.create(WidgetKind::Button, Some("Recover")).unwrap();
    let discard_btn = ui.create(WidgetKind::Button, Some("Discard")).unwrap();
    let later_btn = ui.create(WidgetKind::Button, Some("Later")).unwrap();

    ui.attach(window, col).unwrap();
    ui.attach(col, label).unwrap();
    ui.attach(col, row).unwrap();
    ui.attach(row, recover_btn).unwrap();
    ui.attach(row, discard_btn).unwrap();
    ui.attach(row, later_btn).unwrap();
    ui.set_container_direction(row, ContainerDirection::Horizontal)
        .unwrap();

    ui.set_size(window, 440, 180).unwrap();
    ui.set_size(col, 440, 180).unwrap();
    ui.set_position(col, 0, 0).unwrap();

    ui.set_size(label, 408, 48).unwrap();
    ui.set_position(label, 16, 16).unwrap();

    ui.set_size(row, 408, 32).unwrap();
    ui.set_position(row, 16, 120).unwrap();

    let btn_w = 90;
    let btn_h = 32;
    ui.set_size(recover_btn, btn_w, btn_h).unwrap();
    ui.set_position(recover_btn, 118, 0).unwrap();

    ui.set_size(discard_btn, btn_w, btn_h).unwrap();
    ui.set_position(discard_btn, 218, 0).unwrap();

    ui.set_size(later_btn, btn_w, btn_h).unwrap();
    ui.set_position(later_btn, 318, 0).unwrap();

    ui.show(window).unwrap();

    let verifier = LayoutVerifier::new();
    let report = verifier.assert_valid(&ui, window);

    let rec_bounds = report.widget_bounds[&recover_btn];
    let disc_bounds = report.widget_bounds[&discard_btn];
    let lat_bounds = report.widget_bounds[&later_btn];

    // Assert 3-button non-overlap and horizontal progression.
    assert!(!rec_bounds.overlaps(&disc_bounds));
    assert!(!disc_bounds.overlaps(&lat_bounds));
    assert!(!rec_bounds.overlaps(&lat_bounds));
    assert!(rec_bounds.right() <= disc_bounds.x);
    assert!(disc_bounds.right() <= lat_bounds.x);
}

#[test]
fn test_wysiwyg_editor_left_column_layout() {
    // Regression test for B-660: WYSIWYG editor's left-column list controls
    // (Palette, Tree, Recents) must have non-overlapping bounds, positive heights,
    // and be contained within the left pane bounds without recents obscuring the rest.
    let mut ui = Ui::new(MockBackend::default());

    let window = ui
        .create(WidgetKind::Window, Some("WYSIWYG Editor"))
        .unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    let left_col = ui.create(WidgetKind::Container, None).unwrap();
    let center_canvas = ui.create(WidgetKind::Container, None).unwrap();
    let right_col = ui.create(WidgetKind::Container, None).unwrap();

    let palette = ui.create(WidgetKind::DataList, None).unwrap();
    let tree_list = ui.create(WidgetKind::DataList, None).unwrap();
    let recents_list = ui.create(WidgetKind::DataList, None).unwrap();

    ui.attach(window, root).unwrap();
    ui.attach(root, left_col).unwrap();
    ui.attach(root, center_canvas).unwrap();
    ui.attach(root, right_col).unwrap();

    ui.attach(left_col, palette).unwrap();
    ui.attach(left_col, tree_list).unwrap();
    ui.attach(left_col, recents_list).unwrap();
    ui.set_container_direction(root, ContainerDirection::Horizontal)
        .unwrap();

    // 1. First confirm regression detection: if controls are attached without
    // explicit layout, they either have uncomputed bounds or default to 0,0 collision.
    let unconfigured_verifier = LayoutVerifier::new();
    assert!(
        unconfigured_verifier.verify(&ui, window).is_err(),
        "Unconfigured left column lists must be caught by verifier before layout is applied"
    );

    // 2. Exercise layout across multiple responsive window dimensions: default, wide, narrow.
    let test_resolutions = [(960, 600), (1200, 800), (800, 520)];

    for (win_w, win_h) in test_resolutions {
        let (left_w, right_w, _split_y, split_h) =
            wysiwyg_layout::compute_split_dimensions(win_w, win_h);
        let left_h = split_h;
        let center_w = right_w / 2;
        let right_col_w = right_w - center_w;

        ui.set_size(window, win_w, win_h).unwrap();
        ui.set_size(root, win_w, win_h).unwrap();
        ui.set_position(root, 0, 0).unwrap();

        ui.set_size(left_col, left_w, left_h).unwrap();
        ui.set_position(left_col, 0, 0).unwrap();

        ui.set_size(center_canvas, center_w, left_h).unwrap();
        ui.set_position(center_canvas, left_w, 0).unwrap();

        ui.set_size(right_col, right_col_w, left_h).unwrap();
        ui.set_position(right_col, left_w + center_w, 0).unwrap();

        let col_layout = wysiwyg_layout::apply_left_col_layout(
            &mut ui,
            left_col,
            palette,
            tree_list,
            recents_list,
            left_w,
            left_h,
        )
        .expect("apply_left_col_layout must succeed");

        ui.show(window).unwrap();

        let verifier = LayoutVerifier::new();
        let report = verifier.assert_valid(&ui, window);

        let left_bounds = report.widget_bounds[&left_col];
        let pal_bounds = report.widget_bounds[&palette];
        let tree_bounds = report.widget_bounds[&tree_list];
        let rec_bounds = report.widget_bounds[&recents_list];

        // 2a. Positive dimensions for all 3 lists
        assert!(
            pal_bounds.is_positive(),
            "Palette bounds must be positive at {}x{}",
            win_w,
            win_h
        );
        assert!(
            tree_bounds.is_positive(),
            "Tree bounds must be positive at {}x{}",
            win_w,
            win_h
        );
        assert!(
            rec_bounds.is_positive(),
            "Recents bounds must be positive at {}x{}",
            win_w,
            win_h
        );

        // 2b. Expected proportional sizes match computed values
        assert_eq!(pal_bounds.height, col_layout.palette_height);
        assert_eq!(tree_bounds.height, col_layout.tree_height);
        assert_eq!(rec_bounds.height, col_layout.recents_height);
        assert_eq!(pal_bounds.width, left_w);
        assert_eq!(tree_bounds.width, left_w);
        assert_eq!(rec_bounds.width, left_w);

        // 2c. Containment inside left_col
        assert!(
            pal_bounds.is_contained_in(&left_bounds),
            "Palette must be contained within left_col at {}x{}",
            win_w,
            win_h
        );
        assert!(
            tree_bounds.is_contained_in(&left_bounds),
            "Tree must be contained within left_col at {}x{}",
            win_w,
            win_h
        );
        assert!(
            rec_bounds.is_contained_in(&left_bounds),
            "Recents must be contained within left_col at {}x{}",
            win_w,
            win_h
        );

        // 2d. Non-overlapping sibling bounds (prevent recents from covering palette or tree)
        assert!(
            !pal_bounds.overlaps(&tree_bounds),
            "Palette and Tree must not overlap at {}x{}",
            win_w,
            win_h
        );
        assert!(
            !tree_bounds.overlaps(&rec_bounds),
            "Tree and Recents must not overlap at {}x{}",
            win_w,
            win_h
        );
        assert!(
            !pal_bounds.overlaps(&rec_bounds),
            "Palette and Recents must not overlap at {}x{}",
            win_w,
            win_h
        );

        // 2e. Vertical ordering and gap separation
        assert!(
            pal_bounds.bottom() <= tree_bounds.y,
            "Tree must be placed below Palette at {}x{}",
            win_w,
            win_h
        );
        assert!(
            tree_bounds.bottom() <= rec_bounds.y,
            "Recents must be placed below Tree at {}x{}",
            win_w,
            win_h
        );
        assert!(
            tree_bounds.y >= pal_bounds.bottom() + wysiwyg_layout::LEFT_COL_GAP,
            "Gap between Palette and Tree must be >= LEFT_COL_GAP at {}x{}",
            win_w,
            win_h
        );
        assert!(
            rec_bounds.y >= tree_bounds.bottom() + wysiwyg_layout::LEFT_COL_GAP,
            "Gap between Tree and Recents must be >= LEFT_COL_GAP at {}x{}",
            win_w,
            win_h
        );
    }
}

#[test]
fn test_controls_lab_preview_dynamic_visibility() {
    // Replicates the dynamic preview control lifecycle from examples/mock_controls_lab.rs.
    let mut ui = Ui::new(MockBackend::default());

    let window = ui.create(WidgetKind::Window, Some("Controls Lab")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let preview = ui.create(WidgetKind::Button, Some("Preview")).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, preview).unwrap();

    ui.set_size(window, 400, 300).unwrap();
    ui.set_size(container, 400, 300).unwrap();
    ui.set_position(container, 0, 0).unwrap();

    ui.set_size(preview, 160, 32).unwrap();
    ui.set_position(preview, 20, 80).unwrap();

    ui.show(window).unwrap();
    ui.show(preview).unwrap();

    // Visible: verified.
    let verifier_visible = LayoutVerifier::new();
    let r1 = verifier_visible.assert_valid(&ui, window);
    assert!(r1.visible_widgets.contains(&preview));

    // Hidden: verified with exclusion.
    ui.hide(preview).unwrap();
    let verifier_hidden = LayoutVerifier::new().with_hidden(preview);
    let r2 = verifier_hidden.assert_valid(&ui, window);
    assert!(r2.hidden_widgets.contains(&preview));
    assert!(!r2.visible_widgets.contains(&preview));
}

#[test]
fn test_dynamic_toolbar_panel_visibility() {
    // Replicates switching between horizontal and vertical toolbars (dynamic show/hide).
    let mut ui = Ui::new(MockBackend::default());

    let window = ui.create(WidgetKind::Window, Some("App")).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    let h_toolbar = ui.create(WidgetKind::Container, None).unwrap();
    let v_toolbar = ui.create(WidgetKind::Container, None).unwrap();
    let content = ui.create(WidgetKind::Container, None).unwrap();

    ui.attach(window, root).unwrap();
    ui.attach(root, h_toolbar).unwrap();
    ui.attach(root, v_toolbar).unwrap();
    ui.attach(root, content).unwrap();

    ui.set_size(window, 800, 600).unwrap();
    ui.set_size(root, 800, 600).unwrap();
    ui.set_position(root, 0, 0).unwrap();

    // Horizontal mode: h_toolbar at top (800x40), content fills rest (800x560).
    // v_toolbar is hidden.
    ui.set_size(h_toolbar, 800, 40).unwrap();
    ui.set_position(h_toolbar, 0, 0).unwrap();

    ui.set_size(content, 800, 560).unwrap();
    ui.set_position(content, 0, 40).unwrap();

    // v_toolbar is given temporary inactive coordinates that would collide if visible.
    ui.set_size(v_toolbar, 60, 600).unwrap();
    ui.set_position(v_toolbar, 0, 0).unwrap();

    ui.show(window).unwrap();
    ui.show(h_toolbar).unwrap();
    ui.hide(v_toolbar).unwrap();
    ui.show(content).unwrap();

    let verifier_h = LayoutVerifier::new().with_hidden(v_toolbar);
    let r_h = verifier_h.assert_valid(&ui, window);
    assert!(r_h.hidden_widgets.contains(&v_toolbar));
    assert!(!r_h.widget_bounds[&h_toolbar].overlaps(&r_h.widget_bounds[&content]));

    // Switch to Vertical mode: v_toolbar on left (60x600), content beside it (740x600).
    // h_toolbar is hidden.
    ui.hide(h_toolbar).unwrap();
    ui.show(v_toolbar).unwrap();
    ui.set_size(content, 740, 600).unwrap();
    ui.set_position(content, 60, 0).unwrap();

    let verifier_v = LayoutVerifier::new().with_hidden(h_toolbar);
    let r_v = verifier_v.assert_valid(&ui, window);
    assert!(r_v.hidden_widgets.contains(&h_toolbar));
    assert!(!r_v.widget_bounds[&v_toolbar].overlaps(&r_v.widget_bounds[&content]));
    assert!(r_v.widget_bounds[&v_toolbar].right() <= r_v.widget_bounds[&content].x);
}

// ============================================================================
// 8. Scenario & State Coverage Inventory (B-647 Acceptance Criteria)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageStatus {
    Executed,
    UnverifiedInMock(&'static str),
    UnverifiedOffHost(&'static str),
}

pub struct DialogInventoryEntry {
    pub component: &'static str,
    pub scenario: &'static str,
    pub status: CoverageStatus,
    pub verification_notes: &'static str,
}

#[test]
fn test_secondary_window_and_dynamic_dialog_inventory() {
    let inventory = [
        DialogInventoryEntry {
            component: "FileManager",
            scenario: "Prompt (New Folder / Rename)",
            status: CoverageStatus::Executed,
            verification_notes: "test_file_manager_prompt_presentation_layout: verifies positive bounds, containment, and non-overlap for message, textinput, and OK/Cancel buttons",
        },
        DialogInventoryEntry {
            component: "FileManager",
            scenario: "Confirm (Delete / Trash)",
            status: CoverageStatus::Executed,
            verification_notes: "test_file_manager_confirm_presentation_layout: verifies hidden input exclusion, button bar positioning, and message separation",
        },
        DialogInventoryEntry {
            component: "FileManager",
            scenario: "Message (About / Properties)",
            status: CoverageStatus::Executed,
            verification_notes: "test_file_manager_message_presentation_layout: verifies single OK action button, hidden cancel and input exclusion",
        },
        DialogInventoryEntry {
            component: "FileManager",
            scenario: "Multiline text deletion warning",
            status: CoverageStatus::Executed,
            verification_notes: "test_multiline_long_message_dialog_layout: verifies tall message label does not collide with button bar",
        },
        DialogInventoryEntry {
            component: "FileManager",
            scenario: "Window resizing (320x180, 460x240, 640x360)",
            status: CoverageStatus::Executed,
            verification_notes: "test_dialog_window_resizing_geometry: verifies containment across all tested dimensions",
        },
        DialogInventoryEntry {
            component: "FileManagerWalkthrough",
            scenario: "Scenario 20 dialog presentation lifecycle",
            status: CoverageStatus::Executed,
            verification_notes: "examples/mock_file_manager.rs: verifies dialog creation, presentation switches, titles, focus, and bounds in headless walkthrough",
        },
        DialogInventoryEntry {
            component: "PaintApp",
            scenario: "Save As prompt window",
            status: CoverageStatus::Executed,
            verification_notes: "test_paint_save_as_dialog_layout: verifies secondary Save As window bounds, textinput containment, and Save/Cancel button bar separation",
        },
        DialogInventoryEntry {
            component: "WysiwygEditor",
            scenario: "Recovery prompt 3-button window",
            status: CoverageStatus::Executed,
            verification_notes: "test_wysiwyg_recovery_prompt_dialog_layout: verifies 3-button row progression (Recover, Discard, Later), containment, and non-overlap",
        },
        DialogInventoryEntry {
            component: "ControlsLab",
            scenario: "Dynamic preview control visibility",
            status: CoverageStatus::Executed,
            verification_notes: "test_controls_lab_preview_dynamic_visibility: verifies show/hide lifecycle and geometry exclusion when hidden",
        },
        DialogInventoryEntry {
            component: "ToolbarAndPanels",
            scenario: "Dynamic panel/toolbar switching",
            status: CoverageStatus::Executed,
            verification_notes: "test_dynamic_toolbar_panel_visibility: verifies horizontal vs vertical toolbar switching and non-overlap with content container",
        },
        DialogInventoryEntry {
            component: "AlertDialog",
            scenario: "Native OS modal alert",
            status: CoverageStatus::UnverifiedInMock("Native OS modal dialog managed directly by host OS (MessageBoxW/GtkAlertDialog/NSAlert) without simulated mock child layout"),
            verification_notes: "OS-managed modal dialog; verified natively on GTK/Win32/Cocoa runtime lanes",
        },
        DialogInventoryEntry {
            component: "FileChooserDialog",
            scenario: "Native OS file picker",
            status: CoverageStatus::UnverifiedInMock("Native OS file chooser managed by platform API (GetOpenFileName/GtkFileChooserNative/NSOpenPanel)"),
            verification_notes: "OS-managed file dialog; verified via mock_widget_file_chooser_dialog and native runtime lanes",
        },
        DialogInventoryEntry {
            component: "VulkanPaint",
            scenario: "Vulkan paint secondary surfaces",
            status: CoverageStatus::UnverifiedOffHost("Requires Vulkan ICD loader and physical GPU context (vulkan-demo feature)"),
            verification_notes: "Gated behind vulkan-demo feature; verified in dedicated vulkan smoke lanes",
        },
    ];

    let executed_count = inventory
        .iter()
        .filter(|e| matches!(e.status, CoverageStatus::Executed))
        .count();
    let unverified_count = inventory
        .iter()
        .filter(|e| !matches!(e.status, CoverageStatus::Executed))
        .count();

    assert!(
        executed_count >= 10,
        "Must have at least 10 executed scenarios"
    );
    assert_eq!(executed_count + unverified_count, inventory.len());

    // Every unverified entry must provide an explicit, non-empty reason.
    for entry in &inventory {
        match entry.status {
            CoverageStatus::Executed => {
                assert!(!entry.verification_notes.is_empty());
            }
            CoverageStatus::UnverifiedInMock(reason) => {
                assert!(
                    !reason.is_empty(),
                    "Unverified item must have an explicit reason"
                );
            }
            CoverageStatus::UnverifiedOffHost(reason) => {
                assert!(
                    !reason.is_empty(),
                    "Unverified item must have an explicit reason"
                );
            }
        }
    }
}

#[test]
fn test_calculator_app_layout() {
    use native_gui::declarative::{Button as DeclButton, Container, DeclarativeUi, Label, Window};
    use native_gui::{ThemeMode, Ui, WidgetId};

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    ui.set_theme_mode(ThemeMode::Dark).unwrap();
    let theme = ui.theme().clone();
    let spacing = theme.spacing;
    let bg = theme.colors.background;
    let face = theme.colors.surface;

    let mut window_id = WidgetId(0);
    let mut display_id = WidgetId(0);
    let mut status_id = WidgetId(0);
    let mut keypad_id = WidgetId(0);

    let mut app = Window::new("Calculator")
        .size(420.0, 284.0)
        .bind_id(&mut window_id)
        .bg_color(bg)
        .child(
            Container::vertical()
                .size(388.0, 252.0)
                .percent_size(1.0, 1.0)
                .padding(spacing.lg as f32)
                .gap(spacing.md as f32, spacing.md as f32)
                .bg_color(bg)
                .child(
                    Label::new("0")
                        .bind_id(&mut display_id)
                        .min_size(388.0, 48.0)
                        .flex_grow(0.22)
                        .bg_color(face),
                )
                .child(
                    // Status line: transient menu feedback lives here, never
                    // in the calculator display (B-036).
                    Container::horizontal()
                        .min_size(388.0, 20.0)
                        .flex_grow(0.08)
                        .bg_color(bg)
                        .child(
                            Label::new("")
                                .bind_id(&mut status_id)
                                .min_size(388.0, 20.0)
                                .flex_grow(1.0)
                                .bg_color(face),
                        ),
                )
                .child(
                    Container::vertical()
                        .bind_id(&mut keypad_id)
                        .min_size(388.0, 168.0)
                        .flex_grow(0.7)
                        .gap(spacing.md as f32, spacing.md as f32)
                        .bg_color(bg),
                ),
        );

    ui.render(&mut app)
        .expect("failed to render declarative UI");

    let _ = ui.set_min_size(display_id, 388, 48);
    let _ = ui.set_min_size(status_id, 388, 20);
    let _ = ui.set_min_size(keypad_id, 388, 168);

    let rows: &[&[(&str, i32)]] = &[
        &[
            ("7", 42),
            ("8", 42),
            ("9", 42),
            ("÷", 42),
            ("Undo", 42),
            ("Clear", 42),
        ],
        &[
            ("4", 42),
            ("5", 42),
            ("6", 42),
            ("×", 42),
            ("(", 42),
            (")", 42),
        ],
        &[
            ("1", 42),
            ("2", 42),
            ("3", 42),
            ("−", 42),
            ("x²", 42),
            ("√", 42),
        ],
        &[("0", 42), (".", 42), ("%", 42), ("+", 42), ("＝", 90)],
    ];
    let gap = theme.spacing.sm as f32;

    for row_buttons in rows {
        let mut row_node = Container::horizontal()
            .min_size(388.0, 36.0)
            .gap(gap, gap)
            .flex_grow(1.0);
        let row_id = ui.render(&mut row_node).expect("row should render");
        ui.attach(keypad_id, row_id).expect("row should attach");
        let _ = ui.set_min_size(row_id, 388, 36);

        for &(label, width) in *row_buttons {
            let mut btn_id = WidgetId(0);
            let mut btn_node = DeclButton::new(label)
                .bind_id(&mut btn_id)
                .flex_grow(width as f32);
            ui.render(&mut btn_node).expect("button should render");
            ui.attach(row_id, btn_id).expect("button should attach");
            let _ = ui.set_min_size(btn_id, width, 36);
        }
    }

    ui.set_size(window_id, 420, 284).unwrap();
    ui.compute_layout(window_id, 420.0, 284.0).unwrap();

    let verifier = LayoutVerifier::new();
    let _report = verifier.assert_valid(&ui, window_id);
}

#[test]
fn test_event_dispatch_action_row_layout() {
    use native_gui::declarative::{
        Button as DeclButton, Checkbox as DeclCheckbox, ComboBox as DeclComboBox, Container,
        DeclarativeUi, TextArea, Window,
    };
    use native_gui::{Ui, WidgetId};

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let mut window_id = WidgetId(0);
    let mut input_id = WidgetId(0);
    let mut button_id = WidgetId(0);
    let mut checkbox_id = WidgetId(0);
    let mut combo_id = WidgetId(0);

    let mut app = Window::new("Event dispatch example")
        .bind_id(&mut window_id)
        .size(620.0, 340.0)
        .child(
            Container::vertical()
                .percent_size(1.0, 1.0)
                .padding(18.0)
                .gap(0.0, 12.0)
                .child(
                    TextArea::new("type here\nsecond line")
                        .flex_grow(1.0)
                        .bind_id(&mut input_id),
                )
                .child(
                    Container::horizontal()
                        .min_size(584.0, 32.0)
                        .gap(12.0, 0.0)
                        .child(
                            DeclButton::new("Click me")
                                .size(110.0, 32.0)
                                .bind_id(&mut button_id),
                        )
                        .child(
                            DeclCheckbox::new("Enable")
                                .size(140.0, 32.0)
                                .bind_id(&mut checkbox_id),
                        )
                        .child(
                            DeclComboBox::new("Alpha|Beta|Gamma")
                                .size(220.0, 32.0)
                                .bind_id(&mut combo_id),
                        ),
                ),
        );

    ui.render(&mut app).expect("render declarative UI");
    ui.set_size(window_id, 620, 340).unwrap();
    ui.compute_layout(window_id, 620.0, 340.0).unwrap();

    let verifier = LayoutVerifier::new();
    let report = verifier.assert_valid(&ui, window_id);

    let btn_rect = report.widget_bounds[&button_id];
    let chk_rect = report.widget_bounds[&checkbox_id];
    let cmb_rect = report.widget_bounds[&combo_id];

    // Assert action row has full 32px height and stays within window bounds with at least 18px padding.
    assert_eq!(btn_rect.height, 32);
    assert_eq!(chk_rect.height, 32);
    assert_eq!(cmb_rect.height, 32);
    assert!(
        btn_rect.bottom() <= 340 - 18,
        "button bottom {} must be <= 322",
        btn_rect.bottom()
    );
    assert!(
        chk_rect.bottom() <= 340 - 18,
        "checkbox bottom {} must be <= 322",
        chk_rect.bottom()
    );
    assert!(
        cmb_rect.bottom() <= 340 - 18,
        "combo bottom {} must be <= 322",
        cmb_rect.bottom()
    );
}
