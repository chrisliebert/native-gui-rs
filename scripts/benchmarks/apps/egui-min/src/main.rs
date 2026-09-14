//! Minimal egui/eframe comparator app (BIZ-003, B-194).
//!
//! Renders one empty default window titled `Benchmark Comparator` so release
//! binary size, time-to-window, and post-show working set are comparable with
//! the native-gui-rs `gui_widget_window` example (same bare-window shape).

fn main() {
    let options = eframe::NativeOptions::default();
    eframe::run_simple_native("Benchmark Comparator", options, |_ctx, _frame| {})
        .expect("run egui app");
}
