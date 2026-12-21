//! Constrained flex layout engine supporting single-line and multi-line wrapping.
//!
//! Provides:
//! - Single-line flex layout (`FlexDirection::Row`, `Column`, `RowReverse`, `ColumnReverse`).
//! - Multi-line flex wrapping (`FlexWrap::Wrap`, `FlexWrap::WrapReverse`, FIX-WRP-001, FIX-WRP-002, FIX-WRP-003).
//! - Line formation with strict fractional breakpoint handling (FIX-WRP-005).
//! - Cross-axis line distribution (`AlignContent::Start`, `End`, `Center`, `Stretch`, `SpaceBetween`, `SpaceAround`, `SpaceEvenly`, FIX-WRP-004).
//! - Reverse cross-line stacking under `FlexWrap::WrapReverse` (FIX-WRP-003).
//! - Flex basis determination (explicit `flex_basis`, main-axis `size`, or auto content size).
//! - Iterative constrained grow with max-size clamp freezing (FIX-FLX-003).
//! - Iterative constrained shrink with min-size floor freezing and zero-shrink items (FIX-FLX-004, FIX-FLX-005).
//! - Gaps along main and cross axes (`gap.width`, `gap.height`, FIX-FLX-001, FIX-FLX-002).
//! - Reverse flow positioning (`RowReverse`, `ColumnReverse`, FIX-FLX-006, FIX-FLX-007).
//! - Content justification (`Start`, `End`, `Center`, `SpaceBetween`, `SpaceAround`, `SpaceEvenly`, FIX-FLX-008, FIX-FLX-009).
//! - Cross-axis alignment (`Start`, `End`, `Center`, `Stretch`, `Baseline`) and per-item `align_self` override (FIX-FLX-010, FIX-FLX-011).
//! - Asymmetric padding insets and margin offsets (FIX-FLX-012).
//! - Parent-local coordinate placement with strict numerical invariants.

use crate::error::GuiResult;
use crate::layout::box_sizing::{
    resolve_dimension, resolve_margin, BoxConstraints, STRICT_TOLERANCE_PX,
};
use crate::layout::{
    AlignContent, AlignItems, AlignSelf, AvailableSpace, Dimension, Display, FlexDirection,
    FlexWrap, JustifyContent, LayoutNodeId, LayoutRect, LengthPercentage, Point, Rect, Size, Style,
};

/// Converts container [`AlignItems`] to equivalent item [`AlignSelf`].
pub fn to_align_self(align: AlignItems) -> AlignSelf {
    match align {
        AlignItems::Start => AlignSelf::Start,
        AlignItems::End => AlignSelf::End,
        AlignItems::Center => AlignSelf::Center,
        AlignItems::Baseline => AlignSelf::Baseline,
        AlignItems::Stretch => AlignSelf::Stretch,
    }
}

/// A single flex item being resolved within a flex container.
#[derive(Debug, Clone)]
pub struct FlexItem {
    /// Node identifier.
    pub id: LayoutNodeId,
    /// Layout style.
    pub style: Style,
    /// Flex basis in logical pixels.
    pub basis: f32,
    /// Minimum size constraint along main axis.
    pub min_main: f32,
    /// Maximum size constraint along main axis (or f32::INFINITY).
    pub max_main: f32,
    /// Resolved target main size.
    pub target_main: f32,
    /// Minimum size constraint along cross axis.
    pub min_cross: f32,
    /// Maximum size constraint along cross axis (or f32::INFINITY).
    pub max_cross: f32,
    /// Resolved target cross size.
    pub target_cross: f32,
    /// Resolved margins in logical pixels.
    pub margin: Rect<f32>,
    /// Whether this item has frozen its main size during iterative constraint resolution.
    pub frozen: bool,
    /// Hypothetical / intrinsic content size.
    pub hypothetical: Size<f32>,
}

/// Computes flex layout for a container and its in-flow children,
/// automatically handling single-line or multi-line wrapping according to `container_style.flex_wrap`.
pub fn compute_flex(
    container_style: &Style,
    container_inner: Size<f32>,
    available_space: Size<AvailableSpace>,
    children: &[(LayoutNodeId, Style, Size<f32>)],
    content_origin: Point<f32>,
) -> GuiResult<Vec<(LayoutNodeId, LayoutRect)>> {
    compute_flex_with_scroll(
        container_style,
        container_inner,
        available_space,
        children,
        content_origin,
        false,
        false,
    )
}

/// Computes flex layout with optional scroll-axis non-shrinking along the
/// container's main or cross axis.
pub(crate) fn compute_flex_with_scroll(
    container_style: &Style,
    container_inner: Size<f32>,
    available_space: Size<AvailableSpace>,
    children: &[(LayoutNodeId, Style, Size<f32>)],
    content_origin: Point<f32>,
    scroll_main: bool,
    scroll_cross: bool,
) -> GuiResult<Vec<(LayoutNodeId, LayoutRect)>> {
    match container_style.flex_wrap {
        FlexWrap::NoWrap => compute_single_line_flex_with_scroll(
            container_style,
            container_inner,
            available_space,
            children,
            content_origin,
            scroll_main,
            scroll_cross,
        ),
        FlexWrap::Wrap | FlexWrap::WrapReverse => compute_multi_line_flex_with_scroll(
            container_style,
            container_inner,
            available_space,
            children,
            content_origin,
            scroll_main,
            scroll_cross,
        ),
    }
}

/// Computes single-line flex layout for a container and its in-flow children.
pub fn compute_single_line_flex(
    container_style: &Style,
    container_inner: Size<f32>,
    available_space: Size<AvailableSpace>,
    children: &[(LayoutNodeId, Style, Size<f32>)],
    content_origin: Point<f32>,
) -> GuiResult<Vec<(LayoutNodeId, LayoutRect)>> {
    compute_single_line_flex_with_scroll(
        container_style,
        container_inner,
        available_space,
        children,
        content_origin,
        false,
        false,
    )
}

fn compute_single_line_flex_with_scroll(
    container_style: &Style,
    container_inner: Size<f32>,
    available_space: Size<AvailableSpace>,
    children: &[(LayoutNodeId, Style, Size<f32>)],
    content_origin: Point<f32>,
    scroll_main: bool,
    scroll_cross: bool,
) -> GuiResult<Vec<(LayoutNodeId, LayoutRect)>> {
    if children.is_empty() {
        return Ok(Vec::new());
    }

    if children.iter().any(|(_, s, _)| s.display == Display::None) {
        let mut active = Vec::with_capacity(children.len());
        let mut hidden_indices = std::collections::HashSet::new();
        for (i, item) in children.iter().enumerate() {
            if item.1.display == Display::None {
                hidden_indices.insert(i);
            } else {
                active.push(item.clone());
            }
        }
        let active_placements = compute_single_line_flex_with_scroll(
            container_style,
            container_inner,
            available_space,
            &active,
            content_origin,
            scroll_main,
            scroll_cross,
        )?;
        let mut active_iter = active_placements.into_iter();
        let mut results = Vec::with_capacity(children.len());
        for (i, (id, _, _)) in children.iter().enumerate() {
            if hidden_indices.contains(&i) {
                results.push((
                    *id,
                    LayoutRect::new(content_origin.x, content_origin.y, 0.0, 0.0),
                ));
            } else if let Some(placed) = active_iter.next() {
                results.push(placed);
            }
        }
        return Ok(results);
    }

    let is_row = matches!(
        container_style.flex_direction,
        FlexDirection::Row | FlexDirection::RowReverse
    );
    let is_reverse = matches!(
        container_style.flex_direction,
        FlexDirection::RowReverse | FlexDirection::ColumnReverse
    );

    let (inner_main, inner_cross) = if is_row {
        (container_inner.width, container_inner.height)
    } else {
        (container_inner.height, container_inner.width)
    };

    let inner_avail = Size::new(
        if is_row {
            AvailableSpace::Definite(inner_main)
        } else {
            AvailableSpace::Definite(inner_cross)
        },
        if is_row {
            AvailableSpace::Definite(inner_cross)
        } else {
            AvailableSpace::Definite(inner_main)
        },
    );

    let (gap_main, _gap_cross) = resolve_gaps(container_style, inner_main, inner_cross, is_row);

    // 1. Build flex items with basis and min/max clamps
    let mut items = Vec::with_capacity(children.len());
    for &(id, ref style, hypothetical) in children {
        let margin = resolve_margin(&style.margin, inner_avail);

        let (hypo_main, hypo_cross) = if is_row {
            (hypothetical.width, hypothetical.height)
        } else {
            (hypothetical.height, hypothetical.width)
        };

        let (basis, min_main, max_main) =
            resolve_main_constraints(style, inner_main, is_row, hypo_main);

        let (min_cross, max_cross) = resolve_cross_constraints(style, inner_cross, is_row);

        let target_main = BoxConstraints::clamp_dimension(
            basis,
            Some(min_main),
            if max_main.is_finite() {
                Some(max_main)
            } else {
                None
            },
        );

        items.push(FlexItem {
            id,
            style: style.clone(),
            basis,
            min_main,
            max_main,
            target_main,
            min_cross,
            max_cross,
            target_cross: hypo_cross,
            margin,
            frozen: false,
            hypothetical,
        });
    }

    // 2. Iterative grow / shrink resolution
    resolve_flexible_lengths(&mut items, inner_main, gap_main, !scroll_main);

    // 3. Cross-axis sizing
    resolve_cross_axis_sizes(
        &mut items,
        container_style,
        inner_cross,
        is_row,
        available_space,
        scroll_cross,
    );

    // 4. Main-axis positioning and alignment
    let placements = position_flex_items(
        &items,
        container_style,
        inner_main,
        inner_cross,
        gap_main,
        content_origin,
        is_row,
        is_reverse,
    );

    Ok(placements)
}

/// Computes multi-line flex layout (`FlexWrap::Wrap` or `FlexWrap::WrapReverse`).
pub fn compute_multi_line_flex(
    container_style: &Style,
    container_inner: Size<f32>,
    available_space: Size<AvailableSpace>,
    children: &[(LayoutNodeId, Style, Size<f32>)],
    content_origin: Point<f32>,
) -> GuiResult<Vec<(LayoutNodeId, LayoutRect)>> {
    compute_multi_line_flex_with_scroll(
        container_style,
        container_inner,
        available_space,
        children,
        content_origin,
        false,
        false,
    )
}

fn compute_multi_line_flex_with_scroll(
    container_style: &Style,
    container_inner: Size<f32>,
    available_space: Size<AvailableSpace>,
    children: &[(LayoutNodeId, Style, Size<f32>)],
    content_origin: Point<f32>,
    scroll_main: bool,
    _scroll_cross: bool,
) -> GuiResult<Vec<(LayoutNodeId, LayoutRect)>> {
    if children.is_empty() {
        return Ok(Vec::new());
    }

    if children.iter().any(|(_, s, _)| s.display == Display::None) {
        let mut active = Vec::with_capacity(children.len());
        let mut hidden_indices = std::collections::HashSet::new();
        for (i, item) in children.iter().enumerate() {
            if item.1.display == Display::None {
                hidden_indices.insert(i);
            } else {
                active.push(item.clone());
            }
        }
        let active_placements = compute_multi_line_flex_with_scroll(
            container_style,
            container_inner,
            available_space,
            &active,
            content_origin,
            scroll_main,
            _scroll_cross,
        )?;
        let mut active_iter = active_placements.into_iter();
        let mut results = Vec::with_capacity(children.len());
        for (i, (id, _, _)) in children.iter().enumerate() {
            if hidden_indices.contains(&i) {
                results.push((
                    *id,
                    LayoutRect::new(content_origin.x, content_origin.y, 0.0, 0.0),
                ));
            } else if let Some(placed) = active_iter.next() {
                results.push(placed);
            }
        }
        return Ok(results);
    }

    let is_row = matches!(
        container_style.flex_direction,
        FlexDirection::Row | FlexDirection::RowReverse
    );
    let is_reverse = matches!(
        container_style.flex_direction,
        FlexDirection::RowReverse | FlexDirection::ColumnReverse
    );
    let is_wrap_reverse = container_style.flex_wrap == FlexWrap::WrapReverse;

    let (inner_main_raw, inner_cross_raw) = if is_row {
        (container_inner.width, container_inner.height)
    } else {
        (container_inner.height, container_inner.width)
    };

    let inner_main = if inner_main_raw > 0.0 {
        inner_main_raw
    } else {
        let avail_main = if is_row {
            available_space.width
        } else {
            available_space.height
        };
        match avail_main {
            AvailableSpace::Definite(val) => val,
            _ => f32::INFINITY,
        }
    };

    let inner_cross = if inner_cross_raw > 0.0 {
        inner_cross_raw
    } else {
        let avail_cross = if is_row {
            available_space.height
        } else {
            available_space.width
        };
        match avail_cross {
            AvailableSpace::Definite(val) => val,
            _ => 0.0,
        }
    };

    let inner_avail = Size::new(
        if is_row {
            AvailableSpace::Definite(inner_main)
        } else {
            AvailableSpace::Definite(inner_cross)
        },
        if is_row {
            AvailableSpace::Definite(inner_cross)
        } else {
            AvailableSpace::Definite(inner_main)
        },
    );

    let (gap_main, gap_cross) = resolve_gaps(container_style, inner_main, inner_cross, is_row);

    // 1. Build initial flex items with basis and constraints
    let mut items = Vec::with_capacity(children.len());
    for &(id, ref style, hypothetical) in children {
        let margin = resolve_margin(&style.margin, inner_avail);

        let (hypo_main, hypo_cross) = if is_row {
            (hypothetical.width, hypothetical.height)
        } else {
            (hypothetical.height, hypothetical.width)
        };

        let (basis, min_main, max_main) =
            resolve_main_constraints(style, inner_main, is_row, hypo_main);

        let (min_cross, max_cross) = resolve_cross_constraints(style, inner_cross, is_row);

        let target_main = BoxConstraints::clamp_dimension(
            basis,
            Some(min_main),
            if max_main.is_finite() {
                Some(max_main)
            } else {
                None
            },
        );

        items.push(FlexItem {
            id,
            style: style.clone(),
            basis,
            min_main,
            max_main,
            target_main,
            min_cross,
            max_cross,
            target_cross: hypo_cross,
            margin,
            frozen: false,
            hypothetical,
        });
    }

    // 2. Line formation: group items into lines based on available main space
    let mut lines: Vec<Vec<FlexItem>> = Vec::new();
    let mut current_line: Vec<FlexItem> = Vec::new();
    let mut current_line_main = 0.0;

    for item in items {
        let margin_main = if is_row {
            item.margin.left + item.margin.right
        } else {
            item.margin.top + item.margin.bottom
        };
        let item_outer_main = item.target_main + margin_main;

        if current_line.is_empty() {
            current_line.push(item);
            current_line_main = item_outer_main;
        } else {
            let needed = gap_main + item_outer_main;
            // 1e-4 tolerance protects against float inaccuracies while correctly breaking at
            // strict 0.01 fractional breakpoints (e.g. FIX-WRP-005: 50.005 + 50.005 = 100.010 > 100.000).
            if current_line_main + needed <= inner_main + 1e-4 {
                current_line.push(item);
                current_line_main += needed;
            } else {
                lines.push(current_line);
                current_line = vec![item];
                current_line_main = item_outer_main;
            }
        }
    }
    if !current_line.is_empty() {
        lines.push(current_line);
    }

    if lines.is_empty() {
        return Ok(Vec::new());
    }

    // 3. For each line, resolve flexible lengths (grow/shrink) and determine un-stretched line cross size
    let num_lines = lines.len();
    let mut line_cross_sizes = Vec::with_capacity(num_lines);

    for line in &mut lines {
        resolve_flexible_lengths(line, inner_main, gap_main, !scroll_main);

        // Determine item cross sizes and find max outer cross size of the line
        let mut max_line_cross = 0.0f32;
        for item in line.iter_mut() {
            let cross_dim = if is_row {
                item.style.size.height
            } else {
                item.style.size.width
            };
            if !cross_dim.is_auto() {
                let resolved = resolve_dimension(cross_dim, AvailableSpace::Definite(inner_cross));
                if let Some(val) = resolved {
                    item.target_cross = BoxConstraints::clamp_dimension(
                        val,
                        Some(item.min_cross),
                        if item.max_cross.is_finite() {
                            Some(item.max_cross)
                        } else {
                            None
                        },
                    );
                } else {
                    item.target_cross = BoxConstraints::clamp_dimension(
                        if is_row {
                            item.hypothetical.height
                        } else {
                            item.hypothetical.width
                        },
                        Some(item.min_cross),
                        if item.max_cross.is_finite() {
                            Some(item.max_cross)
                        } else {
                            None
                        },
                    );
                }
            } else {
                item.target_cross = BoxConstraints::clamp_dimension(
                    if is_row {
                        item.hypothetical.height
                    } else {
                        item.hypothetical.width
                    },
                    Some(item.min_cross),
                    if item.max_cross.is_finite() {
                        Some(item.max_cross)
                    } else {
                        None
                    },
                );
            }

            let margin_cross = if is_row {
                item.margin.top + item.margin.bottom
            } else {
                item.margin.left + item.margin.right
            };
            max_line_cross = max_line_cross.max(item.target_cross + margin_cross);
        }
        line_cross_sizes.push(max_line_cross);
    }

    // 4. Align lines along the cross axis (align_content)
    let total_lines_cross: f32 = line_cross_sizes.iter().sum();
    let total_line_gaps = (num_lines.saturating_sub(1) as f32) * gap_cross;
    let free_cross = inner_cross - total_lines_cross - total_line_gaps;

    let align_content = container_style
        .align_content
        .unwrap_or(AlignContent::Stretch);

    // If align_content is Stretch and there is positive free cross space, distribute to lines
    if align_content == AlignContent::Stretch
        && free_cross > STRICT_TOLERANCE_PX
        && inner_cross > 0.0
    {
        let extra_per_line = free_cross / num_lines as f32;
        for sz in &mut line_cross_sizes {
            *sz += extra_per_line;
        }
    }

    let (cross_offset, extra_line_gap) = match align_content {
        AlignContent::Start | AlignContent::Stretch => (0.0, 0.0),
        AlignContent::End => (free_cross.max(0.0), 0.0),
        AlignContent::Center => (free_cross.max(0.0) / 2.0, 0.0),
        AlignContent::SpaceBetween => {
            if num_lines > 1 && free_cross > 0.0 {
                (0.0, free_cross / (num_lines - 1) as f32)
            } else {
                (0.0, 0.0)
            }
        }
        AlignContent::SpaceAround => {
            if num_lines > 0 && free_cross > 0.0 {
                let share = free_cross / num_lines as f32;
                (share / 2.0, share)
            } else {
                (0.0, 0.0)
            }
        }
        AlignContent::SpaceEvenly => {
            if num_lines > 0 && free_cross > 0.0 {
                let share = free_cross / (num_lines + 1) as f32;
                (share, share)
            } else {
                (0.0, 0.0)
            }
        }
    };

    let effective_line_gap = gap_cross + extra_line_gap;
    let mut line_cross_positions = Vec::with_capacity(num_lines);
    let mut cursor = cross_offset;
    for &sz in &line_cross_sizes {
        line_cross_positions.push(cursor);
        cursor += sz + effective_line_gap;
    }

    // Invert line cross positions for WrapReverse
    if is_wrap_reverse {
        let total_extent = if inner_cross > 0.0 {
            inner_cross
        } else {
            total_lines_cross + total_line_gaps
        };
        for i in 0..num_lines {
            line_cross_positions[i] =
                (total_extent - (line_cross_positions[i] + line_cross_sizes[i])).max(0.0);
        }
    }

    // 5. Position items within each line
    let mut results = Vec::with_capacity(children.len());

    for (line_idx, line) in lines.iter_mut().enumerate() {
        let line_cross_pos = line_cross_positions[line_idx];
        let line_cross_sz = line_cross_sizes[line_idx];

        // Apply item cross stretch within this line
        for item in line.iter_mut() {
            let item_align = effective_align_self(&item.style, container_style);
            let cross_dim = if is_row {
                item.style.size.height
            } else {
                item.style.size.width
            };

            if cross_dim.is_auto()
                && item.style.aspect_ratio.is_none()
                && (has_explicit_stretch_alignment(&item.style, container_style)
                    || item.target_cross <= 0.0)
                && item_align == AlignSelf::Stretch
                && line_cross_sz > 0.0
            {
                let margin_cross = if is_row {
                    item.margin.top + item.margin.bottom
                } else {
                    item.margin.left + item.margin.right
                };
                let stretched = (line_cross_sz - margin_cross).max(0.0);
                item.target_cross = BoxConstraints::clamp_dimension(
                    stretched,
                    Some(item.min_cross),
                    if item.max_cross.is_finite() {
                        Some(item.max_cross)
                    } else {
                        None
                    },
                );
            }
        }

        // Calculate main-axis positions on this line
        let main_positions = calculate_main_axis_positions(
            line,
            container_style,
            inner_main,
            gap_main,
            is_row,
            is_reverse,
        );

        // Position each item in line
        for (item_idx, item) in line.iter().enumerate() {
            let pos_main = main_positions[item_idx];

            let (c_start, c_end) = if is_row {
                (item.margin.top, item.margin.bottom)
            } else {
                (item.margin.left, item.margin.right)
            };

            let align = effective_align_self(&item.style, container_style);
            let pos_in_line = if !is_wrap_reverse {
                match align {
                    AlignSelf::Start | AlignSelf::Stretch | AlignSelf::Baseline => c_start,
                    AlignSelf::End => (line_cross_sz - c_end - item.target_cross).max(0.0),
                    AlignSelf::Center => {
                        c_start + (line_cross_sz - item.target_cross - c_start - c_end) / 2.0
                    }
                }
            } else {
                match align {
                    AlignSelf::Start | AlignSelf::Stretch | AlignSelf::Baseline => {
                        (line_cross_sz - c_end - item.target_cross).max(0.0)
                    }
                    AlignSelf::End => c_start,
                    AlignSelf::Center => {
                        c_start + (line_cross_sz - item.target_cross - c_start - c_end) / 2.0
                    }
                }
            };

            let total_cross = line_cross_pos + pos_in_line;

            let rect = if is_row {
                LayoutRect::new(
                    content_origin.x + pos_main,
                    content_origin.y + total_cross,
                    item.target_main,
                    item.target_cross,
                )
            } else {
                LayoutRect::new(
                    content_origin.x + total_cross,
                    content_origin.y + pos_main,
                    item.target_cross,
                    item.target_main,
                )
            };

            results.push((item.id, rect));
        }
    }

    Ok(results)
}

fn resolve_gaps(style: &Style, inner_main: f32, inner_cross: f32, is_row: bool) -> (f32, f32) {
    let gap_w = match style.gap.width {
        LengthPercentage::Length(px) => px.max(0.0),
        LengthPercentage::Percent(p) => {
            (if is_row { inner_main } else { inner_cross } * p).max(0.0)
        }
    };
    let gap_h = match style.gap.height {
        LengthPercentage::Length(px) => px.max(0.0),
        LengthPercentage::Percent(p) => {
            (if is_row { inner_cross } else { inner_main } * p).max(0.0)
        }
    };

    if is_row {
        (gap_w, gap_h)
    } else {
        (gap_h, gap_w)
    }
}

fn resolve_main_constraints(
    style: &Style,
    inner_main: f32,
    is_row: bool,
    hypothetical_main: f32,
) -> (f32, f32, f32) {
    // Flex basis
    let basis = match style.flex_basis {
        Dimension::Length(px) => px.max(0.0),
        Dimension::Percent(p) => (inner_main * p).max(0.0),
        Dimension::Auto => {
            let main_dim = if is_row {
                style.size.width
            } else {
                style.size.height
            };
            match main_dim {
                Dimension::Length(px) => px.max(0.0),
                Dimension::Percent(p) => (inner_main * p).max(0.0),
                Dimension::Auto => hypothetical_main,
            }
        }
    };

    // Min main
    let min_dim = if is_row {
        style.min_size.width
    } else {
        style.min_size.height
    };
    let min_main = match min_dim {
        Dimension::Length(px) => px.max(0.0),
        Dimension::Percent(p) => (inner_main * p).max(0.0),
        Dimension::Auto => 0.0,
    };

    // Max main
    let max_dim = if is_row {
        style.max_size.width
    } else {
        style.max_size.height
    };
    let max_main = match max_dim {
        Dimension::Length(px) => px.max(0.0),
        Dimension::Percent(p) => (inner_main * p).max(0.0),
        Dimension::Auto => f32::INFINITY,
    };

    let (clamped_min, clamped_max) = if min_main > max_main {
        (min_main, min_main)
    } else {
        (min_main, max_main)
    };

    (basis, clamped_min, clamped_max)
}

fn resolve_cross_constraints(style: &Style, inner_cross: f32, is_row: bool) -> (f32, f32) {
    let min_dim = if is_row {
        style.min_size.height
    } else {
        style.min_size.width
    };
    let min_cross = match min_dim {
        Dimension::Length(px) => px.max(0.0),
        Dimension::Percent(p) => (inner_cross * p).max(0.0),
        Dimension::Auto => 0.0,
    };

    let max_dim = if is_row {
        style.max_size.height
    } else {
        style.max_size.width
    };
    let max_cross = match max_dim {
        Dimension::Length(px) => px.max(0.0),
        Dimension::Percent(p) => (inner_cross * p).max(0.0),
        Dimension::Auto => f32::INFINITY,
    };

    if min_cross > max_cross {
        (min_cross, min_cross)
    } else {
        (min_cross, max_cross)
    }
}

fn resolve_flexible_lengths(
    items: &mut [FlexItem],
    inner_main: f32,
    gap_main: f32,
    allow_shrink: bool,
) {
    let count = items.len();
    if count == 0 {
        return;
    }

    let total_gaps = (count.saturating_sub(1) as f32) * gap_main;
    let sum_target: f32 = items.iter().map(|item| item.target_main).sum();

    let free_space = inner_main - sum_target - total_gaps;

    if free_space > STRICT_TOLERANCE_PX {
        // GROW
        let mut remaining_free = free_space;
        let mut loop_count = 0;
        while remaining_free > STRICT_TOLERANCE_PX && loop_count < count * 2 {
            loop_count += 1;
            let sum_grow: f32 = items
                .iter()
                .filter(|item| !item.frozen && item.style.flex_grow > 0.0)
                .map(|item| item.style.flex_grow)
                .sum();

            if sum_grow <= 0.0 {
                break;
            }

            let mut any_newly_frozen = false;
            for item in items.iter_mut() {
                if !item.frozen && item.style.flex_grow > 0.0 {
                    let share = remaining_free * (item.style.flex_grow / sum_grow);
                    let prospective = item.target_main + share;
                    if prospective >= item.max_main {
                        item.target_main = item.max_main;
                        item.frozen = true;
                        any_newly_frozen = true;
                    }
                }
            }

            if any_newly_frozen {
                let current_sum: f32 = items.iter().map(|item| item.target_main).sum();
                remaining_free = inner_main - current_sum - total_gaps;
            } else {
                for item in items.iter_mut() {
                    if !item.frozen && item.style.flex_grow > 0.0 {
                        let share = remaining_free * (item.style.flex_grow / sum_grow);
                        item.target_main += share;
                    }
                }
                break;
            }
        }
    } else if allow_shrink && free_space < -STRICT_TOLERANCE_PX {
        // SHRINK
        let mut overflow = -free_space;

        for item in items.iter_mut() {
            if item.style.flex_shrink <= 0.0 || item.target_main <= item.min_main {
                item.frozen = true;
            }
        }

        let mut loop_count = 0;
        while overflow > STRICT_TOLERANCE_PX && loop_count < count * 2 {
            loop_count += 1;
            let sum_scaled_shrink: f32 = items
                .iter()
                .filter(|item| !item.frozen && item.style.flex_shrink > 0.0)
                .map(|item| item.style.flex_shrink * item.basis)
                .sum();

            if sum_scaled_shrink <= 0.0 {
                break;
            }

            let mut any_newly_frozen = false;
            for item in items.iter_mut() {
                if !item.frozen && item.style.flex_shrink > 0.0 {
                    let scaled = item.style.flex_shrink * item.basis;
                    let share = overflow * (scaled / sum_scaled_shrink);
                    let prospective = item.target_main - share;
                    if prospective <= item.min_main {
                        item.target_main = item.min_main;
                        item.frozen = true;
                        any_newly_frozen = true;
                    }
                }
            }

            if any_newly_frozen {
                let current_sum: f32 = items.iter().map(|item| item.target_main).sum();
                overflow = (current_sum + total_gaps) - inner_main;
            } else {
                for item in items.iter_mut() {
                    if !item.frozen && item.style.flex_shrink > 0.0 {
                        let scaled = item.style.flex_shrink * item.basis;
                        let share = overflow * (scaled / sum_scaled_shrink);
                        item.target_main -= share;
                    }
                }
                break;
            }
        }
    }
}

fn resolve_cross_axis_sizes(
    items: &mut [FlexItem],
    container_style: &Style,
    inner_cross: f32,
    is_row: bool,
    available_space: Size<AvailableSpace>,
    scroll_cross: bool,
) {
    for item in items.iter_mut() {
        let cross_dim = if is_row {
            item.style.size.height
        } else {
            item.style.size.width
        };
        let item_align = effective_align_self(&item.style, container_style);

        if !cross_dim.is_auto() {
            let resolved = if is_row {
                resolve_dimension(cross_dim, available_space.height)
            } else {
                resolve_dimension(cross_dim, available_space.width)
            };
            if let Some(val) = resolved {
                item.target_cross = BoxConstraints::clamp_dimension(
                    val,
                    Some(item.min_cross),
                    if item.max_cross.is_finite() {
                        Some(item.max_cross)
                    } else {
                        None
                    },
                );
                continue;
            }
        }

        if item.style.aspect_ratio.is_none()
            && (has_explicit_stretch_alignment(&item.style, container_style)
                || item.target_cross <= 0.0)
            && item_align == AlignSelf::Stretch
            && inner_cross > 0.0
        {
            let margin_cross = if is_row {
                item.margin.top + item.margin.bottom
            } else {
                item.margin.left + item.margin.right
            };
            let hypo_cross = if is_row {
                item.hypothetical.height
            } else {
                item.hypothetical.width
            };
            let stretched = if scroll_cross {
                (inner_cross - margin_cross).max(hypo_cross).max(0.0)
            } else {
                (inner_cross - margin_cross).max(0.0)
            };
            item.target_cross = BoxConstraints::clamp_dimension(
                stretched,
                Some(item.min_cross),
                if item.max_cross.is_finite() {
                    Some(item.max_cross)
                } else {
                    None
                },
            );
        } else {
            let hypo_cross = if is_row {
                item.hypothetical.height
            } else {
                item.hypothetical.width
            };
            item.target_cross = BoxConstraints::clamp_dimension(
                hypo_cross,
                Some(item.min_cross),
                if item.max_cross.is_finite() {
                    Some(item.max_cross)
                } else {
                    None
                },
            );
        }
    }
}

fn calculate_main_axis_positions(
    items: &[FlexItem],
    container_style: &Style,
    inner_main: f32,
    gap_main: f32,
    is_row: bool,
    is_reverse: bool,
) -> Vec<f32> {
    let count = items.len();
    let total_items_main: f32 = items.iter().map(|item| item.target_main).sum();
    let total_gaps = (count.saturating_sub(1) as f32) * gap_main;
    let remaining_main = (inner_main - total_items_main - total_gaps).max(0.0);

    let justify = container_style
        .justify_content
        .unwrap_or(JustifyContent::Start);
    let (main_offset, gap_extra) = match justify {
        JustifyContent::Start | JustifyContent::Stretch => (0.0, 0.0),
        JustifyContent::End => (remaining_main, 0.0),
        JustifyContent::Center => (remaining_main / 2.0, 0.0),
        JustifyContent::SpaceBetween => {
            if count > 1 {
                (0.0, remaining_main / (count - 1) as f32)
            } else {
                (0.0, 0.0)
            }
        }
        JustifyContent::SpaceAround => {
            if count > 0 {
                let share = remaining_main / count as f32;
                (share / 2.0, share)
            } else {
                (0.0, 0.0)
            }
        }
        JustifyContent::SpaceEvenly => {
            if count > 0 {
                let share = remaining_main / (count + 1) as f32;
                (share, share)
            } else {
                (0.0, 0.0)
            }
        }
    };

    let effective_gap = gap_main + gap_extra;
    let mut main_positions = Vec::with_capacity(count);

    if !is_reverse {
        let mut cursor = main_offset;
        for item in items {
            let (m_start, m_end) = if is_row {
                (item.margin.left, item.margin.right)
            } else {
                (item.margin.top, item.margin.bottom)
            };
            let pos_main = cursor + m_start;
            main_positions.push(pos_main);
            cursor += m_start + item.target_main + m_end + effective_gap;
        }
    } else {
        let mut cursor = inner_main - main_offset;
        for item in items {
            let (m_start, m_end) = if is_row {
                (item.margin.left, item.margin.right)
            } else {
                (item.margin.top, item.margin.bottom)
            };
            let pos_main = cursor - m_end - item.target_main;
            main_positions.push(pos_main);
            cursor = pos_main - m_start - effective_gap;
        }
    }

    main_positions
}

#[allow(clippy::too_many_arguments)]
fn position_flex_items(
    items: &[FlexItem],
    container_style: &Style,
    inner_main: f32,
    inner_cross: f32,
    gap_main: f32,
    content_origin: Point<f32>,
    is_row: bool,
    is_reverse: bool,
) -> Vec<(LayoutNodeId, LayoutRect)> {
    let main_positions = calculate_main_axis_positions(
        items,
        container_style,
        inner_main,
        gap_main,
        is_row,
        is_reverse,
    );

    let mut results = Vec::with_capacity(items.len());

    for (idx, item) in items.iter().enumerate() {
        let pos_main = main_positions[idx];

        let (c_start, c_end) = if is_row {
            (item.margin.top, item.margin.bottom)
        } else {
            (item.margin.left, item.margin.right)
        };

        let align = effective_align_self(&item.style, container_style);
        let pos_cross = match align {
            AlignSelf::Start | AlignSelf::Stretch | AlignSelf::Baseline => c_start,
            AlignSelf::End => (inner_cross - c_end - item.target_cross).max(0.0),
            AlignSelf::Center => {
                c_start + (inner_cross - item.target_cross - c_start - c_end) / 2.0
            }
        };

        let rect = if is_row {
            LayoutRect::new(
                content_origin.x + pos_main,
                content_origin.y + pos_cross,
                item.target_main,
                item.target_cross,
            )
        } else {
            LayoutRect::new(
                content_origin.x + pos_cross,
                content_origin.y + pos_main,
                item.target_cross,
                item.target_main,
            )
        };

        results.push((item.id, rect));
    }

    results
}

fn effective_align_self(item_style: &Style, container_style: &Style) -> AlignSelf {
    item_style
        .align_self
        .or_else(|| container_style.align_items.map(to_align_self))
        .unwrap_or(AlignSelf::Stretch)
}

fn has_explicit_stretch_alignment(item_style: &Style, container_style: &Style) -> bool {
    item_style.align_self == Some(AlignSelf::Stretch)
        || container_style.align_items == Some(AlignItems::Stretch)
}
