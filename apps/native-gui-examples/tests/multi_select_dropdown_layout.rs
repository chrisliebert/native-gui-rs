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
use native_gui::{ContainerDirection, Ui, WidgetKind};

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
