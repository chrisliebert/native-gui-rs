//! Headless twin of `gui_multi_select_dropdown.rs`.

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent, WidgetKind};

#[path = "common/multi_select_dropdown_core.rs"]
mod multi_select_dropdown_core;

use multi_select_dropdown_core::MultiSelectDropdown;

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.attach(window, container).expect("attach container");

    let options = &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"];
    let mut multi_select =
        MultiSelectDropdown::new(&mut ui, container, options).expect("multi select dropdown");

    assert_eq!(multi_select.items.len(), 6);
    assert_eq!(multi_select.selected_items(&ui).len(), 0);

    // Initial state: dropdown starts collapsed, popup is hidden
    assert!(!multi_select.is_open, "dropdown starts closed");
    assert!(!ui.is_visible(multi_select.popup), "popup container is hidden initially");

    // Click button to open dropdown
    let click_open = UiEvent::Clicked {
        widget_id: multi_select.button,
    };
    multi_select
        .handle_event(&mut ui, &click_open)
        .expect("handle click open");
    assert!(multi_select.is_open, "dropdown is open after click");
    assert!(ui.is_visible(multi_select.popup), "popup container is visible when open");
    let btn_text = ui
        .widget(multi_select.button)
        .and_then(|w| w.text.as_deref())
        .unwrap_or_default();
    assert!(btn_text.contains('▲'), "button arrow flips to up when open: {btn_text}");

    // Simulate checking Rust and Go
    let rust_id = multi_select.items[0].0;
    let go_id = multi_select.items[3].0;

    let toggle_rust = UiEvent::Toggled {
        widget_id: rust_id,
        checked: true,
    };
    let res = multi_select
        .handle_event(&mut ui, &toggle_rust)
        .expect("handle toggle rust");
    assert_eq!(res, Some(vec!["Rust".to_string()]));

    let toggle_go = UiEvent::Toggled {
        widget_id: go_id,
        checked: true,
    };
    let res = multi_select
        .handle_event(&mut ui, &toggle_go)
        .expect("handle toggle go");
    assert_eq!(res, Some(vec!["Rust".to_string(), "Go".to_string()]));

    let selected = multi_select.selected_items(&ui);
    assert_eq!(selected, vec!["Rust".to_string(), "Go".to_string()]);
    let btn_text = ui
        .widget(multi_select.button)
        .and_then(|w| w.text.as_deref())
        .unwrap_or_default();
    assert!(btn_text.contains("2 selected"), "button reflects selection count: {btn_text}");
    assert!(btn_text.contains('▲'), "button retains up arrow while open: {btn_text}");

    // Click button to close dropdown
    let click_close = UiEvent::Clicked {
        widget_id: multi_select.button,
    };
    multi_select
        .handle_event(&mut ui, &click_close)
        .expect("handle click close");
    assert!(!multi_select.is_open, "dropdown is closed after second click");
    assert!(!ui.is_visible(multi_select.popup), "popup container is hidden when closed");
    let btn_text = ui
        .widget(multi_select.button)
        .and_then(|w| w.text.as_deref())
        .unwrap_or_default();
    assert!(btn_text.contains('▼'), "button arrow flips to down when closed: {btn_text}");
    assert!(btn_text.contains("2 selected"), "selection count retained after close: {btn_text}");

    ui.show(window).expect("show window");
    println!(
        "Mock MultiSelectDropdown OK: created {} widgets, {} selected, open/close toggle verified",
        ui.widget_count(),
        selected.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_multi_select_dropdown_lifecycle() {
        main();
    }
}
