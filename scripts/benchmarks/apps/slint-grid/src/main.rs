//! Slint data-grid comparator (B-1640).
//!
//! Slint's `StandardTableView` has no in-place editing, so this uses the
//! pattern the Slint docs suggest for custom tables: a sticky header row and
//! a `ListView` whose rows are small components. `ListView` instantiates only
//! the rows in view (it virtualizes). Cells are 120x24 with 12 px Segoe UI on
//! the light palette. Mouse down selects the row, F2 puts a `LineEdit` over
//! the clicked cell, Enter commits and Escape cancels.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../grid_dataset.rs"]
mod grid_dataset;

use slint::{Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;

slint::slint! {
    #[edition = "1.19"]
    import { ListView, LineEdit, Palette } from "std-widgets.slint";

    export component GridWindow inherits Window {
        in property <string> window-title;
        in property <[string]> columns;
        in property <[[string]]> rows;
        in-out property <int> selected-row: -1;
        in-out property <int> selected-col: 0;
        in-out property <int> edit-row: -1;
        in-out property <int> edit-col: -1;
        callback commit(int, int, string);

        title: window-title;
        preferred-width: 1000px;
        preferred-height: 640px;
        min-width: 1000px;
        max-width: 1000px;
        min-height: 640px;
        max-height: 640px;
        default-font-family: "Segoe UI";
        default-font-size: 12px;
        background: white;
        init => {
            Palette.color-scheme = ColorScheme.light;
            scope.focus();
        }

        scope := FocusScope {
            key-pressed(event) => {
                if (root.edit-row < 0 && root.selected-row >= 0 && event.text == Key.F2) {
                    root.edit-row = root.selected-row;
                    root.edit-col = root.selected-col;
                    return accept;
                }
                if (root.edit-row >= 0 && event.text == Key.Escape) {
                    root.edit-row = -1;
                    scope.focus();
                    return accept;
                }
                reject
            }

            VerticalLayout {
                spacing: 0px;
                HorizontalLayout {
                    height: 24px;
                    spacing: 0px;
                    alignment: start;
                    for column in root.columns: Rectangle {
                        width: 120px;
                        background: #f0f0f0;
                        Text {
                            x: 4px;
                            width: parent.width - 8px;
                            height: parent.height;
                            text: column;
                            color: black;
                            vertical-alignment: center;
                            overflow: clip;
                        }
                        Rectangle { x: parent.width - 1px; width: 1px; background: #d9d9d9; }
                        Rectangle { y: parent.height - 1px; height: 1px; background: #d9d9d9; }
                    }
                }
                ListView {
                    for row[idx] in root.rows: Rectangle {
                        height: 24px;
                        background: idx == root.selected-row ? #b3d7ff : white;
                        HorizontalLayout {
                            spacing: 0px;
                            alignment: start;
                            for cell[c] in row: Rectangle {
                                width: 120px;
                                Text {
                                    x: 4px;
                                    width: parent.width - 8px;
                                    height: parent.height;
                                    text: cell;
                                    color: black;
                                    vertical-alignment: center;
                                    overflow: clip;
                                }
                                Rectangle { x: parent.width - 1px; width: 1px; background: #d9d9d9; }
                                Rectangle { y: parent.height - 1px; height: 1px; background: #d9d9d9; }
                                TouchArea {
                                    pointer-event(event) => {
                                        if (event.kind == PointerEventKind.down && root.edit-row < 0) {
                                            root.selected-row = idx;
                                            root.selected-col = c;
                                            scope.focus();
                                        }
                                    }
                                }
                                if root.edit-row == idx && root.edit-col == c: LineEdit {
                                    width: parent.width;
                                    height: parent.height;
                                    text: cell;
                                    init => {
                                        self.focus();
                                        self.select-all();
                                    }
                                    accepted(value) => {
                                        root.commit(idx, c, value);
                                        root.edit-row = -1;
                                        scope.focus();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn main() {
    let count = grid_dataset::row_count_from_args();
    let data = grid_dataset::rows(count);
    let digest = grid_dataset::dataset_digest(&data);

    let window = GridWindow::new().expect("create window");
    window.set_window_title(format!("{} {count} {digest}", grid_dataset::WINDOW_TITLE).into());
    let columns: Vec<SharedString> = grid_dataset::COLUMNS.iter().map(|c| (*c).into()).collect();
    window.set_columns(ModelRc::new(VecModel::from(columns)));
    let rows: Rc<VecModel<ModelRc<SharedString>>> = Rc::new(VecModel::from(
        data.into_iter()
            .map(|row| {
                let cells: Vec<SharedString> = row.into_iter().map(SharedString::from).collect();
                ModelRc::new(VecModel::from(cells))
            })
            .collect::<Vec<_>>(),
    ));
    window.set_rows(ModelRc::from(rows.clone()));
    window.on_commit(move |r, c, value| {
        if let Some(row) = rows.row_data(r as usize) {
            row.set_row_data(c as usize, value);
        }
    });
    window.run().expect("run");
}
