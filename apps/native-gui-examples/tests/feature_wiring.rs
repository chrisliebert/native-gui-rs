#[test]
fn gtk_backend_enables_example_e2e_suites() {
    // Read the resolved wiring through bindings: the check then still fails in
    // any configuration where `gtk-backend` ships without `e2e`, but it is no
    // longer a constant-valued assertion under the default feature set.
    let gtk_backend = cfg!(feature = "gtk-backend");
    let e2e = cfg!(feature = "e2e");
    assert!(
        !gtk_backend || e2e,
        "gtk-backend must enable the examples package's local E2E test gate"
    );
}

