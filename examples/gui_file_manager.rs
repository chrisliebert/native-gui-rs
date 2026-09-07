//! Native entry point for the cross-platform file manager example.
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. The GUI shell (FS-003) wires the window, menu bar, split-pane
//! layout (places list + file grid), breadcrumbs, path/filter inputs, and a
//! live status bar to the shared core model (FS-001). File-operation UI
//! (prompts, confirmations, progress) lands in FS-004.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::cell::{Cell, RefCell};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::path::{Component, Path, PathBuf};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::collections::HashSet;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::rc::Rc;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{ContainerDirection, TreeItem, Ui, UiEvent, WidgetKind, WidgetId};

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
#[path = "common/file_manager_core.rs"]
mod file_manager_core;

/// Days-since-epoch → `YYYY-MM-DD` (no chrono dependency).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn format_epoch(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}")
}

/// `Name | Size | Modified` rows for the file grid, from the filtered listing.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn grid_rows(model: &file_manager_core::FileManagerModel) -> Vec<Vec<String>> {
    model
        .visible_entries()
        .iter()
        .map(|(_, entry)| {
            let size = if entry.is_dir {
                "—".to_owned()
            } else {
                file_manager_core::human_size(entry.size)
            };
            let modified = entry
                .modified
                .map(format_epoch)
                .unwrap_or_else(|| "—".to_owned());
            vec![entry.name.clone(), size, modified]
        })
        .collect()
}

/// Collects folder-tree nodes, one level per expanded directory. Row order
/// matches `TreeItem::indented_rows`, with `paths` kept in parallel.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn collect_tree(
    path: &Path,
    node_label: String,
    expanded: &HashSet<PathBuf>,
    items: &mut Vec<TreeItem>,
    paths: &mut Vec<PathBuf>,
) {
    paths.push(path.to_path_buf());
    let mut item = TreeItem::new(node_label);
    if expanded.contains(path) {
        if let Ok(read) = std::fs::read_dir(path) {
            let mut dirs: Vec<PathBuf> = read
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
                .map(|entry| entry.path())
                .collect();
            dirs.sort();
            let mut children = Vec::new();
            for dir in dirs {
                let label = dir
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("/")
                    .to_owned();
                collect_tree(&dir, label, expanded, &mut children, paths);
            }
            item.children = children;
        }
    }
    items.push(item);
}

/// Rebuilds the sidebar folder tree rooted at `root`.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn rebuild_tree(
    root: &Path,
    expanded: &HashSet<PathBuf>,
    items: &mut Vec<TreeItem>,
    paths: &mut Vec<PathBuf>,
) {
    items.clear();
    paths.clear();
    collect_tree(root, "Home".to_owned(), expanded, items, paths);
}

/// Replaces the breadcrumb buttons for `dir`. One button per path component;
/// clicking button N navigates to the path built from components 0..=N.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn rebuild_breadcrumbs<B: native_gui_rs::Backend>(
    ui: &mut Ui<B>,
    toolbar: WidgetId,
    crumbs: &mut Vec<(WidgetId, PathBuf)>,
    dir: &Path,
    home: &Path,
) {
    for (id, _) in crumbs.drain(..) {
        let _ = ui.remove(id);
    }

    let mut target = PathBuf::new();
    for component in dir.components() {
        match component {
            Component::RootDir => target.push("/"),
            Component::Prefix(prefix) => target.push(prefix.as_os_str()),
            Component::Normal(name) => target.push(name),
            _ => continue,
        }
        let label = if target == *home {
            "Home".to_owned()
        } else {
            target
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("/")
                .to_owned()
        };
        if let Ok(button) = ui.create(WidgetKind::Button, Some(&label)) {
            let _ = ui.attach(toolbar, button);
            crumbs.push((button, target.clone()));
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    use file_manager_core::{FileManagerModel, OpenOutcome, RealFs};

    let backend =
        platform_backend::make_backend("NativeGuiRsFileManager").expect("create backend");
    let mut ui = Ui::new(backend);

    // --- Shell widgets -------------------------------------------------
    let window = ui
        .create(WidgetKind::Window, Some("File Manager"))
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
    let split = ui
        .create(WidgetKind::SplitPane, None)
        .expect("create split");
    let places = ui
        .create(WidgetKind::DataList, None)
        .expect("create places");
    let left_col = ui
        .create(WidgetKind::Container, None)
        .expect("create left column");
    let tree = ui
        .create(WidgetKind::TreeView, None)
        .expect("create tree");
    let grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("create grid");
    let status = ui
        .create(WidgetKind::Label, Some("Ready"))
        .expect("create status");

    let back_btn = ui
        .create(WidgetKind::Button, Some("←"))
        .expect("back button");
    let forward_btn = ui
        .create(WidgetKind::Button, Some("→"))
        .expect("forward button");
    let up_btn = ui
        .create(WidgetKind::Button, Some("↑"))
        .expect("up button");
    let home_btn = ui
        .create(WidgetKind::Button, Some("⌂"))
        .expect("home button");
    let path_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("path input");
    let filter_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("filter input");

    ui.attach(window, column).expect("attach column");
    ui.attach(column, toolbar).expect("attach toolbar");
    ui.attach(column, split).expect("attach split");
    ui.attach(column, status).expect("attach status");
    ui.attach(toolbar, back_btn).expect("attach back");
    ui.attach(toolbar, forward_btn).expect("attach forward");
    ui.attach(toolbar, up_btn).expect("attach up");
    ui.attach(toolbar, home_btn).expect("attach home");
    ui.attach(toolbar, path_input).expect("attach path");
    ui.attach(toolbar, filter_input).expect("attach filter");
    ui.set_container_direction(left_col, ContainerDirection::Vertical)
        .expect("left column direction");
    ui.attach(left_col, places).expect("attach places");
    ui.attach(left_col, tree).expect("attach tree");
    ui.attach(split, left_col).expect("attach left column");
    ui.attach(split, grid).expect("attach grid");

    // --- Menu bar ------------------------------------------------------
    let menu = ui.create_menu().expect("create menu");
    let file = ui.add_submenu(menu, "File").expect("add File");
    let mi_open = ui.add_menu_item(file, "Open").expect("add Open");
    // New Folder / Rename / Delete / Copy / Cut / Paste are added now so the
    // bar is complete; their prompts + confirmation dialogs land in FS-004.
    let _ = ui.add_menu_item(file, "New Folder").expect("add New Folder");
    let _ = ui.add_menu_item(file, "Rename").expect("add Rename");
    let _ = ui.add_menu_item(file, "Delete").expect("add Delete");
    let mi_exit = ui.add_menu_item(file, "Exit").expect("add Exit");
    let edit = ui.add_submenu(menu, "Edit").expect("add Edit");
    let _ = ui.add_menu_item(edit, "Copy").expect("add Copy");
    let _ = ui.add_menu_item(edit, "Cut").expect("add Cut");
    let _ = ui.add_menu_item(edit, "Paste").expect("add Paste");
    let view = ui.add_submenu(menu, "View").expect("add View");
    let mi_refresh = ui.add_menu_item(view, "Refresh").expect("add Refresh");
    let mi_hidden = ui
        .add_menu_item(view, "Show Hidden")
        .expect("add Show Hidden");
    let go = ui.add_submenu(menu, "Go").expect("add Go");
    let mi_up = ui.add_menu_item(go, "Up").expect("add Up");
    let mi_back = ui.add_menu_item(go, "Back").expect("add Back");
    let mi_forward = ui.add_menu_item(go, "Forward").expect("add Forward");
    let mi_home = ui.add_menu_item(go, "Home").expect("add Home");
    let help = ui.add_submenu(menu, "Help").expect("add Help");
    let _ = ui.add_menu_item(help, "About").expect("add About");
    ui.attach_menu_to_window(window, menu).expect("attach menu");

    ui.set_layout_root(window).expect("register layout root");
    ui.set_size(window, 960, 600).expect("set size");
    ui.show(window).expect("show window");

    // --- Core model + initial state ------------------------------------
    let mut model = FileManagerModel::new(Box::new(RealFs::new()));
    let home_dir = model.current_dir().to_path_buf();
    ui.set_data_list_items(places, &[home_dir.display().to_string()])
        .expect("seed places");

    let mut expanded: HashSet<PathBuf> = HashSet::new();
    for ancestor in home_dir.ancestors() {
        expanded.insert(ancestor.to_path_buf());
    }
    let mut tree_items: Vec<TreeItem> = Vec::new();
    let mut tree_paths: Vec<PathBuf> = Vec::new();
    rebuild_tree(&home_dir, &expanded, &mut tree_items, &mut tree_paths);
    let _ = ui.set_tree_items(tree, &tree_items);

    let mut crumbs: Vec<(WidgetId, PathBuf)> = Vec::new();
    rebuild_breadcrumbs(&mut ui, toolbar, &mut crumbs, model.current_dir(), &home_dir);
    let _ = ui.set_text(path_input, &home_dir.display().to_string());
    let _ = ui.set_data_grid_rows(grid, &grid_rows(&model));
    let _ = ui.set_text(status, &model.status_text());

    // --- Event loop ----------------------------------------------------
    enum Action {
        Navigate(PathBuf),
        Up,
        Back,
        Forward,
        Home,
        Refresh,
        ToggleHidden,
        Open,
        Select(usize),
        SelectByName(String),
        SetFilter(String),
        TreeSelect(usize),
    }

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || should_exit_close.set(true))
        .expect("register close callback");

    let pending: Rc<RefCell<Vec<Action>>> = Rc::new(RefCell::new(Vec::new()));
    let mut show_hidden = false;

    while !should_exit.get() {
        let pending_loop = Rc::clone(&pending);
        let crumbs_snapshot = crumbs.clone();
        ui.dispatch_events(|event| {
            let mut actions = pending_loop.borrow_mut();
            match event {
                UiEvent::Clicked { widget_id } => {
                    if widget_id == back_btn {
                        actions.push(Action::Back);
                    } else if widget_id == forward_btn {
                        actions.push(Action::Forward);
                    } else if widget_id == up_btn {
                        actions.push(Action::Up);
                    } else if widget_id == home_btn {
                        actions.push(Action::Home);
                    } else if let Some((_, path)) =
                        crumbs_snapshot.iter().find(|(id, _)| *id == widget_id)
                    {
                        actions.push(Action::Navigate(path.clone()));
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    index,
                } => {
                    if widget_id == places {
                        actions.push(Action::Home);
                    } else if widget_id == tree {
                        if let Some(index) = index {
                            actions.push(Action::TreeSelect(index));
                        }
                    } else if widget_id == grid {
                        // Prefer the row position the backend reports; fall
                        // back to name matching when no index is available.
                        if let Some(index) = index {
                            actions.push(Action::Select(index));
                        } else if let Some(name) = selected {
                            actions.push(Action::SelectByName(name));
                        }
                    }
                }
                UiEvent::TextChanged { widget_id, text } => {
                    if widget_id == filter_input {
                        actions.push(Action::SetFilter(text));
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_open {
                        actions.push(Action::Open);
                    } else if item_id == mi_refresh {
                        actions.push(Action::Refresh);
                    } else if item_id == mi_hidden {
                        actions.push(Action::ToggleHidden);
                    } else if item_id == mi_up {
                        actions.push(Action::Up);
                    } else if item_id == mi_back {
                        actions.push(Action::Back);
                    } else if item_id == mi_forward {
                        actions.push(Action::Forward);
                    } else if item_id == mi_home {
                        actions.push(Action::Home);
                    } else if item_id == mi_exit {
                        should_exit.set(true);
                    }
                }
                UiEvent::WindowClosed { widget_id } => {
                    if widget_id == window {
                        should_exit.set(true);
                    }
                }
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        let actions: Vec<Action> = pending.borrow_mut().drain(..).collect();
        let mut entries_dirty = false;
        let mut dir_dirty = false;

        for action in actions {
            match action {
                Action::Navigate(path) => {
                    dir_dirty |= model.navigate_to(path).is_ok();
                }
                Action::Up => dir_dirty |= model.up().is_ok(),
                Action::Back => dir_dirty |= model.back().is_ok(),
                Action::Forward => dir_dirty |= model.forward().is_ok(),
                Action::Home => dir_dirty |= model.navigate_to(home_dir.clone()).is_ok(),
                Action::Refresh => {
                    model.last_action = match model.refresh() {
                        Ok(()) => "Refreshed".to_owned(),
                        Err(err) => format!("Refresh failed: {err}"),
                    };
                    entries_dirty = true;
                }
                Action::ToggleHidden => {
                    show_hidden = !show_hidden;
                    model.set_show_hidden(show_hidden);
                    entries_dirty = true;
                }
                Action::Open => match model.open_selected() {
                    Ok(OpenOutcome::EnteredDir) => {
                        entries_dirty = true;
                        dir_dirty = true;
                    }
                    Ok(OpenOutcome::Launched(path)) => {
                        model.last_action = format!("Opened {}", path.display());
                    }
                    Err(err) => {
                        model.last_action = format!("Open failed: {err}");
                    }
                },
                Action::Select(index) => {
                    model.select(vec![index]);
                }
                Action::SelectByName(name) => {
                    let index = model
                        .visible_entries()
                        .iter()
                        .find_map(|(index, entry)| (entry.name == name).then_some(*index));
                    if let Some(index) = index {
                        model.select(vec![index]);
                    }
                }
                Action::SetFilter(filter) => {
                    model.set_filter(filter);
                    entries_dirty = true;
                }
                Action::TreeSelect(index) => {
                    if let Some(path) = tree_paths.get(index).cloned() {
                        if path.is_dir() {
                            if expanded.contains(&path) {
                                expanded.remove(&path);
                            } else {
                                expanded.insert(path.clone());
                            }
                            if model.navigate_to(path).is_ok() {
                                entries_dirty = true;
                                dir_dirty = true;
                            }
                        }
                    }
                }
            }
        }

        if dir_dirty {
            rebuild_breadcrumbs(
                &mut ui,
                toolbar,
                &mut crumbs,
                model.current_dir(),
                &home_dir,
            );
            let _ = ui.set_text(path_input, &model.current_dir().display().to_string());
            entries_dirty = true;
            rebuild_tree(&home_dir, &expanded, &mut tree_items, &mut tree_paths);
            let _ = ui.set_tree_items(tree, &tree_items);
        }
        if entries_dirty {
            let _ = ui.set_data_grid_rows(grid, &grid_rows(&model));
        }
        let _ = ui.set_text(status, &model.status_text());

        if !should_exit.get() {
            std::thread::sleep(Duration::from_millis(16));
        }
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

