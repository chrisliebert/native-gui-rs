//! End-to-end contract test for the B-1188 headless capture runner.
//!
//! Cargo builds both binaries for an integration test, so `CARGO_BIN_EXE_*`
//! points at the real runner and a real example-shaped fixture. The test
//! therefore covers the whole path: spawn → child renders twice → backend
//! writes PNG → runner validates READY/exit/stderr/PNG → WRITTEN line.

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "native-gui-tui-capture-{}-{label}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn run_runner(example_dir: &Path, id: &str, output: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_tui_capture"))
        .arg(id)
        .arg(output)
        .env("NATIVE_GUI_TUI_EXAMPLE_DIR", example_dir)
        .env("NATIVE_GUI_TUI_CAPTURE_TIMEOUT_MS", "10000")
        .env_remove("NATIVE_GUI_TUI_CAPTURE_PATH")
        .output()
        .expect("run tui_capture")
}

#[test]
fn runner_captures_a_real_frame_as_a_valid_png() {
    let fixture = PathBuf::from(env!("CARGO_BIN_EXE_tui_capture_fixture"));
    let example_dir = fixture.parent().expect("example dir");
    let dir = scratch_dir("success");
    let output = dir.join("frame.png");

    let result = run_runner(example_dir, "tui_capture_fixture", &output);
    assert!(
        result.status.success(),
        "runner failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );

    let stdout = String::from_utf8_lossy(&result.stdout);
    let written = format!(
        "NATIVE_GUI_CAPTURE_WRITTEN tui_capture_fixture {} 640x384",
        output.display()
    );
    assert!(
        stdout.lines().any(|line| line == written),
        "missing completion line '{written}'; stdout was:\n{stdout}"
    );

    let bytes = std::fs::read(&output).expect("captured PNG");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "PNG signature");
    assert_eq!(&bytes[12..16], b"IHDR", "IHDR is the first chunk");
    assert_eq!(
        u32::from_be_bytes(bytes[16..20].try_into().expect("width")),
        640
    );
    assert_eq!(
        u32::from_be_bytes(bytes[20..24].try_into().expect("height")),
        384
    );
    assert!(bytes.len() > 1024, "the frame is not a stub image");
    assert!(
        std::fs::read_dir(&dir).expect("dir").count() == 1,
        "the runner writes only the requested PNG"
    );

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn runner_refuses_a_missing_example_and_writes_nothing() {
    let fixture = PathBuf::from(env!("CARGO_BIN_EXE_tui_capture_fixture"));
    let example_dir = fixture.parent().expect("example dir");
    let dir = scratch_dir("missing");
    let output = dir.join("frame.png");

    let result = run_runner(example_dir, "gui_does_not_exist", &output);
    assert!(!result.status.success(), "missing example must fail");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("example binary not found"),
        "actionable error, got:\n{stderr}"
    );
    assert!(!output.exists(), "no image is written on failure");

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn runner_rejects_an_id_that_could_escape_the_example_directory() {
    let fixture = PathBuf::from(env!("CARGO_BIN_EXE_tui_capture_fixture"));
    let example_dir = fixture.parent().expect("example dir");
    let dir = scratch_dir("traversal");
    let output = dir.join("frame.png");

    let result = run_runner(example_dir, "../tui_capture_fixture", &output);
    assert!(!result.status.success(), "traversal id must fail");
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("invalid example id"),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!output.exists());

    std::fs::remove_dir_all(&dir).expect("cleanup");
}
