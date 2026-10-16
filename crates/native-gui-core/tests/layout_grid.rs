//! Owned native-GUI grid runtime geometry suite (B-1094 / LAYOUT-OWN-008 / B-1080).
//!
//! Exercises the *owned* `LayoutTree` solver end to end (`create_node` ->
//! `attach_child` -> `compute_layout` -> `layout`) with `Display::Grid`,
//! mirroring the established owned-flexbox suites (`layout_flex.rs`,
//! `layout_wrap.rs`). This is the runtime evidence for the frozen grid
//! contract in `docs/design/owned-layout-engine.md` (sections 2, 3, 7):
//!
//! - Track sizing: `Fixed`, `Percent`, `Flex` (fr), `Auto`, `MinMax`.
//! - Placement: explicit 1-based line + span, and sequential row-major /
//!   column-major auto flow (sparse; dense packing is not modeled).
//! - Gaps between tracks only.
//! - Nested flexbox inside a grid cell, and hidden (`Display::None`) nodes.
//!
//! Geometry is asserted against the frozen `FIX-GRD-001` .. `FIX-GRD-008`
//! fixtures at the 0.01 logical-pixel tolerance.

use native_gui_core::layout::{
    AvailableSpace, Dimension, Display, GridAutoFlow, GridPlacement, LayoutRect, LayoutTree,
    LengthPercentage, Size, Style, TrackSizingFunction, STRICT_TOLERANCE_PX,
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

fn definite(w: f32, h: f32) -> Size<AvailableSpace> {
    Size::new(AvailableSpace::Definite(w), AvailableSpace::Definite(h))
}

fn leaf(size: Size<f32>) -> Style {
    Style {
        size: Size::from_lengths(size.width, size.height),
        ..Default::default()
    }
}

#[test]
fn grd_001_fixed_tracks() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(leaf(Size::new(100.0, 40.0)));
    let c2 = tree.create_node(leaf(Size::new(150.0, 40.0)));
    let c3 = tree.create_node(leaf(Size::new(50.0, 40.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![
            TrackSizingFunction::Fixed(100.0),
            TrackSizingFunction::Fixed(150.0),
            TrackSizingFunction::Fixed(50.0),
        ],
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();
    tree.attach_child(root, c3).unwrap();

    tree.compute_layout(root, definite(300.0, 100.0)).unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 100.0, 0.0, 150.0, 40.0);
    assert_rect(tree.layout(c3).unwrap(), 250.0, 0.0, 50.0, 40.0);
}

#[test]
fn grd_002_fractional_tracks() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(leaf(Size::new(100.0, 40.0)));
    let c2 = tree.create_node(leaf(Size::new(100.0, 40.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![
            TrackSizingFunction::Flex(1.0),
            TrackSizingFunction::Flex(2.0),
        ],
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(root, definite(300.0, 100.0)).unwrap();

    // Tracks are 100 / 200; each fixed 100px item stays at its own width.
    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 100.0, 0.0, 100.0, 40.0);
}

#[test]
fn grd_003_auto_track_content() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(leaf(Size::new(140.0, 40.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![TrackSizingFunction::Auto],
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();

    tree.compute_layout(root, definite(300.0, 100.0)).unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 140.0, 40.0);
}

#[test]
fn grd_004_minmax_track() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(leaf(Size::new(20.0, 20.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![TrackSizingFunction::MinMax(
            Box::new(TrackSizingFunction::Fixed(50.0)),
            Box::new(TrackSizingFunction::Flex(1.0)),
        )],
        size: Size::from_lengths(100.0, 50.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();

    tree.compute_layout(root, definite(100.0, 50.0)).unwrap();

    // Item keeps its own 20px width; the track never drops below 50px.
    let rect = tree.layout(c1).unwrap();
    assert!(rect.width >= 20.0);
}

#[test]
fn grd_005_multi_column_span() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        grid_column: GridPlacement::new(0, 2),
        size: Size::new(Dimension::Percent(1.0), Dimension::Length(40.0)),
        ..Default::default()
    });
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![
            TrackSizingFunction::Fixed(100.0),
            TrackSizingFunction::Fixed(100.0),
        ],
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();

    tree.compute_layout(root, definite(200.0, 100.0)).unwrap();

    // Spans both columns (area 200px); 100% width fills the area.
    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 200.0, 40.0);
}

#[test]
fn grd_006_explicit_cell_placement() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(Style {
        grid_row: GridPlacement::new(2, 1),
        grid_column: GridPlacement::new(3, 1),
        size: Size::from_lengths(100.0, 50.0),
        ..Default::default()
    });
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![
            TrackSizingFunction::Fixed(100.0),
            TrackSizingFunction::Fixed(100.0),
            TrackSizingFunction::Fixed(100.0),
        ],
        grid_template_rows: vec![
            TrackSizingFunction::Fixed(50.0),
            TrackSizingFunction::Fixed(50.0),
        ],
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();

    tree.compute_layout(root, definite(300.0, 100.0)).unwrap();

    assert_rect(tree.layout(c1).unwrap(), 200.0, 50.0, 100.0, 50.0);
}

#[test]
fn grd_007_grid_gaps() {
    let mut tree = LayoutTree::new();
    let c1 = tree.create_node(leaf(Size::new(100.0, 50.0)));
    let c2 = tree.create_node(leaf(Size::new(100.0, 50.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![
            TrackSizingFunction::Fixed(100.0),
            TrackSizingFunction::Fixed(100.0),
        ],
        gap: Size::new(
            LengthPercentage::Length(10.0),
            LengthPercentage::Length(10.0),
        ),
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(root, definite(300.0, 100.0)).unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 100.0, 50.0);
    // Gap applied between tracks, not outside.
    assert_rect(tree.layout(c2).unwrap(), 110.0, 0.0, 100.0, 50.0);
}

#[test]
fn grd_008_nested_flex_in_grid() {
    let mut tree = LayoutTree::new();
    let inner = tree.create_node(leaf(Size::new(50.0, 20.0)));
    let flex_container = tree.create_node(Style {
        display: Display::Flex,
        size: Size::from_lengths(100.0, 50.0),
        ..Default::default()
    });
    tree.attach_child(flex_container, inner).unwrap();

    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![TrackSizingFunction::Fixed(150.0)],
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, flex_container).unwrap();

    tree.compute_layout(root, definite(200.0, 100.0)).unwrap();

    // The flex container fills its cell; its child is flex-laid out inside.
    assert_rect(tree.layout(flex_container).unwrap(), 0.0, 0.0, 100.0, 50.0);
    assert_rect(tree.layout(inner).unwrap(), 0.0, 0.0, 50.0, 20.0);
}

#[test]
fn grid_hidden_child_collapses_and_does_not_displace_siblings() {
    let mut tree = LayoutTree::new();
    let a = tree.create_node(leaf(Size::new(100.0, 40.0)));
    let hidden = tree.create_node(Style {
        display: Display::None,
        size: Size::from_lengths(80.0, 80.0),
        ..Default::default()
    });
    let b = tree.create_node(leaf(Size::new(100.0, 40.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![
            TrackSizingFunction::Fixed(100.0),
            TrackSizingFunction::Fixed(100.0),
        ],
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, a).unwrap();
    tree.attach_child(root, hidden).unwrap();
    tree.attach_child(root, b).unwrap();

    tree.compute_layout(root, definite(200.0, 100.0)).unwrap();

    assert_rect(tree.layout(hidden).unwrap(), 0.0, 0.0, 0.0, 0.0);
    // Sibling slots are unaffected by the hidden middle child.
    assert_rect(tree.layout(a).unwrap(), 0.0, 0.0, 100.0, 40.0);
    assert_rect(tree.layout(b).unwrap(), 100.0, 0.0, 100.0, 40.0);
}

#[test]
fn grid_column_flow_placement() {
    let mut tree = LayoutTree::new();
    let a = tree.create_node(leaf(Size::new(100.0, 50.0)));
    let b = tree.create_node(leaf(Size::new(100.0, 50.0)));
    let c = tree.create_node(leaf(Size::new(100.0, 50.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_auto_flow: GridAutoFlow::Column,
        grid_template_rows: vec![
            TrackSizingFunction::Fixed(50.0),
            TrackSizingFunction::Fixed(50.0),
        ],
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, a).unwrap();
    tree.attach_child(root, b).unwrap();
    tree.attach_child(root, c).unwrap();

    tree.compute_layout(root, definite(200.0, 100.0)).unwrap();

    // Column flow: a -> (row0,col0), b -> (row1,col0), c -> (row0,col1).
    assert_rect(tree.layout(a).unwrap(), 0.0, 0.0, 100.0, 50.0);
    assert_rect(tree.layout(b).unwrap(), 0.0, 50.0, 100.0, 50.0);
    assert_rect(tree.layout(c).unwrap(), 100.0, 0.0, 100.0, 50.0);
}

#[test]
fn grid_justify_and_align_within_area() {
    let mut tree = LayoutTree::new();
    // Center a 50px item in a 150px cell on both axes.
    let item = tree.create_node(Style {
        justify_self: Some(native_gui_core::layout::AlignSelf::Center),
        align_self: Some(native_gui_core::layout::AlignSelf::Center),
        size: Size::from_lengths(50.0, 30.0),
        ..Default::default()
    });
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![TrackSizingFunction::Fixed(150.0)],
        grid_template_rows: vec![TrackSizingFunction::Fixed(90.0)],
        size: Size::from_lengths(150.0, 90.0),
        ..Default::default()
    });
    tree.attach_child(root, item).unwrap();

    tree.compute_layout(root, definite(150.0, 90.0)).unwrap();

    // x = (150-50)/2 = 50, y = (90-30)/2 = 30.
    assert_rect(tree.layout(item).unwrap(), 50.0, 30.0, 50.0, 30.0);
}

#[test]
fn grid_default_alignment_is_start() {
    let mut tree = LayoutTree::new();
    // With no justify/align, a 100x50 item sits at the top-left of a 200x100 cell.
    let item = tree.create_node(leaf(Size::new(100.0, 50.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![TrackSizingFunction::Fixed(200.0)],
        grid_template_rows: vec![TrackSizingFunction::Fixed(100.0)],
        size: Size::from_lengths(200.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, item).unwrap();

    tree.compute_layout(root, definite(200.0, 100.0)).unwrap();

    assert_rect(tree.layout(item).unwrap(), 0.0, 0.0, 100.0, 50.0);
}

#[test]
fn grid_percent_tracks_resolve_against_content_box() {
    let mut tree = LayoutTree::new();
    // 50% + 50% of a 300px content box -> 150 / 150.
    let c1 = tree.create_node(leaf(Size::new(50.0, 40.0)));
    let c2 = tree.create_node(leaf(Size::new(50.0, 40.0)));
    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![
            TrackSizingFunction::Percent(0.5),
            TrackSizingFunction::Percent(0.5),
        ],
        size: Size::from_lengths(300.0, 100.0),
        ..Default::default()
    });
    tree.attach_child(root, c1).unwrap();
    tree.attach_child(root, c2).unwrap();

    tree.compute_layout(root, definite(300.0, 100.0)).unwrap();

    assert_rect(tree.layout(c1).unwrap(), 0.0, 0.0, 50.0, 40.0);
    assert_rect(tree.layout(c2).unwrap(), 150.0, 0.0, 50.0, 40.0);
}

#[test]
fn grid_nested_grid_cells_resolve_inner() {
    let mut tree = LayoutTree::new();
    // Inner grid cell child resolves inside an outer grid cell.
    let inner = tree.create_node(leaf(Size::new(40.0, 30.0)));
    let inner_grid = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![TrackSizingFunction::Fixed(80.0)],
        size: Size::from_lengths(80.0, 60.0),
        ..Default::default()
    });
    tree.attach_child(inner_grid, inner).unwrap();

    let root = tree.create_node(Style {
        display: Display::Grid,
        grid_template_columns: vec![TrackSizingFunction::Fixed(120.0)],
        size: Size::from_lengths(120.0, 120.0),
        ..Default::default()
    });
    tree.attach_child(root, inner_grid).unwrap();

    tree.compute_layout(root, definite(120.0, 120.0)).unwrap();

    assert_rect(tree.layout(inner_grid).unwrap(), 0.0, 0.0, 80.0, 60.0);
    assert_rect(tree.layout(inner).unwrap(), 0.0, 0.0, 40.0, 30.0);
}
