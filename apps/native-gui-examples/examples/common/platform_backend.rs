// filepath: /Users/chris/Documents/native-gui/examples/common/platform_backend.rs
use native_gui::app::{App, AppFlow};
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui::GuiError;
use native_gui::{GuiResult, LoopFlow, Ui, UiEvent, WidgetKind};
use std::sync::Once;
use std::time::{Duration, Instant};

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use gtk4 as gtk;
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui::backend::linux_gtk::GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use native_gui::backend::macos_cocoa::MacosBackend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
use native_gui::backend::windows_win32::Win32Backend;
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
))]
use native_gui_tui::TuiBackend;
#[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
use native_gui_web::WebBackend;

// Backend precedence (B-1186). A build can enable more than one selector, so
// the alias below must be unambiguous:
//
// 1. desktop: `gtk-backend` on Linux, `windows-backend` on Windows, and
//    `cocoa-backend` on macOS keep their existing selection unchanged;
// 2. TUI: `tui-backend` on non-wasm targets, but only when no desktop backend
//    matched. Desktop features win so adding `tui-backend` to an existing
//    native command cannot silently change what that command shows;
// 3. Web: `web-backend` on wasm32. Desktop features cannot match there, so
//    the web selector needs no tie-breaker.
//
// The matching `#[cfg]` on every per-example gate mirrors this list.
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub type NativeBackend = GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub type NativeBackend = MacosBackend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub type NativeBackend = Win32Backend;
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
))]
pub type NativeBackend = TuiBackend;
#[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
pub type NativeBackend = WebBackend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub fn make_backend(app_id: &str) -> GuiResult<NativeBackend> {
    gtk::init().map_err(|err| GuiError::Backend(err.to_string()))?;
    Ok(GtkBackend::new(&normalize_gtk_app_id(app_id)))
}

/// Creates the fixed 80x24 cell grid the TUI capture contract specifies,
/// or an interactive terminal backend when stdout is a TTY outside capture runs (B-1474).
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
))]
pub fn make_backend(_app_id: &str) -> GuiResult<NativeBackend> {
    use std::io::IsTerminal;
    let is_interactive = std::io::stdout().is_terminal()
        && std::env::var_os("NATIVE_GUI_CAPTURE_DIR").is_none()
        && std::env::var_os("NATIVE_GUI_HEADLESS").is_none()
        && std::env::var_os("CI").is_none();
    if is_interactive {
        Ok(TuiBackend::new_interactive(24, 80))
    } else {
        Ok(TuiBackend::default())
    }
}

/// Creates the DOM backend. The web shell owns the page root; the backend
/// attaches its elements to `document.body` until the shell mounts it.
#[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
pub fn make_backend(_app_id: &str) -> GuiResult<NativeBackend> {
    Ok(WebBackend::new())
}

/// Example-side half of the capture settle contract (B-1186).
///
/// `docs/design/tui-and-wasm-screenshot-contract.md` defines one ready signal
/// per non-desktop lane. This module publishes the half the example owns; the
/// runner/shell owns the half that writes pixels:
///
/// * TUI: one stdout line,
///   `NATIVE_GUI_CAPTURE_READY <example-id> <cols>x<rows>`, after the cell
///   grid has been rendered twice. The headless runner (B-1188) is
///   responsible for the matching `NATIVE_GUI_CAPTURE_WRITTEN` line and PNG.
/// * Web: `window.__NATIVE_GUI_CAPTURE_READY__ = true` once the example has
///   had two animation frames to lay out. The Web shell still resets the flag
///   before mounting; that half belongs to the Web capture lane.
///
/// Native desktop examples print/set nothing: their unattended-run contract
/// remains the `NATIVE_GUI_<APP>_AUTOCLOSE_MS` budget.
static CAPTURE_READY_ANNOUNCED: Once = Once::new();

#[allow(dead_code)]
pub fn announce_capture_ready(ui: &mut Ui<NativeBackend>) {
    CAPTURE_READY_ANNOUNCED.call_once(|| announce_capture_ready_now(ui));
}

#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
))]
struct InteractiveTuiSession {
    rx: std::sync::Mutex<std::sync::mpsc::Receiver<Vec<u8>>>,
}

#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
))]
static TUI_SESSION: std::sync::OnceLock<InteractiveTuiSession> = std::sync::OnceLock::new();

#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
))]
fn get_or_init_tui_session() -> &'static InteractiveTuiSession {
    TUI_SESSION.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("tui-stdin-reader".into())
            .spawn(move || {
                use std::io::Read;
                let mut buf = [0u8; 128];
                let mut stdin = std::io::stdin();
                while let Ok(n) = stdin.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            })
            .ok();
        InteractiveTuiSession {
            rx: std::sync::Mutex::new(rx),
        }
    })
}

/// TUI readiness: render the stored tree twice, then print the contract line.
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
))]
fn announce_capture_ready_now(ui: &mut Ui<NativeBackend>) {
    if ui.backend().is_interactive() {
        return;
    }
    // Two deterministic render passes with no event drain in between: the
    // contract's "rendered twice with an empty event queue" condition.
    ui.backend_mut().render();
    ui.backend_mut().render();
    let backend = ui.backend();
    println!(
        "NATIVE_GUI_CAPTURE_READY {} {}x{}",
        env!("CARGO_CRATE_NAME"),
        backend.cols(),
        backend.rows()
    );
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
}

/// Web readiness: publish the page-global boolean the capture shell polls.
#[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
fn announce_capture_ready_now(_ui: &mut Ui<NativeBackend>) {
    set_web_capture_ready();
}

#[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
fn set_web_capture_ready() {
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(
            window.as_ref(),
            &wasm_bindgen::JsValue::from_str("__NATIVE_GUI_CAPTURE_READY__"),
            &wasm_bindgen::JsValue::TRUE,
        );
    }
}

#[cfg(not(any(
    all(target_arch = "wasm32", feature = "web-backend"),
    all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ),
)))]
fn announce_capture_ready_now(ui: &mut Ui<NativeBackend>) {
    ui.flush_layout_roots();
}

/// Selects the GPU degradation policy for this lane.
///
/// Native lanes keep the default `StrictFail`: a missing GPU surface is
/// reported, never faked. The Web and TUI lanes advertise a diagnostic
/// placeholder, so they opt into `DiagnosticPlaceholder` and render the
/// labeled `VulkanCanvas`/`MetalCanvas` cell the capture contract requires
/// (section 8).
#[allow(unused_variables)]
#[allow(dead_code)]
pub fn configure_gpu_degradation(ui: &mut Ui<NativeBackend>) {
    #[cfg(any(
        all(target_arch = "wasm32", feature = "web-backend"),
        all(
            not(target_arch = "wasm32"),
            feature = "tui-backend",
            not(any(
                all(target_os = "linux", feature = "gtk-backend"),
                all(target_os = "windows", feature = "windows-backend"),
                all(target_os = "macos", feature = "cocoa-backend"),
            )),
        ),
    ))]
    ui.set_gpu_degradation_policy(native_gui::GpuDegradationPolicy::DiagnosticPlaceholder);
}

/// Reports a capability this lane cannot provide without failing a capture.
///
/// The TUI and Web capture contracts treat any stderr line as a failed
/// capture (`docs/design/tui-and-wasm-screenshot-contract.md`), so an
/// expected degradation on those lanes goes to stdout; the desktop lanes keep
/// stderr so their logs stay conventional (B-1216).
#[allow(dead_code)]
pub fn report_degraded(message: impl std::fmt::Display) {
    #[cfg(any(
        all(target_arch = "wasm32", feature = "web-backend"),
        all(
            not(target_arch = "wasm32"),
            feature = "tui-backend",
            not(any(
                all(target_os = "linux", feature = "gtk-backend"),
                all(target_os = "windows", feature = "windows-backend"),
                all(target_os = "macos", feature = "cocoa-backend"),
            )),
        ),
    ))]
    println!("{message}");

    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web-backend"),
        all(
            not(target_arch = "wasm32"),
            feature = "tui-backend",
            not(any(
                all(target_os = "linux", feature = "gtk-backend"),
                all(target_os = "windows", feature = "windows-backend"),
                all(target_os = "macos", feature = "cocoa-backend"),
            )),
        ),
    )))]
    eprintln!("{message}");
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
fn normalize_gtk_app_id(source: &str) -> String {
    let suffix: String = source
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();

    let cleaned = suffix.trim_matches('-');
    let fallback = "native-gui-example";
    let segment = if cleaned.is_empty() {
        fallback
    } else {
        cleaned
    };

    format!("com.example.{segment}")
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub fn make_backend(class_name: &str) -> GuiResult<NativeBackend> {
    Win32Backend::new(class_name)
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub fn make_backend(_app_id: &str) -> GuiResult<NativeBackend> {
    // AppKit has no per-app identifier to normalize; the shared
    // `NSApplication` is configured inside `MacosBackend::new`.
    MacosBackend::new()
}

/// How often a bounded (autoclose) loop polls for events between checks.
///
/// Matches the poll cadence the hand-rolled example loops already use, so a
/// bounded run behaves like the app's normal loop instead of a new one.
#[allow(dead_code)]
pub(crate) const AUTOCLOSE_POLL_INTERVAL: Duration = Duration::from_millis(8);

/// The example-specific autoclose variable: `NATIVE_GUI_<APP>_AUTOCLOSE_MS`.
///
/// `<APP>` is this example's crate name with its `gui_`/`mock_` prefix
/// stripped and uppercased, so `gui_paint` keeps its historical
/// `NATIVE_GUI_PAINT_AUTOCLOSE_MS` and `gui_widget_tabs` answers to
/// `NATIVE_GUI_WIDGET_TABS_AUTOCLOSE_MS`. The name is resolved at compile time
/// from `CARGO_CRATE_NAME`, so every example gets its own variable without
/// per-example plumbing.
///
/// `NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS` is accepted as a shared fallback: it lets a
/// capture/smoke runner bound a whole batch without knowing every name.
#[allow(dead_code)]
pub fn autoclose_var() -> String {
    let app: String = env!("CARGO_CRATE_NAME")
        .trim_start_matches("gui_")
        .trim_start_matches("mock_")
        .to_ascii_uppercase();
    format!("NATIVE_GUI_{app}_AUTOCLOSE_MS")
}

/// The shared fallback autoclose variable (see [`autoclose_var`]).
#[allow(dead_code)]
pub const AUTOCLOSE_FALLBACK_VAR: &str = "NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS";

/// Reads a `*_MS` budget from `key`, rejecting values that are not integers.
#[allow(dead_code)]
fn read_ms(key: &str) -> Option<Duration> {
    let raw = std::env::var(key).ok()?;
    match raw.trim().parse::<u64>() {
        Ok(ms) => Some(Duration::from_millis(ms)),
        Err(_) => {
            eprintln!("[{key}] ignoring non-numeric value {raw:?} (expected milliseconds)");
            None
        }
    }
}

/// Wall-clock budget for a headful smoke or screenshot-capture run.
///
/// Examples run unattended on capture hosts, where the window must stay up
/// long enough to be photographed and then go away on its own. An unset
/// variable means "no autoclose": the example behaves exactly as it does for
/// a human and runs until its window closes (`gui_paint`'s original
/// `NATIVE_GUI_PAINT_AUTOCLOSE_MS` contract, generalized).
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Autoclose {
    started: Instant,
    budget: Option<Duration>,
}

#[allow(dead_code)]
impl Autoclose {
    /// Resolves the budget from the environment; no variable means disabled.
    ///
    /// The example-specific variable wins over [`AUTOCLOSE_FALLBACK_VAR`],
    /// so a runner can set one bound for a whole batch and still give a
    /// single app more (or less) time. A set-but-invalid value is ignored
    /// (with a warning) instead of being parsed as zero, so a typo can never
    /// silently shorten a capture.
    pub fn from_env() -> Self {
        let key = autoclose_var();
        let (budget, source) = match read_ms(&key) {
            Some(budget) => (Some(budget), key),
            None => (
                read_ms(AUTOCLOSE_FALLBACK_VAR),
                AUTOCLOSE_FALLBACK_VAR.to_owned(),
            ),
        };
        if let Some(budget) = budget {
            println!(
                "[{}] autoclose after {} ms (via {source})",
                env!("CARGO_CRATE_NAME"),
                budget.as_millis()
            );
        }
        Self {
            started: Instant::now(),
            budget,
        }
    }

    /// A disabled budget, for tests and callers that never autoclose.
    pub fn disabled() -> Self {
        Self {
            started: Instant::now(),
            budget: None,
        }
    }

    /// Whether a budget was configured (and so polling is required).
    pub fn is_active(&self) -> bool {
        self.budget.is_some()
    }

    /// Whether the configured budget has elapsed.
    pub fn expired(&self) -> bool {
        matches!(self.budget, Some(budget) if self.started.elapsed() >= budget)
    }

    /// Time since the budget was armed.
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// Prints the shared evidence line when the budget ended a run.
    ///
    /// Smoke and capture logs use it to tell a self-terminated run apart
    /// from one the runner had to kill.
    pub fn report(&self) {
        println!(
            "[{}] autoclose after {} ms",
            env!("CARGO_CRATE_NAME"),
            self.elapsed().as_millis()
        );
    }
}

/// Waits for the next event, or returns `None` once `autoclose` expires.
///
/// The unbounded case parks in `wait_event` exactly like
/// [`Ui::run_until_closed`]. With a budget the wait degrades to the same
/// poll-and-sleep cadence the hand-rolled example loops use, so the example
/// still exits on its own if no event ever arrives (a headless capture host
/// with no window manager, for instance).
#[allow(dead_code)]
pub fn wait_event_bounded(
    ui: &mut Ui<NativeBackend>,
    autoclose: &Autoclose,
) -> GuiResult<Option<UiEvent>> {
    announce_capture_ready(ui);

    // TUI: `TuiBackend::wait_event` is unsupported by design, so this lane
    // always polls. Without a budget the loop parks here exactly like
    // `Ui::run_until_closed` would on a backend with a blocking wait.
    #[cfg(all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ))]
    {
        if ui.backend().is_interactive() {
            let session = get_or_init_tui_session();
            loop {
                let mut got_input = false;
                if let Ok(rx) = session.rx.lock() {
                    while let Ok(bytes) = rx.try_recv() {
                        got_input = true;
                        let _ = ui.backend_mut().feed_terminal_input(&bytes)?;
                    }
                }
                if let Some(event) = ui.poll_event()? {
                    ui.observe_event(&event);
                    let _ = ui.backend_mut().render_ansi(&mut std::io::stdout());
                    return Ok(Some(event));
                }
                if got_input {
                    let _ = ui.backend_mut().render_ansi(&mut std::io::stdout());
                }
                if autoclose.expired() {
                    return Ok(None);
                }
                std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
            }
        }

        loop {
            if let Some(event) = ui.poll_event()? {
                ui.observe_event(&event);
                return Ok(Some(event));
            }
            if autoclose.expired() {
                return Ok(None);
            }
            std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
        }
    }

    // Web: a synchronous wait would freeze the browser tab, so a hand-rolled
    // loop gets one poll. An empty queue ends that loop; the mounted DOM stays
    // in the page, and `run_event_loop` is the cooperative path when events
    // need to keep flowing.
    #[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
    {
        if autoclose.expired() {
            return Ok(None);
        }
        ui.poll_event()
    }

    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web-backend"),
        all(
            not(target_arch = "wasm32"),
            feature = "tui-backend",
            not(any(
                all(target_os = "linux", feature = "gtk-backend"),
                all(target_os = "windows", feature = "windows-backend"),
                all(target_os = "macos", feature = "cocoa-backend"),
            )),
        ),
    )))]
    {
        if !autoclose.is_active() {
            return ui.wait_event().map(Some);
        }

        loop {
            if let Some(event) = ui.poll_event()? {
                ui.observe_event(&event);
                return Ok(Some(event));
            }
            if autoclose.expired() {
                return Ok(None);
            }
            std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
        }
    }
}

/// [`Ui::run_until_closed_with`], bounded by an [`Autoclose`] budget.
///
/// Drop-in replacement for the `Ui` runner in examples that mutate widgets
/// inline (DX-003): without a budget it forwards to
/// [`Ui::run_until_closed_with`] unchanged, so the blocking, callback-first
/// semantics are the library's. With a budget it drives the same public
/// `dispatch_events_with` pump and stops on the first of a `WindowClosed`
/// event, a [`LoopFlow::Exit`] from the handler, or the elapsed budget.
#[allow(dead_code)]
pub fn run_until_closed_with<F>(
    ui: &mut Ui<NativeBackend>,
    autoclose: &Autoclose,
    mut handler: F,
) -> GuiResult<()>
where
    F: FnMut(&mut Ui<NativeBackend>, UiEvent) -> GuiResult<LoopFlow>,
{
    announce_capture_ready(ui);

    // TUI: poll instead of `wait_event`, with or without a budget.
    #[cfg(all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ))]
    {
        if ui.backend().is_interactive() {
            let _guard = native_gui_tui::terminal::enter_raw_terminal().ok();
            let _ = ui.backend_mut().render_ansi(&mut std::io::stdout());
            let session = get_or_init_tui_session();
            let mut finished = false;
            while !finished {
                let mut got_input = false;
                if let Ok(rx) = session.rx.lock() {
                    while let Ok(bytes) = rx.try_recv() {
                        got_input = true;
                        let _ = ui.backend_mut().feed_terminal_input(&bytes)?;
                    }
                }
                let mut events_dispatched = false;
                ui.dispatch_events_with(|ui, event| {
                    events_dispatched = true;
                    let closed = matches!(event, UiEvent::WindowClosed { .. });
                    let flow = handler(ui, event)?;
                    if closed || flow == LoopFlow::Exit {
                        finished = true;
                        return Ok(LoopFlow::Exit);
                    }
                    Ok(LoopFlow::Continue)
                })?;
                if got_input || events_dispatched {
                    let _ = ui.backend_mut().render_ansi(&mut std::io::stdout());
                }
                if finished || autoclose.expired() {
                    break;
                }
                std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
            }
            return Ok(());
        }

        let mut finished = false;
        while !finished {
            ui.dispatch_events_with(|ui, event| {
                let closed = matches!(event, UiEvent::WindowClosed { .. });
                let flow = handler(ui, event)?;
                if closed || flow == LoopFlow::Exit {
                    finished = true;
                    return Ok(LoopFlow::Exit);
                }
                Ok(LoopFlow::Continue)
            })?;
            if finished || autoclose.expired() {
                break;
            }
            std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
        }
        Ok(())
    }

    // Web: drain the current queue once. A synchronous loop cannot yield to
    // the browser; `run_event_loop` is the cooperative path.
    #[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
    {
        let _ = autoclose;
        ui.dispatch_events_with(|ui, event| handler(ui, event))?;
        Ok(())
    }

    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web-backend"),
        all(
            not(target_arch = "wasm32"),
            feature = "tui-backend",
            not(any(
                all(target_os = "linux", feature = "gtk-backend"),
                all(target_os = "windows", feature = "windows-backend"),
                all(target_os = "macos", feature = "cocoa-backend"),
            )),
        ),
    )))]
    {
        if !autoclose.is_active() {
            return ui.run_until_closed_with(handler);
        }

        let mut finished = false;
        while !finished {
            ui.dispatch_events_with(|ui, event| {
                let closed = matches!(event, UiEvent::WindowClosed { .. });
                let flow = handler(ui, event)?;
                if closed || flow == LoopFlow::Exit {
                    finished = true;
                    return Ok(LoopFlow::Exit);
                }
                Ok(LoopFlow::Continue)
            })?;
            if finished || autoclose.expired() {
                break;
            }
            std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
        }
        Ok(())
    }
}

/// Runs a single-window example until its window closes (or its budget ends).
///
/// Every backend drives the shared `Ui` event pump rather than a raw native
/// loop, so layout roots re-run their layout on resize (B-819) and callbacks
/// registered through `Ui::on_*` fire. Without an autoclose budget,
/// `run_until_closed` blocks in `wait_event` until the backend has an event
/// (no polling). With `NATIVE_GUI_<APP>_AUTOCLOSE_MS` /
/// [`AUTOCLOSE_FALLBACK_VAR`] set, the loop polls instead and returns once
/// the budget elapses, so capture and CI smoke runs of the example terminate
/// deterministically (B-442).
#[allow(dead_code)]
#[allow(unused_mut)]
pub fn run_event_loop(mut ui: Ui<NativeBackend>) -> GuiResult<()> {
    let autoclose = Autoclose::from_env();

    // TUI: no blocking `wait_event`, no window server, and no terminal. Poll
    // the model, render the cell grid, and let the autoclose budget (or a
    // modelled WindowClosed) end the process.
    #[cfg(all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ))]
    {
        if ui.backend().is_interactive() {
            return run_until_closed_with(&mut ui, &autoclose, |_ui, _event| {
                Ok(LoopFlow::Continue)
            });
        }

        announce_capture_ready(&mut ui);
        let mut closed = false;
        while !closed {
            ui.dispatch_events(|event| {
                if matches!(event, UiEvent::WindowClosed { .. }) {
                    closed = true;
                }
            })?;
            if closed || autoclose.expired() {
                break;
            }
            std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
        }

        println!(
            "[{}] event loop finished after {} ms (autoclose)",
            env!("CARGO_CRATE_NAME"),
            autoclose.elapsed().as_millis()
        );
        Ok(())
    }

    // Web: a synchronous block would freeze the tab. Hand the mounted `Ui` to
    // a requestAnimationFrame loop; the capture-ready flag is published once
    // two empty frames have run (contract section 5.1).
    #[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
    {
        run_web_event_loop(ui, autoclose)
    }

    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web-backend"),
        all(
            not(target_arch = "wasm32"),
            feature = "tui-backend",
            not(any(
                all(target_os = "linux", feature = "gtk-backend"),
                all(target_os = "windows", feature = "windows-backend"),
                all(target_os = "macos", feature = "cocoa-backend"),
            )),
        ),
    )))]
    {
        if !autoclose.is_active() {
            return ui.run_until_closed(|_event| {});
        }

        let mut closed = false;
        while !closed {
            ui.dispatch_events(|event| {
                if matches!(event, UiEvent::WindowClosed { .. }) {
                    closed = true;
                }
            })?;
            if closed || autoclose.expired() {
                break;
            }
            std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
        }

        println!(
            "[{}] event loop finished after {} ms (autoclose)",
            env!("CARGO_CRATE_NAME"),
            autoclose.elapsed().as_millis()
        );
        Ok(())
    }
}

/// Cooperative Web event loop.
///
/// `WebBackend::wait_event` cannot block, so the example drives the browser's
/// frame clock instead: each frame drains queued DOM events, flushes layout
/// roots, and reschedules itself. The capture-ready boolean is published after
/// two consecutive frames with no pending `UiEvent`, which is the example-side
/// half of contract section 5.1.
#[cfg(all(target_arch = "wasm32", feature = "web-backend"))]
fn run_web_event_loop(mut ui: Ui<WebBackend>, autoclose: Autoclose) -> GuiResult<()> {
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::prelude::*;

    type RafCallback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

    let callback: RafCallback = Rc::new(RefCell::new(None));
    let schedule = Rc::clone(&callback);
    let mut empty_frames: u32 = 0;

    *callback.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        let mut closed = false;
        let dispatched = match ui.dispatch_events(|event| {
            if matches!(event, UiEvent::WindowClosed { .. }) {
                closed = true;
            }
        }) {
            Ok(dispatched) => dispatched,
            Err(_) => return,
        };
        if closed || autoclose.expired() {
            return;
        }

        if dispatched == 0 {
            empty_frames += 1;
            if empty_frames >= 2 {
                announce_capture_ready(&mut ui);
            }
        } else {
            empty_frames = 0;
        }

        if let Some(window) = web_sys::window() {
            if let Some(next) = schedule.borrow().as_ref() {
                let _ = window.request_animation_frame(next.as_ref().unchecked_ref());
            }
        }
    }) as Box<dyn FnMut()>));

    if let Some(window) = web_sys::window() {
        if let Some(first) = callback.borrow().as_ref() {
            let _ = window.request_animation_frame(first.as_ref().unchecked_ref());
        }
    }
    Ok(())
}

/// Runs an [`App`] on the platform-selected backend (B-1215).
///
/// The facade's `app::run` picks its backend from the `native-gui` features,
/// and this package's `tui-backend` feature wires the leaf crate directly
/// (B-1186), so TUI-capable examples that are written as `App`s need this
/// entry point instead. It has the same lifecycle as `app::run` — build,
/// title, show, bounded/blocking loop, `App::finish` — and reuses
/// [`run_until_closed_with`], so it also publishes the capture-ready signal
/// on the TUI and Web lanes and honours `NATIVE_GUI_<APP>_AUTOCLOSE_MS`.
#[allow(dead_code)]
pub fn run_app<A>(app_id: &str, title: &str, mut app: A) -> GuiResult<()>
where
    A: App<NativeBackend>,
{
    let backend = make_backend(app_id)?;
    let mut ui = Ui::new(backend);

    let window = app.build(&mut ui)?;
    if !matches!(
        ui.widget(window).map(|spec| spec.kind),
        Some(WidgetKind::Window)
    ) {
        return Err(native_gui::GuiError::Backend(
            "platform_backend::run_app: App::build must return the root Window widget".to_owned(),
        ));
    }
    ui.set_text(window, title)?;
    ui.show(window)?;

    let autoclose = Autoclose::from_env();
    let result = run_until_closed_with(&mut ui, &autoclose, |ui, event| {
        Ok(match app.update(ui, event)? {
            AppFlow::Continue => LoopFlow::Continue,
            AppFlow::Exit => LoopFlow::Exit,
        })
    });
    app.finish();
    result
}
