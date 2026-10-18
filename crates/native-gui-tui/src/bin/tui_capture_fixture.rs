//! Real-example fixture for the B-1188 capture runner.
//!
//! This binary exists only so `tests/tui_capture.rs` can exercise the full
//! spawn → settle → snapshot → PNG path without depending on
//! `apps/native-gui-examples` (a different edit scope). It builds a real
//! `Ui<TuiBackend>`, renders twice with an empty queue exactly like the
//! gallery examples' `announce_capture_ready`, and prints the shared ready
//! line. The backend's env-driven capture hook writes the PNG; this fixture
//! contains no image code.

use native_gui_core::{Ui, WidgetKind};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::new(native_gui_tui::TuiBackend::default());
    let window = ui.create(WidgetKind::Window, Some("TUI capture fixture"))?;
    let label = ui.create(WidgetKind::Label, Some("Hello TUI capture"))?;
    ui.attach(window, label)?;
    ui.show(window)?;

    // The screenshot contract's settle condition: two render passes with an
    // empty event queue. The backend writes the PNG on the second pass when
    // NATIVE_GUI_TUI_CAPTURE_PATH is set.
    ui.backend_mut().render();
    ui.backend_mut().render();
    println!("NATIVE_GUI_CAPTURE_READY tui_capture_fixture 80x24");
    Ok(())
}
