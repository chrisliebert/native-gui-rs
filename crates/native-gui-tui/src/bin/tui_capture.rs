//! Headless TUI gallery capture runner (B-1188).
//!
//! ```text
//! tui_capture <example-id> <output.png>
//! ```
//!
//! The runner deliberately does **not** keep a second registry of examples.
//! Gallery ids shared with the Web showcase (the B-1212 pilot batch) are built
//! in-process from the backend-generic `native-gui-showcase` leaf crate, which
//! is the same builder code the Web lane mounts. Every other id spawns the real
//! example binary that `apps/native-gui-examples` already builds with
//! `--features tui-backend` (B-1186) and relies on the shared capture contract:
//!
//! 1. the child prints `NATIVE_GUI_CAPTURE_READY <example-id> 80x24` after
//!    rendering its cell grid twice with an empty event queue;
//! 2. the TUI backend in the child sees `NATIVE_GUI_TUI_CAPTURE_PATH` and
//!    writes the settled frame as PNG through its explicit `save_png` hook;
//! 3. this runner requires exit status 0, that ready line, clean stderr and a
//!    valid PNG, then prints
//!    `NATIVE_GUI_CAPTURE_WRITTEN <example-id> <path> <w>x<h>`.
//!
//! In-process pilot captures follow the same rendering and validation path:
//! the shared builder creates the window, the runner renders the cell grid
//! twice, saves the PNG, and validates the exact 640x384 contract viewport.
//!
//! The capture script (B-1190) owns gallery paths and categories. This binary
//! writes exactly the output path it is given.
//!
//! Environment:
//!
//! * `NATIVE_GUI_TUI_EXAMPLE_DIR` — directory holding the built example
//!   binaries (default: `target/debug/examples`, then
//!   `target/release/examples`);
//! * `NATIVE_GUI_TUI_CAPTURE_TIMEOUT_MS` — child timeout (default `15000`);
//! * `NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS` — forwarded to the child, default
//!   `2000`, so a capture run cannot hang;
//! * `NATIVE_GUI_TUI_CAPTURE_PATH` — set by this runner, never by the caller.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use native_gui_core::{GpuDegradationPolicy, Ui};
use native_gui_tui::png::PNG_SIGNATURE;
use native_gui_tui::{TuiBackend, CAPTURE_PATH_ENV, CELL_HEIGHT_PX, CELL_WIDTH_PX};

/// The child's settle line prefix.
const READY_PREFIX: &str = "NATIVE_GUI_CAPTURE_READY ";
/// The line this runner prints on success.
const WRITTEN_PREFIX: &str = "NATIVE_GUI_CAPTURE_WRITTEN ";
/// Default child lifetime. The examples print a ready line before the
/// autoclose budget expires, so this is only a hang guard.
const DEFAULT_TIMEOUT_MS: u64 = 15_000;
/// Default autoclose budget forwarded to the example.
const DEFAULT_AUTOCLOSE_MS: &str = "2000";

fn usage() -> String {
    "usage: tui_capture <example-id> <output.png>".to_owned()
}

fn main() {
    if let Err(error) = run() {
        eprintln!("tui_capture: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let example_arg = args.next().ok_or_else(usage)?;
    let output_arg = PathBuf::from(args.next().ok_or_else(usage)?);
    if args.next().is_some() {
        return Err(usage());
    }

    let example_id = example_arg
        .into_string()
        .map_err(|_| "example id must be valid UTF-8".to_owned())?;
    if !is_safe_id(&example_id) {
        return Err(format!(
            "invalid example id '{example_id}': use ASCII letters, digits, '-' or '_'"
        ));
    }

    let output = absolute(&output_arg)?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            format!(
                "failed to create output directory '{}': {error}",
                parent.display()
            )
        })?;
    }
    // Never let a stale frame from an earlier run pass validation.
    let _ = std::fs::remove_file(&output);

    // B-1212: shared pilot builders are rendered in-process. The Web showcase
    // mounts the same `build_scene` code, so a pilot capture cannot drift from
    // the desktop scene.
    if native_gui_showcase::is_supported(&example_id) {
        return capture_shared_scene(&example_id, &output, &output_arg);
    }

    let binary = resolve_example_binary(&example_id);
    if !binary.is_file() {
        return Err(format!(
            "example binary not found at '{}'; build native-gui-examples with \
             --features tui-backend or set NATIVE_GUI_TUI_EXAMPLE_DIR",
            binary.display()
        ));
    }

    let timeout = env::var("NATIVE_GUI_TUI_CAPTURE_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_millis)
        .unwrap_or_else(|| Duration::from_millis(DEFAULT_TIMEOUT_MS));
    let autoclose = env::var("NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS")
        .unwrap_or_else(|_| DEFAULT_AUTOCLOSE_MS.to_owned());

    let mut child = Command::new(&binary)
        .env(CAPTURE_PATH_ENV, &output)
        .env("NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS", &autoclose)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("failed to spawn '{}': {error}", binary.display()))?;

    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(error) => return Err(format!("failed to poll example process: {error}")),
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "example '{}' did not exit within {} ms",
                example_id,
                timeout.as_millis()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let output_data = child
        .wait_with_output()
        .map_err(|error| format!("failed to collect example output: {error}"))?;
    let stdout = String::from_utf8_lossy(&output_data.stdout);
    let stderr = String::from_utf8_lossy(&output_data.stderr);

    if !output_data.status.success() {
        return Err(format!(
            "example '{}' exited with {}; stderr: {}",
            example_id,
            output_data.status,
            stderr.trim()
        ));
    }
    if !stderr.trim().is_empty() {
        return Err(format!(
            "example '{}' wrote to stderr (capture contracts treat any stderr line as failure): {}",
            example_id,
            stderr.trim()
        ));
    }

    let ready_size = stdout
        .lines()
        .find_map(|line| {
            let rest = line.strip_prefix(READY_PREFIX)?;
            let (id, size) = rest.rsplit_once(' ')?;
            (id == example_id).then_some(size)
        })
        .ok_or_else(|| {
            format!(
                "example '{}' did not print '{READY_PREFIX}{example_id} <cols>x<rows>'; stdout: {}",
                example_id,
                stdout.trim()
            )
        })?;
    let (ready_cols, ready_rows) =
        parse_size(ready_size).ok_or_else(|| format!("malformed ready viewport '{ready_size}'"))?;

    let bytes = std::fs::read(&output)
        .map_err(|error| format!("capture wrote no PNG at '{}': {error}", output.display()))?;
    let (width, height) = validate_png(&bytes)?;
    if (width, height) != (ready_cols * 8, ready_rows * 16) {
        return Err(format!(
            "PNG dimensions {width}x{height} do not match the ready viewport \
             {ready_cols}x{ready_rows} cells ({}x{} px)",
            ready_cols * 8,
            ready_rows * 16
        ));
    }

    println!(
        "{WRITTEN_PREFIX}{example_id} {} {width}x{height}",
        output_arg.display()
    );
    Ok(())
}

fn capture_shared_scene(example_id: &str, output: &Path, output_arg: &Path) -> Result<(), String> {
    let mut ui = Ui::new(TuiBackend::new(
        TuiBackend::DEFAULT_ROWS,
        TuiBackend::DEFAULT_COLS,
    ));
    ui.set_gpu_degradation_policy(GpuDegradationPolicy::DiagnosticPlaceholder);
    let scene = native_gui_showcase::build_scene(&mut ui, example_id)
        .map_err(|error| format!("shared showcase builder `{example_id}` failed: {error}"))?;
    ui.show(scene.window)
        .map_err(|error| format!("shared showcase scene `{example_id}` failed to show: {error}"))?;

    // Clamp or configure the root window layout size to the TUI viewport bounds
    // (at most cols * CELL_WIDTH_PX width and rows * CELL_HEIGHT_PX height)
    // so the flex/container layout reflows into the available 80x24 grid (B-1408).
    TuiBackend::constrain_root_layout(&mut ui, scene.window).map_err(|error| {
        format!("shared showcase `{example_id}` layout constraint failed: {error}")
    })?;

    // Two deterministic passes: the first materializes geometry-sensitive
    // content, the second produces the settled frame the contract captures.
    ui.compute_layout_if_dirty();
    let backend = ui.backend_mut();
    backend.render();
    backend.render();
    backend.mark_settled();
    backend
        .save_png(output)
        .map_err(|error| format!("shared showcase capture failed: {error}"))?;

    let bytes = std::fs::read(output)
        .map_err(|error| format!("capture wrote no PNG at '{}': {error}", output.display()))?;
    let (width, height) = validate_png(&bytes)?;
    let expected = (
        TuiBackend::DEFAULT_COLS as u32 * CELL_WIDTH_PX,
        TuiBackend::DEFAULT_ROWS as u32 * CELL_HEIGHT_PX,
    );
    if (width, height) != expected {
        return Err(format!(
            "PNG dimensions {width}x{height} do not match the contract viewport {}x{} px",
            expected.0, expected.1
        ));
    }

    println!(
        "{WRITTEN_PREFIX}{example_id} {} {width}x{height}",
        output_arg.display()
    );
    Ok(())
}

fn is_safe_id(example_id: &str) -> bool {
    !example_id.is_empty()
        && !example_id.starts_with('/')
        && !example_id.ends_with('/')
        && !example_id.contains("//")
        && !example_id.contains("..")
        && example_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '/')
}

fn absolute(path: &Path) -> Result<PathBuf, String> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        env::current_dir()
            .map(|cwd| cwd.join(path))
            .map_err(|error| format!("failed to resolve the current directory: {error}"))
    }
}

fn resolve_example_binary(example_id: &str) -> PathBuf {
    let dir = env::var_os("NATIVE_GUI_TUI_EXAMPLE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let debug = PathBuf::from("target/debug/examples");
            if debug.is_dir() {
                debug
            } else {
                PathBuf::from("target/release/examples")
            }
        });
    let file = if cfg!(windows) {
        format!("{example_id}.exe")
    } else {
        example_id.to_owned()
    };
    dir.join(file)
}

fn parse_size(size: &str) -> Option<(u32, u32)> {
    let (cols, rows) = size.split_once('x')?;
    let cols = cols.parse().ok()?;
    let rows = rows.parse().ok()?;
    (cols > 0 && rows > 0).then_some((cols, rows))
}

/// Validates the PNG subset the lane writes and returns its dimensions.
///
/// Checks the signature, the IHDR shape and RGBA8 metadata, and a non-trivial
/// file size. Full chunk/CRC/zlib validation runs in the integration suite;
/// a runner only needs to refuse a missing or obviously wrong image.
fn validate_png(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < 8 + 25 + 12 {
        return Err(format!("capture PNG is only {} bytes", bytes.len()));
    }
    if bytes[..8] != PNG_SIGNATURE {
        return Err("capture file is not a PNG (bad signature)".to_owned());
    }
    if &bytes[12..16] != b"IHDR" {
        return Err("capture PNG does not start with IHDR".to_owned());
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().expect("4 bytes"));
    let height = u32::from_be_bytes(bytes[20..24].try_into().expect("4 bytes"));
    if width == 0 || height == 0 {
        return Err(format!("capture PNG has zero dimensions {width}x{height}"));
    }
    if bytes[24] != 8 || bytes[25] != 6 {
        return Err(format!(
            "capture PNG is not RGBA8 (bit depth {}, color type {})",
            bytes[24], bytes[25]
        ));
    }
    if bytes.len() < 1024 {
        return Err(format!(
            "capture PNG is suspiciously small ({} bytes)",
            bytes.len()
        ));
    }
    Ok((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_cannot_escape_the_example_directory() {
        assert!(is_safe_id("gui_widget_button"));
        assert!(is_safe_id("gui-taborder"));
        assert!(is_safe_id("gui_sqlite_explorer/er-diagram"));
        assert!(!is_safe_id(""));
        assert!(!is_safe_id("../gui_widget_button"));
        assert!(!is_safe_id("/gui_widget"));
        assert!(!is_safe_id("gui_widget/"));
        assert!(!is_safe_id("gui//widget"));
        assert!(!is_safe_id("gui widget"));
    }

    #[test]
    fn size_parser_rejects_zero_and_garbage() {
        assert_eq!(parse_size("80x24"), Some((80, 24)));
        assert_eq!(parse_size("0x24"), None);
        assert_eq!(parse_size("80"), None);
        assert_eq!(parse_size("axb"), None);
    }
}
