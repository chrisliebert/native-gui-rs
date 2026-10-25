//! Regression tests for the dogfood report's `Routes::on` finding: a fixed
//! route must answer user actions only, never focus/key/pointer traffic.
#![cfg(feature = "mock")]

use std::cell::Cell;
use std::rc::Rc;

use native_gui::prelude::*;

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Inc,
    Quit,
}

struct Counter {
    routes: Routes<Msg>,
    count: Rc<Cell<u32>>,
    quit_by_route: Rc<Cell<bool>>,
}

impl<B: Backend> App<B> for Counter {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Counter"))?;
        let inc = ui.create(WidgetKind::Button, Some("Increment"))?;
        let quit = ui.create(WidgetKind::Button, Some("Quit"))?;
        ui.attach(window, inc)?;
        ui.attach(window, quit)?;
        self.routes.on(inc, Msg::Inc);
        self.routes.on(quit, Msg::Quit);
        Ok(window)
    }

    fn update(&mut self, _ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        match self.routes.translate(&event) {
            Some(Msg::Inc) => self.count.set(self.count.get() + 1),
            Some(Msg::Quit) => {
                self.quit_by_route.set(true);
                return Ok(AppFlow::Exit);
            }
            None => {}
        }
        Ok(AppFlow::Continue)
    }
}

fn tab(widget_id: WidgetId, down: bool) -> UiEvent {
    let key = "Tab".to_owned();
    if down {
        UiEvent::KeyDown {
            widget_id,
            key,
            ctrl: false,
            shift: false,
            alt: false,
        }
    } else {
        UiEvent::KeyUp {
            widget_id,
            key,
            ctrl: false,
            shift: false,
            alt: false,
        }
    }
}

#[test]
fn one_click_is_one_increment_and_focus_or_tab_never_fire() {
    // Widget ids are allocated from 1: window=1, inc=2, quit=3.
    let (window, inc, quit) = (WidgetId(1), WidgetId(2), WidgetId(3));
    let mut backend = MockBackend::default();
    // The event sequence GTK produced for: window opens (focus lands on the
    // Quit button), click Increment once, Tab twice, then close.
    for event in [
        UiEvent::FocusChanged {
            widget_id: quit,
            focused: true,
        },
        UiEvent::FocusChanged {
            widget_id: inc,
            focused: true,
        },
        UiEvent::Clicked { widget_id: inc },
        tab(inc, true),
        UiEvent::FocusChanged {
            widget_id: inc,
            focused: false,
        },
        UiEvent::FocusChanged {
            widget_id: quit,
            focused: true,
        },
        tab(quit, false),
        UiEvent::WindowClosed { widget_id: window },
    ] {
        backend.push_event(event);
    }

    let count = Rc::new(Cell::new(0));
    let quit_by_route = Rc::new(Cell::new(false));
    let app = Counter {
        routes: Routes::new(),
        count: Rc::clone(&count),
        quit_by_route: Rc::clone(&quit_by_route),
    };
    native_gui::app::run_with("Counter", backend, app).expect("run");

    assert_eq!(count.get(), 1, "one click must be exactly one increment");
    assert!(
        !quit_by_route.get(),
        "focus on the Quit button must not quit the app"
    );
}

#[test]
fn on_any_keeps_the_previous_every_event_behaviour() {
    let mut routes = Routes::new();
    routes.on_any(WidgetId(2), Msg::Inc);
    assert_eq!(
        routes.translate(&UiEvent::FocusChanged {
            widget_id: WidgetId(2),
            focused: true
        }),
        Some(Msg::Inc)
    );
}
