//! Dark-mode painting for the common controls the visual-style engine leaves
//! light: the menu bar, popup menus, push buttons, combo boxes and progress
//! bars.
//!
//! Windows has no documented switch for these. The approach is the one the
//! shell's own dark apps use: `uxtheme.dll` exports `SetPreferredAppMode`
//! (ordinal 135), `AllowDarkModeForWindow` (133) and `FlushMenuThemes` (136)
//! on Windows 10 1903 (build 18362) and later, the `DarkMode_Explorer` /
//! `DarkMode_CFD` theme classes give push buttons and combo boxes dark
//! faces, and the undocumented `WM_UAHDRAWMENU` / `WM_UAHDRAWMENUITEM`
//! messages let the window paint its own menu bar. Every entry point checks
//! the build first and does nothing on older systems, so they keep the light
//! controls they had before.

use std::sync::OnceLock;

use windows::core::{w, PCSTR, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, GetTextExtentPoint32W,
    GetWindowDC, OffsetRect, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor,
    DRAW_TEXT_FORMAT, DT_CENTER, DT_HIDEPREFIX, DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC, HGDIOBJ,
    PS_SOLID, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::{
    BCM_GETIMAGELIST, BUTTON_IMAGELIST, DRAWITEMSTRUCT, NMCUSTOMDRAW, NMHDR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetMenuBarInfo, GetMenuItemInfoW, GetPropW, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, RemovePropW, SendMessageW, SetPropW, BS_DEFPUSHBUTTON,
    BS_TYPEMASK, GWL_STYLE, HMENU, MENUBARINFO, MENUITEMINFOW, MIIM_STRING, OBJID_MENU,
};

/// `WM_UAHDRAWMENU`: the window paints the menu bar background.
pub(crate) const WM_UAHDRAWMENU: u32 = 0x0091;
/// `WM_UAHDRAWMENUITEM`: the window paints one menu bar item.
pub(crate) const WM_UAHDRAWMENUITEM: u32 = 0x0092;

const ODS_SELECTED: u32 = 0x0001;
const ODS_GRAYED: u32 = 0x0002;
const ODS_DISABLED: u32 = 0x0004;
const ODS_HOTLIGHT: u32 = 0x0040;
const ODS_NOACCEL: u32 = 0x0100;

#[repr(C)]
struct UahMenu {
    hmenu: HMENU,
    hdc: HDC,
    flags: u32,
}

#[repr(C)]
struct UahMenuItemMetrics {
    sizes: [u32; 8],
}

#[repr(C)]
struct UahMenuPopupMetrics {
    rgcx: [u32; 4],
    update_max_widths: u32,
}

#[repr(C)]
struct UahMenuItem {
    position: i32,
    metrics: UahMenuItemMetrics,
    popup: UahMenuPopupMetrics,
}

#[repr(C)]
struct UahDrawMenuItem {
    dis: DRAWITEMSTRUCT,
    menu: UahMenu,
    item: UahMenuItem,
}

type SetPreferredAppModeFn = unsafe extern "system" fn(i32) -> i32;
type AllowDarkModeForWindowFn = unsafe extern "system" fn(HWND, i32) -> i32;
type FlushMenuThemesFn = unsafe extern "system" fn();
type SetWindowThemeFn = unsafe extern "system" fn(HWND, PCWSTR, PCWSTR) -> windows::core::HRESULT;

struct UxTheme {
    set_preferred_app_mode: Option<SetPreferredAppModeFn>,
    allow_dark_mode_for_window: Option<AllowDarkModeForWindowFn>,
    flush_menu_themes: Option<FlushMenuThemesFn>,
    set_window_theme: Option<SetWindowThemeFn>,
}

/// Windows build number (`RtlGetVersion`), 0 when unknown.
fn windows_build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        #[repr(C)]
        struct OsVersionInfo {
            size: u32,
            major: u32,
            minor: u32,
            build: u32,
            platform: u32,
            csd: [u16; 128],
        }
        type RtlGetVersionFn = unsafe extern "system" fn(*mut OsVersionInfo) -> i32;
        // SAFETY: ntdll is always loaded; RtlGetVersion writes only the caller-sized local structure.
        unsafe {
            let Ok(ntdll) = LoadLibraryW(w!("ntdll.dll")) else {
                return 0;
            };
            let Some(proc) = GetProcAddress(ntdll, windows::core::s!("RtlGetVersion")) else {
                return 0;
            };
            let get: RtlGetVersionFn = std::mem::transmute(proc);
            let mut info = OsVersionInfo {
                size: size_of::<OsVersionInfo>() as u32,
                major: 0,
                minor: 0,
                build: 0,
                platform: 0,
                csd: [0; 128],
            };
            if get(&mut info) == 0 {
                info.build
            } else {
                0
            }
        }
    })
}

fn uxtheme() -> &'static UxTheme {
    static UX: OnceLock<UxTheme> = OnceLock::new();
    UX.get_or_init(|| {
        // SAFETY: uxtheme.dll is a system library; each export is looked up by name or ordinal and only transmuted to its known signature when the build is new enough for that ordinal to mean that function.
        unsafe {
            let empty = UxTheme {
                set_preferred_app_mode: None,
                allow_dark_mode_for_window: None,
                flush_menu_themes: None,
                set_window_theme: None,
            };
            let Ok(module) = LoadLibraryW(w!("uxtheme.dll")) else {
                return empty;
            };
            let set_window_theme = GetProcAddress(module, windows::core::s!("SetWindowTheme"))
                .map(|proc| std::mem::transmute::<_, SetWindowThemeFn>(proc));
            if windows_build() < 18362 {
                return UxTheme {
                    set_window_theme,
                    ..empty
                };
            }
            let ordinal = |n: usize| GetProcAddress(module, PCSTR(n as *const u8));
            UxTheme {
                set_preferred_app_mode: ordinal(135)
                    .map(|proc| std::mem::transmute::<_, SetPreferredAppModeFn>(proc)),
                allow_dark_mode_for_window: ordinal(133)
                    .map(|proc| std::mem::transmute::<_, AllowDarkModeForWindowFn>(proc)),
                flush_menu_themes: ordinal(136)
                    .map(|proc| std::mem::transmute::<_, FlushMenuThemesFn>(proc)),
                set_window_theme,
            }
        }
    })
}

/// True when this system has the dark-mode exports.
pub(crate) fn supported() -> bool {
    uxtheme().allow_dark_mode_for_window.is_some()
}

unsafe fn set_window_theme(hwnd: HWND, class: PCWSTR) {
    if let Some(set) = uxtheme().set_window_theme {
        // SAFETY: live HWND; `class` is a static wide literal or null.
        unsafe {
            let _ = set(hwnd, class, PCWSTR::null());
        }
    }
}

/// Drops visual styles from one control (`SetWindowTheme(hwnd, "", "")`),
/// so it paints with the classic renderer and honours colour messages.
#[cfg(feature = "widgets-range")]
unsafe fn remove_window_theme(hwnd: HWND) {
    if let Some(set) = uxtheme().set_window_theme {
        // SAFETY: live HWND; static empty wide literals.
        unsafe {
            let _ = set(hwnd, w!(""), w!(""));
        }
    }
}

/// Dark or light scroll bars on a scrolling container.
///
/// # Safety
/// `hwnd` must be a live window.
pub(crate) unsafe fn apply_scrollbars(hwnd: HWND, dark: bool) {
    if !supported() {
        return;
    }
    // SAFETY: live HWND; static theme class strings.
    unsafe {
        allow_dark(hwnd, dark);
        set_window_theme(
            hwnd,
            if dark {
                w!("DarkMode_Explorer")
            } else {
                w!("Explorer")
            },
        );
    }
}

unsafe fn allow_dark(hwnd: HWND, dark: bool) {
    if let Some(allow) = uxtheme().allow_dark_mode_for_window {
        // SAFETY: live HWND; scalar flag.
        unsafe {
            allow(hwnd, i32::from(dark));
        }
    }
}

/// Enables or disables system dark-mode window styling (for scrollbars and
/// common controls) on `hwnd`.
///
/// # Safety
/// `hwnd` must be a live window or child control on the UI thread.
pub(crate) unsafe fn allow_window_dark(hwnd: HWND, dark: bool) {
    if !supported() {
        return;
    }
    // SAFETY: forwarded to `AllowDarkModeForWindow` on a live HWND.
    unsafe {
        allow_dark(hwnd, dark);
    }
}

/// Window-level switch: popup menus follow `dark` (forced, so a dark app
/// theme on a light system still gets dark menus), and the window paints
/// its own menu bar through [`handle_uah_message`].
///
/// # Safety
/// `hwnd` must be a live top-level window owned by this thread.
pub(crate) unsafe fn apply_window(hwnd: HWND, dark: bool) {
    if !supported() {
        return;
    }
    // SAFETY: live HWND on the UI thread; the ordinals were resolved for this build in `uxtheme()`.
    unsafe {
        allow_dark(hwnd, dark);
        if let Some(set_mode) = uxtheme().set_preferred_app_mode {
            // 2 = ForceDark, 0 = Default.
            set_mode(if dark { 2 } else { 0 });
        }
        if let Some(flush) = uxtheme().flush_menu_themes {
            flush();
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::DrawMenuBar(hwnd);
    }
}

/// Dark or light face for a themed push button. On dark themes, push buttons
/// are marked for custom rounded drawing (`NM_CUSTOMDRAW`) instead of leaving
/// ComCtl6 `DarkMode_Explorer`'s stark bright-white rectangular border.
///
/// # Safety
/// `hwnd` must be a live BUTTON control.
pub(crate) unsafe fn apply_button(hwnd: HWND, dark: bool) {
    if !supported() {
        return;
    }
    // SAFETY: live control HWND; style bits and static theme class strings.
    unsafe {
        let button_type = (GetWindowLongW(hwnd, GWL_STYLE) as u32) & (BS_TYPEMASK as u32);
        let is_push = button_type == 0 || button_type == BS_DEFPUSHBUTTON as u32;
        if is_push && dark {
            let _ = SetPropW(
                hwnd,
                w!("NATIVE_GUI_DARK_BTN"),
                Some(HANDLE(std::ptr::dangling_mut::<core::ffi::c_void>())),
            );
        } else {
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DARK_BTN"));
        }
        allow_dark(hwnd, dark);
        set_window_theme(
            hwnd,
            if dark {
                w!("DarkMode_Explorer")
            } else {
                w!("Explorer")
            },
        );
    }
}

/// Paints a push button with 4 px rounded corners, blending outer corners into
/// `parent_bg_brush`, centering optional `BCM_GETIMAGELIST` art + UTF-16 label
/// without including any trailing NUL terminator in text measurements.
///
/// # Safety
/// `hwnd` must be a live button HWND and `hdc` / `parent_bg_brush` valid for
/// the current paint cycle.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn paint_rounded_push_button(
    hwnd: HWND,
    hdc: HDC,
    rect: RECT,
    parent_bg_brush: HBRUSH,
    face: COLORREF,
    border: COLORREF,
    text_color: COLORREF,
) {
    const WM_GETFONT: u32 = 0x0031;
    const ILD_TRANSPARENT: u32 = 0x0001;
    // SAFETY: `hwnd` is a live control owned on the UI thread; GDI objects are restored and deleted before return.
    unsafe {
        let _ = FillRect(hdc, &rect, parent_bg_brush);

        let pen = CreatePen(PS_SOLID, 1, border);
        let fill_brush = CreateSolidBrush(face);
        let old_pen = (!pen.0.is_null()).then(|| SelectObject(hdc, HGDIOBJ(pen.0)));
        let old_brush = (!fill_brush.0.is_null()).then(|| SelectObject(hdc, HGDIOBJ(fill_brush.0)));
        let _ = RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, 8, 8);
        if let Some(prev) = old_brush {
            let _ = SelectObject(hdc, prev);
        }
        if let Some(prev) = old_pen {
            let _ = SelectObject(hdc, prev);
        }
        if !fill_brush.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(fill_brush.0));
        }
        if !pen.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }

        let font = SendMessageW(hwnd, WM_GETFONT, Some(WPARAM(0)), Some(LPARAM(0)));
        let previous_font = if font.0 != 0 {
            SelectObject(hdc, HGDIOBJ(font.0 as *mut core::ffi::c_void))
        } else {
            HGDIOBJ(std::ptr::null_mut())
        };

        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, text_color);

        let char_len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut text_w = vec![0u16; char_len + 1];
        let copied = if char_len > 0 {
            GetWindowTextW(hwnd, &mut text_w).max(0) as usize
        } else {
            0
        };
        let label_len = copied.min(char_len);

        let mut image_list = BUTTON_IMAGELIST::default();
        let has_img_msg = SendMessageW(
            hwnd,
            BCM_GETIMAGELIST,
            Some(WPARAM(0)),
            Some(LPARAM(&mut image_list as *mut BUTTON_IMAGELIST as isize)),
        );
        let mut icon_w = 0i32;
        let mut icon_h = 0i32;
        let has_icon = has_img_msg.0 != 0
            && image_list.himl.0 != 0
            && crate::comctl::image_list_icon_size(image_list.himl, &mut icon_w, &mut icon_h)
            && icon_w > 0
            && icon_h > 0;

        let box_w = rect.right - rect.left;
        let box_h = rect.bottom - rect.top;

        if has_icon && label_len == 0 {
            let icon_x = rect.left + (box_w - icon_w) / 2;
            let icon_y = rect.top + (box_h - icon_h) / 2;
            let _ = crate::comctl::image_list_draw(
                image_list.himl,
                0,
                hdc,
                icon_x,
                icon_y,
                ILD_TRANSPARENT,
            );
        } else if has_icon {
            let mut extent = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &text_w[..label_len], &mut extent);
            let gap = 6i32;
            let total_w = icon_w + gap + extent.cx;
            let start_x = rect.left + ((box_w - total_w) / 2).max(6);
            let icon_y = rect.top + (box_h - icon_h) / 2;
            let _ = crate::comctl::image_list_draw(
                image_list.himl,
                0,
                hdc,
                start_x,
                icon_y,
                ILD_TRANSPARENT,
            );
            let mut text_rect = RECT {
                left: start_x + icon_w + gap,
                top: rect.top,
                right: rect.right - 4,
                bottom: rect.bottom,
            };
            let _ = DrawTextW(
                hdc,
                &mut text_w[..label_len],
                &mut text_rect,
                DRAW_TEXT_FORMAT(
                    windows::Win32::Graphics::Gdi::DT_LEFT.0
                        | DT_VCENTER.0
                        | DT_SINGLELINE.0
                        | DT_HIDEPREFIX.0,
                ),
            );
        } else if label_len > 0 {
            let mut text_rect = rect;
            let _ = DrawTextW(
                hdc,
                &mut text_w[..label_len],
                &mut text_rect,
                DRAW_TEXT_FORMAT(DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0 | DT_HIDEPREFIX.0),
            );
        }

        if !previous_font.0.is_null() {
            let _ = SelectObject(hdc, previous_font);
        }
    }
}

/// Custom-draws dark-mode push buttons marked with `NATIVE_GUI_DARK_BTN` on
/// `NM_CUSTOMDRAW` (`CDDS_PREPAINT`), keeping native `BS_PUSHBUTTON` styles
/// while replacing ComCtl6 `DarkMode_Explorer`'s stark white square border with
/// Windows 11 rounded dark chrome.
///
/// # Safety
/// `header` and `lparam` must point to valid `WM_NOTIFY` / `NMCUSTOMDRAW` data.
pub(crate) unsafe fn handle_button_custom_draw(
    header: &NMHDR,
    lparam: LPARAM,
    parent_bg_brush: HBRUSH,
) -> Option<LRESULT> {
    const NM_CUSTOMDRAW: u32 = (-12i32) as u32;
    const CDDS_PREPAINT: u32 = 0x0000_0001;
    const CDRF_SKIPDEFAULT: isize = 0x04;
    const CDIS_SELECTED: u32 = 0x0001;
    const CDIS_DISABLED: u32 = 0x0004;
    const CDIS_FOCUS: u32 = 0x0010;
    const CDIS_HOT: u32 = 0x0040;
    const WS_DISABLED_BIT: u32 = 0x0800_0000;

    if header.code != NM_CUSTOMDRAW || lparam.0 == 0 {
        return None;
    }
    // SAFETY: `header.hwndFrom` is a live child window; `lparam` is an `NMCUSTOMDRAW` for `NM_CUSTOMDRAW`.
    unsafe {
        if GetPropW(header.hwndFrom, w!("NATIVE_GUI_DARK_BTN"))
            .0
            .is_null()
        {
            return None;
        }
        let draw = &*(lparam.0 as *const NMCUSTOMDRAW);
        if draw.dwDrawStage.0 != CDDS_PREPAINT {
            return None;
        }
        let hwnd = header.hwndFrom;
        let state = draw.uItemState.0;
        let disabled = (state & CDIS_DISABLED) != 0
            || (GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_DISABLED_BIT) != 0;
        let pressed = !disabled && (state & CDIS_SELECTED) != 0;
        let hot = !disabled && !pressed && (state & CDIS_HOT) != 0;
        let focused = !disabled && (state & CDIS_FOCUS) != 0;

        let face = if disabled {
            COLORREF(0x0024_2424)
        } else if pressed {
            COLORREF(0x0027_2727)
        } else if hot {
            COLORREF(0x003D_3D3D)
        } else {
            COLORREF(0x0033_3333)
        };
        let border = if disabled {
            COLORREF(0x0034_3434)
        } else if focused {
            COLORREF(0x00E6_9B4D)
        } else {
            COLORREF(0x004B_4B4B)
        };
        let fg = if disabled {
            COLORREF(0x0080_8080)
        } else {
            COLORREF(0x00F0_F0F0)
        };
        paint_rounded_push_button(hwnd, draw.hdc, draw.rc, parent_bg_brush, face, border, fg);
        Some(LRESULT(CDRF_SKIPDEFAULT))
    }
}

/// Dark or light combo box: the field uses the common-file-dialog dark
/// class and the drop-down list the dark Explorer class.
///
/// # Safety
/// `hwnd` must be a live COMBOBOX control.
#[cfg(feature = "widgets-choice")]
pub(crate) unsafe fn apply_combo(hwnd: HWND, dark: bool) {
    if !supported() {
        return;
    }
    // SAFETY: live control HWND; COMBOBOXINFO is a local sized for the call.
    unsafe {
        allow_dark(hwnd, dark);
        set_window_theme(
            hwnd,
            if dark {
                w!("DarkMode_CFD")
            } else {
                PCWSTR::null()
            },
        );
        let mut info = windows::Win32::UI::Controls::COMBOBOXINFO {
            cbSize: size_of::<windows::Win32::UI::Controls::COMBOBOXINFO>() as u32,
            ..Default::default()
        };
        if windows::Win32::UI::Controls::GetComboBoxInfo(hwnd, &mut info).is_ok()
            && !info.hwndList.0.is_null()
        {
            allow_dark(info.hwndList, dark);
            set_window_theme(
                info.hwndList,
                if dark {
                    w!("DarkMode_Explorer")
                } else {
                    PCWSTR::null()
                },
            );
        }
    }
}

/// Progress bars have no dark visual style. On a dark theme the bar drops
/// visual styles and paints the theme's track and accent colors; on a light
/// theme it goes back to the system style.
///
/// # Safety
/// `hwnd` must be a live progress bar control.
#[cfg(feature = "widgets-range")]
pub(crate) unsafe fn apply_progress(hwnd: HWND, dark: bool, track: COLORREF, bar: COLORREF) {
    const PBM_SETBARCOLOR: u32 = 0x0409;
    const PBM_SETBKCOLOR: u32 = 0x2001;
    // SAFETY: live control HWND; the colour messages take scalar COLORREFs.
    unsafe {
        if dark {
            // An empty class alone keeps the themed (light) renderer; both
            // strings empty switch the bar to classic painting, which uses
            // the colours below.
            remove_window_theme(hwnd);
            let _ = SendMessageW(
                hwnd,
                PBM_SETBKCOLOR,
                Some(WPARAM(0)),
                Some(LPARAM(track.0 as isize)),
            );
            let _ = SendMessageW(
                hwnd,
                PBM_SETBARCOLOR,
                Some(WPARAM(0)),
                Some(LPARAM(bar.0 as isize)),
            );
        } else {
            // CLR_DEFAULT restores the style colours.
            const CLR_DEFAULT: isize = 0xFF00_0000u32 as isize;
            let _ = SendMessageW(
                hwnd,
                PBM_SETBKCOLOR,
                Some(WPARAM(0)),
                Some(LPARAM(CLR_DEFAULT)),
            );
            let _ = SendMessageW(
                hwnd,
                PBM_SETBARCOLOR,
                Some(WPARAM(0)),
                Some(LPARAM(CLR_DEFAULT)),
            );
            set_window_theme(hwnd, PCWSTR::null());
        }
    }
}

fn read_color(hwnd: HWND, name: PCWSTR) -> Option<COLORREF> {
    // SAFETY: live HWND; the prop holds a packed COLORREF + 1 (0 = unset).
    let raw = unsafe { GetPropW(hwnd, name) }.0 as usize;
    (raw != 0).then(|| COLORREF((raw - 1) as u32))
}

/// Stores the menu bar colours on the window; `None` turns the custom menu
/// bar off again.
///
/// # Safety
/// `hwnd` must be a live top-level window.
pub(crate) unsafe fn set_menu_colors(hwnd: HWND, colors: Option<(COLORREF, COLORREF, COLORREF)>) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{RemovePropW, SetPropW};
    // SAFETY: integer-valued props on a live HWND.
    unsafe {
        match colors {
            Some((background, text, hot)) => {
                for (name, color) in [
                    (w!("NATIVE_GUI_MENU_BG"), background),
                    (w!("NATIVE_GUI_MENU_FG"), text),
                    (w!("NATIVE_GUI_MENU_HOT"), hot),
                ] {
                    let _ = SetPropW(
                        hwnd,
                        name,
                        Some(HANDLE((color.0 as usize + 1) as *mut core::ffi::c_void)),
                    );
                }
            }
            None => {
                for name in [
                    w!("NATIVE_GUI_MENU_BG"),
                    w!("NATIVE_GUI_MENU_FG"),
                    w!("NATIVE_GUI_MENU_HOT"),
                ] {
                    let _ = RemovePropW(hwnd, name);
                }
            }
        }
    }
}

/// True when the window paints its own (dark) menu bar.
pub(crate) fn custom_menu_bar(hwnd: HWND) -> bool {
    read_color(hwnd, w!("NATIVE_GUI_MENU_BG")).is_some()
}

unsafe fn fill(hdc: HDC, rect: &RECT, color: COLORREF) {
    // SAFETY: the DC belongs to the current paint; the brush is deleted right after use.
    unsafe {
        let brush = CreateSolidBrush(color);
        if !brush.0.is_null() {
            FillRect(hdc, rect, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
    }
}

/// Menu bar rectangle in window coordinates.
unsafe fn menu_bar_rect(hwnd: HWND) -> Option<RECT> {
    // SAFETY: live HWND; locals sized for the calls.
    unsafe {
        let mut info = MENUBARINFO {
            cbSize: size_of::<MENUBARINFO>() as u32,
            ..Default::default()
        };
        GetMenuBarInfo(hwnd, OBJID_MENU, 0, &mut info).ok()?;
        let mut window = RECT::default();
        GetWindowRect(hwnd, &mut window).ok()?;
        let mut rect = info.rcBar;
        let _ = OffsetRect(&mut rect, -window.left, -window.top);
        Some(rect)
    }
}

/// Paints the menu bar for `WM_UAHDRAWMENU` / `WM_UAHDRAWMENUITEM`.
/// Returns `None` when the window does not paint its own menu bar.
///
/// # Safety
/// Must be called from the window procedure with the message's own
/// `lparam`.
pub(crate) unsafe fn handle_uah_message(hwnd: HWND, msg: u32, lparam: LPARAM) -> Option<LRESULT> {
    let background = read_color(hwnd, w!("NATIVE_GUI_MENU_BG"))?;
    let text = read_color(hwnd, w!("NATIVE_GUI_MENU_FG")).unwrap_or(COLORREF(0x00FF_FFFF));
    let hot = read_color(hwnd, w!("NATIVE_GUI_MENU_HOT")).unwrap_or(background);
    // SAFETY: for these messages lparam points at the documented-by-usage UAH structures, valid for the duration of the call.
    unsafe {
        match msg {
            WM_UAHDRAWMENU => {
                let menu = &*(lparam.0 as *const UahMenu);
                let rect = menu_bar_rect(hwnd)?;
                fill(menu.hdc, &rect, background);
                Some(LRESULT(1))
            }
            WM_UAHDRAWMENUITEM => {
                let item = &*(lparam.0 as *const UahDrawMenuItem);
                let mut buffer = [0u16; 256];
                let mut info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_STRING,
                    dwTypeData: windows::core::PWSTR(buffer.as_mut_ptr()),
                    cch: (buffer.len() - 1) as u32,
                    ..Default::default()
                };
                let _ =
                    GetMenuItemInfoW(item.menu.hmenu, item.item.position as u32, true, &mut info);
                let len = (info.cch as usize).min(buffer.len() - 1);
                let state = item.dis.itemState.0;
                let face = if state & (ODS_HOTLIGHT | ODS_SELECTED) != 0 {
                    hot
                } else {
                    background
                };
                fill(item.menu.hdc, &item.dis.rcItem, face);
                let color = if state & (ODS_GRAYED | ODS_DISABLED) != 0 {
                    COLORREF(0x0080_8080)
                } else {
                    text
                };
                let _ = SetBkMode(item.menu.hdc, TRANSPARENT);
                let _ = SetTextColor(item.menu.hdc, color);
                let mut flags = DT_CENTER | DT_SINGLELINE | DT_VCENTER;
                if state & ODS_NOACCEL != 0 {
                    flags |= DT_HIDEPREFIX;
                }
                let mut rect = item.dis.rcItem;
                let _ = DrawTextW(item.menu.hdc, &mut buffer[..len], &mut rect, flags);
                Some(LRESULT(1))
            }
            _ => None,
        }
    }
}

/// The default non-client paint draws a one-pixel light line between the
/// menu bar and the client area; paint it over in the menu colour.
///
/// # Safety
/// `hwnd` must be a live top-level window; call after the default handler.
pub(crate) unsafe fn paint_menu_bar_bottom_line(hwnd: HWND) {
    let Some(background) = read_color(hwnd, w!("NATIVE_GUI_MENU_BG")) else {
        return;
    };
    // SAFETY: live HWND; the window DC is released before returning.
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(hwnd, &mut client).is_err() {
            return;
        }
        let mut origin = [windows::Win32::Foundation::POINT { x: 0, y: 0 }; 1];
        let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut origin[0]);
        let mut window = RECT::default();
        if GetWindowRect(hwnd, &mut window).is_err() {
            return;
        }
        let left = origin[0].x - window.left;
        let top = origin[0].y - window.top;
        let line = RECT {
            left,
            top: top - 1,
            right: left + client.right,
            bottom: top,
        };
        let hdc = GetWindowDC(Some(hwnd));
        if !hdc.0.is_null() {
            fill(hdc, &line, background);
            let _ = ReleaseDC(Some(hwnd), hdc);
        }
    }
}

/// Subclass id for the list view's header text color hook.
#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
const HEADER_SUBCLASS_ID: usize = 0x4E47_4844;

/// Dark or light column header for a report-mode list view. The themed
/// header stayed white in dark mode, so the list view (the header's
/// parent) answers the header's `NM_CUSTOMDRAW` and paints each column
/// face, its divider and its caption itself.
///
/// # Safety
/// `list` must be a live SysListView32 and `header` its header control.
#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
pub(crate) unsafe fn apply_list_header(
    list: HWND,
    header: HWND,
    dark: bool,
    text: COLORREF,
    face: COLORREF,
    divider: COLORREF,
) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{RemovePropW, SetPropW};
    // SAFETY: live HWNDs on the UI thread; the subclass callback matches the SUBCLASSPROC ABI and stays valid for the process lifetime.
    unsafe {
        if dark {
            for (name, color) in [
                (w!("NATIVE_GUI_HEADER_FG"), text),
                (w!("NATIVE_GUI_HEADER_BG"), face),
                (w!("NATIVE_GUI_HEADER_LINE"), divider),
            ] {
                let _ = SetPropW(list, name, Some(HANDLE((color.0 as usize + 1) as *mut _)));
            }
            let _ = crate::comctl::set_window_subclass(
                list,
                Some(header_paint_subclass),
                HEADER_SUBCLASS_ID,
                0,
            );
        } else {
            for name in [
                w!("NATIVE_GUI_HEADER_FG"),
                w!("NATIVE_GUI_HEADER_BG"),
                w!("NATIVE_GUI_HEADER_LINE"),
            ] {
                let _ = RemovePropW(list, name);
            }
        }
        let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(header), None, true);
    }
}

#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
unsafe extern "system" fn header_paint_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    use windows::Win32::UI::Controls::{HDITEMW, HDI_FORMAT, HDI_TEXT, NMCUSTOMDRAW, NMHDR};
    const WM_NOTIFY: u32 = 0x004E;
    const NM_CUSTOMDRAW: i32 = -12;
    const CDDS_PREPAINT: u32 = 0x0000_0001;
    const CDDS_ITEMPREPAINT: u32 = 0x0001_0001;
    const CDRF_NOTIFYITEMDRAW: isize = 0x20;
    const CDRF_SKIPDEFAULT: isize = 0x04;
    const HDM_GETITEMW: u32 = 0x120B;
    const HDF_RIGHT: i32 = 0x0001;
    const HDF_CENTER: i32 = 0x0002;
    // SAFETY: WM_NOTIFY's lparam is an NMHDR, and an NMCUSTOMDRAW when the code is NM_CUSTOMDRAW; both are borrowed only for this call.
    unsafe {
        if msg == WM_NOTIFY && lparam.0 != 0 {
            let code = (*(lparam.0 as *const NMHDR)).code as i32;
            let fg = read_color(hwnd, w!("NATIVE_GUI_HEADER_FG"));
            let bg = read_color(hwnd, w!("NATIVE_GUI_HEADER_BG"));
            let line = read_color(hwnd, w!("NATIVE_GUI_HEADER_LINE"));
            if let (NM_CUSTOMDRAW, Some(fg), Some(bg), Some(line)) = (code, fg, bg, line) {
                let draw = &*(lparam.0 as *const NMCUSTOMDRAW);
                let from = draw.hdr.hwndFrom;
                let mut name = [0u16; 32];
                let len = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(from, &mut name);
                if String::from_utf16_lossy(&name[..len.max(0) as usize])
                    .eq_ignore_ascii_case("SysHeader32")
                {
                    if draw.dwDrawStage.0 == CDDS_PREPAINT {
                        // The strip right of the last column.
                        let mut client = RECT::default();
                        let _ = GetClientRect(from, &mut client);
                        let brush = CreateSolidBrush(bg);
                        let _ = FillRect(draw.hdc, &client, brush);
                        let _ = DeleteObject(HGDIOBJ(brush.0));
                        return LRESULT(CDRF_NOTIFYITEMDRAW);
                    }
                    if draw.dwDrawStage.0 == CDDS_ITEMPREPAINT {
                        let rect = draw.rc;
                        let brush = CreateSolidBrush(bg);
                        let _ = FillRect(draw.hdc, &rect, brush);
                        let _ = DeleteObject(HGDIOBJ(brush.0));
                        let line_brush = CreateSolidBrush(line);
                        let divider = RECT {
                            left: rect.right - 1,
                            top: rect.top + 4,
                            right: rect.right,
                            bottom: rect.bottom - 4,
                        };
                        let _ = FillRect(draw.hdc, &divider, line_brush);
                        let bottom = RECT {
                            left: rect.left,
                            top: rect.bottom - 1,
                            right: rect.right,
                            bottom: rect.bottom,
                        };
                        let _ = FillRect(draw.hdc, &bottom, line_brush);
                        let _ = DeleteObject(HGDIOBJ(line_brush.0));
                        let mut buffer = [0u16; 260];
                        let mut item = HDITEMW {
                            mask: HDI_TEXT | HDI_FORMAT,
                            pszText: windows::core::PWSTR(buffer.as_mut_ptr()),
                            cchTextMax: buffer.len() as i32,
                            ..Default::default()
                        };
                        let _ = SendMessageW(
                            from,
                            HDM_GETITEMW,
                            Some(WPARAM(draw.dwItemSpec)),
                            Some(LPARAM(&mut item as *mut _ as isize)),
                        );
                        let len = buffer.iter().position(|&c| c == 0).unwrap_or(0);
                        let mut text_rect = RECT {
                            left: rect.left + 6,
                            top: rect.top,
                            right: rect.right - 6,
                            bottom: rect.bottom,
                        };
                        let align = if item.fmt.0 & HDF_CENTER != 0 {
                            DT_CENTER
                        } else if item.fmt.0 & HDF_RIGHT != 0 {
                            windows::Win32::Graphics::Gdi::DT_RIGHT
                        } else {
                            windows::Win32::Graphics::Gdi::DT_LEFT
                        };
                        SetBkMode(draw.hdc, TRANSPARENT);
                        SetTextColor(draw.hdc, fg);
                        let _ = DrawTextW(
                            draw.hdc,
                            &mut buffer[..len],
                            &mut text_rect,
                            align
                                | DT_VCENTER
                                | DT_SINGLELINE
                                | windows::Win32::Graphics::Gdi::DT_END_ELLIPSIS
                                | DT_HIDEPREFIX,
                        );
                        return LRESULT(CDRF_SKIPDEFAULT);
                    }
                }
            }
        }
        crate::comctl::def_subclass_proc(hwnd, msg, wparam, lparam)
    }
}
