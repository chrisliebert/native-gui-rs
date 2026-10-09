//! Application bootstrap: one `main` for native apps.
//!
//! `run` selects the compile-time backend behind the Cargo features
//! (`gtk` on Linux, `win32` on Windows, `cocoa` on macOS; their existing
//! backend-suffixed aliases also work) and normalizes the platform startup
//! (`gtk::init`, the Win32 window class name), so an application entry point
//! stays free of `#[cfg]` plumbing:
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
//! # #[cfg(any(feature = "mock", all(target_os = "linux", feature = "gtk"), all(target_os = "windows", feature = "win32"), all(target_os = "macos", feature = "cocoa")))]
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
//! # Unattended runs (MACOS-EX-003b, B-1005)
//!
//! Screenshot capture and CI smoke runs launch an app, photograph its window,
//! and need the process to end *by itself* — a script that has to `TERM` the
//! app can only report a hang, and the kill skips the app's teardown. `run`
//! therefore honours the same environment convention the examples use
//! (B-442): `NATIVE_GUI_<APP>_AUTOCLOSE_MS`, where `<APP>` is the executable's name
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
    ))
))]
use crate::backend::mock::MockBackend;

#[cfg(all(target_os = "linux", feature = "gtk"))]
use crate::backend::linux_gtk::GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa"))]
use crate::backend::macos_cocoa::MacosBackend;
#[cfg(all(target_os = "windows", feature = "win32"))]
use crate::backend::windows_win32::Win32Backend;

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
    ))
}

/// Identifier of the backend [`run`] selects for this build.
///
/// One of `"win32"`, `"gtk"`, `"cocoa"`, `"mock"`, or `"none"`.
/// Defaults retain the Mock fallback; a no-default build can omit all backends.
pub const fn backend_name() -> &'static str {
    if cfg!(all(target_os = "windows", feature = "win32")) {
        "win32"
    } else if cfg!(all(target_os = "linux", feature = "gtk")) {
        "gtk"
    } else if cfg!(all(target_os = "macos", feature = "cocoa")) {
        "cocoa"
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
/// [`AppFlow::Exit`]. The selected backend is `"win32"`, `"gtk"`, or
/// `"cocoa"` behind the matching feature; without a backend feature the app
/// runs headlessly on the Mock backend.
#[cfg(all(target_os = "windows", feature = "win32"))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<Win32Backend>,
{
    let backend = Win32Backend::new(WIN32_CLASS_NAME)?;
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
    gtk4::init().map_err(|err| GuiError::Backend(err.to_string()))?;
    let backend = GtkBackend::new(&gtk_app_id(title));
    run_with(title, backend, app)
}

#[cfg(all(target_os = "macos", feature = "cocoa"))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<MacosBackend>,
{
    let backend = MacosBackend::new()?;
    run_with(title, backend, app)
}

#[cfg(all(
    feature = "mock",
    not(any(
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "windows", feature = "win32"),
        all(target_os = "macos", feature = "cocoa"),
    ))
))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<MockBackend>,
{
    run_with(title, MockBackend::default(), app)
}

/// Runs an application using an explicitly supplied backend.
///
/// This backend-generic entry point is available even without the facade's
/// `mock`, `gtk`, `win32`, or `cocoa` features. It follows the same lifecycle
/// and automatic-close policy as `run`.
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

#[cfg(all(test, feature = "mock"))]
mod tests {
    use super::*;
    // The backend-specific imports above are cfg-gated to the selected
    // native backend; the test apps always drive the Mock backend, so the
    // import is repeated here to keep every feature lane compiling.
    use crate::backend::mock::MockBackend;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Shared observations recorded by the test apps.
    #[derive(Clone, Default)]
    struct Log(Rc<RefCell<Vec<String>>>);

    /// The tests always drive the Mock backend; `run` resolves to the
    /// compiled-in native backend under a feature lane, so the shared
    /// `run_with` core is used directly and the module compiles everywhere.
    fn run_mock<A: App<MockBackend>>(title: &str, app: A) -> GuiResult<()> {
        run_with(title, MockBackend::default(), app)
    }

    impl Log {
        fn push(&self, entry: impl Into<String>) {
            self.0.borrow_mut().push(entry.into());
        }

        fn entries(&self) -> Vec<String> {
            self.0.borrow().clone()
        }
    }

    struct CloseAfterBuild {
        log: Log,
        window: Rc<RefCell<Option<WidgetId>>>,
    }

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

    struct ExitOnFirstEvent {
        log: Log,
    }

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

    struct BadBuild;

    impl App<MockBackend> for BadBuild {
        fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            let label = ui.create(WidgetKind::Label, Some("not a window"))?;
            Ok(label)
        }
    }

    #[test]
    fn non_window_root_is_rejected_with_a_typed_error() {
        let err = run_mock("bad root", BadBuild).expect_err("label roots must be rejected");
        assert!(
            matches!(err, GuiError::Backend(ref message) if message.contains("root Window")),
            "unexpected error: {err:?}"
        );
    }

    struct FailingBuild;

    impl App<MockBackend> for FailingBuild {
        fn build(&mut self, _ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            Err(GuiError::UnsupportedWidget("test build failure"))
        }
    }

    #[test]
    fn build_errors_propagate_before_the_loop_starts() {
        let err = run_mock("failing", FailingBuild).expect_err("build errors must surface");
        assert_eq!(err, GuiError::UnsupportedWidget("test build failure"));
    }

    #[test]
    fn backend_name_agrees_with_has_native_backend() {
        assert_eq!(has_native_backend(), backend_name() != "mock");
    }

    struct ForwardsEvents {
        seen_window_resized: Rc<RefCell<Option<(i32, i32)>>>,
    }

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
    struct NeverCloses {
        log: Log,
    }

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
}
