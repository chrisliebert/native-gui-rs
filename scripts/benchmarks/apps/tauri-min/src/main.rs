//! Minimal Tauri comparator app (BIZ-003, B-194).
//!
//! One window titled `Benchmark Comparator` rendering a blank static page, so
//! release binary size, time-to-window, and post-show working set are
//! comparable with the Native GUI `gui_widget_window` example. The WebView2
//! runtime is a system prerequisite (documented in
//! `scripts/benchmarks/README.md`); it is not part of this binary.
//!
//! The window appears before WebView2 has loaded the page, so the harness
//! counts a blank shell as "time-to-window". To show when content actually
//! arrives, the app renames its window to `Benchmark Comparator (page loaded)`
//! once WebView2 reports the page finished loading; `run_comparison.ps1` times
//! that title change in the same launch.

use tauri::webview::PageLoadEvent;

fn main() {
    tauri::Builder::default()
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let _ = webview.window().set_title("Benchmark Comparator (page loaded)");
            }
        })
        .run(tauri::generate_context!())
        .expect("run tauri app");
}
