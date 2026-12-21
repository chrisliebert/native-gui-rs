//! Typed event routing for application message handling.
//!
//! [`Routes<M>`] maps backend [`UiEvent`]s on registered widget and menu ids
//! to application-defined messages, so app code answers typed messages
//! instead of matching every event variant and comparing widget ids:
//!
//! ```no_run
//! use native_gui_mock::MockBackend;
//! use native_gui_core::{LoopFlow, Routes, Ui, UiEvent, WidgetId, WidgetKind};
//!
//! # fn main() -> native_gui_core::GuiResult<()> {
//! #[derive(Clone)]
//! enum Msg {
//!     Save,
//!     Rename(String),
//!     Quit,
//! }
//!
//! let mut ui = Ui::new(MockBackend::default());
//! let window = ui.create(WidgetKind::Window, Some("Demo"))?;
//! let save = ui.create(WidgetKind::Button, Some("Save"))?;
//! let name = ui.create(WidgetKind::TextInput, None)?;
//!
//! let mut routes = Routes::new();
//! routes.on(save, Msg::Save);
//! routes.on_event(name, |event| match event {
//!     UiEvent::TextSubmitted { text, .. } => Some(Msg::Rename(text.clone())),
//!     _ => None,
//! });
//! routes.on_event(window, |event| match event {
//!     UiEvent::WindowClosed { .. } => Some(Msg::Quit),
//!     _ => None,
//! });
//!
//! // Route translation is pure: the same table drives the routed runners,
//! // a manual step, or a headless test.
//! assert!(matches!(
//!     routes.translate(&UiEvent::Clicked { widget_id: save }),
//!     Some(Msg::Save)
//! ));
//! # Ok(())
//! # }
//! ```
//!
//! Routing is ignore-by-default: an event whose widget/menu id has no route
//! (or whose payload mapper returns `None`) translates to `None` and never
//! reaches the handler. Registering the same id twice replaces the earlier
//! route.
//!
//! # Callback-versus-routes precedence
//!
//! [`Ui::run_routed`](crate::Ui::run_routed) and [`Ui::dispatch_routed`](crate::Ui::dispatch_routed) build on the handler
//! runners, so the ordering contract is unchanged: layout-root recompute,
//! focus bookkeeping, then the callbacks registered through `Ui::on_*` run
//! first, and only then is the event translated. A callback and a matching
//! route both run for the same event (callback first); an event with no
//! route is ignored.

use std::collections::HashMap;

use crate::events::UiEvent;
use crate::menus::MenuItemId;
use crate::widgets::WidgetId;

type Mapper<M> = Box<dyn Fn(&UiEvent) -> Option<M>>;

/// Maps backend events on registered widget/menu ids to application messages.
///
/// Routes are keyed by id, so a widget that is not registered is simply
/// ignored — no `match` on every event variant, no `widget_id ==` chains.
pub struct Routes<M> {
    widget: HashMap<WidgetId, Mapper<M>>,
    menu: HashMap<MenuItemId, Mapper<M>>,
}

impl<M> Default for Routes<M> {
    fn default() -> Self {
        Self {
            widget: HashMap::new(),
            menu: HashMap::new(),
        }
    }
}

impl<M: Clone + 'static> Routes<M> {
    /// Creates an empty route table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Routes user *actions* on `id` to a fixed message.
    ///
    /// Only action events ([`UiEvent::is_action`]: a click, activation,
    /// Enter in a text field, a toggle, a selection or value change, …)
    /// translate. Incidental events addressed to the same widget — focus
    /// changes, raw key/pointer strokes, hover, live text edits — are
    /// ignored, so a button that merely receives focus (for example the
    /// first focusable control when a GTK window opens, or a Tab press)
    /// does not fire its message, and one click produces one message.
    ///
    /// Use [`Routes::on_any`] for the previous "every event" behaviour, or
    /// [`Routes::on_event`] to choose events explicitly.
    pub fn on(&mut self, id: WidgetId, message: M) {
        self.widget.insert(
            id,
            Box::new(move |event| event.is_action().then(|| message.clone())),
        );
    }

    /// Routes *every* event addressed to `id` — including focus, key,
    /// pointer, and hover events — to a fixed message.
    ///
    /// This is the pre-1.1 behaviour of [`Routes::on`]. It is rarely what an
    /// application wants for a button; prefer [`Routes::on`] or
    /// [`Routes::on_event`].
    pub fn on_any(&mut self, id: WidgetId, message: M) {
        self.widget
            .insert(id, Box::new(move |_event| Some(message.clone())));
    }

    /// Routes events on `id` through a mapper, for payload-bearing events
    /// (`Toggled { checked }`, `TextSubmitted { text }`, …).
    ///
    /// The mapper returns `None` to ignore events it does not handle, which
    /// keeps routing ignore-by-default even when the route already matches
    /// the widget id.
    pub fn on_event(&mut self, id: WidgetId, mapper: impl Fn(&UiEvent) -> Option<M> + 'static) {
        self.widget.insert(id, Box::new(mapper));
    }

    /// Routes menu-item selections for `id` to a fixed message.
    pub fn on_menu(&mut self, id: MenuItemId, message: M) {
        self.menu
            .insert(id, Box::new(move |_event| Some(message.clone())));
    }

    /// Routes menu-item selections for `id` through a mapper.
    pub fn on_menu_event(
        &mut self,
        id: MenuItemId,
        mapper: impl Fn(&UiEvent) -> Option<M> + 'static,
    ) {
        self.menu.insert(id, Box::new(mapper));
    }

    /// Maps a backend event to an application message, when a route matches.
    ///
    /// Menu selections are matched against the menu routes first; every
    /// other widget-addressed event is matched against the widget routes.
    /// Returns `None` (ignore-by-default) when nothing matches.
    pub fn translate(&self, event: &UiEvent) -> Option<M> {
        if let UiEvent::MenuItemSelected { item_id, .. } = event {
            let mapper = self.menu.get(item_id)?.as_ref();
            return mapper(event);
        }
        let widget_id = widget_id_of(event)?;
        let mapper = self.widget.get(&widget_id)?.as_ref();
        mapper(event)
    }
}

/// The widget an event is addressed to, when it has one.
///
/// Menu selections, dialog responses, theme changes, and task notifications
/// are not widget-addressed: menus route by [`MenuItemId`], and the others
/// have no route key.
fn widget_id_of(event: &UiEvent) -> Option<WidgetId> {
    match event {
        UiEvent::Clicked { widget_id }
        | UiEvent::Toggled { widget_id, .. }
        | UiEvent::TextChanged { widget_id, .. }
        | UiEvent::TextSubmitted { widget_id, .. }
        | UiEvent::SuggestionSelected { widget_id, .. }
        | UiEvent::SuggestionDismissed { widget_id }
        | UiEvent::SelectionChanged { widget_id, .. }
        | UiEvent::MultiSelectionChanged { widget_id, .. }
        | UiEvent::GridCellClicked { widget_id, .. }
        | UiEvent::GridSelectionChanged { widget_id, .. }
        | UiEvent::GridCellEditingStarted { widget_id, .. }
        | UiEvent::GridCellEditingFinished { widget_id, .. }
        | UiEvent::Activated { widget_id, .. }
        | UiEvent::ValueChanged { widget_id, .. }
        | UiEvent::DateChanged { widget_id, .. }
        | UiEvent::LinkActivated { widget_id, .. }
        | UiEvent::ProgressChanged { widget_id, .. }
        | UiEvent::DragStarted { widget_id, .. }
        | UiEvent::Dropped { widget_id, .. }
        | UiEvent::DragSessionStarted { widget_id, .. }
        | UiEvent::DragEntered {
            target: widget_id, ..
        }
        | UiEvent::DragMoved {
            target: widget_id, ..
        }
        | UiEvent::DragExited {
            target: widget_id, ..
        }
        | UiEvent::DragDropped {
            target: widget_id, ..
        }
        | UiEvent::FilesDropped { widget_id, .. }
        | UiEvent::UrlsDropped { widget_id, .. }
        | UiEvent::TextDropped { widget_id, .. }
        | UiEvent::WindowResized { widget_id, .. }
        | UiEvent::SplitPaneMoved { widget_id, .. }
        | UiEvent::CloseRequested { widget_id }
        | UiEvent::WindowClosed { widget_id }
        | UiEvent::PopupDismissed { widget_id, .. }
        | UiEvent::MotionTicked { widget_id, .. }
        | UiEvent::MotionFinished { widget_id, .. }
        | UiEvent::PointerDown { widget_id, .. }
        | UiEvent::PointerMove { widget_id, .. }
        | UiEvent::PointerUp { widget_id, .. }
        | UiEvent::PointerScroll { widget_id, .. }
        | UiEvent::KeyDown { widget_id, .. }
        | UiEvent::KeyUp { widget_id, .. }
        | UiEvent::Char { widget_id, .. }
        | UiEvent::CompositionChanged { widget_id, .. }
        | UiEvent::ColorChanged { widget_id, .. }
        | UiEvent::ColorSelected { widget_id, .. }
        | UiEvent::FontChanged { widget_id, .. }
        | UiEvent::FontSelected { widget_id, .. }
        | UiEvent::HelpRequested { widget_id }
        | UiEvent::ToolActivated { widget_id, .. }
        | UiEvent::ToolToggled { widget_id, .. }
        | UiEvent::ToolDropdown { widget_id, .. }
        | UiEvent::ToolHovered { widget_id, .. }
        | UiEvent::ToolContext { widget_id, .. }
        | UiEvent::FocusChanged { widget_id, .. }
        | UiEvent::CalendarDateSelected { widget_id, .. }
        | UiEvent::CalendarMonthChanged { widget_id, .. } => Some(*widget_id),
        #[cfg(feature = "property-grid")]
        UiEvent::PropertyChanged { widget_id, .. }
        | UiEvent::PropertyChanging { widget_id, .. }
        | UiEvent::PropertyEditRejected { widget_id, .. }
        | UiEvent::PropertySelected { widget_id, .. } => Some(*widget_id),
        #[cfg(feature = "styled-text")]
        UiEvent::StyledTextModified { widget_id, .. }
        | UiEvent::StyledTextSavePointChanged { widget_id, .. } => Some(*widget_id),
        #[cfg(feature = "webview")]
        UiEvent::WebViewLoadStarted { widget_id, .. }
        | UiEvent::WebViewLoadFinished { widget_id, .. }
        | UiEvent::WebViewLoadFailed { widget_id, .. }
        | UiEvent::WebViewNavigationBlocked { widget_id, .. }
        | UiEvent::WebViewTitleChanged { widget_id, .. }
        | UiEvent::WebViewMessage { widget_id, .. }
        | UiEvent::WebViewScriptResult { widget_id, .. }
        | UiEvent::WebViewEngineFailed { widget_id, .. } => Some(*widget_id),
        UiEvent::MenuItemSelected { .. }
        | UiEvent::DialogResponse { .. }
        | UiEvent::FileDialogResponse { .. }
        | UiEvent::DragCancelled { .. }
        | UiEvent::TimerFired { .. }
        | UiEvent::ThemeChanged { .. }
        | UiEvent::TasksPending => None,
        #[cfg(feature = "displays")]
        UiEvent::DisplayChanged { .. } => None,
        #[cfg(feature = "async")]
        UiEvent::Task(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Msg {
        Fixed,
        Toggled(bool),
        Submitted(String),
        Selected(Option<usize>),
        Menu,
    }

    #[test]
    fn fixed_routes_translate_action_events_addressed_to_the_widget() {
        let mut routes = Routes::new();
        routes.on(WidgetId(7), Msg::Fixed);

        assert_eq!(
            routes.translate(&UiEvent::Clicked {
                widget_id: WidgetId(7)
            }),
            Some(Msg::Fixed)
        );
        assert_eq!(
            routes.translate(&UiEvent::Activated {
                widget_id: WidgetId(7),
                index: Some(2)
            }),
            Some(Msg::Fixed)
        );
    }

    /// Regression (found while dogfooding): `on` must not fire for focus, key,
    /// pointer, or hover traffic. GTK focuses the first button when a window
    /// opens, which used to turn the tutorial's Quit button into an instant
    /// exit, and one click used to produce two messages (focus + click).
    #[test]
    fn fixed_routes_ignore_incidental_events() {
        let id = WidgetId(7);
        let mut routes = Routes::new();
        routes.on(id, Msg::Fixed);

        let incidental = vec![
            UiEvent::FocusChanged {
                widget_id: id,
                focused: true,
            },
            UiEvent::FocusChanged {
                widget_id: id,
                focused: false,
            },
            UiEvent::KeyDown {
                widget_id: id,
                key: "Tab".into(),
                ctrl: false,
                shift: false,
                alt: false,
            },
            UiEvent::KeyUp {
                widget_id: id,
                key: "Tab".into(),
                ctrl: false,
                shift: false,
                alt: false,
            },
            UiEvent::TextChanged {
                widget_id: id,
                text: "typing".into(),
            },
            UiEvent::WindowResized {
                widget_id: id,
                width: 10,
                height: 10,
            },
            UiEvent::ToolHovered {
                widget_id: id,
                tool_id: None,
            },
        ];
        for event in incidental {
            assert_eq!(routes.translate(&event), None, "{event:?} must not route");
        }
    }

    /// The GTK event sequence for "Tab onto the button, click it, Tab away"
    /// yields exactly one message through `on`, and every event through
    /// `on_any`.
    #[test]
    fn one_click_is_one_message() {
        let id = WidgetId(5);
        let sequence = [
            UiEvent::FocusChanged {
                widget_id: id,
                focused: true,
            },
            UiEvent::Clicked { widget_id: id },
            UiEvent::KeyDown {
                widget_id: id,
                key: "Tab".into(),
                ctrl: false,
                shift: false,
                alt: false,
            },
            UiEvent::FocusChanged {
                widget_id: id,
                focused: false,
            },
        ];

        let mut routes = Routes::new();
        routes.on(id, Msg::Fixed);
        let fired = sequence
            .iter()
            .filter(|event| routes.translate(event).is_some())
            .count();
        assert_eq!(fired, 1);

        let mut any = Routes::new();
        any.on_any(id, Msg::Fixed);
        let fired_any = sequence
            .iter()
            .filter(|event| any.translate(event).is_some())
            .count();
        assert_eq!(fired_any, sequence.len());
    }

    #[test]
    fn payload_mappers_forward_event_values() {
        let mut routes = Routes::new();
        routes.on_event(WidgetId(1), |event| match event {
            UiEvent::Toggled { checked, .. } => Some(Msg::Toggled(*checked)),
            _ => None,
        });
        routes.on_event(WidgetId(2), |event| match event {
            UiEvent::TextSubmitted { text, .. } => Some(Msg::Submitted(text.clone())),
            _ => None,
        });
        routes.on_event(WidgetId(3), |event| match event {
            UiEvent::SelectionChanged { index, .. } => Some(Msg::Selected(*index)),
            _ => None,
        });

        assert_eq!(
            routes.translate(&UiEvent::Toggled {
                widget_id: WidgetId(1),
                checked: false
            }),
            Some(Msg::Toggled(false))
        );
        assert_eq!(
            routes.translate(&UiEvent::TextSubmitted {
                widget_id: WidgetId(2),
                text: "hello".into()
            }),
            Some(Msg::Submitted("hello".into()))
        );
        assert_eq!(
            routes.translate(&UiEvent::SelectionChanged {
                widget_id: WidgetId(3),
                selected: Some("row".into()),
                index: Some(4)
            }),
            Some(Msg::Selected(Some(4)))
        );
    }

    #[test]
    fn unrouted_events_and_mappers_are_ignored() {
        let mut routes = Routes::new();
        routes.on(WidgetId(1), Msg::Fixed);
        routes.on_event(WidgetId(2), |event| match event {
            UiEvent::Clicked { .. } => Some(Msg::Fixed),
            _ => None,
        });

        // No route for this widget.
        assert_eq!(
            routes.translate(&UiEvent::Clicked {
                widget_id: WidgetId(9)
            }),
            None
        );
        // A route exists but the mapper rejects the payload.
        assert_eq!(
            routes.translate(&UiEvent::Toggled {
                widget_id: WidgetId(2),
                checked: true
            }),
            None
        );
        // Not widget-addressed at all.
        assert_eq!(
            routes.translate(&UiEvent::ThemeChanged {
                mode: crate::ThemeMode::Dark,
                high_contrast: false,
            }),
            None
        );
    }

    #[test]
    fn motion_lifecycle_events_route_to_their_widget() {
        let mut routes = Routes::new();
        routes.on_event(WidgetId(42), |event| match event {
            UiEvent::MotionTicked {
                motion,
                widget_id,
                progress,
            } => Some((motion.0, widget_id.0, *progress)),
            UiEvent::MotionFinished { motion, widget_id } => Some((motion.0, widget_id.0, 1.0)),
            _ => None,
        });

        assert_eq!(
            routes.translate(&UiEvent::MotionTicked {
                motion: crate::MotionId(7),
                widget_id: WidgetId(42),
                progress: 0.5,
            }),
            Some((7, 42, 0.5))
        );
        assert_eq!(
            routes.translate(&UiEvent::MotionFinished {
                motion: crate::MotionId(7),
                widget_id: WidgetId(42),
            }),
            Some((7, 42, 1.0))
        );
        assert_eq!(
            routes.translate(&UiEvent::MotionFinished {
                motion: crate::MotionId(7),
                widget_id: WidgetId(43),
            }),
            None
        );
    }

    #[test]
    fn menu_routes_translate_menu_item_selections() {
        let mut routes = Routes::new();
        routes.on_menu(MenuItemId(42), Msg::Menu);

        assert_eq!(
            routes.translate(&UiEvent::MenuItemSelected {
                menu_id: crate::MenuId(1),
                item_id: MenuItemId(42)
            }),
            Some(Msg::Menu)
        );
        assert_eq!(
            routes.translate(&UiEvent::MenuItemSelected {
                menu_id: crate::MenuId(1),
                item_id: MenuItemId(7)
            }),
            None
        );
    }

    #[test]
    fn menu_event_mappers_receive_menu_events() {
        let mut routes = Routes::new();
        routes.on_menu_event(MenuItemId(5), |event| match event {
            UiEvent::MenuItemSelected { .. } => Some(Msg::Menu),
            _ => None,
        });

        assert_eq!(
            routes.translate(&UiEvent::MenuItemSelected {
                menu_id: crate::MenuId(2),
                item_id: MenuItemId(5)
            }),
            Some(Msg::Menu)
        );
    }

    #[test]
    fn last_registration_wins_for_the_same_id() {
        let mut routes = Routes::new();
        routes.on(WidgetId(3), Msg::Fixed);
        routes.on(WidgetId(3), Msg::Menu);

        assert_eq!(
            routes.translate(&UiEvent::Clicked {
                widget_id: WidgetId(3)
            }),
            Some(Msg::Menu)
        );
    }

    /// Canary in the `every_widget_kind_has_a_builder` style: every
    /// widget-addressed event variant must resolve a widget route. A new
    /// `UiEvent` variant that carries a widget id but is missing from
    /// `widget_id_of` fails here instead of silently dropping messages.
    #[test]
    fn every_widget_addressed_event_resolves_a_route() {
        let id = WidgetId(9);
        let mut routes = Routes::new();
        routes.on_any(id, Msg::Fixed);

        let events = vec![
            UiEvent::Clicked { widget_id: id },
            UiEvent::Toggled {
                widget_id: id,
                checked: true,
            },
            UiEvent::TextChanged {
                widget_id: id,
                text: "t".into(),
            },
            UiEvent::SelectionChanged {
                widget_id: id,
                selected: None,
                index: None,
            },
            UiEvent::MultiSelectionChanged {
                widget_id: id,
                indices: vec![0],
            },
            UiEvent::GridCellClicked {
                widget_id: id,
                row: 0,
                col: 0,
            },
            UiEvent::GridSelectionChanged {
                widget_id: id,
                selected_ranges: vec![(0, 0)],
            },
            UiEvent::GridCellEditingStarted {
                widget_id: id,
                row: 0,
                col: 0,
            },
            UiEvent::GridCellEditingFinished {
                widget_id: id,
                row: 0,
                col: 0,
                new_value: "v".into(),
            },
            UiEvent::Activated {
                widget_id: id,
                index: None,
            },
            UiEvent::TextSubmitted {
                widget_id: id,
                text: "t".into(),
            },
            UiEvent::ValueChanged {
                widget_id: id,
                value: 1,
            },
            UiEvent::DateChanged {
                widget_id: id,
                iso_date: "2026-01-01".into(),
            },
            UiEvent::LinkActivated {
                widget_id: id,
                url: "u".into(),
            },
            UiEvent::ProgressChanged {
                widget_id: id,
                value: 0.5,
            },
            UiEvent::DragStarted {
                widget_id: id,
                indices: vec![0],
            },
            UiEvent::Dropped {
                widget_id: id,
                target_index: 0,
                source_indices: vec![0],
            },
            UiEvent::FilesDropped {
                widget_id: id,
                paths: vec!["p".into()],
            },
            UiEvent::WindowResized {
                widget_id: id,
                width: 1,
                height: 1,
            },
            UiEvent::WindowClosed { widget_id: id },
            UiEvent::PointerDown {
                widget_id: id,
                x: 0.0,
                y: 0.0,
                button: 0,
            },
            UiEvent::PointerMove {
                widget_id: id,
                x: 0.0,
                y: 0.0,
            },
            UiEvent::PointerUp {
                widget_id: id,
                x: 0.0,
                y: 0.0,
                button: 0,
            },
            UiEvent::PointerScroll {
                widget_id: id,
                x: 0.0,
                y: 0.0,
                delta_x: 0.0,
                delta_y: 1.0,
                ctrl: false,
                shift: false,
                alt: false,
            },
            UiEvent::KeyDown {
                widget_id: id,
                key: "A".into(),
                ctrl: false,
                shift: false,
                alt: false,
            },
            UiEvent::KeyUp {
                widget_id: id,
                key: "A".into(),
                ctrl: false,
                shift: false,
                alt: false,
            },
            UiEvent::Char {
                widget_id: id,
                text: "a".into(),
            },
            UiEvent::CompositionChanged {
                widget_id: id,
                text: Some("a".into()),
            },
            UiEvent::FocusChanged {
                widget_id: id,
                focused: true,
            },
        ];

        for event in events {
            assert_eq!(
                routes.translate(&event),
                Some(Msg::Fixed),
                "widget-addressed event is not routed: {event:?}"
            );
        }
    }
}
