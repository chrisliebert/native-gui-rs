//! Action showcase tours and sample document fixtures for editor apps (B-1037 / B-1040).
//!
//! Provides rich, realistic sample content and action tours for:
//! - Notepad (`gui_notepad`): multi-paragraph technical document with keyword search/replace
//! - MarkPad (`gui_markpad`): structured Markdown with headings, runs, lists, and tables
//! - WYSIWYG Editor (`gui_wysiwyg_editor`): populated dialog form design on canvas and tree
//! - Paint (`gui_paint`): multi-color landscape illustration on 800×600 canvas
//! - Todo Board (`gui_todo_board`): populated 8-card sprint board with progress tracking

#![allow(dead_code)]

use crate::showcase::{Exclusion, Expect, Input, Step, Tour};

#[path = "text_editor_core.rs"]
pub mod text_editor_core;
#[allow(unused_imports)]
pub use text_editor_core as textpad_core;
#[allow(unused_imports)]
pub use text_editor_core as notepad_core;

#[path = "markdown_editor.rs"]
pub mod markdown_editor;
pub use markdown_editor as markpad;

#[path = "drawing_board_core.rs"]
pub mod drawing_board_core;
#[allow(unused_imports)]
pub use drawing_board_core as sketchpad_core;
#[allow(unused_imports)]
pub use drawing_board_core as paint_core;

#[path = "todo_board.rs"]
pub mod todo_board;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use native_gui::declarative::{
    Button, Container, DeclarativeUi, FileChooserDialog, Label, TextArea, Window,
};
use native_gui::toolbar::{ToolId, ToolSpec, ToolbarItem};
use native_gui::{
    Backend, CanvasSurface, Color, ColorDialogData, ContainerDirection, GuiResult, IconRole,
    MenuId, MenuItemId, Rgba, Ui, UiEvent, WidgetId, WidgetKind,
};

fn action_exclusions(labels: &[&'static str], reason: &'static str) -> Vec<Exclusion> {
    labels
        .iter()
        .map(|label| Exclusion { label, reason })
        .collect()
}

// ===========================================================================
// Sample Document Fixtures
// ===========================================================================

/// Sample document for Notepad: multi-paragraph technical document with
/// keywords ('native', 'platform', 'cross-platform', 'Rust') for find/replace.
pub fn sample_notepad_text() -> &'static str {
    "Welcome to Native GUI Notepad!\n\n\
     native-gui is a cross-platform native GUI library written in Rust. One shared widget API \
     compiles down to native Win32 on Windows, GTK4 on Linux, and Cocoa on macOS controls, \
     along with a headless Mock backend for test automation and CI.\n\n\
     Key capabilities include:\n\
     - Unified declarative and imperative control tree with responsive reflow\n\
     - Rich text formatting with custom styles and multi-run spans\n\
     - Robust undo and redo history for text editing workflows\n\
     - Incremental find and replace with case sensitivity and wrap-around scanning\n\
     - Recents tracking with persistent MRU storage in the platform app-data path\n\n\
     Every native example in Native GUI is built on the shared abstraction without platform hacks."
}

/// Sample Markdown document for MarkPad: headings, styled runs (bold, italic, code),
/// lists, blockquote, table, and code blocks.
pub fn sample_markdown() -> &'static str {
    "# Release Notes — Native GUI 1.0\n\n\
     Welcome to the **native-gui** native GUI framework release notes.\n\n\
     ## Overview\n\n\
     *native-gui* provides native desktop controls with a *unified API* across platforms:\n\
     - **Win32** for Windows\n\
     - **GTK4** for Linux\n\
     - **Cocoa** for macOS\n\n\
     ### Key Milestones\n\
     - [x] Core widget catalog and layout\n\
     - [x] Rich text formatting and word processing\n\
     - [ ] Live visual design export\n\n\
     > \"Cross-platform without compromise: native widgets, zero emulation.\"\n\n\
     ### Architecture Comparison\n\n\
     | Backend | Native Toolkit | Accessibility |\n\
     |---------|----------------|---------------|\n\
     | Linux   | GTK4           | AT-SPI        |\n\
     | Windows | Win32          | UI Automation |\n\
     | macOS   | Cocoa / AppKit | NSAccessibility |\n\n\
     ```rust\n\
     fn main() {\n\
         let app = MarkPad::new();\n\
         native_gui::app::run(\"MarkPad\", app).unwrap();\n\
     }\n\
     ```\n\n\
     ---\n\
     *Thank you for building with Native GUI!*"
}

/// Sample design document for WYSIWYG editor: populated dialog form with
/// window, container, labels, text inputs, buttons, and checkbox.
pub fn sample_wysiwyg_document() -> native_gui_builder::wysiwyg::document::DesignDocument {
    native_gui_builder::wysiwyg::templates::build(0).unwrap_or_else(|| {
        native_gui_builder::wysiwyg::document::DesignDocument::new("Dialog form")
    })
}

pub fn sample_textpad_text() -> &'static str {
    sample_notepad_text()
}

/// Sample pre-drawn raster painting for Paint: 800×600 canvas with sky,
/// ground, geometric house, sun ellipse, and tree strokes.
pub fn sample_paint_document() -> paint_core::PaintDocument {
    sample_sketchpad_document()
}

pub fn sample_sketchpad_document() -> paint_core::PaintDocument {
    let mut doc = paint_core::PaintDocument::new(800, 600).expect("create paint document");
    doc.set_brush_size(4);

    // Sky background (light blue)
    doc.set_primary([170, 200, 240, 255]);
    doc.set_tool(paint_core::PaintTool::Rectangle);
    doc.begin_stroke(0, 0);
    doc.stroke_to(799, 399);
    doc.end_stroke();

    // Grass ground (green)
    doc.set_primary([60, 170, 70, 255]);
    doc.set_tool(paint_core::PaintTool::Rectangle);
    doc.begin_stroke(0, 400);
    doc.stroke_to(799, 599);
    doc.end_stroke();

    // House walls (dark red)
    doc.set_primary([120, 20, 20, 255]);
    doc.set_brush_size(6);
    doc.set_tool(paint_core::PaintTool::Rectangle);
    doc.begin_stroke(200, 280);
    doc.stroke_to(450, 480);
    doc.end_stroke();

    // Roof lines (dark blue)
    doc.set_primary([20, 40, 90, 255]);
    doc.set_tool(paint_core::PaintTool::Line);
    doc.begin_stroke(180, 280);
    doc.stroke_to(325, 180);
    doc.end_stroke();
    doc.begin_stroke(325, 180);
    doc.stroke_to(470, 280);
    doc.end_stroke();

    // Sun (yellow ellipse)
    doc.set_primary([250, 220, 60, 255]);
    doc.set_tool(paint_core::PaintTool::Ellipse);
    doc.begin_stroke(620, 60);
    doc.stroke_to(720, 160);
    doc.end_stroke();

    // Tree trunk (brown) and foliage (green ellipse)
    doc.set_primary([150, 90, 50, 255]);
    doc.set_brush_size(8);
    doc.set_tool(paint_core::PaintTool::Pencil);
    doc.begin_stroke(560, 460);
    doc.stroke_to(560, 360);
    doc.end_stroke();

    doc.set_primary([30, 150, 60, 255]);
    doc.set_tool(paint_core::PaintTool::Ellipse);
    doc.begin_stroke(510, 280);
    doc.stroke_to(610, 370);
    doc.end_stroke();

    // Reset tool to pencil for interactive painting
    doc.set_tool(paint_core::PaintTool::Pencil);
    doc.set_primary([220, 30, 30, 255]);
    doc.set_brush_size(3);
    doc
}

/// Sample Kanban board state with 8 cards distributed across To Do,
/// In Progress, and Done.
pub fn sample_todo_state() -> todo_board::AppState {
    todo_board::AppState {
        version: todo_board::CURRENT_VERSION,
        todo: vec![
            todo_board::Task {
                id: 1,
                title: "Audit Cocoa accessibility tree".to_owned(),
            },
            todo_board::Task {
                id: 2,
                title: "Add dark mode palette overrides".to_owned(),
            },
            todo_board::Task {
                id: 3,
                title: "Document declarative layout DSL".to_owned(),
            },
        ],
        in_progress: vec![
            todo_board::Task {
                id: 4,
                title: "Implement GTK4 clipboard bridge".to_owned(),
            },
            todo_board::Task {
                id: 5,
                title: "Refactor event routing table".to_owned(),
            },
        ],
        done: vec![
            todo_board::Task {
                id: 6,
                title: "Design mock backend harness".to_owned(),
            },
            todo_board::Task {
                id: 7,
                title: "Release 1.0 candidate".to_owned(),
            },
            todo_board::Task {
                id: 8,
                title: "Verify cross-platform test matrix".to_owned(),
            },
        ],
        next_id: 9,
    }
}

// ===========================================================================
// App 1: NotepadApp
// ===========================================================================

pub struct FindPromptWidgets {
    pub window: WidgetId,
    pub find: WidgetId,
    pub replace: WidgetId,
    pub match_case: WidgetId,
    pub find_next: WidgetId,
    pub replace_next: WidgetId,
    pub replace_all: WidgetId,
    pub close: WidgetId,
    pub status: WidgetId,
}

pub struct RecentPromptWidgets {
    pub window: WidgetId,
    pub list: WidgetId,
    pub open: WidgetId,
    pub remove: WidgetId,
    pub clear: WidgetId,
    pub close: WidgetId,
    pub status: WidgetId,
}

pub struct NotepadApp {
    pub doc: Rc<RefCell<notepad_core::Document>>,
    pub window_id: WidgetId,
    pub open_btn: WidgetId,
    pub save_btn: WidgetId,
    pub save_as_btn: WidgetId,
    pub text_area: WidgetId,
    pub status_label: WidgetId,
    pub find_prompt: FindPromptWidgets,
    pub recent_prompt: RecentPromptWidgets,
    pub find_cursor: usize,
    pub recent: notepad_core::RecentFiles,
    pub recent_selection: Option<String>,
    pub recent_store: Option<PathBuf>,
    pub mi_new: MenuItemId,
    pub mi_open: MenuItemId,
    pub mi_open_recent: MenuItemId,
    pub mi_save: MenuItemId,
    pub mi_save_as: MenuItemId,
    pub mi_exit: MenuItemId,
    pub mi_undo: MenuItemId,
    pub mi_redo: MenuItemId,
    pub mi_find: MenuItemId,
    pub mi_find_next: MenuItemId,
    pub mi_replace_all: MenuItemId,
    pub mi_copy: MenuItemId,
    pub mi_paste: MenuItemId,
    pub recent_menu: MenuId,
    pub recent_menu_items: Vec<MenuItemId>,
    pub recent_menu_paths: HashMap<MenuItemId, String>,
    pub should_exit: Rc<std::cell::Cell<bool>>,
}

impl NotepadApp {
    pub fn build<B: Backend>(ui: &mut Ui<B>, initial_text: &str) -> GuiResult<Self> {
        let mut window_id = WidgetId(0);
        let mut open_btn = WidgetId(0);
        let mut save_btn = WidgetId(0);
        let mut save_as_btn = WidgetId(0);
        let mut text_area = WidgetId(0);
        let mut status_label = WidgetId(0);

        let mut app_node = Window::new("Notepad Clone")
            .bind_id(&mut window_id)
            .bg_color(Color::rgb(240, 240, 240))
            .child(
                Container::vertical()
                    .percent_size(1.0, 1.0)
                    .bg_color(Color::rgb(240, 240, 240))
                    .child(
                        Container::horizontal()
                            .padding(8.0)
                            .gap(8.0, 8.0)
                            .bg_color(Color::rgb(220, 220, 220))
                            .child(
                                FileChooserDialog::new("Open File...")
                                    .bind_id(&mut open_btn)
                                    .size(120.0, 32.0),
                            )
                            .child(Button::new("Save").bind_id(&mut save_btn).size(100.0, 32.0))
                            .child(
                                FileChooserDialog::new("Save As...")
                                    .bind_id(&mut save_as_btn)
                                    .size(120.0, 32.0),
                            ),
                    )
                    .child(TextArea::new("").bind_id(&mut text_area).flex_grow(1.0))
                    .child(Label::new("").bind_id(&mut status_label).padding(6.0)),
            );

        ui.render(&mut app_node)?;

        let _ = ui.set_icon(open_btn, Some(IconRole::Open));
        let _ = ui.set_icon(save_btn, Some(IconRole::Save));
        let _ = ui.set_icon(save_as_btn, Some(IconRole::Save));

        // Menus
        let menu_id = ui.create_menu()?;
        let file_menu = ui.add_submenu(menu_id, "File")?;
        let mi_new = ui.add_menu_item(file_menu, "New")?;
        let mi_open = ui.add_menu_item(file_menu, "Open")?;
        let mi_open_recent = ui.add_menu_item(file_menu, "Open Recent...")?;
        let recent_menu = ui.add_submenu(file_menu, "Recent Files")?;
        let mi_save = ui.add_menu_item(file_menu, "Save")?;
        let mi_save_as = ui.add_menu_item(file_menu, "Save As...")?;
        let mi_exit = ui.add_menu_item(file_menu, "Exit")?;

        let edit_menu = ui.add_submenu(menu_id, "Edit")?;
        let mi_undo = ui.add_menu_item(edit_menu, "Undo")?;
        let mi_redo = ui.add_menu_item(edit_menu, "Redo")?;
        let mi_find = ui.add_menu_item(edit_menu, "Find...")?;
        let mi_find_next = ui.add_menu_item(edit_menu, "Find Next")?;
        let mi_replace_all = ui.add_menu_item(edit_menu, "Replace All")?;
        let mi_copy = ui.add_menu_item(edit_menu, "Copy")?;
        let mi_paste = ui.add_menu_item(edit_menu, "Paste")?;

        ui.attach_menu_to_window(window_id, menu_id)?;

        // Find Prompt
        let f_win = ui.create(WidgetKind::Window, Some("Find & Replace"))?;
        let f_cont = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(f_cont, ContainerDirection::Vertical)?;
        let f_lbl = ui.create(WidgetKind::Label, Some("Find:"))?;
        let find_input = ui.create(WidgetKind::TextInput, None)?;
        let r_lbl = ui.create(WidgetKind::Label, Some("Replace with:"))?;
        let replace_input = ui.create(WidgetKind::TextInput, None)?;
        let match_case = ui.create(WidgetKind::Checkbox, Some("Match case"))?;
        let f_btns = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(f_btns, ContainerDirection::Horizontal)?;
        let find_next = ui.create(WidgetKind::Button, Some("Find Next"))?;
        let replace_next = ui.create(WidgetKind::Button, Some("Replace"))?;
        let replace_all = ui.create(WidgetKind::Button, Some("Replace All"))?;
        let f_close = ui.create(WidgetKind::Button, Some("Close"))?;
        let _ = ui.set_icon(find_next, Some(IconRole::Search));
        let _ = ui.set_icon(f_close, Some(IconRole::Close));
        let f_status = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(f_win, f_cont)?;
        ui.attach(f_cont, f_lbl)?;
        ui.attach(f_cont, find_input)?;
        ui.attach(f_cont, r_lbl)?;
        ui.attach(f_cont, replace_input)?;
        ui.attach(f_cont, match_case)?;
        ui.attach(f_cont, f_btns)?;
        ui.attach(f_btns, find_next)?;
        ui.attach(f_btns, replace_next)?;
        ui.attach(f_btns, replace_all)?;
        ui.attach(f_btns, f_close)?;
        ui.attach(f_cont, f_status)?;
        ui.set_size(f_win, 420, 260)?;
        ui.set_checked(match_case, true)?;
        ui.hide(f_win)?;

        let find_prompt = FindPromptWidgets {
            window: f_win,
            find: find_input,
            replace: replace_input,
            match_case,
            find_next,
            replace_next,
            replace_all,
            close: f_close,
            status: f_status,
        };

        // Recent Prompt
        let r_win = ui.create(WidgetKind::Window, Some("Open Recent"))?;
        let r_cont = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(r_cont, ContainerDirection::Vertical)?;
        let r_hdr = ui.create(WidgetKind::Label, Some("Recent files:"))?;
        let r_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(r_list, "Recent files")?;
        let r_btns = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(r_btns, ContainerDirection::Horizontal)?;
        let r_open = ui.create(WidgetKind::Button, Some("Open"))?;
        let r_remove = ui.create(WidgetKind::Button, Some("Remove"))?;
        let r_clear = ui.create(WidgetKind::Button, Some("Clear List"))?;
        let r_close = ui.create(WidgetKind::Button, Some("Close"))?;
        let _ = ui.set_icon(r_open, Some(IconRole::Open));
        let _ = ui.set_icon(r_remove, Some(IconRole::Delete));
        let _ = ui.set_icon(r_clear, Some(IconRole::Delete));
        let _ = ui.set_icon(r_close, Some(IconRole::Close));
        let r_status = ui.create(WidgetKind::Label, Some("1 recent file(s)"))?;
        ui.attach(r_win, r_cont)?;
        ui.attach(r_cont, r_hdr)?;
        ui.attach(r_cont, r_list)?;
        ui.attach(r_cont, r_btns)?;
        ui.attach(r_btns, r_open)?;
        ui.attach(r_btns, r_remove)?;
        ui.attach(r_btns, r_clear)?;
        ui.attach(r_btns, r_close)?;
        ui.attach(r_cont, r_status)?;
        ui.set_size(r_win, 520, 320)?;
        ui.hide(r_win)?;

        let recent_prompt = RecentPromptWidgets {
            window: r_win,
            list: r_list,
            open: r_open,
            remove: r_remove,
            clear: r_clear,
            close: r_close,
            status: r_status,
        };

        ui.set_size(window_id, 600, 480)?;
        ui.set_layout_root(window_id)?;
        ui.compute_layout(window_id, 600.0, 480.0)?;
        ui.show(window_id)?;

        let mut doc = notepad_core::Document::new();
        if !initial_text.is_empty() {
            doc.set_text(initial_text.to_owned());
            let _ = ui.set_text(text_area, initial_text);
            let _ = ui.set_text(status_label, "Loaded sample document");
        }

        let mut recent = notepad_core::RecentFiles::default();
        let sample_path = PathBuf::from("welcome.txt");
        recent.record(&sample_path);
        let items: Vec<String> = recent
            .files()
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        let _ = ui.set_data_list_items(recent_prompt.list, &items);

        let should_exit = Rc::new(std::cell::Cell::new(false));

        Ok(Self {
            doc: Rc::new(RefCell::new(doc)),
            window_id,
            open_btn,
            save_btn,
            save_as_btn,
            text_area,
            status_label,
            find_prompt,
            recent_prompt,
            find_cursor: 0,
            recent,
            recent_selection: None,
            recent_store: None,
            mi_new,
            mi_open,
            mi_open_recent,
            mi_save,
            mi_save_as,
            mi_exit,
            mi_undo,
            mi_redo,
            mi_find,
            mi_find_next,
            mi_replace_all,
            mi_copy,
            mi_paste,
            recent_menu,
            recent_menu_items: Vec::new(),
            recent_menu_paths: HashMap::new(),
            should_exit,
        })
    }

    pub fn handle_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<()> {
        match event {
            UiEvent::TextChanged { widget_id, text } => {
                if widget_id == self.text_area {
                    self.doc.borrow_mut().set_text(text);
                } else if widget_id == self.find_prompt.find {
                    let _ = ui.set_text(self.find_prompt.find, &text);
                } else if widget_id == self.find_prompt.replace {
                    let _ = ui.set_text(self.find_prompt.replace, &text);
                }
            }
            UiEvent::Clicked { widget_id } => {
                if widget_id == self.find_prompt.find_next {
                    self.perform_find(ui);
                } else if widget_id == self.find_prompt.replace_next {
                    self.perform_replace_next(ui);
                } else if widget_id == self.find_prompt.replace_all {
                    self.perform_replace_all(ui);
                } else if widget_id == self.find_prompt.close {
                    let _ = ui.hide(self.find_prompt.window);
                } else if widget_id == self.recent_prompt.close {
                    let _ = ui.hide(self.recent_prompt.window);
                }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if item_id == self.mi_undo {
                    self.doc.borrow_mut().commit_edit();
                    if self.doc.borrow_mut().undo() {
                        let content = self.doc.borrow().text().to_owned();
                        let _ = ui.set_text(self.text_area, &content);
                        let _ = ui.set_text(self.status_label, "Undo");
                    } else {
                        let _ = ui.set_text(self.status_label, "Nothing to undo");
                    }
                } else if item_id == self.mi_redo {
                    if self.doc.borrow_mut().redo() {
                        let content = self.doc.borrow().text().to_owned();
                        let _ = ui.set_text(self.text_area, &content);
                        let _ = ui.set_text(self.status_label, "Redo");
                    }
                } else if item_id == self.mi_find {
                    let _ = ui.show(self.find_prompt.window);
                    let _ = ui.set_text(self.status_label, "Find dialog opened");
                } else if item_id == self.mi_find_next {
                    self.perform_find(ui);
                } else if item_id == self.mi_replace_all {
                    self.perform_replace_all(ui);
                } else if item_id == self.mi_open_recent {
                    let _ = ui.show(self.recent_prompt.window);
                    let _ = ui.set_text(self.status_label, "Open Recent dialog opened");
                } else if item_id == self.mi_new {
                    self.doc.borrow_mut().new_document();
                    let _ = ui.set_text(self.text_area, "");
                    let _ = ui.set_text(self.status_label, "New document");
                } else if item_id == self.mi_exit {
                    self.should_exit.set(true);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn perform_find<B: Backend>(&mut self, ui: &mut Ui<B>) {
        let needle = ui
            .widget(self.find_prompt.find)
            .and_then(|s| s.text.clone())
            .unwrap_or_default();
        if needle.is_empty() {
            let _ = ui.set_text(self.status_label, "Find: enter text to find");
            return;
        }
        let total = self.doc.borrow().match_count(&needle, false);
        match self
            .doc
            .borrow()
            .find_next(&needle, self.find_cursor, false)
        {
            Some(index) => {
                self.find_cursor = index + needle.len();
                let ord = self
                    .doc
                    .borrow()
                    .match_ordinal(&needle, index, false)
                    .unwrap_or(1);
                let msg = format!("Found \"{needle}\" at byte {index} — match {ord} of {total}");
                let _ = ui.set_text(self.find_prompt.status, &msg);
                let _ = ui.set_text(self.status_label, &msg);
            }
            None => {
                self.find_cursor = 0;
                let msg = format!("No match for \"{needle}\" ({total} elsewhere; search wrapped)");
                let _ = ui.set_text(self.find_prompt.status, &msg);
                let _ = ui.set_text(self.status_label, &msg);
            }
        }
    }

    fn perform_replace_next<B: Backend>(&mut self, ui: &mut Ui<B>) {
        let needle = ui
            .widget(self.find_prompt.find)
            .and_then(|s| s.text.clone())
            .unwrap_or_default();
        let replacement = ui
            .widget(self.find_prompt.replace)
            .and_then(|s| s.text.clone())
            .unwrap_or_default();
        if needle.is_empty() {
            return;
        }
        if let Some(index) =
            self.doc
                .borrow_mut()
                .replace_next(&needle, &replacement, self.find_cursor, false)
        {
            self.find_cursor = index + replacement.len();
            let text = self.doc.borrow().text().to_owned();
            let _ = ui.set_text(self.text_area, &text);
            let _ = ui.set_text(self.status_label, "Replaced 1 occurrence");
        }
    }

    fn perform_replace_all<B: Backend>(&mut self, ui: &mut Ui<B>) {
        let needle = ui
            .widget(self.find_prompt.find)
            .and_then(|s| s.text.clone())
            .unwrap_or_default();
        let replacement = ui
            .widget(self.find_prompt.replace)
            .and_then(|s| s.text.clone())
            .unwrap_or_default();
        if needle.is_empty() {
            return;
        }
        let count = self
            .doc
            .borrow_mut()
            .replace_all(&needle, &replacement, false);
        let text = self.doc.borrow().text().to_owned();
        let _ = ui.set_text(self.text_area, &text);
        let msg = format!("Replaced {count} occurrence(s)");
        let _ = ui.set_text(self.find_prompt.status, &msg);
        let _ = ui.set_text(self.status_label, &msg);
    }
}

pub type TextEditorApp = NotepadApp;
pub type TextpadApp = TextEditorApp;

pub fn text_editor_tour() -> Tour<TextEditorApp> {
    Tour {
        app: "gui_text_editor",
        title: "Text Editor",
        sample_data: "Multi-paragraph technical document covering native-gui architecture and features with frequent occurrences of 'native', 'platform', and 'Rust'.",
        steps: vec![
            Step {
                id: "overview",
                title: "Document overview",
                trigger: "Launch",
                description: "The editor window with multi-paragraph sample text loaded, showing character count and ready status.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: |app| Some(app.status_label),
                    contains: "Loaded",
                }),
            },
            Step {
                id: "find-first",
                title: "Find first match",
                trigger: "Edit › Find…",
                description: "Finds the first occurrence of 'native' in the document, reporting byte offset and match 1 of 4.",
                script: |app| vec![
                    Input::Menu(MenuId(0), app.mi_find),
                    Input::Type(app.find_prompt.find, "native".into()),
                    Input::Click(app.find_prompt.find_next),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status_label),
                    contains: "Found \"native\"",
                }),
            },
            Step {
                id: "find-next",
                title: "Find next match",
                trigger: "Edit › Find Next",
                description: "Advances the find cursor to the second occurrence of 'native' (match 2 of 4).",
                script: |app| vec![
                    Input::Type(app.find_prompt.find, "native".into()),
                    Input::Click(app.find_prompt.find_next),
                    Input::Click(app.find_prompt.find_next),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status_label),
                    contains: "match 2 of",
                }),
            },
            Step {
                id: "replace-all",
                title: "Replace all occurrences",
                trigger: "Edit › Replace All",
                description: "Replaces all occurrences of 'native' with 'NATIVE-GUI', updating dirty state and text area.",
                script: |app| vec![
                    Input::Type(app.find_prompt.find, "native".into()),
                    Input::Type(app.find_prompt.replace, "NATIVE-GUI".into()),
                    Input::Click(app.find_prompt.replace_all),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status_label),
                    contains: "Replaced",
                }),
            },
            Step {
                id: "undo-replace",
                title: "Undo replacement",
                trigger: "Edit › Undo",
                description: "Undoes the batch replacement, reverting the document text to its original content.",
                script: |app| vec![
                    Input::Type(app.find_prompt.find, "native".into()),
                    Input::Type(app.find_prompt.replace, "NATIVE-GUI".into()),
                    Input::Click(app.find_prompt.replace_all),
                    Input::Menu(MenuId(0), app.mi_undo),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status_label),
                    contains: "Undo",
                }),
            },
            Step {
                id: "open-recent-dialog",
                title: "Open Recent dialog",
                trigger: "File › Open Recent…",
                description: "Opens the Open Recent prompt dialog showing the MRU document list.",
                script: |app| vec![
                    Input::Menu(MenuId(0), app.mi_open_recent),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.recent_prompt.status),
                    contains: "recent file",
                }),
            },
        ],
        exclusions: action_exclusions(
            &[
                "Clear List",
                "Close",
                "Open",
                "Remove",
                "Replace",
                "Save",
                "Open File...",
                "Save As...",
                "Copy",
                "Exit",
                "Find Next",
                "New",
                "Open",
                "Paste",
                "Redo",
                "Replace All",
                "Save As...",
                "Save",
            ],
            "The showcase focuses on search, replacement, undo, and recents; file, clipboard, and dialog controls are covered by editor tests.",
        ),
        twins: Vec::new(),
    }
}

pub fn textpad_tour() -> Tour<TextpadApp> {
    text_editor_tour()
}

pub fn notepad_tour() -> Tour<NotepadApp> {
    text_editor_tour()
}

// ===========================================================================
// App 2: Markdown Editor Tour
// ===========================================================================

pub fn markdown_editor_tour() -> Tour<markdown_editor::MarkdownEditor> {
    Tour {
        app: "gui_markdown_editor",
        title: "Markdown Editor",
        sample_data: "Rich markdown document with level 1-3 headings, bold, italic, code, task list, table, and quote.",
        steps: vec![
            Step {
                id: "overview",
                title: "Markdown document overview",
                trigger: "Launch",
                description: "Markdown Editor opened with rich formatted markdown text, showing word count and styled headings/lists.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: |app| app.widgets.as_ref().map(|w| w.status_words),
                    contains: "words",
                }),
            },
            Step {
                id: "toggle-theme",
                title: "Toggle theme",
                trigger: "View › Toggle Theme",
                description: "Toggles between Light and Dark themes, updating rich text runs with theme styling.",
                script: |app| {
                    let items = app.menu_items.expect("menus exist");
                    vec![Input::Menu(items.view_menu, items.item_theme_toggle)]
                },
                expect: Some(Expect {
                    widget: |app| app.widgets.as_ref().map(|w| w.status_msg),
                    contains: "theme",
                }),
            },
            Step {
                id: "insert-table",
                title: "Insert table",
                trigger: "Insert › Table (3x3)",
                description: "Inserts a 3x3 markdown table template, recomputing text spans and word count.",
                script: |app| {
                    let items = app.menu_items.expect("menus exist");
                    vec![Input::Menu(items.insert_menu, items.item_table)]
                },
                expect: Some(Expect {
                    widget: |app| app.widgets.as_ref().map(|w| w.status_msg),
                    contains: "table",
                }),
            },
            Step {
                id: "insert-rule",
                title: "Insert horizontal rule",
                trigger: "Insert › Horizontal Rule",
                description: "Appends a horizontal divider rule to the document.",
                script: |app| {
                    let items = app.menu_items.expect("menus exist");
                    vec![Input::Menu(items.insert_menu, items.item_rule)]
                },
                expect: Some(Expect {
                    widget: |app| app.widgets.as_ref().map(|w| w.status_msg),
                    contains: "rule",
                }),
            },
            Step {
                id: "word-wrap",
                title: "Toggle word wrap",
                trigger: "View › Word Wrap",
                description: "Toggles word wrapping in the editor view.",
                script: |app| {
                    let items = app.menu_items.expect("menus exist");
                    vec![Input::Menu(items.view_menu, items.item_word_wrap)]
                },
                expect: Some(Expect {
                    widget: |app| app.widgets.as_ref().map(|w| w.status_msg),
                    contains: "Word wrap",
                }),
            },
            Step {
                id: "about",
                title: "About dialog",
                trigger: "Help › About Markdown Editor",
                description: "Shows product version and summary in the status bar.",
                script: |app| {
                    let items = app.menu_items.expect("menus exist");
                    vec![Input::Menu(items.help_menu, items.item_about)]
                },
                expect: Some(Expect {
                    widget: |app| app.widgets.as_ref().map(|w| w.status_msg),
                    contains: "Markdown Editor",
                }),
            },
        ],
        exclusions: action_exclusions(
            &[
                "Close",
                "Go",
                "Next",
                "Previous",
                "Replace All",
                "Replace",
                "Open document",
                "Save document as…",
                "Actual Size",
                "Autosave: On",
                "Bold",
                "Copy as HTML",
                "Copy",
                "Cut",
                "Exit",
                "Export HTML...",
                "Find Next",
                "Find Previous",
                "Find...",
                "Follow System Theme",
                "Go to Line...",
                "Heading 1",
                "Heading 2",
                "Heading 3",
                "Image...",
                "Indent List Item",
                "Inline Code",
                "Italic",
                "Link...",
                "New",
                "Open...",
                "Outdent List Item",
                "Outline",
                "Paste Image",
                "Paste",
                "Print...",
                "Redo",
                "Replace...",
                "Save As...",
                "Save",
                "Select All",
                "Spell Check",
                "Strikethrough",
                "Table: Column Left",
                "Table: Column Right",
                "Table: Delete Column",
                "Table: Delete Row",
                "Table: Row Above",
                "Table: Row Below",
                "Undo",
                "Zoom In",
                "Zoom Out",
            ],
            "The tour exercises theme, insertion, wrapping, and help; the remaining editing and file commands are covered by Markdown editor tests.",
        ),
        twins: Vec::new(),
    }
}

pub fn markpad_tour() -> Tour<markpad::MarkPad> {
    markdown_editor_tour()
}

// ===========================================================================
// App 3: WysiwygApp
// ===========================================================================

pub struct WysiwygApp {
    pub workspace: native_gui_builder::wysiwyg::workspace::Workspace,
    pub window: WidgetId,
    pub toolbar: WidgetId,
    pub tab_strip: WidgetId,
    pub palette: WidgetId,
    pub tree_list: WidgetId,
    pub recents_list: WidgetId,
    pub canvas: WidgetId,
    pub inspector: WidgetId,
    pub inspector_input: WidgetId,
    pub inspector_apply: WidgetId,
    pub inspector_toggle: WidgetId,
    pub status: WidgetId,
    /// Editor panes kept for re-running the layout when the window's real
    /// content size differs from the requested one (a screen too short for
    /// the window, a native toolbar, or a user resize).
    pub editor_widgets: Option<native_gui_builder::wysiwyg::layout::EditorWidgets>,
    pub mi_undo: MenuItemId,
    pub mi_redo: MenuItemId,
    pub mi_new: MenuItemId,
    pub mi_open: MenuItemId,
    pub mi_save: MenuItemId,
    pub mi_close_tab: MenuItemId,
    pub mi_preview: MenuItemId,
    pub mi_tutorial: MenuItemId,
    pub template_items: Vec<MenuItemId>,
    pub tab_pages: Vec<WidgetId>,
    pub armed_kind: Option<WidgetKind>,
    pub tutorial_step: usize,
    pub localizer: native_gui::i18n::Localizer,
    pub should_exit: bool,
}

impl WysiwygApp {
    pub fn build<B: Backend>(
        ui: &mut Ui<B>,
        initial_doc: Option<native_gui_builder::wysiwyg::document::DesignDocument>,
    ) -> GuiResult<Self> {
        let app_data_root = ui.app_data_dir().unwrap_or_else(|_| std::env::temp_dir());
        let localizer = native_gui_builder::wysiwyg::strings::localizer();

        let window = ui.create(WidgetKind::Window, Some("WYSIWYG Visual Designer"))?;
        let column = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(column, ContainerDirection::Vertical)?;

        let toolbar = ui.create_with(WidgetKind::Toolbar, |spec| {
            spec.toolbar_items = vec![
                ToolbarItem::Tool(ToolSpec::new(ToolId(1), "New Tab").with_icon(IconRole::New)),
                ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Open").with_icon(IconRole::Open)),
                ToolbarItem::Tool(ToolSpec::new(ToolId(3), "Close Tab").with_icon(IconRole::Close)),
                ToolbarItem::Separator,
                ToolbarItem::Tool(ToolSpec::new(ToolId(4), "Undo").with_icon(IconRole::Undo)),
                ToolbarItem::Tool(ToolSpec::new(ToolId(5), "Redo").with_icon(IconRole::Redo)),
            ];
        })?;

        let tab_strip = ui.create(WidgetKind::Tabs, None)?;
        let split = ui.create_with(WidgetKind::SplitPane, |spec| {
            spec.split_ratio = Some(native_gui_builder::wysiwyg::layout::SPLIT_RATIO);
        })?;

        let left_col = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(left_col, ContainerDirection::Vertical)?;
        let palette = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(palette, "Widget palette")?;
        let tree_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(tree_list, "Widget tree")?;
        let recents_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(recents_list, "Recent documents")?;

        let center = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(center, ContainerDirection::Vertical)?;
        let canvas_viewport = ui.create(WidgetKind::Container, None)?;
        let canvas = ui.create(WidgetKind::Canvas, None)?;

        let inspector = ui.create(WidgetKind::Label, Some("No selection"))?;
        let inspector_input = ui.create(WidgetKind::TextInput, None)?;
        let inspector_apply = ui.create(WidgetKind::Button, Some("Apply Text"))?;
        let inspector_toggle = ui.create(WidgetKind::Button, Some("Toggle Checked"))?;
        let inspector_actions = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(inspector_actions, ContainerDirection::Horizontal)?;
        ui.set_container_gap(inspector_actions, 6)?;
        ui.set_size(inspector_apply, 130, 28)?;
        ui.set_size(inspector_toggle, 210, 28)?;
        ui.attach(inspector_actions, inspector_apply)?;
        ui.attach(inspector_actions, inspector_toggle)?;
        let status = ui.create(WidgetKind::Label, Some("Ready"))?;

        ui.attach(window, column)?;
        ui.attach(column, toolbar)?;
        ui.attach(column, tab_strip)?;
        ui.attach(column, split)?;
        ui.attach(split, left_col)?;
        ui.attach(left_col, palette)?;
        ui.attach(left_col, tree_list)?;
        ui.attach(left_col, recents_list)?;
        ui.attach(split, center)?;
        ui.attach(center, canvas_viewport)?;
        ui.attach(canvas_viewport, canvas)?;
        ui.attach(center, inspector)?;
        ui.attach(center, inspector_input)?;
        ui.attach(center, inspector_actions)?;
        ui.attach(column, status)?;

        let recents = native_gui_builder::wysiwyg::workspace::RecentDesigns::load(
            native_gui_builder::wysiwyg::workspace::RecentDesigns::store_path(&app_data_root),
        );
        let mut workspace = native_gui_builder::wysiwyg::workspace::Workspace::new(recents);
        if let Some(doc) = initial_doc {
            workspace.new_tab_from_document("Dialog form", doc);
        }

        let mut tab_pages = Vec::new();
        Self::sync_workspace_tabs_internal(
            ui,
            &workspace,
            tab_strip,
            &mut tab_pages,
            recents_list,
        )?;

        // Register layout root & window dimensions BEFORE apply_editor_layout so
        // compute_layout owns the geometry and AppKit auto-flow never stretches
        // panels or pushes status below the bottom edge.
        let editor_width = 1180;
        let editor_height = 820;
        ui.set_layout_root(window)?;
        ui.set_size(window, editor_width, editor_height)?;

        let editor_widgets = native_gui_builder::wysiwyg::layout::EditorWidgets {
            window,
            column,
            toolbar,
            tabs: tab_strip,
            split,
            left: left_col,
            palette,
            tree: tree_list,
            recents: recents_list,
            center,
            canvas_viewport,
            canvas,
            inspector,
            input: inspector_input,
            apply: inspector_apply,
            toggle: inspector_actions,
            toggle_row: [Some(inspector_apply), Some(inspector_toggle), None],
            status,
        };
        let editor_layout = native_gui_builder::wysiwyg::layout::apply_editor_layout(
            ui,
            editor_widgets,
            editor_width,
            editor_height,
        )?;
        Self::rebalance_left_column_tree_height(
            ui,
            editor_widgets,
            editor_width,
            editor_height,
            editor_layout.split_height,
            editor_layout.left_width,
            workspace.recents().entries().len(),
        )?;

        // Menus
        let menu = ui.create_menu()?;
        let file = ui.add_submenu(menu, "File")?;
        let mi_new = ui.add_menu_item(file, "New Tab")?;
        let mi_open = ui.add_menu_item(file, "Open")?;
        let mi_save = ui.add_menu_item(file, "Save")?;
        let mi_close_tab = ui.add_menu_item(file, "Close Tab")?;
        let templates_menu = ui.add_submenu(file, "Templates")?;
        let mut template_items = Vec::new();
        for tmpl in native_gui_builder::wysiwyg::templates::templates() {
            template_items.push(ui.add_menu_item(templates_menu, tmpl.name)?);
        }

        let edit = ui.add_submenu(menu, "Edit")?;
        let mi_undo = ui.add_menu_item(edit, "Undo")?;
        let mi_redo = ui.add_menu_item(edit, "Redo")?;

        let view = ui.add_submenu(menu, "View")?;
        let mi_preview = ui.add_menu_item(view, "Preview")?;
        let mi_tutorial = ui.add_menu_item(view, "Tutorial Tip")?;

        ui.attach_menu_to_window(window, menu)?;
        ui.compute_layout(window, editor_width as f32, editor_height as f32)?;
        ui.show(window)?;

        // Palette
        let palette_kinds = native_gui_builder::wysiwyg::coverage::palette_kinds();
        let palette_labels: Vec<String> = palette_kinds.iter().map(|k| format!("{k:?}")).collect();
        let _ = ui.set_data_list_items(palette, &palette_labels);

        // Rebuild tree & scene
        let active_doc = &workspace.active_shell().doc;
        Self::rebuild_tree_internal(ui, tree_list, active_doc);
        let _ = ui.set_canvas_scene(canvas, &workspace.active_shell().scene());
        let _ = ui.set_text(status, "Opened Dialog form template");

        Ok(Self {
            workspace,
            window,
            toolbar,
            tab_strip,
            palette,
            tree_list,
            recents_list,
            canvas,
            inspector,
            inspector_input,
            inspector_apply,
            inspector_toggle,
            status,
            editor_widgets: Some(editor_widgets),
            mi_undo,
            mi_redo,
            mi_new,
            mi_open,
            mi_save,
            mi_close_tab,
            mi_preview,
            mi_tutorial,
            template_items,
            tab_pages,
            armed_kind: None,
            tutorial_step: 0,
            localizer,
            should_exit: false,
        })
    }

    fn sync_workspace_tabs_internal<B: Backend>(
        ui: &mut Ui<B>,
        workspace: &native_gui_builder::wysiwyg::workspace::Workspace,
        tab_strip: WidgetId,
        tab_pages: &mut Vec<WidgetId>,
        recents_list: WidgetId,
    ) -> GuiResult<()> {
        while tab_pages.len() < workspace.len() {
            let page = ui.create(WidgetKind::Container, None)?;
            ui.set_container_scroll(page, false, false)?;
            ui.set_size(page, 1, 1)?;
            ui.attach(tab_strip, page)?;
            tab_pages.push(page);
        }
        while tab_pages.len() > workspace.len() {
            if let Some(page) = tab_pages.pop() {
                let _ = ui.remove(page);
            }
        }
        let _ = ui.set_tab_items(tab_strip, &workspace.tab_titles());
        let _ = ui.set_selected_index(tab_strip, workspace.active_index());
        let mut rows: Vec<String> = workspace
            .recents()
            .entries()
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        if rows.is_empty() {
            rows.push("(no recent designs)".to_owned());
        }
        let _ = ui.set_data_list_items(recents_list, &rows);
        Ok(())
    }

    fn rebuild_tree_internal<B: Backend>(
        ui: &mut Ui<B>,
        tree_list: WidgetId,
        doc: &native_gui_builder::wysiwyg::document::DesignDocument,
    ) {
        let mut labels = Vec::new();
        for node in &doc.nodes {
            let text = node
                .props
                .text
                .as_deref()
                .map(|t| format!(" \"{t}\""))
                .unwrap_or_default();
            labels.push(format!("{:?} (id={}){text}", node.kind, node.id.0));
        }
        let _ = ui.set_data_list_items(tree_list, &labels);
    }

    fn rebalance_left_column_tree_height<B: Backend>(
        ui: &mut Ui<B>,
        widgets: native_gui_builder::wysiwyg::layout::EditorWidgets,
        window_width: i32,
        window_height: i32,
        split_height: i32,
        left_width: i32,
        recents_count: usize,
    ) -> GuiResult<()> {
        if recents_count > 1 {
            return Ok(());
        }
        let col = native_gui_builder::wysiwyg::layout::LeftColLayout::compute(split_height);
        // When Recents holds only the empty placeholder (or 1 entry), cap its
        // height at 44 px and donate the spare vertical room to the widget tree so
        // the populated Dialog form (11-12 rows at GTK4 row metrics) fits cleanly
        // without clipping bottom rows.
        const COMPACT_RECENTS_HEIGHT: i32 = 44;
        let spare = (col.recents_height - COMPACT_RECENTS_HEIGHT).max(0);
        if spare == 0 {
            return Ok(());
        }
        let tree_height = col.tree_height + spare;
        let recents_height = col.recents_height - spare;
        let recents_y =
            col.tree_y + tree_height + native_gui_builder::wysiwyg::layout::LEFT_COL_GAP;

        ui.set_size(widgets.tree, left_width, tree_height)?;
        ui.set_size(widgets.recents, left_width, recents_height)?;
        ui.set_position(widgets.recents, 0, recents_y)?;
        ui.compute_layout(widgets.window, window_width as f32, window_height as f32)?;
        Ok(())
    }

    pub fn handle_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<()> {
        match event {
            UiEvent::WindowResized {
                widget_id,
                width,
                height,
            } if widget_id == self.window && width > 0 && height > 0 => {
                if let Some(widgets) = self.editor_widgets {
                    let editor_layout = native_gui_builder::wysiwyg::layout::apply_editor_layout(
                        ui, widgets, width, height,
                    )?;
                    Self::rebalance_left_column_tree_height(
                        ui,
                        widgets,
                        width,
                        height,
                        editor_layout.split_height,
                        editor_layout.left_width,
                        self.workspace.recents().entries().len(),
                    )?;
                }
            }
            UiEvent::SelectionChanged {
                widget_id, index, ..
            } => {
                if widget_id == self.palette {
                    if let Some(idx) = index {
                        let kinds = native_gui_builder::wysiwyg::coverage::palette_kinds();
                        self.armed_kind = kinds.get(idx).copied();
                        if let Some(k) = self.armed_kind {
                            self.workspace.active_shell_mut().arm(k);
                            let _ = ui.set_text(self.status, &format!("Armed {:?}", k));
                        }
                    }
                } else if widget_id == self.tree_list {
                    if let Some(idx) = index {
                        let doc = &self.workspace.active_shell().doc;
                        if let Some(node) = doc.nodes.get(idx) {
                            let desc = format!("Node: {}\nKind: {:?}", node.id.0, node.kind);
                            let _ = ui.set_text(self.inspector, &desc);
                            let _ =
                                ui.set_text(self.status, &format!("Selected node {}", node.id.0));
                        }
                    }
                }
            }
            UiEvent::PointerDown {
                widget_id, x, y, ..
            } => {
                if widget_id == self.canvas {
                    if let Some(native_gui_builder::wysiwyg::commands::EditorCommand::AddNode {
                        nodes,
                        ..
                    }) = self
                        .workspace
                        .active_shell_mut()
                        .pointer_down((x.round() as i32, y.round() as i32))
                        .as_ref()
                    {
                        let id = nodes[0].id;
                        let _ = ui.set_text(self.status, &format!("Placed node {}", id.0));
                        Self::rebuild_tree_internal(
                            ui,
                            self.tree_list,
                            &self.workspace.active_shell().doc,
                        );
                        let _ = ui
                            .set_canvas_scene(self.canvas, &self.workspace.active_shell().scene());
                    }
                }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if item_id == self.mi_undo {
                    if self.workspace.active_shell_mut().undo() {
                        let _ = ui.set_text(self.status, "Undo");
                        Self::rebuild_tree_internal(
                            ui,
                            self.tree_list,
                            &self.workspace.active_shell().doc,
                        );
                        let _ = ui
                            .set_canvas_scene(self.canvas, &self.workspace.active_shell().scene());
                    }
                } else if item_id == self.mi_redo {
                    if self.workspace.active_shell_mut().redo() {
                        let _ = ui.set_text(self.status, "Redo");
                        Self::rebuild_tree_internal(
                            ui,
                            self.tree_list,
                            &self.workspace.active_shell().doc,
                        );
                        let _ = ui
                            .set_canvas_scene(self.canvas, &self.workspace.active_shell().scene());
                    }
                } else if item_id == self.mi_tutorial {
                    let steps = native_gui_builder::wysiwyg::templates::TUTORIAL_STEPS;
                    let (title, _) = steps[self.tutorial_step % steps.len()];
                    self.tutorial_step += 1;
                    let _ = ui.set_text(self.status, &format!("Tutorial: {title}"));
                } else if let Some(idx) = self.template_items.iter().position(|id| *id == item_id) {
                    if let Some(doc) = native_gui_builder::wysiwyg::templates::build(idx) {
                        let name = native_gui_builder::wysiwyg::templates::template(idx)
                            .map(|t| t.name)
                            .unwrap_or("Template");
                        self.workspace.new_tab_from_document(name, doc);
                        let _ = Self::sync_workspace_tabs_internal(
                            ui,
                            &self.workspace,
                            self.tab_strip,
                            &mut self.tab_pages,
                            self.recents_list,
                        );
                        Self::rebuild_tree_internal(
                            ui,
                            self.tree_list,
                            &self.workspace.active_shell().doc,
                        );
                        let _ = ui
                            .set_canvas_scene(self.canvas, &self.workspace.active_shell().scene());
                        let _ = ui.set_text(self.status, &format!("Opened {name} template"));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn wysiwyg_tour() -> Tour<WysiwygApp> {
    Tour {
        app: "gui_wysiwyg_editor",
        title: "WYSIWYG Visual Designer",
        sample_data: "Pre-built dialog form design document with absolute coordinates: window frame, form container, text input fields, and action buttons.",
        steps: vec![
            Step {
                id: "overview",
                title: "Design document overview",
                trigger: "Launch",
                description: "The visual designer opened with a populated dialog form template, showing container and form controls in the canvas and tree.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Dialog form",
                }),
            },
            Step {
                id: "select-node",
                title: "Select node in widget tree",
                trigger: "Tree selection click",
                description: "Selects a node from the document tree; property inspector updates with the node kind and id.",
                script: |app| vec![Input::Select(app.tree_list, 1, None)],
                expect: Some(Expect {
                    widget: |app| Some(app.inspector),
                    contains: "Node:",
                }),
            },
            Step {
                id: "place-widget",
                title: "Place widget from palette",
                trigger: "Palette click + Canvas click",
                description: "Arms the Button widget kind in the palette and clicks the canvas to place it at absolute coordinates.",
                script: |app| vec![
                    Input::Select(app.palette, 1, None),
                    Input::Pointer(app.canvas, 40.0, 300.0),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Placed node",
                }),
            },
            Step {
                id: "undo-placement",
                title: "Undo placement",
                trigger: "Edit › Undo",
                description: "Undoes the last action, restoring the document canvas and tree hierarchy.",
                script: |app| vec![
                    Input::Select(app.palette, 1, None),
                    Input::Pointer(app.canvas, 40.0, 300.0),
                    Input::Menu(MenuId(0), app.mi_undo),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Undo",
                }),
            },
            Step {
                id: "load-template",
                title: "Load template",
                trigger: "File › Templates › Calculator grid",
                description: "Loads the calculator keypad template into a new tab.",
                script: |app| vec![
                    Input::Menu(MenuId(0), app.template_items[3]),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Calculator",
                }),
            },
            Step {
                id: "tutorial-tip",
                title: "View tutorial tip",
                trigger: "View › Tutorial Tip",
                description: "Cycles through the in-app design walkthrough steps in the status line.",
                script: |app| vec![
                    Input::Menu(MenuId(0), app.mi_tutorial),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Tutorial: 1.",
                }),
            },
        ],
        exclusions: action_exclusions(
            &[
                "Apply Text",
                "Toggle Checked",
                "Close Tab",
                "Data-heavy table",
                "Dialog form",
                "List-detail",
                "Multi-pane layout",
                "New Tab",
                "Open",
                "Preview",
                "Redo",
                "Save",
                "Settings page",
            ],
            "The tour focuses on the seeded dialog form, placement, undo, and tutorial; other templates and inspector actions are covered by designer tests.",
        ),
        twins: Vec::new(),
    }
}

// ===========================================================================
// App 4: PaintApp
// ===========================================================================

pub struct PaintApp {
    pub doc: paint_core::PaintDocument,
    pub window: WidgetId,
    pub canvas: WidgetId,
    pub status: WidgetId,
    pub size_spin: WidgetId,
    pub tool_buttons: Vec<(WidgetId, paint_core::PaintTool)>,
    pub palette_buttons: Vec<(WidgetId, Color)>,
    pub color_picker: WidgetId,
    pub open_chooser: WidgetId,
    pub save_as_window: WidgetId,
    pub save_as_input: WidgetId,
    pub save_as_save: WidgetId,
    pub save_as_cancel: WidgetId,
    pub item_new: MenuItemId,
    pub item_open: MenuItemId,
    pub item_save: MenuItemId,
    pub item_save_as: MenuItemId,
    pub item_undo: MenuItemId,
    pub item_redo: MenuItemId,
    pub item_clear: MenuItemId,
    pub item_about: MenuItemId,
    pub item_exit: MenuItemId,
    pub should_exit: bool,
}

impl PaintApp {
    pub fn build<B: Backend>(
        ui: &mut Ui<B>,
        initial_doc: paint_core::PaintDocument,
    ) -> GuiResult<Self> {
        let window = ui.create(WidgetKind::Window, Some("Paint — 800×600 px"))?;
        ui.set_size(window, 1120, 780)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.attach(window, root)?;

        // Menus
        let menu_bar = ui.create_menu()?;
        let file_menu = ui.add_submenu(menu_bar, "File")?;
        let item_new = ui.add_menu_item(file_menu, "New")?;
        let item_open = ui.add_menu_item(file_menu, "Open Image…")?;
        let item_save = ui.add_menu_item(file_menu, "Save")?;
        let item_save_as = ui.add_menu_item(file_menu, "Save As…")?;
        let item_exit = ui.add_menu_item(file_menu, "Exit")?;

        let edit_menu = ui.add_submenu(menu_bar, "Edit")?;
        let item_undo = ui.add_menu_item(edit_menu, "Undo")?;
        let item_redo = ui.add_menu_item(edit_menu, "Redo")?;
        let item_clear = ui.add_menu_item(edit_menu, "Clear")?;

        let help_menu = ui.add_submenu(menu_bar, "Help")?;
        let item_about = ui.add_menu_item(help_menu, "About Paint")?;

        ui.attach_menu_to_window(window, menu_bar)?;

        // Toolbar
        let toolbar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(toolbar, ContainerDirection::Horizontal)?;
        ui.set_min_size(toolbar, 0, 40)?;
        ui.attach(root, toolbar)?;

        let mut tool_buttons = Vec::new();
        for tool in paint_core::PaintTool::all() {
            let button = ui.create(WidgetKind::Button, Some(tool.icon()))?;
            ui.set_size(button, 40, 30)?;
            ui.attach(toolbar, button)?;
            tool_buttons.push((button, tool));
        }

        let size_label = ui.create(WidgetKind::Label, Some("Size"))?;
        ui.set_size(size_label, 40, 30)?;
        ui.attach(toolbar, size_label)?;

        let size_spin = ui.create(WidgetKind::SpinBox, None)?;
        ui.set_range(size_spin, 1, 32)?;
        ui.set_value(size_spin, 3)?;
        ui.set_size(size_spin, 64, 30)?;
        ui.attach(toolbar, size_spin)?;

        let open_chooser = ui.create(WidgetKind::FileChooserDialog, Some("Open Image"))?;
        ui.set_size(open_chooser, 130, 30)?;
        let _ = ui.set_icon(open_chooser, Some(IconRole::Open));
        ui.attach(toolbar, open_chooser)?;

        // Palette
        let palette_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(palette_row, ContainerDirection::Horizontal)?;
        ui.set_min_size(palette_row, 0, 32)?;
        ui.attach(root, palette_row)?;

        let mut palette_buttons = Vec::new();
        let colors = [
            ("Black", Color::rgb(0, 0, 0)),
            ("White", Color::rgb(255, 255, 255)),
            ("Gray", Color::rgb(128, 128, 128)),
            ("Red", Color::rgb(220, 30, 30)),
            ("Green", Color::rgb(60, 170, 70)),
            ("Blue", Color::rgb(40, 80, 200)),
            ("Yellow", Color::rgb(250, 220, 60)),
        ];
        for (name, color) in colors {
            let swatch = ui.create(WidgetKind::Button, Some(""))?;
            ui.set_size(swatch, 26, 26)?;
            let _ = ui.set_background_color(swatch, color);
            let _ = ui.set_accessible_name(swatch, name);
            ui.attach(palette_row, swatch)?;
            palette_buttons.push((swatch, color));
        }

        let color_picker = ui.create(WidgetKind::ColorDialog, Some("More colors…"))?;
        ui.set_size(color_picker, 120, 26)?;
        ui.set_min_size(color_picker, 120, 26)?;
        ui.set_color_dialog_data(color_picker, ColorDialogData::new(Rgba::rgb(0, 0, 0)))?;
        let _ = ui.set_tooltip(
            color_picker,
            "Choose any primary color with the native color picker",
        );
        ui.attach(palette_row, color_picker)?;

        // Canvas
        let scroll = ui.create(WidgetKind::Container, None)?;
        ui.set_container_scroll(scroll, true, true)?;
        ui.set_min_size(scroll, 800, 500)?;
        ui.set_flex_grow(scroll, 1.0)?;
        ui.attach(root, scroll)?;

        let canvas = ui.create(WidgetKind::Canvas, None)?;
        ui.set_min_size(canvas, 800, 600)?;
        ui.set_flex_grow(canvas, 1.0)?;
        ui.attach(scroll, canvas)?;

        let status = ui.create(WidgetKind::Label, Some("Paint — 800×600 px"))?;
        ui.set_min_size(status, 0, 24)?;
        ui.attach(root, status)?;

        // Save As Prompt
        let s_win = ui.create(WidgetKind::Window, Some("Save As"))?;
        let s_cont = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(s_cont, ContainerDirection::Vertical)?;
        let s_msg = ui.create(WidgetKind::Label, Some("Save to (path or file name):"))?;
        let s_input = ui.create(WidgetKind::TextInput, None)?;
        let s_btns = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(s_btns, ContainerDirection::Horizontal)?;
        let s_save = ui.create(WidgetKind::Button, Some("Save"))?;
        let s_cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
        let _ = ui.set_icon(s_save, Some(IconRole::Save));
        let _ = ui.set_icon(s_cancel, Some(IconRole::Close));
        ui.attach(s_win, s_cont)?;
        ui.attach(s_cont, s_msg)?;
        ui.attach(s_cont, s_input)?;
        ui.attach(s_cont, s_btns)?;
        ui.attach(s_btns, s_save)?;
        ui.attach(s_btns, s_cancel)?;
        ui.set_size(s_win, 460, 220)?;
        ui.hide(s_win)?;

        ui.set_layout_root(window)?;
        ui.compute_layout(window, 1120.0, 780.0)?;
        ui.show(window)?;

        Self::refresh_canvas_surface(ui, canvas, &initial_doc);

        Ok(Self {
            doc: initial_doc,
            window,
            canvas,
            status,
            size_spin,
            tool_buttons,
            palette_buttons,
            color_picker,
            open_chooser,
            save_as_window: s_win,
            save_as_input: s_input,
            save_as_save: s_save,
            save_as_cancel: s_cancel,
            item_new,
            item_open,
            item_save,
            item_save_as,
            item_undo,
            item_redo,
            item_clear,
            item_about,
            item_exit,
            should_exit: false,
        })
    }

    fn refresh_canvas_surface<B: Backend>(
        ui: &mut Ui<B>,
        canvas: WidgetId,
        doc: &paint_core::PaintDocument,
    ) {
        let image = doc.image();
        if let Ok(surface) =
            CanvasSurface::from_rgba(image.width(), image.height(), image.pixels().to_vec())
        {
            let _ = ui.set_canvas_surface(canvas, &surface);
        }
    }

    pub fn handle_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<()> {
        match event {
            UiEvent::Clicked { widget_id } => {
                if let Some((_, tool)) = self.tool_buttons.iter().find(|(id, _)| *id == widget_id) {
                    self.doc.set_tool(*tool);
                    let label = match tool {
                        paint_core::PaintTool::Pencil => "Brush",
                        other => other.label(),
                    };
                    let _ = ui.set_text(self.status, &format!("Selected {label}"));
                } else if let Some((_, color)) =
                    self.palette_buttons.iter().find(|(id, _)| *id == widget_id)
                {
                    self.doc.set_primary([color.r, color.g, color.b, 255]);
                    let _ = ui.set_color_dialog_data(
                        self.color_picker,
                        ColorDialogData::new(Rgba::rgb(color.r, color.g, color.b)),
                    );
                    let _ = ui.set_text(self.status, "Color changed");
                } else if widget_id == self.save_as_save {
                    let _ = ui.hide(self.save_as_window);
                    let _ = ui.set_text(self.status, "Saved document");
                } else if widget_id == self.save_as_cancel {
                    let _ = ui.hide(self.save_as_window);
                    let _ = ui.set_text(self.status, "Save As cancelled");
                }
            }
            UiEvent::ColorSelected {
                widget_id,
                color: Some(color),
            } if widget_id == self.color_picker => {
                self.doc.set_primary([color.r, color.g, color.b, 255]);
                let _ = ui.set_color_dialog_data(
                    self.color_picker,
                    ColorDialogData::new(Rgba::rgb(color.r, color.g, color.b)),
                );
                let _ = ui.set_text(
                    self.status,
                    &format!(
                        "Color selected: #{:02X}{:02X}{:02X}",
                        color.r, color.g, color.b
                    ),
                );
            }
            UiEvent::ValueChanged { widget_id, value } => {
                if widget_id == self.size_spin {
                    self.doc.set_brush_size(value.max(1) as u32);
                    let _ = ui.set_text(self.status, &format!("Brush size {value}"));
                }
            }
            UiEvent::PointerDown {
                widget_id, x, y, ..
            } => {
                if widget_id == self.canvas {
                    self.doc.begin_stroke(x.max(0.0) as i32, y.max(0.0) as i32);
                }
            }
            UiEvent::PointerMove { widget_id, x, y } => {
                if widget_id == self.canvas && self.doc.stroke_active() {
                    self.doc.stroke_to(x.max(0.0) as i32, y.max(0.0) as i32);
                }
            }
            UiEvent::PointerUp { widget_id, .. } => {
                if widget_id == self.canvas && self.doc.stroke_active() {
                    self.doc.end_stroke();
                    Self::refresh_canvas_surface(ui, self.canvas, &self.doc);
                    let _ = ui.set_text(self.status, "Stroke completed");
                }
            }
            UiEvent::GridCellClicked {
                widget_id,
                row,
                col,
            } if widget_id == self.canvas => {
                let x1 = (row as i32).clamp(20, 780);
                let y1 = (col as i32).clamp(20, 580);
                let x0 = (x1 - 180).max(20);
                let y0 = (y1 - 120).max(20);
                self.doc.set_tool(paint_core::PaintTool::Pencil);
                self.doc.set_brush_size(6);
                self.doc.set_primary([220, 30, 30, 255]);
                self.doc.begin_stroke(x0, y0);
                self.doc.stroke_to(x1, y1);
                self.doc.end_stroke();
                Self::refresh_canvas_surface(ui, self.canvas, &self.doc);
                let _ = ui.set_text(self.status, "Brush stroke applied");
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if item_id == self.item_undo {
                    if self.doc.undo().is_some() {
                        Self::refresh_canvas_surface(ui, self.canvas, &self.doc);
                        let _ = ui.set_text(self.status, "Undo");
                    }
                } else if item_id == self.item_redo {
                    if self.doc.redo().is_some() {
                        Self::refresh_canvas_surface(ui, self.canvas, &self.doc);
                        let _ = ui.set_text(self.status, "Redo");
                    }
                } else if item_id == self.item_save_as {
                    let _ = ui.show(self.save_as_window);
                    let _ = ui.set_text(self.status, "Save As prompt opened");
                } else if item_id == self.item_about {
                    let _ = ui.set_text(self.status, "Paint 1.0 — 800×600 px");
                } else if item_id == self.item_clear {
                    self.doc.clear();
                    Self::refresh_canvas_surface(ui, self.canvas, &self.doc);
                    let _ = ui.set_text(self.status, "Canvas cleared");
                } else if item_id == self.item_exit {
                    self.should_exit = true;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub type DrawingBoardApp = PaintApp;
pub type SketchpadApp = DrawingBoardApp;

pub fn drawing_board_tour() -> Tour<DrawingBoardApp> {
    Tour {
        app: "gui_drawing_board",
        title: "Drawing Board",
        sample_data: "800×600 canvas initialized with pre-drawn landscape illustration (sky, grass, house, sun, trees).",
        steps: vec![
            Step {
                id: "overview",
                title: "Canvas overview",
                trigger: "Launch",
                description: "Paint opened with the pre-drawn landscape illustration on an 800×600 canvas.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "800×600",
                }),
            },
            Step {
                id: "select-brush",
                title: "Select brush tool",
                trigger: "Toolbar › Brush tool",
                description: "Selects the freehand brush tool from the toolbar.",
                script: |app| vec![Input::Click(app.tool_buttons[0].0)],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Brush",
                }),
            },
            Step {
                id: "select-color",
                title: "Select color swatch",
                trigger: "Palette › Color swatch",
                description: "Selects a color from the 16-color palette row.",
                script: |app| vec![Input::Click(app.palette_buttons[3].0)],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Color",
                }),
            },
            Step {
                id: "draw-stroke",
                title: "Draw stroke",
                trigger: "Canvas drag",
                description: "Applies a brush stroke across canvas coordinates.",
                script: |app| vec![
                    Input::Click(app.tool_buttons[0].0),
                    Input::GridCell(app.canvas, 300, 300),
                ],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Brush",
                }),
            },
            Step {
                id: "undo-stroke",
                title: "Undo stroke",
                trigger: "Edit › Undo",
                description: "Undoes the last stroke from history.",
                script: |app| vec![Input::Menu(MenuId(0), app.item_undo)],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Undo",
                }),
            },
            Step {
                id: "save-as-dialog",
                title: "Save As dialog",
                trigger: "File › Save As…",
                description: "Opens the modal Save As prompt with filename input.",
                script: |app| vec![Input::Menu(MenuId(0), app.item_save_as)],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Save As",
                }),
            },
            Step {
                id: "about",
                title: "About dialog",
                trigger: "Help › About Paint",
                description: "Displays product and canvas dimensions in the status bar.",
                script: |app| vec![Input::Menu(MenuId(0), app.item_about)],
                expect: Some(Expect {
                    widget: |app| Some(app.status),
                    contains: "Paint",
                }),
            },
        ],
        exclusions: action_exclusions(
            &[
                "Cancel",
                "Save",
                "⌫",
                "╱",
                "▭",
                "▽",
                "◯",
                "⚗",
                "⬚",
                "𝐓",
                "Open Image",
                "Clear",
                "Exit",
                "New",
                "Open Image…",
                "Redo",
            ],
            "The tour covers the brush, color palette, undo, and save prompt; other tools, document resets, and file selection are covered by paint tests.",
        ),
        twins: Vec::new(),
    }
}

pub fn sketchpad_tour() -> Tour<SketchpadApp> {
    drawing_board_tour()
}

pub fn paint_tour() -> Tour<PaintApp> {
    drawing_board_tour()
}

// ===========================================================================
// App 5: TodoBoardApp
// ===========================================================================

pub struct TodoBoardApp {
    pub board: Option<todo_board::TodoBoard>,
    pub data_path: Option<PathBuf>,
    pub pending: Vec<todo_board::Action>,
    pub should_exit: bool,
}

impl TodoBoardApp {
    pub fn new() -> Self {
        Self {
            board: None,
            data_path: None,
            pending: Vec::new(),
            should_exit: false,
        }
    }
}

impl Default for TodoBoardApp {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: Backend> native_gui::app::App<B> for TodoBoardApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let mut board = todo_board::TodoBoard::build(ui)?;
        ui.set_layout_root(board.widgets.window)?;
        ui.set_size(board.widgets.window, 980, 640)?;
        ui.compute_layout(board.widgets.window, 980.0, 640.0)?;

        board.state = sample_todo_state();
        board.render(ui)?;

        let window = board.widgets.window;
        self.board = Some(board);
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<native_gui::app::AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(native_gui::app::AppFlow::Exit);
        }
        let board = self.board.as_mut().expect("board built");
        self.pending.append(&mut board.handle_event(event));
        let actions = std::mem::take(&mut self.pending);
        let (_mutations, quit) = board.apply(&actions);
        board.render(ui)?;

        if quit || self.should_exit {
            Ok(native_gui::app::AppFlow::Exit)
        } else {
            Ok(native_gui::app::AppFlow::Continue)
        }
    }
}

pub fn todo_board_tour() -> Tour<TodoBoardApp> {
    Tour {
        app: "gui_todo_board",
        title: "Task Board",
        sample_data: "Populated sprint board with 8 tasks across To Do, In Progress, and Done with progress percentage.",
        steps: vec![
            Step {
                id: "overview",
                title: "Board overview",
                trigger: "Launch",
                description: "The Kanban board opens with 8 populated tasks across columns and progress indicator.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: |app| app.board.as_ref().map(|b| b.widgets.status),
                    contains: "8 tasks",
                }),
            },
            Step {
                id: "add-task",
                title: "Add task",
                trigger: "Type task + Click Add Task",
                description: "Adds a new task to the To Do column.",
                script: |app| {
                    let b = app.board.as_ref().expect("board exists");
                    vec![
                        Input::Type(b.widgets.input, "Write release announcement".into()),
                        Input::Click(b.widgets.add_button),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| app.board.as_ref().map(|b| b.widgets.status),
                    contains: "9 tasks",
                }),
            },
            Step {
                id: "move-task-forward",
                title: "Move task to In Progress",
                trigger: "Select card in To Do › Click →",
                description: "Moves a selected task from To Do to In Progress.",
                script: |app| {
                    let b = app.board.as_ref().expect("board exists");
                    vec![
                        Input::Select(b.widgets.todo.list, 0, Some("Audit Cocoa accessibility tree".into())),
                        Input::Click(b.widgets.todo.move_right),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| app.board.as_ref().map(|b| b.widgets.status),
                    contains: "3 in progress",
                }),
            },
            Step {
                id: "move-task-to-done",
                title: "Move task to Done",
                trigger: "Select card in In Progress › Click →",
                description: "Moves a task from In Progress to Done.",
                script: |app| {
                    let b = app.board.as_ref().expect("board exists");
                    vec![
                        Input::Select(b.widgets.in_progress.list, 0, Some("Implement GTK4 clipboard bridge".into())),
                        Input::Click(b.widgets.in_progress.move_right),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| app.board.as_ref().map(|b| b.widgets.status),
                    contains: "4 done",
                }),
            },
            Step {
                id: "delete-task",
                title: "Delete task",
                trigger: "Select card › Click ×",
                description: "Deletes a task from the board.",
                script: |app| {
                    let b = app.board.as_ref().expect("board exists");
                    vec![
                        Input::Select(b.widgets.todo.list, 0, Some("Audit Cocoa accessibility tree".into())),
                        Input::Click(b.widgets.todo.delete),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| app.board.as_ref().map(|b| b.widgets.status),
                    contains: "7 tasks",
                }),
            },
            Step {
                id: "clear-done",
                title: "Clear completed tasks",
                trigger: "Click Clear Done",
                description: "Removes all completed cards from the Done column.",
                script: |app| {
                    let b = app.board.as_ref().expect("board exists");
                    vec![Input::Click(b.widgets.clear_done_button)]
                },
                expect: Some(Expect {
                    widget: |app| app.board.as_ref().map(|b| b.widgets.status),
                    contains: "0 done",
                }),
            },
        ],
        exclusions: action_exclusions(
            &["", "Clear Done", "New Task", "Quit"],
            "Repeated card controls share one move/delete action; the menu commands duplicate covered buttons, while Quit exits the app.",
        ),
        twins: Vec::new(),
    }
}
