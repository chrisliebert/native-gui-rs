//! Native entry point for the WYSIWYG visual designer (backlog B-029/B-059).
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. First-cut editor shell on the existing library APIs:
//! menu bar (File/Edit/View), undo/redo toolbar, grouped widget palette,
//! widget tree, status bar, and a live preview window built from the same
//! `DesignDocument`. The center pane is a retained Canvas scene projected from
//! the document and accepts palette placement and node selection clicks.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::cell::{Cell, RefCell};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::path::PathBuf;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::rc::Rc;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::{
    CanvasPrimitive, CanvasRect, CanvasScene, Color, ContainerDirection, Ui, UiEvent, WidgetId,
    WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/wysiwyg_editor/mod.rs"]
mod wysiwyg_editor;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    use wysiwyg_editor::document::{validate_structure, DesignDocument, LayoutProps, NodeId};
    use wysiwyg_editor::journal;
    use wysiwyg_editor::shell::{EditorShell, ShellNotice};

    let backend = platform_backend::make_backend("NativeGuiRsWysiwyg").expect("create backend");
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
    let open_button = ui
        .create(WidgetKind::FileChooserDialog, Some("Open…"))
        .expect("open chooser");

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
    let canvas = ui.create(WidgetKind::Canvas, None).expect("create canvas");
    ui.set_size(canvas, 720, 480).expect("canvas size");

    let inspector = ui
        .create(WidgetKind::Label, Some("Select a node in the widget tree"))
        .expect("create inspector");
    // Real inspector (B-411): a text field plus Apply/Toggle buttons routed
    // through the shared shell, instead of a read-only summary label.
    let inspector_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("create inspector input");
    let inspector_apply = ui
        .create(WidgetKind::Button, Some("Apply Text"))
        .expect("create inspector apply");
    let inspector_toggle = ui
        .create(WidgetKind::Button, Some("Toggle Checked"))
        .expect("create inspector toggle");
    let status = ui
        .create(WidgetKind::Label, Some("Ready"))
        .expect("create status");

    ui.attach(window, column).expect("attach column");
    ui.attach(column, toolbar).expect("attach toolbar");
    ui.attach(toolbar, undo_btn).expect("attach undo");
    ui.attach(toolbar, redo_btn).expect("attach redo");
    ui.attach(toolbar, open_button)
        .expect("attach open chooser");
    ui.attach(column, split).expect("attach split");
    ui.attach(split, left_col).expect("attach left column");
    ui.attach(left_col, palette).expect("attach palette");
    ui.attach(left_col, tree_list).expect("attach widget tree");
    ui.attach(split, center).expect("attach center");
    ui.attach(center, canvas).expect("attach canvas");
    ui.attach(center, inspector).expect("attach inspector");
    ui.attach(center, inspector_input)
        .expect("attach inspector input");
    ui.attach(center, inspector_apply)
        .expect("attach inspector apply");
    ui.attach(center, inspector_toggle)
        .expect("attach inspector toggle");
    ui.attach(column, status).expect("attach status");

    ui.set_layout_root(window).expect("register layout root");
    ui.set_size(window, 960, 600).expect("set size");

    // --- Menu bar ------------------------------------------------------
    let menu = ui.create_menu().expect("create menu");
    let file = ui.add_submenu(menu, "File").expect("add File");
    let mi_new = ui.add_menu_item(file, "New").expect("add New");
    let mi_open = ui.add_menu_item(file, "Open…").expect("add Open");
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
    // One shared shell drives the native editor and the headless walkthrough
    // (B-411): pointer, selection, inspector, undo/redo, and save/load all
    // live in `wysiwyg_editor::shell`.
    let mut shell = EditorShell::new("Untitled");
    let mut preview_windows: Vec<WidgetId> = Vec::new();
    let mut inspector_draft = String::new();

    // Palette: the coverage ledger (B-297) is the source of truth for which
    // kinds are placeable and in what order, so the shell and the checked-in
    // ledger cannot drift.
    let palette_kinds: Vec<WidgetKind> = wysiwyg_editor::coverage::palette_kinds();
    let palette_labels: Vec<String> = palette_kinds
        .iter()
        .map(|kind| format!("{kind:?}"))
        .collect();
    ui.set_data_list_items(palette, &palette_labels)
        .expect("seed palette");

    let design_file = ui
        .app_data_dir()
        .map(|dir| {
            dir.join("native-gui-rs")
                .join("wysiwyg-editor")
                .join("design.ngrs-design.json")
        })
        .unwrap_or_else(|_| PathBuf::from("design.ngrs-design.json"));

    // --- Autosave journal and crash recovery (PLAN-003 / B-294) ---------
    let journal_file = design_file.with_file_name(journal::JOURNAL_FILE_NAME);
    shell.enable_autosave(
        journal_file.clone(),
        Some(design_file.clone()),
        journal::DEFAULT_DEBOUNCE_MS,
    );
    let mut recovery = match journal::inspect(&journal_file) {
        journal::Inspect::Recovered(found) => Some(found),
        journal::Inspect::RefusedNewer(version) => {
            // Leave the newer journal untouched for the build that wrote it.
            let _ = ui.set_text(
                status,
                &format!("Ignored autosave journal v{version} (written by a newer build)"),
            );
            None
        }
        journal::Inspect::Missing => None,
    };
    let mut recovery_window: Option<WidgetId> = None;
    let mut recovery_buttons: Option<(WidgetId, WidgetId, WidgetId)> = None;
    if let Some(found) = &recovery {
        let prompt_window = ui
            .create(WidgetKind::Window, Some("Recover autosaved design?"))
            .expect("create recovery window");
        let prompt_col = ui
            .create(WidgetKind::Container, None)
            .expect("create recovery column");
        ui.set_container_direction(prompt_col, ContainerDirection::Vertical)
            .expect("recovery column direction");
        let origin = found
            .snapshot
            .design_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(never saved)".to_owned());
        let summary = format!(
            "An autosave journal from a previous session holds {} node(s) and {} committed edit(s).\nDesign: {origin}{}",
            found.snapshot.document.nodes.len(),
            found.snapshot.checkpoint,
            if found.from_backup {
                "\nRecovered from the last-good backup: the newest journal was unreadable."
            } else {
                ""
            },
        );
        let prompt_label = ui
            .create(WidgetKind::Label, Some(&summary))
            .expect("create recovery label");
        let prompt_row = ui
            .create(WidgetKind::Container, None)
            .expect("create recovery row");
        ui.set_container_direction(prompt_row, ContainerDirection::Horizontal)
            .expect("recovery row direction");
        let recover_btn = ui
            .create(WidgetKind::Button, Some("Recover autosave"))
            .expect("create recover button");
        let discard_btn = ui
            .create(WidgetKind::Button, Some("Discard autosave"))
            .expect("create discard button");
        let later_btn = ui
            .create(WidgetKind::Button, Some("Later"))
            .expect("create later button");
        ui.attach(prompt_window, prompt_col)
            .expect("attach recovery column");
        ui.attach(prompt_col, prompt_label)
            .expect("attach recovery label");
        ui.attach(prompt_col, prompt_row)
            .expect("attach recovery row");
        ui.attach(prompt_row, recover_btn)
            .expect("attach recover button");
        ui.attach(prompt_row, discard_btn)
            .expect("attach discard button");
        ui.attach(prompt_row, later_btn)
            .expect("attach later button");
        ui.show(prompt_window).expect("show recovery prompt");
        recovery_window = Some(prompt_window);
        recovery_buttons = Some((recover_btn, discard_btn, later_btn));
    }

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

    fn rebuild_tree(
        ui: &mut Ui<impl native_gui_rs::Backend>,
        tree_list: WidgetId,
        doc: &DesignDocument,
    ) {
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

    fn notice_text(notice: &ShellNotice) -> String {
        match notice {
            ShellNotice::Placed(id) => format!("Placed #{}", id.0),
            ShellNotice::Selected(Some(id)) => format!("Selected #{}", id.0),
            ShellNotice::Selected(None) => "Selection cleared".to_owned(),
            ShellNotice::Moved(id) => format!("Moved #{}", id.0),
            ShellNotice::Resized(id) => format!("Resized #{}", id.0),
            ShellNotice::Undone => "Undo".to_owned(),
            ShellNotice::Redone => "Redo".to_owned(),
            ShellNotice::PropEdited(id) => format!("Edited #{}", id.0),
            ShellNotice::Loaded => "Opened design".to_owned(),
            ShellNotice::Recovered => "Recovered autosave".to_owned(),
            ShellNotice::Reset => "New design".to_owned(),
        }
    }

    fn canvas_evidence_scene(color: Color) -> CanvasScene {
        let mut scene = CanvasScene::new(720.0, 480.0);
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 24,
                y: 24,
                width: 180,
                height: 120,
            },
            fill: Some(color),
            stroke: Some(Color::rgb(20, 20, 20)),
            stroke_width: 2,
        });
        scene.primitives.push(CanvasPrimitive::Line {
            from: (24, 24),
            to: (204, 144),
            color: Color::rgb(20, 20, 20),
            width: 3,
        });
        scene
    }

    enum Action {
        Undo,
        Redo,
        Arm(usize),
        TreeSelect(usize),
        PointerDown((i32, i32)),
        PointerMove((i32, i32)),
        PointerUp((i32, i32)),
        DraftChanged(String),
        ApplyInspectorText(Option<String>),
        ToggleInspectorChecked,
        OpenChooser,
        Load(PathBuf),
        LoadNow(PathBuf),
        Save,
        New,
        NewNow,
        Exit,
        ExitNow,
        RecoverJournal,
        DiscardJournal,
        LaterJournal,
        DialogResponse { token: u64, confirmed: bool },
        RunPreview,
    }

    rebuild_tree(&mut ui, tree_list, &shell.doc);
    ui.set_canvas_scene(canvas, &shell.scene())
        .expect("seed canvas scene");

    let evidence_mode = std::env::var_os("NGRS_CANVAS_EVIDENCE").is_some();
    let evidence_started = std::time::Instant::now();
    let mut evidence_stage = 0u8;
    if evidence_mode {
        ui.set_canvas_scene(canvas, &canvas_evidence_scene(Color::rgb(220, 30, 30)))
            .expect("seed GTK canvas evidence scene");
    }

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || should_exit_close.set(true))
        .expect("register close callback");

    let pending: Rc<RefCell<Vec<Action>>> = Rc::new(RefCell::new(Vec::new()));
    let mut tree_dirty = true;
    let mut scene_dirty = false;
    // Dirty-guard correlation: one modal confirm at a time (PLAN-003).
    let mut confirm_token: Option<u64> = None;
    let mut confirm_action: Option<Action> = None;
    // Monotonic clock for the journal's debounce.
    let autosave_clock = std::time::Instant::now();

    while !should_exit.get() {
        if evidence_mode {
            let elapsed = evidence_started.elapsed().as_millis();
            let stage = if elapsed >= 8_000 {
                3
            } else if elapsed >= 6_000 {
                2
            } else if elapsed >= 4_000 {
                1
            } else {
                0
            };
            if stage != evidence_stage {
                evidence_stage = stage;
                let scene = if stage == 0 {
                    canvas_evidence_scene(Color::rgb(220, 30, 30))
                } else {
                    canvas_evidence_scene(Color::rgb(30, 90, 220))
                };
                ui.set_canvas_scene(canvas, &scene)
                    .expect("update GTK canvas evidence scene");
            }
            if elapsed >= 10_000 {
                should_exit.set(true);
            }
        }

        let pending_loop = Rc::clone(&pending);
        ui.dispatch_events(|event| {
            let mut actions = pending_loop.borrow_mut();
            match event {
                UiEvent::Clicked { widget_id } => {
                    if widget_id == undo_btn {
                        actions.push(Action::Undo);
                    } else if widget_id == redo_btn {
                        actions.push(Action::Redo);
                    } else if widget_id == inspector_apply {
                        actions.push(Action::ApplyInspectorText(None));
                    } else if widget_id == inspector_toggle {
                        actions.push(Action::ToggleInspectorChecked);
                    } else if Some(widget_id) == recovery_buttons.map(|(recover, _, _)| recover) {
                        actions.push(Action::RecoverJournal);
                    } else if Some(widget_id) == recovery_buttons.map(|(_, discard, _)| discard) {
                        actions.push(Action::DiscardJournal);
                    } else if Some(widget_id) == recovery_buttons.map(|(_, _, later)| later) {
                        actions.push(Action::LaterJournal);
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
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
                    } else if widget_id == open_button {
                        if let Some(path) = selected {
                            actions.push(Action::Load(PathBuf::from(path)));
                        }
                    }
                }
                UiEvent::PointerDown {
                    widget_id, x, y, ..
                } if widget_id == canvas => {
                    actions.push(Action::PointerDown((x.round() as i32, y.round() as i32)));
                }
                UiEvent::PointerMove { widget_id, x, y } if widget_id == canvas => {
                    actions.push(Action::PointerMove((x.round() as i32, y.round() as i32)));
                }
                UiEvent::PointerUp {
                    widget_id, x, y, ..
                } if widget_id == canvas => {
                    actions.push(Action::PointerUp((x.round() as i32, y.round() as i32)));
                }
                UiEvent::TextChanged { widget_id, text } if widget_id == inspector_input => {
                    actions.push(Action::DraftChanged(text));
                }
                UiEvent::TextSubmitted { widget_id, text } if widget_id == inspector_input => {
                    actions.push(Action::ApplyInspectorText(Some(text)));
                }
                UiEvent::DialogResponse { token, confirmed } => {
                    actions.push(Action::DialogResponse { token, confirmed });
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_undo {
                        actions.push(Action::Undo);
                    } else if item_id == mi_redo {
                        actions.push(Action::Redo);
                    } else if item_id == mi_save {
                        actions.push(Action::Save);
                    } else if item_id == mi_open {
                        actions.push(Action::OpenChooser);
                    } else if item_id == mi_new {
                        actions.push(Action::New);
                    } else if item_id == mi_preview {
                        actions.push(Action::RunPreview);
                    } else if item_id == mi_exit {
                        actions.push(Action::Exit);
                    }
                }
                UiEvent::WindowClosed { widget_id } => {
                    if widget_id == window {
                        should_exit.set(true);
                    } else if Some(widget_id) == recovery_window {
                        // Closing the prompt keeps the journal on disk; the
                        // prompt returns next launch (no data loss).
                        recovery_window = None;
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
                    if shell.undo() {
                        tree_dirty = true;
                        scene_dirty = true;
                        let _ = ui.set_text(status, "Undo");
                    }
                }
                Action::Redo => {
                    if shell.redo() {
                        tree_dirty = true;
                        scene_dirty = true;
                        let _ = ui.set_text(status, "Redo");
                    }
                }
                Action::Arm(index) => {
                    if let Some(kind) = palette_kinds.get(index).copied() {
                        shell.arm(kind);
                        let _ =
                            ui.set_text(status, &format!("Armed {kind:?}; click canvas to place"));
                    }
                }
                Action::PointerDown(pos) => {
                    shell.pointer_down(pos);
                    tree_dirty = true;
                    scene_dirty = true;
                    if let Some(notice) = shell.notice() {
                        let _ = ui.set_text(status, &notice_text(notice));
                    }
                }
                Action::PointerMove(pos) => {
                    if shell.pointer_move(pos).is_some() {
                        scene_dirty = true;
                    }
                }
                Action::PointerUp(pos) => shell.pointer_up(pos),
                Action::DraftChanged(text) => {
                    inspector_draft = text;
                }
                Action::ApplyInspectorText(submitted) => match shell.selected {
                    None => {
                        let _ = ui.set_text(status, "Select a node first");
                    }
                    Some(id) => {
                        let text = submitted.unwrap_or_else(|| inspector_draft.clone());
                        if shell.set_text(id, Some(text)) {
                            tree_dirty = true;
                            scene_dirty = true;
                        }
                        let _ = ui.set_text(status, &format!("Text applied to #{}", id.0));
                    }
                },
                Action::ToggleInspectorChecked => match shell.selected {
                    None => {
                        let _ = ui.set_text(status, "Select a node first");
                    }
                    Some(id) => {
                        let checked = shell.doc.find_node(id).and_then(|node| node.props.checked);
                        match checked {
                            Some(checked) if shell.set_checked(id, !checked) => {
                                tree_dirty = true;
                                scene_dirty = true;
                                let _ =
                                    ui.set_text(status, &format!("Checked toggled on #{}", id.0));
                            }
                            Some(_) => {}
                            None => {
                                let _ =
                                    ui.set_text(status, &format!("#{} has no checked state", id.0));
                            }
                        }
                    }
                },
                Action::TreeSelect(index) => {
                    if let Some(id) = shell.node_at_row(index) {
                        shell.select(Some(id));
                        tree_dirty = true;
                        scene_dirty = true;
                        if let Some(notice) = shell.notice() {
                            let _ = ui.set_text(status, &notice_text(notice));
                        }
                    }
                }
                Action::OpenChooser => {
                    let _ = ui.activate(open_button);
                }
                Action::Load(path) => {
                    // Dirty guard: opening replaces the document, so ask first
                    // when committed edits are unsaved.
                    if shell.is_dirty() {
                        match ui.show_confirm_dialog(
                            "Discard changes?",
                            "Opening a design discards the current unsaved changes. The autosave journal keeps them recoverable.",
                        ) {
                            Ok(token) => {
                                confirm_token = Some(token);
                                confirm_action = Some(Action::LoadNow(path));
                            }
                            Err(err) => {
                                let _ = ui.set_text(status, &format!("Confirm failed: {err}"));
                            }
                        }
                    } else {
                        pending.borrow_mut().push(Action::LoadNow(path));
                    }
                }
                Action::LoadNow(path) => match shell.load_from(&path) {
                    Ok(()) => {
                        tree_dirty = true;
                        scene_dirty = true;
                        let _ = ui.set_text(status, &format!("Opened {}", path.display()));
                    }
                    Err(err) => {
                        let _ = ui.set_text(status, &format!("Open failed: {err}"));
                    }
                },
                Action::Save => match shell.save_to(&design_file) {
                    Ok(()) => {
                        let _ = ui.set_text(status, &format!("Saved {}", design_file.display()));
                    }
                    Err(err) => {
                        let _ = ui.set_text(status, &format!("Save failed: {err}"));
                    }
                },
                Action::New => {
                    if shell.is_dirty() {
                        match ui.show_confirm_dialog(
                            "Discard changes?",
                            "Creating a new design discards the current unsaved changes. The autosave journal keeps them recoverable.",
                        ) {
                            Ok(token) => {
                                confirm_token = Some(token);
                                confirm_action = Some(Action::NewNow);
                            }
                            Err(err) => {
                                let _ = ui.set_text(status, &format!("Confirm failed: {err}"));
                            }
                        }
                    } else {
                        pending.borrow_mut().push(Action::NewNow);
                    }
                }
                Action::NewNow => {
                    shell.reset("Untitled");
                    inspector_draft.clear();
                    tree_dirty = true;
                    scene_dirty = true;
                    let _ = ui.set_text(status, "New document");
                }
                Action::Exit => {
                    if shell.is_dirty() {
                        match ui.show_confirm_dialog(
                            "Exit with unsaved changes?",
                            "Exiting discards the current unsaved changes; the autosave journal keeps them recoverable on the next launch.",
                        ) {
                            Ok(token) => {
                                confirm_token = Some(token);
                                confirm_action = Some(Action::ExitNow);
                            }
                            Err(err) => {
                                let _ = ui.set_text(status, &format!("Confirm failed: {err}"));
                            }
                        }
                    } else {
                        should_exit.set(true);
                    }
                }
                Action::ExitNow => should_exit.set(true),
                Action::DialogResponse { token, confirmed } => {
                    if confirm_token == Some(token) {
                        confirm_token = None;
                        let next = confirm_action.take();
                        if confirmed {
                            if let Some(next) = next {
                                pending.borrow_mut().push(next);
                            }
                        } else {
                            let _ = ui.set_text(status, "Kept the current design");
                        }
                    }
                }
                Action::RecoverJournal => {
                    if let Some(found) = recovery.take() {
                        shell.adopt(found.snapshot.document);
                        inspector_draft.clear();
                        tree_dirty = true;
                        scene_dirty = true;
                        if let Some(prompt) = recovery_window.take() {
                            let _ = ui.hide(prompt);
                        }
                        let _ = ui.set_text(
                            status,
                            &format!(
                                "Recovered autosave ({} committed edit(s)){}",
                                found.snapshot.checkpoint,
                                if found.from_backup {
                                    ", from the last-good backup"
                                } else {
                                    ""
                                },
                            ),
                        );
                    }
                }
                Action::DiscardJournal => {
                    journal::clear(&journal_file);
                    recovery = None;
                    if let Some(prompt) = recovery_window.take() {
                        let _ = ui.hide(prompt);
                    }
                    let _ = ui.set_text(status, "Autosave discarded");
                }
                Action::LaterJournal => {
                    if let Some(prompt) = recovery_window.take() {
                        let _ = ui.hide(prompt);
                    }
                    // The journal stays on disk: nothing is lost, and the
                    // prompt returns on the next launch.
                }
                Action::RunPreview => {
                    // Live preview in the same Ui: the document's window is a
                    // real native window built from the shared core.
                    match wysiwyg_editor::preview::apply_preview(&mut ui, &shell.doc) {
                        Ok(ids) => {
                            if let Some(preview_window) =
                                shell.doc.window_node().and_then(|w| ids.get(&w.id))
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
            rebuild_tree(&mut ui, tree_list, &shell.doc);
            let _ = ui.set_text(inspector, &inspector_text(&shell.doc, shell.selected));
            let _ = ui.set_text(
                status,
                &format!(
                    "{} node(s), {} undoable",
                    shell.doc.nodes.len(),
                    shell.history.undo_len()
                ),
            );
            let _ = validate_structure(&shell.doc); // commands mirror exactly
            tree_dirty = false;
        }

        // The evidence fixture owns the canvas scene while it runs (B-356);
        // the ordinary editor repaints from the shell's scene builder.
        if scene_dirty && !evidence_mode {
            let _ = ui.set_canvas_scene(canvas, &shell.scene());
            scene_dirty = false;
        }

        // Autosave journal (PLAN-003): debounced while a gesture is active,
        // forced at rest so committed edits are on disk before the editor
        // goes quiet.
        let now_ms = autosave_clock.elapsed().as_millis() as u64;
        let autosave_result = if shell.interaction_idle() {
            shell.autosave_flush(now_ms)
        } else {
            shell.autosave_tick(now_ms)
        };
        if let Some(Err(err)) = autosave_result {
            let _ = ui.set_text(status, &format!("Autosave failed: {err}"));
        }

        std::thread::sleep(std::time::Duration::from_millis(16));
    }

    // Final safety flush: a close that skipped the last tick still journals
    // the committed edits (PLAN-003).
    let _ = shell.autosave_flush(autosave_clock.elapsed().as_millis() as u64);
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}
