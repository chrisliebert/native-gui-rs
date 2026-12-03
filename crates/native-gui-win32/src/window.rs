use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateRoundRectRgn, GetMonitorInfoW, MonitorFromRect, SetWindowRgn, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AnimateWindow, GetCursorPos, GetWindowLongPtrW, GetWindowRect, SetLayeredWindowAttributes,
    SetPropW, SetWindowLongPtrW, SetWindowPos, ShowWindow, AW_BLEND, AW_HIDE, GWLP_HWNDPARENT,
    GWL_EXSTYLE, GWL_STYLE, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW, WS_CAPTION,
    WS_EX_LAYERED, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::windowing::{
    AnchorEdge, ShowEffect, Stacking, WindowCapabilities, WindowOptions, WindowPlacement,
    WindowRole, WindowShape,
};
use native_gui_core::WidgetId;

/// Custom Win32 bridged message for popup dismissal events.
pub(crate) const WM_BRIDGED_POPUP_DISMISSED: u32 = 0x8033;

/// Reports extended window capabilities on Win32 (CAP-008, B-1046).
///
/// If `NATIVE_GUI_DISABLE_EXTENDED_WINDOWS=1` is set in the environment, returns `none()`
/// to enable deterministic testing of capability-gating refusal paths.
pub fn window_capabilities() -> WindowCapabilities {
    window_capabilities_for(
        std::env::var("NATIVE_GUI_DISABLE_EXTENDED_WINDOWS").is_ok_and(|val| val == "1"),
    )
}

/// The capability set with the `NATIVE_GUI_DISABLE_EXTENDED_WINDOWS` override
/// passed in, so tests can check the refusal set without changing the
/// process environment under other tests running in parallel.
fn window_capabilities_for(disabled: bool) -> WindowCapabilities {
    if disabled {
        return WindowCapabilities::none();
    }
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
        show_slide: false,
    }
}

/// Applies extended window options to an existing top-level native window (CAP-008, B-1046).
pub fn apply_window_options(
    hwnd: HWND,
    _widget_id: WidgetId,
    options: &WindowOptions,
    owner_hwnd: Option<HWND>,
    anchor_hwnd: Option<HWND>,
) -> GuiResult<()> {
    // SAFETY: The target HWND and associated handles are backend-owned; system calls follow the documented Win32 ABI.
    unsafe {
        // 1. Transient ownership
        if let Some(owner) = owner_hwnd {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner.0 as isize);
        } else if options.transient_for.is_none() {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
        }

        // 2. Decorations / Style mask
        let mut style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let decoration_flags =
            WS_CAPTION.0 | WS_THICKFRAME.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0 | WS_SYSMENU.0;
        if options.decorations {
            style |= decoration_flags;
            style &= !WS_POPUP.0;
        } else {
            style &= !decoration_flags;
            style |= WS_POPUP.0;
        }
        SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE,
        );

        // 3. Stacking order
        let insert_after = if options.stacking == Stacking::AlwaysOnTop {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let _ = SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );

        // 4. Uniform translucency / opacity
        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if options.opacity < 1.0 {
            ex_style |= WS_EX_LAYERED.0;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);
            let alpha = (options.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
            SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA).map_err(|e| {
                GuiError::Backend(format!("SetLayeredWindowAttributes failed: {e}"))
            })?;
        } else if ex_style & WS_EX_LAYERED.0 != 0 {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        }

        // 5. Window shape
        match options.shape {
            WindowShape::Rounded { radius } => {
                let mut rect = RECT::default();
                let _ = GetWindowRect(hwnd, &mut rect);
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;
                let hrgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
                if !hrgn.0.is_null() {
                    let _ = SetWindowRgn(hwnd, Some(hrgn), true);
                }
            }
            WindowShape::Rect => {
                let _ = SetWindowRgn(hwnd, None, true);
            }
        }

        // 6. Placement
        match options.placement {
            WindowPlacement::Screen { x, y } => {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            WindowPlacement::Anchored { edge, offset, .. } => {
                if let Some(anchor) = anchor_hwnd {
                    let (x, y) = calculate_anchored_position(anchor, hwnd, edge, offset);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        x,
                        y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }

        // 7. Popup role and focus dismissal tags
        if options.role == WindowRole::Popup {
            let _ = SetPropW(
                hwnd,
                w!("NATIVE_GUI_POPUP_WINDOW"),
                Some(windows::Win32::Foundation::HANDLE(std::ptr::dangling_mut())),
            );
            if options.dismiss_on_focus_loss {
                let _ = SetPropW(
                    hwnd,
                    w!("NATIVE_GUI_POPUP_DISMISS_FOCUS"),
                    Some(windows::Win32::Foundation::HANDLE(std::ptr::dangling_mut())),
                );
            } else {
                let _ = windows::Win32::UI::WindowsAndMessaging::RemovePropW(
                    hwnd,
                    w!("NATIVE_GUI_POPUP_DISMISS_FOCUS"),
                );
            }
        } else {
            let _ = windows::Win32::UI::WindowsAndMessaging::RemovePropW(
                hwnd,
                w!("NATIVE_GUI_POPUP_WINDOW"),
            );
            let _ = windows::Win32::UI::WindowsAndMessaging::RemovePropW(
                hwnd,
                w!("NATIVE_GUI_POPUP_DISMISS_FOCUS"),
            );
        }
    }

    Ok(())
}

/// Calculates anchored position for a popup relative to an anchor widget.
///
/// Resolves anchor and popup dimensions, flips if preferred edge clips off the work area,
/// and clamps within the monitor's usable work bounds.
///
/// # Safety
///
/// The caller must ensure that `anchor_hwnd` and `popup_hwnd` are valid, live window handles
/// on the current thread and will remain valid for the duration of this call.
pub unsafe fn calculate_anchored_position(
    anchor_hwnd: HWND,
    popup_hwnd: HWND,
    edge: AnchorEdge,
    offset: (i32, i32),
) -> (i32, i32) {
    // SAFETY: Output RECT structures are initialized locally; Win32 geometry queries operate on live handles.
    unsafe {
        let mut anchor_rect = RECT::default();
        let _ = GetWindowRect(anchor_hwnd, &mut anchor_rect);

        let mut popup_rect = RECT::default();
        let _ = GetWindowRect(popup_hwnd, &mut popup_rect);
        let popup_w = (popup_rect.right - popup_rect.left).max(1);
        let popup_h = (popup_rect.bottom - popup_rect.top).max(1);

        let (mut x, mut y) = match edge {
            AnchorEdge::Below => (anchor_rect.left + offset.0, anchor_rect.bottom + offset.1),
            AnchorEdge::Above => (
                anchor_rect.left + offset.0,
                anchor_rect.top - popup_h + offset.1,
            ),
            AnchorEdge::LeftOf => (
                anchor_rect.left - popup_w + offset.0,
                anchor_rect.top + offset.1,
            ),
            AnchorEdge::RightOf => (anchor_rect.right + offset.0, anchor_rect.top + offset.1),
            AnchorEdge::Pointer => {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                (pt.x + offset.0, pt.y + offset.1)
            }
        };

        // Query monitor work area for edge flipping and clamping
        let hmon = MonitorFromRect(&anchor_rect, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let work = mi.rcWork;

            // Flip above if edge is Below and popup overflows bottom
            if edge == AnchorEdge::Below && y + popup_h > work.bottom {
                let flipped_y = anchor_rect.top - popup_h - offset.1;
                if flipped_y >= work.top {
                    y = flipped_y;
                }
            } else if edge == AnchorEdge::Above && y < work.top {
                let flipped_y = anchor_rect.bottom - offset.1;
                if flipped_y + popup_h <= work.bottom {
                    y = flipped_y;
                }
            }

            // Clamp into work area
            if x + popup_w > work.right {
                x = (work.right - popup_w).max(work.left);
            }
            if x < work.left {
                x = work.left;
            }
            if y + popup_h > work.bottom {
                y = (work.bottom - popup_h).max(work.top);
            }
            if y < work.top {
                y = work.top;
            }
        }

        (x, y)
    }
}

/// Applies animated show or hide effect if specified, otherwise standard ShowWindow.
///
/// # Safety
///
/// The caller must ensure that `hwnd` is a valid, live window handle on the current thread
/// and will remain valid for the duration of this call.
pub unsafe fn show_window_with_effect(hwnd: HWND, effect: ShowEffect, show: bool) {
    // SAFETY: Live HWND is used synchronously; animation flags adhere to Win32 AnimateWindow contract.
    unsafe {
        match effect {
            ShowEffect::Fade { duration_ms } => {
                let flags = if show { AW_BLEND } else { AW_BLEND | AW_HIDE };
                let _ = AnimateWindow(hwnd, duration_ms, flags);
            }
            _ => {
                let _ = ShowWindow(hwnd, if show { SW_SHOW } else { SW_HIDE });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Win32Backend;
    use native_gui_core::{Backend, Ui, WidgetKind, WidgetSpec};

    #[test]
    fn test_window_capabilities_reporting_and_refusal_override() {
        let caps = window_capabilities();
        assert!(caps.undecorated);
        assert!(caps.always_on_top);
        assert!(caps.transient_ownership);
        assert!(caps.uniform_translucency);
        assert!(caps.shape_rounded);
        assert!(caps.anchored_popups);
        assert!(caps.popup_focus_dismissal);
        assert!(caps.show_fade);
        assert!(!caps.shape_region);
        assert!(!caps.show_slide);

        // The env override forces typed refusal. Check it through the pure
        // helper: setting the variable here would leak into the other window
        // tests running on parallel threads.
        assert_eq!(window_capabilities_for(true), WindowCapabilities::none());
        assert_eq!(window_capabilities_for(false), caps);
    }

    #[test]
    fn test_win32_backend_window_options_rejection() {
        let mut backend = Win32Backend::new("NativeGuiTestWinOptRej").expect("backend");

        // 1. Unknown widget returns WidgetNotFound
        let unknown_id = WidgetId(8881);
        let opts = WindowOptions::default();
        assert!(matches!(
            backend.set_window_options(unknown_id, &opts),
            Err(GuiError::WidgetNotFound(8881))
        ));

        // 2. Non-window widget returns UnsupportedWidget
        let win_id = WidgetId(8880);
        let win_spec = WidgetSpec::new(win_id, WidgetKind::Window);
        backend
            .create_widget(&win_spec)
            .expect("create parent window");

        let btn_id = WidgetId(8882);
        let mut btn_spec = WidgetSpec::new(btn_id, WidgetKind::Button);
        btn_spec.parent = Some(win_id);
        backend.create_widget(&btn_spec).expect("create button");
        assert!(matches!(
            backend.set_window_options(btn_id, &opts),
            Err(GuiError::UnsupportedWidget("set_window_options"))
        ));
    }

    #[test]
    fn test_win32_backend_window_options_application_and_readback() {
        let mut backend = Win32Backend::new("NativeGuiTestWinOptApp").expect("backend");

        let win_id = WidgetId(8883);
        let win_spec = WidgetSpec::new(win_id, WidgetKind::Window);
        backend.create_widget(&win_spec).expect("create window");

        let opts = WindowOptions {
            decorations: false,
            stacking: Stacking::AlwaysOnTop,
            opacity: 0.85,
            shape: WindowShape::Rounded { radius: 12 },
            ..Default::default()
        };

        backend
            .set_window_options(win_id, &opts)
            .expect("set options");
        let recorded = backend.window_options(win_id).expect("recorded options");
        assert!(!recorded.decorations);
        assert_eq!(recorded.stacking, Stacking::AlwaysOnTop);
        assert_eq!(recorded.opacity, 0.85);
        assert_eq!(recorded.shape, WindowShape::Rounded { radius: 12 });

        // Dismiss popup on window is safe
        assert!(backend.dismiss_popup(win_id).is_ok());
    }

    #[test]
    fn test_win32_backend_transient_popup_lifecycle_and_owner_close() {
        let mut backend = Win32Backend::new("NativeGuiTestWinPopup").expect("backend");

        let owner_id = WidgetId(8884);
        let owner_spec = WidgetSpec::new(owner_id, WidgetKind::Window);
        backend.create_widget(&owner_spec).expect("create owner");

        let popup_id = WidgetId(8885);
        let popup_spec = WidgetSpec::new(popup_id, WidgetKind::Window);
        backend.create_widget(&popup_spec).expect("create popup");

        let popup_opts = WindowOptions {
            role: WindowRole::Popup,
            transient_for: Some(owner_id),
            dismiss_on_focus_loss: true,
            placement: WindowPlacement::Anchored {
                widget_id: owner_id,
                edge: AnchorEdge::Below,
                offset: (0, 4),
            },
            ..Default::default()
        };

        backend
            .set_window_options(popup_id, &popup_opts)
            .expect("set popup options");
        assert!(backend.active_popups.contains(&popup_id));
        assert_eq!(backend.transient_parents.get(&popup_id), Some(&owner_id));

        // Removing owner window closes the transient popup and queues PopupDismissed { OwnerClosed }
        backend.remove(owner_id).expect("remove owner");
        assert!(!backend.active_popups.contains(&popup_id));
        assert_eq!(backend.transient_parents.get(&popup_id), None);

        let event = backend.poll_event().expect("poll").expect("event");
        assert_eq!(
            event,
            native_gui_core::UiEvent::PopupDismissed {
                widget_id: popup_id,
                reason: native_gui_core::PopupDismissReason::OwnerClosed,
            }
        );
    }

    #[test]
    fn test_win32_ui_contract_windowing() {
        let backend = Win32Backend::new("NativeGuiTestUiWin").expect("backend");
        let mut ui = Ui::new(backend);

        let win = ui
            .create(WidgetKind::Window, Some("Window Contract"))
            .expect("create");
        let opts = WindowOptions {
            decorations: false,
            stacking: Stacking::AlwaysOnTop,
            opacity: 0.9,
            ..Default::default()
        };

        ui.set_window_options(win, opts).expect("set options");
        let recorded = ui.window_options(win).expect("get options");
        assert!(!recorded.decorations);
        assert_eq!(recorded.stacking, Stacking::AlwaysOnTop);
        assert_eq!(recorded.opacity, 0.9);

        // Capabilities check through Ui
        let caps = ui.window_capabilities();
        assert!(caps.undecorated);
        assert!(caps.always_on_top);
        assert!(caps.uniform_translucency);
    }
}
