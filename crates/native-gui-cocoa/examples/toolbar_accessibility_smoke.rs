//! Main-thread icon-only toolbar accessibility and update contract.

#[cfg(target_os = "macos")]
fn main() {
    use native_gui_cocoa::MacosBackend;
    use native_gui_core::{
        IconRole, ToolDisplay, ToolId, ToolSpec, ToolUpdate, ToolbarItem, Ui, WidgetKind,
    };

    let mut ui = Ui::new(MacosBackend::new().expect("backend"));
    let window = ui
        .create(WidgetKind::Window, Some("Toolbar access"))
        .expect("window");
    let toolbar = ui.create(WidgetKind::Toolbar, None).expect("toolbar");
    let tool = ToolSpec::new(ToolId(7), "")
        .with_accessible_label("Open document")
        .with_icon(IconRole::Open)
        .with_display(ToolDisplay::IconOnly);
    ui.set_toolbar_items(toolbar, vec![ToolbarItem::Tool(tool)])
        .expect("items");
    ui.attach(window, toolbar).expect("attach toolbar");
    assert_eq!(
        ui.backend()
            .native_toolbar_accessible_names(toolbar)
            .unwrap(),
        ["Open document"]
    );
    println!("PASS icon-only native item announces its explicit accessible name");
    ui.update_tool(
        toolbar,
        ToolId(7),
        ToolUpdate::new().with_accessible_label("Open file"),
    )
    .expect("update name");
    assert_eq!(
        ui.backend()
            .native_toolbar_accessible_names(toolbar)
            .unwrap(),
        ["Open file"]
    );
    println!("PASS native accessible name follows tool updates");
    ui.remove(window).expect("cleanup");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("toolbar_accessibility_smoke requires macOS");
}
