//! Minimal Tauri comparator app (BIZ-003, B-194).
//!
//! One window titled `Benchmark Comparator` rendering a blank static page, so
//! release binary size, time-to-window, and post-show working set are
//! comparable with the native-gui-rs `gui_widget_window` example. The WebView2
//! runtime is a system prerequisite (documented in
//! `scripts/benchmarks/README.md`); it is not part of this binary.

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("run tauri app");
}
