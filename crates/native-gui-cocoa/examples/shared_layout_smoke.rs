//! Main-thread check that shared layout geometry survives native reflow.

#[cfg(target_os = "macos")]
fn main() {
    use native_gui_cocoa::MacosBackend;
    use native_gui_core::{ContainerDirection, Ui, WidgetId, WidgetKind};

    let mut ui = Ui::new(MacosBackend::new().expect("backend"));
    let window = ui
        .create(WidgetKind::Window, Some("Shared layout"))
        .expect("window");
    let root = ui.create(WidgetKind::Container, None).expect("root");
    ui.attach(window, root).expect("root child");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("vertical");
    ui.set_flex_grow(root, 1.0).expect("root grow");
    let split = ui.create(WidgetKind::SplitPane, None).expect("split");
    ui.set_container_direction(split, ContainerDirection::Horizontal)
        .expect("horizontal");
    ui.attach(root, split).expect("split child");
    ui.set_flex_grow(split, 1.0).expect("split grow");
    for (grow, text, kind) in [
        (0.35, "Tables in Database", WidgetKind::ListView),
        (0.65, "SQL Query", WidgetKind::DataGrid),
    ] {
        let pane = ui.create(WidgetKind::Container, None).expect("pane");
        ui.attach(split, pane).expect("pane child");
        ui.set_container_direction(pane, ContainerDirection::Vertical)
            .expect("pane direction");
        ui.set_flex_grow(pane, grow).expect("pane grow");
        ui.set_min_size(pane, 300, 0).expect("pane minimum");
        let label = ui.create(WidgetKind::Label, Some(text)).expect("label");
        ui.attach(pane, label).expect("label child");
        let collection = ui.create(kind, None).expect("collection");
        ui.attach(pane, collection).expect("collection child");
        ui.set_flex_grow(collection, 1.0).expect("collection grow");
    }
    ui.set_layout_root(window).expect("layout root");
    for (width, height) in [(1024, 700), (1200, 800), (1024, 700)] {
        ui.set_size(window, width, height).expect("resize");
        ui.compute_layout(window, width as f32, height as f32)
            .expect("layout");
        ui.show(window).expect("show");
        for value in 1..=ui.widget_count() as u64 {
            let id = WidgetId(value);
            if id == window {
                continue;
            }
            let spec = ui.widget(id).expect("contiguous widget ids");
            if let (Some((x, y)), Some((w, h))) = (spec.position, spec.size) {
                let actual = ui.backend().native_frame(id).expect("live view");
                assert_eq!(
                    actual,
                    (x, y, w, h),
                    "{:?} {id:?} must retain its shared frame at {width}x{height}",
                    spec.kind
                );
            }
        }
        println!("PASS shared native frames at {width}x{height}");
    }
    ui.remove(window).expect("cleanup");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("shared_layout_smoke requires macOS");
}
