//! Cross-platform E2E contract tests for issues #115–#121 and #124–#128.
//!
//! Each contract runs through the shared `Ui<B>` API so running this suite on
//! macOS (`cocoa-backend`), Linux (`gtk-backend`), Windows (`windows-backend`),
//! or Mock immediately surfaces any equivalent regression on that platform.
//!
//! Run on every backend:
//! - Mock: `cargo test -p native-gui --test issues_114_128`
//! - Win32: `cargo test -p native-gui --features windows-backend --test issues_114_128`
//! - GTK4 (Linux/WSL): `cargo test -p native-gui --features gtk-backend --test issues_114_128`
//! - Cocoa (macOS): `cargo test -p native-gui --features cocoa-backend --test issues_114_128`
//!
//! Note: #114 was a Win32-only internal message-ID collision (`WM_TASK_WAKE` vs
//! `WM_BRIDGED_HSCROLL`) and is covered in `native-gui-win32` unit tests.

use native_gui::{
    validate_external_url, Backend, ColumnSizingMode, ColumnSpec, ContainerDirection,
    DialogOptions, FileDialog, FontDescriptor, FontWeight, GuiError, IconRole, ScrollPolicy,
    ThemeMode, Ui, WidgetKind,
};

fn assert_issue_115_text_input_stretch_in_vertical_container<B: Backend>(ui: &mut Ui<B>) {
    let win = ui.create(WidgetKind::Window, Some("Issue 115")).unwrap();
    ui.set_size(win, 480, 260).unwrap();

    let vroot = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(vroot, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(vroot, 12).unwrap();
    ui.set_container_gap(vroot, 8).unwrap();

    let input = ui.create(WidgetKind::TextInput, Some("")).unwrap();
    ui.attach(vroot, input).unwrap();

    let hrow = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(hrow, ContainerDirection::Horizontal)
        .unwrap();
    let h_input = ui.create(WidgetKind::TextInput, Some("")).unwrap();
    let h_btn = ui.create(WidgetKind::Button, Some("Go")).unwrap();
    ui.attach(hrow, h_input).unwrap();
    ui.attach(hrow, h_btn).unwrap();
    ui.attach(vroot, hrow).unwrap();
    ui.attach(win, vroot).unwrap();

    ui.set_layout_root(win).unwrap();
    ui.compute_layout(win, 480.0, 260.0).unwrap();

    let v_rect = ui.layout_rect(input).unwrap();
    let h_rect = ui.layout_rect(h_input).unwrap();
    assert!(
        v_rect.width >= 400.0,
        "TextInput in vertical container should stretch (got width {})",
        v_rect.width
    );
    assert!(
        h_rect.width < v_rect.width,
        "TextInput in horizontal row ({}) should not be forced wider than vertical sibling ({})",
        h_rect.width,
        v_rect.width
    );

    ui.remove(win).ok();
}

fn assert_issue_116_icon_only_button_compact<B: Backend>(ui: &mut Ui<B>) {
    let win = ui.create(WidgetKind::Window, Some("Issue 116")).unwrap();
    ui.set_size(win, 480, 200).unwrap();

    let row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(row, 8).unwrap();

    let icon_btn = ui.create(WidgetKind::Button, Some("")).unwrap();
    ui.set_icon(icon_btn, Some(IconRole::Refresh)).unwrap();
    let text_btn = ui
        .create(WidgetKind::Button, Some("Refresh All Documents"))
        .unwrap();
    ui.attach(row, icon_btn).unwrap();
    ui.attach(row, text_btn).unwrap();
    ui.attach(win, row).unwrap();

    ui.set_layout_root(win).unwrap();
    ui.compute_layout(win, 480.0, 200.0).unwrap();

    let icon_rect = ui.layout_rect(icon_btn).unwrap();
    let text_rect = ui.layout_rect(text_btn).unwrap();
    assert!(
        icon_rect.width > 0.0 && icon_rect.height > 0.0,
        "icon-only Button must have positive bounds ({icon_rect:?})"
    );
    assert!(
        icon_rect.width <= text_rect.width,
        "icon-only Button width ({}) should be compact compared to text button ({})",
        icon_rect.width,
        text_rect.width
    );

    ui.remove(win).ok();
}

fn assert_issue_117_password_mode<B: Backend>(ui: &mut Ui<B>) {
    let win = ui.create(WidgetKind::Window, Some("Issue 117")).unwrap();
    let input = ui.create(WidgetKind::TextInput, Some("secret")).unwrap();
    let label = ui.create(WidgetKind::Label, Some("not a password")).unwrap();
    ui.attach(win, input).unwrap();
    ui.attach(win, label).unwrap();

    assert!(!ui.is_password_mode(input));
    ui.set_password_mode(input, true).unwrap();
    assert!(ui.is_password_mode(input));
    ui.set_password_mode(input, false).unwrap();
    assert!(!ui.is_password_mode(input));

    assert!(matches!(
        ui.set_password_mode(label, true),
        Err(GuiError::UnsupportedWidget(_))
    ));

    ui.remove(win).ok();
}

fn assert_issue_118_scroll_container_form_defaults<B: Backend>(ui: &mut Ui<B>) {
    let win = ui.create(WidgetKind::Window, Some("Issue 118")).unwrap();
    ui.set_size(win, 460, 240).unwrap();

    let scroll = ui
        .create_scroll_container(ContainerDirection::Vertical, ScrollPolicy::VerticalOnly)
        .unwrap();
    ui.set_container_padding(scroll, 12).unwrap();
    ui.set_container_gap(scroll, 8).unwrap();

    let mut rows = Vec::new();
    for i in 0..10 {
        let lbl = ui
            .create(WidgetKind::Label, Some(&format!("Form Row {i}")))
            .unwrap();
        ui.set_min_size(lbl, 380, 32).unwrap();
        ui.attach(scroll, lbl).unwrap();
        rows.push(lbl);
    }
    ui.attach(win, scroll).unwrap();
    ui.set_layout_root(win).unwrap();
    ui.compute_layout(win, 460.0, 240.0).unwrap();

    for (i, row) in rows.iter().enumerate() {
        let r = ui.layout_rect(*row).unwrap();
        assert!(
            r.height >= 31.0,
            "vertical scroll container row {i} must not shrink below min_size 32 (got {})",
            r.height
        );
    }

    ui.remove(win).ok();
}

fn assert_issue_119_dialog_helpers<B: Backend>(ui: &mut Ui<B>) {
    let owner = ui.create(WidgetKind::Window, Some("Owner")).unwrap();
    ui.set_size(owner, 640, 480).unwrap();

    let opts = DialogOptions {
        title: "Settings".to_owned(),
        size: (360, 220),
        min_size: Some((300, 180)),
        modal: true,
        center_on_owner: true,
        close_guard: false,
        resizable: true,
    };
    let dialog = ui.create_dialog(owner, opts).unwrap();
    ui.center_window_on(dialog, owner).unwrap();
    ui.present_dialog(dialog).unwrap();

    ui.remove(dialog).ok();
    ui.remove(owner).ok();
}

fn assert_issue_120_column_spec_and_auto_size<B: Backend>(ui: &mut Ui<B>) {
    let win = ui.create(WidgetKind::Window, Some("Issue 120")).unwrap();
    ui.set_size(win, 600, 320).unwrap();

    let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
    ui.set_size(grid, 560, 260).unwrap();
    ui.attach(win, grid).unwrap();

    let cols = vec![
        ColumnSpec::new("ID").with_min_width(50),
        ColumnSpec::new("Name")
            .with_min_width(100)
            .with_flex_grow(1.0),
        ColumnSpec::new("Status").with_min_width(70),
    ];
    ui.set_data_grid_columns(grid, &cols).unwrap();
    ui.set_data_grid_rows(
        grid,
        &[
            vec!["1".into(), "Alpha Item".into(), "Active".into()],
            vec!["2".into(), "A Significantly Longer Name".into(), "Done".into()],
        ],
    )
    .unwrap();

    for mode in [
        ColumnSizingMode::Header,
        ColumnSizingMode::HeaderAndSample { max_sample: 2 },
        ColumnSizingMode::AllContent,
    ] {
        ui.auto_size_data_grid_columns(grid, mode).unwrap();
    }

    ui.remove(win).ok();
}

fn assert_issue_121_url_validation_and_link_auto_open<B: Backend>(ui: &mut Ui<B>) {
    assert!(validate_external_url("https://example.com/docs").is_ok());
    assert!(validate_external_url("http://localhost:8080/health").is_ok());
    assert!(validate_external_url("").is_err());
    assert!(validate_external_url("javascript:alert(1)").is_err());
    assert!(validate_external_url("file:///etc/passwd").is_err());
    assert!(validate_external_url("-flag").is_err());
    assert!(validate_external_url("https://example.com/bad url").is_err());

    let win = ui.create(WidgetKind::Window, Some("Issue 121")).unwrap();
    let link = ui
        .create(WidgetKind::LinkLabel, Some("https://example.com"))
        .unwrap();
    let label = ui.create(WidgetKind::Label, Some("plain")).unwrap();
    ui.attach(win, link).unwrap();
    ui.attach(win, label).unwrap();

    ui.set_link_auto_open(link, true).unwrap();
    ui.set_link_auto_open(link, false).unwrap();
    assert!(matches!(
        ui.set_link_auto_open(label, true),
        Err(GuiError::UnsupportedWidget(_))
    ));

    ui.remove(win).ok();
}

fn assert_issue_124_monospace_across_theme_modes<B: Backend>(ui: &mut Ui<B>) {
    let win = ui.create(WidgetKind::Window, Some("Issue 124")).unwrap();
    let label = ui
        .create(WidgetKind::Label, Some("ColA  ColB\niii   1\nwww   1"))
        .unwrap();
    ui.attach(win, label).unwrap();

    ui.set_monospace(label, true).unwrap();
    let _ = ui.set_theme_mode(ThemeMode::Light);
    let _ = ui.set_theme_mode(ThemeMode::Dark);
    ui.set_monospace(label, false).unwrap();

    ui.set_monospace(label, true).unwrap();
    let custom = FontDescriptor {
        family: "monospace".to_owned(),
        size_pt: 11.0,
        weight: FontWeight::Regular,
        italic: false,
    };
    let _ = ui.set_font(label, Some(&custom));
    let _ = ui.set_theme_mode(ThemeMode::Light);

    ui.remove(win).ok();
}

fn assert_issue_125_combobox_in_scroll_container<B: Backend>(ui: &mut Ui<B>) {
    let win = ui.create(WidgetKind::Window, Some("Issue 125")).unwrap();
    ui.set_size(win, 460, 240).unwrap();

    let scroll = ui
        .create_scroll_container(ContainerDirection::Vertical, ScrollPolicy::VerticalOnly)
        .unwrap();
    let combo = ui
        .create_combo_box(&["Option A", "Option B", "Option C"])
        .unwrap();
    ui.set_selected_index(combo, 0).unwrap();
    ui.attach(scroll, combo).unwrap();
    for i in 0..10 {
        let lbl = ui
            .create(WidgetKind::Label, Some(&format!("Spacer {i}")))
            .unwrap();
        ui.set_min_size(lbl, 380, 32).unwrap();
        ui.attach(scroll, lbl).unwrap();
    }
    ui.attach(win, scroll).unwrap();
    ui.set_layout_root(win).unwrap();
    ui.compute_layout(win, 460.0, 240.0).unwrap();

    let r = ui.layout_rect(combo).unwrap();
    assert!(r.width > 0.0 && r.height > 0.0);

    ui.remove(win).ok();
}

fn assert_issue_126_and_127_resize_and_split_pane_ratio<B: Backend>(ui: &mut Ui<B>) {
    let win = ui.create(WidgetKind::Window, Some("Issues 126 & 127")).unwrap();
    ui.set_size(win, 640, 360).unwrap();

    let split = ui
        .create_with(WidgetKind::SplitPane, |s| {
            s.split_ratio = Some(65);
        })
        .unwrap();
    ui.set_container_direction(split, ContainerDirection::Horizontal)
        .unwrap();
    let left = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_min_size(left, 120, 120).unwrap();
    let right = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_min_size(right, 120, 120).unwrap();
    ui.attach(split, left).unwrap();
    ui.attach(split, right).unwrap();
    ui.attach(win, split).unwrap();

    ui.set_layout_root(win).unwrap();
    ui.compute_layout(win, 640.0, 360.0).unwrap();
    let before_left = ui.layout_rect(left).unwrap();

    // #126: resize window wider and ensure layout expands.
    ui.set_size(win, 900, 360).unwrap();
    ui.compute_layout(win, 900.0, 360.0).unwrap();
    let after_resize_split = ui.layout_rect(split).unwrap();
    assert!(
        after_resize_split.width >= 880.0,
        "SplitPane should expand on window resize (got {})",
        after_resize_split.width
    );

    // #127: update split ratio dynamically and ensure left pane moves.
    ui.set_split_ratio(split, 35).unwrap();
    ui.compute_layout(win, 900.0, 360.0).unwrap();
    let after_ratio_left = ui.layout_rect(left).unwrap();
    assert!(
        after_ratio_left.width >= 119.0 && after_ratio_left.width != before_left.width,
        "SplitPane left pane should respond to set_split_ratio(35) (before={}, after={})",
        before_left.width,
        after_ratio_left.width
    );

    ui.remove(win).ok();
}

fn assert_issue_128_file_dialog_validation<B: Backend>(ui: &mut Ui<B>) {
    let valid_open = FileDialog::open()
        .title("Select File")
        .filter("Text", &["*.txt", "*.md"]);
    assert!(valid_open.validate().is_ok());
    assert!(FileDialog::open_multiple().validate().is_ok());
    assert!(FileDialog::save()
        .suggested_name("out.json")
        .filter("JSON", &["*.json"])
        .validate()
        .is_ok());
    assert!(FileDialog::pick_folder().title("Pick Folder").validate().is_ok());

    let bad = FileDialog::open().title("bad\0title");
    assert!(ui.show_file_dialog(bad).is_err());
}

fn run_all_cross_platform_contracts<B: Backend>(ui: &mut Ui<B>) {
    assert_issue_115_text_input_stretch_in_vertical_container(ui);
    assert_issue_116_icon_only_button_compact(ui);
    assert_issue_117_password_mode(ui);
    assert_issue_118_scroll_container_form_defaults(ui);
    assert_issue_119_dialog_helpers(ui);
    assert_issue_120_column_spec_and_auto_size(ui);
    assert_issue_121_url_validation_and_link_auto_open(ui);
    assert_issue_124_monospace_across_theme_modes(ui);
    assert_issue_125_combobox_in_scroll_container(ui);
    assert_issue_126_and_127_resize_and_split_pane_ratio(ui);
    assert_issue_128_file_dialog_validation(ui);
}

#[test]
fn mock_issues_115_128_contracts() {
    let mut ui = Ui::new(native_gui::backend::mock::MockBackend::with_natural_sizes());
    run_all_cross_platform_contracts(&mut ui);
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
mod win32_tests {
    use super::*;
    use native_gui::backend::windows_win32::Win32Backend;

    #[test]
    fn win32_issues_115_128_contracts() {
        let mut ui = Ui::new(Win32Backend::new("Issues115_128Win32").unwrap());
        run_all_cross_platform_contracts(&mut ui);
    }
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
mod gtk_tests {
    use super::*;
    use native_gui::backend::linux_gtk::GtkBackend;

    #[test]
    fn gtk_issues_115_128_contracts() {
        let mut ui = Ui::new(GtkBackend::new("dev.native_gui.tests.issues115_128"));
        run_all_cross_platform_contracts(&mut ui);
    }
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
mod cocoa_tests {
    use super::*;
    use native_gui::backend::macos_cocoa::MacosBackend;

    #[test]
    fn cocoa_issues_115_128_contracts() {
        let mut ui = Ui::new(MacosBackend::new("dev.native_gui.tests.issues115_128").unwrap());
        run_all_cross_platform_contracts(&mut ui);
    }
}
