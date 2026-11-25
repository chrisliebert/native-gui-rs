//! Dogfooding: containers are measured from their children and
//! SplitPane panes stretch, so a typical "input row + split pane (grid |
//! details)" window needs no `set_min_size` pixel workarounds.
#![cfg(feature = "mock")]

use native_gui::backend::mock::MockBackend;
use native_gui::prelude::*;

#[path = "support/layout_shell.rs"]
mod layout_shell;
use layout_shell::{assert_shell_layout, build_shell};

#[test]
fn shell_layout_needs_no_min_size_on_mock() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::with_natural_sizes());
    let shell = build_shell(&mut ui)?;
    ui.show(shell.window)?;
    ui.compute_layout(shell.window, 900.0, 533.0)?;
    assert_shell_layout(&ui, &shell);

    // Mock natural sizes are deterministic, so exact geometry is assertable.
    assert_eq!(ui.layout_rect(shell.add_row)?.height, 32.0);
    assert_eq!(ui.layout_rect(shell.add_row)?.y, 8.0);
    assert_eq!(ui.layout_rect(shell.split)?.y, 8.0 + 32.0 + 6.0);
    Ok(())
}

#[test]
fn a_row_of_controls_is_as_tall_as_its_tallest_child() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::with_natural_sizes());
    let window = ui.create(WidgetKind::Window, Some("w"))?;
    let column = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(column, ContainerDirection::Vertical)?;
    let row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(row, ContainerDirection::Horizontal)?;
    ui.set_container_padding(row, 4)?;
    let area = ui.create(WidgetKind::TextArea, None)?; // 96 px natural height
    let ok = ui.create(WidgetKind::Button, Some("OK"))?; // 32 px
    let below = ui.create(WidgetKind::Label, Some("below"))?;
    ui.attach(window, column)?;
    ui.attach(column, row)?;
    ui.attach(row, area)?;
    ui.attach(row, ok)?;
    ui.attach(column, below)?;
    ui.set_layout_root(window)?;
    ui.compute_layout(window, 400.0, 300.0)?;
    assert_eq!(ui.layout_rect(row)?.height, 96.0 + 8.0);
    assert_eq!(ui.layout_rect(below)?.y, 96.0 + 8.0);
    Ok(())
}

#[test]
fn default_mock_reports_no_natural_size() {
    // Existing Mock layouts are unchanged unless the app opts in.
    assert!(!MockBackend::default().natural_sizes);
    assert!(MockBackend::with_natural_sizes().natural_sizes);
}

#[test]
fn debug_layout_dumps_the_computed_tree() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::with_natural_sizes());
    let shell = build_shell(&mut ui)?;
    ui.show(shell.window)?;
    ui.compute_layout(shell.window, 900.0, 533.0)?;
    let dump = ui.debug_layout(shell.window)?;
    let first = dump.lines().next().unwrap_or_default();
    assert!(
        first.starts_with(&format!("#{} Window", shell.window.0)),
        "{dump}"
    );
    let row_line = dump
        .lines()
        .find(|line| {
            line.trim_start()
                .starts_with(&format!("#{} Container", shell.add_row.0))
        })
        .expect("row listed");
    assert!(
        row_line.starts_with("    #"),
        "row is indented under root: {dump}"
    );
    assert!(row_line.ends_with("@(8, 8) 884x32"), "{row_line}");
    assert!(dump.contains("\"Delete job\""), "{dump}");
    assert!(dump.contains("grow=1"), "{dump}");
    assert!(!dump.contains("[ZERO-SIZE]"), "{dump}");
    assert!(ui.debug_layout(WidgetId(999_999)).is_err());
    Ok(())
}

#[test]
fn test_b1481_flow_container_wrapping_and_row_breakdown() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Flow Test"))?;

    // Create flow container with horizontal direction, wrap enabled, and 8px gap (B-1481)
    let flow = ui.create_flow_container(Some(window), 8)?;
    assert_eq!(
        ui.widget(flow).and_then(|spec| spec.container_wrap),
        Some(ContainerWrap::Wrap)
    );
    assert_eq!(
        ui.widget(flow).and_then(|spec| spec.container_direction),
        Some(ContainerDirection::Horizontal)
    );

    // Add 5 chips of 100x30 px
    let mut chips = Vec::new();
    for i in 0..5 {
        let chip = ui.create(WidgetKind::Button, Some(&format!("Tag {i}")))?;
        ui.set_size(chip, 100, 30)?;
        ui.attach(flow, chip)?;
        chips.push(chip);
    }

    ui.set_layout_root(window)?;

    // Container width is 250px:
    // Row 1: Chip 0 (100) + 8 gap + Chip 1 (100) = 208px <= 250px
    // Row 2: Chip 2 wraps! Chip 2 (100) + 8 gap + Chip 3 (100) = 208px <= 250px
    // Row 3: Chip 4 wraps!
    ui.compute_layout(window, 250.0, 500.0)?;

    let r0 = ui.layout_rect(chips[0])?;
    let r1 = ui.layout_rect(chips[1])?;
    let r2 = ui.layout_rect(chips[2])?;
    let r3 = ui.layout_rect(chips[3])?;
    let r4 = ui.layout_rect(chips[4])?;

    // Row 1 chips
    assert_eq!(r0.x, 0.0);
    assert_eq!(r0.y, 0.0);
    assert_eq!(r1.x, 108.0);
    assert_eq!(r1.y, 0.0);

    // Row 2 chips (wrapped onto line 2)
    assert_eq!(r2.x, 0.0);
    assert!(r2.y >= 30.0, "r2.y ({}) must wrap to at least y=30", r2.y);
    assert_eq!(r3.x, 108.0);
    assert_eq!(r3.y, r2.y);

    // Row 3 chip (wrapped onto line 3)
    assert_eq!(r4.x, 0.0);
    assert!(
        r4.y > r2.y,
        "r4.y ({}) must wrap to row 3 below row 2",
        r4.y
    );

    // Flow container layout height expands to enclose all 3 wrapped rows
    let flow_rect = ui.layout_rect(flow)?;
    assert!(
        flow_rect.height >= r4.y + 30.0,
        "flow container height ({}) must enclose row 3 (bottom {})",
        flow_rect.height,
        r4.y + 30.0
    );

    // Verify rejection on non-container widget
    let err = ui
        .set_container_wrap(chips[0], ContainerWrap::Wrap)
        .unwrap_err();
    assert_eq!(err, GuiError::UnsupportedWidget("set_container_wrap"));

    Ok(())
}

#[test]
fn test_b1481_declarative_flow_container_wrapping() -> GuiResult<()> {
    use native_gui_core::declarative::flow_container;

    let mut ui = Ui::new(MockBackend::default());
    let mut root_id = WidgetId(0);
    let mut c0_id = WidgetId(0);
    let mut c1_id = WidgetId(0);
    let mut c2_id = WidgetId(0);

    let mut tree = native_gui_core::declarative::Node::new(WidgetKind::Window).child(
        flow_container()
            .gap(6.0, 6.0)
            .bind(&mut root_id)
            .child(
                native_gui_core::declarative::Node::new(WidgetKind::Button)
                    .text("A")
                    .size(80.0, 24.0)
                    .bind(&mut c0_id),
            )
            .child(
                native_gui_core::declarative::Node::new(WidgetKind::Button)
                    .text("B")
                    .size(80.0, 24.0)
                    .bind(&mut c1_id),
            )
            .child(
                native_gui_core::declarative::Node::new(WidgetKind::Button)
                    .text("C")
                    .size(80.0, 24.0)
                    .bind(&mut c2_id),
            ),
    );

    let window = tree.mount(&mut ui, None)?;
    ui.set_layout_root(window)?;

    // Container width 150px:
    // A (80px) + 6px + B (80px) = 166px > 150px -> B wraps to line 2!
    ui.compute_layout(window, 150.0, 300.0)?;

    let r0 = ui.layout_rect(c0_id)?;
    let r1 = ui.layout_rect(c1_id)?;
    let r2 = ui.layout_rect(c2_id)?;

    assert_eq!(r0.y, 0.0);
    assert!(r1.y >= 24.0, "c1 wrapped to line 2");
    assert!(r2.y >= 48.0, "c2 wrapped to line 3");

    Ok(())
}

#[test]
fn test_b1490_spatial_focus_order_in_wrapping_container() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Focus Spatial Test"))?;
    let flow = ui.create_flow_container(Some(window), 8)?;

    // Create buttons out of reading order:
    // We attach button B_row2 first, then B_row1_left, then B_row1_right
    let b_row2 = ui.create(WidgetKind::Button, Some("Row2-Item"))?;
    let b_row1_left = ui.create(WidgetKind::Button, Some("Row1-Left"))?;
    let b_row1_right = ui.create(WidgetKind::Button, Some("Row1-Right"))?;

    // Set position and size manually to simulate 2D wrapping rows:
    // Row 1 (y=10): b_row1_left at x=10, b_row1_right at x=100
    // Row 2 (y=50): b_row2 at x=10
    ui.attach(flow, b_row1_left)?;
    ui.attach(flow, b_row1_right)?;
    ui.attach(flow, b_row2)?;

    ui.set_position(b_row1_left, 10, 10)?;
    ui.set_size(b_row1_left, 80, 24)?;

    ui.set_position(b_row1_right, 100, 10)?;
    ui.set_size(b_row1_right, 80, 24)?;

    ui.set_position(b_row2, 10, 50)?;
    ui.set_size(b_row2, 80, 24)?;

    // Creation order is [b_row2, b_row1_left, b_row1_right] because b_row2 had the lowest ID
    let creation_order = ui.focus_order();
    assert_eq!(creation_order, vec![b_row2, b_row1_left, b_row1_right]);

    // Spatial focus order must order by row 1 (left then right) followed by row 2!
    let spatial_order = ui.spatial_focus_order();
    assert_eq!(
        spatial_order,
        vec![b_row1_left, b_row1_right, b_row2],
        "spatial focus order must follow visual reading order (top-to-bottom, left-to-right)"
    );

    // Also verify declarative wrapping container with compute_layout
    use native_gui_core::declarative::flow_container;
    let mut root_flow = WidgetId(0);
    let mut f0 = WidgetId(0);
    let mut f1 = WidgetId(0);
    let mut f2 = WidgetId(0);

    let mut tree = native_gui_core::declarative::Node::new(WidgetKind::Window).child(
        flow_container()
            .gap(6.0, 6.0)
            .bind(&mut root_flow)
            .child(
                native_gui_core::declarative::Node::new(WidgetKind::Button)
                    .text("F0")
                    .size(80.0, 24.0)
                    .bind(&mut f0),
            )
            .child(
                native_gui_core::declarative::Node::new(WidgetKind::Button)
                    .text("F1")
                    .size(80.0, 24.0)
                    .bind(&mut f1),
            )
            .child(
                native_gui_core::declarative::Node::new(WidgetKind::Button)
                    .text("F2")
                    .size(80.0, 24.0)
                    .bind(&mut f2),
            ),
    );

    let win = tree.mount(&mut ui, None)?;
    ui.set_layout_root(win)?;
    ui.compute_layout(win, 150.0, 300.0)?;

    let flow_spatial = ui.spatial_focus_order();
    // Flow spatial focus order should order f0 (row 1), f1 (row 2), f2 (row 3)
    let flow_ids: Vec<WidgetId> = flow_spatial
        .into_iter()
        .filter(|id| [f0, f1, f2].contains(id))
        .collect();
    assert_eq!(flow_ids, vec![f0, f1, f2]);

    Ok(())
}
