//! Application bootstrap: one `main` for native apps.
//!
//! [`run`] selects the compile-time backend behind the existing Cargo
//! features (`gtk-backend` on Linux, `windows-backend` on Windows,
//! `cocoa-backend` on macOS) and normalizes the platform startup
//! (`gtk::init`, the Win32 window class name), so an application entry point
//! stays free of `#[cfg]` plumbing:
//!
//! ```no_run
//! use native_gui_rs::app::{self, App, AppFlow};
//! use native_gui_rs::{Backend, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};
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
//! app::run("Counter", Counter { count: 0, status: WidgetId(0) })?;
//! # Ok(())
//! # }
//! ```
//!
//! The same `impl` compiles on every platform: it is generic over the
//! [`Backend`], while [`run`] picks the concrete backend for the current
//! build. When no backend feature is enabled (the crate default) [`run`]
//! falls back to the headless [`MockBackend`] so the bootstrap itself stays
//! testable; GUI examples guard that case with [`has_native_backend`] and
//! print an actionable hint instead of blocking on a window that can never
//! appear.
//!
//! [`run`] owns the event loop: it creates nothing but drives the root
//! window returned by [`App::build`], dispatches events through
//! [`UiEvent`] with registered callbacks and layout-root recompute applied
//! first, and returns `GuiResult<()>` once the window closes or the app
//! reports [`AppFlow::Exit`].

use crate::error::{GuiError, GuiResult};
use crate::ui::{Backend, LoopFlow, Ui};
use crate::widgets::{WidgetId, WidgetKind};
use crate::UiEvent;

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
use crate::backend::mock::MockBackend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use crate::backend::linux_gtk::GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use crate::backend::macos_cocoa::MacosBackend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
use crate::backend::windows_win32::Win32Backend;

/// Win32 window class used by [`run`].
///
/// Keeps the `NativeGuiRs` prefix that platform tooling (screenshot capture,
/// window discovery) recognizes.
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
const WIN32_CLASS_NAME: &str = "NativeGuiRsApp";

/// Whether this build has a native backend compiled in.
///
/// `false` means [`run`] drives the headless Mock backend: GUI examples use
/// this to print a "enable a backend feature" hint instead of entering an
/// event loop no window can appear in.
pub const fn has_native_backend() -> bool {
    cfg!(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    ))
}

/// Identifier of the backend [`run`] selects for this build.
///
/// One of `"win32"`, `"gtk"`, `"cocoa"`, or `"mock"` (the no-feature
/// fallback).
pub const fn backend_name() -> &'static str {
    if cfg!(all(target_os = "windows", feature = "windows-backend")) {
        "win32"
    } else if cfg!(all(target_os = "linux", feature = "gtk-backend")) {
        "gtk"
    } else if cfg!(all(target_os = "macos", feature = "cocoa-backend")) {
        "cocoa"
    } else {
        "mock"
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
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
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
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<GtkBackend>,
{
    gtk4::init().map_err(|err| GuiError::Backend(err.to_string()))?;
    let backend = GtkBackend::new(&gtk_app_id(title));
    run_with(title, backend, app)
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<MacosBackend>,
{
    let backend = MacosBackend::new()?;
    run_with(title, backend, app)
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
pub fn run<A>(title: &str, app: A) -> GuiResult<()>
where
    A: App<MockBackend>,
{
    run_with(title, MockBackend::default(), app)
}

fn run_with<B, A>(title: &str, backend: B, mut app: A) -> GuiResult<()>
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

    ui.run_until_closed_with(|ui, event| {
        Ok(match app.update(ui, event)? {
            AppFlow::Continue => LoopFlow::Continue,
            AppFlow::Exit => LoopFlow::Exit,
        })
    })?;

    app.finish();
    Ok(())
}

/// Normalizes a display title into a `com.example.*` GTK application id.
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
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
        "native-gui-rs-app"
    } else {
        cleaned
    };

    format!("com.example.{segment}")
}

#[cfg(test)]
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
}
