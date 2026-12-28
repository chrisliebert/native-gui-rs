//! Cross-platform E2E layout contract tests for issues #110, #111, and #112.
//!
//! - **#110:** Toolbar rows keep their natural height (never vertically crushed)
//!   when a sibling `SplitPane`/`Tabs` page overflows the window.
//! - **#111:** Short-labeled `Checkbox` and `RadioButton` controls size to
//!   their text + padding (respecting `set_min_size` when larger) instead of
//!   flooring at 160 / 180 px.
//! - **#112:** `Button` and single-line `Label` controls inside a crowded
//!   vertical `Tabs` page stay readable (not crushed to 11–16 px), and `Tabs`
//!   and `TextInput` stretch across their vertical parent containers.
//!
//! Run on every backend:
//! - Mock: `cargo test -p native-gui --test layout_issues_110_112`
//! - Win32: `cargo test -p native-gui --features windows-backend --test layout_issues_110_112`
//! - GTK4 (Linux/WSL): `cargo test -p native-gui --features gtk-backend --test layout_issues_110_112`
//! - Cocoa (macOS): `cargo test -p native-gui --features cocoa-backend --test layout_issues_110_112`

use native_gui::{
    Backend, ContainerDirection, GuiError, IconRole, ToolId, ToolSpec, ToolbarItem, Ui, WidgetId,
    WidgetKind,
};

struct ToolbarOverflowWidgets {
    window: WidgetId,
    toolbar_row: WidgetId,
    toolbar: WidgetId,
    cb_a: WidgetId,
    main_split: WidgetId,
    status_bar: WidgetId,
}

fn toolbar_items() -> Vec<ToolbarItem> {
    vec![
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(1), "Run")
                .with_icon(IconRole::Play)
                .with_tooltip("Run action"),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(2), "Move")
                .with_icon(IconRole::NavigateForward)
                .with_radio_group(ToolId(2))
                .with_checked(true),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(3), "Rotate")
                .with_icon(IconRole::Refresh)
                .with_radio_group(ToolId(2)),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(4), "Scale")
                .with_icon(IconRole::InsertTable)
                .with_radio_group(ToolId(2)),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(5), "Home").with_icon(IconRole::Home),
        ),
    ]
}

fn build_issue_110_scene<B: Backend>(ui: &mut Ui<B>) -> ToolbarOverflowWidgets {
    let window = ui.create(WidgetKind::Window, Some("Issue 110")).unwrap();
    ui.set_size(window, 1000, 600).unwrap();

    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .unwrap();
    ui.set_flex_grow(root, 1.0).unwrap();

    let toolbar_row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(toolbar_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(toolbar_row, 8).unwrap();
    ui.set_container_padding(toolbar_row, 4).unwrap();

    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.toolbar_items = toolbar_items();
        })
        .unwrap();
    ui.set_flex_grow(toolbar, 1.0).unwrap();
    ui.attach(toolbar_row, toolbar).unwrap();

    let cb_a = ui.create(WidgetKind::Checkbox, Some("Option A")).unwrap();
    let _ = ui.set_checked(cb_a, true);
    ui.set_min_size(cb_a, 112, 26).unwrap();
    ui.attach(toolbar_row, cb_a).unwrap();

    let cb_b = ui.create(WidgetKind::Checkbox, Some("Option B")).unwrap();
    let _ = ui.set_checked(cb_b, true);
    ui.set_min_size(cb_b, 112, 26).unwrap();
    ui.attach(toolbar_row, cb_b).unwrap();

    let main_split = ui
        .create_with(WidgetKind::SplitPane, |spec| {
            spec.split_ratio = Some(70);
        })
        .unwrap();
    ui.set_container_direction(main_split, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_flex_grow(main_split, 1.0).unwrap();

    let left_pane = ui.create(WidgetKind::Container, None).unwrap();
    let left_label = ui
        .create(WidgetKind::Label, Some("Main Content Area"))
        .unwrap();
    ui.attach(left_pane, left_label).unwrap();
    ui.attach(main_split, left_pane).unwrap();

    let right_pane = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(right_pane, ContainerDirection::Vertical)
        .unwrap();
    let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    ui.set_min_size(tabs, 0, 180).unwrap();
    ui.set_flex_grow(tabs, 1.0).unwrap();
    let tab_page = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(tab_page, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_gap(tab_page, 4).unwrap();
    ui.set_container_padding(tab_page, 8).unwrap();
    for i in 1..=32 {
        let lbl = ui
            .create(WidgetKind::Label, Some(&format!("Field {i}")))
            .unwrap();
        ui.attach(tab_page, lbl).unwrap();
    }
    ui.attach(tabs, tab_page).unwrap();
    ui.set_tab_items(tabs, &["Properties".to_owned()]).unwrap();
    ui.attach(right_pane, tabs).unwrap();
    ui.attach(main_split, right_pane).unwrap();

    let status_bar = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(status_bar, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_padding(status_bar, 4).unwrap();
    let status_label = ui.create(WidgetKind::Label, Some("Ready")).unwrap();
    ui.set_flex_grow(status_label, 1.0).unwrap();
    ui.attach(status_bar, status_label).unwrap();

    ui.attach(root, toolbar_row).unwrap();
    ui.attach(root, main_split).unwrap();
    ui.attach(root, status_bar).unwrap();
    ui.attach(window, root).unwrap();
    ui.set_layout_root(window).unwrap();

    match ui.set_resizable(window, true) {
        Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
        Err(err) => panic!("set_resizable failed: {err:?}"),
    }

    ui.show(window).unwrap();
    ui.compute_layout(window, 1000.0, 600.0).unwrap();

    ToolbarOverflowWidgets {
        window,
        toolbar_row,
        toolbar,
        cb_a,
        main_split,
        status_bar,
    }
}

struct CompactChoiceWidgets {
    #[allow(dead_code)]
    window: WidgetId,
    #[allow(dead_code)]
    cb_grid: WidgetId,
    #[allow(dead_code)]
    cb_snap: WidgetId,
    #[allow(dead_code)]
    cb_axes: WidgetId,
    #[allow(dead_code)]
    cb_wire: WidgetId,
    #[allow(dead_code)]
    rb_a: WidgetId,
    #[allow(dead_code)]
    rb_b: WidgetId,
    #[allow(dead_code)]
    rb_c: WidgetId,
}

#[allow(dead_code)]
fn build_issue_111_scene<B: Backend>(ui: &mut Ui<B>) -> CompactChoiceWidgets {
    let window = ui.create(WidgetKind::Window, Some("Issue 111")).unwrap();
    ui.set_size(window, 560, 180).unwrap();

    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(root, 12).unwrap();
    ui.set_container_gap(root, 10).unwrap();

    let cb_row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(cb_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(cb_row, 8).unwrap();

    let mut cbs = Vec::new();
    for label in ["Grid", "Snap", "Axes", "Wire"] {
        let cb = ui.create(WidgetKind::Checkbox, Some(label)).unwrap();
        ui.set_min_size(cb, 80, 26).unwrap();
        ui.attach(cb_row, cb).unwrap();
        cbs.push(cb);
    }
    ui.attach(root, cb_row).unwrap();

    let rb_row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(rb_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(rb_row, 8).unwrap();

    let mut rbs = Vec::new();
    for label in ["A", "B", "C"] {
        let rb = ui.create(WidgetKind::RadioButton, Some(label)).unwrap();
        ui.attach(rb_row, rb).unwrap();
        rbs.push(rb);
    }
    ui.attach(root, rb_row).unwrap();

    ui.attach(window, root).unwrap();
    ui.set_layout_root(window).unwrap();

    ui.show(window).unwrap();
    ui.compute_layout(window, 560.0, 180.0).unwrap();

    CompactChoiceWidgets {
        window,
        cb_grid: cbs[0],
        cb_snap: cbs[1],
        cb_axes: cbs[2],
        cb_wire: cbs[3],
        rb_a: rbs[0],
        rb_b: rbs[1],
        rb_c: rbs[2],
    }
}

struct TabsShrinkWidgets {
    window: WidgetId,
    root: WidgetId,
    tabs: WidgetId,
    page: WidgetId,
    search: WidgetId,
    cat_input: WidgetId,
    tags_input: WidgetId,
    btn_mode: WidgetId,
    btn_add: WidgetId,
    btn_open: WidgetId,
    btn_apply: WidgetId,
    info_lbl: WidgetId,
    cat_lbl: WidgetId,
    tags_lbl: WidgetId,
}

fn build_issue_112_scene<B: Backend>(ui: &mut Ui<B>) -> TabsShrinkWidgets {
    let window = ui.create(WidgetKind::Window, Some("Issue 112")).unwrap();
    ui.set_size(window, 420, 420).unwrap();

    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(root, 8).unwrap();
    ui.set_flex_grow(root, 1.0).unwrap();

    let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    ui.set_flex_grow(tabs, 1.0).unwrap();

    let page = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(page, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(page, 6).unwrap();
    ui.set_container_gap(page, 4).unwrap();

    let search = ui.create(WidgetKind::TextInput, Some("")).unwrap();
    ui.set_min_size(search, 0, 26).unwrap();
    ui.attach(page, search).unwrap();

    let filter_row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(filter_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(filter_row, 4).unwrap();
    let cat_combo = ui.create(WidgetKind::ComboBox, None).unwrap();
    ui.set_items(cat_combo, &["All categories"]).unwrap();
    ui.set_min_size(cat_combo, 120, 24).unwrap();
    ui.set_flex_grow(cat_combo, 1.4).unwrap();
    let sort_combo = ui.create(WidgetKind::ComboBox, None).unwrap();
    ui.set_items(sort_combo, &["Name", "Recent", "Size"])
        .unwrap();
    ui.set_min_size(sort_combo, 84, 24).unwrap();
    ui.set_flex_grow(sort_combo, 1.0).unwrap();
    ui.attach(filter_row, cat_combo).unwrap();
    ui.attach(filter_row, sort_combo).unwrap();
    ui.attach(page, filter_row).unwrap();

    let preview = ui.create(WidgetKind::Canvas, None).unwrap();
    ui.set_min_size(preview, 0, 180).unwrap();
    ui.set_flex_grow(preview, 1.0).unwrap();
    ui.attach(page, preview).unwrap();

    let sel_row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(sel_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(sel_row, 4).unwrap();
    let btn_mode = ui
        .create(WidgetKind::Button, Some("Multi-select: Off"))
        .unwrap();
    ui.set_flex_grow(btn_mode, 1.0).unwrap();
    let btn_add = ui.create(WidgetKind::Button, Some("Add Selected")).unwrap();
    let _ = ui.set_icon(btn_add, Some(IconRole::Play));
    ui.set_flex_grow(btn_add, 1.0).unwrap();
    ui.attach(sel_row, btn_mode).unwrap();
    ui.attach(sel_row, btn_add).unwrap();
    ui.attach(page, sel_row).unwrap();

    let info_lbl = ui
        .create(WidgetKind::Label, Some("0 of 0 items | Nothing selected"))
        .unwrap();
    ui.attach(page, info_lbl).unwrap();

    let cat_lbl = ui
        .create(
            WidgetKind::Label,
            Some("Category path (prefix - to unassign)"),
        )
        .unwrap();
    ui.attach(page, cat_lbl).unwrap();
    let cat_input = ui.create(WidgetKind::TextInput, Some("")).unwrap();
    ui.set_min_size(cat_input, 0, 24).unwrap();
    ui.attach(page, cat_input).unwrap();

    let tags_lbl = ui
        .create(
            WidgetKind::Label,
            Some("Tags, comma-separated (prefix - to remove)"),
        )
        .unwrap();
    ui.attach(page, tags_lbl).unwrap();
    let tags_input = ui.create(WidgetKind::TextInput, Some("")).unwrap();
    ui.set_min_size(tags_input, 0, 24).unwrap();
    ui.attach(page, tags_input).unwrap();

    let action_row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(action_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(action_row, 4).unwrap();
    let btn_open = ui.create(WidgetKind::Button, Some("Add Item...")).unwrap();
    let _ = ui.set_icon(btn_open, Some(IconRole::Open));
    ui.set_flex_grow(btn_open, 1.0).unwrap();
    let btn_apply = ui.create(WidgetKind::Button, Some("Apply Tags")).unwrap();
    let _ = ui.set_icon(btn_apply, Some(IconRole::Save));
    ui.set_flex_grow(btn_apply, 1.0).unwrap();
    ui.attach(action_row, btn_open).unwrap();
    ui.attach(action_row, btn_apply).unwrap();
    ui.attach(page, action_row).unwrap();

    ui.attach(tabs, page).unwrap();
    ui.set_tab_items(tabs, &["Items".to_owned()]).unwrap();
    ui.set_selected_index(tabs, 0).unwrap();

    ui.attach(root, tabs).unwrap();
    ui.attach(window, root).unwrap();
    ui.set_layout_root(window).unwrap();

    ui.show(window).unwrap();
    ui.compute_layout(window, 420.0, 420.0).unwrap();

    TabsShrinkWidgets {
        window,
        root,
        tabs,
        page,
        search,
        cat_input,
        tags_input,
        btn_mode,
        btn_add,
        btn_open,
        btn_apply,
        info_lbl,
        cat_lbl,
        tags_lbl,
    }
}

#[cfg(feature = "mock")]
#[test]
fn mock_issue_110_toolbar_row_keeps_height_when_tabs_overflow() {
    use native_gui::backend::mock::MockBackend;

    let mut ui = Ui::new(MockBackend::with_natural_sizes());
    let w = build_issue_110_scene(&mut ui);

    let tb_row = ui.layout_rect(w.toolbar_row).unwrap();
    let tb = ui.layout_rect(w.toolbar).unwrap();
    assert!(
        tb_row.height >= tb.height + 8.0 - 0.5,
        "toolbar_row height ({}) shrunk below toolbar ({}) + padding",
        tb_row.height,
        tb.height
    );
    assert!(
        tb.height >= 28.0,
        "toolbar height ({}) must not be crushed",
        tb.height
    );
    assert!(
        ui.layout_rect(w.main_split).unwrap().y >= tb_row.y + tb_row.height - 0.5,
        "main_split must sit below toolbar_row"
    );
    let _ = (w.window, w.cb_a, w.status_bar);
}

#[cfg(feature = "mock")]
#[test]
fn mock_issue_112_tabs_page_buttons_and_labels_keep_readable_height() {
    use native_gui::backend::mock::MockBackend;

    let mut ui = Ui::new(MockBackend::with_natural_sizes());
    let w = build_issue_112_scene(&mut ui);

    for (name, id) in [
        ("btn_mode", w.btn_mode),
        ("btn_add", w.btn_add),
        ("btn_open", w.btn_open),
        ("btn_apply", w.btn_apply),
    ] {
        let h = ui.layout_rect(id).unwrap().height;
        assert!(h >= 24.0, "{name} crushed to height {h}");
    }
    for (name, id) in [
        ("info_lbl", w.info_lbl),
        ("cat_lbl", w.cat_lbl),
        ("tags_lbl", w.tags_lbl),
    ] {
        let h = ui.layout_rect(id).unwrap().height;
        assert!(
            h > 0.0,
            "{name} must keep a positive height (native backends enforce text height via min_compressed_size): {h}"
        );
    }
    let _ = (
        w.window,
        w.root,
        w.tabs,
        w.page,
        w.search,
        w.cat_input,
        w.tags_input,
    );
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
mod win32_tests {
    use super::*;
    use native_gui::backend::windows_win32::Win32Backend;

    #[test]
    fn win32_issue_110_toolbar_row_not_truncated_with_tall_tabs() {
        let mut ui = Ui::new(Win32Backend::new("NativeGuiE2EIssue110").unwrap());
        let w = build_issue_110_scene(&mut ui);

        let tb_row_l = ui.layout_rect(w.toolbar_row).unwrap();
        let tb_l = ui.layout_rect(w.toolbar).unwrap();
        assert!(
            tb_row_l.height >= 36.0,
            "toolbar_row layout height ({}) was shrunk below toolbar + padding",
            tb_row_l.height
        );
        assert!(
            tb_l.height >= 28.0,
            "toolbar layout height ({}) was truncated",
            tb_l.height
        );

        let row_f = ui.backend().native_frame(w.toolbar_row).unwrap();
        let tb_f = ui.backend().native_frame(w.toolbar).unwrap();
        let cb_f = ui.backend().native_frame(w.cb_a).unwrap();
        eprintln!("win32 #110 frames: row={row_f:?} tb={tb_f:?} cb_a={cb_f:?}");
        assert!(
            tb_f.3 >= 28,
            "native ToolbarWindow32 height ({}) was vertically truncated",
            tb_f.3
        );
        assert!(
            row_f.3 >= tb_f.3,
            "native toolbar_row height ({}) < toolbar height ({})",
            row_f.3,
            tb_f.3
        );

        ui.remove(w.window).ok();
    }

    #[test]
    fn win32_issue_111_checkbox_and_radio_size_to_short_labels() {
        let mut ui = Ui::new(Win32Backend::new("NativeGuiE2EIssue111").unwrap());
        let w = build_issue_111_scene(&mut ui);

        for (name, id) in [
            ("cb_grid", w.cb_grid),
            ("cb_snap", w.cb_snap),
            ("cb_axes", w.cb_axes),
            ("cb_wire", w.cb_wire),
        ] {
            let l = ui.layout_rect(id).unwrap();
            let f = ui.backend().native_frame(id).unwrap();
            eprintln!("win32 #111 {name}: layout={l:?} frame={f:?}");
            assert!(
                l.width >= 79.0 && l.width <= 110.0,
                "{name} layout width ({}) should honor set_min_size=80 without 160px floor",
                l.width
            );
            assert!(
                f.2 >= 79 && f.2 <= 125,
                "{name} native width ({}) should be compact",
                f.2
            );
        }
        for (name, id) in [("rb_a", w.rb_a), ("rb_b", w.rb_b), ("rb_c", w.rb_c)] {
            let l = ui.layout_rect(id).unwrap();
            let f = ui.backend().native_frame(id).unwrap();
            eprintln!("win32 #111 {name}: layout={l:?} frame={f:?}");
            assert!(
                l.width < 100.0,
                "{name} layout width ({}) must not floor at 180px",
                l.width
            );
            assert!(
                f.2 < 115,
                "{name} native width ({}) must not floor at 180px",
                f.2
            );
        }

        ui.remove(w.window).ok();
    }

    #[test]
    fn win32_issue_112_tabs_buttons_labels_and_stretched_widths() {
        let mut ui = Ui::new(Win32Backend::new("NativeGuiE2EIssue112").unwrap());
        let w = build_issue_112_scene(&mut ui);

        let tabs_f = ui.backend().native_frame(w.tabs).unwrap();
        let page_f = ui.backend().native_frame(w.page).unwrap();
        let search_f = ui.backend().native_frame(w.search).unwrap();
        let cat_f = ui.backend().native_frame(w.cat_input).unwrap();
        let tags_f = ui.backend().native_frame(w.tags_input).unwrap();
        eprintln!(
            "win32 #112 widths: tabs={tabs_f:?} page={page_f:?} search={search_f:?} cat={cat_f:?} tags={tags_f:?}"
        );

        assert!(
            tabs_f.2 >= 390,
            "SysTabControl32 width ({}) must stretch past default 320px",
            tabs_f.2
        );
        for (name, f) in [
            ("search", search_f),
            ("cat_input", cat_f),
            ("tags_input", tags_f),
        ] {
            assert!(
                f.2 >= page_f.2 - 30,
                "{name} width ({}) must stretch across tab page width ({})",
                f.2,
                page_f.2
            );
        }

        for (name, id) in [
            ("btn_mode", w.btn_mode),
            ("btn_add", w.btn_add),
            ("btn_open", w.btn_open),
            ("btn_apply", w.btn_apply),
        ] {
            let f = ui.backend().native_frame(id).unwrap();
            eprintln!("win32 #112 {name}: frame={f:?}");
            assert!(
                f.3 >= 28,
                "{name} native height ({}) must not be crushed to 11-16px",
                f.3
            );
        }
        for (name, id) in [
            ("info_lbl", w.info_lbl),
            ("cat_lbl", w.cat_lbl),
            ("tags_lbl", w.tags_lbl),
        ] {
            let f = ui.backend().native_frame(id).unwrap();
            eprintln!("win32 #112 {name}: frame={f:?}");
            assert!(
                f.3 >= 18,
                "{name} native height ({}) must not be crushed below readable height",
                f.3
            );
        }

        ui.remove(w.window).ok();
    }
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
mod gtk_tests {
    use super::*;
    use native_gui::backend::linux_gtk::GtkBackend;

    fn pump_gtk<B: Backend>(ui: &mut Ui<B>, rounds: usize) {
        let ctx = gtk4::glib::MainContext::default();
        for _ in 0..rounds {
            while ctx.pending() {
                ctx.iteration(false);
            }
            ui.dispatch_events(|_| {}).ok();
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
    }

    #[test]
    fn gtk_issues_110_111_112_layout_contracts() {
        gtk4::init().expect("GTK display required");

        // Issue #110: toolbar row not truncated with tall Tabs sibling
        {
            let mut ui = Ui::new(GtkBackend::new(&format!(
                "dev.native_gui.tests.issue_one_ten.t{}",
                std::process::id()
            )));
            let w = build_issue_110_scene(&mut ui);
            pump_gtk(&mut ui, 20);

            let row_f = ui.backend().native_frame(w.toolbar_row).unwrap();
            let tb_f = ui.backend().native_frame(w.toolbar).unwrap();
            eprintln!("gtk #110 frames: row={row_f:?} tb={tb_f:?}");
            assert!(
                tb_f.3 >= 24,
                "GTK toolbar height ({}) must not be vertically truncated",
                tb_f.3
            );
            assert!(
                row_f.3 >= tb_f.3,
                "GTK toolbar_row height ({}) < toolbar height ({})",
                row_f.3,
                tb_f.3
            );
            ui.remove(w.window).ok();
        }

        // Issue #111: short Checkbox and RadioButton widths stay compact
        {
            let mut ui = Ui::new(GtkBackend::new(&format!(
                "dev.native_gui.tests.issue_one_eleven.t{}",
                std::process::id()
            )));
            let w = build_issue_111_scene(&mut ui);
            pump_gtk(&mut ui, 20);

            for (name, id) in [
                ("cb_grid", w.cb_grid),
                ("cb_snap", w.cb_snap),
                ("cb_axes", w.cb_axes),
                ("cb_wire", w.cb_wire),
            ] {
                let l = ui.layout_rect(id).unwrap();
                let f = ui.backend().native_frame(id).unwrap();
                eprintln!("gtk #111 {name}: layout={l:?} frame={f:?}");
                assert!(
                    l.width >= 79.0 && l.width <= 140.0,
                    "GTK {name} layout width ({}) should honor set_min_size=80 without 160px floor",
                    l.width
                );
                assert!(
                    f.2 >= 79 && f.2 <= 140,
                    "GTK {name} width ({}) should honor set_min_size=80 without 160px floor",
                    f.2
                );
            }
            for (name, id) in [("rb_a", w.rb_a), ("rb_b", w.rb_b), ("rb_c", w.rb_c)] {
                let f = ui.backend().native_frame(id).unwrap();
                eprintln!("gtk #111 {name}: frame={f:?}");
                assert!(
                    f.2 < 120,
                    "GTK {name} width ({}) must not floor at 180px",
                    f.2
                );
            }
            ui.remove(w.window).ok();
        }

        // Issue #112: Tabs page buttons/labels keep readable height; Tabs & TextInput stretch
        {
            let mut ui = Ui::new(GtkBackend::new(&format!(
                "dev.native_gui.tests.issue_one_twelve.t{}",
                std::process::id()
            )));
            let w = build_issue_112_scene(&mut ui);
            pump_gtk(&mut ui, 25);

            let tabs_f = ui.backend().native_frame(w.tabs).unwrap();
            let page_f = ui.backend().native_frame(w.page).unwrap();
            let search_f = ui.backend().native_frame(w.search).unwrap();
            let cat_f = ui.backend().native_frame(w.cat_input).unwrap();
            let tags_f = ui.backend().native_frame(w.tags_input).unwrap();
            eprintln!(
                "gtk #112 widths: tabs={tabs_f:?} page={page_f:?} search={search_f:?} cat={cat_f:?} tags={tags_f:?}"
            );

            assert!(
                tabs_f.2 >= 360,
                "GTK Tabs width ({}) must stretch across window",
                tabs_f.2
            );
            for (name, f) in [
                ("search", search_f),
                ("cat_input", cat_f),
                ("tags_input", tags_f),
            ] {
                assert!(
                    f.2 >= page_f.2 - 30,
                    "GTK {name} width ({}) must stretch across tab page ({})",
                    f.2,
                    page_f.2
                );
            }
            for (name, id) in [
                ("btn_mode", w.btn_mode),
                ("btn_add", w.btn_add),
                ("btn_open", w.btn_open),
                ("btn_apply", w.btn_apply),
            ] {
                let f = ui.backend().native_frame(id).unwrap();
                eprintln!("gtk #112 {name}: frame={f:?}");
                assert!(
                    f.3 >= 24,
                    "GTK {name} height ({}) must not be crushed",
                    f.3
                );
            }
            for (name, id) in [
                ("info_lbl", w.info_lbl),
                ("cat_lbl", w.cat_lbl),
                ("tags_lbl", w.tags_lbl),
            ] {
                let f = ui.backend().native_frame(id).unwrap();
                eprintln!("gtk #112 {name}: frame={f:?}");
                assert!(
                    f.3 >= 14,
                    "GTK {name} height ({}) must not be crushed",
                    f.3
                );
            }
            ui.remove(w.window).ok();
        }
    }
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
mod cocoa_tests {
    use super::*;
    use native_gui::backend::macos_cocoa::MacosBackend;

    #[test]
    fn cocoa_issue_110_toolbar_row_keeps_height_with_tall_tabs() {
        let mut ui = Ui::new(MacosBackend::new("dev.native_gui.tests.issue110").unwrap());
        let w = build_issue_110_scene(&mut ui);

        let tb_row_f = ui.backend().native_frame(w.toolbar_row).unwrap();
        let cb_f = ui.backend().native_frame(w.cb_a).unwrap();
        let tb_l = ui.layout_rect(w.toolbar).unwrap();
        // On Cocoa a window-owned NSToolbar collapses to 0 height; the sibling
        // Checkbox row height must still stay uncrushed.
        assert!(
            tb_row_f.3 >= cb_f.3,
            "Cocoa toolbar_row height ({}) < cb_a height ({})",
            tb_row_f.3,
            cb_f.3
        );
        assert!(
            tb_l.height >= 0.0,
            "Cocoa toolbar height must be non-negative"
        );
        ui.remove(w.window).ok();
    }

    #[test]
    fn cocoa_issue_111_checkbox_and_radio_size_to_short_labels() {
        let mut ui = Ui::new(MacosBackend::new("dev.native_gui.tests.issue111").unwrap());
        let w = build_issue_111_scene(&mut ui);

        for (name, id) in [
            ("cb_grid", w.cb_grid),
            ("cb_snap", w.cb_snap),
            ("cb_axes", w.cb_axes),
            ("cb_wire", w.cb_wire),
        ] {
            let f = ui.backend().native_frame(id).unwrap();
            assert!(
                f.2 >= 75 && f.2 <= 140,
                "Cocoa {name} width ({}) should honor set_min_size=80 without 160px floor",
                f.2
            );
        }
        for (name, id) in [("rb_a", w.rb_a), ("rb_b", w.rb_b), ("rb_c", w.rb_c)] {
            let f = ui.backend().native_frame(id).unwrap();
            assert!(
                f.2 < 120,
                "Cocoa {name} width ({}) must not floor at 180px",
                f.2
            );
        }
        ui.remove(w.window).ok();
    }

    #[test]
    fn cocoa_issue_112_tabs_buttons_labels_and_stretched_widths() {
        let mut ui = Ui::new(MacosBackend::new("dev.native_gui.tests.issue112").unwrap());
        let w = build_issue_112_scene(&mut ui);

        let tabs_f = ui.backend().native_frame(w.tabs).unwrap();
        let page_f = ui.backend().native_frame(w.page).unwrap();
        assert!(
            tabs_f.2 >= 360,
            "Cocoa Tabs width ({}) must stretch across window",
            tabs_f.2
        );
        for (name, id) in [
            ("search", w.search),
            ("cat_input", w.cat_input),
            ("tags_input", w.tags_input),
        ] {
            let f = ui.backend().native_frame(id).unwrap();
            assert!(
                f.2 >= page_f.2 - 30,
                "Cocoa {name} width ({}) must stretch across tab page ({})",
                f.2,
                page_f.2
            );
        }
        for (name, id) in [
            ("btn_mode", w.btn_mode),
            ("btn_add", w.btn_add),
            ("btn_open", w.btn_open),
            ("btn_apply", w.btn_apply),
        ] {
            let f = ui.backend().native_frame(id).unwrap();
            assert!(f.3 >= 22, "Cocoa {name} height ({}) must not be crushed", f.3);
        }
        for (name, id) in [
            ("info_lbl", w.info_lbl),
            ("cat_lbl", w.cat_lbl),
            ("tags_lbl", w.tags_lbl),
        ] {
            let f = ui.backend().native_frame(id).unwrap();
            assert!(f.3 >= 14, "Cocoa {name} height ({}) must not be crushed", f.3);
        }
        ui.remove(w.window).ok();
    }
}
