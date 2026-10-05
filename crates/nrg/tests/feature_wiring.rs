#[test]
fn gtk_backend_enables_e2e() {
    assert!(
        !cfg!(feature = "gtk-backend") || cfg!(feature = "e2e"),
        "gtk-backend must enable the facade's E2E driver and test targets"
    );
}
