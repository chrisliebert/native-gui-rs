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
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::cell::{Cell, RefCell};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::collections::HashSet;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::path::{Component, Path, PathBuf};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::rc::Rc;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    IconRole, RowSet, TaskEvent, TaskToken, ThemeMode, ToolId, ToolSpec, ToolbarItem, TreeItem, Ui,
    UiEvent, UiProxy, WidgetId, WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_utils.rs"]
mod showcase_utils;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/file_manager_core.rs"]
mod file_manager_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/file_manager_ops.rs"]
mod file_manager_ops;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/file_manager_bookmarks.rs"]
mod file_manager_bookmarks;

/// Days-since-epoch → `YYYY-MM-DD` (no chrono dependency).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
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

/// Stable tool ids for the file manager's navigation toolbar (NPC-008e,
/// B-394): application-owned values, so a rebuilt tool list keeps pointing at
/// the same commands.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_BACK: ToolId = ToolId(1);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_FORWARD: ToolId = ToolId(2);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_UP: ToolId = ToolId(3);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_HOME: ToolId = ToolId(4);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_NEW_FOLDER: ToolId = ToolId(5);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_DELETE: ToolId = ToolId(6);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_REFRESH: ToolId = ToolId(7);

/// Navigation tools for the file manager's `WidgetKind::Toolbar` (B-394,
/// ARTPROV-UI-003): art-provider icons with word labels, replacing the
/// arrow glyphs that fell back to tofu boxes on fonts without them (B-482).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn nav_toolbar_items() -> Vec<ToolbarItem> {
    let tool = |id: ToolId, label: &str, role: IconRole, tooltip: &str| {
        ToolbarItem::Tool(
            ToolSpec::new(id, label)
                .with_icon(role)
                .with_tooltip(tooltip),
        )
    };
    vec![
        tool(TOOL_BACK, "Back", IconRole::NavigateBack, "Back"),
        tool(
            TOOL_FORWARD,
            "Forward",
            IconRole::NavigateForward,
            "Forward",
        ),
        tool(TOOL_UP, "Up", IconRole::NavigateUp, "Up one folder"),
        tool(TOOL_HOME, "Home", IconRole::Home, "Home folder"),
        ToolbarItem::Separator,
        tool(
            TOOL_NEW_FOLDER,
            "New Folder",
            IconRole::Folder,
            "Create new folder (Ctrl+Shift+N)",
        ),
        tool(
            TOOL_DELETE,
            "Delete",
            IconRole::Delete,
            "Delete selected (Delete)",
        ),
        tool(
            TOOL_REFRESH,
            "Refresh",
            IconRole::Refresh,
            "Refresh directory (F5)",
        ),
    ]
}

/// `Type | Size | Modified` rows for the file grid, from the filtered
/// listing. Rendered as single fixed-width strings because the grid is a
/// `ListView` (row widgets support selection events and drag-and-drop;
/// `DataGrid` row support is tracked as backlog item B-031). The leading tag
/// comes from the portable `file_manager_ops::type_tag` set (B-482: no emoji,
/// which the Win32 GDI list box cannot render).
///
/// Each row carries its stable entry index so row events
/// (`SelectionChanged`/`SelectByName`) map back to `FileManagerModel`
/// entries instead of treating the row position as an entry index (FS-310).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn file_entry_icon(is_dir: bool) -> IconRole {
    if is_dir {
        IconRole::Folder
    } else {
        IconRole::File
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn grid_rows_with_icons(
    model: &file_manager_core::FileManagerModel,
) -> (Vec<String>, Vec<Option<usize>>, Vec<Option<IconRole>>) {
    let mut texts = Vec::new();
    let mut indices = Vec::new();
    let mut icons = Vec::new();
    let visible = model.visible_entries();
    let size_width = visible
        .iter()
        .map(|(_, e)| {
            if e.is_dir {
                1
            } else {
                file_manager_core::human_size(e.size).len()
            }
        })
        .max()
        .unwrap_or(6)
        .max(6);

    for (index, entry) in visible {
        let size = if entry.is_dir {
            "-".to_owned()
        } else {
            file_manager_core::human_size(entry.size)
        };
        let modified = entry
            .modified
            .map(format_epoch)
            .unwrap_or_else(|| "-".to_owned());
        let tag = file_manager_ops::type_tag(&entry.name, entry.is_dir);
        texts.push(file_manager_core::format_aligned_file_row(
            tag,
            &size,
            &modified,
            &entry.name,
            size_width,
        ));
        indices.push(Some(index));
        icons.push(Some(file_entry_icon(entry.is_dir)));
    }
    (texts, indices, icons)
}

#[cfg(all(
    test,
    any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )
))]
fn grid_rows(model: &file_manager_core::FileManagerModel) -> (Vec<String>, Vec<Option<usize>>) {
    let (texts, indices, _) = grid_rows_with_icons(model);
    (texts, indices)
}

/// Rows and row→listing map for the active tab's view (FS-314).
///
/// While a search-results view is active its rows are an overlay: they
/// address the result set (through `TabState::search().entry_at`), never the
/// browsed folder's listing, so selecting a result can never act on an
/// unrelated entry (the FS-310/FS-314 defect).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn active_grid_with_icons(
    tab: &file_manager_core::TabState,
) -> (Vec<String>, Vec<Option<usize>>, Vec<Option<IconRole>>) {
    match tab.search() {
        Some(search) => {
            let icons = search
                .entries
                .iter()
                .map(|entry| Some(file_entry_icon(entry.is_dir)))
                .collect();
            (search.rows(), vec![None; search.len()], icons)
        }
        None => grid_rows_with_icons(&tab.model),
    }
}

#[cfg(all(
    test,
    any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )
))]
fn active_grid(tab: &file_manager_core::TabState) -> (Vec<String>, Vec<Option<usize>>) {
    let (texts, indices, _) = active_grid_with_icons(tab);
    (texts, indices)
}

/// Incremental grid population (FS-320): render the first rows immediately,
/// then keep extending the listing a chunk per frame, so a 10,000-entry
/// folder never blocks the event loop in one `set_data_list_items` call.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const GRID_INITIAL_ROWS: usize = 500;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const GRID_ROW_CHUNK: usize = 2_500;

/// Display payload returned by [`view_grid_with_icons`].
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
struct GridViewRows {
    texts: Vec<String>,
    map: Vec<Option<usize>>,
    icons: Vec<Option<IconRole>>,
    total: usize,
}

/// Rows the file grid shows for the active tab (FS-314/FS-320): the
/// authoritative rows come from [`active_grid`]; this layer adds the
/// empty-state placeholder, the incremental-population marker while a large
/// listing is still being pushed row by row, and the truncation note at the
/// 10,000-entry cap. Returns the display rows, their listing map, their
/// icon roles, and the raw row count (markers excluded).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn view_grid_with_icons(tab: &file_manager_core::TabState, limit: usize) -> GridViewRows {
    let (all_texts, all_map, all_icons) = active_grid_with_icons(tab);
    let total = all_texts.len();
    if total == 0 {
        let placeholder = if tab.is_searching() {
            "(no matches)"
        } else {
            "(empty folder)"
        };
        return GridViewRows {
            texts: vec![placeholder.to_owned()],
            map: vec![None],
            icons: vec![None],
            total,
        };
    }
    let shown = limit.min(total);
    let mut texts: Vec<String> = all_texts[..shown].to_vec();
    let mut map: Vec<Option<usize>> = all_map[..shown].to_vec();
    let mut icons: Vec<Option<IconRole>> = all_icons[..shown].to_vec();
    if shown < total {
        texts.push(format!("… {} more row(s) loading", total - shown));
        map.push(None);
        icons.push(None);
    } else if !tab.is_searching() && tab.model.listing_truncated() {
        texts.push(format!(
            "… more entries not shown ({} entry cap)",
            file_manager_core::LIST_CAP
        ));
        map.push(None);
        icons.push(None);
    }
    GridViewRows {
        texts,
        map,
        icons,
        total,
    }
}

#[cfg(all(
    test,
    any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )
))]
fn view_grid(
    tab: &file_manager_core::TabState,
    limit: usize,
) -> (Vec<String>, Vec<Option<usize>>, usize) {
    let GridViewRows {
        texts, map, total, ..
    } = view_grid_with_icons(tab, limit);
    (texts, map, total)
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn sync_grid_rows_with_icons<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    grid: WidgetId,
    texts: &[String],
    indices: &[Option<usize>],
    icons: &[Option<IconRole>],
) {
    let row_sets: Vec<RowSet> = texts
        .iter()
        .zip(indices.iter())
        .enumerate()
        .map(|(pos, (text, maybe_idx))| {
            let key = match maybe_idx {
                Some(idx) => *idx as u64 + 1,
                None => u64::MAX - pos as u64,
            };
            RowSet::new(key, &[text])
        })
        .collect();
    let _ = ui.set_rows_keyed(grid, &row_sets);
    let _ = ui.set_row_icons(grid, icons);
}

/// Paths of a model's current selection (FS-315): the shell turns a
/// Copy/Cut gesture into clipboard sources from whichever pane the user
/// acted on.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn selection_paths(model: &file_manager_core::FileManagerModel) -> Vec<PathBuf> {
    model
        .selected_entries()
        .iter()
        .map(|entry| entry.path.clone())
        .collect()
}

/// Clipboard sources for a Copy/Cut gesture (FS-315): the highlighted
/// search result while a results view is active, otherwise the active
/// pane's selection - never the other pane's or the browsed folder's
/// entries while results are shown.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn active_sources(
    tab: &file_manager_core::TabState,
    right_active: bool,
    right: Option<&file_manager_core::FileManagerModel>,
    search_cursor: Option<usize>,
) -> Vec<PathBuf> {
    if right_active {
        return right.map(selection_paths).unwrap_or_default();
    }
    if tab.is_searching() {
        return search_cursor
            .and_then(|row| tab.search().and_then(|search| search.entry_at(row)))
            .map(|entry| vec![entry.path.clone()])
            .unwrap_or_default();
    }
    selection_paths(&tab.model)
}

/// Directory a paste lands in (FS-315): the active pane's folder.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn paste_target(
    tab: &file_manager_core::FileManagerModel,
    right_active: bool,
    right: Option<&file_manager_core::FileManagerModel>,
) -> Option<PathBuf> {
    if right_active {
        right.map(|model| model.current_dir().to_path_buf())
    } else {
        Some(tab.current_dir().to_path_buf())
    }
}

/// Validates a paste against the window clipboard (FS-315): stale sources
/// (deleted or moved since the Copy/Cut) are dropped with a report, and the
/// surviving sources plus any stale-source message are returned to the shell
/// so the paste never fails silently on a missing entry.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn prepare_paste(
    clipboard: &mut file_manager_core::Clipboard,
    fs: &dyn file_manager_core::Fs,
) -> (Vec<PathBuf>, Option<String>) {
    let total = clipboard.sources.len();
    let dropped = clipboard.drop_stale_sources(fs);
    let note = if dropped == 0 {
        None
    } else if clipboard.sources.is_empty() {
        Some(format!("Clipboard: all {total} source(s) no longer exist"))
    } else {
        Some(format!(
            "Clipboard: {dropped} of {total} source(s) no longer exist"
        ))
    };
    (clipboard.sources.clone(), note)
}

/// Collects folder-tree nodes, one level per expanded directory. Row order
/// matches `TreeItem::indented_rows`, with `paths` kept in parallel.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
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
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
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

/// Rebuilds the places list (GH-025): the standard quick places plus saved
/// bookmarks, composed by `file_manager_ops::place_rows` (Home first and
/// labeled "Home"; only bookmarks carry the pin marker). `paths` is kept
/// parallel to the list rows for selection lookups.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn refresh_places<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    places: WidgetId,
    paths: &mut Vec<PathBuf>,
    bookmarks: &file_manager_bookmarks::Bookmarks,
    home: &Path,
) {
    let mut rows = file_manager_ops::place_rows(home, &bookmarks.paths);
    if std::env::var_os("NATIVE_GUI_FILE_MANAGER_FOLDER").is_some() {
        // Under synthetic capture fixture, ensure quick places never leak real host user directories (B-1347).
        rows.retain(|place| {
            place.path.starts_with(home)
                || place.name == "Home"
                || place.name == "Root"
                || place.path == Path::new("/")
        });
        for sub in &["Documents", "Projects"] {
            let sub_path = home.join(sub);
            if sub_path.is_dir() && !rows.iter().any(|r| r.path == sub_path) {
                rows.push(file_manager_ops::Place {
                    name: sub.to_string(),
                    path: sub_path,
                });
            }
        }
    }
    paths.clear();
    paths.extend(rows.iter().map(|row| row.path.clone()));
    let row_sets: Vec<RowSet> = rows
        .iter()
        .enumerate()
        .map(|(idx, row)| RowSet::new(idx as u64 + 1, &[&row.name]))
        .collect();
    let place_icons: Vec<Option<IconRole>> = rows
        .iter()
        .map(|row| {
            Some(if row.name == "Home" {
                IconRole::Home
            } else {
                IconRole::Folder
            })
        })
        .collect();
    let _ = ui.set_rows_keyed(places, &row_sets);
    let _ = ui.set_row_icons(places, &place_icons);
}

/// Folder name shown by a tab bar button.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn tab_folder_name(tab: &file_manager_core::TabState) -> String {
    tab.model
        .current_dir()
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("root")
        .to_owned()
}

/// Label for one tab (FS-318): the folder name, an occurrence counter when
/// duplicate names make tabs indistinguishable (`name (2)`), and a leading
/// ASCII caret on the active tab (B-482: no pictographs on the Win32 lane).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn tab_bar_label(names: &[String], active: usize, index: usize) -> String {
    let occurrence = names[..index]
        .iter()
        .filter(|other| **other == names[index])
        .count()
        + 1;
    let base = if occurrence > 1 {
        format!("{} ({occurrence})", names[index])
    } else {
        names[index].clone()
    };
    if index == active {
        format!("> {base}")
    } else {
        format!("  {base}")
    }
}

/// Replaces the tab-bar buttons. One button per tab (the active tab carries
/// the `>` marker) plus a per-tab `x` close control (GH-026) and a trailing
/// `+` button whose id is written back to `plus` (the previous `+` is
/// removed first so repeated rebuilds never accumulate buttons).
///
/// The bar is a `Container` of `Button`s on purpose: the library `Tabs`
/// widget has no label setter (B-042), so this is the documented interim
/// contract until that setter lands in `src/**` (B-492 kept it, migrating
/// once the library side is available).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn rebuild_tab_bar<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    tab_bar: WidgetId,
    buttons: &mut Vec<WidgetId>,
    close_buttons: &mut Vec<WidgetId>,
    plus: &mut Option<WidgetId>,
    tabs: &[file_manager_core::TabState],
    active: usize,
) {
    if let Some(id) = plus.take() {
        let _ = ui.remove(id);
    }
    for id in buttons.drain(..) {
        let _ = ui.remove(id);
    }
    for id in close_buttons.drain(..) {
        let _ = ui.remove(id);
    }

    let names: Vec<String> = tabs.iter().map(tab_folder_name).collect();
    for (index, _) in tabs.iter().enumerate() {
        let label = tab_bar_label(&names, active, index);
        if let Ok(button) = ui.create(WidgetKind::Button, Some(&label)) {
            let _ = ui.attach(tab_bar, button);
            buttons.push(button);
            if let Ok(close) = ui.create(WidgetKind::Button, Some("x")) {
                let _ = ui.attach(tab_bar, close);
                close_buttons.push(close);
            }
        }
    }

    let button = ui
        .create(WidgetKind::Button, Some("+"))
        .expect("create plus button");
    let _ = ui.attach(tab_bar, button);
    *plus = Some(button);
}

/// Replaces the breadcrumb buttons for `dir`. One button per path component;
/// clicking button N navigates to the path built from components 0..=N.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn rebuild_breadcrumbs<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    crumb_bar: WidgetId,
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
            // A Windows drive prefix (`C:`) and the root after it form one
            // `C:\` crumb; on their own they showed as two `/` buttons.
            Component::Prefix(prefix) => {
                target.push(prefix.as_os_str());
                continue;
            }
            Component::RootDir => target.push(std::path::MAIN_SEPARATOR_STR),
            Component::Normal(name) => target.push(name),
            _ => continue,
        }
        let label = if target == *home {
            "Home".to_owned()
        } else {
            target
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_owned)
                .unwrap_or_else(|| target.display().to_string())
        };
        if let Ok(button) = ui.create(WidgetKind::Button, Some(&label)) {
            // Give adequate width/allocation and vertical height so breadcrumbs are not clipped (B-1360)
            let min_width = (label.len() as i32 * 9 + 32).max(64);
            let _ = ui.set_min_size(button, min_width, 32);
            let _ = ui.attach(crumb_bar, button);
            crumbs.push((button, target.clone()));
        }
    }
}

/// A running background file operation (FS-313, B-487): its cancellation
/// handle, worker thread, and the typed result channel the worker fills before
/// reporting `TaskEvent::Finished`.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
struct RunningOp {
    kind: OpKind,
    overwrite: bool,
    token: TaskToken,
    handle: Option<std::thread::JoinHandle<()>>,
    receiver: std::sync::mpsc::Receiver<OpResult>,
    /// Tab that started the operation; results are applied to that tab even
    /// when the user switches tabs while the worker runs (FS-314).
    tab: usize,
    /// The needle of a search operation (kept so the completed results view
    /// can label itself).
    needle: Option<String>,
    /// Whether the operation targets the right pane (FS-315): a paste into
    /// the right pane refreshes that pane, not the active tab's listing.
    right_pane: bool,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum OpKind {
    Paste,
    Move,
    /// Copy of external OS-dropped files (`FilesDropped`); unlike `Paste`
    /// it never consults or clears the window clipboard.
    Copy,
    Search,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
impl OpKind {
    fn label(self) -> &'static str {
        match self {
            OpKind::Paste => "Paste",
            OpKind::Move => "Move",
            OpKind::Copy => "Copy",
            OpKind::Search => "Search",
        }
    }
}

/// Worker result, delivered over a channel so the UI thread keeps the typed
/// error: the overwrite prompt needs `AlreadyExists`, not a message string.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
enum OpResult {
    Transfer(Result<file_manager_core::TransferOutcome, file_manager_core::FsError>),
    Search(Result<file_manager_core::SearchOutcome, file_manager_core::FsError>),
}

/// Deadline for worker lifecycle completions (B-506/B-530 lossless contract).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const WORKER_TIMEOUT: Duration = Duration::from_secs(5);

/// Worker-local `RealFs` (the model's `Fs` is not `Send`), chunked `TaskEvent`
/// progress, and cooperative cancellation through the task token.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[allow(clippy::too_many_arguments)]
fn spawn_paste_worker(
    proxy: UiProxy,
    token: TaskToken,
    progress_widget: WidgetId,
    target: PathBuf,
    mode: file_manager_core::ClipboardMode,
    sources: Vec<PathBuf>,
    overwrite: bool,
) -> (
    std::thread::JoinHandle<()>,
    std::sync::mpsc::Receiver<OpResult>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let fs = file_manager_core::RealFs::new();
        let mut last = -1i32;
        let result = file_manager_core::paste_into(
            &fs,
            &target,
            &mode,
            &sources,
            overwrite,
            &|| token.is_cancelled(),
            &mut |done, total| {
                let percent = file_manager_ops::progress_percent(done, total) as i32;
                if percent != last {
                    last = percent;
                    let _ = proxy.progress(&token, f64::from(percent));
                    let _ = proxy.set_value(progress_widget, percent);
                }
            },
        );
        if tx.send(OpResult::Transfer(result)).is_err() {
            let _ = proxy.fail_lossless(&token, "transfer receiver disconnected", WORKER_TIMEOUT);
        } else if let Err(err) = proxy.finish_lossless(&token, WORKER_TIMEOUT) {
            eprintln!("paste worker failed to post completion: {err:?}");
        }
    });
    (handle, rx)
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn spawn_move_worker(
    proxy: UiProxy,
    token: TaskToken,
    progress_widget: WidgetId,
    target: PathBuf,
    sources: Vec<PathBuf>,
) -> (
    std::thread::JoinHandle<()>,
    std::sync::mpsc::Receiver<OpResult>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let fs = file_manager_core::RealFs::new();
        let mut last = -1i32;
        let result = file_manager_core::move_into(
            &fs,
            &target,
            &sources,
            &|| token.is_cancelled(),
            &mut |done, total| {
                let percent = file_manager_ops::progress_percent(done, total) as i32;
                if percent != last {
                    last = percent;
                    let _ = proxy.progress(&token, f64::from(percent));
                    let _ = proxy.set_value(progress_widget, percent);
                }
            },
        );
        if tx.send(OpResult::Transfer(result)).is_err() {
            let _ = proxy.fail_lossless(&token, "move receiver disconnected", WORKER_TIMEOUT);
        } else if let Err(err) = proxy.finish_lossless(&token, WORKER_TIMEOUT) {
            eprintln!("move worker failed to post completion: {err:?}");
        }
    });
    (handle, rx)
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn spawn_search_worker(
    proxy: UiProxy,
    token: TaskToken,
    progress_widget: WidgetId,
    root: PathBuf,
    needle: String,
) -> (
    std::thread::JoinHandle<()>,
    std::sync::mpsc::Receiver<OpResult>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let fs = file_manager_core::RealFs::new();
        let mut last = -1i32;
        let result = file_manager_core::search_entries(
            &fs,
            &root,
            &needle,
            &|| token.is_cancelled(),
            &mut |visited, cap| {
                let percent = file_manager_ops::progress_percent(visited, cap) as i32;
                if percent != last {
                    last = percent;
                    let _ = proxy.progress(&token, f64::from(percent));
                    let _ = proxy.set_value(progress_widget, percent);
                }
            },
        );
        if tx.send(OpResult::Search(result)).is_err() {
            let _ = proxy.fail_lossless(&token, "search receiver disconnected", WORKER_TIMEOUT);
        } else if let Err(err) = proxy.finish_lossless(&token, WORKER_TIMEOUT) {
            eprintln!("search worker failed to post completion: {err:?}");
        }
    });
    (handle, rx)
}

/// Registers a freshly spawned worker as the running operation and reveals
/// its cancel affordance.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[allow(clippy::too_many_arguments)] // mirrors move_selection_async (B-522)
fn start_op<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    running: &mut Option<RunningOp>,
    kind: OpKind,
    overwrite: bool,
    token: TaskToken,
    worker: (
        std::thread::JoinHandle<()>,
        std::sync::mpsc::Receiver<OpResult>,
    ),
    progress_widget: WidgetId,
    cancel_button: WidgetId,
    tab: usize,
    needle: Option<String>,
    right_pane: bool,
) {
    let (handle, receiver) = worker;
    *running = Some(RunningOp {
        kind,
        overwrite,
        token,
        handle: Some(handle),
        receiver,
        tab,
        needle,
        right_pane,
    });
    let _ = ui.set_value(progress_widget, 0);
    let _ = ui.show(progress_widget);
    let _ = ui.set_enabled(cancel_button, true);
    let _ = ui.show(cancel_button);
}

/// Starts an async drag-and-drop transfer (FS-313, B-487): `Move` for
/// in-app row drags, `Copy` for external OS file drops. Sources and target
/// are already resolved and validated with `file_manager_ops::check_drop`.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[allow(clippy::too_many_arguments)]
fn start_transfer_async<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    proxy: &UiProxy,
    running: &mut Option<RunningOp>,
    kind: OpKind,
    sources: Vec<PathBuf>,
    target: PathBuf,
    progress_widget: WidgetId,
    cancel_button: WidgetId,
    tab: usize,
    right_pane: bool,
) -> String {
    if running.is_some() {
        return "Another operation is running".to_owned();
    }
    let count = sources.len();
    let token = proxy.start_task();
    let worker = if kind == OpKind::Copy {
        spawn_paste_worker(
            proxy.clone(),
            token.clone(),
            progress_widget,
            target,
            file_manager_core::ClipboardMode::Copy,
            sources,
            false,
        )
    } else {
        spawn_move_worker(
            proxy.clone(),
            token.clone(),
            progress_widget,
            target,
            sources,
        )
    };
    start_op(
        ui,
        running,
        kind,
        false,
        token,
        worker,
        progress_widget,
        cancel_button,
        tab,
        None,
        right_pane,
    );
    if kind == OpKind::Copy {
        format!("Copying {count} item(s)…")
    } else {
        format!("Moving {count} item(s)…")
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let tour = showcase_utils::file_manager_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return;
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        let _ = platform_backend::run_app(
            "NativeGuiRsFileManager",
            "File Manager",
            showcase::Showcased::from_env(showcase_utils::ShowcaseFileManagerApp::new(), tour),
        );
        return;
    }

    use file_manager_core::{FileManagerModel, OpenOutcome, RealFs};

    let backend = platform_backend::make_backend("NativeGuiRsFileManager").expect("create backend");
    let mut ui = Ui::new(backend);

    // DX-010 demo-styling contract: app-style examples adopt the built-in
    // theme at startup and take their shell spacing from the theme scale, so
    // one composition reads natively on every backend and stays reproducible
    // for captures. All platforms default to Light theme like Windows unless
    // system high contrast is active.
    if ui.system_high_contrast() {
        let _ = ui.set_theme(native_gui::Theme::high_contrast(
            native_gui::HighContrastPreset::BlackOnWhite,
        ));
    } else {
        ui.set_theme_mode(ThemeMode::Light)
            .expect("apply light theme");
    }
    let spacing = ui.theme().spacing;

    // --- Shell widgets -------------------------------------------------
    let mut window = WidgetId(0);
    let mut column = WidgetId(0);
    let mut tab_bar = WidgetId(0);
    let mut toolbar_row = WidgetId(0);
    let mut path_row = WidgetId(0);
    let mut crumb_bar = WidgetId(0);
    let mut search_banner = WidgetId(0);
    let mut search_banner_label = WidgetId(0);
    let mut search_banner_close = WidgetId(0);
    let mut split = WidgetId(0);
    let mut places = WidgetId(0);
    let mut left_col = WidgetId(0);
    let mut tree = WidgetId(0);
    let mut grid = WidgetId(0);
    let mut grid2 = WidgetId(0);
    let mut right_area = WidgetId(0);
    let mut status = WidgetId(0);
    let mut progress = WidgetId(0);
    let mut cancel_btn = WidgetId(0);
    let mut path_input = WidgetId(0);
    let mut filter_input = WidgetId(0);

    use native_gui::declarative::{Container, DeclarativeUi, Node, Window};

    let mut ui_node = Window::new("File Manager").bind_id(&mut window).child(
        Container::vertical()
            .bind_id(&mut column)
            .percent_size(1.0, 1.0)
            .flex_grow(1.0)
            .padding(spacing.lg as f32)
            .gap(spacing.md as f32, spacing.md as f32)
            .child(
                Container::horizontal()
                    .bind_id(&mut tab_bar)
                    .gap(spacing.sm as f32, 0.0)
                    // 36 px so a later rebuild of the tab buttons cannot
                    // collapse this row and paint over the path field
                    // (macOS capture: focused path overlapped the tabs).
                    .min_height(36.0),
            )
            .child({
                let node = Container::horizontal()
                    .bind_id(&mut toolbar_row)
                    .gap(spacing.sm as f32, 0.0);
                #[cfg(not(target_os = "macos"))]
                let node = node.min_height(32.0);
                node
            })
            // Path + filter sit on their own row so the toolbar can keep
            // its full button strip and the path field still gets a
            // readable share (B-1623). A 140 px min on the same row as
            // the toolbar was squeezed to ~80 px on Win32.
            .child(
                Container::horizontal()
                    .bind_id(&mut path_row)
                    .gap(spacing.sm as f32, 0.0)
                    .min_height(32.0)
                    .child(
                        Node::new(WidgetKind::TextInput)
                            .bind_id(&mut path_input)
                            .min_width(240.0)
                            .flex_grow(1.0),
                    )
                    .child(
                        Node::new(WidgetKind::TextInput)
                            .bind_id(&mut filter_input)
                            .min_width(120.0)
                            .flex_shrink(0.0),
                    ),
            )
            .child(
                Container::horizontal()
                    .bind_id(&mut crumb_bar)
                    .gap(spacing.sm as f32, 0.0)
                    .min_height(34.0),
            )
            .child(
                Container::horizontal()
                    .bind_id(&mut search_banner)
                    .gap(spacing.sm as f32, 0.0)
                    .min_height(32.0)
                    .child(
                        Node::new(WidgetKind::Label)
                            .bind_id(&mut search_banner_label)
                            .flex_grow(1.0),
                    )
                    .child(
                        Node::new(WidgetKind::Button)
                            .text("Close results")
                            .bind_id(&mut search_banner_close),
                    ),
            )
            .child(
                Node::new(WidgetKind::SplitPane)
                    .bind_id(&mut split)
                    .split_ratio(28)
                    .flex_grow(1.0)
                    .child(
                        Container::vertical()
                            .bind_id(&mut left_col)
                            .flex_grow(0.28)
                            .gap(spacing.sm as f32, spacing.sm as f32)
                            .child(
                                Node::new(WidgetKind::DataList)
                                    .bind_id(&mut places)
                                    .flex_grow(0.35),
                            )
                            .child(
                                Node::new(WidgetKind::TreeView)
                                    .bind_id(&mut tree)
                                    .flex_grow(0.65),
                            ),
                    )
                    .child(
                        Container::horizontal()
                            .bind_id(&mut right_area)
                            .flex_grow(0.72)
                            .gap(spacing.sm as f32, spacing.sm as f32)
                            .child(
                                Node::new(WidgetKind::ListView)
                                    .bind_id(&mut grid)
                                    .flex_grow(1.0),
                            )
                            .child(
                                Node::new(WidgetKind::ListView)
                                    .bind_id(&mut grid2)
                                    .flex_grow(1.0),
                            ),
                    ),
            )
            .child(Node::new(WidgetKind::ProgressBar).bind_id(&mut progress))
            .child(
                Node::new(WidgetKind::Button)
                    .text("Cancel")
                    .bind_id(&mut cancel_btn),
            )
            .child(
                Node::new(WidgetKind::Label)
                    .text("Ready")
                    .bind_id(&mut status),
            ),
    );

    ui.render(&mut ui_node).expect("render ui");
    let _ = ui.set_icon(search_banner_close, Some(IconRole::Close));
    let _ = ui.set_icon(cancel_btn, Some(IconRole::Stop));

    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.toolbar_items = nav_toolbar_items();
        })
        .expect("create toolbar");

    // The toolbar lives on its own row; path and filter are already in
    // `path_row` from the declarative tree (B-1623).
    ui.attach(toolbar_row, toolbar).expect("attach toolbar");
    // Cocoa hosts the toolbar in the window chrome (`NSToolbar`), so its
    // in-content row stays empty there. Hiding it keeps that blank band from
    // pushing the tab row up under the toolbar.
    #[cfg(target_os = "macos")]
    let _ = ui.hide(toolbar_row);
    let _ = ui.set_min_size(tab_bar, 0, 36);
    let _ = ui.set_placeholder_text(path_input, "Path...");
    let _ = ui.set_placeholder_text(filter_input, "Filter...");
    let _ = ui.set_min_size(path_input, 240, 32);
    let _ = ui.set_min_size(filter_input, 120, 32);
    let _ = ui.set_flex_grow(path_input, 1.0);

    #[cfg(target_os = "windows")]
    {
        // Explicitly set the toolbar and path row backgrounds to a
        // high-contrast surface so captions stay readable in any theme
        // mode (B-1360).
        let _ = ui.set_background_color(toolbar_row, native_gui::Color::rgb(240, 242, 245));
        let _ = ui.set_background_color(path_row, native_gui::Color::rgb(240, 242, 245));
    }

    ui.hide(search_banner).expect("banner starts hidden");
    ui.hide(progress).expect("progress starts hidden (FS-319)");
    ui.hide(cancel_btn).expect("cancel starts hidden");
    ui.hide(grid2).expect("grid2 starts hidden (dual-pane off)");
    for (list, name) in [
        (places, "Places"),
        (tree, "Folders"),
        (grid, "Files"),
        (grid2, "Files (second pane)"),
    ] {
        ui.set_accessible_name(list, name).expect("name list");
    }

    // Window gutters and bar rhythm from the theme spacing scale (DX-010) are now handled by DeclarativeUi.

    // --- Menu bar ------------------------------------------------------
    // FS-312/GH-032: every PRD shortcut is registered on its menu item, so
    // the shared menu-shortcut machinery owns the keys on every lane, and
    // labels carry the shared `&` access-key marker (Win32 underlines it
    // natively, GTK translates it to `_`, Cocoa strips it).
    let menu = ui.create_menu().expect("create menu");
    let file = ui.add_submenu(menu, "&File").expect("add File");
    let mi_open = ui
        .add_menu_item_with_shortcut(file, "&Open", Some("Ctrl+O"))
        .expect("add Open");
    let mi_new_folder = ui
        .add_menu_item_with_shortcut(file, "New &Folder", Some("Ctrl+Shift+N"))
        .expect("add New Folder");
    let mi_rename = ui
        .add_menu_item_with_shortcut(file, "&Rename", Some("F2"))
        .expect("add Rename");
    let mi_delete = ui
        .add_menu_item_with_shortcut(file, "&Delete", Some("Delete"))
        .expect("add Delete");
    let mi_properties = ui
        .add_menu_item(file, "P&roperties")
        .expect("add Properties");
    let mi_new_tab = ui
        .add_menu_item_with_shortcut(file, "New &Tab", Some("Ctrl+T"))
        .expect("add New Tab");
    let mi_duplicate_tab = ui
        .add_menu_item(file, "D&uplicate Tab")
        .expect("add Duplicate Tab");
    let mi_close_tab = ui
        .add_menu_item_with_shortcut(file, "&Close Tab", Some("Ctrl+W"))
        .expect("add Close Tab");
    let mi_exit = ui.add_menu_item(file, "E&xit").expect("add Exit");
    let edit = ui.add_submenu(menu, "&Edit").expect("add Edit");
    let mi_copy = ui
        .add_menu_item_with_shortcut(edit, "&Copy", Some("Ctrl+C"))
        .expect("add Copy");
    let mi_cut = ui
        .add_menu_item_with_shortcut(edit, "Cu&t", Some("Ctrl+X"))
        .expect("add Cut");
    let mi_paste = ui
        .add_menu_item_with_shortcut(edit, "&Paste", Some("Ctrl+V"))
        .expect("add Paste");
    let view = ui.add_submenu(menu, "&View").expect("add View");
    let mi_refresh = ui
        .add_menu_item_with_shortcut(view, "&Refresh", Some("F5"))
        .expect("add Refresh");
    let mi_hidden = ui
        .add_menu_item(view, "Show &Hidden")
        .expect("add Show Hidden");
    let mi_find = ui
        .add_menu_item_with_shortcut(view, "&Find...", Some("Ctrl+F"))
        .expect("add Find");
    let mi_dual_pane = ui.add_menu_item(view, "&Dual Pane").expect("add Dual Pane");
    // Interim sorting affordance (FS-320, GH-020): column-header toggles wait
    // on the DataGrid row work (B-031).
    let mi_sort_name = ui
        .add_menu_item(view, "Sort by &Name")
        .expect("add Sort by Name");
    let mi_sort_size = ui
        .add_menu_item(view, "Sort by &Size")
        .expect("add Sort by Size");
    let mi_sort_date = ui
        .add_menu_item(view, "Sort by &Date")
        .expect("add Sort by Date");
    let go = ui.add_submenu(menu, "&Go").expect("add Go");
    let mi_up = ui.add_menu_item(go, "&Up").expect("add Up");
    let mi_back = ui.add_menu_item(go, "&Back").expect("add Back");
    let mi_forward = ui.add_menu_item(go, "&Forward").expect("add Forward");
    let mi_home = ui.add_menu_item(go, "&Home").expect("add Home");
    let mi_bookmark_add = ui.add_menu_item(go, "&Add Bookmark").expect("add bookmark");
    let mi_bookmark_remove = ui
        .add_menu_item(go, "&Remove Bookmark")
        .expect("add remove bookmark");
    let help = ui.add_submenu(menu, "&Help").expect("add Help");
    let mi_about = ui.add_menu_item(help, "&About").expect("add About");
    ui.attach_menu_to_window(window, menu).expect("attach menu");

    // --- Context menu (same actions as the menu bar, at the pointer) ----
    let ctx = ui.create_menu().expect("create context menu");
    let ctx_open = ui.add_menu_item(ctx, "Open").expect("add ctx Open");
    let ctx_rename = ui.add_menu_item(ctx, "Rename").expect("add ctx Rename");
    let ctx_copy = ui.add_menu_item(ctx, "Copy").expect("add ctx Copy");
    let ctx_cut = ui.add_menu_item(ctx, "Cut").expect("add ctx Cut");
    let ctx_paste = ui.add_menu_item(ctx, "Paste").expect("add ctx Paste");
    let ctx_delete = ui.add_menu_item(ctx, "Delete").expect("add ctx Delete");
    let ctx_properties = ui
        .add_menu_item(ctx, "Properties")
        .expect("add ctx Properties");
    ui.attach_context_menu(grid, ctx)
        .expect("attach ctx to grid");
    ui.attach_context_menu(grid2, ctx)
        .expect("attach ctx to grid2");
    ui.attach_context_menu(places, ctx)
        .expect("attach ctx to places");
    ui.attach_context_menu(tree, ctx)
        .expect("attach ctx to tree");

    // --- Row drag-and-drop: drag rows onto folder rows to move ----------
    // Both grids and the folder tree are drag sources and drop targets, so
    // rows move between panes, into folder rows, and into tree/places
    // folders; places only accept drops.
    ui.set_row_drag(grid, true, true)
        .expect("grid drag source/target");
    ui.set_row_drag(grid2, true, true)
        .expect("grid2 drag source/target");
    ui.set_row_drag(tree, true, true)
        .expect("tree drag source/target");
    ui.set_row_drag(places, false, true)
        .expect("places drop target");
    // External OS file drops (Explorer/Finder/Nautilus) copy into the pane
    // they land on, or the active pane for drops elsewhere in the window
    // (including over the tree and places, which have no row hit for shell
    // drops). GTK, Win32, and Cocoa deliver `FilesDropped`; the TUI and web
    // lanes accept the flag as a no-op because they never see shell drags.
    for target in [window, grid, grid2] {
        ui.set_file_drop_target(target, true)
            .expect("enable OS file drops");
    }

    ui.set_container_direction(split, native_gui::ContainerDirection::Horizontal)
        .expect("split horizontal");
    ui.set_flex_grow(split, 1.0).expect("split grows");
    ui.set_flex_grow(left_col, 1.0).expect("left pane grows");
    ui.set_flex_grow(places, 0.35).expect("places share");
    ui.set_flex_grow(tree, 0.65).expect("tree share");
    ui.set_flex_grow(right_area, 1.0).expect("right pane grows");
    ui.set_flex_grow(grid, 1.0).expect("file list grows");
    let _ = ui.set_container_padding(column, spacing.lg);
    let _ = ui.set_container_gap(column, spacing.md);

    ui.set_layout_root(window).expect("register layout root");
    ui.set_size(window, 960, 600).expect("set size");

    // Shared prompt/confirm dialog (created once; shown on demand).
    use file_manager_ops::{
        basename_selection, build_dialog, hide_dialog, is_enter_key, is_escape_key, resize_dialog,
        show_confirm, show_delete_confirm, show_dialog_with_selection, show_message, show_prompt,
        DialogWidgets,
    };
    let dialog: DialogWidgets = build_dialog(&mut ui).expect("build dialog");

    ui.show(window).expect("show window");

    // --- Core model + initial state ------------------------------------
    // One `TabState` per tab (FS-314): the browsed model plus that tab's
    // search-results view state, so results and their lifecycle are per tab.
    let mut tabs = vec![file_manager_core::TabState::new(FileManagerModel::new(
        Box::new(RealFs::new()),
    ))];
    // Capture-tooling hook (GALLERY-016, B-366, B-1347): `NATIVE_GUI_FILE_MANAGER_FOLDER`
    // makes the first tab start in a synthetic fixture tree instead of the
    // machine's real home directory, so documented re-captures never commit
    // personal filesystem state and stay reproducible across machines.
    if let Some(dir_str) = std::env::var_os("NATIVE_GUI_FILE_MANAGER_FOLDER") {
        let dir = PathBuf::from(dir_str);
        if !dir.is_dir() {
            let _ = std::fs::create_dir_all(&dir);
        }
        if dir.is_dir() {
            let _ = tabs[0].navigate_to(dir);
        }
    }
    let mut active_tab = 0usize;
    let home_dir = tabs[0].model.current_dir().to_path_buf();

    // Bookmarked folders (versioned JSON under the app-data dir).
    let bookmarks_file = ui
        .app_data_dir()
        .map(|dir| {
            dir.join("native-gui")
                .join("file-manager")
                .join("bookmarks.json")
        })
        .unwrap_or_else(|_| PathBuf::from("bookmarks.json"));
    let mut bookmarks = file_manager_bookmarks::Bookmarks::load(&bookmarks_file);
    if std::env::var_os("NATIVE_GUI_FILE_MANAGER_FOLDER").is_some() {
        bookmarks.paths.retain(|p| p.starts_with(&home_dir));
    }

    let mut places_paths: Vec<PathBuf> = Vec::new();
    refresh_places(&mut ui, places, &mut places_paths, &bookmarks, &home_dir);

    // Dual-pane state: the right grid is a folder browser with its own model.
    let mut dual_pane = false;
    let mut right_model: Option<FileManagerModel> = None;
    let mut right_dirty = false;

    let mut expanded: HashSet<PathBuf> = HashSet::new();
    for ancestor in home_dir.ancestors() {
        expanded.insert(ancestor.to_path_buf());
    }
    let mut tree_items: Vec<TreeItem> = Vec::new();
    let mut tree_paths: Vec<PathBuf> = Vec::new();
    rebuild_tree(&home_dir, &expanded, &mut tree_items, &mut tree_paths);
    let _ = ui.set_tree_items(tree, &tree_items);

    let mut crumbs: Vec<(WidgetId, PathBuf)> = Vec::new();
    rebuild_breadcrumbs(
        &mut ui,
        crumb_bar,
        &mut crumbs,
        tabs[0].model.current_dir(),
        &home_dir,
    );
    let _ = ui.set_text(path_input, &home_dir.display().to_string());
    // Leave the path field unselected and scrolled to the start; focus the
    // file list so captures do not show a highlighted home path or the
    // tail of a path that no longer fits beside the toolbar (X21, W1).
    let _ = ui.set_text_selection(path_input, 0, 0);
    let _ = ui.focus(grid);
    // Incremental grid population state (FS-320): `grid_dirty` starts true so
    // the first epilogue pass renders, and `render_limit` grows per frame.
    let (mut grid_texts, mut grid_map) = (Vec::new(), Vec::new());
    let mut grid_dirty = true;
    let mut render_limit = GRID_INITIAL_ROWS;
    let _ = ui.set_text(status, &tabs[0].model.status_text());

    let mut tab_buttons: Vec<WidgetId> = Vec::new();
    let mut tab_close_buttons: Vec<WidgetId> = Vec::new();
    let mut plus_btn: Option<WidgetId> = None;
    rebuild_tab_bar(
        &mut ui,
        tab_bar,
        &mut tab_buttons,
        &mut tab_close_buttons,
        &mut plus_btn,
        &tabs,
        active_tab,
    );
    // The bar only rebuilds when the tab set, the active tab, or a folder
    // name changes - not on every listing/filter update (FS-318).
    let mut tab_bar_dirty = false;
    let mut window_width = 960.0f32;
    let mut window_height = 600.0f32;
    let _ = ui.compute_layout(window, window_width, window_height);
    // Re-assert after layout: shrinking the path field to fit beside the
    // toolbar otherwise keeps the tail of the path visible (W1).
    let _ = ui.set_text_selection(path_input, 0, 0);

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
        SortBy(file_manager_core::SortKey),
        TreeSelect(usize),
        NewFolderRequest,
        RenameRequest,
        DeleteRequest,
        Copy,
        Cut,
        Paste,
        DialogOk,
        DialogCancel,
        WindowResized,
        DialogResized(i32, i32),
        SetDialogInput(String),
        FindRequest,
        ExitSearch,
        AboutRequest,
        PropertiesRequest,
        TabSelect(usize),
        NewTab,
        DuplicateTab,
        CloseTab,
        CloseTabAt(usize),
        /// Rows dropped on `DropOn` at a row index, from the drag source
        /// widget recorded at `DragStarted` (when the backend reports it).
        DropRows(DropOn, usize, Option<WidgetId>, Vec<usize>),
        /// External OS files dropped on a pane or elsewhere in the window.
        DropFiles(DropOn, Vec<String>),
        ToggleDualPane,
        BookmarkAdd,
        BookmarkRemove,
        SelectPlace(usize),
        RightSelect(usize),
        RightActivate,
        CancelTask,
        TaskProgress(f64),
        TaskFinished,
        TaskFailed(String),
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum DropOn {
        Tree,
        Places,
        Left,
        Right,
        Window,
    }

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || should_exit_close.set(true))
        .expect("register close callback");

    let pending: Rc<RefCell<Vec<Action>>> = Rc::new(RefCell::new(Vec::new()));
    let mut show_hidden = false;
    // Row highlighted in the active search-results view (FS-314); reset when
    // the view exits or the tab changes.
    let mut search_cursor: Option<usize> = None;
    // Last text applied to the results banner (None = hidden), so the
    // epilogue only touches the widgets when the view state changes.
    let mut banner_text_shown: Option<String> = None;
    // Window clipboard (FS-315): one per window, shared by every tab and
    // pane, so Copy in tab A pastes in tab B and Cut sources stay valid
    // across navigation and tab switches.
    let mut clipboard: Option<file_manager_core::Clipboard> = None;
    // Active pane for paste/copy routing (FS-315): clicks on the two grids
    // switch it; the right pane only exists in dual-pane mode.
    let mut right_active = false;
    // Row highlighted in the right pane (FS-317); activation (double-click or
    // Enter) acts on it, mirroring the left pane.
    let mut right_cursor: Option<usize> = None;
    // Widget the current row drag started on (`DragStarted`), so a drop
    // resolves its source rows in the right pane, grid, or tree.
    let mut drag_source: Option<WidgetId> = None;
    // Path text this window last put on the OS clipboard, so a later paste
    // does not re-read our own text as an external file list.
    let mut published_clipboard_text: Option<String> = None;

    enum Pending {
        None,
        NewFolder,
        Rename(PathBuf),
        ConfirmDelete(Vec<PathBuf>),
        ConfirmPermanentDelete(Vec<PathBuf>),
        ConfirmOverwrite,
        Search,
    }
    let mut pending_dialog = Pending::None;
    let mut dialog_input = String::new();

    // Background operations run on the shared task pipeline; the proxy is
    // cloned into each worker and `running` tracks the active one (B-487).
    let proxy = ui.task_proxy();
    let mut running: Option<RunningOp> = None;

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_FILE_MANAGER_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !should_exit.get() {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        let pending_loop = Rc::clone(&pending);
        let crumbs_snapshot = crumbs.clone();
        ui.dispatch_events(|event| {
            let mut actions = pending_loop.borrow_mut();
            match event {
                UiEvent::Clicked { widget_id } => {
                    if widget_id == cancel_btn {
                        actions.push(Action::CancelTask);
                    } else if widget_id == search_banner_close {
                        actions.push(Action::ExitSearch);
                    } else if widget_id == dialog.ok {
                        actions.push(Action::DialogOk);
                    } else if widget_id == dialog.cancel {
                        actions.push(Action::DialogCancel);
                    } else if Some(widget_id) == plus_btn {
                        actions.push(Action::NewTab);
                    } else if let Some(index) =
                        tab_close_buttons.iter().position(|id| *id == widget_id)
                    {
                        actions.push(Action::CloseTabAt(index));
                    } else if let Some(index) = tab_buttons.iter().position(|id| *id == widget_id) {
                        actions.push(Action::TabSelect(index));
                    } else if let Some((_, path)) =
                        crumbs_snapshot.iter().find(|(id, _)| *id == widget_id)
                    {
                        actions.push(Action::Navigate(path.clone()));
                    }
                }
                UiEvent::ToolActivated { widget_id, tool_id } if widget_id == toolbar => {
                    if tool_id == TOOL_BACK {
                        actions.push(Action::Back);
                    } else if tool_id == TOOL_FORWARD {
                        actions.push(Action::Forward);
                    } else if tool_id == TOOL_UP {
                        actions.push(Action::Up);
                    } else if tool_id == TOOL_HOME {
                        actions.push(Action::Home);
                    } else if tool_id == TOOL_NEW_FOLDER {
                        actions.push(Action::NewFolderRequest);
                    } else if tool_id == TOOL_DELETE {
                        actions.push(Action::DeleteRequest);
                    } else if tool_id == TOOL_REFRESH {
                        actions.push(Action::Refresh);
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    index,
                } => {
                    if widget_id == places {
                        if let Some(index) = index {
                            actions.push(Action::SelectPlace(index));
                        }
                    } else if widget_id == tree {
                        if let Some(index) = index {
                            actions.push(Action::TreeSelect(index));
                        }
                    } else if widget_id == grid {
                        right_active = false;
                        // Prefer the row position the backend reports; fall
                        // back to name matching when no index is available.
                        if let Some(index) = index {
                            actions.push(Action::Select(index));
                        } else if let Some(name) = selected {
                            actions.push(Action::SelectByName(name));
                        }
                    } else if widget_id == grid2 {
                        right_active = true;
                        if let Some(index) = index {
                            actions.push(Action::RightSelect(index));
                        }
                    }
                }
                UiEvent::Activated { widget_id, index } => {
                    // Double-click means "go": enter a folder, launch a file,
                    // toggle a tree node, or switch to a place (GH-020/021).
                    if widget_id == grid {
                        right_active = false;
                        if let Some(index) = index {
                            actions.push(Action::Select(index));
                            actions.push(Action::Open);
                        }
                    } else if widget_id == tree {
                        if let Some(index) = index {
                            actions.push(Action::TreeSelect(index));
                        }
                    } else if widget_id == places {
                        if let Some(index) = index {
                            actions.push(Action::SelectPlace(index));
                        }
                    } else if widget_id == grid2 {
                        right_active = true;
                        if let Some(index) = index {
                            actions.push(Action::RightSelect(index));
                            actions.push(Action::RightActivate);
                        }
                    }
                }
                UiEvent::TextChanged { widget_id, text } => {
                    if widget_id == filter_input {
                        actions.push(Action::SetFilter(text));
                    } else if widget_id == dialog.input {
                        actions.push(Action::SetDialogInput(text));
                    }
                }
                UiEvent::Task(event) => {
                    // Only the active operation's lifecycle matters: a stale
                    // worker's tail events are ignored (B-487).
                    if let Some(op) = running.as_ref() {
                        match event {
                            TaskEvent::Progress { task, value } if task == op.token.id() => {
                                actions.push(Action::TaskProgress(value));
                            }
                            TaskEvent::Finished { task } if task == op.token.id() => {
                                actions.push(Action::TaskFinished);
                            }
                            TaskEvent::Failed { task, message } if task == op.token.id() => {
                                actions.push(Action::TaskFailed(message));
                            }
                            _ => {}
                        }
                    }
                }
                UiEvent::TextSubmitted { widget_id, text } => {
                    // FS-312: Enter in the prompt input confirms the dialog;
                    // Enter in the editable path bar navigates (GH-025).
                    if widget_id == dialog.input {
                        actions.push(Action::SetDialogInput(text));
                        actions.push(Action::DialogOk);
                    } else if widget_id == path_input {
                        actions.push(Action::Navigate(PathBuf::from(text)));
                    }
                }
                UiEvent::KeyDown { widget_id, key, .. } => {
                    // FS-312: Escape cancels the open dialog from anywhere;
                    // Enter on the file grid opens the selection (arrow
                    // keys change it natively).
                    if dialog.is_visible() {
                        if is_escape_key(&key) {
                            actions.push(Action::DialogCancel);
                        }
                    } else if is_escape_key(&key) && tabs[active_tab].is_searching() {
                        // Escape leaves the results view (FS-314), mirroring
                        // the banner's close affordance.
                        actions.push(Action::ExitSearch);
                    } else if widget_id == grid && is_enter_key(&key) {
                        actions.push(Action::Open);
                    } else if widget_id == grid2 && is_enter_key(&key) {
                        // Enter activates the right pane's highlight (FS-317),
                        // the same gesture as on the left grid.
                        actions.push(Action::RightActivate);
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_open {
                        actions.push(Action::Open);
                    } else if item_id == mi_refresh {
                        actions.push(Action::Refresh);
                    } else if item_id == mi_hidden {
                        actions.push(Action::ToggleHidden);
                    } else if item_id == mi_find {
                        actions.push(Action::FindRequest);
                    } else if item_id == mi_up {
                        actions.push(Action::Up);
                    } else if item_id == mi_back {
                        actions.push(Action::Back);
                    } else if item_id == mi_forward {
                        actions.push(Action::Forward);
                    } else if item_id == mi_home {
                        actions.push(Action::Home);
                    } else if item_id == mi_bookmark_add {
                        actions.push(Action::BookmarkAdd);
                    } else if item_id == mi_bookmark_remove {
                        actions.push(Action::BookmarkRemove);
                    } else if item_id == mi_dual_pane {
                        actions.push(Action::ToggleDualPane);
                    } else if item_id == mi_sort_name {
                        actions.push(Action::SortBy(file_manager_core::SortKey::Name));
                    } else if item_id == mi_sort_size {
                        actions.push(Action::SortBy(file_manager_core::SortKey::Size));
                    } else if item_id == mi_sort_date {
                        actions.push(Action::SortBy(file_manager_core::SortKey::Modified));
                    } else if item_id == mi_new_folder {
                        actions.push(Action::NewFolderRequest);
                    } else if item_id == mi_rename {
                        actions.push(Action::RenameRequest);
                    } else if item_id == mi_delete {
                        actions.push(Action::DeleteRequest);
                    } else if item_id == mi_properties {
                        actions.push(Action::PropertiesRequest);
                    } else if item_id == mi_new_tab {
                        actions.push(Action::NewTab);
                    } else if item_id == mi_duplicate_tab {
                        actions.push(Action::DuplicateTab);
                    } else if item_id == mi_close_tab {
                        actions.push(Action::CloseTab);
                    } else if item_id == mi_copy {
                        actions.push(Action::Copy);
                    } else if item_id == mi_cut {
                        actions.push(Action::Cut);
                    } else if item_id == mi_paste {
                        actions.push(Action::Paste);
                    } else if item_id == mi_exit {
                        should_exit.set(true);
                    } else if item_id == mi_about {
                        actions.push(Action::AboutRequest);
                    } else if item_id == ctx_open {
                        actions.push(Action::Open);
                    } else if item_id == ctx_rename {
                        actions.push(Action::RenameRequest);
                    } else if item_id == ctx_copy {
                        actions.push(Action::Copy);
                    } else if item_id == ctx_cut {
                        actions.push(Action::Cut);
                    } else if item_id == ctx_paste {
                        actions.push(Action::Paste);
                    } else if item_id == ctx_delete {
                        actions.push(Action::DeleteRequest);
                    } else if item_id == ctx_properties {
                        actions.push(Action::PropertiesRequest);
                    }
                }
                UiEvent::DragStarted { widget_id, .. } => {
                    // The payload carries the source indices to the drop
                    // target; remember which widget they index into.
                    drag_source = Some(widget_id);
                }
                UiEvent::Dropped {
                    widget_id,
                    target_index,
                    source_indices,
                } => {
                    let on = if widget_id == tree {
                        Some(DropOn::Tree)
                    } else if widget_id == places {
                        // The index dropped on selects the place (FS-317).
                        Some(DropOn::Places)
                    } else if widget_id == grid {
                        Some(DropOn::Left)
                    } else if widget_id == grid2 {
                        Some(DropOn::Right)
                    } else {
                        None
                    };
                    if let Some(on) = on {
                        actions.push(Action::DropRows(
                            on,
                            target_index,
                            drag_source.take(),
                            source_indices,
                        ));
                    }
                }
                UiEvent::FilesDropped { widget_id, paths } => {
                    let on = if widget_id == grid {
                        DropOn::Left
                    } else if widget_id == grid2 {
                        DropOn::Right
                    } else {
                        DropOn::Window
                    };
                    actions.push(Action::DropFiles(on, paths));
                }
                UiEvent::WindowResized {
                    widget_id,
                    width,
                    height,
                } if widget_id == window => {
                    if width > 0 && height > 0 {
                        window_width = width as f32;
                        window_height = height as f32;
                        actions.push(Action::WindowResized);
                    }
                }
                UiEvent::WindowResized {
                    widget_id,
                    width,
                    height,
                } if widget_id == dialog.window && width > 0 && height > 0 => {
                    actions.push(Action::DialogResized(width, height));
                }
                UiEvent::WindowClosed { widget_id } if widget_id == window => {
                    should_exit.set(true);
                }
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        let actions: Vec<Action> = pending.borrow_mut().drain(..).collect();
        let mut entries_dirty = false;
        let mut dir_dirty = false;

        let mut rest: Vec<Action> = Vec::new();
        let mut close_request: Option<usize> = None;
        for action in actions {
            match action {
                Action::TabSelect(index) => {
                    if index < tabs.len() && index != active_tab {
                        active_tab = index;
                        search_cursor = None;
                        tab_bar_dirty = true;
                        dir_dirty = true;
                        entries_dirty = true;
                    }
                }
                Action::NewTab => {
                    let mut fresh = FileManagerModel::new(Box::new(RealFs::new()));
                    let _ = fresh.navigate_to(home_dir.clone());
                    tabs.push(file_manager_core::TabState::new(fresh));
                    active_tab = tabs.len() - 1;
                    search_cursor = None;
                    tab_bar_dirty = true;
                    dir_dirty = true;
                    entries_dirty = true;
                }
                Action::DuplicateTab => {
                    let current = tabs[active_tab].model.current_dir().to_path_buf();
                    let mut fresh = FileManagerModel::new(Box::new(RealFs::new()));
                    let _ = fresh.navigate_to(current);
                    tabs.push(file_manager_core::TabState::new(fresh));
                    active_tab = tabs.len() - 1;
                    search_cursor = None;
                    tab_bar_dirty = true;
                    dir_dirty = true;
                    entries_dirty = true;
                }
                Action::CloseTab => close_request = Some(active_tab),
                Action::CloseTabAt(index) => close_request = Some(index),
                other => rest.push(other),
            }
        }
        if let Some(index) = close_request {
            if tabs.len() > 1 && index < tabs.len() {
                // Keep a running operation pointed at its tab; a closed
                // owner tab detaches it (the result is then discarded) and
                // later tabs shift down.
                if let Some(op) = running.as_mut() {
                    if op.tab == index {
                        op.token.cancel();
                        op.tab = usize::MAX;
                    } else if op.tab > index {
                        op.tab -= 1;
                    }
                }
                tabs.remove(index);
                if index < active_tab {
                    active_tab -= 1;
                } else if index == active_tab {
                    active_tab = active_tab.min(tabs.len() - 1);
                }
                search_cursor = None;
                tab_bar_dirty = true;
                dir_dirty = true;
                entries_dirty = true;
            }
        }

        // Finishes first, apply later: a completion may belong to another tab
        // than the active one, and applying it needs whole-`tabs` access.
        let mut deferred_finishes: Vec<Option<String>> = Vec::new();
        let tab = &mut tabs[active_tab];
        for action in rest {
            match action {
                // Tab actions are consumed by the first pass above.
                Action::TabSelect(_)
                | Action::NewTab
                | Action::DuplicateTab
                | Action::CloseTab
                | Action::CloseTabAt(_) => {}
                Action::WindowResized => {
                    let _ = ui.compute_layout(window, window_width, window_height);
                    // Re-assert after layout: shrinking the path field to fit beside the
                    // toolbar otherwise keeps the tail of the path visible (W1).
                    let _ = ui.set_text_selection(path_input, 0, 0);
                }
                Action::DialogResized(width, height) => {
                    resize_dialog(&mut ui, &dialog, width, height)
                        .expect("dialog layout should recompute after resize");
                }
                Action::Navigate(path) => {
                    dir_dirty |= tab.navigate_to(path).is_ok();
                }
                Action::Up => dir_dirty |= tab.up().is_ok(),
                Action::Back => dir_dirty |= tab.back().is_ok(),
                Action::Forward => dir_dirty |= tab.forward().is_ok(),
                Action::Home => dir_dirty |= tab.navigate_to(home_dir.clone()).is_ok(),
                Action::Refresh => {
                    tab.model.last_action = match tab.refresh() {
                        Ok(()) => "Refreshed".to_owned(),
                        Err(err) => format!("Refresh failed: {err}"),
                    };
                    entries_dirty = true;
                }
                Action::ToggleHidden => {
                    show_hidden = !show_hidden;
                    tab.model.set_show_hidden(show_hidden);
                    entries_dirty = true;
                }
                Action::Open => {
                    // In the results view Open acts on the highlighted result
                    // (FS-314); results never touch the browsed selection.
                    if tab.is_searching() {
                        match search_cursor {
                            Some(row) => match tab.open_search_result(row) {
                                Ok(OpenOutcome::EnteredDir) => {
                                    entries_dirty = true;
                                    dir_dirty = true;
                                }
                                Ok(OpenOutcome::Launched(path)) => {
                                    tab.model.last_action = format!("Opened {}", path.display());
                                }
                                Err(err) => {
                                    tab.model.last_action = format!("Open failed: {err}");
                                }
                            },
                            None => {
                                tab.model.last_action = "Select a search result first".to_owned();
                            }
                        }
                    } else {
                        match tab.open_selected() {
                            Ok(OpenOutcome::EnteredDir) => {
                                entries_dirty = true;
                                dir_dirty = true;
                            }
                            Ok(OpenOutcome::Launched(path)) => {
                                tab.model.last_action = format!("Opened {}", path.display());
                            }
                            Err(err) => {
                                tab.model.last_action = format!("Open failed: {err}");
                            }
                        }
                    }
                }
                Action::Select(row) => {
                    // Row position -> stable entry index (FS-310). In the
                    // results view a row addresses a search result, so the
                    // highlight is remembered for Open (Enter/double-click)
                    // and the browsed selection is never touched.
                    if tab.is_searching() {
                        if let Some(entry) = tab.search().and_then(|search| search.entry_at(row)) {
                            let message = format!("Result: {}", entry.path.display());
                            tab.model.last_action = message;
                            search_cursor = Some(row);
                        }
                    } else {
                        if let Some(index) = grid_map.get(row).copied().flatten() {
                            tab.model.select(vec![index]);
                        }
                    }
                }
                Action::SelectByName(text) => {
                    // Backends without a row index report the selected row's
                    // text; map it back through the displayed rows.
                    if let Some(row) = grid_texts.iter().position(|row_text| *row_text == text) {
                        if let Some(Some(index)) = grid_map.get(row).copied() {
                            tab.model.select(vec![index]);
                        }
                    }
                }
                Action::SetFilter(filter) => {
                    tab.set_filter(filter);
                    entries_dirty = true;
                }
                Action::SortBy(key) => {
                    // GH-020 interim sorting (FS-320): the model re-orders
                    // without touching the file system.
                    tab.model.set_sort(key);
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
                            if tab.navigate_to(path).is_ok() {
                                entries_dirty = true;
                                dir_dirty = true;
                            }
                        }
                    }
                }
                Action::NewFolderRequest => {
                    pending_dialog = Pending::NewFolder;
                    let _ = show_prompt(&mut ui, &dialog, "New folder", "Folder name:", "");
                }
                Action::RenameRequest => {
                    let selected = tab.model.selected_entries();
                    if selected.len() == 1 {
                        let name = selected[0].name.clone();
                        pending_dialog = Pending::Rename(selected[0].path.clone());
                        // FS-312: select the basename so typing replaces the
                        // name and keeps the extension.
                        let selection = basename_selection(&name);
                        let _ = show_dialog_with_selection(
                            &mut ui,
                            &dialog,
                            "Rename",
                            "New name:",
                            &name,
                            selection,
                        );
                    } else {
                        tab.model.last_action = "Select exactly one item to rename".to_owned();
                    }
                }
                Action::DeleteRequest => {
                    let paths: Vec<PathBuf> = tab
                        .model
                        .selected_entries()
                        .iter()
                        .map(|entry| entry.path.clone())
                        .collect();
                    if paths.is_empty() {
                        tab.model.last_action = "Nothing selected to delete".to_owned();
                    } else {
                        let message = format!("Move {} item(s) to the trash?", paths.len());
                        pending_dialog = Pending::ConfirmDelete(paths);
                        let _ = show_delete_confirm(&mut ui, &dialog, &message);
                    }
                }
                Action::Copy => {
                    let sources =
                        active_sources(tab, right_active, right_model.as_ref(), search_cursor);
                    if sources.is_empty() {
                        tab.model.last_action = "Nothing selected to copy".to_owned();
                    } else {
                        let count = sources.len();
                        // Also publish the absolute paths as text so they
                        // paste into other apps; the file clipboard stays
                        // the window-level source of truth.
                        let text = file_manager_ops::clipboard_paths_text(&sources);
                        let _ = native_gui::Backend::set_clipboard_text(ui.backend_mut(), &text);
                        published_clipboard_text = Some(text);
                        clipboard = Some(file_manager_core::Clipboard {
                            mode: file_manager_core::ClipboardMode::Copy,
                            sources,
                        });
                        tab.model.last_action = format!("Copied {count} item(s)");
                    }
                }
                Action::Cut => {
                    let sources =
                        active_sources(tab, right_active, right_model.as_ref(), search_cursor);
                    if sources.is_empty() {
                        tab.model.last_action = "Nothing selected to cut".to_owned();
                    } else {
                        let count = sources.len();
                        // Also publish the absolute paths as text so they
                        // paste into other apps; the file clipboard stays
                        // the window-level source of truth.
                        let text = file_manager_ops::clipboard_paths_text(&sources);
                        let _ = native_gui::Backend::set_clipboard_text(ui.backend_mut(), &text);
                        published_clipboard_text = Some(text);
                        clipboard = Some(file_manager_core::Clipboard {
                            mode: file_manager_core::ClipboardMode::Cut,
                            sources,
                        });
                        tab.model.last_action = format!("Cut {count} item(s)");
                    }
                }
                Action::Paste => {
                    if clipboard.is_none() && running.is_none() {
                        // No in-window Copy/Cut: accept absolute paths (or
                        // file:// URIs) another app put on the OS clipboard
                        // as text, pasted as a copy. Our own published text
                        // is skipped so a finished paste is not repeated.
                        let text = native_gui::Backend::clipboard_text(ui.backend_mut())
                            .ok()
                            .flatten()
                            .filter(|text| published_clipboard_text.as_deref() != Some(text));
                        if let Some(text) = text {
                            let sources =
                                file_manager_ops::paths_from_clipboard_text(&text, &RealFs::new());
                            if !sources.is_empty() {
                                clipboard = Some(file_manager_core::Clipboard {
                                    mode: file_manager_core::ClipboardMode::Copy,
                                    sources,
                                });
                            }
                        }
                    }
                    if running.is_some() {
                        tab.model.last_action = "Another operation is running".to_owned();
                    } else if let Some(active) = clipboard.as_mut() {
                        // Stale sources are dropped and reported (FS-315)
                        // instead of the paste failing silently (or acting
                        // on the wrong thing) later.
                        let check_fs = RealFs::new();
                        let (sources, stale_note) = prepare_paste(active, &check_fs);
                        if sources.is_empty() {
                            tab.model.last_action =
                                stale_note.unwrap_or_else(|| "Nothing to paste".to_owned());
                        } else if let Some(target) =
                            paste_target(&tab.model, right_active, right_model.as_ref())
                        {
                            let count = sources.len();
                            let mode = active.mode.clone();
                            let token = proxy.start_task();
                            let worker = spawn_paste_worker(
                                proxy.clone(),
                                token.clone(),
                                progress,
                                target,
                                mode,
                                sources,
                                false,
                            );
                            start_op(
                                &mut ui,
                                &mut running,
                                OpKind::Paste,
                                false,
                                token,
                                worker,
                                progress,
                                cancel_btn,
                                active_tab,
                                None,
                                right_active,
                            );
                            tab.model.last_action = match stale_note {
                                Some(note) => {
                                    format!("{note} — copying {count} item(s)…")
                                }
                                None => format!("Copying {count} item(s)…"),
                            };
                        } else {
                            tab.model.last_action = "Paste target unavailable".to_owned();
                        }
                    } else {
                        tab.model.last_action = "Nothing to paste".to_owned();
                    }
                }
                Action::DialogOk => match std::mem::replace(&mut pending_dialog, Pending::None) {
                    Pending::NewFolder => {
                        tab.model.last_action = match tab.model.new_folder(&dialog_input) {
                            Ok(()) => format!("Created {dialog_input}"),
                            Err(err) => format!("New folder failed: {err}"),
                        };
                        entries_dirty = true;
                        let _ = hide_dialog(&mut ui, &dialog);
                    }
                    Pending::Rename(path) => {
                        match tab.model.rename_path(&path, &dialog_input) {
                            Ok(()) => {
                                tab.model.last_action = format!("Renamed to {dialog_input}");
                                entries_dirty = true;
                                let _ = hide_dialog(&mut ui, &dialog);
                            }
                            Err(file_manager_core::FsError::AlreadyExists) => {
                                // Keep dialog open on collision (B-1451)
                                pending_dialog = Pending::Rename(path);
                                let msg =
                                    format!("An entry named \"{dialog_input}\" already exists.");
                                let selection = basename_selection(&dialog_input);
                                let _ = show_dialog_with_selection(
                                    &mut ui,
                                    &dialog,
                                    "Rename",
                                    &msg,
                                    &dialog_input,
                                    selection,
                                );
                                tab.model.last_action = format!(
                                    "Rename failed: an entry named \"{dialog_input}\" already exists"
                                );
                            }
                            Err(err) => {
                                tab.model.last_action = format!("Rename failed: {err}");
                                entries_dirty = true;
                                let _ = hide_dialog(&mut ui, &dialog);
                            }
                        }
                    }
                    Pending::ConfirmDelete(paths) => match tab.model.delete_paths(&paths) {
                        Ok(_) => {
                            entries_dirty = true;
                            let _ = hide_dialog(&mut ui, &dialog);
                        }
                        Err(file_manager_core::FsError::TrashFailed(_)) => {
                            pending_dialog = Pending::ConfirmPermanentDelete(paths);
                            let _ = show_confirm(
                                &mut ui,
                                &dialog,
                                "Trash unavailable",
                                "Permanently delete these item(s)? This cannot be undone.",
                            );
                        }
                        Err(err) => {
                            tab.model.last_action = format!("Delete failed: {err}");
                            let _ = hide_dialog(&mut ui, &dialog);
                        }
                    },
                    Pending::ConfirmPermanentDelete(paths) => {
                        tab.model.last_action = match tab.model.delete_paths_permanently(&paths) {
                            Ok(_) => "Deleted permanently".to_owned(),
                            Err(err) => format!("Delete failed: {err}"),
                        };
                        entries_dirty = true;
                        let _ = hide_dialog(&mut ui, &dialog);
                    }
                    Pending::ConfirmOverwrite => {
                        if running.is_none() {
                            if let Some(active) = clipboard.as_ref() {
                                if let Some(target) =
                                    paste_target(&tab.model, right_active, right_model.as_ref())
                                {
                                    let count = active.sources.len();
                                    let mode = active.mode.clone();
                                    let sources = active.sources.clone();
                                    let token = proxy.start_task();
                                    let worker = spawn_paste_worker(
                                        proxy.clone(),
                                        token.clone(),
                                        progress,
                                        target,
                                        mode,
                                        sources,
                                        true,
                                    );
                                    start_op(
                                        &mut ui,
                                        &mut running,
                                        OpKind::Paste,
                                        true,
                                        token,
                                        worker,
                                        progress,
                                        cancel_btn,
                                        active_tab,
                                        None,
                                        right_active,
                                    );
                                    tab.model.last_action = format!("Overwriting {count} item(s)…");
                                }
                            }
                        }
                        let _ = hide_dialog(&mut ui, &dialog);
                    }
                    Pending::Search => {
                        if running.is_none() {
                            let token = proxy.start_task();
                            let worker = spawn_search_worker(
                                proxy.clone(),
                                token.clone(),
                                progress,
                                tab.model.current_dir().to_path_buf(),
                                dialog_input.clone(),
                            );
                            start_op(
                                &mut ui,
                                &mut running,
                                OpKind::Search,
                                false,
                                token,
                                worker,
                                progress,
                                cancel_btn,
                                active_tab,
                                Some(dialog_input.clone()),
                                false,
                            );
                            tab.model.last_action = format!("Searching for \"{}\"…", dialog_input);
                        } else {
                            tab.model.last_action = "Another operation is running".to_owned();
                        }
                        let _ = hide_dialog(&mut ui, &dialog);
                    }
                    Pending::None => {
                        let _ = hide_dialog(&mut ui, &dialog);
                    }
                },
                Action::DialogCancel => {
                    pending_dialog = Pending::None;
                    let _ = hide_dialog(&mut ui, &dialog);
                }
                Action::SetDialogInput(text) => {
                    dialog_input = text;
                }
                Action::FindRequest => {
                    pending_dialog = Pending::Search;
                    let _ = show_prompt(&mut ui, &dialog, "Find", "Search for:", "");
                }
                Action::AboutRequest => {
                    // Help->About was dead (FS-319): version and license now
                    // come from the crate metadata.
                    let message = format!(
                        "Native file manager example\n {}",
                        env!("CARGO_PKG_VERSION")
                    );
                    let _ = show_message(&mut ui, &dialog, "About", &message);
                }
                Action::ExitSearch => {
                    if tab.leave_search() {
                        tab.model.last_action = "Back to browsing".to_owned();
                        entries_dirty = true;
                    }
                }
                Action::PropertiesRequest => {
                    let selected = tab.model.selected_entries();
                    let message = if selected.is_empty() {
                        format!("Folder: {}", tab.model.current_dir().display())
                    } else if selected.len() == 1 {
                        let entry = selected[0];
                        let size = if entry.is_dir {
                            "—".to_owned()
                        } else {
                            file_manager_core::human_size(entry.size)
                        };
                        let modified = entry
                            .modified
                            .map(format_epoch)
                            .unwrap_or_else(|| "—".to_owned());
                        format!(
                            "Name: {}\nPath: {}\nType: {}\nSize: {}\nModified: {}",
                            entry.name,
                            entry.path.display(),
                            if entry.is_dir { "Folder" } else { "File" },
                            size,
                            modified,
                        )
                    } else {
                        let total: u64 = selected.iter().map(|entry| entry.size).sum();
                        format!(
                            "{} items selected\nTotal size: {}",
                            selected.len(),
                            file_manager_core::human_size(total)
                        )
                    };
                    let _ = show_message(&mut ui, &dialog, "Properties", &message);
                }
                Action::DropRows(on, target_index, source_widget, source_indices) => {
                    // Sources come from the widget the drag started on; a
                    // backend that does not report DragStarted falls back
                    // to the active pane (FS-317).
                    let source_widget =
                        source_widget.unwrap_or(if right_active { grid2 } else { grid });
                    let source_is_right = source_widget == grid2;
                    let sources: Vec<PathBuf> = if source_widget == tree {
                        source_indices
                            .iter()
                            .filter_map(|&row| tree_paths.get(row).cloned())
                            .collect()
                    } else if source_is_right {
                        right_model
                            .as_ref()
                            .map(|right| {
                                file_manager_ops::model_row_sources(right, &source_indices)
                            })
                            .unwrap_or_default()
                    } else if tab.is_searching() {
                        source_indices
                            .iter()
                            .filter_map(|&row| {
                                tab.search()
                                    .and_then(|search| search.entry_at(row))
                                    .map(|entry| entry.path.clone())
                            })
                            .collect()
                    } else {
                        file_manager_ops::model_row_sources(&tab.model, &source_indices)
                    };
                    let dest: Option<PathBuf> = match on {
                        DropOn::Tree => tree_paths.get(target_index).cloned(),
                        DropOn::Places => {
                            file_manager_ops::place_drop_target(&places_paths, target_index)
                        }
                        DropOn::Left if tab.is_searching() => {
                            Some(file_manager_ops::grid_drop_target(
                                tab.search()
                                    .and_then(|search| search.entry_at(target_index)),
                                tab.model.current_dir(),
                            ))
                        }
                        DropOn::Left => Some(file_manager_ops::model_drop_target(
                            &tab.model,
                            target_index,
                        )),
                        DropOn::Right => right_model
                            .as_ref()
                            .map(|right| file_manager_ops::model_drop_target(right, target_index)),
                        DropOn::Window => None,
                    };
                    tab.model.last_action = match dest {
                        None => "Drop target is not a folder".to_owned(),
                        // Home and its ancestors anchor the tree and places;
                        // dragging them somewhere else is never intended.
                        Some(_) if sources.iter().any(|source| home_dir.starts_with(source)) => {
                            "Cannot move the home folder or its parents".to_owned()
                        }
                        Some(dest) => match file_manager_ops::check_drop(&sources, &dest) {
                            file_manager_ops::DropCheck::Refused(reason) => reason,
                            file_manager_ops::DropCheck::AlreadyThere => {
                                format!("Already in {}", dest.display())
                            }
                            file_manager_ops::DropCheck::Transfer(sources) => start_transfer_async(
                                &mut ui,
                                &proxy,
                                &mut running,
                                OpKind::Move,
                                sources,
                                dest,
                                progress,
                                cancel_btn,
                                active_tab,
                                source_is_right || on == DropOn::Right,
                            ),
                        },
                    };
                }
                Action::DropFiles(on, paths) => {
                    // External drops copy, so the source app keeps its files.
                    let dest = match on {
                        DropOn::Right => right_model
                            .as_ref()
                            .map(|right| right.current_dir().to_path_buf()),
                        DropOn::Left => Some(tab.model.current_dir().to_path_buf()),
                        _ => paste_target(&tab.model, right_active, right_model.as_ref()),
                    };
                    let sources = file_manager_ops::external_drop_sources(&paths, &RealFs::new());
                    tab.model.last_action = match dest {
                        None => "Drop target unavailable".to_owned(),
                        Some(_) if sources.is_empty() => {
                            "Dropped item(s) are not local files that exist".to_owned()
                        }
                        Some(dest) => match file_manager_ops::check_drop(&sources, &dest) {
                            file_manager_ops::DropCheck::Refused(reason) => reason,
                            file_manager_ops::DropCheck::AlreadyThere => {
                                format!("Already in {}", dest.display())
                            }
                            file_manager_ops::DropCheck::Transfer(sources) => {
                                let right_pane = match on {
                                    DropOn::Right => true,
                                    DropOn::Left => false,
                                    _ => right_active,
                                };
                                start_transfer_async(
                                    &mut ui,
                                    &proxy,
                                    &mut running,
                                    OpKind::Copy,
                                    sources,
                                    dest,
                                    progress,
                                    cancel_btn,
                                    active_tab,
                                    right_pane,
                                )
                            }
                        },
                    };
                }
                Action::CancelTask => {
                    if let Some(op) = running.as_ref() {
                        op.token.cancel();
                        let label = op.kind.label();
                        tab.model.last_action = format!("{label} cancelling…");
                    }
                }
                Action::TaskProgress(value) => {
                    if let Some(op) = running.as_ref() {
                        let label = op.kind.label();
                        tab.model.last_action = format!("{label} {value:.0}%");
                    }
                }
                Action::TaskFinished => {
                    // Applied after this loop, against the tab that owns the
                    // operation (it may no longer be the active one).
                    deferred_finishes.push(None);
                }
                Action::TaskFailed(message) => {
                    deferred_finishes.push(Some(message));
                }
                Action::ToggleDualPane => {
                    dual_pane = !dual_pane;
                    if dual_pane {
                        // The right pane is created once and kept across
                        // toggles (FS-317): its folder, history, and selection
                        // survive dual-pane off/on.
                        if right_model.is_none() {
                            let mut fresh = FileManagerModel::new(Box::new(RealFs::new()));
                            let _ = fresh.navigate_to(home_dir.clone());
                            right_model = Some(fresh);
                        }
                        let _ = ui.show(grid2);
                        right_dirty = true;
                        tab.model.last_action = "Dual pane on".to_owned();
                    } else {
                        right_active = false;
                        let _ = ui.hide(grid2);
                        tab.model.last_action = "Dual pane off".to_owned();
                    }
                    let _ = ui.compute_layout(window, window_width, window_height);
                    // Re-assert after layout: shrinking the path field to fit beside the
                    // toolbar otherwise keeps the tail of the path visible (W1).
                    let _ = ui.set_text_selection(path_input, 0, 0);
                }
                Action::BookmarkAdd => {
                    let path = tab.model.current_dir().to_path_buf();
                    bookmarks.add(&path);
                    if let Err(err) = bookmarks.save(&bookmarks_file) {
                        tab.model.last_action = format!("Bookmark save failed: {err}");
                    } else {
                        tab.model.last_action = format!("Bookmarked {}", path.display());
                    }
                    refresh_places(&mut ui, places, &mut places_paths, &bookmarks, &home_dir);
                }
                Action::BookmarkRemove => {
                    let path = tab.model.current_dir().to_path_buf();
                    if bookmarks.contains(&path) {
                        bookmarks.remove(&path);
                        if let Err(err) = bookmarks.save(&bookmarks_file) {
                            tab.model.last_action = format!("Bookmark save failed: {err}");
                        } else {
                            tab.model.last_action = format!("Removed bookmark {}", path.display());
                        }
                    } else {
                        tab.model.last_action = "Current folder is not bookmarked".to_owned();
                    }
                    refresh_places(&mut ui, places, &mut places_paths, &bookmarks, &home_dir);
                }
                Action::SelectPlace(index) => {
                    if let Some(path) = places_paths.get(index).cloned() {
                        if tab.navigate_to(path).is_ok() {
                            dir_dirty = true;
                            entries_dirty = true;
                        }
                    }
                }
                Action::RightSelect(index) => {
                    // Single click selects in both panes (FS-317): entering a
                    // folder or opening a file happens on activation
                    // (double-click or Enter), mirroring the left grid.
                    if let Some(right) = right_model.as_mut() {
                        if let Some((entry_index, _)) = right.visible_entries().get(index) {
                            let entry_index = *entry_index;
                            right.select(vec![entry_index]);
                            right_cursor = Some(index);
                        }
                    }
                }
                Action::RightActivate => {
                    if let Some(right) = right_model.as_mut() {
                        let path = right_cursor.and_then(|row| {
                            right
                                .visible_entries()
                                .get(row)
                                .map(|(_, entry)| entry.path.clone())
                        });
                        if let Some(path) = path {
                            match right.open_path(&path) {
                                Ok(OpenOutcome::EnteredDir) => {
                                    right_cursor = None;
                                    right_dirty = true;
                                }
                                Ok(OpenOutcome::Launched(path)) => {
                                    tab.model.last_action = format!("Opened {}", path.display());
                                }
                                Err(err) => {
                                    tab.model.last_action = format!("Open failed: {err}");
                                }
                            }
                        }
                    }
                }
            }
        }

        // Apply completed background operations to the tab that started them
        // (FS-314): a search launched in tab A fills tab A's results view even
        // if the user switched to tab B while it ran.
        for failed in deferred_finishes.drain(..) {
            let Some(op) = running.take() else { continue };
            let result = op.receiver.try_recv();
            if let Some(handle) = op.handle {
                let _ = handle.join();
            }
            let mut last_action: Option<String> = None;
            let mut refresh = false;
            let mut search_done: Option<Vec<file_manager_core::Entry>> = None;
            match (failed, result) {
                (Some(message), _) => {
                    last_action = Some(format!("{} failed: {message}", op.kind.label()));
                }
                (None, Ok(OpResult::Transfer(Ok(outcome)))) => {
                    if outcome.cancelled {
                        last_action = Some(format!(
                            "{} cancelled after {} item(s)",
                            op.kind.label(),
                            outcome.completed
                        ));
                    } else {
                        refresh = true;
                        last_action =
                            Some(format!("{} {} item(s)", op.kind.label(), outcome.completed));
                    }
                }
                (None, Ok(OpResult::Transfer(Err(file_manager_core::FsError::AlreadyExists))))
                    if op.kind == OpKind::Paste && !op.overwrite =>
                {
                    pending_dialog = Pending::ConfirmOverwrite;
                    let _ = show_confirm(
                        &mut ui,
                        &dialog,
                        "Overwrite?",
                        "An entry with the same name exists. Overwrite it?",
                    );
                }
                (None, Ok(OpResult::Transfer(Err(err)))) => {
                    last_action = Some(format!("{} failed: {err}", op.kind.label()));
                }
                (None, Ok(OpResult::Search(Ok(outcome)))) => {
                    if outcome.cancelled {
                        last_action = Some(format!(
                            "Search cancelled ({} match(es))",
                            outcome.entries.len()
                        ));
                    } else {
                        last_action = Some(format!("{} match(es)", outcome.entries.len()));
                        search_done = Some(outcome.entries);
                    }
                }
                (None, Ok(OpResult::Search(Err(err)))) => {
                    last_action = Some(format!("Search failed: {err}"));
                }
                (None, Err(_)) => {}
            }
            if op.kind == OpKind::Paste && refresh {
                // The window clipboard is shell state (FS-315): a completed
                // paste clears it once, for every tab and pane.
                clipboard = None;
            }
            // Failed/cancelled transfers can have partial effects too. Do this
            // after success-only clipboard clearing: overwrite retry still needs it.
            refresh |= op.kind != OpKind::Search;
            if let Some(entries) = search_done {
                if let Some(target) = tabs.get_mut(op.tab) {
                    target.begin_search(op.needle.as_deref().unwrap_or_default(), entries);
                }
            }
            if refresh {
                dir_dirty = true;
                // The pane the transfer targeted is re-read; the other pane
                // is too, because a drag or cut from it moved its entries.
                let refresh_right = op.right_pane || right_model.is_some();
                if refresh_right {
                    if let Some(right) = right_model.as_mut() {
                        let _ = right.refresh();
                    }
                    right_dirty = true;
                }
                if let Some(target) = tabs.get_mut(op.tab) {
                    // Leaving the results view and re-reading the folder go
                    // together: the snapshot is stale after a transfer.
                    let _ = target.refresh();
                }
            }
            if let Some(message) = last_action {
                if let Some(target) = tabs.get_mut(op.tab) {
                    target.model.last_action = message;
                }
            }
            if op.tab == active_tab {
                entries_dirty = true;
            }
            let _ = ui.hide(cancel_btn);
            let _ = ui.set_value(progress, 0);
            let _ = ui.hide(progress);
        }

        if dir_dirty {
            rebuild_breadcrumbs(
                &mut ui,
                crumb_bar,
                &mut crumbs,
                tabs[active_tab].model.current_dir(),
                &home_dir,
            );
            let _ = ui.set_text(
                path_input,
                &tabs[active_tab].model.current_dir().display().to_string(),
            );
            let _ = ui.set_text_selection(path_input, 0, 0);
            entries_dirty = true;
            rebuild_tree(&home_dir, &expanded, &mut tree_items, &mut tree_paths);
            let _ = ui.set_tree_items(tree, &tree_items);
        }
        if tab_bar_dirty || dir_dirty {
            rebuild_tab_bar(
                &mut ui,
                tab_bar,
                &mut tab_buttons,
                &mut tab_close_buttons,
                &mut plus_btn,
                &tabs,
                active_tab,
            );
            tab_bar_dirty = false;
            let _ = ui.compute_layout(window, window_width, window_height);
            // Re-assert after layout: shrinking the path field to fit beside the
            // toolbar otherwise keeps the tail of the path visible (W1).
            let _ = ui.set_text_selection(path_input, 0, 0);
        }
        if entries_dirty {
            // Restart the incremental population for the new view (FS-320).
            grid_dirty = true;
            render_limit = GRID_INITIAL_ROWS;
        }
        if grid_dirty {
            // The active tab decides what the grid shows: browse rows, the
            // search-results overlay (FS-314), the empty-state placeholder,
            // the loading marker, or the truncation note (FS-320).
            let GridViewRows {
                texts,
                map,
                icons,
                total,
            } = view_grid_with_icons(&tabs[active_tab], render_limit);
            sync_grid_rows_with_icons(&mut ui, grid, &texts, &map, &icons);
            grid_texts = texts;
            grid_map = map;
            if render_limit < total {
                render_limit = (render_limit + GRID_ROW_CHUNK).min(total);
            } else {
                grid_dirty = false;
            }
        }
        // The results banner mirrors the active tab's view state; the widget
        // calls happen only when that state actually changes.
        let banner_wanted = tabs[active_tab].search().map(|search| search.banner_text());
        if banner_wanted != banner_text_shown {
            match &banner_wanted {
                Some(text) => {
                    let _ = ui.set_text(search_banner_label, text);
                    let _ = ui.show(search_banner);
                }
                None => {
                    let _ = ui.hide(search_banner);
                }
            }
            banner_text_shown = banner_wanted;
            let _ = ui.compute_layout(window, window_width, window_height);
            // Re-assert after layout: shrinking the path field to fit beside the
            // toolbar otherwise keeps the tail of the path visible (W1).
            let _ = ui.set_text_selection(path_input, 0, 0);
        }
        if !tabs[active_tab].is_searching() {
            search_cursor = None;
        }
        if right_dirty {
            if let Some(right) = right_model.as_ref() {
                let (right_texts, right_indices, right_icons) = grid_rows_with_icons(right);
                sync_grid_rows_with_icons(
                    &mut ui,
                    grid2,
                    &right_texts,
                    &right_indices,
                    &right_icons,
                );
            }
            right_dirty = false;
        }
        let _ = ui.set_text(status, &tabs[active_tab].model.status_text());

        if !should_exit.get() {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
    // Cancel and join any worker so no thread outlives the UI (B-487).
    if let Some(op) = running.take() {
        op.token.cancel();
        if let Some(handle) = op.handle {
            let _ = handle.join();
        }
    }
}

/// Regression tests for the row -> entry mapping contract (FS-310, B-484).
#[cfg(all(
    test,
    any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    ),
))]
mod tests {
    use super::*;
    use file_manager_core::{FileManagerModel, MockFs};

    fn fixture_model() -> FileManagerModel {
        let fs = MockFs::new();
        fs.add_dir(Path::new("/home")).expect("add /home");
        let home = PathBuf::from("/home/test");
        fs.add_dir(&home).expect("add home");
        // `.cache` sorts first among directories and is hidden, so the first
        // *visible* row is `Documents` at stable index 1.
        fs.add_dir(&home.join(".cache")).expect("add .cache");
        fs.add_dir(&home.join("Documents")).expect("add Documents");
        fs.add_file(&home.join("alpha.txt"), 30)
            .expect("add alpha.txt");
        FileManagerModel::new(Box::new(fs))
    }

    #[test]
    fn displayed_rows_carry_stable_entry_indices() {
        let model = fixture_model();
        let (texts, map) = grid_rows(&model);
        assert_eq!(texts.len(), 2, "hidden entries are excluded: {texts:?}");
        assert!(
            texts[0].contains("Documents"),
            "first visible row: {texts:?}"
        );
        // The row position is not the entry index (the FS-310 regression).
        assert_eq!(model.entries()[0].name, ".cache");
        assert_eq!(map, vec![Some(1), Some(2)]);
    }

    #[test]
    fn select_by_row_text_maps_through_the_displayed_rows() {
        let model = fixture_model();
        let (texts, map) = grid_rows(&model);
        // Simulates the fallback path where only the row text is known.
        let row = texts
            .iter()
            .position(|text| text.ends_with("alpha.txt"))
            .expect("alpha.txt row");
        assert_eq!(map.get(row).copied().flatten(), Some(2));
    }

    /// FS-312: the shared dialog opens with focus in the input, selects the
    /// rename basename, and reports visibility for the Escape/Enter routing.
    #[test]
    fn shared_dialog_opens_focused_and_selects_the_basename() {
        use file_manager_ops::{
            basename_selection, build_dialog, hide_dialog, show_dialog_with_selection,
        };
        use native_gui::backend::mock::MockBackend;

        let mut ui = Ui::new(MockBackend::default());
        let dialog = build_dialog(&mut ui).expect("build dialog");
        assert!(!dialog.is_visible(), "the dialog starts hidden");

        let selection = basename_selection("report.txt");
        show_dialog_with_selection(
            &mut ui,
            &dialog,
            "Rename",
            "New name:",
            "report.txt",
            selection,
        )
        .expect("show dialog");

        assert!(dialog.is_visible(), "showing the dialog reports visible");
        assert_eq!(
            ui.focused(),
            Some(dialog.input),
            "focus moves into the prompt input"
        );
        assert_eq!(
            ui.widget(dialog.input).and_then(|spec| spec.text_selection),
            Some((0, 6)),
            "the basename is selected for typing"
        );

        hide_dialog(&mut ui, &dialog).expect("hide dialog");
        assert!(!dialog.is_visible(), "hiding clears the visible flag");
    }

    /// FS-314: the search-results overlay never maps rows onto the browsed
    /// folder's listing, and navigation restores the browse mapping.
    #[test]
    fn search_results_overlay_exits_on_navigation() {
        let mut tab = file_manager_core::TabState::new(fixture_model());
        let results = vec![file_manager_core::Entry {
            name: "old.pdf".to_owned(),
            path: PathBuf::from("/home/test/Documents/Archive/old.pdf"),
            is_dir: false,
            size: 1024,
            modified: Some(1),
        }];
        tab.begin_search("pdf", results);
        let (texts, map) = active_grid(&tab);
        assert_eq!(texts.len(), 1);
        assert_eq!(map, vec![None], "result rows carry no listing index");
        assert!(texts[0].contains("old.pdf"));

        tab.navigate_to(PathBuf::from("/home/test"))
            .expect("navigate");
        assert!(!tab.is_searching(), "navigation exits the results view");
        let (_, map) = active_grid(&tab);
        assert!(
            map.iter().any(|entry| entry.is_some()),
            "browse rows map to listing entries again"
        );
    }

    /// FS-315: Copy/Cut collect the active pane's selection, and a paste
    /// drops stale sources with a report instead of failing silently.
    #[test]
    fn window_clipboard_reports_stale_sources_and_tracks_pane_selection() {
        let mut model = fixture_model();
        assert!(selection_paths(&model).is_empty());
        model.select(vec![1, 2]);
        let sources = selection_paths(&model);
        assert_eq!(sources.len(), 2);
        assert!(sources.iter().any(|path| path.ends_with("alpha.txt")));

        // While a results view is active, Copy takes the highlighted result
        // instead of the (unrelated) browsed selection.
        let mut tab = file_manager_core::TabState::new(fixture_model());
        tab.model.select(vec![1, 2]);
        tab.begin_search(
            "pdf",
            vec![file_manager_core::Entry {
                name: "old.pdf".to_owned(),
                path: PathBuf::from("/home/test/Documents/Archive/old.pdf"),
                is_dir: false,
                size: 1024,
                modified: Some(1),
            }],
        );
        assert!(active_sources(&tab, false, None, None).is_empty());
        assert_eq!(
            active_sources(&tab, false, None, Some(0)),
            vec![PathBuf::from("/home/test/Documents/Archive/old.pdf")]
        );

        use file_manager_core::{Clipboard, ClipboardMode, MockFs};
        let fs = MockFs::new();
        fs.add_dir(Path::new("/home")).expect("add /home");
        fs.add_file(Path::new("/home/keep.txt"), 3).expect("keep");
        let mut clipboard = Clipboard {
            mode: ClipboardMode::Cut,
            sources: vec![
                PathBuf::from("/home/keep.txt"),
                PathBuf::from("/home/gone.txt"),
            ],
        };
        let (sources, note) = prepare_paste(&mut clipboard, &fs);
        assert_eq!(sources, vec![PathBuf::from("/home/keep.txt")]);
        assert!(note.expect("stale note").contains("1 of 2"));
        assert_eq!(clipboard.sources.len(), 1);

        // All-stale clipboards report instead of pasting nothing silently.
        let mut clipboard = Clipboard {
            mode: ClipboardMode::Cut,
            sources: vec![PathBuf::from("/home/gone.txt")],
        };
        let (sources, note) = prepare_paste(&mut clipboard, &fs);
        assert!(sources.is_empty());
        assert!(note.expect("stale note").contains("no longer exist"));
    }

    /// FS-317: paste targets the active pane, and the right pane keeps its
    /// own folder (the left model is untouched).
    #[test]
    fn paste_targets_the_active_pane() {
        let left = fixture_model();
        let mut right = fixture_model();
        right
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .expect("right pane folder");
        assert_eq!(
            paste_target(&left, false, Some(&right)),
            Some(PathBuf::from("/home/test")),
            "the left pane pastes into the active tab's folder"
        );
        assert_eq!(
            paste_target(&left, true, Some(&right)),
            Some(PathBuf::from("/home/test/Documents")),
            "the right pane pastes into its own folder"
        );
        assert_eq!(
            paste_target(&left, true, None),
            None,
            "an active right pane without a model has no target"
        );
    }

    /// FS-320: the grid shows a placeholder for empty views, a loading marker
    /// while a large listing populates incrementally, and marker rows never
    /// carry listing indices.
    #[test]
    fn empty_views_and_incremental_paging_render_placeholders() {
        // Empty folder placeholder.
        let mut empty = fixture_model();
        empty
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .expect("empty dir");
        let tab = file_manager_core::TabState::new(empty);
        let (texts, map, total) = view_grid(&tab, 10);
        assert_eq!(total, 0);
        assert_eq!(texts, vec!["(empty folder)".to_owned()]);
        assert_eq!(map, vec![None]);

        // Incremental population marker while rows are still being pushed.
        let tab = file_manager_core::TabState::new(fixture_model());
        let (texts, map, total) = view_grid(&tab, 1);
        assert_eq!(total, 2);
        assert_eq!(texts.len(), 2);
        assert!(texts[1].contains("1 more row(s) loading"));
        assert_eq!(map[1], None);
        let (texts, _, _) = view_grid(&tab, 10);
        assert_eq!(texts.len(), 2, "no markers once the view is complete");
    }

    #[test]
    fn view_grid_with_icons_assigns_roles_and_omits_marker_icons() {
        let mut empty = fixture_model();
        empty
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .expect("empty dir");
        let empty_tab = file_manager_core::TabState::new(empty);
        let empty_rows = view_grid_with_icons(&empty_tab, 10);
        assert_eq!(empty_rows.total, 0);
        assert_eq!(empty_rows.texts, vec!["(empty folder)".to_owned()]);
        assert_eq!(empty_rows.map, vec![None]);
        assert_eq!(empty_rows.icons, vec![None]);

        let tab = file_manager_core::TabState::new(fixture_model());
        let paged = view_grid_with_icons(&tab, 1);
        assert_eq!(paged.total, 2);
        assert_eq!(paged.icons, vec![Some(IconRole::Folder), None]);

        let full = view_grid_with_icons(&tab, 10);
        assert_eq!(full.total, 2);
        assert_eq!(full.map, vec![Some(1), Some(2)]);
        assert_eq!(
            full.icons,
            vec![Some(IconRole::Folder), Some(IconRole::File)]
        );
    }

    /// FS-318: duplicate tab labels are disambiguated and the active tab is
    /// marked with an ASCII caret.
    #[test]
    fn duplicate_tab_labels_are_disambiguated() {
        let tabs = vec![
            file_manager_core::TabState::new(fixture_model()),
            file_manager_core::TabState::new(fixture_model()),
            {
                let mut third = fixture_model();
                third
                    .navigate_to(PathBuf::from("/home/test/Documents"))
                    .expect("navigate");
                file_manager_core::TabState::new(third)
            },
        ];
        let names: Vec<String> = tabs.iter().map(tab_folder_name).collect();
        assert_eq!(tab_bar_label(&names, 0, 0), "> test");
        assert_eq!(tab_bar_label(&names, 0, 1), "  test (2)");
        assert_eq!(tab_bar_label(&names, 0, 2), "  Documents");
        assert_eq!(tab_bar_label(&names, 2, 2), "> Documents");
    }

    /// FS-320 probe on the Win32 lane: a real folder with more than the cap
    /// returns exactly 10,000 entries plus the truncation flag.
    #[test]
    fn real_fs_caps_a_ten_thousand_entry_folder() {
        use file_manager_core::{Fs, RealFs, LIST_CAP};
        let dir = std::env::temp_dir().join(format!("native-gui-fs320-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create probe dir");
        for index in 0..(LIST_CAP + 50) {
            std::fs::write(dir.join(format!("f{index:05}.txt")), b"").expect("probe file");
        }

        let fs = RealFs::new();
        let (entries, truncated) = fs.list_capped(&dir, LIST_CAP).expect("capped list");
        assert_eq!(entries.len(), LIST_CAP, "the cap is exact");
        assert!(truncated, "more entries are reported");

        let (small, small_truncated) = fs.list_capped(&dir, 5).expect("small cap");
        assert_eq!(small.len(), 5);
        assert!(small_truncated);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}
