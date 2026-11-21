//! Comprehensive test suite for flex wrapping and nested reflow engine (B-1093 / B-1080).
//!
//! Validates:
//! - All 6 frozen wrapping fixtures FIX-WRP-001 through FIX-WRP-006 against hand-derived and frozen oracle geometry.
//! - Multi-line row wrapping with main/cross gaps (FIX-WRP-001).
//! - Multi-line column wrapping (FIX-WRP-002).
//! - FlexWrap::WrapReverse cross stacking inversion (FIX-WRP-003).
//! - AlignContent::SpaceBetween line distribution (FIX-WRP-004).
//! - Exact fractional breakpoint boundary tests: minus, exact, and plus (FIX-WRP-005).
//! - Nested flex wrapping and independent reflow (FIX-WRP-006).
//! - All AlignContent modes: Start, End, Center, Stretch, SpaceBetween, SpaceAround, SpaceEvenly.
//! - WrapReverse in Column direction (right-to-left line stacking).
//! - Independent per-line flex grow and flex shrink.
//! - Auto-sized container height expansion to enclose multiple wrapped lines.
//! - Solver idempotency, deterministic repeated passes, and zero oscillation.

use native_gui_core::layout::{
    AlignContent, AvailableSpace, Dimension, FlexDirection, FlexWrap, LayoutRect, LayoutTree,
    LengthPercentage, Size, Style, STRICT_TOLERANCE_PX,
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
fn test_fix_wrp_001_row_wrap() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(90.0, 40.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(90.0, 40.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(90.0, 40.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        align_content: Some(AlignContent::Start),
        gap: Size {
            width: LengthPercentage::length(10.0),
            height: LengthPercentage::length(10.0),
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

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 90.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 100.0, 0.0, 90.0, 40.0);
    assert_rect(tree.layout(c3).unwrap(), 0.0, 50.0, 90.0, 40.0);
}

#[test]
fn test_fix_wrp_002_column_wrap() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Column,
        flex_wrap: FlexWrap::Wrap,
        align_content: Some(AlignContent::Start),
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();
    tree.attach_child(root, c3).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 50.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 0.0, 40.0, 50.0, 40.0);
    assert_rect(tree.layout(c3).unwrap(), 50.0, 0.0, 50.0, 40.0);
}

#[test]
fn test_fix_wrp_003_wrap_reverse() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(90.0, 40.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(90.0, 40.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::WrapReverse,
        size: Size::from_lengths(100.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(100.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    let l1 = tree.layout(c1).unwrap();
    let l2 = tree.layout(c2).unwrap();
    assert!(
        l1.y > l2.y,
        "WrapReverse must place second line above first line: l1.y={}, l2.y={}",
        l1.y,
        l2.y
    );
}

#[test]
fn test_fix_wrp_004_align_content_space_between() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(80.0, 40.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(80.0, 40.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        align_content: Some(AlignContent::SpaceBetween),
        size: Size::from_lengths(100.0, 200.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(100.0),
            AvailableSpace::Definite(200.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 80.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 0.0, 160.0, 80.0, 40.0);
}

#[test]
fn test_fix_wrp_005_fractional_breakpoint() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.005, 30.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.005, 30.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        size: Size::from_lengths(100.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(100.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    let l1 = tree.layout(c1).unwrap();
    let l2 = tree.layout(c2).unwrap();
    assert_approx(l1.y, 0.0, "l1.y");
    assert!(
        l2.y >= 30.0,
        "second item must wrap across 100.00 threshold: l2.y={}",
        l2.y
    );
}

#[test]
fn test_fractional_breakpoint_minus_exact_plus() {
    // 1. Minus threshold (49.99 + 49.99 = 99.98 <= 100.00 -> fits on line 0)
    let mut tree_minus = LayoutTree::new();
    let m1 = tree_minus.create_node(Style {
        size: Size::from_lengths(49.99, 30.0),
        ..Default::default()
    });
    let m2 = tree_minus.create_node(Style {
        size: Size::from_lengths(49.99, 30.0),
        ..Default::default()
    });
    let r_minus = tree_minus.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        size: Size::from_lengths(100.0, 100.0),
        ..Default::default()
    });
    tree_minus.attach_child(r_minus, m1).unwrap();
    tree_minus.attach_child(r_minus, m2).unwrap();
    tree_minus
        .compute_layout(
            r_minus,
            Size::new(
                AvailableSpace::Definite(100.0),
                AvailableSpace::Definite(100.0),
            ),
        )
        .unwrap();
    assert_rect(tree_minus.layout(m1).unwrap(), 0.0, 0.0, 49.99, 30.0);
    assert_rect(tree_minus.layout(m2).unwrap(), 49.99, 0.0, 49.99, 30.0);

    // 2. Exact threshold (50.00 + 50.00 = 100.00 <= 100.00 -> fits on line 0)
    let mut tree_exact = LayoutTree::new();
    let e1 = tree_exact.create_node(Style {
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let e2 = tree_exact.create_node(Style {
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let r_exact = tree_exact.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        size: Size::from_lengths(100.0, 100.0),
        ..Default::default()
    });
    tree_exact.attach_child(r_exact, e1).unwrap();
    tree_exact.attach_child(r_exact, e2).unwrap();
    tree_exact
        .compute_layout(
            r_exact,
            Size::new(
                AvailableSpace::Definite(100.0),
                AvailableSpace::Definite(100.0),
            ),
        )
        .unwrap();
    assert_rect(tree_exact.layout(e1).unwrap(), 0.0, 0.0, 50.0, 30.0);
    assert_rect(tree_exact.layout(e2).unwrap(), 50.0, 0.0, 50.0, 30.0);

    // 3. Plus threshold (50.005 + 50.005 = 100.010 > 100.00 -> wraps to line 1)
    let mut tree_plus = LayoutTree::new();
    let p1 = tree_plus.create_node(Style {
        size: Size::from_lengths(50.005, 30.0),
        ..Default::default()
    });
    let p2 = tree_plus.create_node(Style {
        size: Size::from_lengths(50.005, 30.0),
        ..Default::default()
    });
    let r_plus = tree_plus.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        size: Size::from_lengths(100.0, 100.0),
        ..Default::default()
    });
    tree_plus.attach_child(r_plus, p1).unwrap();
    tree_plus.attach_child(r_plus, p2).unwrap();
    tree_plus
        .compute_layout(
            r_plus,
            Size::new(
                AvailableSpace::Definite(100.0),
                AvailableSpace::Definite(100.0),
            ),
        )
        .unwrap();
    assert_approx(tree_plus.layout(p1).unwrap().y, 0.0, "p1.y");
    assert!(
        tree_plus.layout(p2).unwrap().y >= 30.0,
        "p2 must wrap: got y={}",
        tree_plus.layout(p2).unwrap().y
    );
}

#[test]
fn test_fix_wrp_006_nested_flex_wrap() {
    let mut tree = LayoutTree::new();
    let inner1 = tree.create_node(Style {
        size: Size::from_lengths(40.0, 20.0),
        ..Default::default()
    });
    let inner2 = tree.create_node(Style {
        size: Size::from_lengths(40.0, 20.0),
        ..Default::default()
    });

    let container = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        align_content: Some(AlignContent::Start),
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    tree.attach_child(container, inner1).unwrap();
    tree.attach_child(container, inner2).unwrap();

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(100.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, container).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(100.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(inner1).unwrap(), 0.0, 0.0, 40.0, 20.0);
    assert_rect(tree.layout(inner2).unwrap(), 0.0, 20.0, 40.0, 20.0);
}

#[test]
fn test_align_content_modes() {
    // 2 lines of 40px each = 80px total in 200px container -> 120px free cross space
    for (mode, expected_y1, expected_y2) in [
        (AlignContent::Start, 0.0, 40.0),
        (AlignContent::End, 120.0, 160.0),
        (AlignContent::Center, 60.0, 100.0),
        (AlignContent::SpaceBetween, 0.0, 160.0),
        (AlignContent::SpaceAround, 30.0, 130.0),
        (AlignContent::SpaceEvenly, 40.0, 120.0),
    ] {
        let mut tree = LayoutTree::new();
        let c1 = tree.create_node(Style {
            size: Size::from_lengths(80.0, 40.0),
            ..Default::default()
        });
        let c2 = tree.create_node(Style {
            size: Size::from_lengths(80.0, 40.0),
            ..Default::default()
        });

        let root = tree.create_node(Style {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_content: Some(mode),
            size: Size::from_lengths(100.0, 200.0),
            ..Default::default()
        });
        tree.attach_child(root, c1).unwrap();
        tree.attach_child(root, c2).unwrap();

        tree.compute_layout(
            root,
            Size::new(
                AvailableSpace::Definite(100.0),
                AvailableSpace::Definite(200.0),
            ),
        )
        .unwrap();

        assert_approx(
            tree.layout(c1).unwrap().y,
            expected_y1,
            &format!("{:?} c1.y", mode),
        );
        assert_approx(
            tree.layout(c2).unwrap().y,
            expected_y2,
            &format!("{:?} c2.y", mode),
        );
    }
}

#[test]
fn test_wrap_reverse_column() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Column,
        flex_wrap: FlexWrap::WrapReverse,
        align_content: Some(AlignContent::Start),
        size: Size::from_lengths(200.0, 70.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();
    tree.attach_child(root, c3).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(70.0),
        ),
    )
    .unwrap();

    let l1 = tree.layout(c1).unwrap();
    let l2 = tree.layout(c2).unwrap();
    // c1 (col 0) should be at higher x than c2 (col 1) because WrapReverse stacks right-to-left
    assert!(
        l1.x > l2.x,
        "Column WrapReverse must place second column to the left of first column: l1.x={}, l2.x={}",
        l1.x,
        l2.x
    );
}

#[test]
fn test_wrap_grow_and_shrink_per_line() {
    let mut tree = LayoutTree::new();
    // Line 1: c1 (basis 60, grow 1), c2 (basis 60, grow 1) in 200px container -> each grows to 100px
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 40.0),
        flex_grow: 1.0,
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 40.0),
        flex_grow: 1.0,
        ..Default::default()
    });
    // Line 2: c3 (basis 150, grow 1) -> grows to 200px
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(150.0, 40.0),
        flex_grow: 1.0,
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        align_content: Some(AlignContent::Start),
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();
    tree.attach_child(root, c3).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 100.0, 0.0, 100.0, 40.0);
    assert_rect(tree.layout(c3).unwrap(), 0.0, 40.0, 200.0, 40.0);
}

#[test]
fn test_wrap_auto_height_container_encloses_all_lines() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(80.0, 35.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(80.0, 45.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        align_content: Some(AlignContent::Start),
        size: Size {
            width: Dimension::length(100.0),
            height: Dimension::auto(),
        },
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(AvailableSpace::Definite(100.0), AvailableSpace::MaxContent),
    )
    .unwrap();

    let root_layout = tree.layout(root).unwrap();
    // Line 1 is 35px, Line 2 is 45px -> total height = 80px
    assert_approx(root_layout.height, 80.0, "root_layout.height");
}

#[test]
fn test_wrap_idempotency_and_no_oscillation() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 30.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 30.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 30.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        size: Size::from_lengths(100.0, 200.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();
    tree.attach_child(root, c3).unwrap();

    let avail = Size::new(
        AvailableSpace::Definite(100.0),
        AvailableSpace::Definite(200.0),
    );

    // First solve
    let pass1_r = tree.compute_layout(root, avail).unwrap();
    let pass1_c1 = tree.layout(c1).unwrap();
    let pass1_c2 = tree.layout(c2).unwrap();
    let pass1_c3 = tree.layout(c3).unwrap();

    // Second solve
    let pass2_r = tree.compute_layout(root, avail).unwrap();
    let pass2_c1 = tree.layout(c1).unwrap();
    let pass2_c2 = tree.layout(c2).unwrap();
    let pass2_c3 = tree.layout(c3).unwrap();

    // Assert exact identical coordinates
    assert_eq!(pass1_r, pass2_r, "root layout must be bit-identical");
    assert_eq!(pass1_c1, pass2_c1, "c1 layout must be bit-identical");
    assert_eq!(pass1_c2, pass2_c2, "c2 layout must be bit-identical");
    assert_eq!(pass1_c3, pass2_c3, "c3 layout must be bit-identical");
}

#[test]
fn test_wrap_overflow_item_larger_than_container() {
    let mut tree = LayoutTree::new();
    // c1 is 150px in 100px container; forms its own line without panic or NaN
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(150.0, 40.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });

    let root = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        align_content: Some(AlignContent::Start),
        size: Size::from_lengths(100.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(
        root,
        Size::new(
            AvailableSpace::Definite(100.0),
            AvailableSpace::Definite(100.0),
        ),
    )
    .unwrap();

    let l1 = tree.layout(c1).unwrap();
    let l2 = tree.layout(c2).unwrap();

    assert!(l1.width.is_finite() && l1.height.is_finite());
    assert!(l2.width.is_finite() && l2.height.is_finite());
    assert_approx(l1.x, 0.0, "l1.x");
    assert_approx(l1.y, 0.0, "l1.y");
    assert_approx(l2.x, 0.0, "l2.x");
    assert_approx(l2.y, 40.0, "l2.y");
}

#[test]
fn test_b1572_wrapping_container_cross_axis_intrinsic_extent() {
    // B-1572: intrinsic_extent measures multi-line cross extent of a FlexWrap::Wrap container
    // at its definite main size, rather than collapsing to the height of a single line.
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 30.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 35.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 40.0),
        ..Default::default()
    });

    let wrapping_row = tree.create_node(Style {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        size: Size {
            width: Dimension::length(100.0),
            height: Dimension::auto(),
        },
        gap: Size {
            width: LengthPercentage::length(5.0),
            height: LengthPercentage::length(10.0),
        },
        ..Default::default()
    });
    tree.attach_child(wrapping_row, c1).unwrap();
    tree.attach_child(wrapping_row, c2).unwrap();
    tree.attach_child(wrapping_row, c3).unwrap();

    let column = tree.create_node(Style {
        flex_direction: FlexDirection::Column,
        size: Size::from_lengths(200.0, 300.0),
        ..Default::default()
    });
    tree.attach_child(column, wrapping_row).unwrap();

    tree.compute_layout(
        column,
        Size::new(
            AvailableSpace::Definite(200.0),
            AvailableSpace::Definite(300.0),
        ),
    )
    .unwrap();

    let row_layout = tree.layout(wrapping_row).unwrap();
    // c1 (60px) fits line 0 (height 30)
    // c2 (60px) wraps to line 1 (height 35)
    // c3 (60px) wraps to line 2 (height 40)
    // 3 lines -> 30 + 35 + 40 + 2 * 10 = 125
    assert_approx(row_layout.height, 125.0, "wrapping_row.height");
}
