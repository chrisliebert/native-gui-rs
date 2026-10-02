#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn main() {
    use nrg::backend::macos_cocoa::MacosBackend;
    use nrg::{ContainerDirection, Ui, WidgetKind};
    let mut ui = Ui::new(MacosBackend::new().unwrap());
    let w = ui.create(WidgetKind::Window, Some("probe")).unwrap();
    let col = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(col, ContainerDirection::Vertical).unwrap();
    let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    let split = ui.create(WidgetKind::SplitPane, None).unwrap();
    let left = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(left, ContainerDirection::Vertical).unwrap();
    let l1 = ui.create(WidgetKind::DataList, None).unwrap();
    let l2 = ui.create(WidgetKind::DataList, None).unwrap();
    let center = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(center, ContainerDirection::Vertical).unwrap();
    let canvas = ui.create(WidgetKind::Canvas, None).unwrap();
    ui.set_size(canvas, 720, 480).unwrap();
    let lab = ui.create(WidgetKind::Label, Some("inspector")).unwrap();
    let status = ui.create(WidgetKind::Label, Some("status")).unwrap();
    ui.attach(w, col).unwrap();
    ui.attach(col, tabs).unwrap();
    ui.attach(col, split).unwrap();
    ui.attach(split, left).unwrap();
    ui.attach(left, l1).unwrap();
    ui.attach(left, l2).unwrap();
    ui.attach(split, center).unwrap();
    ui.attach(center, canvas).unwrap();
    ui.attach(center, lab).unwrap();
    ui.attach(col, status).unwrap();
    ui.set_size(w, 960, 600).unwrap();
    let page = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(tabs, page).unwrap();
    ui.set_layout_root(w).unwrap();
    ui.show(w).unwrap();
    ui.compute_layout(w, 960.0, 600.0).unwrap();
    for (n, id) in [("col", col), ("tabs", tabs), ("split", split), ("left", left), ("l1", l1), ("l2", l2), ("center", center), ("canvas", canvas), ("lab", lab), ("status", status)] {
        println!("ui {n}: pos {:?} size {:?}", ui.widget(id).unwrap().position, ui.widget(id).unwrap().size);
    }
    for (n, id) in [("col", col), ("tabs", tabs), ("split", split), ("left", left), ("l1", l1), ("l2", l2), ("center", center), ("canvas", canvas), ("lab", lab), ("status", status)] {
        println!("{n}: {:?}", ui.backend().native_frame(id));
    }
}
#[cfg(not(all(target_os = "macos", feature = "cocoa-backend")))]
fn main() {}
