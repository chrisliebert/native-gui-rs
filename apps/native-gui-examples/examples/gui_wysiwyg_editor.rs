//! Native entry point for the WYSIWYG visual designer (backlog B-029/B-059).
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. First-cut editor shell on the existing library APIs:
//! menu bar (File/Edit/View), undo/redo toolbar, grouped widget palette,
//! widget tree, status bar, and a live preview window built from the same
//! `DesignDocument`. The preview opens with the full-build oracle and then
//! auto-refreshes from applied-command deltas as diffed `set_*` operations
//! (PLAN-004 / B-295). The center pane is a retained Canvas scene projected
//! from the document and accepts palette placement and node selection clicks.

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
use std::path::PathBuf;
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
use native_gui::{
    CanvasPrimitive, CanvasRect, CanvasScene, Color, ColorDialogData, ContainerDirection,
    FileChooserMode, IconRole, MenuItemId, Rgba, ToolId, ToolSpec, ToolUpdate, ToolbarItem, Ui,
    UiEvent, WidgetId, WidgetKind,
};

/// Stable editor tool ids (NPC-008e, B-394): application-owned values shared
/// by the toolbar, the event loop, and the locale switch.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_UNDO: ToolId = ToolId(1);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_REDO: ToolId = ToolId(2);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_OPEN: ToolId = ToolId(3);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_NEW_TAB: ToolId = ToolId(4);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_CLOSE_TAB: ToolId = ToolId(5);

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
#[path = "common/design_export/mod.rs"]
mod design_export;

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
fn showcase_wysiwyg_app() -> showcase_editors::WysiwygApp {
    showcase_editors::WysiwygApp {
        workspace: native_gui_builder::wysiwyg::workspace::Workspace::new(
            native_gui_builder::wysiwyg::workspace::RecentDesigns::load(std::path::PathBuf::new()),
        ),
        window: WidgetId(0),
        toolbar: WidgetId(0),
        tab_strip: WidgetId(0),
        palette: WidgetId(0),
        tree_list: WidgetId(0),
        recents_list: WidgetId(0),
        canvas: WidgetId(0),
        inspector: WidgetId(0),
        inspector_input: WidgetId(0),
        inspector_apply: WidgetId(0),
        inspector_toggle: WidgetId(0),
        status: WidgetId(0),
        editor_widgets: None,
        mi_undo: MenuItemId(0),
        mi_redo: MenuItemId(0),
        mi_new: MenuItemId(0),
        mi_open: MenuItemId(0),
        mi_save: MenuItemId(0),
        mi_close_tab: MenuItemId(0),
        mi_preview: MenuItemId(0),
        mi_tutorial: MenuItemId(0),
        template_items: Vec::new(),
        tab_pages: Vec::new(),
        armed_kind: None,
        tutorial_step: 0,
        localizer: native_gui_builder::wysiwyg::strings::localizer(),
        should_exit: false,
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
impl<B: native_gui::Backend> native_gui::app::App<B> for showcase_editors::WysiwygApp {
    fn build(&mut self, ui: &mut Ui<B>) -> native_gui::GuiResult<WidgetId> {
        let built = Self::build(ui, Some(showcase_editors::sample_wysiwyg_document()))?;
        *self = built;
        Ok(self.window)
    }

    fn update(
        &mut self,
        ui: &mut Ui<B>,
        event: UiEvent,
    ) -> native_gui::GuiResult<native_gui::app::AppFlow> {
        self.handle_event(ui, event)?;
        if self.should_exit {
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
    let tour = showcase_editors::wysiwyg_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return;
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        let _ = platform_backend::run_app(
            "NativeGuiRsWysiwyg",
            "WYSIWYG Visual Designer",
            showcase::Showcased::from_env(showcase_wysiwyg_app(), tour),
        );
        return;
    }

    use native_gui::i18n::{Locale, Localizer};
    use native_gui_builder::wysiwyg::commands::{PropField, PropValue};
    use native_gui_builder::wysiwyg::document::Rgb;
    use native_gui_builder::wysiwyg::document::{
        validate_structure, DesignDocument, LayoutProps, NodeId,
    };
    use native_gui_builder::wysiwyg::interaction::{Alignment, Axis};
    use native_gui_builder::wysiwyg::journal;
    use native_gui_builder::wysiwyg::preview::PreviewSession;
    use native_gui_builder::wysiwyg::shell::{EditorShell, ShellNotice};
    use native_gui_builder::wysiwyg::strings::{self, keys, LocaleStore};
    use native_gui_builder::wysiwyg::templates;
    use native_gui_builder::wysiwyg::workspace::{RecentDesigns, Workspace};

    let backend = platform_backend::make_backend("NativeGuiRsWysiwyg").expect("create backend");
    let mut ui = Ui::new(backend);

    // --- Localization and stores (PLAN-010 / B-301) ---------------------
    // Every user-facing string comes from the shared i18n catalog (B-184);
    // the locale choice persists under app-data, never CWD-relative.
    let app_data_root = ui.app_data_dir().unwrap_or_else(|_| std::env::temp_dir());
    let design_file = app_data_root
        .join("native-gui")
        .join("wysiwyg-editor")
        .join("design.native-gui-design.json");
    let mut localizer = strings::localizer();
    let mut locale_store = LocaleStore::load(LocaleStore::store_path(&app_data_root));
    if let Some(tag) = locale_store.locale() {
        localizer.set_locale(Locale::parse(tag));
    }

    // --- Shell widgets -------------------------------------------------
    let window = ui
        .create(WidgetKind::Window, Some(&localizer.tr(keys::WINDOW_TITLE)))
        .expect("create window");
    let column = ui
        .create(WidgetKind::Container, None)
        .expect("create column");
    ui.set_container_direction(column, ContainerDirection::Vertical)
        .expect("column direction");

    // NPC-008e toolbar adoption (B-394): undo/redo/open/new-tab/close-tab are
    // a real `WidgetKind::Toolbar` with stable tool ids. Undo, redo, and open
    // carry art-provider icons (ARTPROV-UI-003); the tab tools use the
    // New/Close roles (B-787) so every tool shows native art. The native file
    // chooser stays a widget of its own (the toolbar model carries tools and
    // separators, not embedded controls): it is hidden and driven
    // programmatically by the Open tool and the File menu, keeping its
    // `SelectionChanged` result path.
    let icon_tool = |id: ToolId, label: String, role: IconRole| {
        ToolbarItem::Tool(ToolSpec::new(id, label).with_icon(role))
    };
    let toolbar_items = vec![
        icon_tool(
            TOOL_NEW_TAB,
            localizer.tr(keys::MENU_NEW_TAB),
            IconRole::New,
        ),
        icon_tool(TOOL_OPEN, localizer.tr(keys::BTN_OPEN), IconRole::Open),
        icon_tool(
            TOOL_CLOSE_TAB,
            localizer.tr(keys::MENU_CLOSE_TAB),
            IconRole::Close,
        ),
        ToolbarItem::Separator,
        icon_tool(TOOL_UNDO, localizer.tr(keys::BTN_UNDO), IconRole::Undo),
        icon_tool(TOOL_REDO, localizer.tr(keys::BTN_REDO), IconRole::Redo),
    ];
    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.toolbar_items = toolbar_items;
        })
        .expect("create toolbar");
    let open_button = ui
        .create(
            WidgetKind::FileChooserDialog,
            Some(&localizer.tr(keys::BTN_OPEN)),
        )
        .expect("open chooser");
    let rust_export_folder = ui
        .create(
            WidgetKind::FileChooserDialog,
            Some("Choose Rust export folder"),
        )
        .expect("create Rust export folder chooser");
    ui.set_file_chooser_mode(rust_export_folder, FileChooserMode::PickFolder)
        .expect("configure Rust export folder chooser");
    let project_export_folder = ui
        .create(
            WidgetKind::FileChooserDialog,
            Some("Choose project export parent folder"),
        )
        .expect("create project export folder chooser");
    ui.set_file_chooser_mode(project_export_folder, FileChooserMode::PickFolder)
        .expect("configure project export folder chooser");
    // Tab strip (PLAN-005): placeholder pages keep the native tab items
    // visible (B-349: labels follow attached pages in attach order).
    let tab_strip = ui.create(WidgetKind::Tabs, None).expect("create tab strip");

    let split = ui
        .create_with(WidgetKind::SplitPane, |spec| {
            spec.split_ratio = Some(native_gui_builder::wysiwyg::layout::SPLIT_RATIO);
        })
        .expect("create split");
    let left_col = ui
        .create(WidgetKind::Container, None)
        .expect("create left column");
    ui.set_container_direction(left_col, ContainerDirection::Vertical)
        .expect("left column direction");
    let palette = ui
        .create(WidgetKind::DataList, None)
        .expect("create palette");
    ui.set_accessible_name(palette, "Widget palette")
        .expect("name palette");
    let tree_list = ui
        .create(WidgetKind::DataList, None)
        .expect("create widget tree");
    ui.set_accessible_name(tree_list, "Widget tree")
        .expect("name tree_list");
    let recents_list = ui
        .create(WidgetKind::DataList, None)
        .expect("create recent designs list");
    ui.set_accessible_name(recents_list, "Recent documents")
        .expect("name recents_list");

    let center = ui
        .create(WidgetKind::Container, None)
        .expect("create center");
    ui.set_container_direction(center, ContainerDirection::Vertical)
        .expect("center direction");
    let canvas_viewport = ui
        .create(WidgetKind::Container, None)
        .expect("create canvas viewport");
    let canvas = ui.create(WidgetKind::Canvas, None).expect("create canvas");

    let inspector = ui
        .create(
            WidgetKind::Label,
            Some(&localizer.tr(keys::PANEL_INSPECTOR_EMPTY)),
        )
        .expect("create inspector");
    // Real inspector (B-411): a text field plus Apply/Toggle buttons routed
    // through the shared shell, instead of a read-only summary label.
    let inspector_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("create inspector input");
    let inspector_apply = ui
        .create(
            WidgetKind::Button,
            Some(&localizer.tr(keys::BTN_APPLY_TEXT)),
        )
        .expect("create inspector apply");
    let inspector_toggle = ui
        .create(
            WidgetKind::Button,
            Some(&localizer.tr(keys::BTN_TOGGLE_CHECKED)),
        )
        .expect("create inspector toggle");
    let inspector_actions = ui
        .create(WidgetKind::Container, None)
        .expect("inspector actions");
    let _ = ui.set_container_direction(inspector_actions, ContainerDirection::Horizontal);
    let color_picker = ui
        .create(WidgetKind::ColorDialog, Some("Pick background color…"))
        .ok();
    let color_control = color_picker.unwrap_or_else(|| {
        let button = ui
            .create(WidgetKind::Button, Some("Color picker unavailable"))
            .expect("color fallback");
        let _ = ui.set_enabled(button, false);
        button
    });
    let _ = ui.set_size(inspector_toggle, 210, 28);
    let _ = ui.set_size(color_control, 220, 28);
    // Apply shares the action row (B-1561) so the canvas keeps the height.
    let _ = ui.attach(inspector_actions, inspector_apply);
    let _ = ui.attach(inspector_actions, inspector_toggle);
    let _ = ui.attach(inspector_actions, color_control);
    let _ = ui.set_focusable(canvas, true);
    let status = ui
        .create(WidgetKind::Label, Some(&localizer.tr(keys::STATUS_READY)))
        .expect("create status");

    ui.attach(window, column).expect("attach column");
    ui.attach(column, toolbar).expect("attach toolbar");
    ui.attach(column, open_button).expect("attach open chooser");
    ui.hide(open_button).expect("hide the programmatic chooser");
    ui.attach(column, rust_export_folder)
        .expect("attach Rust export folder chooser");
    ui.hide(rust_export_folder)
        .expect("hide Rust export folder chooser");
    ui.attach(column, project_export_folder)
        .expect("attach project export folder chooser");
    ui.hide(project_export_folder)
        .expect("hide project export folder chooser");
    ui.attach(column, tab_strip).expect("attach tab strip");
    ui.attach(column, split).expect("attach split");
    ui.attach(split, left_col).expect("attach left column");
    ui.attach(left_col, palette).expect("attach palette");
    ui.attach(left_col, tree_list).expect("attach widget tree");
    ui.attach(left_col, recents_list).expect("attach recents");
    ui.attach(split, center).expect("attach center");
    ui.attach(center, canvas_viewport)
        .expect("attach canvas viewport");
    ui.attach(canvas_viewport, canvas).expect("attach canvas");
    ui.attach(center, inspector).expect("attach inspector");
    ui.attach(center, inspector_input)
        .expect("attach inspector input");
    ui.attach(center, inspector_actions)
        .expect("attach inspector toggle");
    let mut assistant = native_gui_builder::wysiwyg::ai_chat_ui::AssistantUi::new(
        &mut ui,
        column,
        native_gui_builder::wysiwyg::ai_chat::ChatSettings::store_path(&app_data_root),
    )
    .expect("create local assistant");

    ui.attach(column, status).expect("attach status");

    ui.set_layout_root(window).expect("register layout root");
    ui.set_size(window, 960, 600).expect("set size");

    let (mut editor_width, mut editor_height) = (960, 600);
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
        toggle_row: [
            Some(inspector_apply),
            Some(inspector_toggle),
            Some(color_control),
        ],
        status,
    };
    native_gui_builder::wysiwyg::layout::apply_editor_layout_with_chat(
        &mut ui,
        editor_widgets,
        editor_width,
        editor_height,
        assistant.panel_layout(),
    )
    .expect("lay out editor");

    // --- Menu bar ------------------------------------------------------
    #[derive(Clone, Copy)]
    enum Power {
        Cut,
        Copy,
        Paste,
        Duplicate,
        Delete,
        Clear,
        Cycle(bool),
        FocusText,
        Align(Alignment),
        Distribute(Axis),
        Reorder(bool),
        Zoom(f32),
        Nudge((i32, i32), bool, bool),
    }
    let menu = ui.create_menu().expect("create menu");
    let file = ui
        .add_submenu(menu, &localizer.tr(keys::MENU_FILE))
        .expect("add File");
    let mi_new = ui
        .add_menu_item(file, &localizer.tr(keys::MENU_NEW_TAB))
        .expect("add New Tab");
    let mi_open = ui
        .add_menu_item(file, &localizer.tr(keys::MENU_OPEN))
        .expect("add Open");
    let mi_save = ui
        .add_menu_item(file, &localizer.tr(keys::MENU_SAVE))
        .expect("add Save");
    let mi_export_rust = ui
        .add_menu_item(file, "Export Rust source…")
        .expect("add Export Rust");
    let mi_export_project = ui
        .add_menu_item(file, "Export runnable project…")
        .expect("add Export project");
    let mi_close_tab = ui
        .add_menu_item(file, &localizer.tr(keys::MENU_CLOSE_TAB))
        .expect("add Close Tab");
    let templates_menu = ui
        .add_submenu(file, &localizer.tr(keys::MENU_TEMPLATES))
        .expect("add template gallery");
    let mut template_items = Vec::new();
    for template in native_gui_builder::wysiwyg::templates::templates() {
        template_items.push(
            ui.add_menu_item(templates_menu, template.name)
                .expect("add template entry"),
        );
    }
    let mi_exit = ui
        .add_menu_item(file, &localizer.tr(keys::MENU_EXIT))
        .expect("add Exit");
    let edit = ui
        .add_submenu(menu, &localizer.tr(keys::MENU_EDIT))
        .expect("add Edit");
    let mi_undo = ui
        .add_menu_item(edit, &localizer.tr(keys::MENU_UNDO))
        .expect("add Undo");
    let mi_redo = ui
        .add_menu_item(edit, &localizer.tr(keys::MENU_REDO))
        .expect("add Redo");
    let mi_preferences =
        native_gui_builder::wysiwyg::ai_chat_ui::AssistantUi::add_preferences_menu(&mut ui, edit)
            .expect("add Preferences");
    let mut power_items = Vec::new();
    for (label, action) in [
        ("Cut (Ctrl+X)", Power::Cut),
        ("Copy (Ctrl+C)", Power::Copy),
        ("Paste (Ctrl+V)", Power::Paste),
        ("Duplicate (Ctrl+D)", Power::Duplicate),
        ("Delete (Delete / Backspace)", Power::Delete),
        (
            "Nudge right (Arrow; Shift = 8 px)",
            Power::Nudge((1, 0), false, false),
        ),
        (
            "Grow width (Ctrl+Arrow = resize)",
            Power::Nudge((1, 0), false, true),
        ),
        ("Edit text (F2)", Power::FocusText),
        ("Bring to front (Ctrl+])", Power::Reorder(true)),
        ("Send to back (Ctrl+[)", Power::Reorder(false)),
    ] {
        power_items.push((
            ui.add_menu_item(edit, label).expect("power edit menu"),
            action,
        ));
    }
    let arrange = ui
        .add_submenu(edit, "Arrange selection")
        .expect("arrange menu");
    for (label, action) in [
        ("Align left", Power::Align(Alignment::Left)),
        ("Align right", Power::Align(Alignment::Right)),
        ("Align top", Power::Align(Alignment::Top)),
        ("Align bottom", Power::Align(Alignment::Bottom)),
        (
            "Align horizontal centers",
            Power::Align(Alignment::HorizontalCenter),
        ),
        (
            "Align vertical centers",
            Power::Align(Alignment::VerticalCenter),
        ),
        (
            "Distribute horizontally",
            Power::Distribute(Axis::Horizontal),
        ),
        ("Distribute vertically", Power::Distribute(Axis::Vertical)),
    ] {
        power_items.push((
            ui.add_menu_item(arrange, label).expect("arrange item"),
            action,
        ));
    }
    let view = ui
        .add_submenu(menu, &localizer.tr(keys::MENU_VIEW))
        .expect("add View");
    let mi_preview = ui
        .add_menu_item(view, &localizer.tr(keys::MENU_PREVIEW))
        .expect("add Run Preview");
    let mi_tutorial = ui
        .add_menu_item(view, &localizer.tr(keys::MENU_TUTORIAL))
        .expect("add tutorial tip");
    for (label, action) in [
        ("Zoom in (Ctrl+=)", Power::Zoom(1.25)),
        ("Zoom out (Ctrl+-)", Power::Zoom(0.8)),
        ("Actual size (Ctrl+0)", Power::Zoom(0.0)),
    ] {
        power_items.push((ui.add_menu_item(view, label).expect("zoom item"), action));
    }
    let language_menu = ui
        .add_submenu(view, &localizer.tr(keys::MENU_LANGUAGE))
        .expect("add language menu");
    let mut locale_items = Vec::new();
    for (_, endonym) in native_gui_builder::wysiwyg::strings::SHIPPED_LOCALES {
        locale_items.push(
            ui.add_menu_item(language_menu, endonym)
                .expect("add locale entry"),
        );
    }
    ui.attach_menu_to_window(window, menu).expect("attach menu");
    // B-878: the menu bar lives in the window's non-client frame, so it must
    // exist before the content size is applied. Sizing first expands the frame
    // for a menu-less window; adding the menu then shrinks the client area
    // below the layout computed for `editor_height`, clipping the bottom
    // bar (Apply/Toggle) and letting the status overlap it. Re-applying the
    // size now that the menu is attached grows the frame so the client area is
    // exactly `editor_width` × `editor_height` again.
    ui.set_size(window, editor_width, editor_height)
        .expect("re-apply size for menu frame");

    ui.show(window).expect("show window");

    // --- Editor state ----------------------------------------------------
    // One shared shell per document drives the native editor and the headless
    // walkthrough (B-411); the workspace owns the tabs, their per-document
    // undo/selection state, and the persisted recent-designs list (PLAN-005).
    // Both stores resolve their paths from the app-data root above.
    let mut workspace = Workspace::new(RecentDesigns::load(RecentDesigns::store_path(
        &app_data_root,
    )));
    if let Some(template_doc) = native_gui_builder::wysiwyg::templates::build(0) {
        workspace.active_shell_mut().open_unsaved(template_doc);
        // Pre-select the starter template's first child widget (Label #2) so the
        // inspector panel, text property input, and Apply button are immediately active (B-1394, B-1413).
        if let Some(first_child) = workspace
            .active_shell()
            .doc
            .nodes
            .iter()
            .find(|n| n.parent.is_some())
        {
            workspace.active_shell_mut().selected = vec![first_child.id];
        }
    }
    let mut preview_windows: Vec<WidgetId> = Vec::new();
    let mut preview_session: Option<PreviewSession> = None;
    let mut inspector_draft = String::new();
    let mut shift_pressed = false;
    let mut inspector_selection = Vec::new();
    let mut inspector_focused = false;
    let mut tab_pages: Vec<WidgetId> = Vec::new();
    let mut tutorial_step = 0usize;

    // Palette: the coverage ledger (B-297) is the source of truth for which
    // kinds are placeable and in what order, so the shell and the checked-in
    // ledger cannot drift.
    let palette_kinds: Vec<WidgetKind> = native_gui_builder::wysiwyg::coverage::palette_kinds();
    let palette_labels: Vec<String> = palette_kinds
        .iter()
        .map(|kind| format!("{kind:?}"))
        .collect();
    ui.set_data_list_items(palette, &palette_labels)
        .expect("seed palette");

    // --- Autosave journal and crash recovery (PLAN-003 / B-294) ---------
    // One journal holds the most recently active document; switching tabs
    // flushes the outgoing document first.
    let journal_file = design_file.with_file_name(journal::JOURNAL_FILE_NAME);
    workspace.enable_autosave(journal_file.clone(), journal::DEFAULT_DEBOUNCE_MS);
    let mut recovery = match journal::inspect(&journal_file) {
        journal::Inspect::Recovered(found) => Some(found),
        journal::Inspect::RefusedNewer(version) => {
            // Leave the newer journal untouched for the build that wrote it.
            let message = strings::render(
                &mut localizer,
                keys::STATUS_IGNORED_JOURNAL,
                &[("version", &version.to_string())],
            );
            let _ = ui.set_text(status, &message);
            None
        }
        journal::Inspect::Missing => None,
    };
    let mut recovery_window: Option<WidgetId> = None;
    let mut recovery_buttons: Option<(WidgetId, WidgetId, WidgetId)> = None;
    if recovery.is_none() {
        // B-1152: Start the initial tab from the first-party dialog form template and select
        // a representative control so screenshots and fresh launches show populated UI controls,
        // widget tree hierarchy, inspector properties, and canvas graphics rather than an empty designer.
        if let Some(doc) = templates::build(0) {
            workspace.active_shell_mut().open_unsaved(doc);
            if let Some(first_child) = workspace
                .active_shell()
                .doc
                .nodes
                .iter()
                .find(|n| n.parent.is_some() && n.kind != WidgetKind::Separator)
                .map(|n| n.id)
            {
                workspace.active_shell_mut().select(Some(first_child));
            }
        }
    } else if let Some(found) = &recovery {
        let prompt_window = ui
            .create(
                WidgetKind::Window,
                Some(&localizer.tr(keys::RECOVERY_TITLE)),
            )
            .expect("create recovery window");
        ui.set_size(prompt_window, 520, 160)
            .expect("set recovery window size");
        let prompt_col = ui
            .create(WidgetKind::Container, None)
            .expect("create recovery column");
        ui.set_container_direction(prompt_col, ContainerDirection::Vertical)
            .expect("recovery column direction");
        ui.set_container_padding(prompt_col, 16)
            .expect("recovery column padding");
        ui.set_container_gap(prompt_col, 12)
            .expect("recovery column gap");
        let origin = found
            .snapshot
            .design_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| localizer.tr(keys::RECOVERY_NEVER_SAVED));
        let edits = localizer.trn(keys::RECOVERY_EDITS, found.snapshot.checkpoint as i64);
        let mut summary = strings::render(
            &mut localizer,
            keys::RECOVERY_SUMMARY,
            &[("edits", &edits), ("origin", &origin)],
        );
        if found.from_backup {
            summary.push('\n');
            summary.push_str(&localizer.tr(keys::RECOVERY_BACKUP));
        }
        let prompt_label = ui
            .create(WidgetKind::Label, Some(&summary))
            .expect("create recovery label");
        let prompt_row = ui
            .create(WidgetKind::Container, None)
            .expect("create recovery row");
        ui.set_container_direction(prompt_row, ContainerDirection::Horizontal)
            .expect("recovery row direction");
        ui.set_container_gap(prompt_row, 10)
            .expect("recovery row gap");
        let recover_btn = ui
            .create(
                WidgetKind::Button,
                Some(&localizer.tr(keys::RECOVERY_RECOVER)),
            )
            .expect("create recover button");
        let discard_btn = ui
            .create(
                WidgetKind::Button,
                Some(&localizer.tr(keys::RECOVERY_DISCARD)),
            )
            .expect("create discard button");
        let later_btn = ui
            .create(
                WidgetKind::Button,
                Some(&localizer.tr(keys::RECOVERY_LATER)),
            )
            .expect("create later button");
        ui.set_size(recover_btn, 140, 32)
            .expect("recover button size");
        ui.set_size(discard_btn, 140, 32)
            .expect("discard button size");
        ui.set_size(later_btn, 120, 32).expect("later button size");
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
        ui.compute_layout(prompt_window, 520.0, 160.0)
            .expect("compute recovery window layout");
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
        ui: &mut Ui<impl native_gui::Backend>,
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

    fn inspector_text(
        localizer: &mut Localizer,
        doc: &DesignDocument,
        selected: Option<NodeId>,
    ) -> String {
        let Some(id) = selected else {
            return localizer.tr(keys::PANEL_INSPECTOR_EMPTY);
        };
        let Some(node) = doc.find_node(id) else {
            return localizer.tr(keys::PANEL_INSPECTOR_EMPTY);
        };
        let geometry = match &node.layout {
            LayoutProps::Absolute {
                x,
                y,
                width,
                height,
            } => format!("x={x}, y={y} · {width}×{height} px"),
            LayoutProps::Flow { .. } => localizer.tr(keys::INSPECTOR_FLOW),
        };
        let text = node
            .props
            .text
            .as_deref()
            .map(|text| format!(" \"{text}\""))
            .unwrap_or_default();
        let parent = match node.parent {
            Some(parent) => format!("Parent: #{}", parent.0),
            None => localizer.tr(keys::INSPECTOR_ROOT),
        };
        let heading = format!("Node #{}", node.id.0);
        let kind = format!("{:?}", node.kind);
        format!("{heading} ({kind}) · {parent}\n{geometry}{text}")
    }

    fn notice_text(localizer: &mut Localizer, notice: &ShellNotice) -> String {
        fn render_id(localizer: &mut Localizer, key: &str, id: NodeId) -> String {
            strings::render(localizer, key, &[("id", &id.0.to_string())])
        }
        match notice {
            ShellNotice::Placed(id) => render_id(localizer, keys::NOTICE_PLACED, *id),
            ShellNotice::Selected(Some(id)) => render_id(localizer, keys::NOTICE_SELECTED, *id),
            ShellNotice::Selected(None) => localizer.tr(keys::NOTICE_SELECTION_CLEARED),
            ShellNotice::Moved(id) => render_id(localizer, keys::NOTICE_MOVED, *id),
            ShellNotice::Resized(id) => render_id(localizer, keys::NOTICE_RESIZED, *id),
            ShellNotice::Undone => localizer.tr(keys::STATUS_UNDO),
            ShellNotice::Redone => localizer.tr(keys::STATUS_REDO),
            ShellNotice::PropEdited(id) => render_id(localizer, keys::NOTICE_EDITED, *id),
            ShellNotice::Loaded => localizer.tr(keys::NOTICE_LOADED),
            ShellNotice::Recovered => localizer.tr(keys::NOTICE_RECOVERED),
            ShellNotice::Reset => localizer.tr(keys::NOTICE_RESET),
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

    /// Opens (or reopens) the live preview with the full-build path — the
    /// fallback oracle the diffed refresh was validated against (PLAN-004).
    fn open_preview(
        ui: &mut Ui<impl native_gui::Backend>,
        shell: &mut EditorShell,
        session: &mut Option<PreviewSession>,
        preview_windows: &mut Vec<WidgetId>,
        localizer: &mut Localizer,
    ) -> String {
        // The full build already reflects every command applied so far.
        let _ = shell.take_preview_batch();
        match PreviewSession::open(ui, &shell.doc) {
            Ok(opened) => {
                if let Some(window) = opened.window_widget(&shell.doc) {
                    preview_windows.push(window);
                }
                *session = Some(opened);
                localizer.tr(keys::STATUS_PREVIEW_OPENED)
            }
            Err(err) => {
                *session = None;
                strings::render(
                    localizer,
                    keys::STATUS_PREVIEW_FAILED,
                    &[("error", &err.to_string())],
                )
            }
        }
    }

    /// One preview sync step (PLAN-004 / B-295): an open preview applies the
    /// coalesced applied-command batch as diffed `set_*` operations; a
    /// replaced document tears the stale preview down and runs the full
    /// build again. Returns the status line to show, when there is one.
    fn sync_preview(
        ui: &mut Ui<impl native_gui::Backend>,
        shell: &mut EditorShell,
        session: &mut Option<PreviewSession>,
        preview_windows: &mut Vec<WidgetId>,
        localizer: &mut Localizer,
    ) -> Option<String> {
        let batch = shell.take_preview_batch();
        if batch.is_empty() || session.is_none() {
            // Nothing pending, or no preview open: the next open runs the
            // full build anyway, so the log is simply dropped.
            return None;
        }
        if batch.rebuild {
            // New / Open / Recover replaced the document: the stale window
            // goes away and the full-build oracle runs again.
            let stale = session
                .as_ref()
                .and_then(|current| current.window_widget(&shell.doc));
            if let Some(window) = stale {
                let _ = ui.remove(window);
                preview_windows.retain(|id| *id != window);
            }
            *session = None;
            return Some(open_preview(ui, shell, session, preview_windows, localizer));
        }
        let current = session.as_mut().expect("checked above");
        match current.refresh(ui, &shell.doc, &batch.commands) {
            Ok(ops) if ops.is_empty() => None,
            Ok(ops) => Some(localizer.trn(keys::STATUS_PREVIEW_REFRESHED, ops.len() as i64)),
            Err(err) => {
                *session = None;
                Some(strings::render(
                    localizer,
                    keys::STATUS_PREVIEW_FAILED,
                    &[("error", &err.to_string())],
                ))
            }
        }
    }

    /// Refreshes the tab strip and the recent-designs list from the workspace
    /// (PLAN-005): one placeholder page per document keeps the native tab
    /// items visible (B-349: labels follow attached pages in attach order).
    fn refresh_workspace_shell(
        ui: &mut Ui<impl native_gui::Backend>,
        workspace: &Workspace,
        tab_strip: WidgetId,
        tab_pages: &mut Vec<WidgetId>,
        recents_list: WidgetId,
        empty_recents: &str,
    ) {
        while tab_pages.len() < workspace.len() {
            let page = ui
                .create(WidgetKind::Container, None)
                .expect("tab page creates");
            // Keep placeholder pages collapsed so GTK's GtkNotebook measures
            // only the tab bar height rather than an empty scrolled page.
            ui.set_container_scroll(page, false, false)
                .expect("tab page disables scroll");
            ui.set_size(page, 1, 1).expect("tab page collapses height");
            ui.attach(tab_strip, page).expect("tab page attaches");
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
            rows.push(empty_recents.to_owned());
        }
        let _ = ui.set_data_list_items(recents_list, &rows);
    }

    enum Action {
        Undo,
        Redo,
        Arm(usize),
        TreeSelect(usize),
        PointerDown((i32, i32), bool),
        Power(Power),
        Background(Rgb),
        PointerMove((i32, i32)),
        PointerUp((i32, i32)),
        DraftChanged(String),
        ApplyInspectorText(Option<String>),
        ToggleInspectorChecked,
        OpenChooser,
        Load(PathBuf),
        ChooseExportFolder(design_export::ExportKind),
        ExportFolderSelected {
            kind: design_export::ExportKind,
            path: PathBuf,
        },
        WriteExport(design_export::ExportPreview),
        Save,
        New,
        Exit,
        ExitNow,
        RecoverJournal,
        DiscardJournal,
        LaterJournal,
        DialogResponse {
            token: u64,
            confirmed: bool,
        },
        RunPreview,
        PreviewWindowClosed,
        SelectTab(usize),
        CloseTab,
        CloseTabNow(usize),
        OpenRecent(usize),
        NewFromTemplate(usize),
        TutorialTip,
        SetLocale(usize),
        WindowResized {
            width: i32,
            height: i32,
        },
    }

    rebuild_tree(&mut ui, tree_list, &workspace.active_shell().doc);
    let empty_recents = localizer.tr(keys::PANEL_RECENTS_EMPTY);
    refresh_workspace_shell(
        &mut ui,
        &workspace,
        tab_strip,
        &mut tab_pages,
        recents_list,
        &empty_recents,
    );
    native_gui_builder::wysiwyg::layout::apply_editor_layout_with_chat(
        &mut ui,
        editor_widgets,
        editor_width,
        editor_height,
        assistant.panel_layout(),
    )
    .expect("lay out initial document");
    ui.set_canvas_scene(canvas, &workspace.active_shell().scene())
        .expect("seed canvas scene");
    let initial_inspector_body = inspector_text(
        &mut localizer,
        &workspace.active_shell().doc,
        workspace.active_shell().primary(),
    );
    let _ = ui.set_text(inspector, &initial_inspector_body);
    let startup_shell = workspace.active_shell();
    for (control, field) in [
        (inspector_input, PropField::Text),
        (inspector_apply, PropField::Text),
        (inspector_toggle, PropField::Checked),
        (color_control, PropField::BackgroundColor),
    ] {
        let common = startup_shell.common_field(field);
        let _ = ui.set_visible(control, common);
        let _ = ui.set_enabled(
            control,
            common && (control != color_control || color_picker.is_some()),
        );
    }
    if let Some(selected_id) = startup_shell.primary() {
        if let Some(node) = startup_shell.doc.find_node(selected_id) {
            if let Some(text) = &node.props.text {
                let _ = ui.set_text(inspector_input, text);
            }
        }
        if let Some(row_index) = startup_shell
            .doc
            .nodes
            .iter()
            .position(|n| n.id == selected_id)
        {
            let _ = ui.set_selected_index(tree_list, row_index);
        }
    }

    // Menu items re-render on a locale switch (PLAN-010). Submenu titles stay
    // in the startup locale: the shared `Ui` has no `set_submenu_text`, which
    // the B-301 row notes file as a library follow-up.
    let menu_texts = vec![
        (mi_new, keys::MENU_NEW_TAB),
        (mi_open, keys::MENU_OPEN),
        (mi_save, keys::MENU_SAVE),
        (mi_close_tab, keys::MENU_CLOSE_TAB),
        (mi_exit, keys::MENU_EXIT),
        (mi_undo, keys::MENU_UNDO),
        (mi_redo, keys::MENU_REDO),
        (mi_preview, keys::MENU_PREVIEW),
        (mi_tutorial, keys::MENU_TUTORIAL),
    ];

    let evidence_mode = std::env::var_os("NATIVE_GUI_CANVAS_EVIDENCE").is_some();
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
    let mut scene_dirty = true;
    // Dirty-guard correlation: one modal confirm at a time (PLAN-003).
    let mut confirm_token: Option<u64> = None;
    let mut confirm_action: Option<Action> = None;
    // Monotonic clock for the journal's debounce.
    let autosave_clock = std::time::Instant::now();

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_WYSIWYG_EDITOR_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS); the
    // canvas-evidence mode above keeps its own NATIVE_GUI_CANVAS_EVIDENCE window.
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !should_exit.get() {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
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

        let mut assistant_events = Vec::new();
        let mut open_preferences = false;
        let pending_loop = Rc::clone(&pending);
        ui.dispatch_events(|event| {
            assistant_events.push(event.clone());
            if matches!(event, UiEvent::MenuItemSelected { item_id, .. } if item_id == mi_preferences) { open_preferences = true; }
            let mut actions = pending_loop.borrow_mut();
            match event {
                UiEvent::Clicked { widget_id } => {
                    if widget_id == inspector_apply {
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
                UiEvent::ToolActivated { widget_id, tool_id } if widget_id == toolbar => {
                    if tool_id == TOOL_UNDO {
                        actions.push(Action::Undo);
                    } else if tool_id == TOOL_REDO {
                        actions.push(Action::Redo);
                    } else if tool_id == TOOL_OPEN {
                        actions.push(Action::OpenChooser);
                    } else if tool_id == TOOL_NEW_TAB {
                        actions.push(Action::New);
                    } else if tool_id == TOOL_CLOSE_TAB {
                        actions.push(Action::CloseTab);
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
                    } else if widget_id == tab_strip {
                        if let Some(index) = index {
                            actions.push(Action::SelectTab(index));
                        }
                    } else if widget_id == recents_list {
                        if let Some(index) = index {
                            actions.push(Action::OpenRecent(index));
                        }
                    } else if widget_id == open_button {
                        if let Some(path) = selected {
                            actions.push(Action::Load(PathBuf::from(path)));
                        }
                    } else if widget_id == rust_export_folder {
                        if let Some(path) = selected {
                            actions.push(Action::ExportFolderSelected {
                                kind: design_export::ExportKind::Rust,
                                path: PathBuf::from(path),
                            });
                        }
                    } else if widget_id == project_export_folder {
                        if let Some(path) = selected {
                            actions.push(Action::ExportFolderSelected {
                                kind: design_export::ExportKind::Project,
                                path: PathBuf::from(path),
                            });
                        }
                    }
                }
                UiEvent::PointerDown {
                    widget_id, x, y, ..
                } if widget_id == canvas => {
                    actions.push(Action::PointerDown(
                        (x.round() as i32, y.round() as i32),
                        shift_pressed,
                    ));
                }
                UiEvent::PointerMove { widget_id, x, y } if widget_id == canvas => {
                    actions.push(Action::PointerMove((x.round() as i32, y.round() as i32)));
                }
                UiEvent::PointerUp {
                    widget_id, x, y, ..
                } if widget_id == canvas => {
                    actions.push(Action::PointerUp((x.round() as i32, y.round() as i32)));
                }
                UiEvent::KeyDown {
                    widget_id,
                    key,
                    ctrl,
                    shift,
                    alt,
                } => {
                    shift_pressed = shift || key == "Shift" || key == "Shift_L" || key == "Shift_R";
                    // Inspector/native text editing always owns its keystrokes.
                    if [canvas, window, tree_list, palette].contains(&widget_id) && !alt {
                        let key = native_gui_builder::wysiwyg::interaction::normalize_key(&key);
                        let power = match key.as_str() {
                            "x" if ctrl => Some(Power::Cut),
                            "c" if ctrl => Some(Power::Copy),
                            "v" if ctrl => Some(Power::Paste),
                            "d" if ctrl => Some(Power::Duplicate),
                            "delete" | "backspace" => Some(Power::Delete),
                            "escape" => Some(Power::Clear),
                            "tab" => Some(Power::Cycle(shift)),
                            "f2" => Some(Power::FocusText),
                            "left" | "arrowleft" => Some(Power::Nudge((-1, 0), shift, ctrl)),
                            "right" | "arrowright" => Some(Power::Nudge((1, 0), shift, ctrl)),
                            "up" | "arrowup" => Some(Power::Nudge((0, -1), shift, ctrl)),
                            "down" | "arrowdown" => Some(Power::Nudge((0, 1), shift, ctrl)),
                            "]" if ctrl => Some(Power::Reorder(true)),
                            "[" if ctrl => Some(Power::Reorder(false)),
                            "=" | "+" if ctrl => Some(Power::Zoom(1.25)),
                            "-" if ctrl => Some(Power::Zoom(0.8)),
                            "0" if ctrl => Some(Power::Zoom(0.0)),
                            _ => None,
                        };
                        if let Some(power) = power {
                            actions.push(Action::Power(power));
                        } else if ctrl && key == "z" {
                            actions.push(if shift { Action::Redo } else { Action::Undo });
                        } else if ctrl && key == "y" {
                            actions.push(Action::Redo);
                        }
                    }
                }
                UiEvent::KeyUp { key, shift, .. } => {
                    shift_pressed =
                        shift && !matches!(key.as_str(), "Shift" | "Shift_L" | "Shift_R");
                }
                UiEvent::FocusChanged { widget_id, focused } => {
                    if widget_id == inspector_input {
                        inspector_focused = focused;
                    }
                    if widget_id == window && !focused {
                        shift_pressed = false;
                    }
                }
                UiEvent::ColorSelected {
                    widget_id,
                    color: Some(color),
                } if Some(widget_id) == color_picker => {
                    actions.push(Action::Background(Rgb {
                        r: color.r,
                        g: color.g,
                        b: color.b,
                    }));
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
                    if let Some((_, power)) = power_items.iter().find(|(id, _)| *id == item_id) {
                        actions.push(Action::Power(*power));
                    } else if item_id == mi_undo {
                        actions.push(Action::Undo);
                    } else if item_id == mi_redo {
                        actions.push(Action::Redo);
                    } else if item_id == mi_save {
                        actions.push(Action::Save);
                    } else if item_id == mi_export_rust {
                        actions.push(Action::ChooseExportFolder(design_export::ExportKind::Rust));
                    } else if item_id == mi_export_project {
                        actions.push(Action::ChooseExportFolder(
                            design_export::ExportKind::Project,
                        ));
                    } else if item_id == mi_open {
                        actions.push(Action::OpenChooser);
                    } else if item_id == mi_new {
                        actions.push(Action::New);
                    } else if item_id == mi_close_tab {
                        actions.push(Action::CloseTab);
                    } else if item_id == mi_preview {
                        actions.push(Action::RunPreview);
                    } else if item_id == mi_tutorial {
                        actions.push(Action::TutorialTip);
                    } else if let Some(index) = template_items
                        .iter()
                        .position(|template_id| *template_id == item_id)
                    {
                        actions.push(Action::NewFromTemplate(index));
                    } else if let Some(index) = locale_items
                        .iter()
                        .position(|locale_id| *locale_id == item_id)
                    {
                        actions.push(Action::SetLocale(index));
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
                        let was_preview = preview_windows.contains(&widget_id);
                        preview_windows.retain(|id| *id != widget_id);
                        if was_preview {
                            actions.push(Action::PreviewWindowClosed);
                        }
                    }
                }
                UiEvent::WindowResized {
                    widget_id,
                    width,
                    height,
                } if widget_id == window && width > 0 && height > 0 => {
                    actions.push(Action::WindowResized { width, height });
                }
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        if open_preferences {
            if let Err(error) = assistant.open_preferences(&mut ui) {
                let _ = ui.set_text(status, &format!("Preferences failed: {error}"));
            }
        }
        let mut assistant_layout_changed = false;
        for event in assistant_events {
            match assistant.handle_event(&mut ui, &event, workspace.active_shell()) {
                Ok(changed) => assistant_layout_changed |= changed,
                Err(error) => {
                    let _ = ui.set_text(status, &format!("AI assistant: {error}"));
                }
            }
        }
        match assistant.pump(&mut ui, workspace.active_shell_mut()) {
            Ok(true) => {
                tree_dirty = true;
                scene_dirty = true;
            }
            Err(error) => {
                let _ = ui.set_text(status, &format!("AI assistant: {error}"));
            }
            _ => {}
        }
        if assistant_layout_changed {
            let _ = native_gui_builder::wysiwyg::layout::apply_editor_layout_with_chat(
                &mut ui,
                editor_widgets,
                editor_width,
                editor_height,
                assistant.panel_layout(),
            );
        }
        let actions: Vec<Action> = pending.borrow_mut().drain(..).collect();
        for action in actions {
            match action {
                Action::Undo => {
                    if workspace.active_shell_mut().undo() {
                        tree_dirty = true;
                        scene_dirty = true;
                        let message = localizer.tr(keys::STATUS_UNDO);
                        let _ = ui.set_text(status, &message);
                    }
                }
                Action::Redo => {
                    if workspace.active_shell_mut().redo() {
                        tree_dirty = true;
                        scene_dirty = true;
                        let message = localizer.tr(keys::STATUS_REDO);
                        let _ = ui.set_text(status, &message);
                    }
                }
                Action::Arm(index) => {
                    if let Some(kind) = palette_kinds.get(index).copied() {
                        workspace.active_shell_mut().arm(kind);
                        let message = strings::render(
                            &mut localizer,
                            keys::STATUS_ARMED,
                            &[("kind", &format!("{kind:?}"))],
                        );
                        let _ = ui.set_text(status, &message);
                    }
                }
                Action::PointerDown(pos, shift) => {
                    let _ = ui.focus(canvas);
                    workspace
                        .active_shell_mut()
                        .pointer_down_modified(pos, shift);
                    tree_dirty = true;
                    scene_dirty = true;
                    if let Some(notice) = workspace.active_shell().notice() {
                        let message = notice_text(&mut localizer, notice);
                        let _ = ui.set_text(status, &message);
                    }
                }
                Action::PointerMove(pos) => {
                    workspace.active_shell_mut().pointer_move(pos);
                    scene_dirty = true;
                    tree_dirty = true;
                }
                Action::PointerUp(pos) => {
                    workspace.active_shell_mut().pointer_up(pos);
                    scene_dirty = true;
                    tree_dirty = true;
                }
                Action::Power(power) => {
                    let shell = workspace.active_shell_mut();
                    match power {
                        Power::Cut => {
                            shell.cut();
                        }
                        Power::Copy => {
                            shell.copy();
                        }
                        Power::Paste => {
                            shell.paste();
                        }
                        Power::Duplicate => {
                            shell.duplicate();
                        }
                        Power::Delete => {
                            shell.delete_selection();
                        }
                        Power::Clear => shell.clear_selection(),
                        Power::Cycle(back) => {
                            shell.cycle_selection(back);
                            let _ = ui.focus(canvas);
                        }
                        Power::Align(alignment) => {
                            shell.align(alignment);
                        }
                        Power::Distribute(axis) => {
                            shell.distribute(axis);
                        }
                        Power::Reorder(front) => {
                            shell.reorder_selection(front);
                        }
                        Power::Nudge(delta, grid, resize) => {
                            shell.nudge(delta, grid, resize);
                        }
                        Power::Zoom(factor) => shell.set_zoom(if factor == 0.0 {
                            1.0
                        } else {
                            shell.zoom() * factor
                        }),
                        Power::FocusText => {
                            if shell.common_field(PropField::Text) {
                                let _ = ui.focus(inspector_input);
                            }
                        }
                    }
                    scene_dirty = true;
                    tree_dirty = true;
                }
                Action::Background(color) => {
                    workspace.active_shell_mut().set_selection_prop(
                        PropField::BackgroundColor,
                        Some(PropValue::BackgroundColor(color)),
                    );
                    scene_dirty = true;
                    tree_dirty = true;
                }
                Action::DraftChanged(text) => {
                    inspector_draft = text;
                }
                Action::ApplyInspectorText(submitted) => match workspace.active_shell().primary() {
                    None => {
                        let message = localizer.tr(keys::STATUS_SELECT_NODE_FIRST);
                        let _ = ui.set_text(status, &message);
                    }
                    Some(id) => {
                        let text = submitted.unwrap_or_else(|| inspector_draft.clone());
                        if workspace
                            .active_shell_mut()
                            .set_selection_prop(PropField::Text, Some(PropValue::Text(text)))
                        {
                            tree_dirty = true;
                            scene_dirty = true;
                        }
                        let message = strings::render(
                            &mut localizer,
                            keys::STATUS_TEXT_APPLIED,
                            &[("id", &id.0.to_string())],
                        );
                        let _ = ui.set_text(status, &message);
                    }
                },
                Action::ToggleInspectorChecked => match workspace.active_shell().primary() {
                    None => {
                        let message = localizer.tr(keys::STATUS_SELECT_NODE_FIRST);
                        let _ = ui.set_text(status, &message);
                    }
                    Some(id) => {
                        let checked = workspace
                            .active_shell()
                            .doc
                            .find_node(id)
                            .and_then(|node| node.props.checked);
                        match checked {
                            Some(checked)
                                if workspace.active_shell_mut().set_selection_prop(
                                    PropField::Checked,
                                    Some(PropValue::Checked(!checked)),
                                ) =>
                            {
                                tree_dirty = true;
                                scene_dirty = true;
                                let message = strings::render(
                                    &mut localizer,
                                    keys::STATUS_CHECKED_TOGGLED,
                                    &[("id", &id.0.to_string())],
                                );
                                let _ = ui.set_text(status, &message);
                            }
                            Some(_) => {}
                            None => {
                                let message = strings::render(
                                    &mut localizer,
                                    keys::STATUS_NO_CHECKED,
                                    &[("id", &id.0.to_string())],
                                );
                                let _ = ui.set_text(status, &message);
                            }
                        }
                    }
                },
                Action::TreeSelect(index) => {
                    if let Some(id) = workspace.active_shell().node_at_row(index) {
                        workspace.active_shell_mut().select(Some(id));
                        tree_dirty = true;
                        scene_dirty = true;
                        if let Some(notice) = workspace.active_shell().notice() {
                            let message = notice_text(&mut localizer, notice);
                            let _ = ui.set_text(status, &message);
                        }
                    }
                }
                Action::OpenChooser => {
                    let _ = ui.activate(open_button);
                }
                Action::ChooseExportFolder(kind) => {
                    let chooser = match kind {
                        design_export::ExportKind::Rust => rust_export_folder,
                        design_export::ExportKind::Project => project_export_folder,
                    };
                    if let Err(error) = ui.activate(chooser) {
                        let _ = ui.set_text(
                            status,
                            &format!("Cannot open export destination chooser: {error}"),
                        );
                    }
                }
                Action::ExportFolderSelected { kind, path } => {
                    let title = &workspace.active_shell().doc.window.title;
                    let stem = design_export::project_name(title);
                    let planned = match kind {
                        design_export::ExportKind::Rust => {
                            let target = path.join(format!("{stem}.rs"));
                            design_export::preview_rust(&workspace.active_shell().doc, &target)
                        }
                        design_export::ExportKind::Project => {
                            let target = path.join(&stem);
                            design_export::preview_project(
                                &workspace.active_shell().doc,
                                &target,
                                std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
                            )
                        }
                    };
                    match planned {
                        Ok(export) => {
                            let dialog_title = match kind {
                                design_export::ExportKind::Rust => "Confirm Rust export",
                                design_export::ExportKind::Project => "Confirm project export",
                            };
                            let message = export.confirmation_text();
                            match ui.show_confirm_dialog(dialog_title, &message) {
                                Ok(token) => {
                                    confirm_token = Some(token);
                                    confirm_action = Some(Action::WriteExport(export));
                                    let _ = ui.set_text(
                                        status,
                                        &format!("Export preview ready for {}", path.display()),
                                    );
                                }
                                Err(error) => {
                                    let _ = ui.set_text(
                                        status,
                                        &format!("Cannot confirm export: {error}"),
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            let _ = ui.set_text(status, &format!("Export preview failed: {error}"));
                        }
                    }
                }
                Action::WriteExport(export) => match design_export::write(&export) {
                    Ok(()) => {
                        let _ = ui.set_text(
                            status,
                            &format!(
                                "Exported {} to {}",
                                match export.kind {
                                    design_export::ExportKind::Rust => "Rust source",
                                    design_export::ExportKind::Project => "project",
                                },
                                export.destination.display()
                            ),
                        );
                    }
                    Err(error) => {
                        let _ = ui.set_text(status, &format!("Export failed: {error}"));
                    }
                },
                Action::Load(path) => {
                    assistant.session.stop();
                    // Opening loads into a new tab, so it never discards the
                    // current document and needs no dirty guard (PLAN-005).
                    match workspace.open_tab(&path) {
                        Ok(index) => {
                            inspector_draft.clear();
                            tree_dirty = true;
                            scene_dirty = true;
                            let message = strings::render(
                                &mut localizer,
                                keys::STATUS_OPENED_TAB,
                                &[
                                    ("path", &path.display().to_string()),
                                    ("index", &(index + 1).to_string()),
                                ],
                            );
                            let _ = ui.set_text(status, &message);
                        }
                        Err(err) => {
                            let message = strings::render(
                                &mut localizer,
                                keys::STATUS_OPEN_FAILED,
                                &[("error", &err)],
                            );
                            let _ = ui.set_text(status, &message);
                        }
                    }
                }
                Action::Save => match workspace.save_active(&design_file) {
                    Ok(path) => {
                        tree_dirty = true;
                        let message = strings::render(
                            &mut localizer,
                            keys::STATUS_SAVED,
                            &[("path", &path.display().to_string())],
                        );
                        let _ = ui.set_text(status, &message);
                    }
                    Err(err) => {
                        let message = strings::render(
                            &mut localizer,
                            keys::STATUS_SAVE_FAILED,
                            &[("error", &err)],
                        );
                        let _ = ui.set_text(status, &message);
                    }
                },
                Action::New => {
                    assistant.session.stop();
                    // File > New Tab: a fresh document in its own tab, so the
                    // current design is never discarded (PLAN-005).
                    workspace.new_tab("Untitled");
                    inspector_draft.clear();
                    tree_dirty = true;
                    scene_dirty = true;
                    let message = localizer.tr(keys::STATUS_NEW_TAB);
                    let _ = ui.set_text(status, &message);
                }
                Action::Exit => {
                    if workspace.any_dirty() {
                        let title = localizer.tr(keys::DIALOG_EXIT_TITLE);
                        let body = localizer.tr(keys::DIALOG_EXIT_BODY);
                        match ui.show_confirm_dialog(&title, &body) {
                            Ok(token) => {
                                confirm_token = Some(token);
                                confirm_action = Some(Action::ExitNow);
                            }
                            Err(err) => {
                                let message = strings::render(
                                    &mut localizer,
                                    keys::STATUS_CONFIRM_FAILED,
                                    &[("error", &err.to_string())],
                                );
                                let _ = ui.set_text(status, &message);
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
                            let message = localizer.tr(keys::STATUS_KEPT);
                            let _ = ui.set_text(status, &message);
                        }
                    }
                }
                Action::RecoverJournal => {
                    assistant.session.stop();
                    if let Some(found) = recovery.take() {
                        workspace.active_shell_mut().adopt(found.snapshot.document);
                        inspector_draft.clear();
                        tree_dirty = true;
                        scene_dirty = true;
                        if let Some(prompt) = recovery_window.take() {
                            let _ = ui.hide(prompt);
                        }
                        let edits =
                            localizer.trn(keys::RECOVERY_EDITS, found.snapshot.checkpoint as i64);
                        let mut message =
                            format!("{} ({edits})", localizer.tr(keys::NOTICE_RECOVERED));
                        if found.from_backup {
                            message.push(' ');
                            message.push_str(&localizer.tr(keys::RECOVERY_BACKUP));
                        }
                        let _ = ui.set_text(status, &message);
                    }
                }
                Action::DiscardJournal => {
                    journal::clear(&journal_file);
                    recovery = None;
                    if let Some(prompt) = recovery_window.take() {
                        let _ = ui.hide(prompt);
                    }
                    let message = localizer.tr(keys::STATUS_AUTOSAVE_DISCARDED);
                    let _ = ui.set_text(status, &message);
                }
                Action::LaterJournal => {
                    if let Some(prompt) = recovery_window.take() {
                        let _ = ui.hide(prompt);
                    }
                    // The journal stays on disk: nothing is lost, and the
                    // prompt returns on the next launch.
                }
                Action::RunPreview => {
                    // Run opens the live preview through the full-build
                    // oracle; once one is open it syncs in place as diffed
                    // `set_*` operations (PLAN-004).
                    let message = if preview_session.is_some() {
                        sync_preview(
                            &mut ui,
                            workspace.active_shell_mut(),
                            &mut preview_session,
                            &mut preview_windows,
                            &mut localizer,
                        )
                        .unwrap_or_else(|| localizer.tr(keys::STATUS_PREVIEW_UPTODATE))
                    } else {
                        open_preview(
                            &mut ui,
                            workspace.active_shell_mut(),
                            &mut preview_session,
                            &mut preview_windows,
                            &mut localizer,
                        )
                    };
                    let _ = ui.set_text(status, &message);
                }
                Action::PreviewWindowClosed => {
                    // A closed preview ends the incremental session; the next
                    // Run Preview starts from the full-build oracle again.
                    preview_session = None;
                }
                Action::SelectTab(index) => {
                    assistant.session.stop();
                    // The outgoing document is flushed into the shared journal
                    // before the journal belongs to the incoming tab.
                    let now = autosave_clock.elapsed().as_millis() as u64;
                    let _ = workspace.active_shell_mut().autosave_flush(now);
                    if workspace.activate(index) {
                        inspector_draft.clear();
                        tree_dirty = true;
                        scene_dirty = true;
                        let message = strings::render(
                            &mut localizer,
                            keys::STATUS_TAB_ACTIVE,
                            &[("index", &(index + 1).to_string())],
                        );
                        let _ = ui.set_text(status, &message);
                    }
                }
                Action::CloseTab => {
                    assistant.session.stop();
                    let index = workspace.active_index();
                    if workspace.tab_dirty(index) {
                        let title = localizer.tr(keys::DIALOG_CLOSE_TITLE);
                        let body = localizer.tr(keys::DIALOG_CLOSE_BODY);
                        match ui.show_confirm_dialog(&title, &body) {
                            Ok(token) => {
                                confirm_token = Some(token);
                                confirm_action = Some(Action::CloseTabNow(index));
                            }
                            Err(err) => {
                                let message = strings::render(
                                    &mut localizer,
                                    keys::STATUS_CONFIRM_FAILED,
                                    &[("error", &err.to_string())],
                                );
                                let _ = ui.set_text(status, &message);
                            }
                        }
                    } else {
                        pending.borrow_mut().push(Action::CloseTabNow(index));
                    }
                }
                Action::CloseTabNow(index) => {
                    let title = workspace
                        .tab_titles()
                        .get(index)
                        .cloned()
                        .unwrap_or_default();
                    workspace.close_tab(index);
                    inspector_draft.clear();
                    tree_dirty = true;
                    scene_dirty = true;
                    let message =
                        strings::render(&mut localizer, keys::STATUS_CLOSED, &[("title", &title)]);
                    let _ = ui.set_text(status, &message);
                }
                Action::OpenRecent(index) => {
                    assistant.session.stop();
                    let entry = workspace.recents().entries().get(index).cloned();
                    match entry {
                        Some(path) => match workspace.open_tab(&path) {
                            Ok(_) => {
                                inspector_draft.clear();
                                tree_dirty = true;
                                scene_dirty = true;
                                let message = strings::render(
                                    &mut localizer,
                                    keys::STATUS_OPENED,
                                    &[("path", &path.display().to_string())],
                                );
                                let _ = ui.set_text(status, &message);
                            }
                            Err(err) => {
                                let message = strings::render(
                                    &mut localizer,
                                    keys::STATUS_OPEN_FAILED,
                                    &[("error", &err)],
                                );
                                let _ = ui.set_text(status, &message);
                            }
                        },
                        None => {
                            let message = localizer.tr(keys::STATUS_NO_RECENT);
                            let _ = ui.set_text(status, &message);
                        }
                    }
                }
                Action::NewFromTemplate(index) => {
                    assistant.session.stop();
                    // Template gallery (PLAN-008): the chosen first-run design
                    // opens as an unsaved tab, so it starts dirty and the
                    // journal protects it until the first save.
                    match native_gui_builder::wysiwyg::templates::build(index) {
                        Some(document) => {
                            let entry = native_gui_builder::wysiwyg::templates::template(index);
                            let name = entry.map(|template| template.name).unwrap_or("Template");
                            let description =
                                entry.map(|template| template.description).unwrap_or("");
                            workspace.new_tab_from_document(name, document);
                            inspector_draft.clear();
                            tree_dirty = true;
                            scene_dirty = true;
                            let message = strings::render(
                                &mut localizer,
                                keys::STATUS_TEMPLATE_LOADED,
                                &[("name", name), ("description", description)],
                            );
                            let _ = ui.set_text(status, &message);
                        }
                        None => {
                            let message = localizer.tr(keys::STATUS_UNKNOWN_TEMPLATE);
                            let _ = ui.set_text(status, &message);
                        }
                    }
                }
                Action::TutorialTip => {
                    let steps = native_gui_builder::wysiwyg::templates::TUTORIAL_STEPS;
                    let (title, detail) = steps[tutorial_step % steps.len()];
                    tutorial_step = (tutorial_step + 1) % steps.len();
                    let _ = ui.set_text(status, &format!("{title} — {detail}"));
                }
                Action::SetLocale(index) => {
                    // Locale switch (PLAN-010): the shared i18n localizer
                    // switches in place, the choice persists under app-data,
                    // and the shell re-renders the strings it can rename.
                    // Submenu titles wait for `Ui::set_submenu_text`.
                    let Some((tag, endonym)) =
                        native_gui_builder::wysiwyg::strings::SHIPPED_LOCALES
                            .get(index)
                            .copied()
                    else {
                        let _ = ui.set_text(status, "unknown locale");
                        continue;
                    };
                    if localizer.set_locale(Locale::parse(tag)) {
                        let _ = ui.set_text(window, &localizer.tr(keys::WINDOW_TITLE));
                        for (tool_id, key) in [
                            (TOOL_UNDO, keys::BTN_UNDO),
                            (TOOL_REDO, keys::BTN_REDO),
                            (TOOL_OPEN, keys::BTN_OPEN),
                            (TOOL_NEW_TAB, keys::MENU_NEW_TAB),
                            (TOOL_CLOSE_TAB, keys::MENU_CLOSE_TAB),
                        ] {
                            let _ = ui.update_tool(
                                toolbar,
                                tool_id,
                                ToolUpdate::new().with_label(localizer.tr(key)),
                            );
                        }
                        let _ = ui.set_text(inspector_apply, &localizer.tr(keys::BTN_APPLY_TEXT));
                        let _ =
                            ui.set_text(inspector_toggle, &localizer.tr(keys::BTN_TOGGLE_CHECKED));
                        for (item, key) in &menu_texts {
                            let text = localizer.tr(key);
                            let _ = ui.set_menu_item_text(*item, &text);
                        }
                        // Tree, inspector, status, and the recents placeholder
                        // re-render through the regular dirty path.
                        tree_dirty = true;
                        if let Err(err) = locale_store.set_locale(tag) {
                            let _ = ui.set_text(status, &format!("locale not saved: {err}"));
                        }
                        let message = strings::render(
                            &mut localizer,
                            keys::STATUS_LANGUAGE,
                            &[("language", endonym)],
                        );
                        let _ = ui.set_text(status, &message);
                    } else {
                        let message = localizer.tr(keys::STATUS_LOCALE_IN_USE);
                        let _ = ui.set_text(status, &message);
                    }
                }
                Action::WindowResized { width, height } => {
                    editor_width = width;
                    editor_height = height;
                    if let Err(error) =
                        native_gui_builder::wysiwyg::layout::apply_editor_layout_with_chat(
                            &mut ui,
                            editor_widgets,
                            editor_width,
                            editor_height,
                            assistant.panel_layout(),
                        )
                    {
                        let _ =
                            ui.set_text(status, &format!("Editor resize layout failed: {error}"));
                    }
                }
            }
        }

        if tree_dirty {
            let empty_recents = localizer.tr(keys::PANEL_RECENTS_EMPTY);
            refresh_workspace_shell(
                &mut ui,
                &workspace,
                tab_strip,
                &mut tab_pages,
                recents_list,
                &empty_recents,
            );
            rebuild_tree(&mut ui, tree_list, &workspace.active_shell().doc);
            let inspector_body = inspector_text(
                &mut localizer,
                &workspace.active_shell().doc,
                workspace.active_shell().primary(),
            );
            let inspector_body = if workspace.active_shell().selected.len() > 1 {
                format!(
                    "{} widgets selected · shared properties only",
                    workspace.active_shell().selected.len()
                )
            } else {
                inspector_body
            };
            let _ = ui.set_text(inspector, &inspector_body);
            let shell = workspace.active_shell();
            for (control, field) in [
                (inspector_input, PropField::Text),
                (inspector_apply, PropField::Text),
                (inspector_toggle, PropField::Checked),
                (color_control, PropField::BackgroundColor),
            ] {
                let common = shell.common_field(field);
                let _ = ui.set_visible(control, common);
                let _ = ui.set_enabled(
                    control,
                    common && (control != color_control || color_picker.is_some()),
                );
            }
            let actual_text = shell
                .primary()
                .and_then(|id| shell.doc.find_node(id))
                .and_then(|n| n.props.text.clone())
                .unwrap_or_default();
            if inspector_selection != shell.selected
                || (!inspector_focused && inspector_draft != actual_text)
            {
                inspector_selection = shell.selected.clone();
                inspector_draft = actual_text;
                let _ = ui.set_text(inspector_input, &inspector_draft);
            }
            if let Some(picker) = color_picker {
                let color = shell
                    .primary()
                    .and_then(|id| shell.doc.find_node(id))
                    .and_then(|n| n.props.background_color)
                    .unwrap_or(Rgb {
                        r: 255,
                        g: 255,
                        b: 255,
                    });
                let available = ui
                    .set_color_dialog_data(
                        picker,
                        ColorDialogData::new(Rgba::rgb(color.r, color.g, color.b)),
                    )
                    .is_ok();
                let _ = ui.set_enabled(
                    picker,
                    available && shell.common_field(PropField::BackgroundColor),
                );
            }
            let nodes = localizer.trn(keys::STATUS_SUMMARY_NODES, shell.doc.nodes.len() as i64);
            let undoable = localizer.trn(
                keys::STATUS_SUMMARY_UNDOABLE,
                shell.history.undo_len() as i64,
            );
            let tabs = localizer.trn(keys::STATUS_SUMMARY_TABS, workspace.len() as i64);
            let _ = ui.set_text(
                status,
                &format!(
                    "{nodes} · {undoable} · {tabs} · {:.0}% · Arrows: nudge / Ctrl: resize",
                    shell.zoom() * 100.0
                ),
            );
            let _ = validate_structure(&shell.doc); // commands mirror exactly
            if let Err(error) = native_gui_builder::wysiwyg::layout::apply_editor_layout_with_chat(
                &mut ui,
                editor_widgets,
                editor_width,
                editor_height,
                assistant.panel_layout(),
            ) {
                let _ = ui.set_text(status, &format!("Editor document layout failed: {error}"));
            }
            tree_dirty = false;
        }

        // The evidence fixture owns the canvas scene while it runs (B-356);
        // the ordinary editor repaints from the shell's scene builder.
        if scene_dirty && !evidence_mode {
            let scene = workspace.active_shell().scene();
            let _ = ui.set_size(
                canvas,
                scene.logical_width.round() as i32,
                scene.logical_height.round() as i32,
            );
            let _ = ui.compute_layout(window, editor_width as f32, editor_height as f32);
            let _ = ui.set_canvas_scene(canvas, &scene);
            scene_dirty = false;
        }

        // Preview auto-refresh (PLAN-004 / B-295): an open preview applies
        // the coalesced command batch as diffed set_* operations instead of
        // rebuilding; a replaced document falls back to the full build.
        if let Some(message) = sync_preview(
            &mut ui,
            workspace.active_shell_mut(),
            &mut preview_session,
            &mut preview_windows,
            &mut localizer,
        ) {
            let _ = ui.set_text(status, &message);
        }

        // Autosave journal (PLAN-003): debounced while a gesture is active,
        // forced at rest so committed edits are on disk before the editor
        // goes quiet.
        let now_ms = autosave_clock.elapsed().as_millis() as u64;
        let autosave_result = if workspace.active_shell().interaction_idle() {
            workspace.active_shell_mut().autosave_flush(now_ms)
        } else {
            workspace.active_shell_mut().autosave_tick(now_ms)
        };
        if let Some(Err(err)) = autosave_result {
            let message = strings::render(
                &mut localizer,
                keys::STATUS_AUTOSAVE_FAILED,
                &[("error", &err)],
            );
            let _ = ui.set_text(status, &message);
        }

        std::thread::sleep(std::time::Duration::from_millis(16));
    }

    // Final safety flush: a close that skipped the last tick still journals
    // the committed edits (PLAN-003).
    let _ = workspace
        .active_shell_mut()
        .autosave_flush(autosave_clock.elapsed().as_millis() as u64);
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

#[cfg(all(test, target_os = "linux", feature = "gtk-backend"))]
mod gtk_b1747_tests {
    use super::showcase_editors::{
        drawing_board_tour, sample_paint_document, sample_wysiwyg_document, wysiwyg_tour,
        DrawingBoardApp, WysiwygApp,
    };
    use native_gui::backend::linux_gtk::GtkBackend;
    use native_gui::Ui;

    #[test]
    fn gtk_showcase_drawing_board_and_wysiwyg_tree_preserve_step_state_b1747() {
        gtk4::init().expect("GTK test display must be available");

        // 1. Drawing Board: SpinBox initialization (`set_range(1, 32)` + `set_value(3)`)
        //    must not leave queued `ValueChanged(3)` echoes that overwrite showcase steps.
        let mut paint_ui = Ui::new(GtkBackend::new(&format!(
            "dev.native_gui.tests.b1747.paint_p{}",
            std::process::id()
        )));
        let mut paint_app =
            DrawingBoardApp::build(&mut paint_ui, sample_paint_document()).expect("build paint");
        let p_tour = drawing_board_tour();
        for step_id in ["select-brush", "select-color", "about"] {
            let step = p_tour.step(step_id).expect("paint step");
            let expected = step.expect.as_ref().expect("paint expectation");
            crate::showcase::replay(&mut paint_app, &mut paint_ui, step, |app, ui, ev| {
                app.handle_event(ui, ev)
            })
            .expect("replay paint step");
            let mut dispatched = Vec::new();
            let context = gtk4::glib::MainContext::default();
            for _ in 0..10 {
                while context.pending() {
                    context.iteration(false);
                }
                let mut batch = Vec::new();
                paint_ui
                    .dispatch_events(|ev| batch.push(ev))
                    .expect("dispatch gtk events");
                for ev in batch {
                    dispatched.push(ev.clone());
                    let _ = paint_app.handle_event(&mut paint_ui, ev);
                }
            }
            let status_text = paint_ui
                .widget(paint_app.status)
                .and_then(|spec| spec.text.clone())
                .unwrap_or_default();
            assert!(
                status_text.contains(expected.contains),
                "step '{step_id}' overwritten by echo: expected '{}', got '{status_text}' (dispatched: {dispatched:?})",
                expected.contains
            );
            assert_ne!(
                status_text, "Brush size 3",
                "step '{step_id}' must not revert to initial SpinBox echo"
            );
        }
        drop(paint_ui);

        // 2. WYSIWYG Editor: `place-widget` (12 nodes) and `undo-placement` (11 nodes)
        //    keep enough vertical height in `tree_list` to avoid bottom-row clipping.
        for step_id in ["place-widget", "undo-placement"] {
            let safe_step = step_id.replace('-', "_");
            let mut wysiwyg_ui = Ui::new(GtkBackend::new(&format!(
                "dev.native_gui.tests.b1747.wysiwyg_{safe_step}_p{}",
                std::process::id()
            )));
            let mut wysiwyg_app =
                WysiwygApp::build(&mut wysiwyg_ui, Some(sample_wysiwyg_document()))
                    .expect("build wysiwyg");
            let w_tour = wysiwyg_tour();
            let step = w_tour.step(step_id).expect("wysiwyg step");
            crate::showcase::replay(&mut wysiwyg_app, &mut wysiwyg_ui, step, |app, ui, ev| {
                app.handle_event(ui, ev)
            })
            .expect("replay wysiwyg step");
            let context = gtk4::glib::MainContext::default();
            for _ in 0..30 {
                while context.pending() {
                    context.iteration(false);
                }
                let mut batch = Vec::new();
                wysiwyg_ui
                    .dispatch_events(|ev| batch.push(ev))
                    .expect("dispatch wysiwyg events");
                for ev in batch {
                    let _ = wysiwyg_app.handle_event(&mut wysiwyg_ui, ev);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }

            let tree_spec = wysiwyg_ui
                .widget(wysiwyg_app.tree_list)
                .expect("tree_list spec");
            let (_, tree_h) = tree_spec.size.expect("tree_list size");
            let recents_spec = wysiwyg_ui
                .widget(wysiwyg_app.recents_list)
                .expect("recents_list spec");
            let (_, recents_y) = recents_spec.position.expect("recents_list pos");
            let (_, recents_h) = recents_spec.size.expect("recents_list size");
            let (_, tree_y) = tree_spec.position.expect("tree_list pos");
            assert!(
                tree_h >= 295,
                "{step_id}: tree_list height ({tree_h}px) must fit all 11-12 rows without clipping"
            );
            assert!(
                tree_y + tree_h < recents_y,
                "{step_id}: tree_list bottom ({}) must stay above recents_list ({recents_y})",
                tree_y + tree_h
            );
            assert!(
                recents_h >= 44,
                "{step_id}: recents_list height ({recents_h}px) must remain positive"
            );
        }
    }
}
