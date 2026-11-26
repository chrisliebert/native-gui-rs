//! The multi-select launcher keeps its whole label in the example's window.
//!
//! r6b book review: the Windows capture squeezed the toggle to
//! "lect options... (2 selected)" with no arrow. Chris's Search and Select
//! redesign (4abb2876, b4f4a794) puts the field and the " (n selected) ▼ "
//! launcher on one row; this test keeps that row from squeezing the
//! launcher and keeps the status line inside the window. The window is
//! 440x480 so GTK's taller checkbox rows still show the sixth option (B-1597).

#[path = "../examples/common/multi_select_dropdown_core.rs"]
#[allow(dead_code)]
mod multi_select_dropdown_core;

use multi_select_dropdown_core::MultiSelectDropdown;
use native_gui::backend::mock::MockBackend;
use native_gui::{Backend, ContainerDirection, Ui, WidgetKind};

#[test]
fn toggle_button_is_never_squeezed_below_its_label() {
    let mut ui = Ui::new(MockBackend::with_natural_sizes());
    let window = ui
        .create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(container, 12).unwrap();
    ui.set_container_gap(container, 8).unwrap();
    let title = ui
        .create(WidgetKind::Label, Some("Select Programming Languages:"))
        .unwrap();
    ui.attach(container, title).unwrap();
    let options = &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"];
    let dropdown = MultiSelectDropdown::new(&mut ui, container, options).unwrap();
    let status = ui
        .create(WidgetKind::Label, Some("Current selection: Rust, Python"))
        .unwrap();
    ui.attach(container, status).unwrap();
    ui.attach(window, container).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 440, 480).unwrap();
    dropdown
        .sync_button_summary(&mut ui, &["Rust".to_string(), "Python".to_string()])
        .unwrap();
    ui.compute_layout(window, 440.0, 480.0).unwrap();

    let spec = ui.widget(dropdown.button).expect("button spec").clone();
    let (natural_width, _) = MockBackend::mock_natural_size(&spec).expect("button natural size");
    let (width, _) = spec.size.expect("button laid out");
    assert!(
        width >= natural_width,
        "toggle squeezed to {width}px, its label needs {natural_width}px"
    );
    let search = ui.widget(dropdown.search_input).expect("search spec");
    let (search_width, _) = search.size.expect("search laid out");
    assert!(search_width > 0, "search field keeps its own row");

    // The open list (NATIVE_GUI_DROPDOWN_OPEN=1 in captures) and the status
    // line still fit the 320 px window with the stacked field.
    ui.show(dropdown.popup).unwrap();
    ui.compute_layout(window, 440.0, 480.0).unwrap();
    let mut bottom = ui
        .widget(status)
        .and_then(|s| s.size)
        .expect("status size")
        .1;
    let mut cursor = Some(status);
    while let Some(id) = cursor.filter(|id| *id != window) {
        let spec = ui.widget(id).expect("spec");
        bottom += spec.position.unwrap_or((0, 0)).1;
        cursor = spec.parent;
    }
    assert!(
        bottom <= 480,
        "status line falls off the window: bottom {bottom}px"
    );
}

#[test]
fn mock_backend_starts_collapsed_with_desktop_spacing_even_under_tui_feature() {
    let mut ui = Ui::new(MockBackend::with_natural_sizes());
    let window = ui
        .create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .unwrap();
    ui.attach(window, container).unwrap();

    let options = &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"];
    let dropdown = MultiSelectDropdown::new(&mut ui, container, options).unwrap();

    assert_eq!(ui.backend().backend_name(), "mock");
    assert!(!dropdown.is_open, "MockBackend starts collapsed");
    assert!(
        !ui.is_visible(dropdown.popup),
        "popup is hidden initially on MockBackend"
    );
    let popup_spec = ui.widget(dropdown.popup).expect("popup spec");
    assert_eq!(popup_spec.container_padding, Some(6));
    assert_eq!(popup_spec.container_gap, Some(4));

    // NATIVE_GUI_DROPDOWN_OPEN=1 override still forces the popover open on MockBackend.
    let opened =
        MultiSelectDropdown::new_with_open_override(&mut ui, container, options, Some("1"))
            .unwrap();
    assert!(opened.is_open);
    assert!(ui.is_visible(opened.popup));
    let opened_popup = ui.widget(opened.popup).expect("opened popup spec");
    assert_eq!(opened_popup.container_padding, Some(6));
    assert_eq!(opened_popup.container_gap, Some(4));
}

#[cfg(all(not(target_arch = "wasm32"), feature = "tui-backend"))]
#[test]
fn tui_backend_starts_expanded_with_zero_spacing_and_fits_80x24() {
    let mut ui = Ui::new(native_gui_tui::TuiBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .unwrap();
    let (padding, gap) = if ui.backend().backend_name() == "tui" {
        (0, 0)
    } else {
        (12, 8)
    };
    ui.set_container_padding(container, padding).unwrap();
    ui.set_container_gap(container, gap).unwrap();

    let title = ui
        .create(WidgetKind::Label, Some("Select Programming Languages:"))
        .unwrap();
    ui.attach(container, title).unwrap();

    let options = &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"];
    let dropdown =
        MultiSelectDropdown::new_with_open_override(&mut ui, container, options, None).unwrap();
    assert!(dropdown.is_open, "TuiBackend starts expanded");
    assert!(
        ui.is_visible(dropdown.popup),
        "popup is visible initially on TuiBackend"
    );
    let popup_spec = ui.widget(dropdown.popup).expect("popup spec");
    assert_eq!(popup_spec.container_padding, Some(0));
    assert_eq!(popup_spec.container_gap, Some(0));

    let status = ui
        .create(WidgetKind::Label, Some("Current selection: Rust, Python"))
        .unwrap();
    ui.attach(container, status).unwrap();
    ui.attach(window, container).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 440, 480).unwrap();
    ui.show(window).unwrap();

    ui.set_checked(dropdown.items[0].0, true).unwrap();
    ui.set_checked(dropdown.items[2].0, true).unwrap();
    let initial = dropdown.selected_items(&ui);
    dropdown.sync_button_summary(&mut ui, &initial).unwrap();

    native_gui_tui::TuiBackend::constrain_root_layout(&mut ui, window).unwrap();
    ui.compute_layout_if_dirty();
    let backend = ui.backend_mut();
    backend.render();
    backend.render();
    assert_eq!(backend.cols(), 80);
    assert_eq!(backend.rows(), 24);
    assert!(
        backend.overprinted_siblings().is_empty(),
        "TUI layout overprinted siblings: {:?}",
        backend.overprinted_siblings()
    );
    let text = backend.frame().text();
    assert_eq!(text.lines().count(), 24);
    for expected in [
        "Select Programming Languages:",
        "Search and Select: Options",
        "Rust",
        "TypeScript",
        "Python",
        "Go",
        "C++",
        "Zig",
        "Apply",
        "Cancel",
        "Current selection: Rust, Python",
    ] {
        assert!(
            text.contains(expected),
            "TUI 80x24 frame missing '{expected}':\n{text}"
        );
    }
}
