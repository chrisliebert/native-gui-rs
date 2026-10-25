//! Dogfood report #2: containers are measured from their children and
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
