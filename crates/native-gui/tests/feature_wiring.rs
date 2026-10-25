#[test]
fn e2e_enables_mock() {
    // `e2e` drives scenarios through the Mock backend, so it must keep
    // enabling `mock`.
    let e2e = cfg!(feature = "e2e");
    let mock = cfg!(feature = "mock");
    assert!(!e2e || mock, "e2e must enable the Mock backend");
}

#[test]
fn gtk_backend_does_not_require_e2e() {
    // Dogfood report #10: `gtk-backend` used to force `e2e` (and Mock) into
    // every GTK app. It is now a plain backend selector; the GTK CI cell
    // passes `--features gtk-backend,e2e` explicitly so the GTK E2E suites
    // still run (see .github/workflows/ci.yml). This test only documents the
    // contract; the slim graph is checked by the "Check gtk-backend without
    // e2e" CI step.
    let gtk_backend = cfg!(feature = "gtk-backend");
    let gtk = cfg!(feature = "gtk");
    assert!(
        !gtk_backend || gtk,
        "gtk-backend must select the gtk backend"
    );
}
