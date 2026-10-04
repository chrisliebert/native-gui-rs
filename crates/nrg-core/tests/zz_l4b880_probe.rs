//! Throwaway probe (B-880 / lane L4): verify that an *integration* test in
//! `nrg-core` sees `nrg_mock::MockBackend` implement `nrg_core::Backend`,
//! unlike the in-crate `#[cfg(test)]` unit modules (which compile to a
//! distinct crate identity).

use nrg_core::{Ui, WidgetKind};
use nrg_mock::MockBackend;

#[test]
fn probe_mock_implements_core_backend() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("probe"))
        .expect("window creates");
    ui.show(window).expect("window shows");
    assert_eq!(ui.widget_count(), 1);
}
