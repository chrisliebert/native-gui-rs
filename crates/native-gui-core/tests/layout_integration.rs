//! Integration tests for Ui layout engine integration and owned solver (B-1095 / B-1080).
//!
//! Validates:
//! - Sizing and styling synchronization across `Ui`, `WidgetSpec`, and `LayoutTree`.
//! - Full widget tree lifecycle (create, attach, reparent, detach, show, hide, remove) maintaining tree invariants.
//! - `compute_layout` execution with container direction, gap, padding, and flex grow.
//! - Collapsing hidden widgets during layout.

use native_gui_core::layout::{Dimension, LengthPercentage, Rect, Size, Style};
use native_gui_core::ui::Ui;
use native_gui_core::widgets::{ContainerDirection, WidgetKind};
use native_gui_mock::MockBackend;

#[test]
fn test_lifecycle_tree_synchronization() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    // Create
    let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let btn1 = ui.create(WidgetKind::Button, Some("1")).unwrap();
    let btn2 = ui.create(WidgetKind::Button, Some("2")).unwrap();

    assert!(ui.layout_nodes.contains_key(&window));
    assert!(ui.layout_nodes.contains_key(&container));
    assert!(ui.layout_nodes.contains_key(&btn1));
    assert!(ui.layout_nodes.contains_key(&btn2));

    // Attach
    ui.attach(window, container).unwrap();
    ui.attach(container, btn1).unwrap();
    ui.attach(container, btn2).unwrap();

    let c_node = ui.layout_nodes[&container];
    let b1_node = ui.layout_nodes[&btn1];
    let b2_node = ui.layout_nodes[&btn2];

    assert_eq!(ui.layout_tree.parent(b1_node).unwrap(), Some(c_node));
    assert_eq!(ui.layout_tree.parent(b2_node).unwrap(), Some(c_node));
    assert_eq!(
        ui.layout_tree.children(c_node).unwrap(),
        &[b1_node, b2_node]
    );

    // Show / Hide
    ui.hide(btn1).unwrap();
    assert_eq!(
        ui.layout_tree.style(b1_node).unwrap().display,
        native_gui_core::layout::Display::None
    );

    ui.show(btn1).unwrap();
    assert_eq!(
        ui.layout_tree.style(b1_node).unwrap().display,
        native_gui_core::layout::Display::Flex
    );

    // Reparent
    let panel = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, panel).unwrap();
    let p_node = ui.layout_nodes[&panel];

    ui.reparent(btn2, panel).unwrap();
    assert_eq!(ui.layout_tree.parent(b2_node).unwrap(), Some(p_node));
    assert_eq!(ui.layout_tree.children(c_node).unwrap(), &[b1_node]);
    assert_eq!(ui.layout_tree.children(p_node).unwrap(), &[b2_node]);

    // Remove
    ui.remove(panel).unwrap();
    assert!(!ui.layout_nodes.contains_key(&panel));
    assert!(!ui.layout_nodes.contains_key(&btn2));
    assert!(!ui.layout_tree.contains(p_node));
    assert!(!ui.layout_tree.contains(b2_node));
}

#[test]
fn test_style_mutation_synchronization() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let container = ui.create(WidgetKind::Container, None).unwrap();
    let node = ui.layout_nodes[&container];

    // Fresh container defaults to vertical (Column) in layout tree
    assert_eq!(
        ui.layout_tree.style(node).unwrap().flex_direction,
        native_gui_core::layout::FlexDirection::Column
    );

    // Direction
    ui.set_container_direction(container, ContainerDirection::Horizontal)
        .unwrap();
    assert_eq!(
        ui.layout_tree.style(node).unwrap().flex_direction,
        native_gui_core::layout::FlexDirection::Row
    );

    ui.set_container_direction(container, ContainerDirection::Vertical)
        .unwrap();
    assert_eq!(
        ui.layout_tree.style(node).unwrap().flex_direction,
        native_gui_core::layout::FlexDirection::Column
    );

    // Gap
    ui.set_container_gap(container, 16).unwrap();
    assert_eq!(
        ui.layout_tree.style(node).unwrap().gap,
        Size {
            width: LengthPercentage::length(16.0),
            height: LengthPercentage::length(16.0),
        }
    );

    // Padding
    ui.set_container_padding(container, 12).unwrap();
    assert_eq!(
        ui.layout_tree.style(node).unwrap().padding,
        Rect {
            left: LengthPercentage::length(12.0),
            right: LengthPercentage::length(12.0),
            top: LengthPercentage::length(12.0),
            bottom: LengthPercentage::length(12.0),
        }
    );

    // Flex grow
    let btn = ui.create(WidgetKind::Button, Some("Grow")).unwrap();
    let btn_node = ui.layout_nodes[&btn];
    ui.set_flex_grow(btn, 2.5).unwrap();
    assert_eq!(ui.layout_tree.style(btn_node).unwrap().flex_grow, 2.5);
    assert_eq!(ui.flex_grow(btn).unwrap(), 2.5);

    // Preferred width
    ui.set_preferred_width(btn, 120).unwrap();
    assert_eq!(
        ui.layout_tree.style(btn_node).unwrap().min_size.width,
        Dimension::length(120.0)
    );
    assert_eq!(ui.preferred_width(btn).unwrap(), Some(120));

    // set_layout_style
    let mut custom_style = Style::default();
    custom_style.flex_grow = 3.0;
    custom_style.size = Size::from_lengths(200.0, 50.0);
    ui.set_layout_style(btn, custom_style).unwrap();

    let queried = ui.layout_style(btn).unwrap();
    assert_eq!(queried.flex_grow, 3.0);
    assert_eq!(queried.size.width, Dimension::length(200.0));
    assert_eq!(queried.size.height, Dimension::length(50.0));
}

#[test]
fn test_compute_layout_owned_engine_basic_flex() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let b1 = ui.create(WidgetKind::Button, Some("B1")).unwrap();
    let b2 = ui.create(WidgetKind::Button, Some("B2")).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, b1).unwrap();
    ui.attach(container, b2).unwrap();

    ui.set_container_direction(container, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(container, 10).unwrap();
    ui.set_container_padding(container, 5).unwrap();

    ui.set_size(b1, 50, 40).unwrap();
    ui.set_size(b2, 70, 40).unwrap();

    ui.compute_layout(window, 400.0, 300.0).unwrap();

    let r_c = ui.layout_rect(container).unwrap();
    let r_b1 = ui.layout_rect(b1).unwrap();
    let r_b2 = ui.layout_rect(b2).unwrap();

    // Container auto-expands to fill the window
    assert_eq!(r_c.width, 400.0);
    assert_eq!(r_c.height, 300.0);

    // Button 1 at padding offset (5, 5)
    assert_eq!(r_b1.x, 5.0);
    assert_eq!(r_b1.y, 5.0);
    assert_eq!(r_b1.width, 50.0);
    assert_eq!(r_b1.height, 40.0);

    // Button 2 after b1 + gap (5 + 50 + 10 = 65, 5)
    assert_eq!(r_b2.x, 65.0);
    assert_eq!(r_b2.y, 5.0);
    assert_eq!(r_b2.width, 70.0);
    assert_eq!(r_b2.height, 40.0);

    // WidgetSpec size and position mirrored
    let spec_b1 = ui.widget(b1).unwrap();
    assert_eq!(spec_b1.size, Some((50, 40)));
    assert_eq!(spec_b1.position, Some((5, 5)));

    let spec_b2 = ui.widget(b2).unwrap();
    assert_eq!(spec_b2.size, Some((70, 40)));
    assert_eq!(spec_b2.position, Some((65, 5)));
}

#[test]
fn test_compute_layout_owned_flex_grow_distribution() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let left_pane = ui.create(WidgetKind::Container, None).unwrap();
    let right_pane = ui.create(WidgetKind::Container, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, left_pane).unwrap();
    ui.attach(container, right_pane).unwrap();

    ui.set_container_direction(container, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(container, 0).unwrap();
    ui.set_container_padding(container, 0).unwrap();

    // Left pane has flex_grow 1.0, right pane has flex_grow 3.0
    ui.set_flex_grow(left_pane, 1.0).unwrap();
    ui.set_flex_grow(right_pane, 3.0).unwrap();

    ui.compute_layout(window, 400.0, 200.0).unwrap();

    let r_l = ui.layout_rect(left_pane).unwrap();
    let r_r = ui.layout_rect(right_pane).unwrap();

    assert_eq!(r_l.x, 0.0);
    assert_eq!(r_l.width, 100.0);
    assert_eq!(r_l.height, 200.0);

    assert_eq!(r_r.x, 100.0);
    assert_eq!(r_r.width, 300.0);
    assert_eq!(r_r.height, 200.0);
}

#[test]
fn test_compute_layout_hidden_widget_collapses() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let b1 = ui.create(WidgetKind::Button, Some("B1")).unwrap();
    let b2 = ui.create(WidgetKind::Button, Some("B2")).unwrap();
    let b3 = ui.create(WidgetKind::Button, Some("B3")).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, b1).unwrap();
    ui.attach(container, b2).unwrap();
    ui.attach(container, b3).unwrap();

    ui.set_container_direction(container, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(container, 10).unwrap();
    ui.set_container_padding(container, 0).unwrap();

    ui.set_size(b1, 50, 30).unwrap();
    ui.set_size(b2, 50, 30).unwrap();
    ui.set_size(b3, 50, 30).unwrap();

    ui.hide(b2).unwrap();

    ui.compute_layout(window, 300.0, 100.0).unwrap();

    let r_b1 = ui.layout_rect(b1).unwrap();
    let r_b3 = ui.layout_rect(b3).unwrap();
    assert_eq!(r_b1.x, 0.0);
    assert_eq!(r_b1.width, 50.0);

    // b2 is collapsed; b3 follows directly after b1 + gap
    assert_eq!(r_b3.x, 60.0);
    assert_eq!(r_b3.width, 50.0);

    let spec_b2 = ui.widget(b2).unwrap();
    assert_eq!(spec_b2.size, Some((0, 0)));
}
