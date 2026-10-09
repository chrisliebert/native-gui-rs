//! Live dynamic-menu regression, run on AppKit's main thread rather than libtest workers.

#[cfg(target_os = "macos")]
fn main() {
    use native_gui_cocoa::MacosBackend;
    use native_gui_core::Ui;

    let mut ui = Ui::new(MacosBackend::new().expect("create Cocoa backend"));
    let root = ui.create_menu().expect("create root");
    let recent = ui.add_submenu(root, "Recent").expect("create submenu");
    let first = ui.add_menu_item(recent, "old.txt").expect("first item");
    ui.add_menu_item(recent, "second.txt").expect("second item");
    ui.set_menu_item_text(first, "renamed.txt")
        .expect("relabel");
    ui.insert_menu_item(recent, 0, "newest.txt")
        .expect("insert");
    ui.insert_menu_item(recent, usize::MAX, "appended.txt")
        .expect("append");
    assert_eq!(
        ui.backend().native_menu_titles(recent).unwrap(),
        ["newest.txt", "renamed.txt", "second.txt", "appended.txt"]
    );
    println!("PASS native relabel, indexed insertion and append");

    ui.remove_menu_item(first).expect("remove item");
    assert_eq!(
        ui.backend().native_menu_titles(recent).unwrap(),
        ["newest.txt", "second.txt", "appended.txt"]
    );
    assert!(ui.remove_menu_item(first).is_err());
    println!("PASS native removal and stale item refusal");

    let nested = ui.add_submenu(recent, "Nested").expect("nested menu");
    let nested_item = ui.add_menu_item(nested, "nested.txt").expect("nested item");
    ui.remove_submenu(recent).expect("remove subtree");
    assert_eq!(ui.backend().native_menu_titles(recent), None);
    assert_eq!(ui.backend().native_menu_titles(nested), None);
    assert_eq!(ui.backend().native_menu_titles(root), Some(Vec::new()));
    assert!(ui.set_menu_item_text(nested_item, "stale").is_err());
    println!("PASS recursive native subtree removal and stale target refusal");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("dynamic_menu_smoke requires macOS");
}
