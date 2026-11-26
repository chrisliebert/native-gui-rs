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
    assert_eq!(multi_select.query, "");

    // Verify search input was created with placeholder
    assert!(
        ui.widget(multi_select.search_input).is_some(),
        "search input widget exists"
    );
    assert_eq!(
        ui.widget(multi_select.search_input)
            .and_then(|w| w.placeholder_text.as_deref()),
        Some("Type options (e.g. Zig, Go)..."),
        "search input placeholder is configured"
    );

    // Initial state: dropdown starts collapsed, popup is hidden with desktop spacing
    assert!(!multi_select.is_open, "dropdown starts closed");
    assert!(
        !ui.is_visible(multi_select.popup),
        "popup container is hidden initially"
    );
    let popup_spec = ui.widget(multi_select.popup).expect("popup spec");
    assert_eq!(
        popup_spec.container_padding,
        Some(6),
        "MockBackend keeps desktop popup padding even with tui-backend compiled"
    );
    assert_eq!(
        popup_spec.container_gap,
        Some(4),
        "MockBackend keeps desktop popup gap even with tui-backend compiled"
    );

    // Click button to open dropdown
    let click_open = UiEvent::Clicked {
        widget_id: multi_select.button,
    };
    multi_select
        .handle_event(&mut ui, &click_open)
        .expect("handle click open");
    assert!(multi_select.is_open, "dropdown is open after click");
    assert!(
        ui.is_visible(multi_select.popup),
        "popup container is visible when open"
    );
    assert_eq!(
        ui.focused(),
        Some(multi_select.filter_input),
        "filter input is focused on open"
    );
    let btn_text = ui
        .widget(multi_select.button)
        .and_then(|w| w.text.as_deref())
        .unwrap_or_default();
    assert!(
        btn_text.contains('▲'),
        "button arrow flips to up when open: {btn_text}"
    );
    assert_eq!(multi_select.visible_items(&ui).len(), 6);

    // Test OAF LOV Table Actions: Select All
    let click_select_all = UiEvent::Clicked {
        widget_id: multi_select.select_all_btn,
    };
    let res = multi_select
        .handle_event(&mut ui, &click_select_all)
        .expect("handle select all");
    assert_eq!(res.as_ref().map(|v| v.len()), Some(6));
    assert_eq!(multi_select.selected_items(&ui).len(), 6);

    // Test OAF LOV Table Actions: Select None
    let click_clear_all = UiEvent::Clicked {
        widget_id: multi_select.clear_all_btn,
    };
    let res = multi_select
        .handle_event(&mut ui, &click_clear_all)
        .expect("handle select none");
    assert_eq!(res.as_ref().map(|v| v.len()), Some(0));
    assert_eq!(multi_select.selected_items(&ui).len(), 0);

    // Filter by "yt" -> only "Python" visible
    let text_yt = UiEvent::TextChanged {
        widget_id: multi_select.filter_input,
        text: "yt".to_string(),
    };
    multi_select
        .handle_event(&mut ui, &text_yt)
        .expect("handle filter yt");
    assert_eq!(multi_select.query, "yt");
    assert_eq!(multi_select.visible_items(&ui), vec!["Python".to_string()]);

    // Reset filter via Reset button -> all 6 visible
    let click_reset = UiEvent::Clicked {
        widget_id: multi_select.clear_filter_btn,
    };
    multi_select
        .handle_event(&mut ui, &click_reset)
        .expect("handle clear filter");
    assert_eq!(multi_select.query, "");
    assert_eq!(multi_select.visible_items(&ui).len(), 6);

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

    // Filter by "o" -> matches Python, Go. Rust is filtered out.
    multi_select.filter(&mut ui, "o").expect("filter by o");
    assert_eq!(
        multi_select.visible_items(&ui),
        vec!["Python".to_string(), "Go".to_string()]
    );
    // Even though Rust is filtered out, selected_items still includes Rust
    assert_eq!(multi_select.selected_items(&ui), vec!["Rust".to_string()]);

    // Check Go while filtered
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
    assert!(
        btn_text.contains("2 selected"),
        "button reflects selection count: {btn_text}"
    );
    assert!(
        btn_text.contains('▲'),
        "button retains up arrow while open: {btn_text}"
    );

    // Clear filter programmatically
    multi_select.clear_filter(&mut ui).expect("clear filter");
    assert_eq!(multi_select.visible_items(&ui).len(), 6);
    assert_eq!(multi_select.query, "");
    assert_eq!(
        ui.widget(multi_select.search_input)
            .and_then(|w| w.text.as_deref()),
        Some("")
    );
    assert_eq!(
        multi_select.selected_items(&ui),
        vec!["Rust".to_string(), "Go".to_string()]
    );

    // Click button to close dropdown
    let click_close = UiEvent::Clicked {
        widget_id: multi_select.button,
    };
    multi_select
        .handle_event(&mut ui, &click_close)
        .expect("handle click close");
    assert!(
        !multi_select.is_open,
        "dropdown is closed after second click"
    );
    assert!(
        !ui.is_visible(multi_select.popup),
        "popup container is hidden when closed"
    );
    let btn_text = ui
        .widget(multi_select.button)
        .and_then(|w| w.text.as_deref())
        .unwrap_or_default();
    assert!(
        btn_text.contains('▼'),
        "button arrow flips to down when closed: {btn_text}"
    );
    assert!(
        btn_text.contains("2 selected"),
        "selection count retained after close: {btn_text}"
    );

    // Test OAF Apply (done_btn) closes popover and focuses search_input
    multi_select
        .handle_event(&mut ui, &click_open)
        .expect("re-open for apply test");
    assert!(multi_select.is_open);
    let click_done = UiEvent::Clicked {
        widget_id: multi_select.done_btn,
    };
    let res = multi_select
        .handle_event(&mut ui, &click_done)
        .expect("handle done/apply");
    assert!(!multi_select.is_open, "dropdown closed on Apply");
    assert_eq!(res, Some(vec!["Rust".to_string(), "Go".to_string()]));
    assert_eq!(ui.focused(), Some(multi_select.search_input));

    // Test OAF Cancel (cancel_btn) closes popover without returning selection
    multi_select
        .handle_event(&mut ui, &click_open)
        .expect("re-open for cancel test");
    assert!(multi_select.is_open);
    let click_cancel = UiEvent::Clicked {
        widget_id: multi_select.cancel_btn,
    };
    let res = multi_select
        .handle_event(&mut ui, &click_cancel)
        .expect("handle cancel");
    assert!(!multi_select.is_open, "dropdown closed on Cancel");
    assert_eq!(res, None);
    assert_eq!(ui.focused(), Some(multi_select.search_input));

    // --- Oracle OAF LOV fast form-entry keyboard tests ---
    // 1. Fast delimiter entry (comma-completion): typing "Zig," commits "Zig"
    let text_zig_delim = UiEvent::TextChanged {
        widget_id: multi_select.search_input,
        text: "Zig,".to_string(),
    };
    let res = multi_select
        .handle_event(&mut ui, &text_zig_delim)
        .expect("handle delimiter completion for Zig");
    assert_eq!(
        res,
        Some(vec![
            "Rust".to_string(),
            "Go".to_string(),
            "Zig".to_string()
        ]),
        "comma delimiter commits Zig into selection"
    );
    assert_eq!(
        ui.widget(multi_select.search_input)
            .and_then(|w| w.text.as_deref()),
        Some(""),
        "search field is cleared after delimiter commit"
    );

    // 2. Enter submission (TextSubmitted): typing "Type" and pressing Enter commits "TypeScript"
    let submit_ts = UiEvent::TextSubmitted {
        widget_id: multi_select.search_input,
        text: "Type".to_string(),
    };
    let res = multi_select
        .handle_event(&mut ui, &submit_ts)
        .expect("handle Enter commit for TypeScript");
    assert_eq!(
        res,
        Some(vec![
            "Rust".to_string(),
            "TypeScript".to_string(),
            "Go".to_string(),
            "Zig".to_string()
        ]),
        "Enter submission commits prefix match TypeScript"
    );

    // 3. Tab-completion suggestion acceptance (SuggestionSelected): commits "C++"
    let suggest_cpp = UiEvent::SuggestionSelected {
        widget_id: multi_select.search_input,
        text: "C++".to_string(),
    };
    let res = multi_select
        .handle_event(&mut ui, &suggest_cpp)
        .expect("handle SuggestionSelected for C++");
    assert_eq!(
        res,
        Some(vec![
            "Rust".to_string(),
            "TypeScript".to_string(),
            "Go".to_string(),
            "C++".to_string(),
            "Zig".to_string()
        ]),
        "SuggestionSelected commits C++ into selection"
    );

    let final_selected = multi_select.selected_items(&ui);
    assert_eq!(final_selected.len(), 5);

    // 4. Verify composite accessibility instrumentation (B-1422)
    let search_spec = ui
        .widget(multi_select.search_input)
        .expect("search_input spec");
    assert_eq!(
        search_spec.accessibility.name.as_deref(),
        Some("Options quick entry"),
        "search_input accessible name"
    );
    assert!(
        search_spec.accessibility.description.is_some(),
        "search_input accessible description"
    );

    let btn_spec = ui.widget(multi_select.button).expect("button spec");
    assert_eq!(
        btn_spec.accessibility.name.as_deref(),
        Some("Toggle options panel"),
        "button accessible name"
    );
    assert!(
        btn_spec
            .accessibility
            .description
            .as_deref()
            .unwrap_or("")
            .contains("5 of 6 selected"),
        "button accessible description has updated count"
    );

    let filter_spec = ui
        .widget(multi_select.filter_input)
        .expect("filter_input spec");
    assert_eq!(
        filter_spec.accessibility.name.as_deref(),
        Some("Filter options"),
        "filter_input accessible name"
    );

    let reset_spec = ui
        .widget(multi_select.clear_filter_btn)
        .expect("clear_filter_btn spec");
    assert_eq!(
        reset_spec.accessibility.name.as_deref(),
        Some("Reset filter"),
        "clear_filter_btn accessible name"
    );

    let select_all_spec = ui
        .widget(multi_select.select_all_btn)
        .expect("select_all_btn spec");
    assert_eq!(
        select_all_spec.accessibility.name.as_deref(),
        Some("Select all"),
        "select_all_btn accessible name"
    );

    let select_none_spec = ui
        .widget(multi_select.clear_all_btn)
        .expect("clear_all_btn spec");
    assert_eq!(
        select_none_spec.accessibility.name.as_deref(),
        Some("Select none"),
        "clear_all_btn accessible name"
    );

    let done_spec = ui.widget(multi_select.done_btn).expect("done_btn spec");
    assert_eq!(
        done_spec.accessibility.name.as_deref(),
        Some("Apply selection"),
        "done_btn accessible name"
    );

    let cancel_spec = ui.widget(multi_select.cancel_btn).expect("cancel_btn spec");
    assert_eq!(
        cancel_spec.accessibility.name.as_deref(),
        Some("Cancel changes"),
        "cancel_btn accessible name"
    );

    for (cb_id, opt_name) in &multi_select.items {
        let cb_spec = ui.widget(*cb_id).expect("checkbox spec");
        assert_eq!(
            cb_spec.accessibility.name.as_deref(),
            Some(opt_name.as_str()),
            "checkbox accessible name matches option"
        );
    }

    ui.show(window).expect("show window");
    println!(
        "Mock MultiSelectDropdown OK: created {} widgets, {} selected, accessibility metadata verified, open/close toggle, fast delimiter, tab completion, and search filter verified",
        ui.widget_count(),
        final_selected.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_multi_select_dropdown_lifecycle() {
        main();
    }

    #[test]
    fn test_mock_backend_collapsed_desktop_defaults_and_env_override() {
        // Default open-state resolution only opens automatically on "tui".
        for desktop_or_mock in ["mock", "win32", "gtk", "cocoa", "web"] {
            assert!(
                !MultiSelectDropdown::default_open_state(desktop_or_mock, None),
                "{desktop_or_mock} should default to collapsed"
            );
            assert!(
                MultiSelectDropdown::default_open_state(desktop_or_mock, Some("1")),
                "{desktop_or_mock} should honor NATIVE_GUI_DROPDOWN_OPEN=1"
            );
        }
        assert!(MultiSelectDropdown::default_open_state("tui", None));
        assert!(!MultiSelectDropdown::default_open_state("tui", Some("0")));

        // Verify NATIVE_GUI_DROPDOWN_OPEN=1 opens MockBackend while keeping desktop spacing.
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Override")).unwrap();
        let container = ui.create(WidgetKind::Container, None).unwrap();
        ui.attach(window, container).unwrap();

        let dropdown = MultiSelectDropdown::new_with_open_override(
            &mut ui,
            container,
            &["Rust", "Go", "Zig"],
            Some("1"),
        )
        .expect("dropdown with override=1");
        assert!(dropdown.is_open, "override=1 opens popup on MockBackend");
        assert!(ui.is_visible(dropdown.popup));
        let popup_spec = ui.widget(dropdown.popup).expect("popup spec");
        assert_eq!(popup_spec.container_padding, Some(6));
        assert_eq!(popup_spec.container_gap, Some(4));
        let btn_text = ui
            .widget(dropdown.button)
            .and_then(|w| w.text.as_deref())
            .unwrap_or_default();
        assert!(btn_text.contains('▲'));
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "tui-backend"))]
    #[test]
    fn test_tui_backend_starts_expanded_with_zero_popup_spacing() {
        let mut ui = Ui::new(native_gui_tui::TuiBackend::default());
        let window = ui.create(WidgetKind::Window, Some("TUI")).unwrap();
        let container = ui.create(WidgetKind::Container, None).unwrap();
        ui.attach(window, container).unwrap();

        let dropdown = MultiSelectDropdown::new_with_open_override(
            &mut ui,
            container,
            &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"],
            None,
        )
        .expect("dropdown on TuiBackend");
        assert!(dropdown.is_open, "TuiBackend defaults to expanded");
        assert!(ui.is_visible(dropdown.popup));
        let popup_spec = ui.widget(dropdown.popup).expect("popup spec");
        assert_eq!(popup_spec.container_padding, Some(0));
        assert_eq!(popup_spec.container_gap, Some(0));
        let btn_text = ui
            .widget(dropdown.button)
            .and_then(|w| w.text.as_deref())
            .unwrap_or_default();
        assert!(btn_text.contains('▲'));

        // Explicit NATIVE_GUI_DROPDOWN_OPEN=0 closes popup even on TUI while preserving 0 spacing.
        let closed = MultiSelectDropdown::new_with_open_override(
            &mut ui,
            container,
            &["Rust", "Go"],
            Some("0"),
        )
        .expect("dropdown on TuiBackend with override=0");
        assert!(!closed.is_open);
        assert!(!ui.is_visible(closed.popup));
        let closed_popup = ui.widget(closed.popup).expect("closed popup spec");
        assert_eq!(closed_popup.container_padding, Some(0));
        assert_eq!(closed_popup.container_gap, Some(0));
    }
}
