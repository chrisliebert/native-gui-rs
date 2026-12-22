//! Application bootstrap: one `main` for native apps.
//!
//! `run` selects the compile-time backend behind the Cargo features
//! (`gtk` on Linux, `win32` on Windows, `cocoa` on macOS, `tui` on non-wasm
//! hosts, `web` on `wasm32-unknown-unknown`; their existing backend-suffixed
//! aliases also work) and normalizes the platform startup (`gtk::init`, the
//! Win32 window class name), so an application entry point stays free of
//! `#[cfg]` plumbing. On wasm32 the loop is cooperative: see the web arm
//! below. The TUI arm is a normal bounded loop; a headless run should set an
//! autoclose budget because the lane has no user to close the window.
//!
//! ```no_run
//! use native_gui::app::{self, App, AppFlow};
//! use native_gui::{Backend, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};
//!
//! struct Counter {
//!     count: i32,
//!     status: WidgetId,
//! }
//!
//! impl<B: Backend> App<B> for Counter {
//!     fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
//!         let window = ui.create(WidgetKind::Window, Some("Counter"))?;
//!         self.status = ui.create(WidgetKind::Label, Some("Count: 0"))?;
//!         ui.attach(window, self.status)?;
//!         Ok(window)
//!     }
//!
//!     fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
//!         if matches!(event, UiEvent::Clicked { .. }) {
//!             self.count += 1;
//!             ui.set_text(self.status, &format!("Count: {}", self.count))?;
//!         }
//!         Ok(AppFlow::Continue)
//!     }
//! }
//!
//! # fn main() -> GuiResult<()> {
//! # #[cfg(any(feature = "mock", all(target_os = "linux", feature = "gtk"), all(target_os = "windows", feature = "win32"), all(target_os = "macos", feature = "cocoa"), all(not(target_arch = "wasm32"), feature = "tui"), all(target_arch = "wasm32", feature = "web")))]
//! app::run("Counter", Counter { count: 0, status: WidgetId(0) })?;
//! # Ok(())
//! # }
//! ```
//!
//! The same `impl` compiles on every platform: it is generic over the
//! [`Backend`], while `run` picks the concrete backend for the current
//! build. Defaults enable `mock`, so `run` falls back to the headless
//! `MockBackend` when no native backend is selected and stays
//! testable; GUI examples guard that case with [`has_native_backend`] and
//! print an actionable hint instead of blocking on a window that can never
//! appear. A no-default build with no backend omits `run`; [`run_with`]
//! accepts a consumer-supplied backend without enabling a facade backend.
//!
//! `run` owns the event loop: it creates nothing but drives the root
//! window returned by [`App::build`], dispatches events through
//! [`UiEvent`] with registered callbacks and layout-root recompute applied
//! first, and returns `GuiResult<()>` once the window closes or the app
//! reports [`AppFlow::Exit`].
//!
//! # Unattended runs
//!
//! Screenshot capture and CI smoke runs launch an app, photograph its window,
//! and need the process to end *by itself* — a script that has to `TERM` the
//! app can only report a hang, and the kill skips the app's teardown. `run`
//! therefore honours the same environment convention the examples use
//! : `NATIVE_GUI_<APP>_AUTOCLOSE_MS`, where `<APP>` is the executable's name
//! with a `gui_`/`mock_` prefix stripped and the rest uppercased
//! (`gui_todo_board` → `NATIVE_GUI_TODO_BOARD_AUTOCLOSE_MS`), else the shared
//! `NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS` fallback. When one is set, the loop polls
//! instead of blocking and returns once the budget elapses — still calling
//! [`App::finish`] — so `scripts/capture_macos_screenshots.sh` reports
//! `exited on its own` rather than `stopped by the script`. With neither
//! variable set the behaviour is unchanged: `run` blocks until the window
//! closes, exactly as it does for a human. See [`crate::autoclose`].

use std::time::Duration;

use crate::error::{GuiError, GuiResult};
use crate::ui::{Backend, LoopFlow, RunStop, Ui};
use crate::widgets::{WidgetId, WidgetKind};
use crate::{Autoclose, UiEvent};

#[cfg(all(
    feature = "mock",
    not(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
        all(target_arch = "wasm32", feature = "web"),
        all(not(target_arch = "wasm32"), feature = "tui"),
    ))
))]
use crate::backend::mock::MockBackend;

#[cfg(all(target_os = "linux", feature = "gtk"))]
use crate::backend::linux_gtk::GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa"))]
use crate::backend::macos_cocoa::MacosBackend;
#[cfg(all(target_os = "windows", feature = "win32"))]
use crate::backend::windows_win32::Win32Backend;
// The facade's own module path is used (not the leaf crate directly)
// so the wiring the examples and the capture harness consume is compiled here.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use crate::backend::web::WebBackend;

// Same precedence as the `NativeBackend` alias (desktop features win).
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui",
    not(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
    ))
))]
use crate::backend::tui::TuiBackend;

/// Win32 window class used by [`run`].
///
/// Keeps the `Native GUI` prefix that platform tooling (screenshot capture,
/// window discovery) recognizes.
#[cfg(all(target_os = "windows", feature = "win32"))]
const WIN32_CLASS_NAME: &str = "NativeGuiApp";

/// Whether this build has a native backend compiled in.
///
/// With `mock`, `false` means `run` drives the headless Mock backend.
/// Without any backend, `run` is not exposed; the generic `App` contract
/// and `Ui<B>` remain available for a consumer's own backend.
pub const fn has_native_backend() -> bool {
    cfg!(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
        all(target_arch = "wasm32", feature = "web"),
    ))
}

/// Identifier of the backend [`run`] selects for this build.
///
/// One of `"win32"`, `"gtk"`, `"cocoa"`, `"tui"`, `"web"`, `"mock"`, or
/// `"none"`.
/// Defaults retain the Mock fallback; a no-default build can omit all backends.
pub const fn backend_name() -> &'static str {
    if cfg!(all(target_os = "windows", feature = "win32")) {
        "win32"
    } else if cfg!(all(target_os = "linux", feature = "gtk")) {
        "gtk"
    } else if cfg!(all(target_os = "macos", feature = "cocoa")) {
        "cocoa"
    } else if cfg!(all(target_arch = "wasm32", feature = "web")) {
        "web"
    } else if cfg!(all(not(target_arch = "wasm32"), feature = "tui")) {
        "tui"
    } else if cfg!(feature = "mock") {
        "mock"
    } else {
        "none"
    }
}

/// Control-flow answer returned by [`App::update`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppFlow {
    /// Keep handling events (the default).
    #[default]
    Continue,
    /// Stop the event loop after this event; [`run`] then calls
    /// [`App::finish`] and returns.
    Exit,
}

#[cfg(feature = "async")]
pub use crate::async_ui::TaskHandle;

/// A backend-agnostic application driven by [`run`].
///
/// Implementations are generic over the backend, so one `impl` powers every
/// platform build; `run` picks the concrete backend at compile time.
pub trait App<B: Backend> {
    /// Builds the widget tree and returns the root window to present.
    ///
    /// The returned widget must be a [`WidgetKind::Window`] widget; [`run`]
    /// rejects anything else with a typed error.
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId>;

    /// Handles one dispatched event.
    ///
    /// Runs after the layout-root recompute, focus bookkeeping, and the
    /// callbacks registered through `Ui::on_*`, exactly like a
    /// [`Ui::run_until_closed`] handler — but with `&mut Ui`, so the app can
    /// update widgets inline. The default ignores every event.
    fn update(&mut self, _ui: &mut Ui<B>, _event: UiEvent) -> GuiResult<AppFlow> {
        Ok(AppFlow::Continue)
    }

    /// Runs once after the loop ends (window close or [`AppFlow::Exit`]).
    ///
    /// Use it for final persistence or teardown.
    fn finish(&mut self) {}
}

/// Runs `app` on the backend selected for this build.
///
/// Creates the backend (normalizing platform startup), lets the app build
/// its widget tree, applies `title` to the root window, shows it, and owns
/// the event loop until the window closes or the app reports
/// [`AppFlow::Exit`]. The selected backend is `"win32"`, `"gtk"`, `"cocoa"`,
/// or `"web"` behind the matching feature; without a backend feature the app
/// runs headlessly on the Mock backend.
#[cfg(all(target_os = "windows", feature = "win32"))]
pub fn init_native_backend(_title: &str) -> GuiResult<Win32Backend> {
    Win32Backend::new(WIN32_CLASS_NAME)
}

#[cfg(all(target_os = "linux", feature = "gtk"))]
pub fn init_native_backend(title: &str) -> GuiResult<GtkBackend> {
    // GTK init through the backend applies its startup settings (renderer,
    // EGL vendor) first.
    crate::backend::linux_gtk::init().map_err(|err| GuiError::Backend(err.to_string()))?;
    // Name the process for the desktop (file-chooser "Recent", portal and
    // window-switcher labels) unless the host already chose one.
    if gtk4::glib::application_name().is_none() {
        gtk4::glib::set_application_name(title);
    }
    Ok(GtkBackend::new(&gtk_app_id(title)))
}

#[cfg(all(target_os = "macos", feature = "cocoa"))]
pub fn init_native_backend(_title: &str) -> GuiResult<MacosBackend> {
    MacosBackend::new()
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub fn init_native_backend(_title: &str) -> GuiResult<WebBackend> {
    Ok(WebBackend::new())
}

#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui",
    not(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
    ))
))]
pub fn init_native_backend(_title: &str) -> GuiResult<TuiBackend> {
    Ok(TuiBackend::default())
}

#[cfg(all(
    feature = "mock",
    not(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
        all(target_arch = "wasm32", feature = "web"),
        all(not(target_arch = "wasm32"), feature = "tui"),
    ))
))]
pub fn init_native_backend(_title: &str) -> GuiResult<MockBackend> {
    Ok(MockBackend::default())
}

#[cfg(all(target_os = "windows", feature = "win32"))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<Win32Backend>,
{
    let backend = init_native_backend(title)?;
    run_with(title, backend, app)
}

/// Runs `app` on the backend selected for this build.
///
/// See the Windows documentation for the full contract; the GTK variant also
/// initializes GTK and derives a normalized application id from `title`.
#[cfg(all(target_os = "linux", feature = "gtk"))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<GtkBackend>,
{
    let backend = init_native_backend(title)?;
    run_with(title, backend, app)
}

#[cfg(all(target_os = "macos", feature = "cocoa"))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<MacosBackend>,
{
    let backend = init_native_backend(title)?;
    run_with(title, backend, app)
}

/// Runs `app` cooperatively on the DOM backend (`wasm32-unknown-unknown`).
///
/// This arm exists because the desktop runners block: `run_with_budget` polls
/// with `std::thread::sleep`, which on the browser main thread either panics
/// or wedges the tab. Instead, this builds and shows the widget tree exactly
/// like the native arms and then hands the `Ui` to
/// [`native_gui_web::run_web`](crate::backend::web::run_web), which drains
/// pending events and yields back to the browser through
/// `request_animation_frame`.
///
/// `Ok(())` means the cooperative loop was installed; it does not mean the
/// application has exited, because the page owns the lifetime from that point
/// on. [`App::finish`] still runs once the app reports [`AppFlow::Exit`],
/// when a `WindowClosed` event arrives, or when event dispatch fails, matching
/// the native runner's teardown contract. The autoclose environment budget is
/// desktop-only and is not consulted here.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub fn run<A>(title: &str, mut app: A) -> GuiResult<()>
where
    A: App<WebBackend> + 'static,
{
    let mut ui = Ui::new(WebBackend::new());

    let window = app.build(&mut ui)?;
    match ui.widget(window).map(|spec| spec.kind) {
        Some(WidgetKind::Window) => {}
        _ => {
            return Err(GuiError::Backend(
                "app::run: App::build must return the root Window widget".to_owned(),
            ));
        }
    }

    ui.set_text(window, title)?;
    ui.show(window)?;

    let app = std::rc::Rc::new(std::cell::RefCell::new(app));
    crate::backend::web::run_web(ui, move |ui, event| {
        let mut app = app.borrow_mut();
        let closed = matches!(&event, UiEvent::WindowClosed { .. });
        let flow = app.update(ui, event);
        match flow {
            Ok(AppFlow::Continue) if !closed => LoopFlow::Continue,
            // Exit, window close, and update errors all end the cooperative
            // loop and run teardown exactly once.
            Ok(_) | Err(_) => {
                app.finish();
                LoopFlow::Exit
            }
        }
    });

    Ok(())
}

/// Runs `app` on the headless cell-grid backend.
///
/// The TUI lane has no window server or user, so an unbounded run waits for
/// an event that never arrives; a headless caller sets an autoclose budget
/// (`NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS`) exactly as the screenshot harness does.
/// The settle and capture seam lives in [`crate::backend::tui::e2e`].
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui",
    not(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
    ))
))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<TuiBackend>,
{
    run_with(title, TuiBackend::default(), app)
}

#[cfg(all(
    feature = "mock",
    not(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
        all(target_arch = "wasm32", feature = "web"),
        all(not(target_arch = "wasm32"), feature = "tui"),
    ))
))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<MockBackend>,
{
    // Dogfood report: a build without a backend feature silently "ran" and
    // exited/hung with no window. Say so once, on stderr, so it is obvious.
    // Set `NATIVE_GUI_QUIET_MOCK=1` to silence it (e.g. in headless CI).
    if std::env::var_os("NATIVE_GUI_QUIET_MOCK").is_none() {
        eprintln!(
            "[native-gui] \"{title}\": no native backend feature is enabled, running on \
             the headless Mock backend (no window will open). Enable `gtk`, `win32`, or \
             `cocoa` on native-gui to open a native window."
        );
    }
    run_with(title, MockBackend::default(), app)
}

/// Runs an application using an explicitly supplied backend.
///
/// This backend-generic entry point is available even without the facade's
/// `mock`, `gtk`, `win32`, `cocoa`, or `web` features. It follows the same
/// lifecycle and automatic-close policy as `run`; on wasm32 use the `web`
/// feature and `run` instead, because this synchronous loop blocks the
/// browser main thread.
pub fn run_with<B, A>(title: &str, backend: B, app: A) -> GuiResult<()>
where
    B: Backend,
    A: App<B>,
{
    let autoclose = crate::autoclose::from_env();
    if let Some(autoclose) = &autoclose {
        println!("[app::run] {}", autoclose.report());
    }
    run_with_budget(
        title,
        backend,
        app,
        autoclose.as_ref().map(Autoclose::budget),
    )
}

/// [`run_with`] with an explicit autoclose budget.
///
/// Split out so the bootstrap's autoclose path is testable without mutating
/// the process environment. `budget` is the wall clock this process was
/// launched with (`NATIVE_GUI_<APP>_AUTOCLOSE_MS`, else the shared
/// `NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS`, else `None` — see [`crate::autoclose`]);
/// `None` keeps the historical blocking loop.
fn run_with_budget<B, A>(
    title: &str,
    backend: B,
    mut app: A,
    budget: Option<Duration>,
) -> GuiResult<()>
where
    B: Backend,
    A: App<B>,
{
    let mut ui = Ui::new(backend);

    let window = app.build(&mut ui)?;
    match ui.widget(window).map(|spec| spec.kind) {
        Some(WidgetKind::Window) => {}
        _ => {
            return Err(GuiError::Backend(
                "app::run: App::build must return the root Window widget".to_owned(),
            ));
        }
    }

    ui.set_text(window, title)?;
    ui.show(window)?;

    let stop = ui.run_bounded_with(budget, |ui, event| {
        Ok(match app.update(ui, event)? {
            AppFlow::Continue => LoopFlow::Continue,
            AppFlow::Exit => LoopFlow::Exit,
        })
    })?;

    if stop == RunStop::TimedOut {
        println!(
            "[app::run] autoclose after {} ms, window still open",
            budget
                .expect("a budget is what makes a bounded run time out")
                .as_millis()
        );
    }

    app.finish();
    Ok(())
}

/// Normalizes a display title into a `com.example.*` GTK application id.
#[cfg(all(target_os = "linux", feature = "gtk"))]
fn gtk_app_id(title: &str) -> String {
    let mapped: String = title
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();

    let cleaned = mapped.trim_matches('-');
    let segment = if cleaned.is_empty() {
        "native-gui-app"
    } else {
        cleaned
    };

    format!("com.example.{segment}")
}

#[cfg(test)]
mod tests {
    use super::*;
    // The backend-specific imports above are cfg-gated to the selected
    // native backend; the test apps drive MockBackend / TuiBackend explicitly
    // so every feature lane compiles and stays verified.
    #[cfg(feature = "mock")]
    use crate::backend::mock::MockBackend;
    #[cfg(all(not(target_arch = "wasm32"), feature = "tui"))]
    use crate::backend::tui::TuiBackend;
    #[cfg(any(feature = "mock", all(not(target_arch = "wasm32"), feature = "tui")))]
    use std::cell::RefCell;
    #[cfg(any(feature = "mock", all(not(target_arch = "wasm32"), feature = "tui")))]
    use std::rc::Rc;

    /// Shared observations recorded by the test apps.
    #[cfg(any(feature = "mock", all(not(target_arch = "wasm32"), feature = "tui")))]
    #[derive(Clone, Default)]
    struct Log(Rc<RefCell<Vec<String>>>);

    /// The mock tests always drive the Mock backend; `run` resolves to the
    /// compiled-in backend under a feature lane, so the shared `run_with` core
    /// is used directly and the module compiles everywhere.
    #[cfg(feature = "mock")]
    fn run_mock<A: App<MockBackend>>(title: &str, app: A) -> GuiResult<()> {
        run_with(title, MockBackend::default(), app)
    }

    #[cfg(any(feature = "mock", all(not(target_arch = "wasm32"), feature = "tui")))]
    impl Log {
        fn push(&self, entry: impl Into<String>) {
            self.0.borrow_mut().push(entry.into());
        }

        fn entries(&self) -> Vec<String> {
            self.0.borrow().clone()
        }
    }

    #[cfg(feature = "mock")]
    struct CloseAfterBuild {
        log: Log,
        window: Rc<RefCell<Option<WidgetId>>>,
    }

    #[cfg(feature = "mock")]
    impl App<MockBackend> for CloseAfterBuild {
        fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            let window = ui.create(WidgetKind::Window, Some("build title"))?;
            *self.window.borrow_mut() = Some(window);
            self.log.push("build");
            // Queue the close before the loop starts so `run` terminates
            // without a window manager.
            ui.backend_mut()
                .push_event(UiEvent::WindowClosed { widget_id: window });
            Ok(window)
        }

        fn update(&mut self, ui: &mut Ui<MockBackend>, event: UiEvent) -> GuiResult<AppFlow> {
            let window = self.window.borrow().expect("build ran first");
            let shown = ui.backend_mut().shown.contains(&window);
            let title = ui.widget(window).and_then(|spec| spec.text.clone());
            self.log
                .push(format!("update:{event:?}:shown={shown}:title={title:?}"));
            Ok(AppFlow::Continue)
        }

        fn finish(&mut self) {
            self.log.push("finish");
        }
    }

    #[cfg(feature = "mock")]
    #[test]
    fn run_builds_shows_and_stops_on_window_closed() {
        let log = Log::default();
        let app = CloseAfterBuild {
            log: log.clone(),
            window: Rc::default(),
        };

        run_mock("runner title", app).expect("runner should exit cleanly");

        let entries = log.entries();
        assert_eq!(entries.first().map(String::as_str), Some("build"));
        assert_eq!(entries.last().map(String::as_str), Some("finish"));
        let update = entries
            .iter()
            .find(|entry| entry.starts_with("update:"))
            .expect("the close event reaches update");
        assert!(
            update.contains("WindowClosed"),
            "update must see the close event: {update}"
        );
        assert!(
            update.contains("shown=true"),
            "the runner shows the root window before the loop: {update}"
        );
        assert!(
            update.contains(r#"title=Some("runner title")"#),
            "the runner applies the run title to the window: {update}"
        );
    }

    #[cfg(feature = "mock")]
    struct ExitOnFirstEvent {
        log: Log,
    }

    #[cfg(feature = "mock")]
    impl App<MockBackend> for ExitOnFirstEvent {
        fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            let window = ui.create(WidgetKind::Window, Some("exit test"))?;
            ui.backend_mut()
                .push_event(UiEvent::Clicked { widget_id: window });
            Ok(window)
        }

        fn update(&mut self, _ui: &mut Ui<MockBackend>, event: UiEvent) -> GuiResult<AppFlow> {
            self.log.push(format!("update:{event:?}"));
            Ok(AppFlow::Exit)
        }

        fn finish(&mut self) {
            self.log.push("finish");
        }
    }

    #[cfg(feature = "mock")]
    #[test]
    fn exit_flow_stops_the_loop_without_window_closed() {
        let log = Log::default();
        let app = ExitOnFirstEvent { log: log.clone() };

        run_mock("exit", app).expect("AppFlow::Exit should end the loop");

        let entries = log.entries();
        assert_eq!(entries.len(), 2, "one update plus finish: {entries:?}");
        assert!(entries[0].contains("Clicked"));
        assert_eq!(entries[1], "finish");
    }

    #[cfg(feature = "mock")]
    struct BadBuild;

    #[cfg(feature = "mock")]
    impl App<MockBackend> for BadBuild {
        fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            let label = ui.create(WidgetKind::Label, Some("not a window"))?;
            Ok(label)
        }
    }

    #[cfg(feature = "mock")]
    #[test]
    fn non_window_root_is_rejected_with_a_typed_error() {
        let err = run_mock("bad root", BadBuild).expect_err("label roots must be rejected");
        assert!(
            matches!(err, GuiError::Backend(ref message) if message.contains("root Window")),
            "unexpected error: {err:?}"
        );
    }

    #[cfg(feature = "mock")]
    struct FailingBuild;

    #[cfg(feature = "mock")]
    impl App<MockBackend> for FailingBuild {
        fn build(&mut self, _ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            Err(GuiError::UnsupportedWidget("test build failure"))
        }
    }

    #[cfg(feature = "mock")]
    #[test]
    fn build_errors_propagate_before_the_loop_starts() {
        let err = run_mock("failing", FailingBuild).expect_err("build errors must surface");
        assert_eq!(err, GuiError::UnsupportedWidget("test build failure"));
    }

    #[test]
    fn backend_name_agrees_with_has_native_backend() {
        let name = backend_name();
        let is_native = matches!(name, "win32" | "gtk" | "cocoa" | "web");
        let is_non_native = matches!(name, "tui" | "mock" | "none");
        assert!(
            is_native ^ is_non_native,
            "backend_name() must return a documented backend identifier, got {name:?}"
        );
        assert_eq!(
            has_native_backend(),
            is_native,
            "has_native_backend() must be true only for native backends, got backend_name={name:?}"
        );
    }

    #[cfg(all(
        not(target_arch = "wasm32"),
        feature = "tui",
        not(any(
            all(target_os = "linux", feature = "gtk"),
            all(target_os = "windows", feature = "win32"),
            all(target_os = "macos", feature = "cocoa"),
        ))
    ))]
    #[test]
    fn tui_backend_reports_headless_and_not_native() {
        assert_eq!(backend_name(), "tui");
        assert!(!has_native_backend());
    }

    #[cfg(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
        all(target_arch = "wasm32", feature = "web"),
    ))]
    #[test]
    fn native_backend_takes_precedence_and_reports_native() {
        assert!(has_native_backend());
        assert!(matches!(backend_name(), "win32" | "gtk" | "cocoa" | "web"));
    }

    #[cfg(all(
        feature = "mock",
        not(any(
            all(target_os = "linux", feature = "gtk"),
            all(target_os = "windows", feature = "win32"),
            all(target_os = "macos", feature = "cocoa"),
            all(target_arch = "wasm32", feature = "web"),
            all(not(target_arch = "wasm32"), feature = "tui"),
        ))
    ))]
    #[test]
    fn mock_fallback_reports_mock_and_not_native() {
        assert_eq!(backend_name(), "mock");
        assert!(!has_native_backend());
    }

    #[cfg(not(any(
        feature = "mock",
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
        all(target_arch = "wasm32", feature = "web"),
        all(not(target_arch = "wasm32"), feature = "tui"),
    )))]
    #[test]
    fn no_backend_reports_none_and_not_native() {
        assert_eq!(backend_name(), "none");
        assert!(!has_native_backend());
    }

    #[cfg(feature = "mock")]
    struct ForwardsEvents {
        seen_window_resized: Rc<RefCell<Option<(i32, i32)>>>,
    }

    #[cfg(feature = "mock")]
    impl App<MockBackend> for ForwardsEvents {
        fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            let window = ui.create(WidgetKind::Window, Some("resize test"))?;
            ui.backend_mut().push_event(UiEvent::WindowResized {
                widget_id: window,
                width: 800,
                height: 600,
            });
            ui.backend_mut()
                .push_event(UiEvent::WindowClosed { widget_id: window });
            Ok(window)
        }

        fn update(&mut self, _ui: &mut Ui<MockBackend>, event: UiEvent) -> GuiResult<AppFlow> {
            if let UiEvent::WindowResized { width, height, .. } = event {
                *self.seen_window_resized.borrow_mut() = Some((width, height));
            }
            Ok(AppFlow::Continue)
        }
    }

    #[cfg(feature = "mock")]
    #[test]
    fn resize_events_reach_the_app_without_a_layout_root() {
        let seen = Rc::new(RefCell::new(None));
        let app = ForwardsEvents {
            seen_window_resized: Rc::clone(&seen),
        };

        run_mock("resize", app).expect("runner should exit cleanly");
        assert_eq!(*seen.borrow(), Some((800, 600)));
    }

    /// An app that never closes its own window, so only the budget can end it.
    #[cfg(feature = "mock")]
    struct NeverCloses {
        log: Log,
    }

    #[cfg(feature = "mock")]
    impl App<MockBackend> for NeverCloses {
        fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            let window = ui.create(WidgetKind::Window, Some("autoclose"))?;
            self.log.push("build");
            Ok(window)
        }

        fn update(&mut self, _ui: &mut Ui<MockBackend>, event: UiEvent) -> GuiResult<AppFlow> {
            self.log.push(format!("update:{event:?}"));
            Ok(AppFlow::Continue)
        }

        fn finish(&mut self) {
            self.log.push("finish");
        }
    }

    #[cfg(feature = "mock")]
    #[test]
    fn autoclose_budget_ends_a_run_that_never_closes_and_still_finishes() {
        let log = Log::default();
        let app = NeverCloses { log: log.clone() };

        let started = std::time::Instant::now();
        run_with_budget(
            "autoclose",
            MockBackend::default(),
            app,
            Some(Duration::from_millis(30)),
        )
        .expect("a bounded run returns cleanly when its budget elapses");

        assert!(
            started.elapsed() >= Duration::from_millis(30),
            "the budget is what ended the run, not an event"
        );
        let entries = log.entries();
        assert_eq!(entries.first().map(String::as_str), Some("build"));
        assert_eq!(
            entries.last().map(String::as_str),
            Some("finish"),
            "teardown still runs after an autoclose: {entries:?}"
        );
        assert!(
            !entries.iter().any(|entry| entry.contains("WindowClosed")),
            "no close event was ever delivered: {entries:?}"
        );
    }

    #[cfg(feature = "mock")]
    #[test]
    fn no_budget_keeps_the_blocking_loop_and_stops_on_close() {
        let log = Log::default();
        let app = CloseAfterBuild {
            log: log.clone(),
            window: Rc::default(),
        };

        run_with_budget("unbounded", MockBackend::default(), app, None)
            .expect("an unset budget keeps the historical loop");

        let entries = log.entries();
        assert!(
            entries.iter().any(|entry| entry.contains("WindowClosed")),
            "the queued close still ends the run: {entries:?}"
        );
        assert_eq!(entries.last().map(String::as_str), Some("finish"));
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "tui"))]
    struct TuiRunnerApp {
        log: Log,
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "tui"))]
    impl App<TuiBackend> for TuiRunnerApp {
        fn build(&mut self, ui: &mut Ui<TuiBackend>) -> GuiResult<WidgetId> {
            let window = ui.create(WidgetKind::Window, Some("tui build"))?;
            self.log.push("build");
            Ok(window)
        }

        fn update(&mut self, ui: &mut Ui<TuiBackend>, event: UiEvent) -> GuiResult<AppFlow> {
            let title = ui
                .backend()
                .widget(match event {
                    UiEvent::WindowClosed { widget_id } => widget_id,
                    _ => WidgetId(0),
                })
                .and_then(|spec| spec.text.clone());
            self.log.push(format!("update:{event:?}:title={title:?}"));
            Ok(AppFlow::Continue)
        }

        fn finish(&mut self) {
            self.log.push("finish");
        }
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "tui"))]
    #[test]
    fn tui_autoclose_budget_ends_run_and_finishes() {
        let log = Log::default();
        let app = TuiRunnerApp { log: log.clone() };

        run_with_budget(
            "tui autoclose",
            TuiBackend::default(),
            app,
            Some(Duration::from_millis(20)),
        )
        .expect("bounded TUI run exits cleanly on budget");

        assert_eq!(log.entries(), vec!["build", "finish"]);
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "tui"))]
    #[test]
    fn tui_interactive_run_without_budget_stops_on_window_closed() {
        let log = Log::default();
        let app = TuiRunnerApp { log: log.clone() };

        run_with_budget(
            "tui interactive",
            TuiBackend::new_interactive(24, 80),
            app,
            None,
        )
        .expect("interactive TUI run stops on synthesized WindowClosed");

        let entries = log.entries();
        assert_eq!(entries.first().map(String::as_str), Some("build"));
        assert_eq!(entries.last().map(String::as_str), Some("finish"));
        let update = entries
            .iter()
            .find(|entry| entry.starts_with("update:"))
            .expect("WindowClosed event reaches update");
        assert!(update.contains("WindowClosed"), "{update}");
        assert!(
            update.contains(r#"title=Some("tui interactive")"#),
            "{update}"
        );
    }
}
