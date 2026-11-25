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
use native_gui::declarative::{Container, DeclarativeUi, Label, TextArea, Window};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::toolbar::{ToolDisplay, ToolId, ToolSpec, ToolUpdate, ToolbarItem};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    Backend, Color, ContainerDirection, FileChooserMode, GuiResult, IconRole, MenuId, MenuItemId,
    Ui, UiEvent, WidgetId, WidgetKind,
};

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
#[path = "common/text_editor_core.rs"]
mod text_editor_core;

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
#[path = "common/showcase_editors.rs"]
mod showcase_editors;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_NEW: ToolId = ToolId(1);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_OPEN: ToolId = ToolId(2);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_SAVE: ToolId = ToolId(3);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_SAVE_AS: ToolId = ToolId(4);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_UNDO: ToolId = ToolId(5);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_REDO: ToolId = ToolId(6);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_FIND: ToolId = ToolId(7);

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn text_editor_toolbar_items(can_undo: bool, can_redo: bool) -> Vec<ToolbarItem> {
    let tool = |id, label, icon, tooltip, enabled| {
        ToolbarItem::Tool(
            ToolSpec::new(id, label)
                .with_icon(icon)
                .with_display(ToolDisplay::IconOnly)
                .with_tooltip(tooltip)
                .with_enabled(enabled),
        )
    };
    vec![
        tool(TOOL_NEW, "New", IconRole::New, "New document", true),
        tool(TOOL_OPEN, "Open", IconRole::Open, "Open a file", true),
        tool(
            TOOL_SAVE,
            "Save",
            IconRole::Save,
            "Save the current file",
            true,
        ),
        tool(
            TOOL_SAVE_AS,
            "Save As",
            IconRole::Save,
            "Save the document as a new file",
            true,
        ),
        ToolbarItem::Separator,
        tool(
            TOOL_UNDO,
            "Undo",
            IconRole::Undo,
            "Undo the last edit",
            can_undo,
        ),
        tool(
            TOOL_REDO,
            "Redo",
            IconRole::Redo,
            "Redo the last edit",
            can_redo,
        ),
        ToolbarItem::Separator,
        tool(
            TOOL_FIND,
            "Find",
            IconRole::Search,
            "Find or replace text",
            true,
        ),
    ]
}

/// Widgets of the Find & Replace prompt (APP-001, B-274).
///
/// The window is created once and shown/hidden on demand — the same portable
/// lifecycle the paint app's Save As prompt uses — so the search box keeps its
/// text and the search cursor survives between steps.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
struct FindPrompt {
    window: WidgetId,
    find: WidgetId,
    replace: WidgetId,
    match_case: WidgetId,
    find_next: WidgetId,
    replace_next: WidgetId,
    replace_all: WidgetId,
    close: WidgetId,
    status: WidgetId,
}

/// Widgets of the Open Recent picker (APP-001, B-274). It remains a capability
/// fallback where the native menu backend has not implemented dynamic rows.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
struct RecentPrompt {
    window: WidgetId,
    list: WidgetId,
    open: WidgetId,
    remove: WidgetId,
    clear: WidgetId,
    close: WidgetId,
    status: WidgetId,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn build_find_prompt<B: Backend>(ui: &mut Ui<B>) -> GuiResult<FindPrompt> {
    let window = ui.create(WidgetKind::Window, Some("Find & Replace"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    let find_label = ui.create(WidgetKind::Label, Some("Find:"))?;
    let find = ui.create(WidgetKind::TextInput, None)?;
    let replace_label = ui.create(WidgetKind::Label, Some("Replace with:"))?;
    let replace = ui.create(WidgetKind::TextInput, None)?;
    let match_case = ui.create(WidgetKind::Checkbox, Some("Match case"))?;
    let buttons = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(buttons, ContainerDirection::Horizontal)?;
    let find_next = ui.create(WidgetKind::Button, Some("Find Next"))?;
    let replace_next = ui.create(WidgetKind::Button, Some("Replace"))?;
    let replace_all = ui.create(WidgetKind::Button, Some("Replace All"))?;
    let close = ui.create(WidgetKind::Button, Some("Close"))?;
    let _ = ui.set_icon(find_next, Some(IconRole::Search));
    let _ = ui.set_icon(close, Some(IconRole::Close));
    let status = ui.create(WidgetKind::Label, Some(""))?;
    ui.attach(window, container)?;
    ui.attach(container, find_label)?;
    ui.attach(container, find)?;
    ui.attach(container, replace_label)?;
    ui.attach(container, replace)?;
    ui.attach(container, match_case)?;
    ui.attach(container, buttons)?;
    ui.attach(buttons, find_next)?;
    ui.attach(buttons, replace_next)?;
    ui.attach(buttons, replace_all)?;
    ui.attach(buttons, close)?;
    ui.attach(container, status)?;
    ui.set_size(window, 420, 260)?;
    ui.add_layout_root(window)?;
    let _ = ui.compute_layout(window, 420.0, 260.0);
    ui.set_checked(match_case, true)?;
    let _ = ui.set_accessible_name(find, "Find text");
    let _ = ui.set_accessible_name(replace, "Replacement text");
    ui.hide(window)?;
    Ok(FindPrompt {
        window,
        find,
        replace,
        match_case,
        find_next,
        replace_next,
        replace_all,
        close,
        status,
    })
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn build_recent_prompt<B: Backend>(ui: &mut Ui<B>) -> GuiResult<RecentPrompt> {
    let window = ui.create(WidgetKind::Window, Some("Open Recent"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    let label = ui.create(WidgetKind::Label, Some("Recent files (most recent first):"))?;
    let list = ui.create(WidgetKind::DataList, None)?;
    let buttons = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(buttons, ContainerDirection::Horizontal)?;
    let open = ui.create(WidgetKind::Button, Some("Open"))?;
    let remove = ui.create(WidgetKind::Button, Some("Remove"))?;
    let clear = ui.create(WidgetKind::Button, Some("Clear List"))?;
    let close = ui.create(WidgetKind::Button, Some("Close"))?;
    let _ = ui.set_icon(open, Some(IconRole::Open));
    let _ = ui.set_icon(remove, Some(IconRole::Delete));
    let _ = ui.set_icon(clear, Some(IconRole::Delete));
    let _ = ui.set_icon(close, Some(IconRole::Close));
    let status = ui.create(WidgetKind::Label, Some(""))?;
    ui.attach(window, container)?;
    ui.attach(container, label)?;
    ui.attach(container, list)?;
    ui.attach(container, buttons)?;
    ui.attach(buttons, open)?;
    ui.attach(buttons, remove)?;
    ui.attach(buttons, clear)?;
    ui.attach(buttons, close)?;
    ui.attach(container, status)?;
    ui.set_size(window, 520, 320)?;
    let _ = ui.set_accessible_name(list, "Recent files");
    ui.hide(window)?;
    Ok(RecentPrompt {
        window,
        list,
        open,
        remove,
        clear,
        close,
        status,
    })
}

/// Storage location of the recent-files list under the app data directory.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn recent_store_path<B: Backend>(ui: &Ui<B>) -> Option<std::path::PathBuf> {
    ui.app_data_dir()
        .ok()
        .map(|dir| text_editor_core::RecentFiles::default_path(&dir))
}

/// Repopulates the Open Recent picker from the model.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn refresh_recent_list<B: Backend>(
    ui: &mut Ui<B>,
    prompt: &RecentPrompt,
    recent: &text_editor_core::RecentFiles,
) {
    let items: Vec<String> = recent
        .files()
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    let message = if recent.is_empty() {
        "No recent files yet".to_owned()
    } else {
        format!("{} recent file(s)", recent.len())
    };
    let _ = ui.set_data_list_items(prompt.list, &items);
    let _ = ui.set_text(prompt.status, &message);
}

/// Mirrors the MRU into a dynamic submenu (MENU-002, B-395). Backends that
/// currently return the typed capability refusal retain the picker fallback.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn refresh_recent_menu<B: Backend>(
    ui: &mut Ui<B>,
    menu: native_gui::MenuId,
    status: WidgetId,
    item_ids: &mut Vec<native_gui::MenuItemId>,
    item_paths: &mut std::collections::HashMap<native_gui::MenuItemId, String>,
    recent: &text_editor_core::RecentFiles,
) {
    let update: GuiResult<()> = (|| {
        let paths: Vec<String> = recent
            .files()
            .iter()
            .map(|path| path.display().to_string())
            .collect();

        for (index, path) in paths.iter().take(item_ids.len()).enumerate() {
            let item_id = item_ids[index];
            ui.set_menu_item_text(item_id, path)?;
            item_paths.insert(item_id, path.clone());
        }

        for (index, path) in paths.iter().enumerate().skip(item_ids.len()) {
            let item_id = ui.insert_menu_item(menu, index, path)?;
            item_ids.push(item_id);
            item_paths.insert(item_id, path.clone());
        }

        while item_ids.len() > paths.len() {
            let item_id = *item_ids.last().expect("length checked");
            ui.remove_menu_item(item_id)?;
            item_ids.pop();
            item_paths.remove(&item_id);
        }
        Ok(())
    })();

    if let Err(err) = update {
        let message = format!("Recent menu update failed: {err}");
        eprintln!("{message}");
        if let Err(report_err) = ui.set_text(status, &message) {
            eprintln!("{message}; also failed to update status: {report_err}");
        }
    }
}

/// Records `path` in the MRU list and persists it (reporting failures through
/// the status line rather than dying).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn record_recent<B: Backend>(
    ui: &mut Ui<B>,
    recent: &mut text_editor_core::RecentFiles,
    store: Option<&std::path::Path>,
    path: &std::path::Path,
    status: WidgetId,
) {
    recent.record(path);
    if let Some(store) = store {
        if let Err(err) = recent.save(store) {
            let _ = ui.set_text(status, &format!("Recent list not saved: {err}"));
        }
    }
}

/// One Find Next step: reports where the match is (byte offset + ordinal of
/// the total count) through both status lines and advances the search cursor.
///
/// The shared API has no caret/selection surface yet (the notepad PRD tracks
/// it separately), so matches are reported as text instead of highlighted.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn perform_find_next<B: Backend>(
    ui: &mut Ui<B>,
    prompt: &FindPrompt,
    doc: &text_editor_core::Document,
    cursor: &mut usize,
    status: WidgetId,
) {
    let needle = ui
        .widget(prompt.find)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    let case_sensitive = ui
        .widget(prompt.match_case)
        .and_then(|spec| spec.checked)
        .unwrap_or(true);
    if needle.is_empty() {
        let _ = ui.set_text(prompt.status, "Enter text to find");
        let _ = ui.set_text(status, "Find: enter text to find");
        return;
    }
    let total = doc.match_count(&needle, case_sensitive);
    let message = match doc.find_next(&needle, *cursor, case_sensitive) {
        Some(index) => {
            *cursor = index + needle.len();
            let ordinal = doc
                .match_ordinal(&needle, index, case_sensitive)
                .unwrap_or(1);
            format!("Found \"{needle}\" at byte {index} — match {ordinal} of {total}")
        }
        None => {
            *cursor = 0;
            if total == 0 {
                format!("No match for \"{needle}\"")
            } else {
                format!("No match for \"{needle}\" ({total} elsewhere; search wrapped)")
            }
        }
    };
    let _ = ui.set_text(prompt.status, &message);
    let _ = ui.set_text(status, &message);
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn showcase_text_editor_app() -> showcase_editors::NotepadApp {
    showcase_editors::NotepadApp {
        doc: Rc::new(RefCell::new(showcase_editors::notepad_core::Document::new())),
        window_id: WidgetId(0),
        open_btn: WidgetId(0),
        save_btn: WidgetId(0),
        save_as_btn: WidgetId(0),
        text_area: WidgetId(0),
        status_label: WidgetId(0),
        find_prompt: showcase_editors::FindPromptWidgets {
            window: WidgetId(0),
            find: WidgetId(0),
            replace: WidgetId(0),
            match_case: WidgetId(0),
            find_next: WidgetId(0),
            replace_next: WidgetId(0),
            replace_all: WidgetId(0),
            close: WidgetId(0),
            status: WidgetId(0),
        },
        recent_prompt: showcase_editors::RecentPromptWidgets {
            window: WidgetId(0),
            list: WidgetId(0),
            open: WidgetId(0),
            remove: WidgetId(0),
            clear: WidgetId(0),
            close: WidgetId(0),
            status: WidgetId(0),
        },
        find_cursor: 0,
        recent: showcase_editors::notepad_core::RecentFiles::load(std::path::Path::new("")),
        recent_selection: None,
        recent_store: None,
        mi_new: MenuItemId(0),
        mi_open: MenuItemId(0),
        mi_open_recent: MenuItemId(0),
        mi_save: MenuItemId(0),
        mi_save_as: MenuItemId(0),
        mi_exit: MenuItemId(0),
        mi_undo: MenuItemId(0),
        mi_redo: MenuItemId(0),
        mi_find: MenuItemId(0),
        mi_find_next: MenuItemId(0),
        mi_replace_all: MenuItemId(0),
        mi_copy: MenuItemId(0),
        mi_paste: MenuItemId(0),
        recent_menu: MenuId(0),
        recent_menu_items: Vec::new(),
        recent_menu_paths: std::collections::HashMap::new(),
        should_exit: Rc::new(std::cell::Cell::new(false)),
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
impl<B: Backend> native_gui::app::App<B> for showcase_editors::NotepadApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let built = Self::build(ui, showcase_editors::sample_notepad_text())?;
        *self = built;
        Ok(self.window_id)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<native_gui::app::AppFlow> {
        self.handle_event(ui, event)?;
        if self.should_exit.get() {
            Ok(native_gui::app::AppFlow::Exit)
        } else {
            Ok(native_gui::app::AppFlow::Continue)
        }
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
    let tour = showcase_editors::text_editor_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return;
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        let _ = platform_backend::run_app(
            "NativeGuiRsTextEditor",
            "Text Editor",
            showcase::Showcased::from_env(showcase_text_editor_app(), tour),
        );
        return;
    }
    let backend = platform_backend::make_backend("NativeGuiRsTextEditor").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut window_id = WidgetId(0);
    let mut content_id = WidgetId(0);
    let mut toolbar_row = WidgetId(0);
    let mut text_area = WidgetId(0);
    let mut status_label = WidgetId(0);

    let mut doc_state = text_editor_core::Document::new();
    let _ = doc_state.open(std::path::Path::new("README.md"));
    let initial_text = doc_state.text().to_owned();
    let initial_status = if initial_text.is_empty() {
        "Ready".to_string()
    } else {
        format!(
            "README.md — {} lines, {} bytes",
            initial_text.lines().count(),
            initial_text.len()
        )
    };

    let mut app = Window::new("Text Editor")
        .bind_id(&mut window_id)
        .size(840.0, 520.0)
        .bg_color(Color::rgb(240, 240, 240))
        .child(
            Container::vertical()
                .bind_id(&mut content_id)
                .percent_size(1.0, 1.0)
                .bg_color(Color::rgb(240, 240, 240))
                .child(
                    Container::horizontal()
                        .bind_id(&mut toolbar_row)
                        .min_height(36.0)
                        .padding(8.0)
                        .gap(8.0, 8.0)
                        .bg_color(Color::rgb(220, 220, 220)),
                )
                .child(
                    TextArea::new(&initial_text)
                        .bind_id(&mut text_area)
                        .flex_grow(1.0),
                )
                .child(
                    Label::new(&initial_status)
                        .bind_id(&mut status_label)
                        .padding(6.0),
                ),
        );

    ui.render(&mut app)
        .expect("failed to render declarative UI");

    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.toolbar_items = text_editor_toolbar_items(false, false);
        })
        .expect("create toolbar");
    ui.attach(toolbar_row, toolbar).expect("attach toolbar");

    // Keep native chooser widgets as hidden activation targets for the
    // toolbar and menu commands.
    let open_btn = ui
        .create(WidgetKind::FileChooserDialog, Some("Open File..."))
        .expect("create Open chooser");
    let save_as_btn = ui
        .create(WidgetKind::FileChooserDialog, Some("Save As..."))
        .expect("create Save As chooser");
    ui.attach(content_id, open_btn)
        .expect("attach Open chooser");
    ui.attach(content_id, save_as_btn)
        .expect("attach Save As chooser");
    ui.set_file_chooser_mode(save_as_btn, FileChooserMode::SaveFile)
        .expect("configure Save As chooser");
    ui.hide(open_btn).expect("hide Open chooser");
    ui.hide(save_as_btn).expect("hide Save As chooser");

    // Add a basic menu bar as well
    let menu_id = ui.create_menu().expect("create menu");

    let file_menu = ui.add_submenu(menu_id, "File").expect("add File submenu");
    let mi_new = ui
        .add_menu_item_with_shortcut(file_menu, "New", Some("Ctrl+N"))
        .expect("add New");
    let mi_open = ui
        .add_menu_item_with_shortcut(file_menu, "Open", Some("Ctrl+O"))
        .expect("add Open");
    let mi_open_recent = ui
        .add_menu_item(file_menu, "Open Recent...")
        .expect("add Open Recent");
    let recent_menu = ui
        .add_submenu(file_menu, "Recent Files")
        .expect("add Recent Files submenu");
    let mi_save = ui
        .add_menu_item_with_shortcut(file_menu, "Save", Some("Ctrl+S"))
        .expect("add Save");
    let mi_save_as = ui
        .add_menu_item_with_shortcut(file_menu, "Save As...", Some("Ctrl+Shift+S"))
        .expect("add Save As");
    let mi_exit = ui.add_menu_item(file_menu, "Exit").expect("add Exit");

    let edit_menu = ui.add_submenu(menu_id, "Edit").expect("add Edit submenu");
    let mi_undo = ui.add_menu_item(edit_menu, "Undo").expect("add Undo");
    let mi_redo = ui.add_menu_item(edit_menu, "Redo").expect("add Redo");
    let mi_find = ui
        .add_menu_item_with_shortcut(edit_menu, "Find...", Some("Ctrl+F"))
        .expect("add Find");
    let mi_find_next = ui
        .add_menu_item(edit_menu, "Find Next")
        .expect("add Find Next");
    let mi_replace_all = ui
        .add_menu_item(edit_menu, "Replace All")
        .expect("add Replace All");
    let mi_copy = ui.add_menu_item(edit_menu, "Copy").expect("add Copy");
    let mi_paste = ui.add_menu_item(edit_menu, "Paste").expect("add Paste");

    ui.attach_menu_to_window(window_id, menu_id)
        .expect("attach menu");

    ui.set_size(window_id, 600, 480).unwrap();
    ui.compute_layout(window_id, 600.0, 480.0).unwrap();
    ui.show(window_id).expect("show window");
    // Library-managed resize: `dispatch_events` recomputes the layout whenever
    // the window is resized. No manual resize plumbing.
    ui.set_layout_root(window_id).expect("register layout root");

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window_id, move || {
        should_exit_close.set(true);
    })
    .expect("register close callback");

    let doc: Rc<RefCell<text_editor_core::Document>> = Rc::new(RefCell::new(doc_state));

    // Find & Replace and Open Recent live in their own create-once windows.
    let find_prompt = build_find_prompt(&mut ui).expect("build find prompt");
    let recent_prompt = build_recent_prompt(&mut ui).expect("build recent prompt");
    let goto_window = ui
        .create(native_gui::WidgetKind::Window, Some("Go to line"))
        .expect("go to line window");
    let goto_root = ui.create(native_gui::WidgetKind::Container, None).unwrap();
    ui.attach(goto_window, goto_root).unwrap();
    ui.set_container_direction(goto_root, ContainerDirection::Vertical)
        .unwrap();
    let goto_input = ui
        .create(native_gui::WidgetKind::TextInput, Some("1"))
        .unwrap();
    ui.set_accessible_name(goto_input, "One-based line number")
        .unwrap();
    ui.attach(goto_root, goto_input).unwrap();
    let goto_button = ui
        .create(native_gui::WidgetKind::Button, Some("Go"))
        .unwrap();
    let _ = ui.set_icon(goto_button, Some(IconRole::NavigateForward));
    ui.attach(goto_root, goto_button).unwrap();
    ui.set_size(goto_window, 300, 120).unwrap();
    ui.set_layout_root(goto_window).unwrap();
    let mi_goto = ui
        .add_menu_item_with_shortcut(edit_menu, "Go to line…", Some("Ctrl+G"))
        .unwrap();
    let mut disk_poll = std::time::Instant::now();
    let mut reload_confirmation: Option<(u64, std::path::PathBuf)> = None;
    let recent_store = recent_store_path(&ui);
    let mut recent = match &recent_store {
        Some(path) => text_editor_core::RecentFiles::load(path),
        None => text_editor_core::RecentFiles::default(),
    };
    let mut recent_menu_items = Vec::new();
    let mut recent_menu_paths = std::collections::HashMap::new();
    refresh_recent_menu(
        &mut ui,
        recent_menu,
        status_label,
        &mut recent_menu_items,
        &mut recent_menu_paths,
        &recent,
    );
    // Where the next Find Next starts scanning (byte offset, wraps).
    let mut find_cursor: usize = 0;
    // Latest Open Recent picker selection (item text = path).
    let mut recent_selection: Option<String> = None;

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_NOTEPAD_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    let mut last_undo_enabled: Option<bool> = None;
    let mut last_redo_enabled: Option<bool> = None;
    let mut last_dirty: Option<bool> = None;
    while !should_exit.get() {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        let mut goto_request = false;
        let mut goto_execute = false;
        let mut reload_answer = None;
        let mut load_file = None;
        let mut save_as_path = None;
        let mut save_file = false;
        let mut new_document = false;
        let mut open_chooser = false;
        let mut save_as_chooser = false;
        let mut copy_request = false;
        let mut paste_request = false;
        let mut undo_request = false;
        let mut redo_request = false;
        let mut find_request = false;
        let mut find_next_request = false;
        let mut replace_all_request = false;
        let mut replace_next_request = false;
        let mut close_find = false;
        let mut recent_request = false;
        let mut recent_open_request = false;
        let mut recent_clear_request = false;
        let mut recent_remove_request = false;
        let mut close_recent = false;

        ui.dispatch_events(|event| {
            match event {
                UiEvent::DialogResponse { token, confirmed } => {
                    reload_answer = Some((token, confirmed))
                }
                UiEvent::KeyDown {
                    key,
                    ctrl: true,
                    shift,
                    ..
                } => {
                    if key.eq_ignore_ascii_case("s") {
                        if shift {
                            save_as_chooser = true;
                        } else {
                            save_file = true;
                        }
                    } else if key.eq_ignore_ascii_case("n") {
                        new_document = true;
                    } else if key.eq_ignore_ascii_case("o") {
                        open_chooser = true;
                    } else if key.eq_ignore_ascii_case("f") {
                        find_request = true;
                    } else if key.eq_ignore_ascii_case("g") {
                        goto_request = true;
                    }
                }
                UiEvent::WindowResized { .. } => {
                    // Handled by the library: the registered layout root is
                    // recomputed automatically on resize.
                }
                UiEvent::TextChanged { widget_id, text } => {
                    if widget_id == text_area {
                        doc.borrow_mut().set_text(text);
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    index: _,
                } => {
                    if widget_id == open_btn {
                        if let Some(path) = selected {
                            load_file = Some(path);
                        }
                    } else if widget_id == save_as_btn {
                        save_as_path = selected;
                    } else if widget_id == recent_prompt.list {
                        recent_selection = selected;
                    }
                }
                UiEvent::ToolActivated { widget_id, tool_id } if widget_id == toolbar => {
                    match tool_id {
                        TOOL_NEW => new_document = true,
                        TOOL_OPEN => open_chooser = true,
                        TOOL_SAVE => save_file = true,
                        TOOL_SAVE_AS => save_as_chooser = true,
                        TOOL_UNDO => undo_request = true,
                        TOOL_REDO => redo_request = true,
                        TOOL_FIND => find_request = true,
                        _ => {}
                    }
                }
                UiEvent::Clicked { widget_id } => {
                    if widget_id == goto_button {
                        goto_execute = true;
                    } else if widget_id == find_prompt.find_next {
                        find_next_request = true;
                    } else if widget_id == find_prompt.replace_next {
                        replace_next_request = true;
                    } else if widget_id == find_prompt.replace_all {
                        replace_all_request = true;
                    } else if widget_id == find_prompt.close {
                        close_find = true;
                    } else if widget_id == recent_prompt.open {
                        recent_open_request = true;
                    } else if widget_id == recent_prompt.remove {
                        recent_remove_request = true;
                    } else if widget_id == recent_prompt.clear {
                        recent_clear_request = true;
                    } else if widget_id == recent_prompt.close {
                        close_recent = true;
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_goto {
                        goto_request = true;
                    } else if item_id == mi_new {
                        new_document = true;
                    } else if item_id == mi_open {
                        // Reuses the toolbar's file-chooser flow.
                        open_chooser = true;
                    } else if item_id == mi_open_recent {
                        recent_request = true;
                    } else if let Some(path) = recent_menu_paths.get(&item_id) {
                        load_file = Some(path.clone());
                    } else if item_id == mi_save {
                        save_file = true;
                    } else if item_id == mi_save_as {
                        save_as_chooser = true;
                    } else if item_id == mi_exit {
                        should_exit.set(true);
                    } else if item_id == mi_undo {
                        undo_request = true;
                    } else if item_id == mi_redo {
                        redo_request = true;
                    } else if item_id == mi_find {
                        find_request = true;
                    } else if item_id == mi_find_next {
                        find_request = true;
                        find_next_request = true;
                    } else if item_id == mi_replace_all {
                        replace_all_request = true;
                    } else if item_id == mi_copy {
                        copy_request = true;
                    } else if item_id == mi_paste {
                        paste_request = true;
                    }
                }
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        // Dirty guard: New and Open refuse to lose unsaved changes. A
        // response-capable confirmation dialog is the open library gap B-032;
        // until then the status line explains the refusal.
        let dirty = doc.borrow().is_dirty();

        if goto_request {
            let _ = ui.show(goto_window);
            let _ = ui.focus(goto_input);
        }
        if goto_execute {
            let line = ui
                .widget(goto_input)
                .and_then(|w| w.text.as_ref())
                .and_then(|s| s.parse::<usize>().ok());
            if let Some(offset) = line.and_then(|n| doc.borrow().line_offset(n)) {
                match ui.set_text_selection(text_area, offset, offset) {
                    Ok(()) => {
                        let _ = ui.hide(goto_window);
                        let _ = ui.focus(text_area);
                    }
                    Err(e) => {
                        let _ = ui.set_text(status_label, &format!("Cannot move caret: {e}"));
                    }
                }
            } else {
                let _ = ui.set_text(status_label, "Line number outside document");
            }
        }
        if let Some((token, confirmed)) = reload_answer {
            if let Some((pending, path)) = reload_confirmation.take() {
                if token == pending && confirmed && doc.borrow().path() == Some(path.as_path()) {
                    let outcome = doc.borrow_mut().reload(true);
                    match outcome {
                        Ok(true) => {
                            let _ = ui.set_text(text_area, doc.borrow().text());
                        }
                        Err(e) => {
                            let _ = ui.set_text(status_label, &format!("Reload failed: {e}"));
                        }
                        _ => {}
                    }
                } else if token != pending {
                    reload_confirmation = Some((pending, path));
                }
            }
        }
        if disk_poll.elapsed() >= std::time::Duration::from_secs(1) && reload_confirmation.is_none()
        {
            disk_poll = std::time::Instant::now();
            let changed = doc.borrow_mut().take_disk_change();
            if changed {
                if doc.borrow().is_dirty() {
                    if let Ok(token) = ui.show_confirm_dialog(
                        "File changed on disk",
                        "Discard local edits and reload the changed file?",
                    ) {
                        reload_confirmation = doc.borrow().path().map(|p| (token, p.to_owned()));
                    }
                } else {
                    let outcome = doc.borrow_mut().reload(false);
                    match outcome {
                        Ok(true) => {
                            let _ = ui.set_text(text_area, doc.borrow().text());
                        }
                        Err(e) => {
                            let _ = ui.set_text(status_label, &format!("Reload failed: {e}"));
                        }
                        _ => {}
                    }
                }
            }
        }
        if new_document {
            if dirty {
                let _ = ui.set_text(status_label, "Unsaved changes — save or Save As before New");
            } else {
                doc.borrow_mut().new_document();
                let _ = ui.set_text(text_area, "");
                let _ = ui.set_text(status_label, "New document");
            }
        }

        if open_chooser {
            if dirty {
                let _ = ui.set_text(
                    status_label,
                    "Unsaved changes — save or Save As before Open",
                );
            } else {
                let _ = ui.activate(open_btn);
            }
        }

        if save_as_chooser {
            let _ = ui.activate(save_as_btn);
        }

        if copy_request {
            let _ = ui.copy_to_clipboard(text_area);
            let _ = ui.set_text(status_label, "Copied");
        }

        if paste_request {
            let _ = ui.paste_from_clipboard(text_area);
            if let Some(text) = ui.widget(text_area).and_then(|spec| spec.text.clone()) {
                doc.borrow_mut().set_text(text);
                let _ = ui.set_text(status_label, "Pasted");
            }
        }

        // Undo/redo commit the current typing group first, so a burst of
        // keystrokes undoes as one step (APP-001, B-274).
        if undo_request {
            doc.borrow_mut().commit_edit();
            if doc.borrow_mut().undo() {
                let content = doc.borrow().text().to_owned();
                let _ = ui.set_text(text_area, &content);
                find_cursor = 0;
                let _ = ui.set_text(status_label, "Undo");
            } else {
                let _ = ui.set_text(status_label, "Nothing to undo");
            }
        }

        if redo_request {
            if doc.borrow_mut().redo() {
                let content = doc.borrow().text().to_owned();
                let _ = ui.set_text(text_area, &content);
                find_cursor = 0;
                let _ = ui.set_text(status_label, "Redo");
            } else {
                let _ = ui.set_text(status_label, "Nothing to redo");
            }
        }

        if find_request {
            let _ = ui.show(find_prompt.window);
        }

        if find_next_request {
            doc.borrow_mut().commit_edit();
            perform_find_next(
                &mut ui,
                &find_prompt,
                &doc.borrow(),
                &mut find_cursor,
                status_label,
            );
        }

        if replace_all_request {
            let needle = ui
                .widget(find_prompt.find)
                .and_then(|spec| spec.text.clone())
                .unwrap_or_default();
            let replacement = ui
                .widget(find_prompt.replace)
                .and_then(|spec| spec.text.clone())
                .unwrap_or_default();
            let case_sensitive = ui
                .widget(find_prompt.match_case)
                .and_then(|spec| spec.checked)
                .unwrap_or(true);
            let _ = ui.show(find_prompt.window);
            if needle.is_empty() {
                let _ = ui.set_text(find_prompt.status, "Enter text to find");
                let _ = ui.set_text(status_label, "Replace All: enter text to find");
            } else {
                doc.borrow_mut().commit_edit();
                let count = doc
                    .borrow_mut()
                    .replace_all(&needle, &replacement, case_sensitive);
                let content = doc.borrow().text().to_owned();
                let _ = ui.set_text(text_area, &content);
                find_cursor = 0;
                let message = if count == 0 {
                    format!("No match for \"{needle}\"")
                } else {
                    format!("Replaced {count} occurrence(s) of \"{needle}\"")
                };
                let _ = ui.set_text(status_label, &message);
                let _ = ui.set_text(find_prompt.status, &message);
            }
        }

        if close_find {
            let _ = ui.hide(find_prompt.window);
        }

        // Replace steps through the document from the current find cursor.
        if replace_next_request {
            let needle = ui
                .widget(find_prompt.find)
                .and_then(|spec| spec.text.clone())
                .unwrap_or_default();
            let replacement = ui
                .widget(find_prompt.replace)
                .and_then(|spec| spec.text.clone())
                .unwrap_or_default();
            let case_sensitive = ui
                .widget(find_prompt.match_case)
                .and_then(|spec| spec.checked)
                .unwrap_or(true);
            let _ = ui.show(find_prompt.window);
            if needle.is_empty() {
                let _ = ui.set_text(find_prompt.status, "Enter text to find");
                let _ = ui.set_text(status_label, "Replace: enter text to find");
            } else {
                doc.borrow_mut().commit_edit();
                match doc.borrow_mut().replace_next(
                    &needle,
                    &replacement,
                    find_cursor,
                    case_sensitive,
                ) {
                    Some(index) => {
                        let content = doc.borrow().text().to_owned();
                        let _ = ui.set_text(text_area, &content);
                        find_cursor = index + replacement.len();
                        let remaining = doc.borrow().match_count(&needle, case_sensitive);
                        let message = format!(
                            "Replaced \"{needle}\" at byte {index} — {remaining} remaining"
                        );
                        let _ = ui.set_text(status_label, &message);
                        let _ = ui.set_text(find_prompt.status, &message);
                    }
                    None => {
                        find_cursor = 0;
                        let message = format!("No match for \"{needle}\"");
                        let _ = ui.set_text(status_label, &message);
                        let _ = ui.set_text(find_prompt.status, &message);
                    }
                }
            }
        }

        if recent_request {
            refresh_recent_list(&mut ui, &recent_prompt, &recent);
            let _ = ui.show(recent_prompt.window);
        }

        if recent_clear_request {
            recent.clear();
            if let Some(store) = &recent_store {
                let _ = recent.save(store);
            }
            refresh_recent_list(&mut ui, &recent_prompt, &recent);
            refresh_recent_menu(
                &mut ui,
                recent_menu,
                status_label,
                &mut recent_menu_items,
                &mut recent_menu_paths,
                &recent,
            );
            let _ = ui.set_text(status_label, "Recent files cleared");
        }

        if recent_remove_request {
            match recent_selection.clone() {
                Some(path) => {
                    recent.remove(std::path::Path::new(&path));
                    if let Some(store) = &recent_store {
                        let _ = recent.save(store);
                    }
                    recent_selection = None;
                    refresh_recent_list(&mut ui, &recent_prompt, &recent);
                    refresh_recent_menu(
                        &mut ui,
                        recent_menu,
                        status_label,
                        &mut recent_menu_items,
                        &mut recent_menu_paths,
                        &recent,
                    );
                    let _ = ui.set_text(status_label, &format!("Removed {path} from recents"));
                }
                None => {
                    let _ = ui.set_text(recent_prompt.status, "Select a recent file first");
                }
            }
        }

        if recent_open_request {
            match recent_selection.clone() {
                Some(_) if dirty => {
                    // Same guard as Open: never silently drop unsaved changes.
                    let _ = ui.set_text(
                        recent_prompt.status,
                        "Unsaved changes — save or Save As before Open",
                    );
                    let _ = ui.set_text(
                        status_label,
                        "Unsaved changes — save or Save As before Open",
                    );
                }
                Some(path) => {
                    let _ = ui.hide(recent_prompt.window);
                    load_file = Some(path);
                }
                None => {
                    let _ = ui.set_text(recent_prompt.status, "Select a recent file first");
                }
            }
        }

        if close_recent {
            let _ = ui.hide(recent_prompt.window);
        }

        if let Some(path) = load_file {
            let result = doc.borrow_mut().open(std::path::Path::new(&path));
            match result {
                Ok(()) => {
                    let content = doc.borrow().text().to_owned();
                    let _ = ui.set_text(text_area, &content);
                    let _ = ui.set_text(status_label, &format!("Loaded {path}"));
                    find_cursor = 0;
                    recent_selection = None;
                    record_recent(
                        &mut ui,
                        &mut recent,
                        recent_store.as_deref(),
                        std::path::Path::new(&path),
                        status_label,
                    );
                    refresh_recent_menu(
                        &mut ui,
                        recent_menu,
                        status_label,
                        &mut recent_menu_items,
                        &mut recent_menu_paths,
                        &recent,
                    );
                }
                Err(err) => {
                    let _ = ui.set_text(status_label, &format!("Failed to open file: {err}"));
                }
            }
        }

        if let Some(path) = save_as_path {
            match doc.borrow_mut().save_as(std::path::Path::new(&path)) {
                Ok(saved) => {
                    let _ = ui.set_text(status_label, &format!("Saved to {}", saved.display()));
                    record_recent(
                        &mut ui,
                        &mut recent,
                        recent_store.as_deref(),
                        &saved,
                        status_label,
                    );
                    refresh_recent_menu(
                        &mut ui,
                        recent_menu,
                        status_label,
                        &mut recent_menu_items,
                        &mut recent_menu_paths,
                        &recent,
                    );
                }
                Err(err) => {
                    let _ = ui.set_text(status_label, &format!("Failed to save file: {err}"));
                }
            }
        }

        if save_file {
            if doc.borrow().path().is_none() {
                let _ = ui.activate(save_as_btn);
            } else {
                match doc.borrow_mut().save() {
                    Ok(Some(path)) => {
                        let _ = ui.set_text(status_label, &format!("Saved to {}", path.display()));
                        record_recent(
                            &mut ui,
                            &mut recent,
                            recent_store.as_deref(),
                            &path,
                            status_label,
                        );
                        refresh_recent_menu(
                            &mut ui,
                            recent_menu,
                            status_label,
                            &mut recent_menu_items,
                            &mut recent_menu_paths,
                            &recent,
                        );
                    }
                    Ok(None) => {
                        let _ = ui.activate(save_as_btn);
                    }
                    Err(err) => {
                        let _ = ui.set_text(status_label, &format!("Failed to save file: {err}"));
                    }
                }
            }
        }

        // Grey out history commands with nothing to do (shared menu API).
        let undo_enabled = doc.borrow().can_undo();
        let redo_enabled = doc.borrow().can_redo();
        if last_undo_enabled != Some(undo_enabled) {
            let _ = ui.set_menu_item_enabled(mi_undo, undo_enabled);
            if let Err(error) = ui.update_tool(
                toolbar,
                TOOL_UNDO,
                ToolUpdate::new().with_enabled(undo_enabled),
            ) {
                eprintln!("failed to update Undo toolbar tool: {error}");
            }
            last_undo_enabled = Some(undo_enabled);
        }
        if last_redo_enabled != Some(redo_enabled) {
            let _ = ui.set_menu_item_enabled(mi_redo, redo_enabled);
            if let Err(error) = ui.update_tool(
                toolbar,
                TOOL_REDO,
                ToolUpdate::new().with_enabled(redo_enabled),
            ) {
                eprintln!("failed to update Redo toolbar tool: {error}");
            }
            last_redo_enabled = Some(redo_enabled);
        }

        // Reflect the dirty state in the window title.
        let dirty = doc.borrow().is_dirty();
        if last_dirty != Some(dirty) {
            let title = if dirty {
                "Text Editor *".to_owned()
            } else {
                "Text Editor".to_owned()
            };
            let _ = ui.set_text(window_id, &title);
            last_dirty = Some(dirty);
        }

        if !should_exit.get() {
            std::thread::sleep(Duration::from_millis(16));
        }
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
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}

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

    #[test]
    fn toolbar_tools_use_stock_art_and_track_history_availability() {
        let items = text_editor_toolbar_items(false, false);
        let tools: Vec<_> = items.iter().filter_map(ToolbarItem::tool_spec).collect();
        let icons: Vec<_> = tools.iter().map(|tool| (tool.id, tool.icon)).collect();

        assert_eq!(
            icons,
            vec![
                (TOOL_NEW, Some(IconRole::New)),
                (TOOL_OPEN, Some(IconRole::Open)),
                (TOOL_SAVE, Some(IconRole::Save)),
                (TOOL_SAVE_AS, Some(IconRole::Save)),
                (TOOL_UNDO, Some(IconRole::Undo)),
                (TOOL_REDO, Some(IconRole::Redo)),
                (TOOL_FIND, Some(IconRole::Search)),
            ]
        );
        assert!(
            !tools
                .iter()
                .find(|tool| tool.id == TOOL_UNDO)
                .unwrap()
                .enabled
        );
        assert!(
            !tools
                .iter()
                .find(|tool| tool.id == TOOL_REDO)
                .unwrap()
                .enabled
        );

        let items = text_editor_toolbar_items(true, true);
        let tools: Vec<_> = items.iter().filter_map(ToolbarItem::tool_spec).collect();
        assert!(
            tools
                .iter()
                .find(|tool| tool.id == TOOL_UNDO)
                .unwrap()
                .enabled
        );
        assert!(
            tools
                .iter()
                .find(|tool| tool.id == TOOL_REDO)
                .unwrap()
                .enabled
        );
    }

    #[test]
    fn text_editor_registers_standard_menu_accelerators() {
        use native_gui::backend::mock::MockBackend;
        let mut ui = Ui::new(MockBackend::default());
        let menu_id = ui.create_menu().expect("create menu");
        let file_menu = ui.add_submenu(menu_id, "File").expect("file menu");
        let mi_new = ui
            .add_menu_item_with_shortcut(file_menu, "New", Some("Ctrl+N"))
            .expect("new");
        let mi_open = ui
            .add_menu_item_with_shortcut(file_menu, "Open", Some("Ctrl+O"))
            .expect("open");
        let mi_save = ui
            .add_menu_item_with_shortcut(file_menu, "Save", Some("Ctrl+S"))
            .expect("save");
        let mi_save_as = ui
            .add_menu_item_with_shortcut(file_menu, "Save As...", Some("Ctrl+Shift+S"))
            .expect("save as");
        let edit_menu = ui.add_submenu(menu_id, "Edit").expect("edit menu");
        let mi_find = ui
            .add_menu_item_with_shortcut(edit_menu, "Find...", Some("Ctrl+F"))
            .expect("find");
        let mi_goto = ui
            .add_menu_item_with_shortcut(edit_menu, "Go to line…", Some("Ctrl+G"))
            .expect("goto");

        assert_eq!(
            ui.backend().menu_shortcuts.get(&mi_new).map(String::as_str),
            Some("Ctrl+N")
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&mi_open)
                .map(String::as_str),
            Some("Ctrl+O")
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&mi_save)
                .map(String::as_str),
            Some("Ctrl+S")
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&mi_save_as)
                .map(String::as_str),
            Some("Ctrl+Shift+S")
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&mi_find)
                .map(String::as_str),
            Some("Ctrl+F")
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&mi_goto)
                .map(String::as_str),
            Some("Ctrl+G")
        );
    }

    #[test]
    fn update_tool_tracks_history_undo_enabled() {
        use native_gui::backend::mock::MockBackend;
        let mut ui = Ui::new(MockBackend::default());
        let toolbar = ui
            .create_with(WidgetKind::Toolbar, |spec| {
                spec.toolbar_items = text_editor_toolbar_items(false, false);
            })
            .expect("toolbar");

        let mut doc = text_editor_core::Document::new();
        assert!(!doc.can_undo());

        // Initial tool state: disabled
        let spec = ui.widget(toolbar).expect("widget spec");
        let tool = native_gui::toolbar::find_tool(&spec.toolbar_items, TOOL_UNDO).unwrap();
        assert!(!tool.enabled);

        // Edit text -> can_undo becomes true
        doc.set_text("Hello world".to_owned());
        assert!(doc.can_undo());

        // update_tool enables the tool
        ui.update_tool(
            toolbar,
            TOOL_UNDO,
            ToolUpdate::new().with_enabled(doc.can_undo()),
        )
        .expect("update tool");

        let spec = ui.widget(toolbar).expect("widget spec");
        let tool = native_gui::toolbar::find_tool(&spec.toolbar_items, TOOL_UNDO).unwrap();
        assert!(tool.enabled);
    }

    #[test]
    fn save_on_untitled_document_activates_save_as_chooser() {
        use native_gui::backend::mock::MockBackend;
        let mut ui = Ui::new(MockBackend::default());
        let save_as_btn = ui
            .create(WidgetKind::FileChooserDialog, Some("Save As..."))
            .expect("save as btn");
        ui.set_file_chooser_mode(save_as_btn, FileChooserMode::SaveFile)
            .expect("save mode");

        let mut doc = text_editor_core::Document::new();
        doc.set_text("Draft content".to_owned());
        assert!(doc.path().is_none());

        // Emulate save on untitled: doc.save() is Ok(None), so activate Save As chooser
        let activated_save_as = match doc.save() {
            Ok(Some(_)) => false,
            Ok(None) => ui.activate(save_as_btn).is_ok(),
            Err(_) => false,
        };
        assert!(activated_save_as);
        assert_eq!(
            ui.backend().events,
            vec![UiEvent::Clicked {
                widget_id: save_as_btn
            }]
        );
    }
}
