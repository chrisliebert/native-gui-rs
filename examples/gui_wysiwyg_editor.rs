//! Native entry point for the WYSIWYG visual designer (backlog B-029/B-059).
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. First-cut editor shell on the existing library APIs:
//! menu bar (File/Edit/View), undo/redo toolbar, grouped widget palette,
//! widget tree, status bar, and a live preview window built from the same
//! `DesignDocument`. The canvas surface and pointer editing land with the
//! B-057/B-058 library work; the center pane shows a placeholder until then.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::cell::{Cell, RefCell};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::path::PathBuf;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::rc::Rc;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{ContainerDirection, Ui, UiEvent, WidgetKind, WidgetId};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/wysiwyg_editor/mod.rs"]
mod wysiwyg_editor;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    use wysiwyg_editor::commands::{EditorCommand, History};
    use wysiwyg_editor::document::{validate_structure, DesignDocument, DesignNode, LayoutProps, NodeId};
    use wysiwyg_editor::json;

    let backend =
        platform_backend::make_backend("NativeGuiRsWysiwyg").expect("create backend");
    let mut ui = Ui::new(backend);

    // --- Shell widgets -------------------------------------------------
    let window = ui
        .create(WidgetKind::Window, Some("WYSIWYG Designer"))
        .expect("create window");
    let column = ui
        .create(WidgetKind::Container, None)
        .expect("create column");
    ui.set_container_direction(column, ContainerDirection::Vertical)
        .expect("column direction");

    let toolbar = ui
        .create(WidgetKind::Container, None)
        .expect("create toolbar");
    ui.set_container_direction(toolbar, ContainerDirection::Horizontal)
        .expect("toolbar direction");
    let undo_btn = ui
        .create(WidgetKind::Button, Some("Undo"))
        .expect("undo button");
    let redo_btn = ui
        .create(WidgetKind::Button, Some("Redo"))
        .expect("redo button");

    let split = ui
        .create(WidgetKind::SplitPane, None)
        .expect("create split");
    let left_col = ui
        .create(WidgetKind::Container, None)
        .expect("create left column");
    ui.set_container_direction(left_col, ContainerDirection::Vertical)
        .expect("left column direction");
    let palette = ui
        .create(WidgetKind::DataList, None)
        .expect("create palette");
    let tree_list = ui
        .create(WidgetKind::DataList, None)
        .expect("create widget tree");

    let center = ui
        .create(WidgetKind::Container, None)
        .expect("create center");
    ui.set_container_direction(center, ContainerDirection::Vertical)
        .expect("center direction");
    let canvas_note = ui
        .create(
            WidgetKind::Label,
            Some("Canvas surface lands with the B-057 library work.\nUse the palette on the left; View > Run Preview shows the design."),
        )
        .expect("canvas note");

    let inspector = ui
        .create(WidgetKind::Label, Some("Select a node in the widget tree"))
        .expect("create inspector");
    let status = ui
        .create(WidgetKind::Label, Some("Ready"))
        .expect("create status");

    ui.attach(window, column).expect("attach column");
    ui.attach(column, toolbar).expect("attach toolbar");
    ui.attach(toolbar, undo_btn).expect("attach undo");
    ui.attach(toolbar, redo_btn).expect("attach redo");
    ui.attach(column, split).expect("attach split");
    ui.attach(split, left_col).expect("attach left column");
    ui.attach(left_col, palette).expect("attach palette");
    ui.attach(left_col, tree_list).expect("attach widget tree");
    ui.attach(split, center).expect("attach center");
    ui.attach(center, canvas_note).expect("attach canvas note");
    ui.attach(center, inspector).expect("attach inspector");
    ui.attach(column, status).expect("attach status");

    ui.set_layout_root(window).expect("register layout root");
    ui.set_size(window, 960, 600).expect("set size");

    // --- Menu bar ------------------------------------------------------
    let menu = ui.create_menu().expect("create menu");
    let file = ui.add_submenu(menu, "File").expect("add File");
    let mi_new = ui.add_menu_item(file, "New").expect("add New");
    let mi_save = ui.add_menu_item(file, "Save").expect("add Save");
    let mi_exit = ui.add_menu_item(file, "Exit").expect("add Exit");
    let edit = ui.add_submenu(menu, "Edit").expect("add Edit");
    let mi_undo = ui.add_menu_item(edit, "Undo").expect("add Undo");
    let mi_redo = ui.add_menu_item(edit, "Redo").expect("add Redo");
    let view = ui.add_submenu(menu, "View").expect("add View");
    let mi_preview = ui
        .add_menu_item(view, "Run Preview")
        .expect("add Run Preview");
    ui.attach_menu_to_window(window, menu).expect("attach menu");

    ui.show(window).expect("show window");

    // --- Editor state ----------------------------------------------------
    let mut doc = DesignDocument::new("Untitled");
    let mut history = History::new(200);
    let mut selected: Option<NodeId> = None;
    let mut preview_windows: Vec<WidgetId> = Vec::new();

    // Palette: every placeable kind except Window, grouped by category prefix.
    let palette_kinds: Vec<WidgetKind> = vec![
        WidgetKind::Label,
        WidgetKind::Button,
        WidgetKind::Checkbox,
        WidgetKind::RadioButton,
        WidgetKind::TextInput,
        WidgetKind::TextArea,
        WidgetKind::ComboBox,
        WidgetKind::Slider,
        WidgetKind::SpinBox,
        WidgetKind::ProgressBar,
        WidgetKind::Separator,
        WidgetKind::GroupBox,
        WidgetKind::Container,
        WidgetKind::Tabs,
        WidgetKind::SplitPane,
        WidgetKind::DataList,
        WidgetKind::ListView,
        WidgetKind::DataGrid,
        WidgetKind::TreeView,
        WidgetKind::Image,
        WidgetKind::DatePicker,
        WidgetKind::LinkLabel,
        WidgetKind::FileChooserDialog,
        WidgetKind::AlertDialog,
        WidgetKind::VulkanCanvas,
    ];
    let palette_labels: Vec<String> = palette_kinds
        .iter()
        .map(|kind| format!("{kind:?}"))
        .collect();
    ui.set_data_list_items(palette, &palette_labels)
        .expect("seed palette");

    let design_file = ui
        .app_data_dir()
        .map(|dir| dir.join("native-gui-rs").join("wysiwyg-editor").join("design.ngrs-design.json"))
        .unwrap_or_else(|_| PathBuf::from("design.ngrs-design.json"));

    fn node_depth(doc: &DesignDocument, id: NodeId) -> usize {
        let mut depth = 0usize;
        let mut cursor = Some(id);
        while let Some(current) = cursor {
            match doc.find_node(current) {
                Some(node) => cursor = node.parent,
                None => break,
            }
            depth += 1;
        }
        depth
    }

    fn rebuild_tree(ui: &mut Ui<impl native_gui_rs::Backend>, tree_list: WidgetId, doc: &DesignDocument) {
        let rows: Vec<String> = doc
            .nodes
            .iter()
            .map(|node| {
                let indent = "  ".repeat(node_depth(doc, node.id).saturating_sub(1));
                format!("{indent}{:?} (#{})", node.kind, node.id.0)
            })
            .collect();
        let _ = ui.set_data_list_items(tree_list, &rows);
    }

    fn inspector_text(doc: &DesignDocument, selected: Option<NodeId>) -> String {
        let Some(id) = selected else {
            return "Select a node in the widget tree".to_owned();
        };
        let Some(node) = doc.find_node(id) else {
            return "Select a node in the widget tree".to_owned();
        };
        let geometry = match &node.layout {
            LayoutProps::Absolute {
                x,
                y,
                width,
                height,
            } => format!("x={x} y={y} w={width} h={height}"),
            LayoutProps::Flow { .. } => "flow layout".to_owned(),
        };
        let text = node
            .props
            .text
            .as_deref()
            .map(|text| format!(" \"{text}\""))
            .unwrap_or_default();
        format!(
            "Node #{}\nKind: {:?}\nParent: {}\n{geometry}{text}",
            node.id.0,
            node.kind,
            node.parent
                .map(|parent| parent.0.to_string())
                .unwrap_or_else(|| "— (root)".to_owned()),
        )
    }

    fn place_node(doc: &mut DesignDocument, kind: WidgetKind) -> NodeId {
        let root = doc
            .window_node()
            .map(|window| window.id)
            .unwrap_or(NodeId(1));
        let cascade = doc.nodes.len() as i32 * 24;
        let mut node = DesignNode::new(NodeId(0), kind, Some(root));
        node.layout = LayoutProps::Absolute {
            x: 16 + cascade,
            y: 16 + cascade,
            width: 120,
            height: 32,
        };
        doc.add_node(node)
    }

    enum Action {
        Undo,
        Redo,
        Arm(usize),
        TreeSelect(usize),
        Save,
        New,
        Exit,
        RunPreview,
    }

    rebuild_tree(&mut ui, tree_list, &doc);

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || should_exit_close.set(true))
        .expect("register close callback");

    let pending: Rc<RefCell<Vec<Action>>> = Rc::new(RefCell::new(Vec::new()));
    let mut tree_dirty = true;

    while !should_exit.get() {
        let pending_loop = Rc::clone(&pending);
        ui.dispatch_events(|event| {
            let mut actions = pending_loop.borrow_mut();
            match event {
                UiEvent::Clicked { widget_id } => {
                    if widget_id == undo_btn {
                        actions.push(Action::Undo);
                    } else if widget_id == redo_btn {
                        actions.push(Action::Redo);
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    index,
                    ..
                } => {
                    if widget_id == palette {
                        if let Some(index) = index {
                            actions.push(Action::Arm(index));
                        }
                    } else if widget_id == tree_list {
                        if let Some(index) = index {
                            actions.push(Action::TreeSelect(index));
                        }
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_undo {
                        actions.push(Action::Undo);
                    } else if item_id == mi_redo {
                        actions.push(Action::Redo);
                    } else if item_id == mi_save {
                        actions.push(Action::Save);
                    } else if item_id == mi_new {
                        actions.push(Action::New);
                    } else if item_id == mi_preview {
                        actions.push(Action::RunPreview);
                    } else if item_id == mi_exit {
                        should_exit.set(true);
                    }
                }
                UiEvent::WindowClosed { widget_id } => {
                    if widget_id == window {
                        should_exit.set(true);
                    } else {
                        preview_windows.retain(|id| *id != widget_id);
                    }
                }
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        let actions: Vec<Action> = pending.borrow_mut().drain(..).collect();
        for action in actions {
            match action {
                Action::Undo => {
                    if history.can_undo() {
                        history.undo(&mut doc).expect("undo applies");
                        tree_dirty = true;
                        let _ = ui.set_text(status, "Undo");
                    }
                }
                Action::Redo => {
                    if history.can_redo() {
                        history.redo(&mut doc).expect("redo applies");
                        tree_dirty = true;
                        let _ = ui.set_text(status, "Redo");
                    }
                }
                Action::Arm(index) => {
                    if let Some(kind) = palette_kinds.get(index).copied() {
                        // First cut: placing happens immediately (canvas click
                        // placement lands with the pointer events).
                        let node_id = place_node(&mut doc, kind);
                        history.push(
                            EditorCommand::AddNode {
                                node: doc.find_node(node_id).expect("just added").clone(),
                                index: doc.nodes.len() - 1,
                            },
                            false,
                        );
                        selected = Some(node_id);
                        tree_dirty = true;
                        let _ = ui.set_text(status, &format!("Placed {kind:?}"));
                    }
                }
                Action::TreeSelect(index) => {
                    if let Some(node) = doc.nodes.get(index) {
                        selected = Some(node.id);
                        let _ = ui.set_text(inspector, &inspector_text(&doc, selected));
                    }
                }
                Action::Save => {
                    match json::save(&doc) {
                        Ok(contents) => match std::fs::write(&design_file, contents) {
                            Ok(()) => {
                                let _ = ui.set_text(
                                    status,
                                    &format!("Saved {}", design_file.display()),
                                );
                            }
                            Err(err) => {
                                let _ = ui.set_text(status, &format!("Save failed: {err}"));
                            }
                        },
                        Err(errors) => {
                            let _ = ui.set_text(
                                status,
                                &format!("Save failed: {}", errors[0].message),
                            );
                        }
                    }
                }
                Action::New => {
                    doc = DesignDocument::new("Untitled");
                    history = History::new(200);
                    selected = None;
                    tree_dirty = true;
                    let _ = ui.set_text(status, "New document");
                }
                Action::Exit => should_exit.set(true),
                Action::RunPreview => {
                    // Live preview in the same Ui: the document's window is a
                    // real native window built from the shared core.
                    match wysiwyg_editor::preview::apply_preview(&mut ui, &doc) {
                        Ok(ids) => {
                            if let Some(preview_window) =
                                doc.window_node().and_then(|w| ids.get(&w.id))
                            {
                                preview_windows.push(*preview_window);
                            }
                            let _ = ui.set_text(status, "Preview window opened");
                        }
                        Err(err) => {
                            let _ = ui.set_text(status, &format!("Preview failed: {err}"));
                        }
                    }
                }
            }
        }

        if tree_dirty {
            rebuild_tree(&mut ui, tree_list, &doc);
            let _ = ui.set_text(inspector, &inspector_text(&doc, selected));
            let _ = ui.set_text(
                status,
                &format!(
                    "{} node(s), {} undoable",
                    doc.nodes.len(),
                    history.undo_len()
                ),
            );
            let _ = validate_structure(&doc); // commands mirror exactly
            tree_dirty = false;
        }

        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires Linux with --features gtk-backend or Windows with --features windows-backend"
    );
}
