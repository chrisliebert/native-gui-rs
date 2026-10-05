#[test]
fn gtk_backend_enables_example_e2e_suites() {
    assert!(
        !cfg!(feature = "gtk-backend") || cfg!(feature = "e2e"),
        "gtk-backend must enable the examples package's local E2E test gate"
    );
}
