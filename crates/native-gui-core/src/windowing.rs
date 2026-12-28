use crate::WidgetId;

/// Window features a backend can apply without approximating their behavior.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowCapabilities {
    pub anchored_popups: bool,
    pub popup_focus_dismissal: bool,
    pub transient_ownership: bool,
    pub undecorated: bool,
    pub always_on_top: bool,
    pub uniform_translucency: bool,
    pub shape_rounded: bool,
    pub shape_region: bool,
    pub show_fade: bool,
    pub show_slide: bool,
}

impl WindowCapabilities {
    /// Returns a capability set with every flag disabled.
    pub const fn none() -> Self {
        Self {
            anchored_popups: false,
            popup_focus_dismissal: false,
            transient_ownership: false,
            undecorated: false,
            always_on_top: false,
            uniform_translucency: false,
            shape_rounded: false,
            shape_region: false,
            show_fade: false,
            show_slide: false,
        }
    }
}

/// The semantic role of a top-level window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WindowRole {
    #[default]
    Normal,
    Popup,
    Splash,
}

/// Stacking order relative to other application windows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stacking {
    #[default]
    Normal,
    AlwaysOnTop,
}

/// Whether showing a window may take keyboard focus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WindowFocusPolicy {
    #[default]
    Take,
    NoTake,
}

/// The preferred edge for anchoring a transient window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorEdge {
    Below,
    Above,
    LeftOf,
    RightOf,
    Pointer,
}

/// A window's desired screen or widget-relative position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPlacement {
    Screen {
        x: i32,
        y: i32,
    },
    Anchored {
        widget_id: WidgetId,
        edge: AnchorEdge,
        offset: (i32, i32),
    },
}

impl Default for WindowPlacement {
    fn default() -> Self {
        Self::Screen { x: 0, y: 0 }
    }
}

/// The supported v0 window-shape vocabulary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WindowShape {
    #[default]
    Rect,
    Rounded {
        radius: i32,
    },
}

/// A non-blocking window show or hide effect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ShowEffect {
    #[default]
    None,
    Fade {
        duration_ms: u32,
    },
    Slide {
        edge: AnchorEdge,
        duration_ms: u32,
    },
}

/// Options applied to a top-level window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowOptions {
    pub role: WindowRole,
    pub transient_for: Option<WidgetId>,
    pub placement: WindowPlacement,
    pub decorations: bool,
    pub stacking: Stacking,
    pub focus: WindowFocusPolicy,
    pub dismiss_on_focus_loss: bool,
    pub opacity: f32,
    pub shape: WindowShape,
    pub show_effect: ShowEffect,
    pub hide_effect: ShowEffect,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            role: WindowRole::Normal,
            transient_for: None,
            placement: WindowPlacement::default(),
            decorations: true,
            stacking: Stacking::Normal,
            focus: WindowFocusPolicy::Take,
            dismiss_on_focus_loss: false,
            opacity: 1.0,
            shape: WindowShape::Rect,
            show_effect: ShowEffect::None,
            hide_effect: ShowEffect::None,
        }
    }
}

/// Options for creating a secondary/dialog window via [`crate::Ui::create_dialog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogOptions {
    /// Window title.
    pub title: String,
    /// Logical client-area size `(width, height)`.
    pub size: (i32, i32),
    /// Optional minimum logical client-area size `(width, height)`.
    pub min_size: Option<(u32, u32)>,
    /// Whether the dialog should request transient ownership relative to its owner.
    pub modal: bool,
    /// Whether to center the dialog over its owner window when presented.
    pub center_on_owner: bool,
    /// Whether closing the dialog hides it instead of destroying it (reusable dialog).
    pub close_guard: bool,
    /// Whether the dialog window is user-resizable.
    pub resizable: bool,
}

impl Default for DialogOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            size: (480, 320),
            min_size: None,
            modal: false,
            center_on_owner: true,
            close_guard: true,
            resizable: true,
        }
    }
}

/// Why a popup session was dismissed by the user or window system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupDismissReason {
    FocusLost,
    Escape,
    OwnerClosed,
    Replaced,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::GuiError;
    use crate::test_support::MockBackend;
    use crate::test_support::MockWindowEffect;
    use crate::{Backend, Ui, UiEvent, WidgetKind};

    fn full_capabilities() -> WindowCapabilities {
        WindowCapabilities {
            anchored_popups: true,
            popup_focus_dismissal: true,
            transient_ownership: true,
            undecorated: true,
            always_on_top: true,
            uniform_translucency: true,
            shape_rounded: true,
            shape_region: false,
            show_fade: true,
            show_slide: true,
        }
    }

    fn popup_options(owner: WidgetId, anchor: WidgetId) -> WindowOptions {
        WindowOptions {
            role: WindowRole::Popup,
            transient_for: Some(owner),
            placement: WindowPlacement::Anchored {
                widget_id: anchor,
                edge: AnchorEdge::Below,
                offset: (0, 2),
            },
            ..WindowOptions::default()
        }
    }

    fn assert_capability_refusal(
        capabilities: WindowCapabilities,
        options: WindowOptions,
        expected: &str,
    ) {
        let mut backend = MockBackend::default();
        backend.set_window_capabilities(capabilities);
        let mut ui = Ui::new(backend);
        let owner = ui.create(WidgetKind::Window, Some("owner")).unwrap();
        let anchor = ui.create(WidgetKind::Button, Some("anchor")).unwrap();
        let target = ui.create(WidgetKind::Window, Some("target")).unwrap();
        let mut options = options;
        if options.role == WindowRole::Popup {
            options.transient_for = Some(owner);
            options.placement = WindowPlacement::Anchored {
                widget_id: anchor,
                edge: AnchorEdge::Below,
                offset: (0, 0),
            };
        }
        assert_eq!(
            ui.set_window_options(target, options).unwrap_err(),
            GuiError::UnsupportedCapability(expected.to_owned()),
            "expected {expected}"
        );
    }

    #[test]
    fn backend_defaults_to_no_extended_window_capabilities() {
        assert_eq!(WindowCapabilities::default(), WindowCapabilities::none());
        let mut backend = MockBackend::default();
        backend.set_window_capabilities(WindowCapabilities::none());
        assert_eq!(backend.window_capabilities(), WindowCapabilities::none());
    }

    #[test]
    fn window_options_validate_and_round_trip_through_mock() {
        let mut ui = Ui::new(MockBackend::default());
        let owner = ui.create(WidgetKind::Window, Some("owner")).unwrap();
        let anchor = ui.create(WidgetKind::Button, Some("anchor")).unwrap();
        let popup = ui.create(WidgetKind::Window, Some("popup")).unwrap();
        let options = popup_options(owner, anchor);
        ui.set_window_options(popup, options).unwrap();
        assert_eq!(ui.window_options(popup).unwrap(), options);
        assert_eq!(ui.backend().window_options.get(&popup), Some(&options));
        assert!(ui.focus_order().contains(&popup));

        let button = ui.create(WidgetKind::Button, Some("not a window")).unwrap();
        assert_eq!(
            ui.set_window_options(button, WindowOptions::default())
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_window_options")
        );
        assert_eq!(
            ui.window_options(WidgetId(u64::MAX)).unwrap_err(),
            GuiError::WidgetNotFound(u64::MAX)
        );

        let mut invalid = WindowOptions {
            opacity: f32::NAN,
            ..WindowOptions::default()
        };
        assert!(matches!(
            ui.set_window_options(owner, invalid),
            Err(GuiError::Backend(_))
        ));
        invalid.opacity = 1.0;
        invalid.shape = WindowShape::Rounded { radius: 0 };
        assert!(matches!(
            ui.set_window_options(owner, invalid),
            Err(GuiError::Backend(_))
        ));
        invalid.shape = WindowShape::Rect;
        invalid.placement = WindowPlacement::Anchored {
            widget_id: WidgetId(u64::MAX),
            edge: AnchorEdge::Below,
            offset: (0, 0),
        };
        assert_eq!(
            ui.set_window_options(owner, invalid).unwrap_err(),
            GuiError::WidgetNotFound(u64::MAX)
        );

        let nested_owner = ui.create(WidgetKind::Window, Some("nested owner")).unwrap();
        let nested_popup = ui.create(WidgetKind::Window, Some("nested popup")).unwrap();
        let mut nested_options = WindowOptions {
            transient_for: Some(owner),
            ..WindowOptions::default()
        };
        ui.set_window_options(nested_owner, nested_options)
            .expect("a window can own a transient");
        nested_options.transient_for = Some(nested_owner);
        ui.set_window_options(nested_popup, nested_options)
            .expect("a transient can own another transient");
        assert!(matches!(
            ui.set_window_options(
                owner,
                WindowOptions {
                    transient_for: Some(nested_popup),
                    ..WindowOptions::default()
                }
            ),
            Err(GuiError::Backend(_))
        ));
    }

    #[test]
    fn each_extended_window_capability_has_a_typed_refusal() {
        let caps = full_capabilities();
        let mut missing = caps;
        missing.anchored_popups = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                role: WindowRole::Popup,
                ..WindowOptions::default()
            },
            "window_popup",
        );

        let mut missing = caps;
        missing.popup_focus_dismissal = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                role: WindowRole::Popup,
                dismiss_on_focus_loss: true,
                ..WindowOptions::default()
            },
            "window_popup_focus_dismiss",
        );

        let mut missing = caps;
        missing.transient_ownership = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                transient_for: Some(WidgetId(1)),
                ..WindowOptions::default()
            },
            "window_transient",
        );

        let mut missing = caps;
        missing.undecorated = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                decorations: false,
                ..WindowOptions::default()
            },
            "window_undecorated",
        );

        let mut missing = caps;
        missing.always_on_top = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                stacking: Stacking::AlwaysOnTop,
                ..WindowOptions::default()
            },
            "window_always_on_top",
        );

        let mut missing = caps;
        missing.uniform_translucency = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                opacity: 0.5,
                ..WindowOptions::default()
            },
            "window_translucent",
        );

        let mut missing = caps;
        missing.shape_rounded = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                shape: WindowShape::Rounded { radius: 8 },
                ..WindowOptions::default()
            },
            "window_shape_rounded",
        );

        let mut missing = caps;
        missing.show_fade = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                show_effect: ShowEffect::Fade { duration_ms: 100 },
                ..WindowOptions::default()
            },
            "window_show_fade",
        );

        let mut missing = caps;
        missing.show_slide = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                hide_effect: ShowEffect::Slide {
                    edge: AnchorEdge::Below,
                    duration_ms: 100,
                },
                ..WindowOptions::default()
            },
            "window_show_slide",
        );

        let mut missing = caps;
        missing.undecorated = false;
        assert_capability_refusal(
            missing,
            WindowOptions {
                role: WindowRole::Splash,
                decorations: false,
                stacking: Stacking::AlwaysOnTop,
                focus: WindowFocusPolicy::NoTake,
                ..WindowOptions::default()
            },
            "window_splash",
        );
    }

    #[test]
    fn popup_sessions_dismiss_once_and_owner_close_is_ordered() {
        let mut ui = Ui::new(MockBackend::default());
        let owner = ui.create(WidgetKind::Window, Some("owner")).unwrap();
        let anchor = ui.create(WidgetKind::Button, Some("anchor")).unwrap();
        let popup = ui.create(WidgetKind::Window, Some("popup")).unwrap();
        let replacement = ui.create(WidgetKind::Window, Some("replacement")).unwrap();
        let options = popup_options(owner, anchor);
        ui.set_window_options(popup, options).unwrap();
        ui.set_window_options(replacement, options).unwrap();

        ui.show(popup).unwrap();
        assert_eq!(ui.backend().modal_loop_depth(), 0);
        assert!(ui
            .backend_mut()
            .inject_popup_dismissal(popup, PopupDismissReason::FocusLost));
        assert!(!ui
            .backend_mut()
            .inject_popup_dismissal(popup, PopupDismissReason::Escape));
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::PopupDismissed {
                widget_id: popup,
                reason: PopupDismissReason::FocusLost,
            })
        );
        assert!(!ui.is_visible(popup));

        ui.show(popup).unwrap();
        assert!(ui
            .backend_mut()
            .inject_popup_dismissal(popup, PopupDismissReason::Escape));
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::PopupDismissed {
                widget_id: popup,
                reason: PopupDismissReason::Escape,
            })
        );

        ui.show(popup).unwrap();
        ui.show(replacement).unwrap();
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::PopupDismissed {
                widget_id: popup,
                reason: PopupDismissReason::Replaced,
            })
        );
        ui.backend_mut().inject_window_closed(owner);
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::PopupDismissed {
                widget_id: replacement,
                reason: PopupDismissReason::OwnerClosed,
            })
        );
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::WindowClosed { widget_id: owner })
        );
    }

    #[test]
    fn app_hide_remove_and_dismiss_stay_silent() {
        let mut ui = Ui::new(MockBackend::default());
        let owner = ui.create(WidgetKind::Window, Some("owner")).unwrap();
        let anchor = ui.create(WidgetKind::Button, Some("anchor")).unwrap();
        let popup = ui.create(WidgetKind::Window, Some("popup")).unwrap();
        ui.set_window_options(popup, popup_options(owner, anchor))
            .unwrap();

        ui.show(popup).unwrap();
        ui.hide(popup).unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);
        ui.show(popup).unwrap();
        ui.dismiss_popup(popup).unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);
        ui.show(popup).unwrap();
        ui.remove(popup).unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);
        assert!(ui.window_options(popup).is_err());

        let popup = ui.create(WidgetKind::Window, Some("owned popup")).unwrap();
        ui.set_window_options(popup, popup_options(owner, anchor))
            .unwrap();
        ui.show(popup).unwrap();
        ui.hide(owner).unwrap();
        assert!(!ui.is_visible(popup));
        assert_eq!(ui.poll_event().unwrap(), None);
        ui.show(owner).unwrap();
        ui.show(popup).unwrap();
        ui.remove(owner).unwrap();
        assert!(ui.widget(popup).is_none());
        assert_eq!(ui.poll_event().unwrap(), None);
    }

    #[test]
    fn splash_show_is_nonblocking_and_capability_checked_as_a_composite() {
        let mut ui = Ui::new(MockBackend::default());
        let splash = ui.create(WidgetKind::Window, Some("splash")).unwrap();
        ui.set_window_options(
            splash,
            WindowOptions {
                role: WindowRole::Splash,
                decorations: false,
                stacking: Stacking::AlwaysOnTop,
                focus: WindowFocusPolicy::NoTake,
                ..WindowOptions::default()
            },
        )
        .unwrap();
        ui.show(splash).unwrap();
        assert_eq!(ui.backend().modal_loop_depth(), 0);

        let mut capabilities = full_capabilities();
        capabilities.always_on_top = false;
        ui.backend_mut().set_window_capabilities(capabilities);
        assert_eq!(
            ui.set_window_options(
                splash,
                WindowOptions {
                    role: WindowRole::Splash,
                    decorations: false,
                    stacking: Stacking::AlwaysOnTop,
                    focus: WindowFocusPolicy::NoTake,
                    ..WindowOptions::default()
                }
            )
            .unwrap_err(),
            GuiError::UnsupportedCapability("window_splash".to_owned())
        );
    }

    #[test]
    fn show_and_hide_effects_are_recorded_without_blocking() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("effects")).unwrap();
        let options = WindowOptions {
            show_effect: ShowEffect::Fade { duration_ms: 80 },
            hide_effect: ShowEffect::Slide {
                edge: AnchorEdge::Below,
                duration_ms: 120,
            },
            ..WindowOptions::default()
        };
        ui.set_window_options(window, options).unwrap();
        ui.show(window).unwrap();
        ui.hide(window).unwrap();

        assert_eq!(
            ui.backend().window_effects,
            vec![
                MockWindowEffect::Show {
                    widget_id: window,
                    effect: options.show_effect,
                },
                MockWindowEffect::Hide {
                    widget_id: window,
                    effect: options.hide_effect,
                },
            ]
        );
        assert_eq!(ui.backend().modal_loop_depth(), 0);
    }
}
