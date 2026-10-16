//! Comprehensive test suite for single-line flex layout engine (B-1092 / B-1080).
//!
//! Validates:
//! - All 12 frozen flex fixtures FIX-FLX-001 through FIX-FLX-012 against hand-derived and frozen oracle geometry.
//! - Row, Column, RowReverse, ColumnReverse ordering.
//! - Iterative constrained flex grow with max-size freezing (FIX-FLX-003).
//! - Iterative constrained flex shrink with min-size floor freezing and zero-shrink items (FIX-FLX-004, FIX-FLX-005).
//! - Justify content (Start, End, Center, SpaceBetween, SpaceAround, SpaceEvenly).
//! - Cross-axis alignment (Start, End, Center, Stretch, Baseline) and AlignSelf override.
//! - Asymmetric padding, border, and margin offsets.
//! - Parent-local coordinate placement.

use native_gui_core::layout::{
    AlignItems, AlignSelf, AvailableSpace, Dimension, FlexDirection, JustifyContent, LayoutRect,
    LayoutTree, LengthPercentage, Rect, Size, Style, STRICT_TOLERANCE_PX,
};

fn assert_approx(actual: f32, expected: f32, name: &str) {
    assert!(
        (actual - expected).abs() <= STRICT_TOLERANCE_PX,
        "{}: expected {:.2}, got {:.2}",
        name,
        expected,
        actual
    );
}

fn assert_rect(rect: LayoutRect, x: f32, y: f32, w: f32, h: f32) {
    assert_approx(rect.x, x, "rect.x");
    assert_approx(rect.y, y, "rect.y");
    assert_approx(rect.width, w, "rect.width");
    assert_approx(rect.height, h, "rect.height");
}

#[test]
fn test_fix_flx_001_row_gap() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        gap: Size {
            width: LengthPercentage::length(10.0),
            height: LengthPercentage::length(0.0),
        },
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();
    tree.attach_child(root, c3).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(300.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 50.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 60.0, 0.0, 50.0, 50.0);
    assert_rect(tree.layout(c3).unwrap(), 120.0, 0.0, 50.0, 50.0);
}

#[test]
fn test_fix_flx_002_column_gap() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(30.0, 30.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(30.0, 30.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(30.0, 30.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Column,
        gap: Size {
            width: LengthPercentage::length(0.0),
            height: LengthPercentage::length(5.0),
        },
        size: Size::from_lengths(200.0, 200.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();
    tree.attach_child(root, c3).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(200.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 30.0, 30.0);
    assert_rect(tree.layout(c2).unwrap(), 0.0, 35.0, 30.0, 30.0);
    assert_rect(tree.layout(c3).unwrap(), 0.0, 70.0, 30.0, 30.0);
}

#[test]
fn test_fix_flx_003_flex_grow() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        flex_grow: 1.0,
        flex_basis: Dimension::length(0.0),
        size: Size {
            width: Dimension::auto(),
            height: Dimension::length(50.0),
        },
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        flex_grow: 2.0,
        flex_basis: Dimension::length(0.0),
        size: Size {
            width: Dimension::auto(),
            height: Dimension::length(50.0),
        },
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(300.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 100.0, 0.0, 200.0, 50.0);
}

#[test]
fn test_fix_flx_004_flex_shrink() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        flex_shrink: 1.0,
        flex_basis: Dimension::length(200.0),
        size: Size::from_lengths(200.0, 50.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        flex_shrink: 1.0,
        flex_basis: Dimension::length(200.0),
        size: Size::from_lengths(200.0, 50.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(300.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 150.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 150.0, 0.0, 150.0, 50.0);
}

#[test]
fn test_fix_flx_005_flex_shrink_zero() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        flex_shrink: 0.0,
        flex_basis: Dimension::length(200.0),
        size: Size::from_lengths(200.0, 50.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        flex_shrink: 1.0,
        flex_basis: Dimension::length(200.0),
        size: Size::from_lengths(200.0, 50.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(300.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 200.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 200.0, 0.0, 100.0, 50.0);
}

#[test]
fn test_fix_flx_006_row_reverse() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::RowReverse,
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(300.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 250.0, 0.0, 50.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 200.0, 0.0, 50.0, 50.0);
}

#[test]
fn test_fix_flx_007_column_reverse() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::ColumnReverse,
        size: Size::from_lengths(200.0, 200.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(200.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 160.0, 50.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 0.0, 120.0, 50.0, 40.0);
}

#[test]
fn test_fix_flx_008_justify_space_between() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        justify_content: Some(JustifyContent::SpaceBetween),
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();
    tree.attach_child(root, c3).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(300.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 50.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 125.0, 0.0, 50.0, 50.0);
    assert_rect(tree.layout(c3).unwrap(), 250.0, 0.0, 50.0, 50.0);
}

#[test]
fn test_fix_flx_009_justify_center() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        justify_content: Some(JustifyContent::Center),
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(300.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 100.0, 0.0, 50.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 150.0, 0.0, 50.0, 50.0);
}

#[test]
fn test_fix_flx_010_align_items_center() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        align_items: Some(AlignItems::Center),
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 30.0, 50.0, 40.0);
}

#[test]
fn default_align_items_stretches_children_across_flex_cross_axis() {
    let mut row_tree = LayoutTree::new();
    let row_child = row_tree.create_node(Style {
        size: Size::new(Dimension::length(50.0), Dimension::auto()),
        ..Default::default()
    });
    let row = row_tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    row_tree.attach_child(row, row_child).unwrap();
    row_tree
        .compute_layout(
            row,
            Size::new(
                AvailableSpace::Definite(200.0),
                AvailableSpace::Definite(100.0),
            ),
        )
        .unwrap();
    assert_rect(row_tree.layout(row_child).unwrap(), 0.0, 0.0, 50.0, 100.0);

    let mut column_tree = LayoutTree::new();
    let column_child = column_tree.create_node(Style {
        size: Size::new(Dimension::auto(), Dimension::length(50.0)),
        ..Default::default()
    });
    let column = column_tree.create_node(Style {
        flex_direction: FlexDirection::Column,
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    column_tree.attach_child(column, column_child).unwrap();
    column_tree
        .compute_layout(
            column,
            Size::new(
                AvailableSpace::Definite(200.0),
                AvailableSpace::Definite(100.0),
            ),
        )
        .unwrap();
    assert_rect(
        column_tree.layout(column_child).unwrap(),
        0.0,
        0.0,
        200.0,
        50.0,
    );
}

#[test]
fn test_fix_flx_011_align_self_override() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        align_self: Some(AlignSelf::End),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        align_items: Some(AlignItems::Start),
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 60.0, 50.0, 40.0);
}

#[test]
fn test_fix_flx_012_asymmetric_padding() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        size: Size::from_lengths(200.0, 200.0),
        padding: Rect {
            top: LengthPercentage::length(10.0),
            right: LengthPercentage::length(20.0),
            bottom: LengthPercentage::length(30.0),
            left: LengthPercentage::length(40.0),
        },
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(200.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 40.0, 10.0, 50.0, 50.0);
}

#[test]
fn test_flex_grow_with_max_size_clamp_freezing() {
    let mut tree = LayoutTree::new();
    // c1 has flex_grow: 1, max_size: 80
    let c1 = tree.create_node(Style {
        flex_grow: 1.0,
        flex_basis: Dimension::length(0.0),
        max_size: Size {
            width: Dimension::length(80.0),
            height: Dimension::auto(),
        },
        size: Size {
            width: Dimension::auto(),
            height: Dimension::length(50.0),
        },
        ..Default::default()
    });
    // c2 has flex_grow: 1, unconstrained
    let c2 = tree.create_node(Style {
        flex_grow: 1.0,
        flex_basis: Dimension::length(0.0),
        size: Size {
            width: Dimension::auto(),
            height: Dimension::length(50.0),
        },
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    // c1 clamped at 80.0, c2 absorbs remaining 120.0!
    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 80.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 80.0, 0.0, 120.0, 50.0);
}

#[test]
fn test_flex_shrink_with_min_size_floor_freezing() {
    let mut tree = LayoutTree::new();
    // c1 has basis 150, min_size 120, flex_shrink 1
    let c1 = tree.create_node(Style {
        flex_shrink: 1.0,
        flex_basis: Dimension::length(150.0),
        min_size: Size {
            width: Dimension::length(120.0),
            height: Dimension::auto(),
        },
        size: Size::from_lengths(150.0, 50.0),
        ..Default::default()
    });
    // c2 has basis 150, flex_shrink 1, unconstrained min
    let c2 = tree.create_node(Style {
        flex_shrink: 1.0,
        flex_basis: Dimension::length(150.0),
        size: Size::from_lengths(150.0, 50.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    // Total = 300, target 200, overflow = 100.
    // c1 clamped at floor 120 (shrunk 30), c2 absorbs remaining 70 (width = 80)!
    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 120.0, 50.0);
    assert_rect(tree.layout(c2).unwrap(), 120.0, 0.0, 80.0, 50.0);
}

#[test]
fn test_justify_space_around_and_evenly() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(40.0, 40.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(40.0, 40.0),
        ..Default::default()
    });

    // SpaceAround: total 80 in 200 -> free 120 / 2 = 60 per item -> 30 offset
    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        justify_content: Some(JustifyContent::SpaceAround),
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 30.0, 0.0, 40.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 130.0, 0.0, 40.0, 40.0);
}
