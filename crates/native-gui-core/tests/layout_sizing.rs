//! Box sizing, intrinsic measurement, and numerical rules test suite (B-1091 / B-1080).
//!
//! Validates:
//! - Sizing fixtures FIX-SIZ-001 through FIX-SIZ-009 matching canonical expectations.
//! - Text intrinsic measurement fixtures FIX-TXT-001 through FIX-TXT-005.
//! - Aspect ratio proportional resolution (width-to-height, height-to-width).
//! - Negative margin offsets and overlap in row and column flex containers.
//! - Min/max constraint precedence rules (min_size acts as floor, max_size as ceiling, min > max min wins).
//! - Box model geometry (content box, padding box, border box, margin box).
//! - Positioned nodes (Position::Relative inset offsets, Position::Absolute out-of-flow placement).
//! - Numerical invariants: finite f32, non-negative dimensions (>= 0.0), deterministic results.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use native_gui_core::error::GuiError;
use native_gui_core::layout::box_sizing::{
    compute_box_sizing, resolve_dimension, BoxConstraints, BoxDimensions, TextMeasurementCache,
    MAX_LAYOUT_DEPTH, STRICT_TOLERANCE_PX,
};
use native_gui_core::layout::tree::LayoutTree;
use native_gui_core::layout::{
    AlignItems, AvailableSpace, Dimension, FlexDirection, LayoutRect, LengthPercentage,
    LengthPercentageAuto, Position, Rect, Size, Style,
};

/// Asserts that a computed layout matches expected bounds within the strict 0.01 px tolerance.
#[track_caller]
fn assert_bounds(
    layout: &LayoutRect,
    expected_x: f32,
    expected_y: f32,
    expected_w: f32,
    expected_h: f32,
) {
    assert_invariants(layout);
    let dx = (layout.x - expected_x).abs();
    let dy = (layout.y - expected_y).abs();
    let dw = (layout.width - expected_w).abs();
    let dh = (layout.height - expected_h).abs();

    assert!(
        dx <= STRICT_TOLERANCE_PX,
        "x mismatch: got {}, expected {}, delta {} > {}",
        layout.x,
        expected_x,
        dx,
        STRICT_TOLERANCE_PX
    );
    assert!(
        dy <= STRICT_TOLERANCE_PX,
        "y mismatch: got {}, expected {}, delta {} > {}",
        layout.y,
        expected_y,
        dy,
        STRICT_TOLERANCE_PX
    );
    assert!(
        dw <= STRICT_TOLERANCE_PX,
        "width mismatch: got {}, expected {}, delta {} > {}",
        layout.width,
        expected_w,
        dw,
        STRICT_TOLERANCE_PX
    );
    assert!(
        dh <= STRICT_TOLERANCE_PX,
        "height mismatch: got {}, expected {}, delta {} > {}",
        layout.height,
        expected_h,
        dh,
        STRICT_TOLERANCE_PX
    );
}

/// Asserts numerical invariants: coordinates are finite, dimensions are non-negative.
#[track_caller]
fn assert_invariants(layout: &LayoutRect) {
    assert!(
        layout.x.is_finite(),
        "x coordinate must be finite: {}",
        layout.x
    );
    assert!(
        layout.y.is_finite(),
        "y coordinate must be finite: {}",
        layout.y
    );
    assert!(
        layout.width.is_finite(),
        "width must be finite: {}",
        layout.width
    );
    assert!(
        layout.height.is_finite(),
        "height must be finite: {}",
        layout.height
    );
    assert!(
        layout.width >= 0.0,
        "width must be non-negative: {}",
        layout.width
    );
    assert!(
        layout.height >= 0.0,
        "height must be non-negative: {}",
        layout.height
    );
}

// ===========================================================================
// 1. Sizing Fixtures (FIX-SIZ-001 - FIX-SIZ-009)
// ===========================================================================

#[test]
fn test_fix_siz_001_fixed_leaf_in_container() {
    let mut tree = LayoutTree::new();
    let child_style = Style {
        size: Size::from_lengths(100.0, 50.0),
        ..Style::default()
    };
    let child = tree.create_node(child_style);

    let root_style = Style {
        size: Size::from_lengths(400.0, 300.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(&layout, 0.0, 0.0, 100.0, 50.0);
}

#[test]
fn test_fix_siz_002_percentage_leaf_in_container() {
    let mut tree = LayoutTree::new();
    let child_style = Style {
        size: Size::new(Dimension::percent(0.5), Dimension::percent(0.5)),
        ..Style::default()
    };
    let child = tree.create_node(child_style);

    let root_style = Style {
        size: Size::from_lengths(400.0, 300.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(&layout, 0.0, 0.0, 200.0, 150.0);
}

#[test]
fn test_fix_siz_003_auto_dimensions_with_intrinsic_measurement() {
    let mut tree = LayoutTree::new();
    let child_style = Style {
        size: Size::auto(),
        ..Style::default()
    };
    let child = tree.create_node(child_style);

    let root_style = Style {
        size: Size::from_lengths(400.0, 300.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout_with_measure(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        |_id, _known, _avail| Some(Size::new(120.0, 24.0)),
    )
    .unwrap();

    let layout = tree.layout(child).unwrap();
    assert_bounds(&layout, 0.0, 0.0, 120.0, 24.0);
}

#[test]
fn test_fix_siz_004_min_size_floor_clamp() {
    let mut tree = LayoutTree::new();
    let child_style = Style {
        size: Size::from_lengths(100.0, 50.0),
        min_size: Size::from_lengths(150.0, 70.0),
        ..Style::default()
    };
    let child = tree.create_node(child_style);

    let root_style = Style {
        size: Size::from_lengths(400.0, 300.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(&layout, 0.0, 0.0, 150.0, 70.0);
}

#[test]
fn test_fix_siz_005_max_size_ceiling_clamp() {
    let mut tree = LayoutTree::new();
    let child_style = Style {
        size: Size::from_lengths(100.0, 50.0),
        max_size: Size::from_lengths(80.0, 40.0),
        ..Style::default()
    };
    let child = tree.create_node(child_style);

    let root_style = Style {
        size: Size::from_lengths(400.0, 300.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(&layout, 0.0, 0.0, 80.0, 40.0);
}

#[test]
fn test_fix_siz_006_min_size_greater_than_max_size_conflict() {
    let mut tree = LayoutTree::new();
    let child_style = Style {
        size: Size::from_lengths(100.0, 100.0),
        min_size: Size::from_lengths(120.0, 120.0),
        max_size: Size::from_lengths(80.0, 80.0),
        ..Style::default()
    };
    let child = tree.create_node(child_style);

    let root_style = Style {
        size: Size::from_lengths(400.0, 300.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();
    let layout = tree.layout(child).unwrap();
    // In CSS Flexbox Spec 4.5, min_size wins over max_size:
    assert_bounds(&layout, 0.0, 0.0, 120.0, 120.0);
}

#[test]
fn test_fix_siz_007_aspect_ratio_16_9() {
    let mut tree = LayoutTree::new();
    let child_style = Style {
        size: Size::new(Dimension::length(160.0), Dimension::auto()),
        aspect_ratio: Some(16.0 / 9.0),
        ..Style::default()
    };
    let child = tree.create_node(child_style);

    let root_style = Style {
        align_items: Some(AlignItems::Start),
        size: Size::from_lengths(400.0, 300.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();
    let layout = tree.layout(child).unwrap();
    // Aspect ratio 16:9 with width 160 computes height 90 (160 / (16/9) = 90)
    assert_bounds(&layout, 0.0, 0.0, 160.0, 90.0);
}

#[test]
fn test_fix_siz_008_percentage_in_indefinite_parent() {
    let mut tree = LayoutTree::new();
    let child_style = Style {
        size: Size::new(Dimension::percent(0.5), Dimension::percent(0.5)),
        ..Style::default()
    };
    let child = tree.create_node(child_style);

    let root_style = Style {
        size: Size::auto(),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();
    let layout = tree.layout(child).unwrap();
    // Percentage inside indefinite (auto-sized) parent resolves to Auto (0.0)
    assert_bounds(&layout, 0.0, 0.0, 0.0, 0.0);
}

#[test]
fn test_fix_siz_009_negative_margin_offset() {
    let mut tree = LayoutTree::new();
    let child1_style = Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Style::default()
    };
    let child1 = tree.create_node(child1_style);

    let mut child2_style = Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Style::default()
    };
    child2_style.margin = Rect::new(
        LengthPercentageAuto::length(-10.0),
        LengthPercentageAuto::length(0.0),
        LengthPercentageAuto::length(0.0),
        LengthPercentageAuto::length(0.0),
    );
    let child2 = tree.create_node(child2_style);

    let root_style = Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(300.0, 100.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child1).unwrap();
    tree.attach_child(root, child2).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();
    let layout1 = tree.layout(child1).unwrap();
    let layout2 = tree.layout(child2).unwrap();

    assert_bounds(&layout1, 0.0, 0.0, 50.0, 50.0);
    // Negative margin shifts child2 left by 10px, landing at x = 40.0
    assert_bounds(&layout2, 40.0, 0.0, 50.0, 50.0);
}

// ===========================================================================
// 2. Text & Intrinsic Measurement Fixtures (FIX-TXT-001 - FIX-TXT-005)
// ===========================================================================

#[test]
fn test_fix_txt_001_single_line_unconstrained() {
    let mut tree = LayoutTree::new();
    let leaf = tree.create_node(Style::default());

    let root_style = Style {
        size: Size::from_lengths(300.0, 100.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, leaf).unwrap();

    tree.compute_layout_with_measure(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        |_id, _known, _avail| Some(Size::new(120.0, 20.0)),
    )
    .unwrap();

    assert_bounds(&tree.layout(leaf).unwrap(), 0.0, 0.0, 120.0, 20.0);
}

#[test]
fn test_fix_txt_002_multiline_wrapping() {
    let mut tree = LayoutTree::new();
    let leaf_style = Style {
        size: Size::new(Dimension::length(100.0), Dimension::auto()),
        ..Style::default()
    };
    let leaf = tree.create_node(leaf_style);

    let root_style = Style {
        size: Size::from_lengths(200.0, 100.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, leaf).unwrap();

    tree.compute_layout_with_measure(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        |_id, known, _avail| {
            let w = known.width.unwrap_or(100.0);
            let h = if w <= 100.0 { 40.0 } else { 20.0 };
            Some(Size::new(w, h))
        },
    )
    .unwrap();

    assert_bounds(&tree.layout(leaf).unwrap(), 0.0, 0.0, 100.0, 40.0);
}

#[test]
fn test_fix_txt_003_empty_string_collapse() {
    let mut tree = LayoutTree::new();
    let leaf = tree.create_node(Style::default());

    let root_style = Style {
        size: Size::from_lengths(200.0, 100.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, leaf).unwrap();

    tree.compute_layout_with_measure(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        |_id, _known, _avail| Some(Size::new(0.0, 20.0)),
    )
    .unwrap();

    assert_bounds(&tree.layout(leaf).unwrap(), 0.0, 0.0, 0.0, 20.0);
}

#[test]
fn test_fix_txt_004_text_in_row_vs_col() {
    let mut tree = LayoutTree::new();
    let leaf = tree.create_node(Style::default());

    let root_style = Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(300.0, 100.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, leaf).unwrap();

    tree.compute_layout_with_measure(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        |_id, _known, _avail| Some(Size::new(120.0, 20.0)),
    )
    .unwrap();

    assert_bounds(&tree.layout(leaf).unwrap(), 0.0, 0.0, 120.0, 20.0);
}

#[test]
fn test_fix_txt_005_repeated_measurement_caching() {
    let call_count = Arc::new(AtomicUsize::new(0));
    let cc = Arc::clone(&call_count);

    let mut tree = LayoutTree::new();
    let leaf = tree.create_node(Style::default());

    let root_style = Style {
        size: Size::from_lengths(300.0, 100.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, leaf).unwrap();

    let space = Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent);

    // Pass 1: computes layout and measures text
    tree.compute_layout_with_measure(root, space, move |_id, _known, _avail| {
        cc.fetch_add(1, Ordering::SeqCst);
        Some(Size::new(120.0, 20.0))
    })
    .unwrap();

    let initial_calls = call_count.load(Ordering::SeqCst);
    assert_eq!(initial_calls, 1);

    // Pass 2: unchanged tree under identical constraints produces ZERO new measurements
    let cc2 = Arc::clone(&call_count);
    tree.compute_layout_with_measure(root, space, move |_id, _known, _avail| {
        cc2.fetch_add(1, Ordering::SeqCst);
        Some(Size::new(120.0, 20.0))
    })
    .unwrap();

    assert_eq!(
        call_count.load(Ordering::SeqCst),
        initial_calls,
        "second pass on unchanged tree must produce zero new measurements"
    );
}

// ===========================================================================
// 3. Aspect Ratio Resolution Tests
// ===========================================================================

#[test]
fn test_aspect_ratio_width_from_height() {
    let style = Style {
        size: Size::new(Dimension::auto(), Dimension::length(90.0)),
        aspect_ratio: Some(16.0 / 9.0),
        ..Style::default()
    };

    let available = Size::new(
        AvailableSpace::Definite(400.0),
        AvailableSpace::Definite(300.0),
    );
    let dims = compute_box_sizing(&style, available, None).unwrap();

    assert!((dims.border_box().width - 160.0).abs() <= STRICT_TOLERANCE_PX);
    assert!((dims.border_box().height - 90.0).abs() <= STRICT_TOLERANCE_PX);
}

#[test]
fn test_aspect_ratio_with_min_size_clamp() {
    // width 80 with 16:9 would compute height 45, but min_height is 60:
    let style = Style {
        size: Size::new(Dimension::length(80.0), Dimension::auto()),
        min_size: Size::new(Dimension::auto(), Dimension::length(60.0)),
        aspect_ratio: Some(16.0 / 9.0),
        ..Style::default()
    };

    let available = Size::new(
        AvailableSpace::Definite(400.0),
        AvailableSpace::Definite(300.0),
    );
    let dims = compute_box_sizing(&style, available, None).unwrap();

    assert_eq!(dims.border_box().width, 80.0);
    assert_eq!(dims.border_box().height, 60.0);
}

#[test]
fn test_aspect_ratio_with_max_size_clamp() {
    // width 320 with 16:9 computes height 180, but max_height is 100:
    let style = Style {
        size: Size::new(Dimension::length(320.0), Dimension::auto()),
        max_size: Size::new(Dimension::auto(), Dimension::length(100.0)),
        aspect_ratio: Some(16.0 / 9.0),
        ..Style::default()
    };

    let available = Size::new(
        AvailableSpace::Definite(400.0),
        AvailableSpace::Definite(300.0),
    );
    let dims = compute_box_sizing(&style, available, None).unwrap();

    assert_eq!(dims.border_box().width, 320.0);
    assert_eq!(dims.border_box().height, 100.0);
}

// ===========================================================================
// 4. Negative Margin Handling Tests
// ===========================================================================

#[test]
fn test_negative_margin_in_column_flex() {
    let mut tree = LayoutTree::new();

    let c1_style = Style {
        size: Size::from_lengths(60.0, 40.0),
        ..Style::default()
    };
    let c1 = tree.create_node(c1_style);

    let mut c2_style = Style {
        size: Size::from_lengths(60.0, 40.0),
        ..Style::default()
    };
    c2_style.margin = Rect::new(
        LengthPercentageAuto::length(0.0),
        LengthPercentageAuto::length(0.0),
        LengthPercentageAuto::length(-15.0),
        LengthPercentageAuto::length(0.0),
    );
    let c2 = tree.create_node(c2_style);

    let root_style = Style {
        flex_direction: FlexDirection::Column,
        size: Size::from_lengths(200.0, 200.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();

    assert_bounds(&tree.layout(c1).unwrap(), 0.0, 0.0, 60.0, 40.0);
    // c1 ends at y=40; c2 has top margin -15 -> c2 starts at y=25, overlapping c1
    assert_bounds(&tree.layout(c2).unwrap(), 0.0, 25.0, 60.0, 40.0);
}

// ===========================================================================
// 5. Min/Max Precedence Rules Tests
// ===========================================================================

#[test]
fn test_min_greater_than_max_precedence_direct() {
    // When min > max, min wins regardless of whether candidate is below min, between, or above
    assert_eq!(
        BoxConstraints::clamp_dimension(50.0, Some(120.0), Some(80.0)),
        120.0
    );
    assert_eq!(
        BoxConstraints::clamp_dimension(100.0, Some(120.0), Some(80.0)),
        120.0
    );
    assert_eq!(
        BoxConstraints::clamp_dimension(150.0, Some(120.0), Some(80.0)),
        120.0
    );

    // Standard cases where min <= max
    assert_eq!(
        BoxConstraints::clamp_dimension(40.0, Some(50.0), Some(100.0)),
        50.0
    );
    assert_eq!(
        BoxConstraints::clamp_dimension(75.0, Some(50.0), Some(100.0)),
        75.0
    );
    assert_eq!(
        BoxConstraints::clamp_dimension(120.0, Some(50.0), Some(100.0)),
        100.0
    );
}

#[test]
fn test_percentage_min_max_clamping() {
    // min is 25% of 400 = 100; max is 75% of 400 = 300
    let style = Style {
        size: Size::from_lengths(50.0, 50.0),
        min_size: Size::new(Dimension::percent(0.25), Dimension::percent(0.25)),
        max_size: Size::new(Dimension::percent(0.75), Dimension::percent(0.75)),
        ..Style::default()
    };

    let available = Size::new(
        AvailableSpace::Definite(400.0),
        AvailableSpace::Definite(400.0),
    );
    let dims = compute_box_sizing(&style, available, None).unwrap();

    assert_eq!(dims.border_box().width, 100.0);
    assert_eq!(dims.border_box().height, 100.0);
}

// ===========================================================================
// 6. Box Model Geometry Tests
// ===========================================================================

#[test]
fn test_box_dimensions_regions() {
    let dims = BoxDimensions {
        content: Size::new(100.0, 50.0),
        padding: Rect::new(10.0, 20.0, 5.0, 15.0),
        border: Rect::new(2.0, 2.0, 2.0, 2.0),
        margin: Rect::new(8.0, 12.0, 4.0, 6.0),
    };

    assert_eq!(dims.content_box(), Size::new(100.0, 50.0));
    // padding box: 100 + 10 + 20 = 130, 50 + 5 + 15 = 70
    assert_eq!(dims.padding_box(), Size::new(130.0, 70.0));
    // border box: 130 + 4 = 134, 70 + 4 = 74
    assert_eq!(dims.border_box(), Size::new(134.0, 74.0));
    // margin box: 134 + 8 + 12 = 154, 74 + 4 + 6 = 84
    assert_eq!(dims.margin_box(), Size::new(154.0, 84.0));

    assert!(dims.validate().is_ok());
}

#[test]
fn test_asymmetric_padding_content_box_insets() {
    let mut style = Style {
        size: Size::from_lengths(200.0, 200.0),
        ..Style::default()
    };
    style.padding = Rect::new(
        LengthPercentage::length(40.0),
        LengthPercentage::length(20.0),
        LengthPercentage::length(10.0),
        LengthPercentage::length(30.0),
    );

    let available = Size::new(
        AvailableSpace::Definite(200.0),
        AvailableSpace::Definite(200.0),
    );
    let dims = compute_box_sizing(&style, available, None).unwrap();

    assert_eq!(dims.border_box(), Size::new(200.0, 200.0));
    // content box = (200 - 40 - 20, 200 - 10 - 30) = (140, 160)
    assert_eq!(dims.content, Size::new(140.0, 160.0));
}

// ===========================================================================
// 7. Positioned Nodes Tests (Position::Relative and Position::Absolute)
// ===========================================================================

#[test]
fn test_relative_positioning_offset() {
    let mut tree = LayoutTree::new();

    let mut child_style = Style {
        position: Position::Relative,
        size: Size::from_lengths(50.0, 50.0),
        ..Style::default()
    };
    child_style.inset = Rect::new(
        LengthPercentageAuto::length(15.0),
        LengthPercentageAuto::Auto,
        LengthPercentageAuto::length(10.0),
        LengthPercentageAuto::Auto,
    );
    let child = tree.create_node(child_style);

    let root_style = Style {
        size: Size::from_lengths(300.0, 200.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();

    // Standard flow location is (0, 0), offset by (15, 10) -> (15, 10)
    assert_bounds(&tree.layout(child).unwrap(), 15.0, 10.0, 50.0, 50.0);
}

#[test]
fn test_absolute_positioning_out_of_flow() {
    let mut tree = LayoutTree::new();

    let flow_child_style = Style {
        size: Size::from_lengths(80.0, 40.0),
        ..Style::default()
    };
    let flow_child = tree.create_node(flow_child_style);

    let mut abs_child_style = Style {
        position: Position::Absolute,
        size: Size::from_lengths(50.0, 30.0),
        ..Style::default()
    };
    abs_child_style.inset = Rect::new(
        LengthPercentageAuto::Auto,
        LengthPercentageAuto::length(20.0),
        LengthPercentageAuto::length(15.0),
        LengthPercentageAuto::Auto,
    );
    let abs_child = tree.create_node(abs_child_style);

    let root_style = Style {
        size: Size::from_lengths(300.0, 200.0),
        ..Style::default()
    };
    let root = tree.create_node(root_style);
    tree.attach_child(root, flow_child).unwrap();
    tree.attach_child(root, abs_child).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    )
    .unwrap();

    // In-flow child placed at (0, 0)
    assert_bounds(&tree.layout(flow_child).unwrap(), 0.0, 0.0, 80.0, 40.0);

    // Absolute child positioned relative to parent's right edge (300 - 50 - 20 = 230, top 15)
    assert_bounds(&tree.layout(abs_child).unwrap(), 230.0, 15.0, 50.0, 30.0);
}

// ===========================================================================
// 8. Text Measurement Cache Tests
// ===========================================================================

#[test]
fn test_text_measurement_cache_behavior() {
    let mut cache = TextMeasurementCache::new();

    let avail_unconstrained = Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    let avail_constrained = Size::new(AvailableSpace::Definite(100.0), AvailableSpace::MaxContent);

    // 1. Unconstrained: natural width
    let s1 = cache.measure_text(
        "Hello World",
        16.0,
        20.0,
        Size::all(None),
        avail_unconstrained,
    );
    assert_eq!(cache.call_count(), 1);
    assert_eq!(cache.cache_hits(), 0);
    assert!(s1.width > 0.0);
    assert_eq!(s1.height, 20.0);

    // 2. Cache hit with identical constraints
    let s2 = cache.measure_text(
        "Hello World",
        16.0,
        20.0,
        Size::all(None),
        avail_unconstrained,
    );
    assert_eq!(cache.call_count(), 1); // Not incremented!
    assert_eq!(cache.cache_hits(), 1);
    assert_eq!(s1, s2);

    // 3. Constrained: multi-line wrapping expands height
    let s3 = cache.measure_text(
        "This is a longer paragraph that must wrap into multiple lines",
        16.0,
        20.0,
        Size::all(None),
        avail_constrained,
    );
    assert_eq!(cache.call_count(), 2);
    assert_eq!(s3.width, 100.0);
    assert!(s3.height > 20.0);

    // 4. Empty string collapses to 0 width while preserving font line height
    let s4 = cache.measure_text("", 16.0, 20.0, Size::all(None), avail_unconstrained);
    assert_eq!(s4.width, 0.0);
    assert_eq!(s4.height, 20.0);
}

// ===========================================================================
// 9. Numerical Invariants and Error Handling
// ===========================================================================

#[test]
fn test_numerical_invariants_and_error_handling() {
    // NaN rejection
    let style = Style {
        size: Size {
            width: Dimension::Length(f32::NAN),
            ..Size::auto()
        },
        ..Style::default()
    };
    assert!(matches!(
        style.validate(),
        Err(GuiError::InvalidNumericInput)
    ));

    // Negative dimension rejection in style
    let style_neg = Style {
        size: Size {
            width: Dimension::Length(-10.0),
            ..Size::auto()
        },
        ..Style::default()
    };
    assert!(matches!(
        style_neg.validate(),
        Err(GuiError::InvalidLayoutGeometry)
    ));

    // Infinity rejection
    let style_inf = Style {
        size: Size {
            height: Dimension::Length(f32::INFINITY),
            ..Size::auto()
        },
        ..Style::default()
    };
    assert!(matches!(
        style_inf.validate(),
        Err(GuiError::InvalidNumericInput)
    ));

    // Negative aspect ratio rejection
    let style_ratio = Style {
        aspect_ratio: Some(-1.5),
        ..Style::default()
    };
    assert!(matches!(
        style_ratio.validate(),
        Err(GuiError::InvalidNumericInput)
    ));

    // Valid negative margin is accepted
    let style_margin = Style {
        margin: Rect {
            left: LengthPercentageAuto::Length(-20.0),
            ..Rect::<LengthPercentageAuto>::zero()
        },
        ..Style::default()
    };
    assert!(style_margin.validate().is_ok());

    // Indefinite available space percentage resolution returns None
    assert_eq!(
        resolve_dimension(Dimension::Percent(0.5), AvailableSpace::MaxContent),
        None
    );
    assert_eq!(
        resolve_dimension(Dimension::Percent(0.5), AvailableSpace::MinContent),
        None
    );
    assert_eq!(
        resolve_dimension(Dimension::Percent(0.5), AvailableSpace::Definite(200.0)),
        Some(100.0)
    );
}

#[test]
fn test_max_layout_depth_limit() {
    assert_eq!(MAX_LAYOUT_DEPTH, 128);

    let mut tree = LayoutTree::new();
    let root = tree.create_node(Style::default());
    let mut current = root;

    // Create a chain of nested nodes exceeding MAX_LAYOUT_DEPTH
    for _ in 0..=MAX_LAYOUT_DEPTH {
        let child = tree.create_node(Style::default());
        tree.attach_child(current, child).unwrap();
        current = child;
    }

    let res = tree.compute_layout(
        root,
        Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
    );
    assert!(
        matches!(res, Err(GuiError::Backend(ref msg)) if msg.contains("maximum layout recursion depth exceeded")),
        "deeply nested tree exceeding MAX_LAYOUT_DEPTH must return recursion error"
    );
}
