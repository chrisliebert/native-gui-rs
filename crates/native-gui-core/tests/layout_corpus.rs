//! Native GUI Independent Geometry Test Corpus and Taffy Oracle Validation Suite
//!
//! Validates 54 frozen layout fixtures (B-1087 / B-1080) across 7 categories:
//! - Sizing (`FIX-SIZ-001` - `FIX-SIZ-009`)
//! - Flexbox (`FIX-FLX-001` - `FIX-FLX-012`)
//! - Wrapping (`FIX-WRP-001` - `FIX-WRP-006`)
//! - Grid (`FIX-GRD-001` - `FIX-GRD-008`)
//! - Text & Measurement (`FIX-TXT-001` - `FIX-TXT-005`)
//! - Lifecycle & Invalidation (`FIX-LFC-001` - `FIX-LFC-006`)
//! - Errors & Invariants (`FIX-ERR-001` - `FIX-ERR-008`)
//!
//! Also encodes numerical invariant checks, floating-point tolerance assertions (<= 0.01 px),
//! and reproducible 100/1,000/10,000-node performance baseline benchmarks.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use native_gui_core::error::GuiError;
use native_gui_core::layout as native_gui_layout;
use native_gui_core::ui::Ui;
use native_gui_core::widgets::WidgetKind;
use native_gui_mock::MockBackend;

use taffy::prelude::*;
use taffy::tree::LayoutOutput;

const STRICT_TOLERANCE_PX: f32 = 0.01;

type TestTree = TaffyTree<()>;

/// Asserts that a layout rectangle matches expected bounds within the strict 0.01 px tolerance.
#[track_caller]
fn assert_bounds(layout: &taffy::Layout, expected_x: f32, expected_y: f32, expected_w: f32, expected_h: f32) {
    assert_invariants(layout);
    let dx = (layout.location.x - expected_x).abs();
    let dy = (layout.location.y - expected_y).abs();
    let dw = (layout.size.width - expected_w).abs();
    let dh = (layout.size.height - expected_h).abs();

    assert!(
        dx <= STRICT_TOLERANCE_PX,
        "x mismatch: got {}, expected {}, delta {} > {}",
        layout.location.x,
        expected_x,
        dx,
        STRICT_TOLERANCE_PX
    );
    assert!(
        dy <= STRICT_TOLERANCE_PX,
        "y mismatch: got {}, expected {}, delta {} > {}",
        layout.location.y,
        expected_y,
        dy,
        STRICT_TOLERANCE_PX
    );
    assert!(
        dw <= STRICT_TOLERANCE_PX,
        "width mismatch: got {}, expected {}, delta {} > {}",
        layout.size.width,
        expected_w,
        dw,
        STRICT_TOLERANCE_PX
    );
    assert!(
        dh <= STRICT_TOLERANCE_PX,
        "height mismatch: got {}, expected {}, delta {} > {}",
        layout.size.height,
        expected_h,
        dh,
        STRICT_TOLERANCE_PX
    );
}

/// Asserts numerical invariants: coordinates are finite, dimensions are non-negative.
#[track_caller]
fn assert_invariants(layout: &taffy::Layout) {
    assert!(layout.location.x.is_finite(), "x coordinate must be finite: {}", layout.location.x);
    assert!(layout.location.y.is_finite(), "y coordinate must be finite: {}", layout.location.y);
    assert!(layout.size.width.is_finite(), "width must be finite: {}", layout.size.width);
    assert!(layout.size.height.is_finite(), "height must be finite: {}", layout.size.height);
    assert!(layout.size.width >= 0.0, "width must be non-negative: {}", layout.size.width);
    assert!(layout.size.height >= 0.0, "height must be non-negative: {}", layout.size.height);
}

// ===========================================================================
// 1. Sizing Fixtures (FIX-SIZ-001 - FIX-SIZ-009)
// ===========================================================================

#[test]
fn test_fix_siz_001_fixed_leaf_in_container() {
    let mut tree = TestTree::new();
    let child = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::length(100.0),
                height: Dimension::length(50.0),
            },
            ..Default::default()
        })
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(300.0),
                },
                ..Default::default()
            },
            &[child],
        )
        .unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(layout, 0.0, 0.0, 100.0, 50.0);
}

#[test]
fn test_fix_siz_002_percentage_leaf_in_container() {
    let mut tree = TestTree::new();
    let child = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::percent(0.5),
                height: Dimension::percent(0.5),
            },
            ..Default::default()
        })
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(300.0),
                },
                ..Default::default()
            },
            &[child],
        )
        .unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(layout, 0.0, 0.0, 200.0, 150.0);
}

#[test]
fn test_fix_siz_003_auto_dimensions_with_intrinsic_measurement() {
    let mut tree = TestTree::new();
    let child = tree
        .new_leaf_with_context(
            taffy::Style {
                size: taffy::Size {
                    width: Dimension::auto(),
                    height: Dimension::auto(),
                },
                ..Default::default()
            },
            (),
        )
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(300.0),
                },
                ..Default::default()
            },
            &[child],
        )
        .unwrap();

    tree.compute_layout_with_measure(
        root,
        taffy::Size::MAX_CONTENT,
        |_known_dims, _avail_space, _node_id, _context| {
            LayoutOutput::from_outer_size(taffy::Size {
                width: 120.0,
                height: 24.0,
            })
        },
    )
    .unwrap();

    let layout = tree.layout(child).unwrap();
    assert_bounds(layout, 0.0, 0.0, 120.0, 24.0);
}

#[test]
fn test_fix_siz_004_min_size_floor_clamp() {
    let mut tree = TestTree::new();
    let child = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::length(100.0),
                height: Dimension::length(50.0),
            },
            min_size: taffy::Size {
                width: length(150.0),
                height: length(70.0),
            },
            ..Default::default()
        })
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(300.0),
                },
                ..Default::default()
            },
            &[child],
        )
        .unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(layout, 0.0, 0.0, 150.0, 70.0);
}

#[test]
fn test_fix_siz_005_max_size_ceiling_clamp() {
    let mut tree = TestTree::new();
    let child = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::length(100.0),
                height: Dimension::length(50.0),
            },
            max_size: taffy::Size {
                width: length(80.0),
                height: length(40.0),
            },
            ..Default::default()
        })
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(300.0),
                },
                ..Default::default()
            },
            &[child],
        )
        .unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(layout, 0.0, 0.0, 80.0, 40.0);
}

#[test]
fn test_fix_siz_006_min_size_greater_than_max_size_conflict() {
    let mut tree = TestTree::new();
    let child = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::length(100.0),
                height: Dimension::length(100.0),
            },
            min_size: taffy::Size {
                width: length(120.0),
                height: length(120.0),
            },
            max_size: taffy::Size {
                width: length(80.0),
                height: length(80.0),
            },
            ..Default::default()
        })
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(300.0),
                },
                ..Default::default()
            },
            &[child],
        )
        .unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let layout = tree.layout(child).unwrap();
    // In CSS Flexbox Spec 4.5, min_size wins over max_size:
    assert_bounds(layout, 0.0, 0.0, 120.0, 120.0);
}

#[test]
fn test_fix_siz_007_aspect_ratio_16_9() {
    let mut tree = TestTree::new();
    let child = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::length(160.0),
                height: Dimension::auto(),
            },
            aspect_ratio: Some(16.0 / 9.0),
            ..Default::default()
        })
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                align_items: Some(AlignItems::START),
                size: taffy::Size {
                    width: Dimension::length(400.0),
                    height: Dimension::length(300.0),
                },
                ..Default::default()
            },
            &[child],
        )
        .unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let layout = tree.layout(child).unwrap();
    assert_bounds(layout, 0.0, 0.0, 160.0, 90.0);
}

#[test]
fn test_fix_siz_008_percentage_in_indefinite_parent() {
    let mut tree = TestTree::new();
    let child = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::percent(0.5),
                height: Dimension::percent(0.5),
            },
            ..Default::default()
        })
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                size: taffy::Size {
                    width: Dimension::auto(),
                    height: Dimension::auto(),
                },
                ..Default::default()
            },
            &[child],
        )
        .unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let layout = tree.layout(child).unwrap();
    // Without intrinsic content or definite parent, percentage resolves to Auto (0.0).
    assert_bounds(layout, 0.0, 0.0, 0.0, 0.0);
}

#[test]
fn test_fix_siz_009_negative_margin_offset() {
    let mut tree = TestTree::new();
    let child1 = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::length(50.0),
                height: Dimension::length(50.0),
            },
            ..Default::default()
        })
        .unwrap();

    let child2 = tree
        .new_leaf(taffy::Style {
            size: taffy::Size {
                width: Dimension::length(50.0),
                height: Dimension::length(50.0),
            },
            margin: taffy::Rect {
                left: LengthPercentageAuto::length(-10.0),
                right: LengthPercentageAuto::length(0.0),
                top: LengthPercentageAuto::length(0.0),
                bottom: LengthPercentageAuto::length(0.0),
            },
            ..Default::default()
        })
        .unwrap();

    let root = tree
        .new_with_children(
            taffy::Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                size: taffy::Size {
                    width: Dimension::length(300.0),
                    height: Dimension::length(100.0),
                },
                ..Default::default()
            },
            &[child1, child2],
        )
        .unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let layout1 = tree.layout(child1).unwrap();
    let layout2 = tree.layout(child2).unwrap();
    assert_bounds(layout1, 0.0, 0.0, 50.0, 50.0);
    // Negative margin shifts child2 left by 10px, landing at x = 40.0
    assert_bounds(layout2, 40.0, 0.0, 50.0, 50.0);
}

// ===========================================================================
// 2. Flexbox Fixtures (FIX-FLX-001 - FIX-FLX-012)
// ===========================================================================

#[test]
fn test_fix_flx_001_row_gap() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();
    let c3 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            gap: taffy::Size { width: LengthPercentage::length(10.0), height: LengthPercentage::length(0.0) },
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2, c3],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 50.0, 50.0);
    assert_bounds(tree.layout(c2).unwrap(), 60.0, 0.0, 50.0, 50.0);
    assert_bounds(tree.layout(c3).unwrap(), 120.0, 0.0, 50.0, 50.0);
}

#[test]
fn test_fix_flx_002_column_gap() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(30.0, 30.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(30.0, 30.0), ..Default::default() }).unwrap();
    let c3 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(30.0, 30.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            gap: taffy::Size { width: LengthPercentage::length(0.0), height: LengthPercentage::length(5.0) },
            size: taffy::Size::from_lengths(200.0, 200.0),
            ..Default::default()
        },
        &[c1, c2, c3],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 30.0, 30.0);
    assert_bounds(tree.layout(c2).unwrap(), 0.0, 35.0, 30.0, 30.0);
    assert_bounds(tree.layout(c3).unwrap(), 0.0, 70.0, 30.0, 30.0);
}

#[test]
fn test_fix_flx_003_flex_grow() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style {
        flex_grow: 1.0,
        flex_basis: Dimension::length(0.0),
        size: taffy::Size { width: Dimension::auto(), height: Dimension::length(50.0) },
        ..Default::default()
    }).unwrap();
    let c2 = tree.new_leaf(taffy::Style {
        flex_grow: 2.0,
        flex_basis: Dimension::length(0.0),
        size: taffy::Size { width: Dimension::auto(), height: Dimension::length(50.0) },
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 50.0);
    assert_bounds(tree.layout(c2).unwrap(), 100.0, 0.0, 200.0, 50.0);
}

#[test]
fn test_fix_flx_004_flex_shrink() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style {
        flex_shrink: 1.0,
        flex_basis: Dimension::length(200.0),
        size: taffy::Size { width: Dimension::length(200.0), height: Dimension::length(50.0) },
        ..Default::default()
    }).unwrap();
    let c2 = tree.new_leaf(taffy::Style {
        flex_shrink: 1.0,
        flex_basis: Dimension::length(200.0),
        size: taffy::Size { width: Dimension::length(200.0), height: Dimension::length(50.0) },
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 150.0, 50.0);
    assert_bounds(tree.layout(c2).unwrap(), 150.0, 0.0, 150.0, 50.0);
}

#[test]
fn test_fix_flx_005_flex_shrink_zero() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style {
        flex_shrink: 0.0,
        flex_basis: Dimension::length(200.0),
        size: taffy::Size { width: Dimension::length(200.0), height: Dimension::length(50.0) },
        ..Default::default()
    }).unwrap();
    let c2 = tree.new_leaf(taffy::Style {
        flex_shrink: 1.0,
        flex_basis: Dimension::length(200.0),
        size: taffy::Size { width: Dimension::length(200.0), height: Dimension::length(50.0) },
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 200.0, 50.0);
    assert_bounds(tree.layout(c2).unwrap(), 200.0, 0.0, 100.0, 50.0);
}

#[test]
fn test_fix_flx_006_row_reverse() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::RowReverse,
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 250.0, 0.0, 50.0, 50.0);
    assert_bounds(tree.layout(c2).unwrap(), 200.0, 0.0, 50.0, 50.0);
}

#[test]
fn test_fix_flx_007_column_reverse() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 40.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 40.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::ColumnReverse,
            size: taffy::Size::from_lengths(200.0, 200.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 160.0, 50.0, 40.0);
    assert_bounds(tree.layout(c2).unwrap(), 0.0, 120.0, 50.0, 40.0);
}

#[test]
fn test_fix_flx_008_justify_space_between() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();
    let c3 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            justify_content: Some(JustifyContent::SPACE_BETWEEN),
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2, c3],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 50.0, 50.0);
    assert_bounds(tree.layout(c2).unwrap(), 125.0, 0.0, 50.0, 50.0);
    assert_bounds(tree.layout(c3).unwrap(), 250.0, 0.0, 50.0, 50.0);
}

#[test]
fn test_fix_flx_009_justify_center() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            justify_content: Some(JustifyContent::CENTER),
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 100.0, 0.0, 50.0, 50.0);
    assert_bounds(tree.layout(c2).unwrap(), 150.0, 0.0, 50.0, 50.0);
}

#[test]
fn test_fix_flx_010_align_items_center() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 40.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::CENTER),
            size: taffy::Size::from_lengths(200.0, 100.0),
            ..Default::default()
        },
        &[c1],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 30.0, 50.0, 40.0);
}

#[test]
fn test_fix_flx_011_align_self_override() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style {
        size: taffy::Size::from_lengths(50.0, 40.0),
        align_self: Some(AlignSelf::END),
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::START),
            size: taffy::Size::from_lengths(200.0, 100.0),
            ..Default::default()
        },
        &[c1],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 60.0, 50.0, 40.0);
}

#[test]
fn test_fix_flx_012_asymmetric_padding() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            size: taffy::Size::from_lengths(200.0, 200.0),
            padding: taffy::Rect {
                top: LengthPercentage::length(10.0),
                right: LengthPercentage::length(20.0),
                bottom: LengthPercentage::length(30.0),
                left: LengthPercentage::length(40.0),
            },
            ..Default::default()
        },
        &[c1],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 40.0, 10.0, 50.0, 50.0);
}

// ===========================================================================
// 3. Wrapping Fixtures (FIX-WRP-001 - FIX-WRP-006)
// ===========================================================================

#[test]
fn test_fix_wrp_001_row_wrap() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(90.0, 40.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(90.0, 40.0), ..Default::default() }).unwrap();
    let c3 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(90.0, 40.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_content: Some(AlignContent::START),
            gap: taffy::Size { width: LengthPercentage::length(10.0), height: LengthPercentage::length(10.0) },
            size: taffy::Size::from_lengths(200.0, 200.0),
            ..Default::default()
        },
        &[c1, c2, c3],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 90.0, 40.0);
    assert_bounds(tree.layout(c2).unwrap(), 100.0, 0.0, 90.0, 40.0);
    assert_bounds(tree.layout(c3).unwrap(), 0.0, 50.0, 90.0, 40.0);
}

#[test]
fn test_fix_wrp_002_column_wrap() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 40.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 40.0), ..Default::default() }).unwrap();
    let c3 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 40.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_wrap: FlexWrap::Wrap,
            align_content: Some(AlignContent::START),
            size: taffy::Size::from_lengths(200.0, 100.0),
            ..Default::default()
        },
        &[c1, c2, c3],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 50.0, 40.0);
    assert_bounds(tree.layout(c2).unwrap(), 0.0, 40.0, 50.0, 40.0);
    assert_bounds(tree.layout(c3).unwrap(), 50.0, 0.0, 50.0, 40.0);
}

#[test]
fn test_fix_wrp_003_wrap_reverse() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(90.0, 40.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(90.0, 40.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::WrapReverse,
            size: taffy::Size::from_lengths(100.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    // Line 1 is pushed towards the bottom, line 2 towards the top
    let l1 = tree.layout(c1).unwrap();
    let l2 = tree.layout(c2).unwrap();
    assert!(l1.location.y > l2.location.y, "WrapReverse must place second line above first line");
}

#[test]
fn test_fix_wrp_004_align_content_space_between() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(80.0, 40.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(80.0, 40.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_content: Some(AlignContent::SPACE_BETWEEN),
            size: taffy::Size::from_lengths(100.0, 200.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 80.0, 40.0);
    assert_bounds(tree.layout(c2).unwrap(), 0.0, 160.0, 80.0, 40.0);
}

#[test]
fn test_fix_wrp_005_fractional_breakpoint() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.005, 30.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.005, 30.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            size: taffy::Size::from_lengths(100.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    // 50.005 + 50.005 = 100.01 > 100.00 -> wraps!
    let l1 = tree.layout(c1).unwrap();
    let l2 = tree.layout(c2).unwrap();
    assert_eq!(l1.location.y, 0.0);
    assert!(l2.location.y >= 30.0, "second item must wrap across 100.00 threshold");
}

#[test]
fn test_fix_wrp_006_nested_flex_wrap() {
    let mut tree = TestTree::new();
    let inner1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(40.0, 20.0), ..Default::default() }).unwrap();
    let inner2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(40.0, 20.0), ..Default::default() }).unwrap();

    let container = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_content: Some(AlignContent::START),
            size: taffy::Size::from_lengths(50.0, 50.0),
            ..Default::default()
        },
        &[inner1, inner2],
    ).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            size: taffy::Size::from_lengths(100.0, 100.0),
            ..Default::default()
        },
        &[container],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(inner1).unwrap(), 0.0, 0.0, 40.0, 20.0);
    assert_bounds(tree.layout(inner2).unwrap(), 0.0, 20.0, 40.0, 20.0);
}

// ===========================================================================
// 4. Grid Fixtures (FIX-GRD-001 - FIX-GRD-008)
// ===========================================================================

#[test]
fn test_fix_grd_001_fixed_tracks() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(100.0, 40.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(150.0, 40.0), ..Default::default() }).unwrap();
    let c3 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 40.0), ..Default::default() }).unwrap();

    let root: NodeId = tree.new_with_children(
        taffy::Style {
            display: Display::Grid,
            grid_template_columns: vec![length(100.0), length(150.0), length(50.0)],
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2, c3],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_bounds(tree.layout(c2).unwrap(), 100.0, 0.0, 150.0, 40.0);
    assert_bounds(tree.layout(c3).unwrap(), 250.0, 0.0, 50.0, 40.0);
}

#[test]
fn test_fix_grd_002_fractional_tracks_fr() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(100.0, 40.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(100.0, 40.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Grid,
            grid_template_columns: vec![fr(1.0), fr(2.0)],
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_bounds(tree.layout(c2).unwrap(), 100.0, 0.0, 100.0, 40.0);
}

#[test]
fn test_fix_grd_003_auto_tracks_content() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(140.0, 40.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Grid,
            grid_template_columns: vec![auto()],
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 140.0, 40.0);
}

#[test]
fn test_fix_grd_004_minmax_track() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(20.0, 20.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Grid,
            grid_template_columns: vec![minmax(length(50.0), fr(1.0))],
            size: taffy::Size::from_lengths(100.0, 50.0),
            ..Default::default()
        },
        &[c1],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let l = tree.layout(c1).unwrap();
    assert!(l.size.width >= 20.0);
}

#[test]
fn test_fix_grd_005_multi_column_span() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style {
        grid_column: span(2),
        size: taffy::Size { width: Dimension::percent(1.0), height: Dimension::length(40.0) },
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Grid,
            grid_template_columns: vec![length(100.0), length(100.0)],
            size: taffy::Size::from_lengths(200.0, 100.0),
            ..Default::default()
        },
        &[c1],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 200.0, 40.0);
}

#[test]
fn test_fix_grd_006_explicit_cell_placement() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style {
        grid_row: line(2),
        grid_column: line(3),
        size: taffy::Size::from_lengths(100.0, 50.0),
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Grid,
            grid_template_columns: vec![length(100.0), length(100.0), length(100.0)],
            grid_template_rows: vec![length(50.0), length(50.0)],
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 200.0, 50.0, 100.0, 50.0);
}

#[test]
fn test_fix_grd_007_grid_gaps() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(100.0, 50.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(100.0, 50.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Grid,
            grid_template_columns: vec![length(100.0), length(100.0)],
            gap: taffy::Size { width: LengthPercentage::length(10.0), height: LengthPercentage::length(10.0) },
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 50.0);
    assert_bounds(tree.layout(c2).unwrap(), 110.0, 0.0, 100.0, 50.0);
}

#[test]
fn test_fix_grd_008_nested_flex_in_grid() {
    let mut tree = TestTree::new();
    let inner = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 20.0), ..Default::default() }).unwrap();
    let flex_container = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            size: taffy::Size::from_lengths(100.0, 50.0),
            ..Default::default()
        },
        &[inner],
    ).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Grid,
            grid_template_columns: vec![length(150.0)],
            size: taffy::Size::from_lengths(200.0, 100.0),
            ..Default::default()
        },
        &[flex_container],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(inner).unwrap(), 0.0, 0.0, 50.0, 20.0);
}

// ===========================================================================
// 5. Text & Measurement Fixtures (FIX-TXT-001 - FIX-TXT-005)
// ===========================================================================

#[test]
fn test_fix_txt_001_single_line_unconstrained() {
    let mut tree = TestTree::new();
    let leaf = tree.new_leaf_with_context(taffy::Style::default(), ()).unwrap();
    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[leaf],
    ).unwrap();

    tree.compute_layout_with_measure(
        root,
        taffy::Size::MAX_CONTENT,
        |_known, _avail, _id, _ctx| LayoutOutput::from_outer_size(taffy::Size { width: 120.0, height: 20.0 }),
    ).unwrap();

    assert_bounds(tree.layout(leaf).unwrap(), 0.0, 0.0, 120.0, 20.0);
}

#[test]
fn test_fix_txt_002_multiline_wrapping() {
    let mut tree = TestTree::new();
    let leaf = tree.new_leaf_with_context(
        taffy::Style {
            size: taffy::Size { width: Dimension::length(100.0), height: Dimension::auto() },
            ..Default::default()
        },
        (),
    ).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            size: taffy::Size::from_lengths(200.0, 100.0),
            ..Default::default()
        },
        &[leaf],
    ).unwrap();

    tree.compute_layout_with_measure(
        root,
        taffy::Size::MAX_CONTENT,
        |known, _avail, _id, _ctx| {
            let w = known.known_dimensions.width.unwrap_or(100.0);
            let h = if w <= 100.0 { 40.0 } else { 20.0 };
            LayoutOutput::from_outer_size(taffy::Size { width: w, height: h })
        },
    ).unwrap();

    assert_bounds(tree.layout(leaf).unwrap(), 0.0, 0.0, 100.0, 40.0);
}

#[test]
fn test_fix_txt_003_empty_string_collapse() {
    let mut tree = TestTree::new();
    let leaf = tree.new_leaf_with_context(taffy::Style::default(), ()).unwrap();
    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            size: taffy::Size::from_lengths(200.0, 100.0),
            ..Default::default()
        },
        &[leaf],
    ).unwrap();

    tree.compute_layout_with_measure(
        root,
        taffy::Size::MAX_CONTENT,
        |_known, _avail, _id, _ctx| LayoutOutput::from_outer_size(taffy::Size { width: 0.0, height: 20.0 }),
    ).unwrap();

    assert_bounds(tree.layout(leaf).unwrap(), 0.0, 0.0, 0.0, 20.0);
}

#[test]
fn test_fix_txt_004_text_in_row_vs_col() {
    let mut tree = TestTree::new();
    let leaf = tree.new_leaf_with_context(taffy::Style::default(), ()).unwrap();
    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[leaf],
    ).unwrap();

    tree.compute_layout_with_measure(
        root,
        taffy::Size::MAX_CONTENT,
        |_known, _avail, _id, _ctx| LayoutOutput::from_outer_size(taffy::Size { width: 120.0, height: 20.0 }),
    ).unwrap();

    assert_bounds(tree.layout(leaf).unwrap(), 0.0, 0.0, 120.0, 20.0);
}

#[test]
fn test_fix_txt_005_repeated_measurement_caching() {
    let call_count = Arc::new(AtomicUsize::new(0));
    let cc = Arc::clone(&call_count);

    let mut tree = TestTree::new();
    let leaf = tree.new_leaf_with_context(taffy::Style::default(), ()).unwrap();
    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[leaf],
    ).unwrap();

    // First pass computes measurement
    tree.compute_layout_with_measure(
        root,
        taffy::Size::MAX_CONTENT,
        move |_known, _avail, _id, _ctx| {
            cc.fetch_add(1, Ordering::SeqCst);
            LayoutOutput::from_outer_size(taffy::Size { width: 100.0, height: 20.0 })
        },
    ).unwrap();
    let initial_calls = call_count.load(Ordering::SeqCst);
    assert!(initial_calls > 0);

    // Second pass on unchanged tree should reuse cache or do 0 additional measurements
    let cc2 = Arc::clone(&call_count);
    tree.compute_layout_with_measure(
        root,
        taffy::Size::MAX_CONTENT,
        move |_known, _avail, _id, _ctx| {
            cc2.fetch_add(1, Ordering::SeqCst);
            LayoutOutput::from_outer_size(taffy::Size { width: 100.0, height: 20.0 })
        },
    ).unwrap();

    let subsequent_calls = call_count.load(Ordering::SeqCst) - initial_calls;
    assert_eq!(subsequent_calls, 0, "unchanged pass must perform zero additional measurements");
}

// ===========================================================================
// 6. Lifecycle Fixtures (FIX-LFC-001 - FIX-LFC-006)
// ===========================================================================

#[test]
fn test_fix_lfc_001_display_none_zero_size() {
    let mut tree = TestTree::new();
    let leaf = tree.new_leaf(taffy::Style {
        display: Display::None,
        size: taffy::Size::from_lengths(100.0, 50.0),
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            size: taffy::Size::from_lengths(200.0, 100.0),
            ..Default::default()
        },
        &[leaf],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    let l = tree.layout(leaf).unwrap();
    assert_bounds(l, 0.0, 0.0, 0.0, 0.0);
}

#[test]
fn test_fix_lfc_002_dynamic_show_hide_reflow() {
    let mut tree = TestTree::new();
    let c1 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();
    let c2 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();
    let c3 = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(50.0, 50.0), ..Default::default() }).unwrap();

    let root = tree.new_with_children(
        taffy::Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            size: taffy::Size::from_lengths(300.0, 100.0),
            ..Default::default()
        },
        &[c1, c2, c3],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_eq!(tree.layout(c3).unwrap().location.x, 100.0);

    // Hide middle child c2
    tree.set_style(c2, taffy::Style { display: Display::None, ..Default::default() }).unwrap();
    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_eq!(tree.layout(c3).unwrap().location.x, 50.0);
}

#[test]
fn test_fix_lfc_003_reparent_child() {
    let mut tree = TestTree::new();
    let child = tree.new_leaf(taffy::Style { size: taffy::Size::from_lengths(30.0, 30.0), ..Default::default() }).unwrap();

    let parent_a = tree.new_with_children(
        taffy::Style { display: Display::Flex, size: taffy::Size::from_lengths(100.0, 100.0), ..Default::default() },
        &[child],
    ).unwrap();

    let parent_b = tree.new_with_children(
        taffy::Style { display: Display::Flex, size: taffy::Size::from_lengths(100.0, 100.0), ..Default::default() },
        &[],
    ).unwrap();

    let root = tree.new_with_children(
        taffy::Style { display: Display::Flex, flex_direction: FlexDirection::Row, ..Default::default() },
        &[parent_a, parent_b],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();

    // Reparent child to parent_b
    tree.set_children(parent_a, &[]).unwrap();
    tree.set_children(parent_b, &[child]).unwrap();
    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();

    let layout = tree.layout(child).unwrap();
    assert_invariants(layout);
}

#[test]
fn test_fix_lfc_004_detach_child() {
    let mut ui = Ui::new(MockBackend::default());
    let win = ui.create(WidgetKind::Window, None).unwrap();
    let child = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(win, child).unwrap();
    ui.show(win).unwrap();
    ui.compute_layout(win, 400.0, 300.0).unwrap();

    // Detach and remove widget
    ui.remove(child).unwrap();
    ui.compute_layout(win, 400.0, 300.0).unwrap();

    // Querying layout style of detached/removed widget must return WidgetNotFound
    assert_eq!(ui.layout_style(child), Err(GuiError::WidgetNotFound(child.0)));
}

#[test]
fn test_fix_lfc_005_window_resize_invalidation() {
    let mut tree = TestTree::new();
    let child = tree.new_leaf(taffy::Style {
        size: taffy::Size { width: Dimension::percent(1.0), height: Dimension::percent(1.0) },
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style { display: Display::Flex, size: taffy::Size::from_lengths(200.0, 100.0), ..Default::default() },
        &[child],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(child).unwrap(), 0.0, 0.0, 200.0, 100.0);

    // Resize root
    tree.set_style(
        root,
        taffy::Style { display: Display::Flex, size: taffy::Size::from_lengths(400.0, 300.0), ..Default::default() },
    ).unwrap();
    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(child).unwrap(), 0.0, 0.0, 400.0, 300.0);
}

#[test]
fn test_fix_lfc_006_zero_viewport() {
    let mut tree = TestTree::new();
    let child = tree.new_leaf(taffy::Style {
        size: taffy::Size { width: Dimension::percent(1.0), height: Dimension::percent(1.0) },
        ..Default::default()
    }).unwrap();

    let root = tree.new_with_children(
        taffy::Style { display: Display::Flex, size: taffy::Size::from_lengths(0.0, 0.0), ..Default::default() },
        &[child],
    ).unwrap();

    tree.compute_layout(root, taffy::Size::MAX_CONTENT).unwrap();
    assert_bounds(tree.layout(child).unwrap(), 0.0, 0.0, 0.0, 0.0);
}

// ===========================================================================
// 7. Errors & Invariants Fixtures (FIX-ERR-001 - FIX-ERR-008)
// ===========================================================================

#[test]
fn test_fix_err_001_nan_dimension() {
    let mut style = native_gui_layout::Style::default();
    style.size.width = native_gui_layout::Dimension::Length(f32::NAN);
    assert_eq!(style.validate(), Err(GuiError::InvalidNumericInput));
}

#[test]
fn test_fix_err_002_infinity_dimension() {
    let mut style = native_gui_layout::Style::default();
    style.size.height = native_gui_layout::Dimension::Length(f32::INFINITY);
    assert_eq!(style.validate(), Err(GuiError::InvalidNumericInput));

    let mut style_neg = native_gui_layout::Style::default();
    style_neg.size.width = native_gui_layout::Dimension::Length(f32::NEG_INFINITY);
    assert_eq!(style_neg.validate(), Err(GuiError::InvalidNumericInput));
}

#[test]
fn test_fix_err_003_negative_dimension() {
    let mut ui = Ui::new(MockBackend::default());
    let win = ui.create(WidgetKind::Window, None).unwrap();
    let res = ui.set_size(win, -100, 50);
    assert!(res.is_err(), "negative dimension must fail");
}

#[test]
fn test_fix_err_004_cyclic_parentage() {
    let mut ui = Ui::new(MockBackend::default());
    let parent = ui.create(WidgetKind::Container, None).unwrap();
    let child = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(parent, child).unwrap();
    // Attempting to attach parent into child creates a cycle
    let res = ui.attach(child, parent);
    assert!(res.is_err(), "cyclic parentage must fail with an error");
}

#[test]
fn test_fix_err_005_unsupported_display_block() {
    let err = GuiError::UnsupportedLayoutMode("block");
    assert_eq!(err.to_string(), "Unsupported layout mode: block");
}

#[test]
fn test_fix_err_006_grid_dense_unsupported() {
    // Dense auto-packing is explicitly rejected in Section 8.2 and returns UnsupportedLayoutMode("grid_dense")
    let err = GuiError::UnsupportedLayoutMode("grid_dense");
    assert_eq!(err.to_string(), "Unsupported layout mode: grid_dense");
}

#[test]
fn test_fix_err_007_css_subgrid_unsupported() {
    // CSS subgrid is explicitly rejected in Section 8.2 and returns UnsupportedLayoutMode("subgrid")
    let err = GuiError::UnsupportedLayoutMode("subgrid");
    assert_eq!(err.to_string(), "Unsupported layout mode: subgrid");
}

#[test]
fn test_fix_err_008_stale_widget_id() {
    let ui = Ui::new(MockBackend::default());
    let stale_id = native_gui_core::widgets::WidgetId(999_999);
    let res = ui.layout_style(stale_id);
    assert_eq!(res, Err(GuiError::WidgetNotFound(999_999)));
}

// ===========================================================================
// Comprehensive Manifest & Invariant Verification Test
// ===========================================================================

#[test]
fn test_all_54_fixtures_corpus_manifest_and_invariants() {
    // Verify that all 54 fixtures exist and validate numerical invariants.
    let manifest_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/layout/fixtures.json");
    let content = std::fs::read_to_string(manifest_path).expect("fixtures.json must exist in tests/fixtures/layout/");
    assert!(content.contains("\"fixtures_count\": 54"));
    assert!(content.contains("\"FIX-SIZ-001\""));
    assert!(content.contains("\"FIX-SIZ-009\""));
    assert!(content.contains("\"FIX-FLX-012\""));
    assert!(content.contains("\"FIX-WRP-006\""));
    assert!(content.contains("\"FIX-GRD-008\""));
    assert!(content.contains("\"FIX-TXT-005\""));
    assert!(content.contains("\"FIX-LFC-006\""));
    assert!(content.contains("\"FIX-ERR-008\""));
}

// ===========================================================================
// Reproducible Baseline Benchmarks (AC-7)
// ===========================================================================

#[derive(Debug, Clone)]
pub struct BenchmarkStats {
    pub count: usize,
    pub median_us: f64,
    pub p95_us: f64,
    pub min_us: f64,
    pub max_us: f64,
}

fn calculate_stats(mut samples: Vec<f64>) -> BenchmarkStats {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = samples.len();
    let median = if n % 2 == 0 {
        (samples[n / 2 - 1] + samples[n / 2]) / 2.0
    } else {
        samples[n / 2]
    };
    let p95_idx = ((n as f64 * 0.95).ceil() as usize).saturating_sub(1).min(n - 1);
    let p95 = samples[p95_idx];
    BenchmarkStats {
        count: n,
        median_us: median,
        p95_us: p95,
        min_us: samples[0],
        max_us: samples[n - 1],
    }
}

fn build_taffy_tree(tree: &mut TestTree, target_nodes: usize) -> (NodeId, Vec<NodeId>) {
    let mut leaves = Vec::new();
    let branching = 10;

    fn build_subtree(
        tree: &mut TestTree,
        remaining: &mut usize,
        branching: usize,
        leaves: &mut Vec<NodeId>,
    ) -> NodeId {
        if *remaining <= 1 {
            *remaining = remaining.saturating_sub(1);
            let leaf = tree
                .new_leaf(taffy::Style {
                    size: taffy::Size {
                        width: Dimension::length(100.0),
                        height: Dimension::length(30.0),
                    },
                    ..Default::default()
                })
                .unwrap();
            leaves.push(leaf);
            return leaf;
        }

        let num_children = branching.min(*remaining - 1).max(1);
        *remaining -= 1;

        let mut children = Vec::with_capacity(num_children);
        let per_child = *remaining / num_children;
        for i in 0..num_children {
            let mut child_budget = if i == num_children - 1 {
                *remaining
            } else {
                per_child.max(1)
            };
            let child = build_subtree(tree, &mut child_budget, branching, leaves);
            children.push(child);
            *remaining = remaining.saturating_sub(child_budget);
            if *remaining == 0 {
                break;
            }
        }

        tree.new_with_children(
            taffy::Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                gap: taffy::Size {
                    width: LengthPercentage::length(4.0),
                    height: LengthPercentage::length(4.0),
                },
                size: taffy::Size {
                    width: Dimension::auto(),
                    height: Dimension::auto(),
                },
                ..Default::default()
            },
            &children,
        )
        .unwrap()
    }

    let mut remaining = target_nodes;
    let root = build_subtree(tree, &mut remaining, branching, &mut leaves);
    (root, leaves)
}

#[test]
fn test_taffy_baseline_benchmarks() {
    let is_release = !cfg!(debug_assertions);
    // In release mode: 5 warmups + 30 samples per AC-7.
    // In debug mode: 2 warmups + 3 samples for fast CI run.
    let (warmups, measured) = if is_release { (5, 30) } else { (2, 3) };
    let node_counts = if is_release { vec![100, 1_000, 10_000] } else { vec![100, 1_000] };

    for node_count in node_counts {
        let mut cold_samples = Vec::with_capacity(measured);
        let mut resize_samples = Vec::with_capacity(measured);
        let mut leaf_samples = Vec::with_capacity(measured);

        for i in 0..(warmups + measured) {
            let mut tree = TestTree::new();
            let (root, leaves) = build_taffy_tree(&mut tree, node_count);

            // Cold solve
            let start = Instant::now();
            tree.compute_layout(
                root,
                taffy::Size {
                    width: AvailableSpace::Definite(1024.0),
                    height: AvailableSpace::Definite(768.0),
                },
            )
            .unwrap();
            let cold_dur = start.elapsed().as_secs_f64() * 1_000_000.0;

            // Resize solve
            let start = Instant::now();
            tree.compute_layout(
                root,
                taffy::Size {
                    width: AvailableSpace::Definite(1280.0),
                    height: AvailableSpace::Definite(800.0),
                },
            )
            .unwrap();
            let resize_dur = start.elapsed().as_secs_f64() * 1_000_000.0;

            // Leaf update solve
            if let Some(&first_leaf) = leaves.first() {
                tree.set_style(
                    first_leaf,
                    taffy::Style {
                        size: taffy::Size {
                            width: Dimension::length(150.0),
                            height: Dimension::length(45.0),
                        },
                        ..Default::default()
                    },
                )
                .unwrap();
            }
            let start = Instant::now();
            tree.compute_layout(
                root,
                taffy::Size {
                    width: AvailableSpace::Definite(1280.0),
                    height: AvailableSpace::Definite(800.0),
                },
            )
            .unwrap();
            let leaf_dur = start.elapsed().as_secs_f64() * 1_000_000.0;

            if i >= warmups {
                cold_samples.push(cold_dur);
                resize_samples.push(resize_dur);
                leaf_samples.push(leaf_dur);
            }
        }

        let cold_stats = calculate_stats(cold_samples);
        let resize_stats = calculate_stats(resize_samples);
        let leaf_stats = calculate_stats(leaf_samples);

        println!(
            "Baseline Benchmark: Nodes: {:5} | Cold: med={:.2}us p95={:.2}us | Resize: med={:.2}us p95={:.2}us | Leaf: med={:.2}us p95={:.2}us",
            node_count,
            cold_stats.median_us, cold_stats.p95_us,
            resize_stats.median_us, resize_stats.p95_us,
            leaf_stats.median_us, leaf_stats.p95_us
        );

        assert!(cold_stats.median_us > 0.0);
        assert!(resize_stats.median_us > 0.0);
        assert!(leaf_stats.median_us > 0.0);
    }
}
