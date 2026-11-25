//! Interactive ANSI terminal runner for Native GUI showcase scenes (B-1480).
//!
//! ```text
//! tui_runner [--list] [example-id]
//! ```
//!
//! This binary provides interactive terminal execution of any supported
//! Native GUI showcase scene:
//! - Full 24-bit ANSI truecolor grid rendering with differential styling
//! - Alternate screen buffer with automatic restoration on normal exit
//! - Process-level emergency panic hook and termination signal handlers (`SIGINT`,
//!   `SIGTERM`, `SIGHUP`, `SIGQUIT`, and Windows ConsoleCtrl) to ensure the
//!   terminal screen buffer and echo mode are restored under abnormal exits (B-1480)
//! - Interactive keyboard navigation: Tab / Shift-Tab focus cycling, arrows,
//!   Enter / Space activation, text entry, Backspace, and Esc / `q` / Ctrl-C quit.

use std::env;
use std::io::Read;
use std::sync::mpsc;
use std::time::Duration;

use native_gui_core::{GpuDegradationPolicy, LoopFlow, Ui, UiEvent};
use native_gui_showcase::{APPLICATION_EXAMPLES, DEMO_EXAMPLES, WIDGET_EXAMPLES};
use native_gui_tui::terminal::{enter_raw_terminal, install_panic_hook, install_signal_handlers};
use native_gui_tui::TuiBackend;

/// Default terminal rows when not specified or detected.
const DEFAULT_ROWS: usize = 24;
/// Default terminal cols when not specified or detected.
const DEFAULT_COLS: usize = 80;
/// Default example scene if none provided.
const DEFAULT_EXAMPLE: &str = "gui_calculator";

fn print_usage() {
    println!(
        "Usage: tui_runner [OPTIONS] [EXAMPLE_ID]\n\n\
         Interactive ANSI terminal runner for Native GUI examples (B-1480).\n\n\
         Arguments:\n  \
           [EXAMPLE_ID]    ID of the showcase example to run (default: {DEFAULT_EXAMPLE})\n\n\
         Options:\n  \
           -l, --list      List all supported showcase example IDs\n  \
           --rows <N>      Terminal viewport rows (default: {DEFAULT_ROWS})\n  \
           --cols <N>      Terminal viewport columns (default: {DEFAULT_COLS})\n  \
           -h, --help      Print this help message"
    );
}

fn print_examples_list() {
    println!("Supported Native GUI showcase scenes for interactive TUI runner:\n");
    println!("Applications ({}):", APPLICATION_EXAMPLES.len());
    for id in APPLICATION_EXAMPLES {
        println!("  {id}");
    }
    println!("\nDemos ({}):", DEMO_EXAMPLES.len());
    for id in DEMO_EXAMPLES {
        println!("  {id}");
    }
    println!("\nWidgets ({}):", WIDGET_EXAMPLES.len());
    for id in WIDGET_EXAMPLES {
        println!("  {id}");
    }
}

/// Parsed CLI configuration for `tui_runner`.
#[derive(Debug, PartialEq, Eq)]
pub struct RunnerConfig {
    pub example_id: String,
    pub rows: usize,
    pub cols: usize,
    pub list: bool,
    pub help: bool,
}

impl RunnerConfig {
    /// Parses CLI arguments from an iterator of arguments.
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Self, String> {
        let mut example_id = None;
        let mut rows = DEFAULT_ROWS;
        let mut cols = DEFAULT_COLS;
        let mut list = false;
        let mut help = false;

        let mut iter = args.into_iter().skip(1);
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "-h" | "--help" => help = true,
                "-l" | "--list" => list = true,
                "--rows" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "--rows requires an integer argument".to_string())?;
                    rows = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid value for --rows: '{val}'"))?;
                    if rows == 0 {
                        return Err("--rows must be greater than zero".to_string());
                    }
                }
                "--cols" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "--cols requires an integer argument".to_string())?;
                    cols = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid value for --cols: '{val}'"))?;
                    if cols == 0 {
                        return Err("--cols must be greater than zero".to_string());
                    }
                }
                other => {
                    if other.starts_with('-') {
                        return Err(format!("unknown option: '{other}'"));
                    }
                    if example_id.is_some() {
                        return Err(format!("unexpected additional argument: '{other}'"));
                    }
                    example_id = Some(other.to_string());
                }
            }
        }

        Ok(RunnerConfig {
            example_id: example_id.unwrap_or_else(|| DEFAULT_EXAMPLE.to_string()),
            rows,
            cols,
            list,
            help,
        })
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let config = match RunnerConfig::parse(args) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("tui_runner error: {err}\n");
            print_usage();
            std::process::exit(1);
        }
    };

    if config.help {
        print_usage();
        return;
    }

    if config.list {
        print_examples_list();
        return;
    }

    if !native_gui_showcase::is_supported(&config.example_id) {
        eprintln!(
            "tui_runner error: example '{}' is not supported by native-gui-showcase.\n\
             Run 'tui_runner --list' to inspect available scenes.",
            config.example_id
        );
        std::process::exit(1);
    }

    if let Err(err) = run_interactive(&config) {
        eprintln!("tui_runner runtime error: {err}");
        std::process::exit(1);
    }
}

fn run_interactive(config: &RunnerConfig) -> Result<(), String> {
    // Explicitly install emergency panic and signal hooks (B-1480).
    // `enter_raw_terminal` also ensures these are active.
    install_panic_hook();
    install_signal_handlers();

    // Create interactive UI backed by the headless cell grid with specified geometry.
    let mut ui = Ui::new(TuiBackend::new_interactive(config.rows, config.cols));
    ui.set_gpu_degradation_policy(GpuDegradationPolicy::DiagnosticPlaceholder);

    let scene = native_gui_showcase::build_scene(&mut ui, &config.example_id).map_err(|error| {
        format!(
            "failed to build showcase scene '{}': {error}",
            config.example_id
        )
    })?;

    ui.show(scene.window)
        .map_err(|error| format!("failed to show window for '{}': {error}", config.example_id))?;

    TuiBackend::constrain_root_layout(&mut ui, scene.window).map_err(|error| {
        format!(
            "failed to apply layout constraint for '{}': {error}",
            config.example_id
        )
    })?;

    // Enter raw non-canonical terminal mode and alternate screen buffer.
    // The RAII guard restores standard terminal settings upon normal drop or loop break.
    let _guard = enter_raw_terminal()
        .map_err(|error| format!("failed to initialize raw terminal mode: {error}"))?;

    // Start background thread to read raw stdin bytes into a channel
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin();
        let mut buf = [0u8; 64];
        loop {
            match stdin.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let mut stdout = std::io::stdout();

    // Initial render pass
    ui.compute_layout_if_dirty();
    ui.backend_mut()
        .render_ansi(&mut stdout)
        .map_err(|e| e.to_string())?;

    let mut finished = false;
    while !finished {
        let mut got_input = false;
        while let Ok(bytes) = rx.try_recv() {
            got_input = true;
            let _ = ui.backend_mut().feed_terminal_input(&bytes);
        }

        let mut events_dispatched = false;
        ui.dispatch_events_with(|_ui, event| {
            events_dispatched = true;
            if matches!(event, UiEvent::WindowClosed { .. }) {
                finished = true;
                return Ok(LoopFlow::Exit);
            }
            Ok(LoopFlow::Continue)
        })
        .map_err(|e| format!("event dispatch error: {e}"))?;

        if got_input || events_dispatched {
            ui.compute_layout_if_dirty();
            ui.backend_mut()
                .render_ansi(&mut stdout)
                .map_err(|e| e.to_string())?;
        }

        if !finished {
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_b1480_config_parsing_defaults() {
        let args = vec!["tui_runner".to_string()];
        let cfg = RunnerConfig::parse(args).expect("parse defaults");
        assert_eq!(cfg.example_id, DEFAULT_EXAMPLE);
        assert_eq!(cfg.rows, DEFAULT_ROWS);
        assert_eq!(cfg.cols, DEFAULT_COLS);
        assert!(!cfg.list);
        assert!(!cfg.help);
    }

    #[test]
    fn test_b1480_config_parsing_options() {
        let args = vec![
            "tui_runner".to_string(),
            "--rows".to_string(),
            "40".to_string(),
            "--cols".to_string(),
            "120".to_string(),
            "gui_controls_lab".to_string(),
        ];
        let cfg = RunnerConfig::parse(args).expect("parse options");
        assert_eq!(cfg.example_id, "gui_controls_lab");
        assert_eq!(cfg.rows, 40);
        assert_eq!(cfg.cols, 120);
        assert!(!cfg.list);
        assert!(!cfg.help);
    }

    #[test]
    fn test_b1480_config_parsing_flags() {
        let list_args = vec!["tui_runner".to_string(), "--list".to_string()];
        let cfg = RunnerConfig::parse(list_args).expect("parse list");
        assert!(cfg.list);

        let help_args = vec!["tui_runner".to_string(), "-h".to_string()];
        let cfg = RunnerConfig::parse(help_args).expect("parse help");
        assert!(cfg.help);
    }

    #[test]
    fn test_b1480_config_parsing_errors() {
        let bad_rows = vec![
            "tui_runner".to_string(),
            "--rows".to_string(),
            "0".to_string(),
        ];
        assert!(RunnerConfig::parse(bad_rows).is_err());

        let unknown_flag = vec!["tui_runner".to_string(), "--unknown".to_string()];
        assert!(RunnerConfig::parse(unknown_flag).is_err());
    }
}
