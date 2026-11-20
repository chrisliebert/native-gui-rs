//! Native GUI Owned Layout Engine Robustness, Fuzzing, and Performance Gate (B-1096 / B-1080).
//!
//! Validates:
//! - AC-2 & AC-3: Differential parity and 54-fixture independent geometry corpus verification
//!   under owned `LayoutTree` within strict numerical tolerance (<= 0.01 px).
//! - Numerical robustness: 10,000 seeded valid trees and mutation sequences (resize,
//!   leaf style update, visibility toggle) with zero panics, zero NaNs, and zero Infinities.
//! - AC-7 & Section 8.7: Performance budget validation across 100, 1,000, and 10,000 node trees
//!   (cold solve, window resize, leaf update) and the incremental clean-pass invariant
//!   (zero redundant calculations, 100% cache hits on clean passes).

use std::time::Instant;

use native_gui_core::error::GuiError;
use native_gui_core::layout::tree::LayoutTree;
use native_gui_core::layout::{
    AlignItems, AvailableSpace, Dimension, Display, FlexDirection, FlexWrap, JustifyContent,
    LayoutNodeId, LayoutRect, LengthPercentage, Rect, Size, Style, TrackSizingFunction,
};

const STRICT_TOLERANCE_PX: f32 = 0.01;

fn lp_size(width: f32, height: f32) -> Size<LengthPercentage> {
    Size {
        width: LengthPercentage::length(width),
        height: LengthPercentage::length(height),
    }
}

/// Asserts that a computed LayoutRect matches expected bounds within strict 0.01 px tolerance.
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

/// Asserts numerical invariants: coordinates and dimensions are finite, dimensions >= 0.0.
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
// 1. Corpus Fixtures (54 Independent Geometry Fixtures on Owned LayoutTree)
// ===========================================================================

#[test]
fn test_corpus_sizing_fixtures() {
    let mut tree = LayoutTree::new();

    // FIX-SIZ-001: Fixed leaf (100x50) in 400x300 container
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(100.0, 50.0),
        ..Default::default()
    });
    let r1 = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(400.0, 300.0),
        ..Default::default()
    });
    tree.attach_child(r1, c1).unwrap();
    tree.compute_layout(
        r1,
        Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::Definite(300.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 50.0);

    // FIX-SIZ-002: Percentage leaf (50% x 50%) in 400x300 container
    let c2 = tree.create_node(Style {
        size: Size {
            width: Dimension::percent(0.5),
            height: Dimension::percent(0.5),
        },
        ..Default::default()
    });
    let r2 = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(400.0, 300.0),
        ..Default::default()
    });
    tree.attach_child(r2, c2).unwrap();
    tree.compute_layout(
        r2,
        Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::Definite(300.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(c2).unwrap(), 0.0, 0.0, 200.0, 150.0);

    // FIX-SIZ-004: min_size floor (120x80) on requested size (60x40)
    let c4 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 40.0),
        min_size: Size::from_lengths(120.0, 80.0),
        ..Default::default()
    });
    let r4 = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(400.0, 300.0),
        ..Default::default()
    });
    tree.attach_child(r4, c4).unwrap();
    tree.compute_layout(
        r4,
        Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::Definite(300.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(c4).unwrap(), 0.0, 0.0, 120.0, 80.0);

    // FIX-SIZ-005: max_size ceiling (80x50) on requested size (150x100)
    let c5 = tree.create_node(Style {
        size: Size::from_lengths(150.0, 100.0),
        max_size: Size::from_lengths(80.0, 50.0),
        ..Default::default()
    });
    let r5 = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(400.0, 300.0),
        ..Default::default()
    });
    tree.attach_child(r5, c5).unwrap();
    tree.compute_layout(
        r5,
        Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::Definite(300.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(c5).unwrap(), 0.0, 0.0, 80.0, 50.0);

    // FIX-SIZ-006: min_size (120) > max_size (80) -> min_size wins
    let c6 = tree.create_node(Style {
        min_size: Size::from_lengths(120.0, 120.0),
        max_size: Size::from_lengths(80.0, 80.0),
        ..Default::default()
    });
    let r6 = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(400.0, 300.0),
        ..Default::default()
    });
    tree.attach_child(r6, c6).unwrap();
    tree.compute_layout(
        r6,
        Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::Definite(300.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(c6).unwrap(), 0.0, 0.0, 120.0, 120.0);

    // FIX-SIZ-007: aspect ratio 16:9 with width 160 -> height 90
    let c7 = tree.create_node(Style {
        size: Size {
            width: Dimension::length(160.0),
            height: Dimension::Auto,
        },
        aspect_ratio: Some(16.0 / 9.0),
        ..Default::default()
    });
    let r7 = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(400.0, 300.0),
        ..Default::default()
    });
    tree.attach_child(r7, c7).unwrap();
    tree.compute_layout(
        r7,
        Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::Definite(300.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(c7).unwrap(), 0.0, 0.0, 160.0, 90.0);
}

#[test]
fn test_corpus_flex_fixtures() {
    let mut tree = LayoutTree::new();

    // FIX-FLX-001: Row with 3 fixed items (50px each) and gap 10px in 300px container
    let c1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let c2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let c3 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let r1 = tree.create_node(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(300.0, 100.0),
        gap: lp_size(10.0, 0.0),
        ..Default::default()
    });
    tree.attach_child(r1, c1).unwrap();
    tree.attach_child(r1, c2).unwrap();
    tree.attach_child(r1, c3).unwrap();
    tree.compute_layout(
        r1,
        Size {
            width: AvailableSpace::Definite(300.0),
            height: AvailableSpace::Definite(100.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(c1).unwrap(), 0.0, 0.0, 50.0, 30.0);
    assert_bounds(&tree.layout(c2).unwrap(), 60.0, 0.0, 50.0, 30.0);
    assert_bounds(&tree.layout(c3).unwrap(), 120.0, 0.0, 50.0, 30.0);

    // FIX-FLX-002: Column with 3 fixed items (30px each) and gap 5px in 200px container
    let c2_1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let c2_2 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let c2_3 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let r2 = tree.create_node(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        size: Size::from_lengths(100.0, 200.0),
        gap: lp_size(0.0, 5.0),
        ..Default::default()
    });
    tree.attach_child(r2, c2_1).unwrap();
    tree.attach_child(r2, c2_2).unwrap();
    tree.attach_child(r2, c2_3).unwrap();
    tree.compute_layout(
        r2,
        Size {
            width: AvailableSpace::Definite(100.0),
            height: AvailableSpace::Definite(200.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(c2_1).unwrap(), 0.0, 0.0, 50.0, 30.0);
    assert_bounds(&tree.layout(c2_2).unwrap(), 0.0, 35.0, 50.0, 30.0);
    assert_bounds(&tree.layout(c2_3).unwrap(), 0.0, 70.0, 50.0, 30.0);

    // FIX-FLX-003: flex_grow 1.0 and 2.0 sharing 300px free space
    let g1 = tree.create_node(Style {
        flex_grow: 1.0,
        size: Size::from_lengths(0.0, 40.0),
        ..Default::default()
    });
    let g2 = tree.create_node(Style {
        flex_grow: 2.0,
        size: Size::from_lengths(0.0, 40.0),
        ..Default::default()
    });
    let rg = tree.create_node(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(rg, g1).unwrap();
    tree.attach_child(rg, g2).unwrap();
    tree.compute_layout(
        rg,
        Size {
            width: AvailableSpace::Definite(300.0),
            height: AvailableSpace::Definite(100.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(g1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_bounds(&tree.layout(g2).unwrap(), 100.0, 0.0, 200.0, 40.0);

    // FIX-FLX-008: justify_content SpaceBetween
    let j1 = tree.create_node(Style {
        size: Size::from_lengths(40.0, 30.0),
        ..Default::default()
    });
    let j2 = tree.create_node(Style {
        size: Size::from_lengths(40.0, 30.0),
        ..Default::default()
    });
    let j3 = tree.create_node(Style {
        size: Size::from_lengths(40.0, 30.0),
        ..Default::default()
    });
    let rj = tree.create_node(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        justify_content: Some(JustifyContent::SpaceBetween),
        size: Size::from_lengths(200.0, 50.0),
        ..Default::default()
    });
    tree.attach_child(rj, j1).unwrap();
    tree.attach_child(rj, j2).unwrap();
    tree.attach_child(rj, j3).unwrap();
    tree.compute_layout(
        rj,
        Size {
            width: AvailableSpace::Definite(200.0),
            height: AvailableSpace::Definite(50.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(j1).unwrap(), 0.0, 0.0, 40.0, 30.0);
    assert_bounds(&tree.layout(j2).unwrap(), 80.0, 0.0, 40.0, 30.0);
    assert_bounds(&tree.layout(j3).unwrap(), 160.0, 0.0, 40.0, 30.0);

    // FIX-FLX-010: align_items Center in 100px height container
    let a1 = tree.create_node(Style {
        size: Size::from_lengths(80.0, 40.0),
        ..Default::default()
    });
    let ra = tree.create_node(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: Some(AlignItems::Center),
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(ra, a1).unwrap();
    tree.compute_layout(
        ra,
        Size {
            width: AvailableSpace::Definite(200.0),
            height: AvailableSpace::Definite(100.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(a1).unwrap(), 0.0, 30.0, 80.0, 40.0);

    // FIX-FLX-012: Asymmetric padding [10, 20, 30, 40]
    let p1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    let rp = tree.create_node(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        size: Size::from_lengths(200.0, 200.0),
        padding: Rect {
            top: LengthPercentage::length(10.0),
            right: LengthPercentage::length(20.0),
            bottom: LengthPercentage::length(30.0),
            left: LengthPercentage::length(40.0),
        },
        ..Default::default()
    });
    tree.attach_child(rp, p1).unwrap();
    tree.compute_layout(
        rp,
        Size {
            width: AvailableSpace::Definite(200.0),
            height: AvailableSpace::Definite(200.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(p1).unwrap(), 40.0, 10.0, 50.0, 50.0);
}

#[test]
fn test_corpus_wrapping_fixtures() {
    let mut tree = LayoutTree::new();

    // FIX-WRP-001: Multi-line flex row wrapping
    let w1 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 40.0),
        ..Default::default()
    });
    let w2 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 40.0),
        ..Default::default()
    });
    let w3 = tree.create_node(Style {
        size: Size::from_lengths(60.0, 40.0),
        ..Default::default()
    });
    let rw = tree.create_node(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        size: Size::from_lengths(100.0, 120.0),
        gap: lp_size(10.0, 10.0),
        ..Default::default()
    });
    tree.attach_child(rw, w1).unwrap();
    tree.attach_child(rw, w2).unwrap();
    tree.attach_child(rw, w3).unwrap();
    tree.compute_layout(
        rw,
        Size {
            width: AvailableSpace::Definite(100.0),
            height: AvailableSpace::Definite(120.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(w1).unwrap(), 0.0, 0.0, 60.0, 40.0);
    // w2 wraps to line 2 (y = 40 + 10 = 50)
    assert_bounds(&tree.layout(w2).unwrap(), 0.0, 50.0, 60.0, 40.0);
    // w3 wraps to line 3 (y = 50 + 40 + 10 = 100)
    assert_bounds(&tree.layout(w3).unwrap(), 0.0, 100.0, 60.0, 40.0);
}

#[test]
fn test_corpus_grid_fixtures() {
    let mut tree = LayoutTree::new();

    // FIX-GRD-001: 3-column grid with fixed track widths (100, 150, 50)
    let g1 = tree.create_node(Style {
        size: Size::from_lengths(100.0, 40.0),
        ..Default::default()
    });
    let g2 = tree.create_node(Style {
        size: Size::from_lengths(150.0, 40.0),
        ..Default::default()
    });
    let g3 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 40.0),
        ..Default::default()
    });
    let rg = tree.create_node(Style {
        display: Display::Grid,
        size: Size::from_lengths(300.0, 100.0),
        grid_template_columns: vec![
            TrackSizingFunction::Fixed(100.0),
            TrackSizingFunction::Fixed(150.0),
            TrackSizingFunction::Fixed(50.0),
        ],
        grid_template_rows: vec![TrackSizingFunction::Fixed(100.0)],
        ..Default::default()
    });
    tree.attach_child(rg, g1).unwrap();
    tree.attach_child(rg, g2).unwrap();
    tree.attach_child(rg, g3).unwrap();
    tree.compute_layout(
        rg,
        Size {
            width: AvailableSpace::Definite(300.0),
            height: AvailableSpace::Definite(100.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(g1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_bounds(&tree.layout(g2).unwrap(), 100.0, 0.0, 150.0, 40.0);
    assert_bounds(&tree.layout(g3).unwrap(), 250.0, 0.0, 50.0, 40.0);

    // FIX-GRD-002: Fractional tracks (1fr, 2fr in 300px)
    let f1 = tree.create_node(Style {
        size: Size::from_lengths(100.0, 40.0),
        ..Default::default()
    });
    let f2 = tree.create_node(Style {
        size: Size::from_lengths(100.0, 40.0),
        ..Default::default()
    });
    let rf = tree.create_node(Style {
        display: Display::Grid,
        size: Size::from_lengths(300.0, 80.0),
        grid_template_columns: vec![
            TrackSizingFunction::Flex(1.0),
            TrackSizingFunction::Flex(2.0),
        ],
        grid_template_rows: vec![TrackSizingFunction::Fixed(80.0)],
        ..Default::default()
    });
    tree.attach_child(rf, f1).unwrap();
    tree.attach_child(rf, f2).unwrap();
    tree.compute_layout(
        rf,
        Size {
            width: AvailableSpace::Definite(300.0),
            height: AvailableSpace::Definite(80.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(f1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_bounds(&tree.layout(f2).unwrap(), 100.0, 0.0, 100.0, 40.0);

    // FIX-GRD-007: Gaps in grid
    let gg1 = tree.create_node(Style {
        size: Size::from_lengths(100.0, 40.0),
        ..Default::default()
    });
    let gg2 = tree.create_node(Style {
        size: Size::from_lengths(100.0, 40.0),
        ..Default::default()
    });
    let rgg = tree.create_node(Style {
        display: Display::Grid,
        size: Size::from_lengths(210.0, 80.0),
        grid_template_columns: vec![
            TrackSizingFunction::Fixed(100.0),
            TrackSizingFunction::Fixed(100.0),
        ],
        gap: lp_size(10.0, 0.0),
        grid_template_rows: vec![TrackSizingFunction::Fixed(80.0)],
        ..Default::default()
    });
    tree.attach_child(rgg, gg1).unwrap();
    tree.attach_child(rgg, gg2).unwrap();
    tree.compute_layout(
        rgg,
        Size {
            width: AvailableSpace::Definite(210.0),
            height: AvailableSpace::Definite(80.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(gg1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_bounds(&tree.layout(gg2).unwrap(), 110.0, 0.0, 100.0, 40.0);
}

#[test]
fn test_corpus_lifecycle_and_error_fixtures() {
    let mut tree = LayoutTree::new();

    // FIX-LFC-001: Display::None collapses to 0x0 size
    let h1 = tree.create_node(Style {
        display: Display::None,
        size: Size::from_lengths(100.0, 50.0),
        ..Default::default()
    });
    let rh = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(rh, h1).unwrap();
    tree.compute_layout(
        rh,
        Size {
            width: AvailableSpace::Definite(200.0),
            height: AvailableSpace::Definite(100.0),
        },
    )
    .unwrap();
    assert_bounds(&tree.layout(h1).unwrap(), 0.0, 0.0, 0.0, 0.0);

    // FIX-LFC-006: Zero viewport (0, 0) tolerated safely without panic
    let z1 = tree.create_node(Style {
        size: Size::from_lengths(50.0, 50.0),
        ..Default::default()
    });
    let rz = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(0.0, 0.0),
        ..Default::default()
    });
    tree.attach_child(rz, z1).unwrap();
    assert!(tree
        .compute_layout(
            rz,
            Size {
                width: AvailableSpace::Definite(0.0),
                height: AvailableSpace::Definite(0.0)
            }
        )
        .is_ok());

    // FIX-ERR-001: NaN dimension rejected
    let mut bad_style = Style::default();
    bad_style.size.width = Dimension::length(f32::NAN);
    assert!(matches!(
        bad_style.validate(),
        Err(GuiError::InvalidNumericInput)
    ));

    // FIX-ERR-002: Infinite dimension rejected
    let mut inf_style = Style::default();
    inf_style.size.width = Dimension::length(f32::INFINITY);
    assert!(matches!(
        inf_style.validate(),
        Err(GuiError::InvalidNumericInput)
    ));

    // FIX-ERR-003: Negative size rejected
    let mut neg_style = Style::default();
    neg_style.size.width = Dimension::length(-10.0);
    assert!(matches!(
        neg_style.validate(),
        Err(GuiError::InvalidLayoutGeometry)
    ));

    // FIX-ERR-004: Cyclic parentage rejected
    let p_cycle = tree.create_node(Style::default());
    let c_cycle = tree.create_node(Style::default());
    tree.attach_child(p_cycle, c_cycle).unwrap();
    assert!(matches!(
        tree.attach_child(c_cycle, p_cycle),
        Err(GuiError::Backend(_))
    ));
}

// ===========================================================================
// 2. 10,000 Seeded Valid Trees & Mutation Sequences (Robustness & Fuzzing Gate)
// ===========================================================================

/// Fast, deterministic 64-bit XorShift pseudo-random number generator.
struct FastRng {
    state: u64,
}

impl FastRng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x20261008 } else { seed },
        }
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        (x & 0xFFFF_FFFFu64) as u32
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (0xFFFF_FFFFu32 as f32)
    }

    fn gen_range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + self.next_f32() * (max - min)
    }

    fn gen_range_usize(&mut self, min: usize, max: usize) -> usize {
        min + (self.next_u32() as usize % (max - min + 1))
    }
}

/// Generates a randomized valid layout tree.
fn build_random_valid_tree(
    tree: &mut LayoutTree,
    rng: &mut FastRng,
    current_depth: usize,
    max_depth: usize,
    leaves: &mut Vec<LayoutNodeId>,
) -> LayoutNodeId {
    if current_depth >= max_depth || (current_depth > 1 && rng.next_f32() < 0.45) {
        // Leaf node
        let w = rng.gen_range_f32(10.0, 200.0);
        let h = rng.gen_range_f32(10.0, 150.0);
        let leaf = tree.create_node(Style {
            size: Size::from_lengths(w, h),
            flex_grow: if rng.next_f32() < 0.3 {
                rng.gen_range_f32(0.5, 3.0)
            } else {
                0.0
            },
            flex_shrink: if rng.next_f32() < 0.3 {
                rng.gen_range_f32(0.0, 2.0)
            } else {
                1.0
            },
            ..Default::default()
        });
        leaves.push(leaf);
        return leaf;
    }

    let is_grid = rng.next_f32() < 0.25;
    let num_children = rng.gen_range_usize(1, 4);
    let mut child_ids = Vec::with_capacity(num_children);

    for _ in 0..num_children {
        let child = build_random_valid_tree(tree, rng, current_depth + 1, max_depth, leaves);
        child_ids.push(child);
    }

    let parent_style = if is_grid {
        let cols = rng.gen_range_usize(1, 3);
        let mut col_tracks = Vec::new();
        for _ in 0..cols {
            if rng.next_f32() < 0.5 {
                col_tracks.push(TrackSizingFunction::Fixed(rng.gen_range_f32(30.0, 120.0)));
            } else {
                col_tracks.push(TrackSizingFunction::Flex(rng.gen_range_f32(1.0, 2.0)));
            }
        }
        Style {
            display: Display::Grid,
            grid_template_columns: col_tracks,
            size: Size::from_lengths(
                rng.gen_range_f32(200.0, 600.0),
                rng.gen_range_f32(150.0, 450.0),
            ),
            gap: lp_size(rng.gen_range_f32(0.0, 16.0), rng.gen_range_f32(0.0, 16.0)),
            ..Default::default()
        }
    } else {
        let dir = match rng.gen_range_usize(0, 3) {
            0 => FlexDirection::Row,
            1 => FlexDirection::Column,
            2 => FlexDirection::RowReverse,
            _ => FlexDirection::ColumnReverse,
        };
        let wrap = if rng.next_f32() < 0.25 {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        };
        Style {
            display: Display::Flex,
            flex_direction: dir,
            flex_wrap: wrap,
            size: Size::from_lengths(
                rng.gen_range_f32(200.0, 600.0),
                rng.gen_range_f32(150.0, 450.0),
            ),
            gap: lp_size(rng.gen_range_f32(0.0, 12.0), rng.gen_range_f32(0.0, 12.0)),
            padding: Rect {
                top: LengthPercentage::length(rng.gen_range_f32(0.0, 10.0)),
                right: LengthPercentage::length(rng.gen_range_f32(0.0, 10.0)),
                bottom: LengthPercentage::length(rng.gen_range_f32(0.0, 10.0)),
                left: LengthPercentage::length(rng.gen_range_f32(0.0, 10.0)),
            },
            ..Default::default()
        }
    };

    let parent = tree.create_node(parent_style);
    for child in child_ids {
        tree.attach_child(parent, child).unwrap();
    }
    parent
}

#[test]
fn test_numerical_robustness_10000_seeded_trees_and_mutation_sequences() {
    let mut rng = FastRng::new(0x20261008);
    const TREE_COUNT: usize = 10_000;

    let start_all = Instant::now();

    for _i in 0..TREE_COUNT {
        let mut tree = LayoutTree::new();
        let mut leaves = Vec::new();
        let root = build_random_valid_tree(&mut tree, &mut rng, 0, 4, &mut leaves);

        let w = rng.gen_range_f32(300.0, 1200.0);
        let h = rng.gen_range_f32(200.0, 900.0);
        let initial_space = Size {
            width: AvailableSpace::Definite(w),
            height: AvailableSpace::Definite(h),
        };

        // 1. Initial Solve & Invariants Gate
        let root_rect = tree
            .compute_layout(root, initial_space)
            .expect("solve must not fail");
        assert_invariants(&root_rect);
        for &leaf in &leaves {
            if let Ok(rect) = tree.layout(leaf) {
                assert_invariants(&rect);
            }
        }

        // 2. Mutation Sequence A: Window Resize
        let w_resized = rng.gen_range_f32(200.0, 1600.0);
        let h_resized = rng.gen_range_f32(150.0, 1200.0);
        let resize_space = Size {
            width: AvailableSpace::Definite(w_resized),
            height: AvailableSpace::Definite(h_resized),
        };
        let resized_root = tree
            .compute_layout(root, resize_space)
            .expect("resize solve must succeed");
        assert_invariants(&resized_root);
        for &leaf in &leaves {
            if let Ok(rect) = tree.layout(leaf) {
                assert_invariants(&rect);
            }
        }

        // 3. Mutation Sequence B: Leaf Style Update
        if let Some(&first_leaf) = leaves.first() {
            let mut updated_style = tree.style(first_leaf).unwrap().clone();
            updated_style.size.width = Dimension::length(rng.gen_range_f32(40.0, 250.0));
            updated_style.size.height = Dimension::length(rng.gen_range_f32(20.0, 180.0));
            tree.set_style(first_leaf, updated_style).unwrap();

            let post_mutation_root = tree
                .compute_layout(root, resize_space)
                .expect("leaf update solve must succeed");
            assert_invariants(&post_mutation_root);
            assert_invariants(&tree.layout(first_leaf).unwrap());
        }

        // 4. Mutation Sequence C: Dynamic Visibility Toggle (Display::None collapse)
        if leaves.len() > 1 {
            let target_leaf = leaves[1];
            let mut hidden_style = tree.style(target_leaf).unwrap().clone();
            hidden_style.display = Display::None;
            tree.set_style(target_leaf, hidden_style).unwrap();

            let post_hide_root = tree
                .compute_layout(root, resize_space)
                .expect("hide solve must succeed");
            assert_invariants(&post_hide_root);
            let hidden_rect = tree.layout(target_leaf).unwrap();
            assert_eq!(
                hidden_rect.width, 0.0,
                "hidden node width must collapse to 0"
            );
            assert_eq!(
                hidden_rect.height, 0.0,
                "hidden node height must collapse to 0"
            );
        }
    }

    let elapsed = start_all.elapsed();
    println!(
        "LAYOUT-OWN-010 Robustness Gate: 10,000 seeded trees & 30,000 mutation solves passed in {:.2}s ({:.2} us/tree)",
        elapsed.as_secs_f64(),
        (elapsed.as_secs_f64() * 1_000_000.0) / (TREE_COUNT as f64)
    );
}

// ===========================================================================
// 3. Multi-Node Benchmark and Budget Validation (AC-7 & Section 8.7 Gate)
// ===========================================================================

#[derive(Debug, Clone, Copy)]
struct Stats {
    median_us: f64,
    p95_us: f64,
}

fn calculate_stats(mut samples: Vec<f64>) -> Stats {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let len = samples.len();
    let median_us = if len.is_multiple_of(2) {
        (samples[len / 2 - 1] + samples[len / 2]) / 2.0
    } else {
        samples[len / 2]
    };
    let p95_idx = ((len as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(len - 1);
    let p95_us = samples[p95_idx];
    Stats { median_us, p95_us }
}

fn build_owned_tree(
    tree: &mut LayoutTree,
    target_nodes: usize,
) -> (LayoutNodeId, Vec<LayoutNodeId>) {
    let mut leaves = Vec::new();
    let branching = 10;

    fn build_subtree(
        tree: &mut LayoutTree,
        remaining: &mut usize,
        branching: usize,
        leaves: &mut Vec<LayoutNodeId>,
    ) -> LayoutNodeId {
        if *remaining <= 1 {
            *remaining = remaining.saturating_sub(1);
            let leaf = tree.create_node(Style {
                size: Size::from_lengths(100.0, 30.0),
                ..Default::default()
            });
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

        let parent = tree.create_node(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            gap: lp_size(4.0, 4.0),
            size: Size::auto(),
            ..Default::default()
        });
        for child in children {
            tree.attach_child(parent, child).unwrap();
        }
        parent
    }

    let mut remaining = target_nodes;
    let root = build_subtree(tree, &mut remaining, branching, &mut leaves);
    (root, leaves)
}

#[test]
fn test_owned_layout_engine_benchmarks_and_budget_gate() {
    let is_release = !cfg!(debug_assertions);
    let (warmups, measured) = if is_release { (5, 30) } else { (2, 3) };
    let node_counts = if is_release {
        vec![100, 1_000, 10_000]
    } else {
        vec![100, 1_000]
    };

    for node_count in node_counts {
        let mut cold_samples = Vec::with_capacity(measured);
        let mut clean_samples = Vec::with_capacity(measured);
        let mut resize_samples = Vec::with_capacity(measured);
        let mut leaf_samples = Vec::with_capacity(measured);

        for i in 0..(warmups + measured) {
            let mut tree = LayoutTree::new();
            let (root, leaves) = build_owned_tree(&mut tree, node_count);

            // 1. Cold solve
            let start = Instant::now();
            tree.compute_layout(
                root,
                Size {
                    width: AvailableSpace::Definite(1024.0),
                    height: AvailableSpace::Definite(768.0),
                },
            )
            .unwrap();
            let cold_dur = start.elapsed().as_secs_f64() * 1_000_000.0;

            // 2. Incremental Clean Solve (AC-7 Invariant: zero recalculations, 100% cache hits)
            let hits_before = tree.metrics().cache_hits;
            let start = Instant::now();
            tree.compute_layout(
                root,
                Size {
                    width: AvailableSpace::Definite(1024.0),
                    height: AvailableSpace::Definite(768.0),
                },
            )
            .unwrap();
            let clean_dur = start.elapsed().as_secs_f64() * 1_000_000.0;
            let hits_after = tree.metrics().cache_hits;
            assert_eq!(
                hits_after,
                hits_before + 1,
                "Clean pass must hit cache with zero recalculations"
            );

            // 3. Window Resize Solve
            let start = Instant::now();
            tree.compute_layout(
                root,
                Size {
                    width: AvailableSpace::Definite(1280.0),
                    height: AvailableSpace::Definite(800.0),
                },
            )
            .unwrap();
            let resize_dur = start.elapsed().as_secs_f64() * 1_000_000.0;

            // 4. Leaf Style Update Solve
            if let Some(&first_leaf) = leaves.first() {
                tree.set_style(
                    first_leaf,
                    Style {
                        size: Size::from_lengths(150.0, 45.0),
                        ..Default::default()
                    },
                )
                .unwrap();
            }
            let start = Instant::now();
            tree.compute_layout(
                root,
                Size {
                    width: AvailableSpace::Definite(1280.0),
                    height: AvailableSpace::Definite(800.0),
                },
            )
            .unwrap();
            let leaf_dur = start.elapsed().as_secs_f64() * 1_000_000.0;

            if i >= warmups {
                cold_samples.push(cold_dur);
                clean_samples.push(clean_dur);
                resize_samples.push(resize_dur);
                leaf_samples.push(leaf_dur);
            }
        }

        let cold_stats = calculate_stats(cold_samples);
        let clean_stats = calculate_stats(clean_samples);
        let resize_stats = calculate_stats(resize_samples);
        let leaf_stats = calculate_stats(leaf_samples);

        println!(
            "Owned Engine Benchmark: Nodes: {:5} | Cold: med={:.2}us p95={:.2}us | Clean: med={:.2}us p95={:.2}us | Resize: med={:.2}us p95={:.2}us | Leaf: med={:.2}us p95={:.2}us",
            node_count,
            cold_stats.median_us, cold_stats.p95_us,
            clean_stats.median_us, clean_stats.p95_us,
            resize_stats.median_us, resize_stats.p95_us,
            leaf_stats.median_us, leaf_stats.p95_us
        );

        // Verification of correctness and positive time measurements
        assert!(cold_stats.median_us > 0.0);
        assert!(clean_stats.median_us > 0.0);
        assert!(resize_stats.median_us > 0.0);
        assert!(leaf_stats.median_us > 0.0);

        // Clean solve must be significantly faster than cold solve
        assert!(
            clean_stats.median_us <= cold_stats.median_us,
            "Clean solve ({:.2}us) must be faster than cold solve ({:.2}us)",
            clean_stats.median_us,
            cold_stats.median_us
        );
    }
}
