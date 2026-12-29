//! Scrolling containers (`Ui::set_container_scroll`).
//!
//! The Win32 lane used to accept the scroll request and do nothing, so a
//! container with more rows than fit (the Log Viewer's entry list) had its
//! rows squeezed and overprinted. A scrolling container now keeps its
//! children at their natural size along the scroll axis, owns a native
//! scroll bar sized to the content, and moves the children when the bar or
//! the mouse wheel scrolls.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::UI::WindowsAndMessaging::{
    GetParent, GetScrollInfo, GetWindowLongW, ScrollWindowEx, GWL_STYLE, SB_HORZ, SB_VERT,
    SCROLLBAR_CONSTANTS, SCROLLINFO, SCROLL_WINDOW_FLAGS, SIF_ALL, SIF_PAGE, SIF_POS, SIF_RANGE,
    WS_CHILD, WS_HSCROLL, WS_VSCROLL,
};

pub(crate) const WM_HSCROLL: u32 = 0x0114;
pub(crate) const WM_VSCROLL: u32 = 0x0115;
pub(crate) const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSEHWHEEL: u32 = 0x020E;

/// Walks parent windows starting from `hwnd` to find the nearest enclosing
/// child container with a native scroll bar on the requested axis.
///
/// # Safety
/// `hwnd` must be a live window.
pub(crate) unsafe fn find_scroll_ancestor(hwnd: HWND, vertical: bool) -> Option<HWND> {
    let needed = if vertical { WS_VSCROLL.0 } else { WS_HSCROLL.0 };
    // SAFETY: GetParent and GetWindowLongW are read-only window queries on live HWNDs.
    let mut cur = unsafe { GetParent(hwnd) }.ok()?;
    while !cur.0.is_null() {
        // SAFETY: cur is a live ancestor returned by GetParent.
        let style = unsafe { GetWindowLongW(cur, GWL_STYLE) } as u32;
        if style & WS_CHILD.0 == 0 {
            return None;
        }
        if style & needed != 0 {
            return Some(cur);
        }
        // SAFETY: cur is a live child window.
        cur = match unsafe { GetParent(cur) } {
            Ok(parent) => parent,
            Err(_) => return None,
        };
    }
    None
}

/// Pixels per scroll-bar line step and per wheel notch (three lines).
const LINE_STEP: i32 = 20;

/// Current scroll offset on one axis (0 without a scroll bar).
///
/// # Safety
/// `hwnd` must be a live window.
pub(crate) unsafe fn position(hwnd: HWND, vertical: bool) -> i32 {
    let bar = if vertical { SB_VERT } else { SB_HORZ };
    let mut info = SCROLLINFO {
        cbSize: size_of::<SCROLLINFO>() as u32,
        fMask: SIF_POS,
        ..Default::default()
    };
    // SAFETY: live HWND; local SCROLLINFO sized for the call.
    if unsafe { GetScrollInfo(hwnd, bar, &mut info) }.is_ok() {
        info.nPos
    } else {
        0
    }
}

/// Returns `old_pos` clamped to the valid scroll range for `content` over a `view`-pixel viewport.
#[inline]
pub(crate) fn clamp_offset(old_pos: i32, content: i32, view: i32) -> i32 {
    let view = view.max(1);
    let max_pos = (content - view).max(0);
    old_pos.clamp(0, max_pos)
}

/// Sizes the scroll bar to `content` over a `view`-pixel viewport and
/// returns the clamped offset to lay the children out at.
///
/// # Safety
/// `hwnd` must be a live window.
pub(crate) unsafe fn update_range(hwnd: HWND, vertical: bool, content: i32, view: i32) -> i32 {
    let bar = if vertical { SB_VERT } else { SB_HORZ };
    let view = view.max(1);
    // SAFETY: live HWND; SCROLLINFO is a local.
    unsafe {
        let pos = clamp_offset(position(hwnd, vertical), content, view);
        let info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMin: 0,
            nMax: (content - 1).max(0),
            nPage: view as u32,
            nPos: pos,
            nTrackPos: 0,
        };
        SetScrollInfo(hwnd, bar, &info, true);
        pos
    }
}

/// Handles scroll-bar and wheel input for a scrolling container. Returns
/// `None` for windows that are not scrolling containers and for scroll
/// messages sent by child controls (sliders report through `lparam`).
///
/// # Safety
/// Must be called from the window procedure with that message's arguments.
pub(crate) unsafe fn handle_message(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    if !matches!(
        msg,
        WM_VSCROLL | WM_HSCROLL | WM_MOUSEWHEEL | WM_MOUSEHWHEEL
    ) {
        return None;
    }
    // SAFETY: live HWND from the window procedure.
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    if style & WS_CHILD.0 == 0 {
        return None;
    }
    let vertical = matches!(msg, WM_VSCROLL | WM_MOUSEWHEEL);
    let needed = if vertical { WS_VSCROLL.0 } else { WS_HSCROLL.0 };
    if style & needed == 0 {
        return None;
    }
    if matches!(msg, WM_VSCROLL | WM_HSCROLL) && lparam.0 != 0 {
        return None;
    }
    let bar: SCROLLBAR_CONSTANTS = if vertical { SB_VERT } else { SB_HORZ };
    let mut info = SCROLLINFO {
        cbSize: size_of::<SCROLLINFO>() as u32,
        fMask: SIF_ALL,
        ..Default::default()
    };
    // SAFETY: live HWND; local SCROLLINFO.
    unsafe { GetScrollInfo(hwnd, bar, &mut info) }.ok()?;
    let page = info.nPage as i32;
    let max_pos = (info.nMax - page + 1).max(0);
    let old = info.nPos;
    let new = match msg {
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
            let step = delta * 3 * LINE_STEP / 120;
            if msg == WM_MOUSEWHEEL {
                old - step
            } else {
                old + step
            }
        }
        _ => match (wparam.0 & 0xFFFF) as i32 {
            0 => old - LINE_STEP,    // SB_LINEUP
            1 => old + LINE_STEP,    // SB_LINEDOWN
            2 => old - page,         // SB_PAGEUP
            3 => old + page,         // SB_PAGEDOWN
            4 | 5 => info.nTrackPos, // SB_THUMBPOSITION / SB_THUMBTRACK
            6 => 0,                  // SB_TOP
            7 => max_pos,            // SB_BOTTOM
            _ => old,
        },
    }
    .clamp(0, max_pos);
    if new != old {
        let update = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_POS,
            nPos: new,
            ..Default::default()
        };
        // SAFETY: live HWND; SW_SCROLLCHILDREN moves the child windows by the same delta the layout subtracts on its next pass.
        unsafe {
            SetScrollInfo(hwnd, bar, &update, true);
            let delta = old - new;
            let (dx, dy) = if vertical { (0, delta) } else { (delta, 0) };
            // SW_SCROLLCHILDREN | SW_INVALIDATE | SW_ERASE
            let _ = ScrollWindowEx(
                hwnd,
                dx,
                dy,
                None,
                None,
                None,
                None,
                SCROLL_WINDOW_FLAGS(0x1 | 0x2 | 0x4),
            );
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }
    Some(LRESULT(0))
}
