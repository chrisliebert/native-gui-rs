#![allow(deprecated)]

#[test]
fn former_package_alias_reexports_the_canonical_api() {
    assert_eq!(
        native_gui_rs::WidgetKind::Window,
        nrg::WidgetKind::Window
    );
}
