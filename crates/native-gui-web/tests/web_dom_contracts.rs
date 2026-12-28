#[cfg(not(target_arch = "wasm32"))]
use native_gui_core::error::GuiError;
use native_gui_core::events::UiEvent;
#[cfg(feature = "widgets-pickers")]
use native_gui_core::pickers::{FontDescriptor, FontDialogData};
use native_gui_core::widgets::{CalendarDate, Color, TreeItem};
#[cfg(not(target_arch = "wasm32"))]
use native_gui_core::widgets::{CalendarFirstDayOfWeek, CalendarSelectionMode};
use native_gui_core::widgets::{ContainerDirection, WidgetId, WidgetKind, WidgetSpec};
use native_gui_core::Backend;
use native_gui_core::{Theme, ThemeOverride};
use native_gui_web::WebBackend;
use std::sync::Arc;

#[cfg(all(target_arch = "wasm32", feature = "widgets-canvas"))]
use native_gui_core::widgets::{CanvasPrimitive, CanvasRect, CanvasScene};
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

/// Every flow parent that owns absolute child coordinates must be an
/// explicit positioning context. Without `position: relative`, a child's
/// `left`/`top` resolve against the root Window and nested layouts collapse.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_owned_layout_parents_are_positioning_contexts() {
    let mut backend = WebBackend::new();

    let window_id = WidgetId(250);
    let mut window_spec = WidgetSpec::new(window_id, WidgetKind::Window);
    window_spec.text = Some("Positioning context".to_string());
    assert!(backend.create_widget(&window_spec).is_ok());
    assert!(backend.show(window_id).is_ok());

    for (id, kind) in [
        (WidgetId(251), WidgetKind::Container),
        (WidgetId(252), WidgetKind::GroupBox),
        (WidgetId(253), WidgetKind::SplitPane),
    ] {
        let mut spec = WidgetSpec::new(id, kind);
        spec.text = Some(format!("{:?}", kind));
        assert!(backend.create_widget(&spec).is_ok());
        assert!(backend.add_child(window_id, id).is_ok());
        let el = backend.element(id).cloned().expect("parent element");
        assert_eq!(
            el.style().get_property_value("position").unwrap(),
            "relative",
            "{:?} must establish a positioning context",
            kind
        );
    }

    // An absolutely positioned child of the Container anchors to the
    // Container element, not to the root Window.
    let child_id = WidgetId(254);
    let mut child_spec = WidgetSpec::new(child_id, WidgetKind::Label);
    child_spec.text = Some("child".to_string());
    assert!(backend.create_widget(&child_spec).is_ok());
    assert!(backend.add_child(WidgetId(251), child_id).is_ok());
    assert!(backend.set_position(child_id, 8, 12).is_ok());

    let container_el = backend
        .element(WidgetId(251))
        .cloned()
        .expect("container element");
    let child_el = backend.element(child_id).cloned().expect("child element");
    assert_eq!(child_el.style().get_property_value("left").unwrap(), "8px");
    assert_eq!(child_el.style().get_property_value("top").unwrap(), "12px");
    let container_node: web_sys::Node = container_el.into();
    let offset_parent = child_el.offset_parent().expect("offset parent");
    assert!(
        offset_parent.is_same_node(Some(&container_node)),
        "owned-layout child must anchor to its Container"
    );

    assert!(backend.remove(window_id).is_ok());
}

/// Text measurement reuses one persistent hidden probe and an LRU
/// cache. Repeated measurements must not append/remove DOM nodes or force a
/// fresh geometry read for every layout pass.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_text_measurement_is_cached_and_leaves_dom_stable() {
    use native_gui_core::layout::{AvailableSpace, Size};

    let backend = WebBackend::new();
    let document = web_sys::window().unwrap().document().unwrap();
    let body = document.body().expect("body");
    let before = body.child_element_count();

    let first = backend
        .measure_dom_text(
            "Cached measurement",
            Size::new(None, None),
            Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        )
        .expect("DOM measurement");
    assert!(first.width > 0.0);
    assert!(backend.cached_text_measurements() >= 1);

    // The probe is attached exactly once and stays attached.
    let after_first = body.child_element_count();
    assert_eq!(after_first, before + 1, "one persistent probe is added");
    let probes = document
        .query_selector_all(".ng-text-measure")
        .expect("query selector");
    assert_eq!(probes.length(), 1);

    // Repeat measurement: all hits, no DOM tree mutations.
    for _ in 0..100 {
        let again = backend
            .measure_dom_text(
                "Cached measurement",
                Size::new(None, None),
                Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
            )
            .expect("cached measurement");
        assert_eq!(again.width, first.width);
        assert_eq!(again.height, first.height);
    }
    assert_eq!(
        body.child_element_count(),
        after_first,
        "cache hits must not create or remove probe nodes"
    );
    assert_eq!(backend.cached_text_measurements(), 1);

    // A distinct constraint is a distinct cache entry, still on the same probe.
    backend
        .measure_dom_text(
            "Cached measurement",
            Size::new(None, None),
            Size::new(AvailableSpace::Definite(40.0), AvailableSpace::MaxContent),
        )
        .expect("constrained measurement");
    assert_eq!(backend.cached_text_measurements(), 2);
    assert_eq!(body.child_element_count(), after_first);
    let probes = document
        .query_selector_all(".ng-text-measure")
        .expect("query selector");
    assert_eq!(probes.length(), 1);
}

/// Window keydown/keyup are translated to logical key names and
/// queued as `UiEvent::KeyDown` / `KeyUp`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_keyboard_events_reach_the_queue() {
    let mut backend = WebBackend::new();
    let window_id = WidgetId(260);
    let mut window_spec = WidgetSpec::new(window_id, WidgetKind::Window);
    window_spec.text = Some("Keyboard".to_string());
    assert!(backend.create_widget(&window_spec).is_ok());
    assert!(backend.show(window_id).is_ok());

    let window = web_sys::window().unwrap();
    let down = web_sys::KeyboardEventInit::new();
    down.set_key("Enter");
    down.set_code("Enter");
    down.set_ctrl_key(true);
    let down_event =
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &down).unwrap();
    let _ = window.dispatch_event(&down_event);

    let up = web_sys::KeyboardEventInit::new();
    up.set_key("Enter");
    up.set_code("Enter");
    let up_event = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keyup", &up).unwrap();
    let _ = window.dispatch_event(&up_event);

    let mut key_events = Vec::new();
    while let Some(event) = backend.pump_events() {
        if matches!(event, UiEvent::KeyDown { .. } | UiEvent::KeyUp { .. }) {
            key_events.push(event);
        }
    }
    assert_eq!(key_events.len(), 2, "one down and one up");
    assert!(matches!(
        &key_events[0],
        UiEvent::KeyDown { widget_id, key, ctrl: true, .. }
            if *widget_id == window_id && key == "Return"
    ));
    assert!(matches!(
        &key_events[1],
        UiEvent::KeyUp { widget_id, key, .. } if *widget_id == window_id && key == "Return"
    ));
}

/// Canvas pointer events are mapped to the existing Pointer* variants
/// with canvas-relative logical coordinates.
#[cfg(all(target_arch = "wasm32", feature = "widgets-canvas"))]
#[wasm_bindgen_test]
fn test_wasm_browser_canvas_pointer_events_reach_the_queue() {
    let mut backend = WebBackend::new();
    let window_id = WidgetId(270);
    let mut window_spec = WidgetSpec::new(window_id, WidgetKind::Window);
    window_spec.text = Some("Pointer".to_string());
    assert!(backend.create_widget(&window_spec).is_ok());

    let canvas_id = WidgetId(271);
    let mut canvas_spec = WidgetSpec::new(canvas_id, WidgetKind::Canvas);
    canvas_spec.size = Some((320, 200));
    assert!(backend.create_widget(&canvas_spec).is_ok());
    assert!(backend.add_child(window_id, canvas_id).is_ok());
    assert!(backend.show(window_id).is_ok());

    let canvas = backend
        .element(canvas_id)
        .cloned()
        .expect("canvas element")
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .expect("canvas type");
    assert_eq!(canvas.get_attribute("tabindex").as_deref(), Some("0"));

    let rect = canvas.get_bounding_client_rect();
    for (event_name, x, y) in [
        ("pointerdown", 10, 20),
        ("pointermove", 30, 40),
        ("pointerup", 30, 40),
    ] {
        let init = web_sys::PointerEventInit::new();
        init.set_client_x(rect.left() as i32 + x);
        init.set_client_y(rect.top() as i32 + y);
        init.set_button(0);
        let event =
            web_sys::PointerEvent::new_with_event_init_dict(event_name, &init).expect("event");
        let _ = canvas.dispatch_event(&event);
    }

    let mut pointer_events = Vec::new();
    while let Some(event) = backend.pump_events() {
        if matches!(
            event,
            UiEvent::PointerDown { .. } | UiEvent::PointerMove { .. } | UiEvent::PointerUp { .. }
        ) {
            pointer_events.push(event);
        }
    }
    assert_eq!(pointer_events.len(), 3);
    assert!(matches!(
        pointer_events[0],
        UiEvent::PointerDown { widget_id, x, y, button: 0 }
            if widget_id == canvas_id && x == 10.0 && y == 20.0
    ));
    assert!(matches!(
        pointer_events[1],
        UiEvent::PointerMove { widget_id, x, y }
            if widget_id == canvas_id && x == 30.0 && y == 40.0
    ));
    assert!(matches!(
        pointer_events[2],
        UiEvent::PointerUp { widget_id, x, y, button: 0 }
            if widget_id == canvas_id && x == 30.0 && y == 40.0
    ));
}

/// Pagehide/beforeunload are forwarded as WindowClosed.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_window_lifecycle_reaches_the_queue() {
    let mut backend = WebBackend::new();
    let window_id = WidgetId(280);
    let mut window_spec = WidgetSpec::new(window_id, WidgetKind::Window);
    window_spec.text = Some("Lifecycle".to_string());
    assert!(backend.create_widget(&window_spec).is_ok());

    let event = web_sys::Event::new("pagehide").expect("pagehide event");
    let _ = web_sys::window().unwrap().dispatch_event(&event);

    let events: Vec<UiEvent> = std::iter::from_fn(|| backend.pump_events()).collect();
    assert!(events.iter().any(
        |event| matches!(event, UiEvent::WindowClosed { widget_id } if *widget_id == window_id)
    ));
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

    let input_el = backend
        .element(input_id)
        .cloned()
        .expect("Input must exist");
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
    let check_html: web_sys::HtmlInputElement = check_el
        .clone()
        .dyn_into::<web_sys::HtmlInputElement>()
        .or_else(|el| {
            el.query_selector("input")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlInputElement>()
        })
        .unwrap();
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
fn test_wasm_browser_checkbox_and_radio_dom_structure() {
    let mut backend = WebBackend::new();

    // 1. Create Checkbox with label and checked state
    let check_id = WidgetId(701);
    let mut check_spec = WidgetSpec::new(check_id, WidgetKind::Checkbox);
    check_spec.text = Some("Enable option".to_string());
    check_spec.checked = Some(true);
    assert!(backend.create_widget(&check_spec).is_ok());

    let check_el = backend
        .element(check_id)
        .cloned()
        .expect("Checkbox must exist");
    assert_eq!(check_el.tag_name().to_lowercase(), "label");
    assert!(check_el.class_name().contains("ng-checkbox"));

    let input_el: web_sys::HtmlInputElement = check_el
        .query_selector("input[type='checkbox']")
        .unwrap()
        .expect("Checkbox input must exist")
        .dyn_into()
        .unwrap();
    assert!(input_el.checked());

    let span_el = check_el
        .query_selector("span")
        .unwrap()
        .expect("Checkbox label span must exist");
    assert_eq!(span_el.text_content().unwrap(), "Enable option");

    // Dynamic set_text updates span without touching input
    assert!(backend.set_text(check_id, "Updated option").is_ok());
    assert_eq!(span_el.text_content().unwrap(), "Updated option");
    assert!(input_el.checked());

    // set_checked updates input
    assert!(backend.set_checked(check_id, false).is_ok());
    assert!(!input_el.checked());
    assert_eq!(backend.native_read_checked(check_id).unwrap(), Some(false));

    // 2. Create RadioButton with label, group, and checked state
    let radio_id = WidgetId(702);
    let mut radio_spec = WidgetSpec::new(radio_id, WidgetKind::RadioButton);
    radio_spec.text = Some("Enable mode".to_string());
    radio_spec.group_name = Some("custom-group".to_string());
    radio_spec.checked = Some(true);
    assert!(backend.create_widget(&radio_spec).is_ok());

    let radio_el = backend
        .element(radio_id)
        .cloned()
        .expect("Radio must exist");
    assert_eq!(radio_el.tag_name().to_lowercase(), "label");
    assert!(radio_el.class_name().contains("ng-radio-button"));

    let radio_input: web_sys::HtmlInputElement = radio_el
        .query_selector("input[type='radio']")
        .unwrap()
        .expect("Radio input must exist")
        .dyn_into()
        .unwrap();
    assert!(radio_input.checked());
    assert_eq!(radio_input.get_attribute("name").unwrap(), "custom-group");

    let radio_span = radio_el
        .query_selector("span")
        .unwrap()
        .expect("Radio label span must exist");
    assert_eq!(radio_span.text_content().unwrap(), "Enable mode");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_radio_button_groups_and_container_scoping() {
    let mut backend = WebBackend::new();

    // 1. Root Window and Containers
    let win_id = WidgetId(705);
    let win_spec = WidgetSpec::new(win_id, WidgetKind::Window);
    assert!(backend.create_widget(&win_spec).is_ok());

    let c1_id = WidgetId(710);
    let mut c1_spec = WidgetSpec::new(c1_id, WidgetKind::Container);
    c1_spec.parent = Some(win_id);
    assert!(backend.create_widget(&c1_spec).is_ok());

    let c2_id = WidgetId(720);
    let mut c2_spec = WidgetSpec::new(c2_id, WidgetKind::Container);
    c2_spec.parent = Some(win_id);
    assert!(backend.create_widget(&c2_spec).is_ok());

    // 2. Container 1 scoped default radios
    let r1_id = WidgetId(711);
    let mut r1_spec = WidgetSpec::new(r1_id, WidgetKind::RadioButton);
    r1_spec.parent = Some(c1_id);
    r1_spec.text = Some("C1 Option 1".to_string());
    assert!(backend.create_widget(&r1_spec).is_ok());

    let r2_id = WidgetId(712);
    let mut r2_spec = WidgetSpec::new(r2_id, WidgetKind::RadioButton);
    r2_spec.parent = Some(c1_id);
    r2_spec.text = Some("C1 Option 2".to_string());
    assert!(backend.create_widget(&r2_spec).is_ok());

    // 3. Container 2 scoped default radios
    let r3_id = WidgetId(721);
    let mut r3_spec = WidgetSpec::new(r3_id, WidgetKind::RadioButton);
    r3_spec.parent = Some(c2_id);
    r3_spec.text = Some("C2 Option 1".to_string());
    assert!(backend.create_widget(&r3_spec).is_ok());

    let r4_id = WidgetId(722);
    let mut r4_spec = WidgetSpec::new(r4_id, WidgetKind::RadioButton);
    r4_spec.parent = Some(c2_id);
    r4_spec.text = Some("C2 Option 2".to_string());
    assert!(backend.create_widget(&r4_spec).is_ok());

    // 4. Custom named group radios
    let r5_id = WidgetId(731);
    let mut r5_spec = WidgetSpec::new(r5_id, WidgetKind::RadioButton);
    r5_spec.group_name = Some("custom-group".to_string());
    r5_spec.text = Some("Custom 1".to_string());
    assert!(backend.create_widget(&r5_spec).is_ok());

    let r6_id = WidgetId(732);
    let mut r6_spec = WidgetSpec::new(r6_id, WidgetKind::RadioButton);
    r6_spec.group_name = Some("custom-group".to_string());
    r6_spec.text = Some("Custom 2".to_string());
    assert!(backend.create_widget(&r6_spec).is_ok());

    // Verify DOM name attributes
    let query_name = |id: WidgetId| -> String {
        let el = backend.element(id).cloned().expect("element exists");
        let input: web_sys::HtmlInputElement = el
            .query_selector("input[type='radio']")
            .unwrap()
            .expect("radio input exists")
            .dyn_into()
            .unwrap();
        input.get_attribute("name").expect("name attribute")
    };

    assert_eq!(query_name(r1_id), "ng-radio-group-710");
    assert_eq!(query_name(r2_id), "ng-radio-group-710");
    assert_eq!(query_name(r3_id), "ng-radio-group-720");
    assert_eq!(query_name(r4_id), "ng-radio-group-720");
    assert_eq!(query_name(r5_id), "custom-group");
    assert_eq!(query_name(r6_id), "custom-group");

    // Mutual exclusion within Container 1
    assert!(backend.set_checked(r1_id, true).is_ok());
    assert_eq!(backend.is_checked(r1_id), Some(true));
    assert_eq!(backend.is_checked(r2_id), Some(false));
    assert_eq!(backend.native_read_checked(r1_id).unwrap(), Some(true));
    assert_eq!(backend.native_read_checked(r2_id).unwrap(), Some(false));

    assert!(backend.set_checked(r2_id, true).is_ok());
    assert_eq!(backend.is_checked(r1_id), Some(false));
    assert_eq!(backend.is_checked(r2_id), Some(true));
    assert_eq!(backend.native_read_checked(r1_id).unwrap(), Some(false));
    assert_eq!(backend.native_read_checked(r2_id).unwrap(), Some(true));

    // Independent groups: checking r3 in Container 2 does not affect Container 1
    assert!(backend.set_checked(r3_id, true).is_ok());
    assert_eq!(backend.is_checked(r3_id), Some(true));
    assert_eq!(backend.is_checked(r4_id), Some(false));
    assert_eq!(backend.is_checked(r2_id), Some(true));
    assert_eq!(backend.native_read_checked(r3_id).unwrap(), Some(true));
    assert_eq!(backend.native_read_checked(r2_id).unwrap(), Some(true));

    // Custom group independent
    assert!(backend.set_checked(r5_id, true).is_ok());
    assert_eq!(backend.is_checked(r5_id), Some(true));
    assert_eq!(backend.is_checked(r6_id), Some(false));
    assert_eq!(backend.is_checked(r3_id), Some(true));
    assert_eq!(backend.is_checked(r2_id), Some(true));

    // Cleanup
    assert!(backend.remove(r1_id).is_ok());
    assert!(backend.remove(r2_id).is_ok());
    assert!(backend.remove(r3_id).is_ok());
    assert!(backend.remove(r4_id).is_ok());
    assert!(backend.remove(r5_id).is_ok());
    assert!(backend.remove(r6_id).is_ok());
    assert!(backend.remove(c1_id).is_ok());
    assert!(backend.remove(c2_id).is_ok());
    assert!(backend.remove(win_id).is_ok());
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

    let el = backend
        .element(widget_id)
        .cloned()
        .expect("Element must exist");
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

#[cfg(all(target_arch = "wasm32", feature = "widgets-canvas"))]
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

    let canvas_el = backend
        .element(canvas_id)
        .cloned()
        .expect("Canvas must exist");
    assert_eq!(canvas_el.tag_name().to_lowercase(), "canvas");

    let html_canvas: web_sys::HtmlCanvasElement = canvas_el.dyn_into().unwrap();
    let canvas_style = html_canvas.style();
    assert_eq!(canvas_style.get_property_value("width").unwrap(), "640px");
    assert_eq!(canvas_style.get_property_value("height").unwrap(), "480px");
    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(1.0);
    assert_eq!(html_canvas.width(), (640.0 * dpr).round().max(1.0) as u32);
    assert_eq!(html_canvas.height(), (480.0 * dpr).round().max(1.0) as u32);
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
// Degraded-capability placeholders (browser DOM)
// ---------------------------------------------------------------------------

#[cfg(all(target_arch = "wasm32", feature = "widgets-pickers"))]
#[wasm_bindgen_test]
fn test_wasm_font_dialog_renders_semantic_picker_affordance() {
    let mut backend = WebBackend::new();

    let font_id = WidgetId(601);
    let mut font_spec = WidgetSpec::new(font_id, WidgetKind::FontDialog);
    font_spec.text = Some("Pick font...".to_string());
    font_spec.font_dialog_data = Some(FontDialogData::new(FontDescriptor::new("system-ui", 14.0)));
    backend
        .create_widget(&font_spec)
        .expect("FontDialog affordance must mount");

    let element = backend
        .element(font_id)
        .cloned()
        .expect("FontDialog element must exist");
    assert_eq!(element.tag_name().to_lowercase(), "div");
    assert!(element.class_name().contains("ng-font-picker"));
    assert!(element.class_name().contains("ng-font-dialog"));
    assert!(!element.class_name().contains("ng-capability-placeholder"));
    assert_eq!(element.get_attribute("data-degraded"), None);

    // Verify presence of semantic font controls
    let family_select = element
        .query_selector(".ng-font-family-select")
        .unwrap()
        .expect("family select must exist");
    assert_eq!(family_select.tag_name().to_lowercase(), "select");

    let size_input = element
        .query_selector(".ng-font-size-input")
        .unwrap()
        .expect("size input must exist");
    assert_eq!(size_input.tag_name().to_lowercase(), "input");

    let weight_select = element
        .query_selector(".ng-font-weight-select")
        .unwrap()
        .expect("weight select must exist");
    assert_eq!(weight_select.tag_name().to_lowercase(), "select");

    backend.remove(font_id).expect("cleanup");
}

#[cfg(all(target_arch = "wasm32", feature = "widgets-canvas"))]
#[wasm_bindgen_test]
fn test_wasm_gpu_placeholders_create_no_canvas_surface() {
    let mut backend = WebBackend::new();

    for (index, kind) in [WidgetKind::MetalCanvas].into_iter().enumerate() {
        let id = WidgetId(700 + index as u64);
        backend
            .create_widget(&WidgetSpec::new(id, kind))
            .expect("GPU placeholder must mount");

        let element = backend
            .element(id)
            .cloned()
            .expect("GPU placeholder element must exist");
        assert_eq!(element.tag_name().to_lowercase(), "div");
        assert!(
            element.query_selector("canvas").unwrap().is_none(),
            "{kind:?} must not create a canvas/GPU surface"
        );
        assert_eq!(
            element.get_attribute("data-degraded").as_deref(),
            Some("true")
        );
        let text = element.text_content().unwrap_or_default();
        assert!(text.contains("Web lane"), "placeholder text was: {text}");
        assert!(
            text.contains("[degraded capability placeholder]"),
            "placeholder text was: {text}"
        );

        backend.remove(id).expect("cleanup");
    }
}

#[cfg(all(target_arch = "wasm32", feature = "widgets-canvas"))]
#[wasm_bindgen_test]
fn test_wasm_vulkan_canvas_creates_canvas_surface_and_draws_cube() {
    let mut backend = WebBackend::new();
    let id = WidgetId(750);
    backend
        .create_widget(&WidgetSpec::new(id, WidgetKind::VulkanCanvas))
        .expect("VulkanCanvas must mount");

    let element = backend
        .element(id)
        .cloned()
        .expect("VulkanCanvas element must exist");
    assert_eq!(element.tag_name().to_lowercase(), "canvas");
    assert!(element.class_name().contains("ng-vulkan-canvas"));
    assert_eq!(
        element.get_attribute("data-kind").as_deref(),
        Some("vulkan-canvas")
    );
    assert_eq!(element.get_attribute("data-degraded").as_deref(), None);

    backend
        .draw_demo_cube(id)
        .expect("draw_demo_cube must succeed");
    backend.remove(id).expect("cleanup");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_tray_placeholder_is_labeled_dom_not_native() {
    let mut backend = WebBackend::new();

    let id = backend
        .create_tray_icon(&native_gui_core::TrayIconSpec::new(
            native_gui_core::TrayIconId(1),
            "Native GUI",
        ))
        .expect("tray request must yield a labeled placeholder");
    let element = backend
        .tray_placeholder_element(id)
        .cloned()
        .expect("tray placeholder element must exist");
    assert_eq!(element.tag_name().to_lowercase(), "div");
    assert!(element.class_name().contains("ng-tray-placeholder"));
    assert_eq!(
        element.get_attribute("data-degraded").as_deref(),
        Some("true")
    );
    assert_eq!(
        element.get_attribute("data-capability").as_deref(),
        Some("Tray icon")
    );
    let text = element.text_content().unwrap_or_default();
    assert!(text.contains("Tray icon"), "placeholder text was: {text}");
    assert!(text.contains("Web lane"), "placeholder text was: {text}");
    assert!(
        text.contains("[degraded capability placeholder]"),
        "placeholder text was: {text}"
    );
    assert!(
        text.contains("tooltip: Native GUI"),
        "placeholder text was: {text}"
    );
    assert!(
        element
            .query_selector("canvas, dialog, input, select, button")
            .unwrap()
            .is_none(),
        "tray placeholder must not create a native-looking surface"
    );

    let second_id = backend
        .create_tray_icon(&native_gui_core::TrayIconSpec::new(
            native_gui_core::TrayIconId(2),
            "Second service",
        ))
        .expect("second tray placeholder");
    let second = backend
        .tray_placeholder_element(second_id)
        .cloned()
        .expect("second tray placeholder element");
    assert!(second
        .text_content()
        .unwrap_or_default()
        .contains("tooltip: Second service"));
    let stack = element.parent_element().expect("tray stack parent");
    assert!(stack.class_name().contains("ng-tray-placeholder-stack"));
    assert!(
        stack.contains(Some(&second)),
        "both tray placeholders must share the visible stack"
    );

    backend
        .set_tray_icon_tooltip(id, "Updated")
        .expect("tooltip update");
    let text = backend
        .tray_placeholder_element(id)
        .unwrap()
        .text_content()
        .unwrap_or_default();
    assert!(
        text.contains("tooltip: Updated"),
        "placeholder text was: {text}"
    );

    backend
        .set_tray_icon_visible(id, false)
        .expect("hide placeholder");
    assert_eq!(
        backend
            .tray_placeholder_element(id)
            .unwrap()
            .style()
            .get_property_value("display")
            .unwrap_or_default(),
        "none"
    );
    backend
        .set_tray_icon_visible(id, true)
        .expect("show placeholder");

    backend.destroy_tray_icon(id).expect("destroy placeholder");
    assert!(backend.tray_placeholder_element(id).is_none());
    assert!(backend.tray_placeholder_element(second_id).is_some());
    let document = web_sys::window().unwrap().document().unwrap();
    assert!(!document.body().expect("body").contains(Some(&element)));

    backend
        .destroy_tray_icon(second_id)
        .expect("destroy second placeholder");
    assert!(backend.tray_placeholder_element(second_id).is_none());
    assert!(
        document
            .query_selector(".ng-tray-placeholder-stack")
            .unwrap()
            .is_none(),
        "the empty tray stack must be removed"
    );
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

    // FontDialog is recognized as a labeled capability placeholder when
    // `widgets-pickers` is enabled (failing only because no browser document
    // is available on host), and rejects creation as unsupported otherwise.
    let font_spec = WidgetSpec::new(WidgetId(2), WidgetKind::FontDialog);
    let font_res = backend.create_widget(&font_spec);
    #[cfg(feature = "widgets-pickers")]
    assert!(
        matches!(font_res, Err(GuiError::Backend(_))),
        "FontDialog placeholder must be recognized (Backend error on host), got {:?}",
        font_res
    );
    #[cfg(not(feature = "widgets-pickers"))]
    assert!(
        matches!(font_res, Err(GuiError::UnsupportedWidget(_))),
        "FontDialog must reject creation without widgets-pickers, got {:?}",
        font_res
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

// ---------------------------------------------------------------------------
// WebBackend setter mappings for the gallery scenes
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_data_grid_setters_cover_the_showcase_build() {
    let mut backend = WebBackend::new();
    let grid = WidgetId(901);
    backend.register_test_widget(grid, WidgetKind::DataGrid);

    let rows = Arc::new(vec![
        vec!["Write launch notes".to_string(), "Ada".to_string()],
        vec!["Review API surface".to_string(), "Grace".to_string()],
    ]);
    backend
        .set_data_grid_rows(grid, Arc::clone(&rows))
        .expect("grid rows");
    assert_eq!(backend.data_grid_rows(grid).unwrap().len(), 2);
    assert_eq!(backend.data_grid_rows(grid).unwrap()[1][1], "Grace");

    backend
        .set_data_grid_row_height(grid, 0, 28)
        .expect("row height");
    backend
        .set_data_grid_col_width(grid, 1, 260)
        .expect("column width");
    backend
        .set_data_grid_frozen_panes(grid, 1, 0)
        .expect("frozen panes");
    assert_eq!(backend.data_grid_frozen_panes(grid), Some((1, 0)));

    backend
        .set_data_grid_selection(grid, &[(1, 0)])
        .expect("selection");
    assert_eq!(backend.data_grid_selection(grid), Some(&[(1, 0)][..]));

    // The shared property vocabulary still rejects a kind without grid rows.
    let button = WidgetId(902);
    backend.register_test_widget(button, WidgetKind::Button);
    let error = backend
        .set_data_grid_rows(button, Arc::new(Vec::new()))
        .expect_err("buttons have no grid rows");
    assert!(matches!(
        error,
        GuiError::UnsupportedWidget("set_data_grid_rows")
    ));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_calendar_date_and_font_dialog_setters_cover_the_showcase_build() {
    let mut backend = WebBackend::new();
    let calendar = WidgetId(910);
    backend.register_test_widget(calendar, WidgetKind::Calendar);

    let selected = [CalendarDate::new(2026, 10, 3)];
    backend
        .set_calendar_selected_dates(calendar, &selected)
        .expect("selected dates");
    assert_eq!(
        backend.calendar_selected_dates(calendar),
        Some(&selected[..])
    );
    backend
        .set_calendar_bounds(
            calendar,
            Some(CalendarDate::new(2026, 1, 1)),
            Some(CalendarDate::new(2026, 12, 31)),
        )
        .expect("bounds");
    backend
        .set_calendar_first_day_of_week(calendar, CalendarFirstDayOfWeek::Monday)
        .expect("first day");
    backend
        .set_calendar_selection_mode(calendar, CalendarSelectionMode::Multiple)
        .expect("selection mode");
    assert_eq!(backend.calendar_selected_dates(calendar), Some(&[][..]));

    let picker = WidgetId(911);
    backend.register_test_widget(picker, WidgetKind::DatePicker);
    backend
        .set_date_value(picker, "2026-03-06")
        .expect("date value");
    assert_eq!(backend.date_value(picker), Some("2026-03-06"));

    #[cfg(feature = "widgets-pickers")]
    {
        let font = WidgetId(912);
        backend.register_test_widget(font, WidgetKind::FontDialog);
        let data = FontDialogData::new(FontDescriptor::new("Helvetica", 16.0));
        backend
            .set_font_dialog_data(font, &data)
            .expect("font dialog data");
        assert_eq!(
            backend
                .font_dialog_data(font)
                .map(|data| data.initial.family.as_str()),
            Some("Helvetica")
        );
    }

    let button = WidgetId(913);
    backend.register_test_widget(button, WidgetKind::Button);
    let error = backend
        .set_calendar_selected_dates(button, &selected)
        .expect_err("buttons have no calendar dates");
    assert!(matches!(
        error,
        GuiError::UnsupportedWidget("set_calendar_selected_dates")
    ));
}

#[cfg(all(not(target_arch = "wasm32"), feature = "widgets-pickers"))]
#[test]
fn test_host_font_dialog_setter_and_unsupported_rejection() {
    use native_gui_core::pickers::{FontEffects, FontWeight};

    let mut backend = WebBackend::new();
    let font = WidgetId(914);
    backend.register_test_widget(font, WidgetKind::FontDialog);

    let mut data = FontDialogData::new(
        FontDescriptor::new("JetBrains Mono", 15.0)
            .with_weight(FontWeight::Bold)
            .with_italic(true),
    );
    data.effects = FontEffects {
        underline: true,
        strikeout: false,
        color: None,
    };
    backend
        .set_font_dialog_data(font, &data)
        .expect("font dialog data");
    assert_eq!(backend.font_dialog_data(font), Some(&data));

    let button = WidgetId(915);
    backend.register_test_widget(button, WidgetKind::Button);
    let error = backend
        .set_font_dialog_data(button, &data)
        .expect_err("buttons have no font dialog data");
    assert!(matches!(
        error,
        GuiError::UnsupportedWidget("set_font_dialog_data")
    ));
}

#[cfg(all(not(target_arch = "wasm32"), not(feature = "widgets-pickers")))]
#[test]
fn test_host_non_picker_feature_slice_gates_picker_creation_and_keeps_host_setters() {
    let mut backend = WebBackend::new();

    for (offset, kind) in [
        WidgetKind::FileChooserDialog,
        WidgetKind::ColorDialog,
        WidgetKind::Calendar,
        WidgetKind::DatePicker,
        WidgetKind::FontDialog,
    ]
    .into_iter()
    .enumerate()
    {
        let err = backend
            .create_widget(&WidgetSpec::new(WidgetId(930 + offset as u64), kind))
            .expect_err("picker creation must be gated behind widgets-pickers");
        assert!(
            matches!(err, GuiError::UnsupportedWidget(_)),
            "expected UnsupportedWidget for {kind:?} without widgets-pickers, got {err:?}"
        );
    }

    let date_id = WidgetId(935);
    backend.register_test_widget(date_id, WidgetKind::DatePicker);
    backend
        .set_date_value(date_id, "2026-11-26")
        .expect("host date setter remains available");
    assert_eq!(backend.date_value(date_id), Some("2026-11-26"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_tree_completion_theme_and_image_setters_cover_the_showcase_build() {
    let mut backend = WebBackend::new();

    let tree = WidgetId(920);
    backend.register_test_widget(tree, WidgetKind::TreeView);
    let items = vec![TreeItem::new("Root")
        .with_child(TreeItem::new("Child A"))
        .with_child(TreeItem::new("Child B"))];
    backend.set_tree_items(tree, &items).expect("tree items");
    assert_eq!(backend.tree_items(tree).unwrap().len(), 1);
    assert_eq!(backend.tree_items(tree).unwrap()[0].children.len(), 2);

    let input = WidgetId(921);
    backend.register_test_widget(input, WidgetKind::TextInput);
    let commands = vec!["add".to_string(), "attach".to_string()];
    backend
        .set_text_completion_items(input, &commands)
        .expect("completion items");
    assert_eq!(backend.text_completion_items(input), Some(&commands[..]));

    let label = WidgetId(922);
    backend.register_test_widget(label, WidgetKind::Label);
    backend
        .set_theme_override(label, ThemeOverride::Foreground(Color::rgb(88, 166, 255)))
        .expect("foreground override");
    backend
        .set_theme_override(label, ThemeOverride::FontSize(20.0))
        .expect("font-size override");
    assert_eq!(backend.theme_overrides(label).unwrap().len(), 2);
    backend
        .clear_theme_overrides(label)
        .expect("clear overrides");
    assert!(backend.theme_overrides(label).is_none());

    backend.set_theme(&Theme::dark()).expect("theme");
    assert_eq!(
        backend.active_theme().map(|theme| theme.mode),
        Some(native_gui_core::ThemeMode::Dark)
    );

    #[cfg(feature = "widgets-media")]
    {
        let image = WidgetId(923);
        backend.register_test_widget(image, WidgetKind::Image);
        backend
            .set_image_source(image, "data:image/svg+xml,%3Csvg/%3E")
            .expect("image source");
        assert_eq!(
            backend.image_source(image),
            Some("data:image/svg+xml,%3Csvg/%3E")
        );
    }
}

// ---------------------------------------------------------------------------
// Visible content for the repaired gallery scenes (browser DOM)
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_alert_and_file_chooser_scenes_mount_visible_controls() {
    let mut backend = WebBackend::new();

    let alert = WidgetId(950);
    let mut alert_spec = WidgetSpec::new(alert, WidgetKind::AlertDialog);
    alert_spec.text = Some("This is an info message".to_string());
    backend.create_widget(&alert_spec).expect("alert dialog");
    backend
        .set_alert_level(alert, native_gui_core::AlertLevel::Info)
        .expect("alert level");
    let alert_el = backend.element(alert).cloned().expect("alert element");
    assert_eq!(
        alert_el.get_attribute("open").as_deref(),
        Some(""),
        "an alert dialog without `open` renders nothing in bare mode"
    );
    assert_eq!(
        alert_el
            .style()
            .get_property_value("display")
            .unwrap_or_default(),
        "flex"
    );
    assert_eq!(
        alert_el
            .style()
            .get_property_value("flex-direction")
            .unwrap_or_default(),
        "row"
    );
    assert!(alert_el
        .text_content()
        .unwrap_or_default()
        .contains("This is an info message"));

    let chooser = WidgetId(951);
    let mut chooser_spec = WidgetSpec::new(chooser, WidgetKind::FileChooserDialog);
    chooser_spec.text = Some("Choose a file...".to_string());
    backend.create_widget(&chooser_spec).expect("file chooser");
    let chooser_el = backend.element(chooser).cloned().expect("file element");
    assert_eq!(chooser_el.tag_name().to_lowercase(), "label");
    assert_eq!(chooser_el.class_name(), "ng-file-chooser-button");
    assert_eq!(
        chooser_el.get_attribute("aria-label").as_deref(),
        Some("Choose a file...")
    );
    let file_input = chooser_el
        .query_selector("input[type=\"file\"]")
        .expect("query file input")
        .expect("nested native file input");
    assert_eq!(file_input.get_attribute("type").as_deref(), Some("file"));

    backend.remove(alert).expect("remove alert");
    backend.remove(chooser).expect("remove chooser");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_tree_image_and_calendar_scenes_mount_real_content() {
    let mut backend = WebBackend::new();

    let tree = WidgetId(960);
    let mut tree_spec = WidgetSpec::new(tree, WidgetKind::TreeView);
    tree_spec.tree_items = vec![TreeItem::new("Root")
        .with_child(TreeItem::new("Child A"))
        .with_child(TreeItem::new("Child B"))];
    backend.create_widget(&tree_spec).expect("tree view");
    let tree_el = backend.element(tree).cloned().expect("tree element");
    assert_eq!(
        tree_el
            .query_selector_all(".ng-tree-item")
            .expect("tree rows")
            .length(),
        3
    );
    assert!(tree_el
        .text_content()
        .unwrap_or_default()
        .contains("Child B"));

    let calendar = WidgetId(961);
    let calendar_spec = WidgetSpec::new(calendar, WidgetKind::Calendar);
    backend.create_widget(&calendar_spec).expect("calendar");
    backend
        .set_calendar_selected_dates(calendar, &[CalendarDate::new(2026, 10, 3)])
        .expect("calendar dates");
    let calendar_el = backend.element(calendar).cloned().expect("calendar");
    assert_eq!(
        calendar_el.get_attribute("data-month").as_deref(),
        Some("2026-10")
    );
    let selected = calendar_el
        .query_selector(".ng-calendar-day[aria-selected='true']")
        .expect("calendar selection query")
        .expect("selected day");
    assert_eq!(
        selected.get_attribute("data-date").as_deref(),
        Some("2026-10-03")
    );

    #[cfg(feature = "widgets-media")]
    {
        let image = WidgetId(962);
        let image_spec = WidgetSpec::new(image, WidgetKind::Image);
        backend.create_widget(&image_spec).expect("image");
        backend
            .set_image_source(image, "data:image/svg+xml,%3Csvg/%3E")
            .expect("image source");
        let image_el = backend.element(image).cloned().expect("image element");
        assert!(image_el
            .get_attribute("src")
            .unwrap_or_default()
            .starts_with("data:image/svg+xml"));
    }

    backend.remove(tree).expect("remove tree");
    backend.remove(calendar).expect("remove calendar");
    #[cfg(feature = "widgets-media")]
    backend.remove(WidgetId(962)).expect("remove image");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_data_grid_completion_and_theme_setters_render() {
    let mut backend = WebBackend::new();

    let grid = WidgetId(970);
    backend
        .create_widget(&WidgetSpec::new(grid, WidgetKind::DataGrid))
        .expect("data grid");
    backend
        .set_data_grid_rows(
            grid,
            Arc::new(vec![
                vec!["Write launch notes".to_string(), "Ada".to_string()],
                vec!["Review API surface".to_string(), "Grace".to_string()],
            ]),
        )
        .expect("grid rows");
    let grid_el = backend.element(grid).cloned().expect("grid element");
    assert_eq!(
        grid_el
            .query_selector_all(".ng-data-grid-cell")
            .expect("grid cells")
            .length(),
        4
    );
    assert!(grid_el.text_content().unwrap_or_default().contains("Grace"));

    let input = WidgetId(971);
    backend
        .create_widget(&WidgetSpec::new(input, WidgetKind::TextInput))
        .expect("text input");
    backend
        .set_text_completion_items(input, &["add".to_string(), "attach".to_string()])
        .expect("completion items");
    let input_el = backend.element(input).cloned().expect("input element");
    assert_eq!(
        input_el.get_attribute("data-completion-count").as_deref(),
        Some("2")
    );
    let list_id = input_el.get_attribute("list").expect("list attribute");
    let document = web_sys::window().unwrap().document().unwrap();
    let datalist = document
        .get_element_by_id(&list_id)
        .expect("datalist element");
    assert_eq!(
        datalist
            .query_selector_all("option")
            .expect("datalist options")
            .length(),
        2
    );

    let label = WidgetId(972);
    let mut label_spec = WidgetSpec::new(label, WidgetKind::Label);
    label_spec.text = Some("Body text".to_string());
    backend.create_widget(&label_spec).expect("label");
    backend
        .set_theme_override(label, ThemeOverride::Foreground(Color::rgb(88, 166, 255)))
        .expect("theme override");
    let label_el = backend.element(label).cloned().expect("label element");
    assert_eq!(
        label_el
            .style()
            .get_property_value("color")
            .unwrap_or_default(),
        "rgb(88, 166, 255)"
    );
    backend.set_theme(&Theme::dark()).expect("theme");
    assert_eq!(
        backend.active_theme().map(|theme| theme.mode),
        Some(native_gui_core::ThemeMode::Dark)
    );

    backend.remove(grid).expect("remove grid");
    backend.remove(input).expect("remove input");
    backend.remove(label).expect("remove label");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_browser_combo_box_and_group_box_content() {
    let mut backend = WebBackend::new();

    // ComboBox created with pipe-separated text parses options
    let combo = WidgetId(980);
    let mut spec = WidgetSpec::new(combo, WidgetKind::ComboBox);
    spec.text = Some("Alpha|Beta|Gamma".to_owned());
    assert!(backend.create_widget(&spec).is_ok());
    let el = backend.element(combo).cloned().expect("combo element");
    assert_eq!(el.tag_name().to_lowercase(), "select");
    let options = el.query_selector_all("option").expect("options");
    assert_eq!(options.length(), 3);
    assert_eq!(
        backend.list_items(combo),
        Some(&["Alpha".to_string(), "Beta".to_string(), "Gamma".to_string()][..])
    );

    // GroupBox renders legend element with title text
    let group = WidgetId(981);
    let mut group_spec = WidgetSpec::new(group, WidgetKind::GroupBox);
    group_spec.text = Some("Settings Group".to_owned());
    assert!(backend.create_widget(&group_spec).is_ok());
    let group_el = backend.element(group).cloned().expect("group element");
    let legend = group_el
        .query_selector("legend")
        .expect("query legend")
        .expect("legend element exists");
    assert_eq!(legend.text_content().unwrap(), "Settings Group");

    backend.remove(combo).expect("remove combo");
    backend.remove(group).expect("remove group");
}

#[cfg(all(target_arch = "wasm32", feature = "widgets-choice"))]
#[wasm_bindgen_test]
fn test_wasm_browser_dom_multi_select() {
    let mut backend = WebBackend::new();

    let win_id = WidgetId(900);
    let win_spec = WidgetSpec::new(win_id, WidgetKind::Window);
    assert!(backend.create_widget(&win_spec).is_ok());

    let multi_id = WidgetId(901);
    let mut multi_spec = WidgetSpec::new(multi_id, WidgetKind::MultiSelect);
    multi_spec.text = Some("Alpha|Beta|Gamma|Delta".to_string());
    multi_spec.selected_indices = vec![0, 2];
    assert!(backend.create_widget(&multi_spec).is_ok());
    assert!(backend.add_child(win_id, multi_id).is_ok());

    let el = backend
        .element(multi_id)
        .cloned()
        .expect("MultiSelect element must exist");
    assert_eq!(el.tag_name().to_lowercase(), "select");
    assert!(el.class_name().contains("ng-multi-select"));
    assert_eq!(el.get_attribute("size").as_deref(), Some("8"));
    assert!(
        el.has_attribute("multiple"),
        "MultiSelect must have multiple attribute"
    );

    // Read back initial selections
    assert_eq!(backend.multi_selected_indices(multi_id), Some(vec![0, 2]));

    // Programmatic set_selected_indices updates DOM
    assert!(backend.set_selected_indices(multi_id, &[1, 3]).is_ok());
    assert_eq!(backend.multi_selected_indices(multi_id), Some(vec![1, 3]));

    // Removal cleanup
    assert!(backend.remove(multi_id).is_ok());
    assert_eq!(backend.multi_selected_indices(multi_id), None);
}

#[cfg(all(not(target_arch = "wasm32"), feature = "widgets-choice"))]
#[test]
fn test_host_checkbox_and_radio_button_contracts() {
    let mut backend = WebBackend::new();

    let check = WidgetId(801);
    backend.register_test_widget(check, WidgetKind::Checkbox);
    assert!(backend.set_text(check, "Enable option").is_ok());
    assert_eq!(backend.widget_text(check), Some("Enable option"));
    assert!(backend.set_checked(check, true).is_ok());
    assert_eq!(backend.is_checked(check), Some(true));
    assert_eq!(backend.native_read_checked(check).unwrap(), Some(true));

    let radio = WidgetId(802);
    backend.register_test_widget(radio, WidgetKind::RadioButton);
    assert!(backend.set_text(radio, "Enable mode").is_ok());
    assert_eq!(backend.widget_text(radio), Some("Enable mode"));
    assert!(backend.set_checked(radio, true).is_ok());
    assert_eq!(backend.is_checked(radio), Some(true));
    assert_eq!(backend.native_read_checked(radio).unwrap(), Some(true));

    let label = WidgetId(803);
    backend.register_test_widget(label, WidgetKind::Label);
    assert_eq!(
        backend.set_checked(label, true),
        Err(GuiError::UnsupportedWidget("set_checked"))
    );
    assert_eq!(backend.native_read_checked(label).unwrap(), None);
}

#[cfg(all(not(target_arch = "wasm32"), feature = "widgets-choice"))]
#[test]
fn test_host_radio_button_mutual_exclusion_in_group() {
    let mut backend = WebBackend::new();

    let r1 = WidgetId(811);
    let r2 = WidgetId(812);
    let r3 = WidgetId(813);

    backend.register_test_radio(r1, Some("view-mode"));
    backend.register_test_radio(r2, Some("view-mode"));
    backend.register_test_radio(r3, Some("view-mode"));

    assert_eq!(backend.radio_group(r1), Some("view-mode"));
    assert_eq!(backend.radio_group(r2), Some("view-mode"));
    assert_eq!(backend.radio_group(r3), Some("view-mode"));
    assert_eq!(
        backend.radio_group_members("view-mode"),
        Some(&[r1, r2, r3][..])
    );

    // Initial state None
    assert_eq!(backend.is_checked(r1), None);
    assert_eq!(backend.is_checked(r2), None);
    assert_eq!(backend.is_checked(r3), None);

    // Check r1
    assert!(backend.set_checked(r1, true).is_ok());
    assert_eq!(backend.is_checked(r1), Some(true));
    assert_eq!(backend.is_checked(r2), Some(false));
    assert_eq!(backend.is_checked(r3), Some(false));

    // Check r2 -> r1 becomes false
    assert!(backend.set_checked(r2, true).is_ok());
    assert_eq!(backend.is_checked(r1), Some(false));
    assert_eq!(backend.is_checked(r2), Some(true));
    assert_eq!(backend.is_checked(r3), Some(false));

    // Check r3 -> r2 becomes false
    assert!(backend.set_checked(r3, true).is_ok());
    assert_eq!(backend.is_checked(r1), Some(false));
    assert_eq!(backend.is_checked(r2), Some(false));
    assert_eq!(backend.is_checked(r3), Some(true));
}

#[cfg(all(not(target_arch = "wasm32"), feature = "widgets-choice"))]
#[test]
fn test_host_radio_button_independent_groups() {
    let mut backend = WebBackend::new();

    let g1_r1 = WidgetId(821);
    let g1_r2 = WidgetId(822);
    let g2_r1 = WidgetId(831);
    let g2_r2 = WidgetId(832);

    backend.register_test_radio(g1_r1, Some("group-alpha"));
    backend.register_test_radio(g1_r2, Some("group-alpha"));
    backend.register_test_radio(g2_r1, Some("group-beta"));
    backend.register_test_radio(g2_r2, Some("group-beta"));

    assert!(backend.set_checked(g1_r1, true).is_ok());
    assert_eq!(backend.is_checked(g1_r1), Some(true));
    assert_eq!(backend.is_checked(g1_r2), Some(false));

    // Setting group-beta does not uncheck group-alpha
    assert!(backend.set_checked(g2_r1, true).is_ok());
    assert_eq!(backend.is_checked(g2_r1), Some(true));
    assert_eq!(backend.is_checked(g2_r2), Some(false));
    assert_eq!(backend.is_checked(g1_r1), Some(true));

    assert!(backend.set_checked(g2_r2, true).is_ok());
    assert_eq!(backend.is_checked(g2_r2), Some(true));
    assert_eq!(backend.is_checked(g2_r1), Some(false));
    assert_eq!(backend.is_checked(g1_r1), Some(true));
}

#[cfg(all(not(target_arch = "wasm32"), feature = "widgets-choice"))]
#[test]
fn test_host_radio_button_container_scoping_and_removal() {
    let mut backend = WebBackend::new();

    let parent_a = WidgetId(840);
    let parent_b = WidgetId(850);

    let ra1 = WidgetId(841);
    let ra2 = WidgetId(842);
    let rb1 = WidgetId(851);
    let rb2 = WidgetId(852);

    backend.register_test_radio_scoped(ra1, Some(parent_a), None);
    backend.register_test_radio_scoped(ra2, Some(parent_a), None);
    backend.register_test_radio_scoped(rb1, Some(parent_b), None);
    backend.register_test_radio_scoped(rb2, Some(parent_b), None);

    assert_eq!(backend.radio_group(ra1), Some("ng-radio-group-840"));
    assert_eq!(backend.radio_group(ra2), Some("ng-radio-group-840"));
    assert_eq!(backend.radio_group(rb1), Some("ng-radio-group-850"));
    assert_eq!(backend.radio_group(rb2), Some("ng-radio-group-850"));

    // Scoped container mutual exclusion
    assert!(backend.set_checked(ra1, true).is_ok());
    assert_eq!(backend.is_checked(ra1), Some(true));
    assert_eq!(backend.is_checked(ra2), Some(false));

    assert!(backend.set_checked(rb1, true).is_ok());
    assert_eq!(backend.is_checked(rb1), Some(true));
    assert_eq!(backend.is_checked(rb2), Some(false));
    assert_eq!(backend.is_checked(ra1), Some(true));

    assert!(backend.set_checked(ra2, true).is_ok());
    assert_eq!(backend.is_checked(ra2), Some(true));
    assert_eq!(backend.is_checked(ra1), Some(false));
    assert_eq!(backend.is_checked(rb1), Some(true));

    // Removal cleanup
    assert!(backend.remove(ra1).is_ok());
    assert_eq!(backend.radio_group(ra1), None);
    assert_eq!(backend.is_checked(ra1), None);
    assert_eq!(
        backend.radio_group_members("ng-radio-group-840"),
        Some(&[ra2][..])
    );

    assert!(backend.remove(ra2).is_ok());
    assert_eq!(backend.radio_group(ra2), None);
    assert_eq!(backend.radio_group_members("ng-radio-group-840"), None);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_combo_box_and_group_box_contracts() {
    let mut backend = WebBackend::new();

    let combo = WidgetId(850);
    backend.register_test_widget(combo, WidgetKind::ComboBox);

    // Dynamic set_combo_box_items updates list
    assert!(backend
        .set_combo_box_items(combo, &["X".to_string(), "Y".to_string()])
        .is_ok());
    assert_eq!(
        backend.list_items(combo),
        Some(&["X".to_string(), "Y".to_string()][..])
    );

    // GroupBox maintains container config and label
    let group = WidgetId(851);
    backend.register_test_widget(group, WidgetKind::GroupBox);
    assert!(backend.set_text(group, "Settings").is_ok());
    assert_eq!(backend.widget_text(group), Some("Settings"));

    let check = WidgetId(852);
    backend.register_test_widget(check, WidgetKind::Checkbox);
    assert!(backend.set_text(check, "Enable feature").is_ok());
    assert_eq!(backend.widget_text(check), Some("Enable feature"));

    assert!(backend.remove(combo).is_ok());
    assert!(backend.remove(group).is_ok());
    assert!(backend.remove(check).is_ok());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_multi_select_contracts() {
    let mut backend = WebBackend::new();

    let multi_id = WidgetId(860);
    backend.register_test_widget(multi_id, WidgetKind::MultiSelect);

    // Initial state is None
    assert_eq!(backend.multi_selected_indices(multi_id), None);

    // Dynamic set_selected_indices records indices
    assert!(backend.set_selected_indices(multi_id, &[0, 2, 3]).is_ok());
    assert_eq!(
        backend.multi_selected_indices(multi_id),
        Some(vec![0, 2, 3])
    );

    // Updating selection
    assert!(backend.set_selected_indices(multi_id, &[1]).is_ok());
    assert_eq!(backend.multi_selected_indices(multi_id), Some(vec![1]));

    // Setting indices on unsupported widget errors with UnsupportedWidget
    let btn_id = WidgetId(861);
    backend.register_test_widget(btn_id, WidgetKind::Button);
    assert_eq!(
        backend.set_selected_indices(btn_id, &[0]),
        Err(GuiError::UnsupportedWidget("set_selected_indices"))
    );

    // Removal cleanup
    assert!(backend.remove(multi_id).is_ok());
    assert_eq!(backend.multi_selected_indices(multi_id), None);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_full_catalog_and_property_contracts() {
    let mut backend = WebBackend::new();

    #[cfg(feature = "widgets-range")]
    {
        // 1. Slider: range and value contracts
        let slider_id = WidgetId(910);
        backend.register_test_widget(slider_id, WidgetKind::Slider);
        assert!(backend.set_range(slider_id, 0, 100).is_ok());
        assert_eq!(backend.widget_range(slider_id), Some((0, 100)));
        assert!(backend.set_value(slider_id, 42).is_ok());
        assert_eq!(backend.widget_value(slider_id), Some(42));

        // 2. SpinBox: range, step, and value contracts
        let spin_id = WidgetId(911);
        backend.register_test_widget(spin_id, WidgetKind::SpinBox);
        assert!(backend.set_range(spin_id, 1, 50).is_ok());
        assert_eq!(backend.widget_range(spin_id), Some((1, 50)));
        assert!(backend.set_step(spin_id, 5).is_ok());
        assert_eq!(backend.widget_step(spin_id), Some(5));
        assert!(backend.set_value(spin_id, 15).is_ok());
        assert_eq!(backend.widget_value(spin_id), Some(15));
    }

    // 3. Separator
    let sep_id = WidgetId(912);
    backend.register_test_widget(sep_id, WidgetKind::Separator);
    assert!(backend.remove(sep_id).is_ok());

    // 4. LinkLabel: link URL contract
    let link_id = WidgetId(913);
    backend.register_test_widget(link_id, WidgetKind::LinkLabel);
    assert!(backend
        .set_link_url(link_id, "https://nativegui.dev")
        .is_ok());
    assert_eq!(backend.link_url(link_id), Some("https://nativegui.dev"));

    // 5. ListView: list items and selection contract
    let list_id = WidgetId(914);
    backend.register_test_widget(list_id, WidgetKind::ListView);
    assert!(backend
        .set_list_items(list_id, &["Item 1".to_string(), "Item 2".to_string()])
        .is_ok());
    assert_eq!(
        backend.list_items(list_id),
        Some(&["Item 1".to_string(), "Item 2".to_string()][..])
    );
    assert!(backend.set_selected_index(list_id, 1).is_ok());
    assert_eq!(backend.selected_index(list_id), Some(1));

    // 6. TextArea and TextInput: text and placeholder contracts
    let area_id = WidgetId(915);
    backend.register_test_widget(area_id, WidgetKind::TextArea);
    assert!(backend.set_text(area_id, "Multi\nLine\nText").is_ok());
    assert_eq!(backend.widget_text(area_id), Some("Multi\nLine\nText"));
    assert_eq!(
        backend.set_placeholder_text(area_id, "Enter description..."),
        Err(GuiError::UnsupportedWidget("set_placeholder_text"))
    );

    let input_id = WidgetId(925);
    backend.register_test_widget(input_id, WidgetKind::TextInput);
    assert!(backend.set_placeholder_text(input_id, "Search...").is_ok());
    assert_eq!(backend.placeholder_text(input_id), Some("Search..."));

    #[cfg(feature = "widgets-range")]
    {
        // 7. ProgressBar: progress value contract (and verify range is rejected)
        let prog_id = WidgetId(916);
        backend.register_test_widget(prog_id, WidgetKind::ProgressBar);
        assert_eq!(
            backend.set_range(prog_id, 0, 100),
            Err(GuiError::UnsupportedWidget("set_range"))
        );
        assert!(backend.set_value(prog_id, 80).is_ok());
        assert_eq!(backend.widget_value(prog_id), Some(80));
    }

    // 8. DataList: items and selection contract
    let dlist_id = WidgetId(917);
    backend.register_test_widget(dlist_id, WidgetKind::DataList);
    assert!(backend
        .set_data_list_items(dlist_id, &["Row A".to_string(), "Row B".to_string()])
        .is_ok());
    assert_eq!(
        backend.list_items(dlist_id),
        Some(&["Row A".to_string(), "Row B".to_string()][..])
    );
    assert!(backend.set_selected_index(dlist_id, 0).is_ok());
    assert_eq!(backend.selected_index(dlist_id), Some(0));

    // 9. ColorDialog: color dialog data contract
    let color_id = WidgetId(918);
    backend.register_test_widget(color_id, WidgetKind::ColorDialog);
    let color_data = native_gui_core::pickers::ColorDialogData::new(
        native_gui_core::pickers::Rgba::rgb(30, 60, 90),
    );
    assert!(backend.set_color_dialog_data(color_id, &color_data).is_ok());
    assert_eq!(backend.color_dialog_data(color_id), Some(&color_data));

    // 10. Toolbar: creation and removal
    let tb_id = WidgetId(919);
    backend.register_test_widget(tb_id, WidgetKind::Toolbar);
    assert!(backend.remove(tb_id).is_ok());

    // 11. RichText: rich text text content and removal
    let rt_id = WidgetId(920);
    backend.register_test_widget(rt_id, WidgetKind::RichText);
    assert!(backend.set_text(rt_id, "Formatted text paragraph").is_ok());
    assert_eq!(backend.widget_text(rt_id), Some("Formatted text paragraph"));
    assert!(backend.remove(rt_id).is_ok());

    // 12. Full catalog verification: ensure all 34 WidgetKind variants register
    let all_kinds = [
        WidgetKind::Window,
        WidgetKind::Container,
        WidgetKind::Label,
        WidgetKind::Button,
        WidgetKind::RadioButton,
        #[cfg(feature = "widgets-range")]
        WidgetKind::Slider,
        #[cfg(feature = "widgets-range")]
        WidgetKind::SpinBox,
        WidgetKind::Separator,
        WidgetKind::GroupBox,
        WidgetKind::Tabs,
        #[cfg(feature = "widgets-media")]
        WidgetKind::Image,
        WidgetKind::DatePicker,
        WidgetKind::LinkLabel,
        WidgetKind::ListView,
        WidgetKind::TreeView,
        WidgetKind::SplitPane,
        WidgetKind::FileChooserDialog,
        WidgetKind::AlertDialog,
        WidgetKind::TextInput,
        WidgetKind::TextArea,
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::VulkanCanvas,
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::MetalCanvas,
        WidgetKind::Checkbox,
        WidgetKind::ComboBox,
        #[cfg(feature = "widgets-range")]
        WidgetKind::ProgressBar,
        WidgetKind::DataList,
        WidgetKind::DataGrid,
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::Canvas,
        WidgetKind::ColorDialog,
        WidgetKind::FontDialog,
        WidgetKind::Toolbar,
        WidgetKind::Calendar,
        WidgetKind::RichText,
        WidgetKind::MultiSelect,
    ];

    for (i, &kind) in all_kinds.iter().enumerate() {
        let test_id = WidgetId(1000 + i as u64);
        backend.register_test_widget(test_id, kind);
        assert!(backend.remove(test_id).is_ok());
    }
}

#[cfg(all(target_arch = "wasm32", feature = "widgets-containers"))]
#[wasm_bindgen_test]
fn test_wasm_split_pane_renders_visible_8px_sash_and_separates_panes() {
    use native_gui_core::{ContainerDirection, Ui};

    let mut ui = Ui::new(WebBackend::new());
    let window = ui.create(WidgetKind::Window, Some("Split test")).unwrap();
    let split = ui.create(WidgetKind::SplitPane, None).unwrap();
    ui.attach(window, split).unwrap();
    ui.set_flex_grow(split, 1.0).unwrap();
    ui.set_container_direction(split, ContainerDirection::Horizontal)
        .unwrap();

    let left = ui.create(WidgetKind::Label, Some("Left pane")).unwrap();
    let right = ui.create(WidgetKind::Label, Some("Right pane")).unwrap();
    ui.attach(split, left).unwrap();
    ui.attach(split, right).unwrap();
    ui.set_flex_grow(left, 1.0).unwrap();
    ui.set_flex_grow(right, 1.0).unwrap();

    ui.compute_layout(window, 480.0, 240.0).unwrap();

    let split_el = ui.backend().element(split).unwrap().clone();
    let sash = split_el
        .query_selector(".ng-split-sash")
        .expect("query sash")
        .expect("SplitPane must mount .ng-split-sash element");
    assert_eq!(sash.get_attribute("role").as_deref(), Some("separator"));
    assert_eq!(
        sash.get_attribute("aria-orientation").as_deref(),
        Some("vertical")
    );
    let sash_rect = sash.get_bounding_client_rect();
    assert!(
        (7.5..=8.5).contains(&sash_rect.width()),
        "SplitPane divider sash width must be 8 px, got {}",
        sash_rect.width()
    );
    assert!(sash_rect.height() >= 239.0);

    let left_rect = ui
        .backend()
        .element(left)
        .unwrap()
        .get_bounding_client_rect();
    let right_rect = ui
        .backend()
        .element(right)
        .unwrap()
        .get_bounding_client_rect();
    assert!(
        left_rect.right() <= sash_rect.left() + 0.5 && sash_rect.right() <= right_rect.left() + 0.5,
        "left ({:?}), sash ({:?}), and right ({:?}) must not overlap",
        left_rect.width(),
        sash_rect.width(),
        right_rect.width()
    );
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_wasm_label_typography_and_data_list_rows_prevent_clipping() {
    use native_gui_core::{ContainerDirection, LabelWrap, ThemeOverride, Ui};

    let mut ui = Ui::new(WebBackend::new());
    let window = ui.create(WidgetKind::Window, Some("Typography")).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, root).unwrap();
    ui.set_flex_grow(root, 1.0).unwrap();

    let row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(row, ContainerDirection::Horizontal)
        .unwrap();
    ui.attach(root, row).unwrap();

    let status = ui
        .create(
            WidgetKind::Label,
            Some("Connected - ws://127.0.0.1:9000 (3 messages)"),
        )
        .unwrap();
    ui.attach(row, status).unwrap();

    let heading = ui
        .create(WidgetKind::Label, Some("All Native Widgets"))
        .unwrap();
    ui.attach(root, heading).unwrap();
    ui.set_size(heading, 360, 34).unwrap();
    ui.set_theme_override(heading, ThemeOverride::FontSize(24.0))
        .unwrap();
    // Calling set_label_wrap after set_theme_override must preserve font-size/line-height.
    ui.set_label_wrap(heading, LabelWrap::None).unwrap();

    #[cfg(feature = "widgets-data")]
    let list = {
        let list = ui.create(WidgetKind::DataList, None).unwrap();
        let items: Vec<String> = (1..=14)
            .map(|i| format!("Row {} · Control item", i))
            .collect();
        ui.set_data_list_items(list, &items).unwrap();
        ui.attach(root, list).unwrap();
        ui.set_size(list, 400, 210).unwrap();
        list
    };

    ui.compute_layout(window, 480.0, 400.0).unwrap();

    let status_el = ui.backend().element(status).unwrap();
    assert!(
        status_el.scroll_width() <= status_el.client_width() + 1,
        "Unwrapped row status label must not truncate: scrollWidth={} clientWidth={}",
        status_el.scroll_width(),
        status_el.client_width()
    );

    let heading_el = ui.backend().element(heading).unwrap();
    let heading_style = heading_el.style();
    assert_eq!(
        heading_style
            .get_property_value("font-size")
            .unwrap_or_default(),
        "24pt"
    );
    assert_eq!(
        heading_style
            .get_property_value("line-height")
            .unwrap_or_default(),
        "1"
    );

    #[cfg(feature = "widgets-data")]
    {
        let list_el = ui.backend().element(list).unwrap();
        let first_opt = list_el
            .query_selector("option")
            .expect("query option")
            .expect("DataList option");
        let opt_html: web_sys::HtmlElement = first_opt.dyn_into().unwrap();
        assert_eq!(
            opt_html
                .style()
                .get_property_value("height")
                .unwrap_or_default(),
            "20px"
        );
    }
}

#[cfg(all(
    target_arch = "wasm32",
    feature = "widgets-containers",
    feature = "widgets-choice",
    feature = "widgets-text",
    feature = "widgets-canvas"
))]
#[wasm_bindgen_test]
fn test_wasm_issues_110_111_112_layout_contracts() {
    use native_gui_core::{ContainerDirection, Ui};

    // Issue #110: toolbar row keeps natural height when SplitPane/Tabs overflow
    {
        let mut ui = Ui::new(WebBackend::new());
        let window = ui.create(WidgetKind::Window, Some("Web #110")).unwrap();
        let root = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .unwrap();
        let toolbar_row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(toolbar_row, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_container_padding(toolbar_row, 4).unwrap();
        let toolbar = ui.create(WidgetKind::Toolbar, None).unwrap();
        ui.set_flex_grow(toolbar, 1.0).unwrap();
        ui.attach(toolbar_row, toolbar).unwrap();
        let cb = ui.create(WidgetKind::Checkbox, Some("Opt")).unwrap();
        ui.attach(toolbar_row, cb).unwrap();

        let split = ui.create(WidgetKind::SplitPane, None).unwrap();
        ui.set_flex_grow(split, 1.0).unwrap();
        let left = ui.create(WidgetKind::Container, None).unwrap();
        let right = ui.create(WidgetKind::Container, None).unwrap();
        let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
        let page = ui.create(WidgetKind::Container, None).unwrap();
        for i in 0..32 {
            let lbl = ui
                .create(WidgetKind::Label, Some(&format!("Field {i}")))
                .unwrap();
            ui.attach(page, lbl).unwrap();
        }
        ui.attach(tabs, page).unwrap();
        ui.set_tab_items(tabs, &["Props".to_owned()]).unwrap();
        ui.attach(right, tabs).unwrap();
        ui.attach(split, left).unwrap();
        ui.attach(split, right).unwrap();

        ui.attach(root, toolbar_row).unwrap();
        ui.attach(root, split).unwrap();
        ui.attach(window, root).unwrap();
        ui.compute_layout(window, 800.0, 480.0).unwrap();

        let tb_h = ui
            .backend()
            .element(toolbar)
            .unwrap()
            .get_bounding_client_rect()
            .height();
        let row_h = ui
            .backend()
            .element(toolbar_row)
            .unwrap()
            .get_bounding_client_rect()
            .height();
        assert!(row_h >= tb_h, "Web toolbar_row ({row_h}) < toolbar ({tb_h})");
    }

    // Issue #111: short Checkbox and RadioButton stay compact
    {
        let mut ui = Ui::new(WebBackend::new());
        let window = ui.create(WidgetKind::Window, Some("Web #111")).unwrap();
        let row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .unwrap();
        let cb = ui.create(WidgetKind::Checkbox, Some("Grid")).unwrap();
        ui.set_min_size(cb, 80, 26).unwrap();
        let rb = ui.create(WidgetKind::RadioButton, Some("A")).unwrap();
        ui.attach(row, cb).unwrap();
        ui.attach(row, rb).unwrap();
        ui.attach(window, row).unwrap();
        ui.compute_layout(window, 560.0, 180.0).unwrap();

        let cb_w = ui
            .backend()
            .element(cb)
            .unwrap()
            .get_bounding_client_rect()
            .width();
        let rb_w = ui
            .backend()
            .element(rb)
            .unwrap()
            .get_bounding_client_rect()
            .width();
        assert!(cb_w >= 79.0 && cb_w < 140.0, "Web cb width={cb_w}");
        assert!(rb_w < 120.0, "Web rb width={rb_w}");
    }

    // Issue #112: Tabs page buttons/labels keep readable height; Tabs & TextInput stretch
    {
        let mut ui = Ui::new(WebBackend::new());
        let window = ui.create(WidgetKind::Window, Some("Web #112")).unwrap();
        let root = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .unwrap();
        ui.set_container_padding(root, 8).unwrap();
        let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
        ui.set_flex_grow(tabs, 1.0).unwrap();
        let page = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(page, ContainerDirection::Vertical)
            .unwrap();
        let search = ui.create(WidgetKind::TextInput, Some("")).unwrap();
        ui.set_min_size(search, 0, 26).unwrap();
        let canvas = ui.create(WidgetKind::Canvas, None).unwrap();
        ui.set_min_size(canvas, 0, 180).unwrap();
        let btn = ui.create(WidgetKind::Button, Some("Add Selected")).unwrap();
        let lbl = ui
            .create(WidgetKind::Label, Some("0 of 0 items | Nothing selected"))
            .unwrap();
        ui.attach(page, search).unwrap();
        ui.attach(page, canvas).unwrap();
        ui.attach(page, btn).unwrap();
        ui.attach(page, lbl).unwrap();
        ui.attach(tabs, page).unwrap();
        ui.set_tab_items(tabs, &["Items".to_owned()]).unwrap();
        ui.attach(root, tabs).unwrap();
        ui.attach(window, root).unwrap();
        ui.compute_layout(window, 420.0, 420.0).unwrap();

        let tabs_w = ui
            .backend()
            .element(tabs)
            .unwrap()
            .get_bounding_client_rect()
            .width();
        let search_w = ui
            .backend()
            .element(search)
            .unwrap()
            .get_bounding_client_rect()
            .width();
        let btn_h = ui
            .backend()
            .element(btn)
            .unwrap()
            .get_bounding_client_rect()
            .height();
        let lbl_h = ui
            .backend()
            .element(lbl)
            .unwrap()
            .get_bounding_client_rect()
            .height();
        assert!(tabs_w >= 390.0, "Web tabs width={tabs_w}");
        assert!(search_w >= 370.0, "Web search width={search_w}");
        assert!(btn_h >= 24.0, "Web btn height={btn_h}");
        assert!(lbl_h >= 14.0, "Web lbl height={lbl_h}");
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn test_host_issue_110_toolbar_has_min_compressed_height() {
    let mut backend = WebBackend::new();
    let id = WidgetId(1100);
    backend.register_test_widget(id, WidgetKind::Toolbar);
    // Non-wasm host toolbar has no DOM rect yet so natural_size returns None
    // (on wasm32 DOM it returns the toolbar bounding rect and min_compressed_size
    // protects it from vertical compression).
    assert_eq!(backend.min_compressed_size(id), None);
}
