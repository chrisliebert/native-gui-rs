//! Tauri data-grid comparator (B-1640).
//!
//! One window with a client area of 1000x640 logical px. The page builds a
//! plain HTML `<table>` with every row of the shared dataset (header row
//! sticky, 8 columns of 120 px, 24 px rows, 12 px Segoe UI), so this is the
//! straightforward web approach without a virtualization library. Click
//! selects a row, F2 edits the clicked cell in an `<input>`, Enter commits
//! and Escape cancels.
//!
//! `--rows N` picks the row count; it reaches the page through an
//! initialization script, so no IPC round trip happens before the first
//! render. When the page has rendered (two animation frames after the table
//! was inserted) it calls `rendered`, which renames the window to
//! `Grid Benchmark <rows> <digest>` so the harness can check the page built
//! the same dataset as the native apps.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{WebviewUrl, WebviewWindowBuilder};

#[tauri::command]
fn rendered(window: tauri::WebviewWindow, rows: usize, digest: String) {
    let _ = window.set_title(&format!("Grid Benchmark {rows} {digest}"));
}

fn row_count_from_args() -> usize {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--rows")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(500)
}

fn main() {
    let rows = row_count_from_args();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![rendered])
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Grid Benchmark")
                .inner_size(1000.0, 640.0)
                .resizable(false)
                .initialization_script(&format!("window.__GRID_ROWS = {rows};"))
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run tauri app");
}
