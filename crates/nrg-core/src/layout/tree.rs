//! NRG owned layout tree, mutation invariants, and cache lifecycle (B-1089 / B-1080).
//!
//! Provides an original arena-based layout tree with generational node IDs,
//! validated structural mutations (failure atomicity), multiple root isolation,
//! ancestor dirty propagation, and constraint/revision-keyed layout caching.

use std::collections::HashMap;
use std::fmt;

use crate::error::{GuiError, GuiResult};
use crate::layout::{
    AlignItems, AlignSelf, AvailableSpace, Display, FlexDirection, LayoutRect, LengthPercentage,
    Point, Position, Size, Style,
};

/// Generational identifier for a node in the layout tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LayoutNodeId {
    pub index: usize,
    pub generation: u32,
}

impl LayoutNodeId {
    /// Creates a new `LayoutNodeId`.
    pub const fn new(index: usize, generation: u32) -> Self {
        Self { index, generation }
    }

    /// Returns the arena index.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the generation counter.
    pub fn generation(&self) -> u32 {
        self.generation
    }
}

impl fmt::Display for LayoutNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LayoutNodeId({}:{})", self.index, self.generation)
    }
}

/// Operation metrics tracking tree mutations, invalidations, cache hits, and solves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LayoutMetrics {
    pub node_creations: usize,
    pub attachments: usize,
    pub removals: usize,
    pub style_updates: usize,
    pub dirty_markings: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub solves: usize,
}

/// Key for available space constraints in layout cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AvailableSpaceKey {
    Definite(u32),
    MinContent,
    MaxContent,
}

impl From<AvailableSpace> for AvailableSpaceKey {
    fn from(space: AvailableSpace) -> Self {
        match space {
            AvailableSpace::Definite(px) => {
                let norm = if px == 0.0 { 0.0 } else { px };
                AvailableSpaceKey::Definite(norm.to_bits())
            }
            AvailableSpace::MinContent => AvailableSpaceKey::MinContent,
            AvailableSpace::MaxContent => AvailableSpaceKey::MaxContent,
        }
    }
}

/// Cache key for layout solve outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutCacheKey {
    pub node_id: LayoutNodeId,
    pub available_width: AvailableSpaceKey,
    pub available_height: AvailableSpaceKey,
    pub measurement_revision: u64,
    pub style_revision: u64,
}

/// Cached layout output for a node under specific constraints.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CachedLayout {
    pub layout: LayoutRect,
    pub unrounded: LayoutRect,
    pub content_size: Size<f32>,
}

/// A node in the layout tree.
#[derive(Debug, Clone)]
pub struct LayoutNode {
    id: LayoutNodeId,
    style: Style,
    parent: Option<LayoutNodeId>,
    children: Vec<LayoutNodeId>,
    revision: u64,
    style_revision: u64,
    measurement_revision: u64,
    dirty: bool,
    layout: LayoutRect,
    unrounded_layout: LayoutRect,
}

impl LayoutNode {
    /// Returns the node identifier.
    pub fn id(&self) -> LayoutNodeId {
        self.id
    }

    /// Returns a reference to the node's style.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// Returns the parent node ID if attached.
    pub fn parent(&self) -> Option<LayoutNodeId> {
        self.parent
    }

    /// Returns the children of this node.
    pub fn children(&self) -> &[LayoutNodeId] {
        &self.children
    }

    /// Returns the structural revision counter.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Returns the style revision counter.
    pub fn style_revision(&self) -> u64 {
        self.style_revision
    }

    /// Returns the measurement revision counter.
    pub fn measurement_revision(&self) -> u64 {
        self.measurement_revision
    }

    /// Returns whether this node is marked dirty.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Returns the computed layout rectangle.
    pub fn layout(&self) -> LayoutRect {
        self.layout
    }

    /// Returns the unrounded layout rectangle.
    pub fn unrounded_layout(&self) -> LayoutRect {
        self.unrounded_layout
    }
}

#[derive(Debug, Clone)]
struct Slot {
    generation: u32,
    node: Option<LayoutNode>,
}

/// Original layout tree maintaining node hierarchy, mutation invariants,
/// dirty propagation, and constraint-keyed caching.
#[derive(Debug, Clone, Default)]
pub struct LayoutTree {
    slots: Vec<Slot>,
    free_indices: Vec<usize>,
    roots: Vec<LayoutNodeId>,
    cache: HashMap<LayoutCacheKey, CachedLayout>,
    metrics: LayoutMetrics,
}

impl LayoutTree {
    /// Creates a new, empty layout tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates that `id` corresponds to an active node in the tree.
    pub fn validate_node_id(&self, id: LayoutNodeId) -> GuiResult<()> {
        let slot = self.slots.get(id.index).ok_or_else(|| {
            GuiError::Backend(format!("stale or invalid layout node id: {:?}", id))
        })?;
        if slot.generation != id.generation || slot.node.is_none() {
            return Err(GuiError::Backend(format!(
                "stale or invalid layout node id: {:?}",
                id
            )));
        }
        Ok(())
    }

    /// Returns a reference to the node with the given ID.
    pub fn node(&self, id: LayoutNodeId) -> GuiResult<&LayoutNode> {
        self.validate_node_id(id)?;
        Ok(self.slots[id.index].node.as_ref().unwrap())
    }

    /// Returns a mutable reference to the node with the given ID.
    pub fn node_mut(&mut self, id: LayoutNodeId) -> GuiResult<&mut LayoutNode> {
        self.validate_node_id(id)?;
        Ok(self.slots[id.index].node.as_mut().unwrap())
    }

    /// Creates a new node with the specified style, returning its stable generational ID.
    pub fn create_node(&mut self, style: Style) -> LayoutNodeId {
        let index = if let Some(free_idx) = self.free_indices.pop() {
            free_idx
        } else {
            let idx = self.slots.len();
            self.slots.push(Slot {
                generation: 1,
                node: None,
            });
            idx
        };

        let generation = self.slots[index].generation;
        let id = LayoutNodeId::new(index, generation);
        let node = LayoutNode {
            id,
            style,
            parent: None,
            children: Vec::new(),
            revision: 1,
            style_revision: 1,
            measurement_revision: 1,
            dirty: true,
            layout: LayoutRect::ZERO,
            unrounded_layout: LayoutRect::ZERO,
        };

        self.slots[index].node = Some(node);
        self.roots.push(id);
        self.metrics.node_creations += 1;
        self.metrics.dirty_markings += 1;
        id
    }

    /// Attaches `child` as a child of `parent`.
    ///
    /// Refuses stale/invalid IDs, self-attachment, and cyclic parentage without modifying the tree.
    /// Safely detaches `child` from any previous parent before attaching.
    pub fn attach_child(&mut self, parent: LayoutNodeId, child: LayoutNodeId) -> GuiResult<()> {
        self.validate_node_id(parent)?;
        self.validate_node_id(child)?;
        self.check_cycle(parent, child)?;

        let old_parent = self.node(child)?.parent;
        if old_parent == Some(parent) {
            return Ok(());
        }

        if let Some(old_p_id) = old_parent {
            let old_p = self.slots[old_p_id.index].node.as_mut().unwrap();
            old_p.children.retain(|&c| c != child);
            old_p.revision += 1;
            self.propagate_dirty(old_p_id);
        } else {
            self.roots.retain(|&r| r != child);
        }

        let p_node = self.slots[parent.index].node.as_mut().unwrap();
        if !p_node.children.contains(&child) {
            p_node.children.push(child);
        }
        p_node.revision += 1;

        let c_node = self.slots[child.index].node.as_mut().unwrap();
        c_node.parent = Some(parent);
        c_node.revision += 1;

        self.propagate_dirty(parent);
        self.propagate_dirty(child);

        self.metrics.attachments += 1;
        Ok(())
    }

    /// Reparents `child` under `new_parent`, safely detaching from old parent first.
    pub fn reparent_child(&mut self, new_parent: LayoutNodeId, child: LayoutNodeId) -> GuiResult<()> {
        self.attach_child(new_parent, child)
    }

    /// Removes a node and its entire subtree, invalidating all associated IDs.
    pub fn remove_node(&mut self, node: LayoutNodeId) -> GuiResult<()> {
        self.validate_node_id(node)?;

        let subtree = self.collect_subtree(node)?;

        let parent = self.node(node)?.parent;
        if let Some(p_id) = parent {
            let p_node = self.slots[p_id.index].node.as_mut().unwrap();
            p_node.children.retain(|&c| c != node);
            p_node.revision += 1;
            self.propagate_dirty(p_id);
        } else {
            self.roots.retain(|&r| r != node);
        }

        for id in subtree {
            self.cache.retain(|k, _| k.node_id != id);

            let slot = &mut self.slots[id.index];
            slot.generation = slot.generation.wrapping_add(1);
            slot.node = None;
            self.free_indices.push(id.index);
            self.roots.retain(|&r| r != id);
            self.metrics.removals += 1;
        }

        Ok(())
    }

    /// Sets the layout style for a node after validating numeric constraints.
    ///
    /// Refuses invalid numeric input without modifying the tree.
    pub fn set_style(&mut self, node: LayoutNodeId, style: Style) -> GuiResult<()> {
        self.validate_node_id(node)?;
        style.validate()?;

        let n = self.slots[node.index].node.as_mut().unwrap();
        n.style = style;
        n.style_revision += 1;
        n.revision += 1;
        self.propagate_dirty(node);
        self.metrics.style_updates += 1;
        Ok(())
    }

    /// Returns the style of a node.
    pub fn style(&self, node: LayoutNodeId) -> GuiResult<&Style> {
        Ok(&self.node(node)?.style)
    }

    /// Returns the children of a node.
    pub fn children(&self, node: LayoutNodeId) -> GuiResult<&[LayoutNodeId]> {
        Ok(&self.node(node)?.children)
    }

    /// Returns the parent of a node, or `None` if it is a root.
    pub fn parent(&self, node: LayoutNodeId) -> GuiResult<Option<LayoutNodeId>> {
        Ok(self.node(node)?.parent)
    }

    /// Returns whether a node is marked dirty.
    pub fn is_dirty(&self, node: LayoutNodeId) -> GuiResult<bool> {
        Ok(self.node(node)?.dirty)
    }

    /// Manually marks a node dirty and propagates the dirty bit up to its root.
    pub fn mark_dirty(&mut self, node: LayoutNodeId) -> GuiResult<()> {
        self.validate_node_id(node)?;
        self.propagate_dirty(node);
        Ok(())
    }

    /// Updates the measurement revision for a node and marks it dirty.
    pub fn set_measurement_revision(&mut self, node: LayoutNodeId, revision: u64) -> GuiResult<()> {
        self.validate_node_id(node)?;
        let n = self.slots[node.index].node.as_mut().unwrap();
        if n.measurement_revision != revision {
            n.measurement_revision = revision;
            n.revision += 1;
            self.propagate_dirty(node);
        }
        Ok(())
    }

    /// Returns the computed layout rectangle for a node.
    pub fn layout(&self, node: LayoutNodeId) -> GuiResult<LayoutRect> {
        Ok(self.node(node)?.layout)
    }

    /// Returns the unrounded computed layout rectangle for a node.
    pub fn unrounded_layout(&self, node: LayoutNodeId) -> GuiResult<LayoutRect> {
        Ok(self.node(node)?.unrounded_layout)
    }

    /// Returns the number of active nodes in the tree.
    pub fn node_count(&self) -> usize {
        self.slots.iter().filter(|s| s.node.is_some()).count()
    }

    /// Returns true if `node` is an active node in the tree.
    pub fn contains(&self, node: LayoutNodeId) -> bool {
        self.validate_node_id(node).is_ok()
    }

    /// Returns the list of active root node IDs.
    pub fn roots(&self) -> &[LayoutNodeId] {
        &self.roots
    }

    /// Returns true if `node` is a root node (has no parent).
    pub fn is_root(&self, node: LayoutNodeId) -> GuiResult<bool> {
        self.validate_node_id(node)?;
        Ok(self.node(node)?.parent.is_none())
    }

    /// Resolves the root ancestor for `node`.
    pub fn root_for(&self, node: LayoutNodeId) -> GuiResult<LayoutNodeId> {
        self.validate_node_id(node)?;
        let mut current = node;
        while let Some(p) = self.node(current)?.parent {
            current = p;
        }
        Ok(current)
    }

    /// Returns a reference to layout operation metrics.
    pub fn metrics(&self) -> &LayoutMetrics {
        &self.metrics
    }

    /// Resets layout operation metrics.
    pub fn reset_metrics(&mut self) {
        self.metrics = LayoutMetrics::default();
    }

    /// Clears the layout cache.
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Computes layout for the given root node under available space constraints.
    pub fn compute_layout(
        &mut self,
        root: LayoutNodeId,
        available_space: Size<AvailableSpace>,
    ) -> GuiResult<LayoutRect> {
        self.compute_layout_with_measure(root, available_space, |_, _, _| None)
    }

    /// Computes layout for the given root node using a custom intrinsic measurement closure.
    pub fn compute_layout_with_measure<F>(
        &mut self,
        root: LayoutNodeId,
        available_space: Size<AvailableSpace>,
        mut measure_fn: F,
    ) -> GuiResult<LayoutRect>
    where
        F: FnMut(LayoutNodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Size<f32>>,
    {
        self.validate_node_id(root)?;

        let root_node = self.node(root)?;
        let is_dirty = root_node.dirty;
        let meas_rev = root_node.measurement_revision;
        let style_rev = root_node.style_revision;

        let key = LayoutCacheKey {
            node_id: root,
            available_width: available_space.width.into(),
            available_height: available_space.height.into(),
            measurement_revision: meas_rev,
            style_revision: style_rev,
        };

        if !is_dirty {
            if let Some(cached) = self.cache.get(&key) {
                self.metrics.cache_hits += 1;
                self.metrics.solves += 1;
                return Ok(cached.layout);
            }
        }

        self.metrics.cache_misses += 1;
        self.metrics.solves += 1;

        let rect = self.solve_node(root, Point::ZERO, available_space, &mut measure_fn)?;
        Ok(rect)
    }

    // -----------------------------------------------------------------------
    // Internal Helpers
    // -----------------------------------------------------------------------

    fn check_cycle(&self, parent: LayoutNodeId, child: LayoutNodeId) -> GuiResult<()> {
        if parent == child {
            return Err(GuiError::Backend(format!(
                "cannot create a widget parent cycle: node {:?} attached to itself",
                parent
            )));
        }
        let mut current = Some(parent);
        while let Some(curr_id) = current {
            if curr_id == child {
                return Err(GuiError::Backend(format!(
                    "cannot create a widget parent cycle: child {:?} is an ancestor of parent {:?}",
                    child, parent
                )));
            }
            let node = self.node(curr_id)?;
            current = node.parent;
        }
        Ok(())
    }

    fn propagate_dirty(&mut self, node_id: LayoutNodeId) {
        let mut current = Some(node_id);
        while let Some(curr_id) = current {
            if let Some(slot) = self.slots.get_mut(curr_id.index) {
                if let Some(node) = slot.node.as_mut() {
                    if !node.dirty {
                        node.dirty = true;
                        self.metrics.dirty_markings += 1;
                    }
                    current = node.parent;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    fn collect_subtree(&self, root: LayoutNodeId) -> GuiResult<Vec<LayoutNodeId>> {
        let mut result = Vec::new();
        let mut stack = vec![root];
        while let Some(current) = stack.pop() {
            result.push(current);
            let node = self.node(current)?;
            for &child in node.children.iter().rev() {
                stack.push(child);
            }
        }
        Ok(result)
    }

    fn solve_node<F>(
        &mut self,
        node_id: LayoutNodeId,
        origin: Point<f32>,
        available_space: Size<AvailableSpace>,
        measure_fn: &mut F,
    ) -> GuiResult<LayoutRect>
    where
        F: FnMut(LayoutNodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Size<f32>>,
    {
        self.solve_node_depth(node_id, origin, available_space, measure_fn, 0)
    }

    fn solve_node_depth<F>(
        &mut self,
        node_id: LayoutNodeId,
        origin: Point<f32>,
        available_space: Size<AvailableSpace>,
        measure_fn: &mut F,
        depth: usize,
    ) -> GuiResult<LayoutRect>
    where
        F: FnMut(LayoutNodeId, Size<Option<f32>>, Size<AvailableSpace>) -> Option<Size<f32>>,
    {
        if depth > crate::layout::box_sizing::MAX_LAYOUT_DEPTH {
            return Err(GuiError::Backend(
                "maximum layout recursion depth exceeded".to_string(),
            ));
        }

        let (style, children, meas_rev, style_rev) = {
            let n = self.node(node_id)?;
            (
                n.style.clone(),
                n.children.clone(),
                n.measurement_revision,
                n.style_revision,
            )
        };

        if style.display == Display::None {
            let rect = LayoutRect::new(origin.x, origin.y, 0.0, 0.0);
            let n = self.slots[node_id.index].node.as_mut().unwrap();
            n.layout = rect;
            n.unrounded_layout = rect;
            n.dirty = false;
            return Ok(rect);
        }

        // Measure intrinsic size if leaf node and either dimension is auto
        let mut intrinsic_size = None;
        if children.is_empty() && (style.size.width.is_auto() || style.size.height.is_auto()) {
            let known = Size::new(
                crate::layout::box_sizing::resolve_dimension(style.size.width, available_space.width),
                crate::layout::box_sizing::resolve_dimension(style.size.height, available_space.height),
            );
            if let Some(measured) = measure_fn(node_id, known, available_space) {
                intrinsic_size = Some(measured);
            }
        }

        let box_dims = crate::layout::box_sizing::compute_box_sizing(
            &style,
            available_space,
            intrinsic_size,
        )?;

        let mut resolved_width = box_dims.border_box().width;
        let mut resolved_height = box_dims.border_box().height;

        if !children.is_empty() {
            let inner_avail_w = if resolved_width > 0.0 && !style.size.width.is_auto() {
                AvailableSpace::Definite(box_dims.content.width)
            } else {
                available_space.width
            };
            let inner_avail_h = if resolved_height > 0.0 && !style.size.height.is_auto() {
                AvailableSpace::Definite(box_dims.content.height)
            } else {
                available_space.height
            };
            let inner_avail = Size::new(inner_avail_w, inner_avail_h);

            let gap_x = match style.gap.width {
                LengthPercentage::Length(px) => px.max(0.0),
                LengthPercentage::Percent(p) => match inner_avail.width {
                    AvailableSpace::Definite(w) => (w * p).max(0.0),
                    _ => 0.0,
                },
            };
            let gap_y = match style.gap.height {
                LengthPercentage::Length(px) => px.max(0.0),
                LengthPercentage::Percent(p) => match inner_avail.height {
                    AvailableSpace::Definite(h) => (h * p).max(0.0),
                    _ => 0.0,
                },
            };

            let is_row = matches!(
                style.flex_direction,
                FlexDirection::Row | FlexDirection::RowReverse
            );

            // Separate in-flow children from out-of-flow children (Position::Absolute)
            let mut in_flow_children = Vec::new();
            let mut out_of_flow_children = Vec::new();
            for &child_id in &children {
                let child_node = self.node(child_id)?;
                if child_node.style.position == Position::Absolute {
                    out_of_flow_children.push(child_id);
                } else {
                    in_flow_children.push(child_id);
                }
            }

            let mut cursor_x = origin.x + box_dims.padding.left;
            let mut cursor_y = origin.y + box_dims.padding.top;
            let mut max_cross: f32 = 0.0;
            let mut solved_in_flow = Vec::new();

            for (i, &child_id) in in_flow_children.iter().enumerate() {
                let child_style = self.node(child_id)?.style.clone();
                let child_margin = crate::layout::box_sizing::resolve_margin(
                    &child_style.margin,
                    inner_avail,
                );

                if is_row {
                    if i > 0 {
                        cursor_x += gap_x;
                    }
                    cursor_x += child_margin.left;
                    let child_origin = Point::new(cursor_x, cursor_y + child_margin.top);
                    let child_rect = self.solve_node_depth(
                        child_id,
                        child_origin,
                        inner_avail,
                        measure_fn,
                        depth + 1,
                    )?;
                    solved_in_flow.push((child_id, child_rect, child_style, child_margin));
                    cursor_x += child_rect.width + child_margin.right;
                    max_cross = max_cross.max(child_rect.height + child_margin.top + child_margin.bottom);
                } else {
                    if i > 0 {
                        cursor_y += gap_y;
                    }
                    cursor_y += child_margin.top;
                    let child_origin = Point::new(cursor_x + child_margin.left, cursor_y);
                    let child_rect = self.solve_node_depth(
                        child_id,
                        child_origin,
                        inner_avail,
                        measure_fn,
                        depth + 1,
                    )?;
                    solved_in_flow.push((child_id, child_rect, child_style, child_margin));
                    cursor_y += child_rect.height + child_margin.bottom;
                    max_cross = max_cross.max(child_rect.width + child_margin.left + child_margin.right);
                }
            }

            // If container size was auto, update resolved size to enclose in-flow content
            if style.size.width.is_auto() {
                if is_row {
                    resolved_width = (cursor_x - origin.x + box_dims.padding.right).max(resolved_width);
                } else {
                    resolved_width = (max_cross + box_dims.padding.left + box_dims.padding.right).max(resolved_width);
                }
            }
            if style.size.height.is_auto() {
                if is_row {
                    resolved_height = (max_cross + box_dims.padding.top + box_dims.padding.bottom).max(resolved_height);
                } else {
                    resolved_height = (cursor_y - origin.y + box_dims.padding.bottom).max(resolved_height);
                }
            }

            // Re-clamp container with constraints (min_size wins)
            let constraints = crate::layout::box_sizing::resolve_box_constraints(&style, available_space);
            resolved_width = crate::layout::box_sizing::BoxConstraints::clamp_dimension(
                resolved_width,
                constraints.min_size.width,
                constraints.max_size.width,
            );
            resolved_height = crate::layout::box_sizing::BoxConstraints::clamp_dimension(
                resolved_height,
                constraints.min_size.height,
                constraints.max_size.height,
            );

            // Recompute content box after possible container expansion/clamping
            let final_content_w = (resolved_width - box_dims.padding.left - box_dims.padding.right).max(0.0);
            let final_content_h = (resolved_height - box_dims.padding.top - box_dims.padding.bottom).max(0.0);

            // Cross-axis alignment and relative offset pass for in-flow children
            for (child_id, mut child_rect, child_style, child_margin) in solved_in_flow {
                let align = child_style.align_self.or_else(|| {
                    style.align_items.map(|a| match a {
                        AlignItems::Start => AlignSelf::Start,
                        AlignItems::End => AlignSelf::End,
                        AlignItems::Center => AlignSelf::Center,
                        AlignItems::Baseline => AlignSelf::Baseline,
                        AlignItems::Stretch => AlignSelf::Stretch,
                    })
                });
                if is_row {
                    if let Some(align_mode) = align {
                        match align_mode {
                            AlignSelf::Center => {
                                child_rect.y = origin.y + box_dims.padding.top + child_margin.top
                                    + (final_content_h - child_rect.height - child_margin.top - child_margin.bottom) / 2.0;
                            }
                            AlignSelf::End => {
                                child_rect.y = origin.y + box_dims.padding.top + final_content_h
                                    - child_rect.height - child_margin.bottom;
                            }
                            AlignSelf::Start
                            | AlignSelf::Baseline
                            | AlignSelf::Stretch => {}
                        }
                    }
                } else if let Some(align_mode) = align {
                    match align_mode {
                        AlignSelf::Center => {
                            child_rect.x = origin.x + box_dims.padding.left + child_margin.left
                                + (final_content_w - child_rect.width - child_margin.left - child_margin.right) / 2.0;
                        }
                        AlignSelf::End => {
                            child_rect.x = origin.x + box_dims.padding.left + final_content_w
                                - child_rect.width - child_margin.right;
                        }
                        AlignSelf::Start
                        | AlignSelf::Baseline
                        | AlignSelf::Stretch => {}
                    }
                }

                // Apply relative position offset if Position::Relative
                if child_style.position == Position::Relative {
                    let inset = crate::layout::box_sizing::resolve_inset(&child_style.inset, inner_avail);
                    let new_loc = crate::layout::box_sizing::apply_relative_offset(
                        Point::new(child_rect.x, child_rect.y),
                        &inset,
                    );
                    child_rect.x = new_loc.x;
                    child_rect.y = new_loc.y;
                }

                let c_slot = self.slots[child_id.index].node.as_mut().unwrap();
                c_slot.layout = child_rect;
                c_slot.unrounded_layout = child_rect;
            }

            // Solve out-of-flow children (Position::Absolute)
            let parent_padding_origin =
                Point::new(origin.x + box_dims.padding.left, origin.y + box_dims.padding.top);
            let parent_padding_size = Size::new(final_content_w, final_content_h);

            for child_id in out_of_flow_children {
                let child_rect = self.solve_node_depth(
                    child_id,
                    parent_padding_origin,
                    Size::new(
                        AvailableSpace::Definite(final_content_w),
                        AvailableSpace::Definite(final_content_h),
                    ),
                    measure_fn,
                    depth + 1,
                )?;
                let child_style = self.node(child_id)?.style.clone();
                let child_margin =
                    crate::layout::box_sizing::resolve_margin(&child_style.margin, inner_avail);
                let inset =
                    crate::layout::box_sizing::resolve_inset(&child_style.inset, inner_avail);
                let abs_pos = crate::layout::box_sizing::resolve_absolute_position(
                    parent_padding_origin,
                    parent_padding_size,
                    Size::new(child_rect.width, child_rect.height),
                    &inset,
                    &child_margin,
                );
                let final_abs_rect =
                    LayoutRect::new(abs_pos.x, abs_pos.y, child_rect.width, child_rect.height);
                let c_slot = self.slots[child_id.index].node.as_mut().unwrap();
                c_slot.layout = final_abs_rect;
                c_slot.unrounded_layout = final_abs_rect;
            }
        }

        let rect = LayoutRect::new(origin.x, origin.y, resolved_width, resolved_height);

        let n = self.slots[node_id.index].node.as_mut().unwrap();
        n.layout = rect;
        n.unrounded_layout = rect;
        n.dirty = false;

        let cache_key = LayoutCacheKey {
            node_id,
            available_width: available_space.width.into(),
            available_height: available_space.height.into(),
            measurement_revision: meas_rev,
            style_revision: style_rev,
        };
        self.cache.insert(
            cache_key,
            CachedLayout {
                layout: rect,
                unrounded: rect,
                content_size: Size::new(resolved_width, resolved_height),
            },
        );

        Ok(rect)
    }
}
