//! Compile harness for `ui_snippet` (style "node"): the block between the
//! markers is verbatim tool output, compiled by the authoring test.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetId};

#[allow(dead_code)]
pub fn build(ui: &mut Ui<MockBackend>) -> (WidgetId, WidgetId, WidgetId, usize) {
    // >>> begin generated snippet
    let mut root = native_gui_rs::WidgetId(0);
    let mut panel = native_gui_rs::WidgetId(0);
    let mut status = native_gui_rs::WidgetId(0);
    let mut remember = native_gui_rs::WidgetId(0);
    let mut zoom = native_gui_rs::WidgetId(0);
    let node_status = native_gui_rs::declarative::Node::new(native_gui_rs::WidgetKind::Label)
        .text("ready")
        .bind_id(&mut status);
    let node_remember = native_gui_rs::declarative::Node::new(native_gui_rs::WidgetKind::Checkbox)
        .text("Remember me")
        .bind_id(&mut remember);
    let node_panel = native_gui_rs::declarative::Node::new(native_gui_rs::WidgetKind::Container)
        .size(320.0, 200.0)
        .flex_direction(native_gui_rs::taffy::style::FlexDirection::Column)
        .gap(4.0, 4.0)
        .padding(8.0)
        .child(node_status)
        .child(node_remember)
        .bind_id(&mut panel);
    let node_zoom =
        native_gui_rs::declarative::Node::new(native_gui_rs::WidgetKind::Slider).bind_id(&mut zoom);
    let mut node_root = native_gui_rs::declarative::Node::new(native_gui_rs::WidgetKind::Window)
        .text("Node demo")
        .child(node_panel)
        .child(node_zoom)
        .bind_id(&mut root);
    native_gui_rs::declarative::DeclarativeUi::render(ui, &mut node_root)
        .expect("ui_snippet: render");
    ui.set_tooltip(status, "State")
        .expect("ui_snippet: set_tooltip");
    ui.set_enabled(status, false)
        .expect("ui_snippet: set_enabled");
    ui.set_checked(remember, true)
        .expect("ui_snippet: set_checked");
    ui.set_value(zoom, 7).expect("ui_snippet: set_value");

    let mut bindings = native_gui_rs::Bindings::new();
    bindings
        .checked(ui, remember, false)
        .expect("ui_snippet: bind checked");
    // <<< end generated snippet
    (zoom, remember, status, bindings.writes())
}
