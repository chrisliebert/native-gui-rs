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
        let split_frame = ui.backend().native_frame(split).expect("live split");
        assert_eq!(split_frame, (0, 0, width, height));
        let mut split_panes = Vec::new();
        for value in 1..=ui.widget_count() as u64 {
            let id = WidgetId(value);
            if id == window {
                continue;
            }
            let spec = ui.widget(id).expect("contiguous widget ids");
            if let (Some((x, y)), Some((w, h))) = (spec.position, spec.size) {
                let actual = ui.backend().native_frame(id).expect("live view");
                if spec.parent == Some(split) {
                    split_panes.push((id, (x, y, w, h), actual));
                } else {
                    assert_eq!(
                        actual,
                        (x, y, w, h),
                        "{:?} {id:?} must retain its shared frame at {width}x{height}",
                        spec.kind
                    );
                }
            }
        }
        assert_eq!(split_panes.len(), 2, "two split panes at {width}x{height}");
        let ((_, p1_spec, p1_actual), (_, _, p2_actual)) = (split_panes[0], split_panes[1]);
        assert_eq!(
            p1_actual,
            (0, 0, p1_spec.2, height),
            "first split pane keeps origin and divider position at {width}x{height}"
        );
        assert!(
            p2_actual.0 > p1_actual.2,
            "second split pane sits after NSSplitView divider ({p2_actual:?} vs {p1_actual:?})"
        );
        assert_eq!(p2_actual.1, 0);
        assert_eq!(p2_actual.3, height);
        assert!(
            (p2_actual.0 + p2_actual.2 - width).abs() <= 1,
            "second split pane reaches trailing edge at {width}x{height}: {p2_actual:?}"
        );
        println!("PASS shared native frames at {width}x{height}");
    }
    ui.remove(window).expect("cleanup");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("shared_layout_smoke requires macOS");
}
