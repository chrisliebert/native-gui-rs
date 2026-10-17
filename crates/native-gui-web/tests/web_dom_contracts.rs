#[cfg(not(target_arch = "wasm32"))]
use native_gui_core::error::GuiError;
use native_gui_core::events::UiEvent;
use native_gui_core::widgets::{ContainerDirection, WidgetId, WidgetKind, WidgetSpec};
use native_gui_core::Backend;
use native_gui_web::WebBackend;

#[cfg(target_arch = "wasm32")]
use native_gui_core::widgets::{CanvasPrimitive, CanvasRect, CanvasScene, Color};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::*;

#[cfg(target_arch = "wasm32")]
wasm_bindgen_test_configure!(run_in_browser);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_dom_window_and_hierarchy() {
    let mut backend = WebBackend::new();

    // 1. Create root window
    let win_id = WidgetId(101);
    let mut win_spec = WidgetSpec::new(win_id, WidgetKind::Window);
    win_spec.text = Some("Test Browser Window".to_string());
    assert!(backend.create_widget(&win_spec).is_ok());
    assert!(backend.show(win_id).is_ok());

    // 2. Create container and controls
    let container_id = WidgetId(102);
    let mut container_spec = WidgetSpec::new(container_id, WidgetKind::Container);
    container_spec.container_direction = Some(ContainerDirection::Vertical);
    assert!(backend.create_widget(&container_spec).is_ok());
    assert!(backend.add_child(win_id, container_id).is_ok());

    let btn_id = WidgetId(103);
    let mut btn_spec = WidgetSpec::new(btn_id, WidgetKind::Button);
    btn_spec.text = Some("Click Me".to_string());
    assert!(backend.create_widget(&btn_spec).is_ok());
    assert!(backend.add_child(container_id, btn_id).is_ok());

    let label_id = WidgetId(104);
    let mut label_spec = WidgetSpec::new(label_id, WidgetKind::Label);
    label_spec.text = Some("Status: Ready".to_string());
    assert!(backend.create_widget(&label_spec).is_ok());
    assert!(backend.add_child(container_id, label_id).is_ok());

    let input_id = WidgetId(105);
    let mut input_spec = WidgetSpec::new(input_id, WidgetKind::TextInput);
    input_spec.text = Some("Initial Query".to_string());
    input_spec.placeholder_text = Some("Search...".to_string());
    assert!(backend.create_widget(&input_spec).is_ok());
    assert!(backend.add_child(container_id, input_id).is_ok());

    let check_id = WidgetId(106);
    let mut check_spec = WidgetSpec::new(check_id, WidgetKind::Checkbox);
    check_spec.text = Some("Enable Feature".to_string());
    check_spec.checked = Some(true);
    assert!(backend.create_widget(&check_spec).is_ok());
    assert!(backend.add_child(container_id, check_id).is_ok());

    // 3. Verify DOM Elements & Hierarchy
    let win_el = backend
        .element(win_id)
        .cloned()
        .expect("Window element must exist");
    assert_eq!(win_el.tag_name().to_lowercase(), "div");
    assert!(win_el.class_name().contains("ng-window"));

    let document = web_sys::window().unwrap().document().unwrap();
    let body = document.body().expect("Document body must exist");
    assert!(body.contains(Some(&win_el)));

    let container_el = backend
        .element(container_id)
        .cloned()
        .expect("Container element must exist");
    assert!(win_el.contains(Some(&container_el)));

    let btn_el = backend
        .element(btn_id)
        .cloned()
        .expect("Button element must exist");
    assert!(container_el.contains(Some(&btn_el)));

    let label_el = backend
        .element(label_id)
        .cloned()
        .expect("Label element must exist");
    assert!(container_el.contains(Some(&label_el)));

    let input_el = backend
        .element(input_id)
        .cloned()
        .expect("TextInput element must exist");
    assert!(container_el.contains(Some(&input_el)));

    let check_el = backend
        .element(check_id)
        .cloned()
        .expect("Checkbox element must exist");
    assert!(container_el.contains(Some(&check_el)));

    // Cleanup
    assert!(backend.remove(win_id).is_ok());
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_button_click_event() {
    let mut backend = WebBackend::new();

    let btn_id = WidgetId(201);
    let mut btn_spec = WidgetSpec::new(btn_id, WidgetKind::Button);
    btn_spec.text = Some("Action Button".to_string());
    assert!(backend.create_widget(&btn_spec).is_ok());

    let btn_el = backend.element(btn_id).cloned().expect("Button must exist");
    let btn_html: web_sys::HtmlButtonElement = btn_el.dyn_into().unwrap();

    // Trigger synthetic click
    btn_html.click();

    // Verify event is queued and pumped
    let event = backend.pump_events();
    assert_eq!(event, Some(UiEvent::Clicked { widget_id: btn_id }));
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_input_and_toggle_events() {
    let mut backend = WebBackend::new();

    // TextInput change
    let input_id = WidgetId(202);
    let mut input_spec = WidgetSpec::new(input_id, WidgetKind::TextInput);
    input_spec.text = Some("Start".to_string());
    assert!(backend.create_widget(&input_spec).is_ok());

    let input_el = backend.element(input_id).cloned().expect("Input must exist");
    let input_html: web_sys::HtmlInputElement = input_el.clone().dyn_into().unwrap();
    input_html.set_value("Updated Value");

    let input_event = web_sys::Event::new("input").unwrap();
    input_el.dispatch_event(&input_event).unwrap();

    let text_event = backend.pump_events();
    assert_eq!(
        text_event,
        Some(UiEvent::TextChanged {
            widget_id: input_id,
            text: "Updated Value".to_string(),
        })
    );

    // Checkbox toggle
    let check_id = WidgetId(203);
    let mut check_spec = WidgetSpec::new(check_id, WidgetKind::Checkbox);
    check_spec.checked = Some(false);
    assert!(backend.create_widget(&check_spec).is_ok());

    let check_el = backend
        .element(check_id)
        .cloned()
        .expect("Checkbox must exist");
    let check_html: web_sys::HtmlInputElement = check_el.clone().dyn_into().unwrap();
    check_html.set_checked(true);

    let change_event = web_sys::Event::new("change").unwrap();
    check_el.dispatch_event(&change_event).unwrap();

    let toggle_event = backend.pump_events();
    assert_eq!(
        toggle_event,
        Some(UiEvent::Toggled {
            widget_id: check_id,
            checked: true,
        })
    );
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_css_layout_and_styles() {
    let mut backend = WebBackend::new();

    let widget_id = WidgetId(301);
    let mut spec = WidgetSpec::new(widget_id, WidgetKind::Button);
    spec.text = Some("Styled Button".to_string());
    assert!(backend.create_widget(&spec).is_ok());

    // Apply layout bounds
    assert!(backend.set_position(widget_id, 40, 80).is_ok());
    assert!(backend.set_size(widget_id, 240, 50).is_ok());
    assert_eq!(backend.layout_bounds(widget_id), Some((40, 80, 240, 50)));

    // Apply background color
    assert!(backend
        .set_background_color(widget_id, Color::rgb(10, 20, 30))
        .is_ok());

    let el = backend.element(widget_id).cloned().expect("Element must exist");
    let style = el.style();
    assert_eq!(style.get_property_value("position").unwrap(), "absolute");
    assert_eq!(style.get_property_value("left").unwrap(), "40px");
    assert_eq!(style.get_property_value("top").unwrap(), "80px");
    assert_eq!(style.get_property_value("width").unwrap(), "240px");
    assert_eq!(style.get_property_value("height").unwrap(), "50px");

    let bg = style.get_property_value("background-color").unwrap();
    assert!(
        bg.contains("10") && bg.contains("20") && bg.contains("30"),
        "Background color should be applied, got: {}",
        bg
    );
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_canvas_dom_element() {
    let mut backend = WebBackend::new();

    let canvas_id = WidgetId(401);
    let spec = WidgetSpec::new(canvas_id, WidgetKind::Canvas);
    assert!(backend.create_widget(&spec).is_ok());
    assert!(backend.set_size(canvas_id, 640, 480).is_ok());

    let mut scene = CanvasScene::new(640.0, 480.0);
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 10,
            y: 10,
            width: 100,
            height: 100,
        },
        fill: Some(Color::rgb(255, 0, 0)),
        stroke: None,
        stroke_width: 0,
    });
    assert!(backend.set_canvas_scene(canvas_id, &scene).is_ok());
    assert_eq!(backend.canvas_scene(canvas_id).unwrap().primitives.len(), 1);

    let canvas_el = backend.element(canvas_id).cloned().expect("Canvas must exist");
    assert_eq!(canvas_el.tag_name().to_lowercase(), "canvas");

    let html_canvas: web_sys::HtmlCanvasElement = canvas_el.dyn_into().unwrap();
    assert_eq!(html_canvas.width(), 640);
    assert_eq!(html_canvas.height(), 480);
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_composite_tabs() {
    let mut backend = WebBackend::new();

    let tabs_id = WidgetId(501);
    let spec = WidgetSpec::new(tabs_id, WidgetKind::Tabs);
    assert!(backend.create_widget(&spec).is_ok());

    let items = vec![
        "First Tab".to_string(),
        "Second Tab".to_string(),
        "Third Tab".to_string(),
    ];
    assert!(backend.set_tab_items(tabs_id, &items).is_ok());
    assert_eq!(backend.tab_items(tabs_id).unwrap().len(), 3);

    assert!(backend.set_selected_index(tabs_id, 1).is_ok());
    assert_eq!(backend.selected_index(tabs_id), Some(1));
}

// ---------------------------------------------------------------------------
// Host (non-wasm32) tests for CI and cargo test compatibility
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_backend_dom_guards_and_contract() {
    let mut backend = WebBackend::new();
    assert_eq!(backend.backend_name(), "web");

    // WidgetKind::Window attempts DOM creation on wasm32, but on host returns GuiError::Backend
    let win_spec = WidgetSpec::new(WidgetId(1), WidgetKind::Window);
    let res = backend.create_widget(&win_spec);
    assert!(
        matches!(res, Err(GuiError::Backend(_))),
        "Host should fail DOM creation with GuiError::Backend, got {:?}",
        res
    );

    // Unsupported widget should fail with UnsupportedWidget
    let unsupp_spec = WidgetSpec::new(WidgetId(2), WidgetKind::FontDialog);
    let unsupp_res = backend.create_widget(&unsupp_spec);
    assert!(
        matches!(unsupp_res, Err(GuiError::UnsupportedWidget(_))),
        "Unsupported widget must return GuiError::UnsupportedWidget, got {:?}",
        unsupp_res
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_backend_event_pumping_contract() {
    let mut backend = WebBackend::new();

    backend.push_event(UiEvent::Clicked {
        widget_id: WidgetId(10),
    });
    backend.push_event(UiEvent::TextChanged {
        widget_id: WidgetId(11),
        text: "Typed query".to_string(),
    });
    backend.push_event(UiEvent::Toggled {
        widget_id: WidgetId(12),
        checked: true,
    });
    backend.push_event(UiEvent::WindowResized {
        widget_id: WidgetId(1),
        width: 1024,
        height: 768,
    });

    assert_eq!(
        backend.pump_events(),
        Some(UiEvent::Clicked {
            widget_id: WidgetId(10)
        })
    );
    assert_eq!(
        backend.pump_events(),
        Some(UiEvent::TextChanged {
            widget_id: WidgetId(11),
            text: "Typed query".to_string()
        })
    );
    assert_eq!(
        backend.pump_events(),
        Some(UiEvent::Toggled {
            widget_id: WidgetId(12),
            checked: true
        })
    );
    assert_eq!(
        backend.pump_events(),
        Some(UiEvent::WindowResized {
            widget_id: WidgetId(1),
            width: 1024,
            height: 768
        })
    );
    assert_eq!(backend.pump_events(), None);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_backend_geometry_and_container_config() {
    let mut backend = WebBackend::new();

    let widget_id = WidgetId(42);
    backend.register_test_widget(widget_id, WidgetKind::Button);

    assert!(backend.set_position(widget_id, 15, 25).is_ok());
    assert!(backend.set_size(widget_id, 120, 35).is_ok());
    assert_eq!(backend.layout_bounds(widget_id), Some((15, 25, 120, 35)));

    let cont_id = WidgetId(43);
    backend.register_test_widget(cont_id, WidgetKind::Container);
    assert!(backend
        .set_container_direction(cont_id, ContainerDirection::Horizontal)
        .is_ok());
    assert!(backend.set_container_gap(cont_id, 8).is_ok());
    assert!(backend.set_container_padding(cont_id, 12).is_ok());
    assert!(backend.set_container_scroll(cont_id, true, false).is_ok());

    let config = backend
        .container_config(cont_id)
        .expect("Config should exist for registered container");
    assert_eq!(config.direction, ContainerDirection::Horizontal);
    assert_eq!(config.gap, 8);
    assert_eq!(config.padding, [12, 12, 12, 12]);
    assert!(config.scroll_vertical);
    assert!(!config.scroll_horizontal);
}
