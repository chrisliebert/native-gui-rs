//! Shared "input row + split pane (grid | details)" shell for the layout
//! regression tests (found while dogfooding), used by the Mock and GTK suites.
#![allow(dead_code)]

use native_gui::prelude::*;

pub struct Shell {
    pub window: WidgetId,
    pub add_row: WidgetId,
    pub input: WidgetId,
    pub add: WidgetId,
    pub split: WidgetId,
    pub grid: WidgetId,
    pub details: WidgetId,
    pub notes: WidgetId,
    pub delete: WidgetId,
    pub status: WidgetId,
}

/// The dogfood app's shell, with no `set_min_size` anywhere.
pub fn build_shell<B: Backend>(ui: &mut Ui<B>) -> GuiResult<Shell> {
    let window = ui.create(WidgetKind::Window, Some("Layout"))?;
    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 8)?;
    ui.set_container_gap(root, 6)?;
    ui.attach(window, root)?;

    let add_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(add_row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(add_row, 6)?;
    let input = ui.create(WidgetKind::TextInput, None)?;
    ui.set_flex_grow(input, 1.0)?;
    let status_choice = ui.create(WidgetKind::ComboBox, Some("Wishlist|Applied"))?;
    let add = ui.create(WidgetKind::Button, Some("Add"))?;
    ui.attach(root, add_row)?;
    ui.attach(add_row, input)?;
    ui.attach(add_row, status_choice)?;
    ui.attach(add_row, add)?;

    let split = ui.create_with(WidgetKind::SplitPane, |spec| {
        spec.container_direction = Some(ContainerDirection::Horizontal);
        spec.split_ratio = Some(60);
    })?;
    ui.set_flex_grow(split, 1.0)?;
    ui.attach(root, split)?;
    let grid = ui.create(WidgetKind::DataGrid, None)?;
    ui.set_flex_grow(grid, 1.0)?;
    ui.attach(split, grid)?;
    let details = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(details, ContainerDirection::Vertical)?;
    ui.set_container_padding(details, 8)?;
    ui.set_container_gap(details, 6)?;
    ui.set_flex_grow(details, 1.0)?;
    ui.attach(split, details)?;
    let title = ui.create(WidgetKind::Label, Some("No job selected"))?;
    let notes = ui.create(WidgetKind::TextArea, None)?;
    ui.set_flex_grow(notes, 1.0)?;
    let delete = ui.create(WidgetKind::Button, Some("Delete job"))?;
    ui.attach(details, title)?;
    ui.attach(details, notes)?;
    ui.attach(details, delete)?;

    let status = ui.create(WidgetKind::Label, Some("Ready"))?;
    ui.attach(root, status)?;
    ui.set_layout_root(window)?;
    Ok(Shell {
        window,
        add_row,
        input,
        add,
        split,
        grid,
        details,
        notes,
        delete,
        status,
    })
}

pub fn assert_shell_layout<B: Backend>(ui: &Ui<B>, shell: &Shell) {
    let rect = |id| ui.layout_rect(id).expect("layout rect");
    let (row, input, add) = (rect(shell.add_row), rect(shell.input), rect(shell.add));
    assert!(row.height > 0.0, "the input row must not collapse: {row:?}");
    assert!(
        row.height >= input.height && row.height >= add.height,
        "the row is as tall as its tallest control: row {row:?}, input {input:?}, add {add:?}"
    );
    let split = rect(shell.split);
    assert!(
        split.y >= row.y + row.height,
        "the split pane starts below the row: row {row:?}, split {split:?}"
    );
    let status = rect(shell.status);
    assert!(
        status.y >= split.y + split.height,
        "the status bar sits below the split pane: split {split:?}, status {status:?}"
    );
    let (grid, details) = (rect(shell.grid), rect(shell.details));
    assert_eq!(grid.height, split.height, "the grid pane fills the split");
    assert_eq!(
        details.height, split.height,
        "the details pane stretches to the split height"
    );
    let (notes, delete) = (rect(shell.notes), rect(shell.delete));
    assert!(
        notes.height > 100.0,
        "flex_grow on the notes editor takes the free height: {notes:?}"
    );
    assert!(
        delete.y + delete.height <= details.height,
        "the delete button stays inside the details pane: {delete:?} in {details:?}"
    );
    let _ = shell.window;
}
