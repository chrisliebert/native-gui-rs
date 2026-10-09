// filepath: /Users/chris/Documents/native-gui/examples/common/platform_backend.rs
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui::GuiError;
use native_gui::{GuiResult, LoopFlow, Ui, UiEvent};
use std::time::{Duration, Instant};

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use gtk4 as gtk;
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui::backend::linux_gtk::GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use native_gui::backend::macos_cocoa::MacosBackend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
use native_gui::backend::windows_win32::Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub type NativeBackend = GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub type NativeBackend = MacosBackend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub type NativeBackend = Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub fn make_backend(app_id: &str) -> GuiResult<NativeBackend> {
    gtk::init().map_err(|err| GuiError::Backend(err.to_string()))?;
    Ok(GtkBackend::new(&normalize_gtk_app_id(app_id)))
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
    if !autoclose.is_active() {
        return ui.wait_event().map(Some);
    }

    loop {
        if let Some(event) = ui.poll_event()? {
            return Ok(Some(event));
        }
        if autoclose.expired() {
            return Ok(None);
        }
        std::thread::sleep(AUTOCLOSE_POLL_INTERVAL);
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
pub fn run_event_loop(mut ui: Ui<NativeBackend>) -> GuiResult<()> {
    let autoclose = Autoclose::from_env();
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
