#![cfg(all(target_os = "windows", feature = "windows-backend"))]

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::mem::size_of;
use std::path::PathBuf;
use std::ptr::null_mut;

use windows::core::{w, Interface, BSTR, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    GetLastError, COLORREF, DISP_E_MEMBERNOTFOUND, E_INVALIDARG, E_NOTIMPL, HANDLE, HGLOBAL,
    HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, SYSTEMTIME, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleDC, CreateFontIndirectW, CreateFontW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, EndPaint, FillRect, GetDC, GetObjectW, GetStockObject,
    GetTextExtentPoint32W, InvalidateRect, LineTo, MoveToEx, Polygon, Rectangle, ReleaseDC,
    ScreenToClient, SelectObject, SetBkMode, SetStretchBltMode, SetTextColor, StretchBlt, TextOutW,
    BACKGROUND_MODE, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_GUI_FONT,
    DEFAULT_PITCH, FW_NORMAL, HALFTONE, HBRUSH, HBITMAP, HDC, HGDIOBJ, LOGFONTW, NULL_BRUSH,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::Graphics::GdiPlus::{
    GdipCreateBitmapFromFile, GdipCreateHBITMAPFromBitmap, GdipDisposeImage, GdipGetImageHeight,
    GdipGetImageWidth, GdiplusStartup, GdiplusStartupInput, GpBitmap, GpImage,
};
use windows::Win32::System::Com::{
    IDispatch, IDispatch_Impl, ITypeInfo, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::{
    IAccessible, IAccessible_Impl, LresultFromObject, ROLE_SYSTEM_ALERT, ROLE_SYSTEM_CHECKBUTTON,
    ROLE_SYSTEM_COMBOBOX, ROLE_SYSTEM_DIALOG, ROLE_SYSTEM_DROPLIST, ROLE_SYSTEM_GRAPHIC,
    ROLE_SYSTEM_GROUPING, ROLE_SYSTEM_LINK, ROLE_SYSTEM_LIST, ROLE_SYSTEM_OUTLINE,
    ROLE_SYSTEM_PAGETABLIST, ROLE_SYSTEM_PANE, ROLE_SYSTEM_PROGRESSBAR, ROLE_SYSTEM_PUSHBUTTON,
    ROLE_SYSTEM_RADIOBUTTON, ROLE_SYSTEM_SEPARATOR, ROLE_SYSTEM_SLIDER, ROLE_SYSTEM_SPINBUTTON,
    ROLE_SYSTEM_STATICTEXT, ROLE_SYSTEM_TABLE, ROLE_SYSTEM_TEXT, ROLE_SYSTEM_WINDOW,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{
    DATETIMEPICK_CLASSW, DRAWITEMSTRUCT, DTM_GETSYSTEMTIME, DTM_SETSYSTEMTIME, DTN_DATETIMECHANGE,
    DTS_SHORTDATEFORMAT, GDT_VALID, NMHDR, ODT_STATIC, TBM_SETLINESIZE, TBM_SETPOS, TBM_SETRANGE,
    TBS_HORZ, TCIF_TEXT, TCITEMW, TCM_DELETEITEM, TCM_GETCURSEL, TCM_GETITEMCOUNT,
    TCM_GETITEMRECT, TCM_INSERTITEMW, TCM_SETCURSEL, TCN_SELCHANGE, TOOLTIPS_CLASSW,
    TRACKBAR_CLASSW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ACTIVATE, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH,
    TTM_SETTOOLINFOW, TTS_ALWAYSTIP, TTTOOLINFOW, UDM_SETBUDDY, UDM_SETPOS32, UDM_SETRANGE32,
    UDS_ALIGNRIGHT, UDS_ARROWKEYS, UDS_NOTHOUSANDS, UDS_SETBUDDYINT, UPDOWN_CLASSW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetAsyncKeyState, ReleaseCapture, SetCapture,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallWindowProcW, CreateMenu, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, DrawMenuBar, GetClassNameW, GetClientRect, GetMessageW, GetParent, GetPropW,
    GetWindowLongPtrW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    LoadCursorW, MessageBoxW, PeekMessageW, PostMessageW, PostQuitMessage, PostThreadMessageW,
    RegisterClassW, RemovePropW, SendMessageW, SetCursor, SetMenu, SetParent, SetPropW,
    SetWindowLongPtrW,
    SetWindowLongW, SetWindowPos, SetWindowTextW, ShowWindow, TrackPopupMenu, TranslateMessage,
    BM_CLICK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_GROUPBOX, BS_TYPEMASK,
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, ES_AUTOVSCROLL, ES_MULTILINE, ES_NUMBER,
    GWLP_WNDPROC, GWL_STYLE, HMENU, IDC_ARROW, IDC_HAND, IDYES, LBS_NOTIFY, MB_ICONERROR,
    MB_ICONINFORMATION,
    MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO, MF_STRING, MSG, OBJID_CLIENT, PM_NOREMOVE,
    PM_REMOVE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE,
    SW_SHOW, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_DRAWITEM, WM_GETOBJECT, WNDCLASSW, WNDPROC, WS_BORDER, WS_CHILD, WS_HSCROLL,
    WS_OVERLAPPEDWINDOW, WS_POPUP, WS_TABSTOP, WS_CLIPSIBLINGS, WS_VISIBLE, WS_VSCROLL,
};

use crate::access::{AccessibilityState, AccessibleRole};
use crate::error::{GuiError, GuiResult};
use crate::{
    AlertLevel, Backend, CanvasPrimitive, CanvasScene, Color, ContainerDirection, MenuId,
    MenuItemId, UiEvent, VulkanCanvasHandle, WidgetId, WidgetKind, WidgetSpec,
};

const CF_UNICODETEXT_FORMAT: u32 = 13;

/// Spacing applied between auto-stacked siblings by the automatic layout.
const AUTO_LAYOUT_GAP: i32 = 8;

/// Vertical space reserved for a group box caption so that auto-stacked
/// children start below the title band drawn on the frame's top edge.
const GROUPBOX_TITLE_INSET: i32 = 18;

/// Fallback top inset for tab pages while the tab strip has no measurable
/// items yet; `tab_strip_inset` measures the real strip when it can.
const TAB_STRIP_FALLBACK_INSET: i32 = 26;

/// `CBS_DROPDOWNLIST` from the Win32 combo-box style set: a closed selection
/// box with a drop-down arrow. The default `CBS_SIMPLE` style shown by a bare
/// `COMBOBOX` window permanently expands the option list below the control.
const CBS_DROPDOWNLIST: u32 = 0x0003;

/// `CB_SETCURSEL` selects an item without sending `CBN_SELCHANGE`.
const CB_SETCURSEL: u32 = 0x014E;

fn parse_progress_percent(spec: &WidgetSpec) -> i32 {
    let Some(text) = &spec.text else {
        return 0;
    };

    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0;
    }

    if let Some(percent) = trimmed.strip_suffix('%') {
        if let Ok(value) = percent.trim().parse::<f64>() {
            return value.round().clamp(0.0, 100.0) as i32;
        }
        return 0;
    }

    if let Ok(value) = trimmed.parse::<f64>() {
        if value <= 1.0 {
            return (value * 100.0).round().clamp(0.0, 100.0) as i32;
        }
        return value.round().clamp(0.0, 100.0) as i32;
    }

    0
}

fn combo_box_options(spec: &WidgetSpec) -> Vec<String> {
    if let Some(text) = &spec.text {
        let items: Vec<String> = text
            .split('|')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        if !items.is_empty() {
            return items;
        }
    }

    vec![
        "Option 1".to_owned(),
        "Option 2".to_owned(),
        "Option 3".to_owned(),
    ]
}

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Multiline `EDIT` controls model and display line breaks as CRLF: a bare
/// `\n` written through `SetWindowTextW`/`CreateWindowExW` is not treated as
/// a line break, so the whole text collapses onto one line. Normalize
/// app-facing text on the way in; CRLF and lone CR are unified first so a
/// mixed input can never grow `\r\r\n`.
fn to_multiline_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n")
}

/// Converts CRLF back to `\n` for text returned to the app layer.
fn from_multiline_text(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Gives a `LinkLabel` static the GTK link affordance: an underlined variant
/// of the stock GUI font plus the marker property the `WM_CTLCOLORSTATIC`
/// answer uses to paint the label in link blue, and a subclass that shows the
/// hand cursor on hover.
unsafe fn apply_link_style(hwnd: HWND) {
    const WM_SETFONT: u32 = 0x0030;

    let mut logfont = LOGFONTW::default();
    let stock = GetStockObject(DEFAULT_GUI_FONT);
    let copied = GetObjectW(
        HGDIOBJ(stock.0),
        size_of::<LOGFONTW>() as i32,
        Some(&mut logfont as *mut LOGFONTW as *mut core::ffi::c_void),
    );
    if copied > 0 {
        logfont.lfUnderline = 1;
        let font = CreateFontIndirectW(&logfont);
        if !font.0.is_null() {
            SendMessageW(
                hwnd,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
            let _ = SetPropW(hwnd, w!("NGRS_LINK_FONT"), Some(HANDLE(font.0)));
        }
    }

    // The marker carries the window handle itself: `GetPropW` only needs a
    // non-null value to tell link statics apart in `WM_CTLCOLORSTATIC`.
    let _ = SetPropW(hwnd, w!("NGRS_LINK"), Some(HANDLE(hwnd.0)));
    let original = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
    let _ = SetPropW(
        hwnd,
        w!("NGRS_LINK_PROC"),
        Some(HANDLE(original as usize as *mut core::ffi::c_void)),
    );
    SetWindowLongPtrW(
        hwnd,
        GWLP_WNDPROC,
        link_static_proc as *const () as usize as isize,
    );
}

/// Cursor behavior for a `LinkLabel` static: show the hand cursor on hover;
/// every other message passes through to the control's original procedure.
unsafe extern "system" fn link_static_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_SETCURSOR: u32 = 0x0020;
    if msg == WM_SETCURSOR {
        if let Ok(cursor) = LoadCursorW(None, IDC_HAND) {
            let _ = SetCursor(Some(cursor));
        }
        return LRESULT(1);
    }

    let original = GetPropW(hwnd, w!("NGRS_LINK_PROC"));
    if original.0.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let original_fn: WNDPROC = Some(std::mem::transmute::<
        usize,
        unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    >(original.0 as usize));
    CallWindowProcW(original_fn, hwnd, msg, wparam, lparam)
}

/// Measures `text` with the control's current font, for automatic sizing.
unsafe fn measure_text(hwnd: HWND, text: &str) -> Option<(i32, i32)> {
    const WM_GETFONT: u32 = 0x0031;
    let hdc = GetDC(Some(hwnd));
    if hdc.0.is_null() {
        return None;
    }
    let font = SendMessageW(hwnd, WM_GETFONT, Some(WPARAM(0)), Some(LPARAM(0)));
    let previous = if font.0 != 0 {
        SelectObject(hdc, HGDIOBJ(font.0 as *mut core::ffi::c_void))
    } else {
        HGDIOBJ::default()
    };
    let mut size = SIZE::default();
    let wide: Vec<u16> = text.encode_utf16().collect();
    let measured = GetTextExtentPoint32W(hdc, &wide, &mut size);
    if !previous.0.is_null() {
        let _ = SelectObject(hdc, previous);
    }
    let _ = ReleaseDC(Some(hwnd), hdc);
    if measured.as_bool() && size.cx > 0 {
        Some((size.cx, size.cy))
    } else {
        None
    }
}

fn serialize_data_grid_rows(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|row| row.join("\t"))
        .collect::<Vec<String>>()
        .join("\n")
}

const BM_GETCHECK: u32 = 0x00F0;
const BST_UNCHECKED: usize = 0;
const BST_CHECKED: usize = 1;
/// `SS_ETCHEDHORZ`: horizontal etched rule used for separators.
const SS_ETCHEDHORZ: WINDOW_STYLE = WINDOW_STYLE(0x0000_0010);
/// `SS_OWNERDRAW`: image statics paint through the parent's `WM_DRAWITEM`
/// so the bitmap can be scaled to fit instead of being clipped at 1:1.
const SS_OWNERDRAW: WINDOW_STYLE = WINDOW_STYLE(0x0000_000D);
/// `SS_NOTIFY`: static labels with this style send `STN_CLICKED` to their
/// parent, which is how a `LinkLabel` reports activation on Win32.
const SS_NOTIFY: u32 = 0x0100;
const WM_BRIDGED_COMMAND: u32 = 0x8001;
const WM_BRIDGED_TEXT_SUBMIT: u32 = 0x8002;
const WM_BRIDGED_DROP: u32 = 0x8003;
const WM_BRIDGED_GRID_SELECT: u32 = 0x8004;
const WM_BRIDGED_GRID_ACTIVATE: u32 = 0x8005;
const WM_BRIDGED_POINTER_DOWN: u32 = 0x8006;
const WM_BRIDGED_POINTER_MOVE: u32 = 0x8007;
const WM_BRIDGED_POINTER_UP: u32 = 0x8008;
const WM_BRIDGED_KEY_DOWN: u32 = 0x8009;
const WM_BRIDGED_KEY_UP: u32 = 0x800A;
const WM_BRIDGED_GRID_EDIT_FINISHED: u32 = 0x800B;
const WM_BRIDGED_GRID_EDIT_CANCELED: u32 = 0x800C;
const WM_BRIDGED_HSCROLL: u32 = 0x800D;
/// `SysTabControl32` selection change (`TCN_SELCHANGE`), bridged from
/// `window_proc`'s `WM_NOTIFY` handling; wParam carries the tab handle.
const WM_BRIDGED_TAB_SELECT: u32 = 0x800E;
/// Date-picker value change (`DTN_DATETIMECHANGE`), bridged the same way;
/// wParam carries the picker handle.
const WM_BRIDGED_DATE_CHANGE: u32 = 0x800F;
/// Thread message posted by `Backend::wake_handle` when a `UiProxy` queues a
/// background command; `Ui` translates it into an internal drain marker.
const WM_TASK_WAKE: u32 = 0x800D;
const VK_RETURN: usize = 0x0D;

#[derive(Clone, Copy)]
struct NativeWidget {
    hwnd: HWND,
    kind: WidgetKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ShortcutBinding {
    key_code: u16,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

pub struct DataGridState {
    pub model: Box<dyn crate::widgets::DataGridModel>,
    pub frozen_rows: usize,
    pub frozen_cols: usize,
    pub selection: std::collections::HashSet<(usize, usize)>,
    pub active_editor: Option<(usize, usize, windows::Win32::Foundation::HWND)>,
}

pub struct Win32Backend {
    widgets: HashMap<WidgetId, NativeWidget>,
    demo_cube_widgets: HashSet<WidgetId>,
    container_directions: HashMap<WidgetId, ContainerDirection>,
    child_order: HashMap<WidgetId, Vec<WidgetId>>,
    widget_parents: HashMap<WidgetId, WidgetId>,
    explicit_sizes: HashMap<WidgetId, (i32, i32)>,
    explicit_positions: HashMap<WidgetId, (i32, i32)>,
    widget_background_colors: HashMap<WidgetId, Color>,
    alert_levels: HashMap<WidgetId, AlertLevel>,
    widget_values: HashMap<WidgetId, i32>,
    widget_ranges: HashMap<WidgetId, (i32, i32)>,
    widget_steps: HashMap<WidgetId, i32>,
    widget_selected_indices: HashMap<WidgetId, usize>,
    image_sources: HashMap<WidgetId, String>,
    date_values: HashMap<WidgetId, String>,
    link_urls: HashMap<WidgetId, String>,
    link_texts: HashMap<WidgetId, String>,
    tooltips: HashMap<WidgetId, String>,
    tooltip_controls: HashMap<WidgetId, HWND>,
    spin_buddies: HashMap<WidgetId, HWND>,
    tab_pages: HashMap<WidgetId, Vec<WidgetId>>,
    menus: HashMap<MenuId, HMENU>,
    /// Submenus are rendered inside drop-downs, where Windows right-aligns
    /// text after a tab; menu-bar menus must not carry shortcut text.
    popup_menus: HashSet<MenuId>,
    menu_commands: HashMap<u16, (MenuId, MenuItemId)>,
    menu_shortcuts: HashMap<ShortcutBinding, (MenuId, MenuItemId)>,
    context_menus: HashMap<WidgetId, MenuId>,
    row_drag_sources: HashSet<WidgetId>,
    row_drop_targets: HashSet<WidgetId>,
    active_drag: Option<(WidgetId, Vec<usize>)>,
    pending_events: VecDeque<UiEvent>,
    canvas_scenes: HashMap<WidgetId, CanvasScene>,
    next_menu_command: u16,
    hinstance: HINSTANCE,
    class_name: Vec<u16>,
    last_window_hwnd: Option<HWND>,
}

impl Win32Backend {
    pub fn new(class_name: &str) -> GuiResult<Self> {
        unsafe {
            let hinstance = GetModuleHandleW(None).map_err(|e| GuiError::Backend(e.to_string()))?;
            let class_name_w = to_wide(class_name);
            let cursor =
                LoadCursorW(None, IDC_ARROW).map_err(|e| GuiError::Backend(e.to_string()))?;

            let wc = WNDCLASSW {
                hCursor: cursor,
                hInstance: hinstance.into(),
                lpszClassName: PCWSTR(class_name_w.as_ptr()),
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(window_proc),
                hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((5 + 1) as _),
                ..Default::default()
            };

            let atom = RegisterClassW(&wc);
            if atom == 0 {
                let err = GetLastError();
                if err.0 != 1410 {
                    return Err(GuiError::Backend(format!(
                        "RegisterClassW failed: {}",
                        err.0
                    )));
                }
            }

            let grid_class_name_w = to_wide("NgrsDataGrid");
            let grid_wc = WNDCLASSW {
                hCursor: cursor,
                hInstance: hinstance.into(),
                lpszClassName: PCWSTR(grid_class_name_w.as_ptr()),
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(data_grid_window_proc),
                hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((5 + 1) as _),
                ..Default::default()
            };
            let grid_atom = RegisterClassW(&grid_wc);
            if grid_atom == 0 {
                let err = GetLastError();
                if err.0 != 1410 {
                    return Err(GuiError::Backend(format!(
                        "RegisterClassW for NgrsDataGrid failed: {}",
                        err.0
                    )));
                }
            }

            Ok(Self {
                widgets: HashMap::new(),
                demo_cube_widgets: HashSet::new(),
                container_directions: HashMap::new(),
                child_order: HashMap::new(),
                widget_parents: HashMap::new(),
                explicit_sizes: HashMap::new(),
                explicit_positions: HashMap::new(),
                widget_background_colors: HashMap::new(),
                alert_levels: HashMap::new(),
                widget_values: HashMap::new(),
                widget_ranges: HashMap::new(),
                widget_steps: HashMap::new(),
                widget_selected_indices: HashMap::new(),
                image_sources: HashMap::new(),
                date_values: HashMap::new(),
                link_urls: HashMap::new(),
                link_texts: HashMap::new(),
                tooltips: HashMap::new(),
                tooltip_controls: HashMap::new(),
                spin_buddies: HashMap::new(),
                tab_pages: HashMap::new(),
                menus: HashMap::new(),
                popup_menus: HashSet::new(),
                menu_commands: HashMap::new(),
                menu_shortcuts: HashMap::new(),
                context_menus: HashMap::new(),
                row_drag_sources: HashSet::new(),
                row_drop_targets: HashSet::new(),
                active_drag: None,
                pending_events: VecDeque::new(),
                canvas_scenes: HashMap::new(),
                next_menu_command: 1000,
                hinstance: hinstance.into(),
                class_name: class_name_w,
                last_window_hwnd: None,
            })
        }
    }

    #[allow(dead_code)]
    fn default_widget_size(kind: WidgetKind) -> (i32, i32) {
        match kind {
            WidgetKind::Window => (640, 480),
            WidgetKind::Button => (96, 40),
            WidgetKind::RadioButton => (180, 28),
            WidgetKind::Slider => (240, 32),
            WidgetKind::SpinBox => (120, 32),
            WidgetKind::Separator => (240, 8),
            WidgetKind::GroupBox => (280, 180),
            WidgetKind::Tabs => (320, 220),
            WidgetKind::Image => (200, 140),
            WidgetKind::DatePicker => (160, 32),
            WidgetKind::LinkLabel => (220, 28),
            WidgetKind::ListView => (360, 220),
            WidgetKind::TreeView => (360, 220),
            WidgetKind::SplitPane => (360, 240),
            WidgetKind::FileChooserDialog => (220, 36),
            WidgetKind::AlertDialog => (180, 40),
            WidgetKind::Label => (120, 28),
            WidgetKind::TextInput => (240, 32),
            WidgetKind::TextArea => (320, 160),
            WidgetKind::VulkanCanvas => (640, 480),
            WidgetKind::Checkbox => (160, 28),
            WidgetKind::ComboBox => (200, 32),
            WidgetKind::ProgressBar => (240, 24),
            WidgetKind::DataList => (320, 200),
            WidgetKind::DataGrid => (420, 240),
            WidgetKind::Container => (0, 0),
            WidgetKind::Canvas => (640, 480),
        }
    }

    #[allow(dead_code)]
    fn client_size(&self, hwnd: HWND) -> GuiResult<(i32, i32)> {
        unsafe {
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect).map_err(|e| GuiError::Backend(e.to_string()))?;
            Ok((
                (rect.right - rect.left).max(1),
                (rect.bottom - rect.top).max(1),
            ))
        }
    }

    /// Widget kinds that lay out their children automatically.
    fn is_layout_container(kind: WidgetKind) -> bool {
        matches!(
            kind,
            WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
        )
    }

    /// Natural size of a control: the kind's default size, grown to fit the
    /// rendered text for text-bearing controls (label/button/option widths
    /// would otherwise clip at the shared defaults).
    fn leaf_size(&self, widget: &NativeWidget) -> (i32, i32) {
        let (mut width, mut height) = Self::default_widget_size(widget.kind);
        let (pad_x, pad_y) = match widget.kind {
            WidgetKind::Label | WidgetKind::LinkLabel | WidgetKind::AlertDialog => (10, 10),
            WidgetKind::Button | WidgetKind::FileChooserDialog => (30, 18),
            WidgetKind::Checkbox | WidgetKind::RadioButton => (30, 10),
            _ => return (width, height),
        };
        let text = unsafe { window_text(widget.hwnd) };
        if text.is_empty() {
            return (width, height);
        }
        if let Some((text_width, text_height)) = unsafe { measure_text(widget.hwnd, &text) } {
            width = width.max(text_width + pad_x);
            height = height.max(text_height + pad_y);
        }
        (width, height)
    }

    /// Computes (but does not apply) the automatic layout of `parent_id`'s
    /// children. Explicit `set_size` wins; an explicit `set_position` other
    /// than the container origin anchors a child in place; everything else
    /// stacks along the container direction. Returns the placements and the
    /// resulting content size.
    fn layout_plan(
        &self,
        parent_id: WidgetId,
    ) -> GuiResult<(Vec<(WidgetId, (i32, i32, i32, i32))>, (i32, i32))> {
        let children = self
            .child_order
            .get(&parent_id)
            .cloned()
            .unwrap_or_default();
        let direction = self
            .container_directions
            .get(&parent_id)
            .copied()
            .unwrap_or(ContainerDirection::Vertical);

        let mut cursor_x = 0;
        // Group boxes draw their caption on the frame's top edge; start the
        // children below that band so nothing overlaps the title.
        let mut cursor_y = if self
            .widgets
            .get(&parent_id)
            .is_some_and(|widget| widget.kind == WidgetKind::GroupBox)
        {
            GROUPBOX_TITLE_INSET
        } else {
            0
        };
        let mut content_width = 0;
        let mut content_height = 0;
        let mut placements = Vec::with_capacity(children.len());

        for child_id in children {
            let Some(_) = self.widgets.get(&child_id) else {
                continue;
            };
            let (width, height) = self.preferred_size(child_id)?;
            let anchored = self
                .explicit_positions
                .get(&child_id)
                .copied()
                .filter(|&(x, y)| x != 0 || y != 0);
            let (x, y) = match anchored {
                Some(position) => position,
                None => (cursor_x, cursor_y),
            };
            placements.push((child_id, (x, y, width, height)));
            content_width = content_width.max(x + width);
            content_height = content_height.max(y + height);
            if anchored.is_none() {
                match direction {
                    ContainerDirection::Vertical => cursor_y = y + height + AUTO_LAYOUT_GAP,
                    ContainerDirection::Horizontal => cursor_x = x + width + AUTO_LAYOUT_GAP,
                }
            }
        }

        Ok((placements, (content_width, content_height)))
    }

    /// Size a widget occupies in automatic layout: an explicit `set_size`
    /// wins; containers size to their laid-out content; other widgets use
    /// their natural size. Non-positive explicit sizes are "no preference"
    /// (GTK parity): `Ui::compute_layout` emits `0x0` for nodes taffy cannot
    /// measure, which must not collapse the native window.
    fn preferred_size(&self, widget_id: WidgetId) -> GuiResult<(i32, i32)> {
        if let Some((width, height)) = self.explicit_sizes.get(&widget_id).copied() {
            if width > 0 && height > 0 {
                return Ok((width, height));
            }
        }

        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if !Self::is_layout_container(widget.kind) {
            return Ok(self.leaf_size(widget));
        }

        let (placements, (content_width, content_height)) = self.layout_plan(widget_id)?;
        if placements.is_empty() {
            return Ok((0, 0));
        }

        Ok((content_width.max(1), content_height.max(1)))
    }

    /// Applies automatic layout to `parent_id` and all nested containers:
    /// stacks auto-positioned children along the container direction, applies
    /// content sizing to auto-sized containers, and leaves explicitly sized or
    /// anchored children untouched.
    fn reflow_children(&mut self, parent_id: WidgetId) -> GuiResult<()> {
        let Some(parent_kind) = self.widgets.get(&parent_id).map(|widget| widget.kind) else {
            return Err(GuiError::WidgetNotFound(parent_id.0));
        };

        let (placements, (content_width, content_height)) = self.layout_plan(parent_id)?;

        for (child_id, (x, y, width, height)) in &placements {
            let Some(child) = self.widgets.get(child_id) else {
                continue;
            };
            unsafe {
                let _ = SetWindowPos(
                    child.hwnd,
                    Some(HWND(null_mut())),
                    *x,
                    *y,
                    (*width).max(1),
                    (*height).max(1),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }

        // Content-size the container itself when the app never gave it a
        // positive size; top-level windows keep their own size.
        if Self::is_layout_container(parent_kind)
            && content_width > 0
            && content_height > 0
            && !self
                .explicit_sizes
                .get(&parent_id)
                .is_some_and(|&(width, height)| width > 0 && height > 0)
        {
            if let Some(parent) = self.widgets.get(&parent_id) {
                unsafe {
                    let _ = SetWindowPos(
                        parent.hwnd,
                        Some(HWND(null_mut())),
                        0,
                        0,
                        content_width,
                        content_height,
                        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }

        // Nested containers need their own children laid out inside the size
        // they were just given.
        for (child_id, _) in &placements {
            let nested_container = self
                .widgets
                .get(child_id)
                .is_some_and(|widget| Self::is_layout_container(widget.kind));
            if nested_container {
                self.reflow_children(*child_id)?;
            }
        }

        Ok(())
    }

    /// Re-runs automatic layout from the top-level ancestor of `widget_id`
    /// (covers `add_child`, `show`, explicit overrides, and native resizes).
    fn reflow_from(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let mut root = widget_id;
        while let Some(parent) = self.widget_parents.get(&root).copied() {
            root = parent;
        }
        if self.widgets.contains_key(&root) {
            self.reflow_children(root)?;
        }
        Ok(())
    }

    pub fn run_message_loop() -> GuiResult<()> {
        unsafe {
            let mut msg = MSG::default();
            loop {
                let result = GetMessageW(&mut msg, Some(HWND(null_mut())), 0, 0).0;
                if result == -1 {
                    return Err(GuiError::Backend("GetMessageW failed".to_owned()));
                }
                if result == 0 {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_COMMAND: u32 = 0x0111;
    const WM_HSCROLL: u32 = 0x0114;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_RBUTTONDOWN: u32 = 0x0204;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_MBUTTONDOWN: u32 = 0x0207;
    const WM_MBUTTONUP: u32 = 0x0208;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_KEYUP: u32 = 0x0101;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const WM_DESTROY: u32 = 0x0002;
    const WM_PAINT: u32 = 0x000F;
    const WM_CTLCOLORBTN: u32 = 0x0135;
    const WM_CTLCOLORDLG: u32 = 0x0136;
    const WM_CTLCOLOREDIT: u32 = 0x0133;
    const WM_CTLCOLORLISTBOX: u32 = 0x0134;
    const WM_CTLCOLORSCROLLBAR: u32 = 0x0137;
    const WM_CTLCOLORSTATIC: u32 = 0x0138;
    const WM_NOTIFY: u32 = 0x004E;

    if msg == WM_GETOBJECT && lparam.0 as i32 == OBJID_CLIENT.0 {
        if let Some(snapshot) = read_a11y_snapshot(hwnd) {
            let accessible: IAccessible = NgrsAccessible::from_snapshot(snapshot, hwnd).into();
            return LresultFromObject(&IAccessible::IID, wparam, &accessible);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    if msg == WM_COMMAND {
        let parent = GetParent(hwnd).unwrap_or(HWND(null_mut()));
        if !parent.0.is_null() {
            SendMessageW(parent, msg, Some(wparam), Some(lparam));
            return LRESULT(0);
        }

        let _ = PostMessageW(Some(hwnd), WM_BRIDGED_COMMAND, wparam, lparam);
        return LRESULT(0);
    }

    if msg == WM_NOTIFY {
        // A tab control reports selection changes to its parent window;
        // bridge the tab handle so the pump emits `SelectionChanged`.
        let header = &*(lparam.0 as *const NMHDR);
        if header.code == TCN_SELCHANGE {
            let _ = PostMessageW(
                Some(hwnd),
                WM_BRIDGED_TAB_SELECT,
                WPARAM(header.hwndFrom.0 as usize),
                LPARAM(0),
            );
            return LRESULT(0);
        }
        if header.code == DTN_DATETIMECHANGE {
            let _ = PostMessageW(
                Some(hwnd),
                WM_BRIDGED_DATE_CHANGE,
                WPARAM(header.hwndFrom.0 as usize),
                LPARAM(0),
            );
            return LRESULT(0);
        }
    }

    if matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        let _ = SetCapture(hwnd);
        let button = match msg {
            WM_RBUTTONDOWN => 2,
            WM_MBUTTONDOWN => 3,
            _ => 1,
        };
        let _ = PostMessageW(Some(hwnd), WM_BRIDGED_POINTER_DOWN, WPARAM(button), lparam);
        return LRESULT(0);
    }

    if msg == WM_MOUSEMOVE {
        let _ = PostMessageW(Some(hwnd), WM_BRIDGED_POINTER_MOVE, wparam, lparam);
        return LRESULT(0);
    }

    if matches!(msg, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP) {
        let button = match msg {
            WM_RBUTTONUP => 2,
            WM_MBUTTONUP => 3,
            _ => 1,
        };
        let _ = ReleaseCapture();
        let _ = PostMessageW(Some(hwnd), WM_BRIDGED_POINTER_UP, WPARAM(button), lparam);
        return LRESULT(0);
    }

    if msg == WM_KEYDOWN || msg == WM_KEYUP {
        let bridge = if msg == WM_KEYDOWN {
            WM_BRIDGED_KEY_DOWN
        } else {
            WM_BRIDGED_KEY_UP
        };
        let _ = PostMessageW(Some(hwnd), bridge, wparam, lparam);
        return LRESULT(0);
    }

    if msg == WM_CONTEXTMENU {
        // Pop up the menu attached via `attach_context_menu`. The chosen
        // command is bridged through WM_BRIDGED_COMMAND so the backend maps
        // it to `UiEvent::MenuItemSelected` like any other menu selection.
        let prop = GetPropW(hwnd, w!("NGRS_CONTEXT_MENU"));
        if !prop.0.is_null() {
            let menu = HMENU(prop.0);
            let x = ((lparam.0 as u32) & 0xFFFF) as i32;
            let y = ((lparam.0 as u32) >> 16) as i32;
            let command = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
                x,
                y,
                None,
                hwnd,
                None,
            );
            if command.0 != 0 {
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_COMMAND,
                    WPARAM(command.0 as usize),
                    LPARAM(0),
                );
            }
            return LRESULT(0);
        }
    }

    if msg == WM_HSCROLL {
        // Trackbar input arrives as WM_HSCROLL at the parent; bridge it so
        // the backend turns it into `UiEvent::ValueChanged`. Standard
        // scrollbar messages (lParam null) keep their default handling.
        let child = HWND(lparam.0 as *mut _);
        if !child.0.is_null() {
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_HSCROLL, wparam, lparam);
            return LRESULT(0);
        }
    }

    if msg == WM_CTLCOLORBTN
        || msg == WM_CTLCOLORDLG
        || msg == WM_CTLCOLOREDIT
        || msg == WM_CTLCOLORLISTBOX
        || msg == WM_CTLCOLORSCROLLBAR
        || msg == WM_CTLCOLORSTATIC
    {
        // The child control about to paint is in lParam; answer with its
        // background brush when `set_background_color` attached one.
        let child = HWND(lparam.0 as *mut _);
        let prop = GetPropW(child, w!("NGRS_BG_BRUSH"));
        if !prop.0.is_null() {
            return LRESULT(prop.0 as isize);
        }

        // Option controls and static text ask their parent how to fill their
        // label background. With no explicit color attached, keep it
        // transparent so text, indicators, and frames blend with whatever
        // surface the application painted behind them (theme-aware).
        if msg == WM_CTLCOLORSTATIC {
            // `LinkLabel` statics mark themselves so their text paints in
            // the standard link blue instead of the system text color.
            let link = GetPropW(child, w!("NGRS_LINK"));
            if !link.0.is_null() {
                let hdc = HDC(wparam.0 as *mut _);
                let _ = SetTextColor(hdc, COLORREF(0x00CC6600));
            }
        }
        if msg == WM_CTLCOLORBTN || msg == WM_CTLCOLORSTATIC {
            let mut class_name = [0u16; 16];
            let class_len = GetClassNameW(child, &mut class_name).max(0);
            let class_name = String::from_utf16_lossy(&class_name[..class_len as usize]);
            let transparent_background = if class_name.eq_ignore_ascii_case("static") {
                true
            } else if class_name.eq_ignore_ascii_case("button") {
                let button_type =
                    (GetWindowLongW(child, GWL_STYLE) as u32) & (BS_TYPEMASK as u32);
                button_type == BS_AUTOCHECKBOX as u32
                    || button_type == BS_AUTORADIOBUTTON as u32
                    || button_type == BS_GROUPBOX as u32
            } else {
                false
            };
            if transparent_background {
                let hdc = HDC(wparam.0 as *mut _);
                let _ = SetBkMode(hdc, TRANSPARENT);
                return LRESULT(GetStockObject(NULL_BRUSH).0 as isize);
            }
        }
    }

    if msg == WM_LBUTTONUP {
        // Bridge the release to the backend: if a row drag is in progress
        // this becomes a `UiEvent::Dropped` hit-tested against the widget
        // under the pointer; otherwise it is ignored.
        let x = (lparam.0 as u32) & 0xFFFF;
        let y = ((lparam.0 as u32) >> 16) & 0xFFFF;
        let _ = PostMessageW(
            Some(hwnd),
            WM_BRIDGED_DROP,
            WPARAM((x | (y << 16)) as usize),
            LPARAM(hwnd.0 as isize),
        );
        return LRESULT(0);
    }

    if msg == WM_DRAWITEM {
        // Owner-drawn image statics paint here so the decoded bitmap fits
        // the control instead of being clipped at its natural size.
        let item = &*(lparam.0 as *const DRAWITEMSTRUCT);
        if item.CtlType == ODT_STATIC {
            paint_image_asset(item.hDC, item.hwndItem, &item.rcItem);
            return LRESULT(1);
        }
    }

    if msg == WM_PAINT {
        // Canvas widgets replay their stored scene; only scenes applied
        // through `set_canvas_scene` attach this property.
        let prop = GetPropW(hwnd, w!("NGRS_CANVAS_SCENE"));
        if !prop.0.is_null() {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_canvas_scene(hdc, &*(prop.0 as *const CanvasScene));
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
    }

    if msg == WM_DESTROY {
        // Release the background brush attached by `set_background_color`.
        let prop = GetPropW(hwnd, w!("NGRS_BG_BRUSH"));
        if !prop.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(prop.0));
        }
        // Release the canvas scene attached by `set_canvas_scene`.
        let scene_prop = GetPropW(hwnd, w!("NGRS_CANVAS_SCENE"));
        if !scene_prop.0.is_null() {
            drop(Box::from_raw(scene_prop.0 as *mut CanvasScene));
        }
        // Release the accessibility snapshot attached by `create_widget`.
        drop_a11y_snapshot(hwnd);
        if GetParent(hwnd).unwrap_or(HWND(null_mut())).0.is_null() {
            PostQuitMessage(0);
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Accessibility snapshot served by `WM_GETOBJECT` for the widget kinds whose
/// window class belongs to this backend (`Window`, `Container`, `SplitPane`,
/// `Canvas`, `DataGrid`). Standard controls keep the system-provided
/// accessible object; metadata overrides on them return a typed capability
/// error until B-209 lands.
#[derive(Clone)]
struct A11ySnapshot {
    name: Option<String>,
    description: Option<String>,
    role: AccessibleRole,
    state: AccessibilityState,
    default_action: Option<&'static str>,
}

/// Widget kinds whose window class is registered by this backend, so
/// `WM_GETOBJECT` reaches `window_proc` / `data_grid_window_proc`.
fn serves_accessibility(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Window
            | WidgetKind::Container
            | WidgetKind::SplitPane
            | WidgetKind::Canvas
            | WidgetKind::DataGrid
    )
}

fn default_action_for(role: AccessibleRole) -> Option<&'static str> {
    role.default_actions().first().map(|action| action.as_str())
}

fn a11y_snapshot_for_spec(spec: &WidgetSpec) -> A11ySnapshot {
    A11ySnapshot {
        name: spec.accessibility.name.clone(),
        description: spec.accessibility.description.clone(),
        role: spec.accessibility.role,
        state: AccessibilityState::of(spec),
        default_action: default_action_for(spec.accessibility.role),
    }
}

fn fallback_snapshot(kind: WidgetKind) -> A11ySnapshot {
    let role = AccessibleRole::for_kind(kind);
    A11ySnapshot {
        name: None,
        description: None,
        role,
        state: AccessibilityState {
            enabled: true,
            checked: None,
            selected: false,
        },
        default_action: default_action_for(role),
    }
}

/// Replaces the accessibility snapshot stored on `hwnd`.
unsafe fn write_a11y_snapshot(hwnd: HWND, snapshot: A11ySnapshot) {
    drop_a11y_snapshot(hwnd);
    let boxed = Box::into_raw(Box::new(snapshot));
    let _ = SetPropW(hwnd, w!("NGRS_A11Y"), Some(HANDLE(boxed as *mut _)));
}

/// Releases the accessibility snapshot stored on `hwnd`.
unsafe fn drop_a11y_snapshot(hwnd: HWND) {
    let prop = GetPropW(hwnd, w!("NGRS_A11Y"));
    if !prop.0.is_null() {
        drop(Box::from_raw(prop.0 as *mut A11ySnapshot));
        let _ = RemovePropW(hwnd, w!("NGRS_A11Y"));
    }
}

/// Clones the accessibility snapshot stored on `hwnd`, when present.
unsafe fn read_a11y_snapshot(hwnd: HWND) -> Option<A11ySnapshot> {
    let prop = GetPropW(hwnd, w!("NGRS_A11Y"));
    if prop.0.is_null() {
        None
    } else {
        Some((*(prop.0 as *const A11ySnapshot)).clone())
    }
}

/// Read-modify-write helper: reuses the existing snapshot, or seeds a default
/// one when the property is missing.
unsafe fn update_a11y_snapshot(
    hwnd: HWND,
    kind: WidgetKind,
    update: impl FnOnce(&mut A11ySnapshot),
) {
    let mut snapshot = read_a11y_snapshot(hwnd).unwrap_or_else(|| fallback_snapshot(kind));
    update(&mut snapshot);
    write_a11y_snapshot(hwnd, snapshot);
}

/// MSAA state bits served by `get_accState`. windows-rs 0.62 only generates
/// `STATE_SYSTEM_NORMAL` and `STATE_SYSTEM_HASPOPUP`; these are the documented
/// `STATE_SYSTEM_*` values.
const STATE_SYSTEM_UNAVAILABLE: i32 = 0x0000_0001;
const STATE_SYSTEM_SELECTED: i32 = 0x0000_0002;
const STATE_SYSTEM_CHECKED: i32 = 0x0000_0010;
const STATE_SYSTEM_FOCUSABLE: i32 = 0x0010_0000;

fn msaa_state(state: &AccessibilityState) -> i32 {
    let mut flags = 0;
    if state.enabled {
        flags |= STATE_SYSTEM_FOCUSABLE;
    } else {
        flags |= STATE_SYSTEM_UNAVAILABLE;
    }
    if state.checked == Some(true) {
        flags |= STATE_SYSTEM_CHECKED;
    }
    if state.selected {
        flags |= STATE_SYSTEM_SELECTED;
    }
    flags
}

fn msaa_role(role: AccessibleRole) -> i32 {
    use AccessibleRole as Role;
    let value = match role {
        Role::Window => ROLE_SYSTEM_WINDOW,
        Role::Container | Role::SplitPane => ROLE_SYSTEM_PANE,
        Role::Dialog => ROLE_SYSTEM_DIALOG,
        Role::Alert => ROLE_SYSTEM_ALERT,
        Role::Label => ROLE_SYSTEM_STATICTEXT,
        Role::Button => ROLE_SYSTEM_PUSHBUTTON,
        Role::CheckBox => ROLE_SYSTEM_CHECKBUTTON,
        Role::RadioButton => ROLE_SYSTEM_RADIOBUTTON,
        Role::Slider => ROLE_SYSTEM_SLIDER,
        Role::SpinBox => ROLE_SYSTEM_SPINBUTTON,
        Role::ProgressBar => ROLE_SYSTEM_PROGRESSBAR,
        Role::Separator => ROLE_SYSTEM_SEPARATOR,
        Role::Group => ROLE_SYSTEM_GROUPING,
        Role::TabList => ROLE_SYSTEM_PAGETABLIST,
        Role::Image | Role::Canvas => ROLE_SYSTEM_GRAPHIC,
        Role::DatePicker => ROLE_SYSTEM_DROPLIST,
        Role::Link => ROLE_SYSTEM_LINK,
        Role::TextInput | Role::TextArea => ROLE_SYSTEM_TEXT,
        Role::ComboBox => ROLE_SYSTEM_COMBOBOX,
        Role::List => ROLE_SYSTEM_LIST,
        Role::Tree => ROLE_SYSTEM_OUTLINE,
        Role::Table => ROLE_SYSTEM_TABLE,
    };
    value as i32
}

fn variant_i4(value: i32) -> VARIANT {
    let mut variant = VARIANT::default();
    unsafe {
        (*variant.Anonymous.Anonymous).vt = VT_I4;
        (*variant.Anonymous.Anonymous).Anonymous.lVal = value;
    }
    variant
}

fn variant_i4_value(variant: &VARIANT) -> Option<i32> {
    unsafe {
        if variant.Anonymous.Anonymous.vt == VT_I4 {
            Some(variant.Anonymous.Anonymous.Anonymous.lVal)
        } else {
            None
        }
    }
}

fn no_impl() -> windows::core::Error {
    windows::core::Error::from_hresult(E_NOTIMPL)
}

fn invalid_arg() -> windows::core::Error {
    windows::core::Error::from_hresult(E_INVALIDARG)
}

fn member_not_found() -> windows::core::Error {
    windows::core::Error::from_hresult(DISP_E_MEMBERNOTFOUND)
}

/// Minimal MSAA object served by `WM_GETOBJECT`.
///
/// `accChildCount` is intentionally 0: the shared model describes per-widget
/// metadata, not a tree, and every backend-owned window is queried through its
/// own HWND. Name/description/role/state/default action plus location and
/// hit-testing are answered from the snapshot; the remaining navigation
/// members return `E_NOTIMPL` so clients fall back to default behavior.
#[windows::core::implement(IAccessible)]
struct NgrsAccessible {
    snapshot: A11ySnapshot,
    hwnd: isize,
}

impl NgrsAccessible {
    fn from_snapshot(snapshot: A11ySnapshot, hwnd: HWND) -> Self {
        Self {
            snapshot,
            hwnd: hwnd.0 as isize,
        }
    }

    fn handle(&self) -> HWND {
        HWND(self.hwnd as *mut core::ffi::c_void)
    }

    fn window_text(&self) -> Option<String> {
        unsafe {
            let len = GetWindowTextLengthW(self.handle());
            if len <= 0 {
                return None;
            }
            let mut buffer = vec![0u16; len as usize + 1];
            let copied = GetWindowTextW(self.handle(), &mut buffer);
            if copied <= 0 {
                None
            } else {
                Some(String::from_utf16_lossy(&buffer[..copied as usize]))
            }
        }
    }

    /// `CHILDID_SELF` (0); non-integer variants are treated as self for
    /// compatibility with clients that pass `VT_EMPTY`.
    fn is_self(&self, varchild: &VARIANT) -> bool {
        !matches!(variant_i4_value(varchild), Some(child) if child != 0)
    }

    fn window_rect(&self) -> windows::core::Result<RECT> {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(self.handle(), &mut rect)? };
        Ok(rect)
    }
}

#[allow(non_snake_case)]
impl IAccessible_Impl for NgrsAccessible_Impl {
    fn accParent(&self) -> windows::core::Result<IDispatch> {
        Err(no_impl())
    }

    fn accChildCount(&self) -> windows::core::Result<i32> {
        Ok(0)
    }

    fn get_accChild(&self, _varchild: &VARIANT) -> windows::core::Result<IDispatch> {
        Err(invalid_arg())
    }

    fn get_accName(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        if let Some(name) = &self.snapshot.name {
            return Ok(BSTR::from(name.as_str()));
        }
        self.window_text()
            .map(|value| BSTR::from(value.as_str()))
            .ok_or_else(member_not_found)
    }

    fn get_accValue(&self, _varchild: &VARIANT) -> windows::core::Result<BSTR> {
        Err(member_not_found())
    }

    fn get_accDescription(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        self.snapshot
            .description
            .as_deref()
            .map(BSTR::from)
            .ok_or_else(member_not_found)
    }

    fn get_accRole(&self, varchild: &VARIANT) -> windows::core::Result<VARIANT> {
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        Ok(variant_i4(msaa_role(self.snapshot.role)))
    }

    fn get_accState(&self, varchild: &VARIANT) -> windows::core::Result<VARIANT> {
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        Ok(variant_i4(msaa_state(&self.snapshot.state)))
    }

    fn get_accHelp(&self, _varchild: &VARIANT) -> windows::core::Result<BSTR> {
        Err(member_not_found())
    }

    fn get_accHelpTopic(
        &self,
        _pszhelpfile: *mut BSTR,
        _varchild: &VARIANT,
    ) -> windows::core::Result<i32> {
        Err(member_not_found())
    }

    fn get_accKeyboardShortcut(&self, _varchild: &VARIANT) -> windows::core::Result<BSTR> {
        Err(member_not_found())
    }

    fn accFocus(&self) -> windows::core::Result<VARIANT> {
        Ok(VARIANT::default())
    }

    fn accSelection(&self) -> windows::core::Result<VARIANT> {
        Ok(VARIANT::default())
    }

    fn get_accDefaultAction(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        self.snapshot
            .default_action
            .map(BSTR::from)
            .ok_or_else(member_not_found)
    }

    fn accSelect(&self, _flagsselect: i32, _varchild: &VARIANT) -> windows::core::Result<()> {
        Err(no_impl())
    }

    fn accLocation(
        &self,
        pxleft: *mut i32,
        pytop: *mut i32,
        pcxwidth: *mut i32,
        pcyheight: *mut i32,
        varchild: &VARIANT,
    ) -> windows::core::Result<()> {
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        let rect = self.window_rect()?;
        unsafe {
            if !pxleft.is_null() {
                *pxleft = rect.left;
            }
            if !pytop.is_null() {
                *pytop = rect.top;
            }
            if !pcxwidth.is_null() {
                *pcxwidth = rect.right - rect.left;
            }
            if !pcyheight.is_null() {
                *pcyheight = rect.bottom - rect.top;
            }
        }
        Ok(())
    }

    fn accNavigate(&self, _navdir: i32, _varstart: &VARIANT) -> windows::core::Result<VARIANT> {
        Err(no_impl())
    }

    fn accHitTest(&self, xleft: i32, ytop: i32) -> windows::core::Result<VARIANT> {
        let rect = self.window_rect()?;
        if xleft >= rect.left && xleft < rect.right && ytop >= rect.top && ytop < rect.bottom {
            Ok(variant_i4(0))
        } else {
            Ok(VARIANT::default())
        }
    }

    fn accDoDefaultAction(&self, _varchild: &VARIANT) -> windows::core::Result<()> {
        Err(no_impl())
    }

    fn put_accName(&self, _varchild: &VARIANT, _szname: &BSTR) -> windows::core::Result<()> {
        Err(no_impl())
    }

    fn put_accValue(&self, _varchild: &VARIANT, _szvalue: &BSTR) -> windows::core::Result<()> {
        Err(no_impl())
    }
}

#[allow(non_snake_case)]
impl IDispatch_Impl for NgrsAccessible_Impl {
    fn GetTypeInfoCount(&self) -> windows::core::Result<u32> {
        Ok(0)
    }

    fn GetTypeInfo(&self, _itinfo: u32, _lcid: u32) -> windows::core::Result<ITypeInfo> {
        Err(no_impl())
    }

    fn GetIDsOfNames(
        &self,
        _riid: *const windows::core::GUID,
        _rgsznames: *const PCWSTR,
        _cnames: u32,
        _lcid: u32,
        _rgdispid: *mut i32,
    ) -> windows::core::Result<()> {
        Err(no_impl())
    }

    fn Invoke(
        &self,
        _dispidmember: i32,
        _riid: *const windows::core::GUID,
        _lcid: u32,
        _wflags: DISPATCH_FLAGS,
        _pdispparams: *const DISPPARAMS,
        _pvarresult: *mut VARIANT,
        _pexcepinfo: *mut EXCEPINFO,
        _puargerr: *mut u32,
    ) -> windows::core::Result<()> {
        Err(no_impl())
    }
}

impl Backend for Win32Backend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        let display_text = spec.text.clone().unwrap_or_default();
        let text_owned = if spec.kind == WidgetKind::TextArea {
            to_multiline_text(&display_text)
        } else {
            display_text
        };
        let text_w = to_wide(&text_owned);

        unsafe {
            let (class_ptr, style, parent, x, y, width, height) = match spec.kind {
                WidgetKind::Window => (
                    PCWSTR(self.class_name.as_ptr()),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    HWND(null_mut()),
                    spec.position.map(|value| value.0).unwrap_or(CW_USEDEFAULT),
                    spec.position.map(|value| value.1).unwrap_or(CW_USEDEFAULT),
                    640,
                    480,
                ),
                WidgetKind::Container => (
                    PCWSTR(self.class_name.as_ptr()),
                    WS_CHILD
                        | WS_VISIBLE
                        | if spec.container_scroll_vertical {
                            WS_VSCROLL
                        } else {
                            windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(0)
                        }
                        | if spec.container_scroll_horizontal {
                            WS_HSCROLL
                        } else {
                            windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(0)
                        },
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::GroupBox => (
                    w!("BUTTON"),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::SplitPane => (
                    PCWSTR(self.class_name.as_ptr()),
                    WS_CHILD | WS_VISIBLE,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Label => (
                    w!("STATIC"),
                    WS_CHILD | WS_VISIBLE,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Button => {
                    let (button_width, button_height) = spec.size.unwrap_or((96, 40));
                    (
                        w!("BUTTON"),
                        WS_CHILD | WS_VISIBLE,
                        self.parent_hwnd(spec.parent)?,
                        spec.position.map(|value| value.0).unwrap_or(0),
                        spec.position.map(|value| value.1).unwrap_or(0),
                        button_width,
                        button_height,
                    )
                }
                WidgetKind::RadioButton => (
                    w!("BUTTON"),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTORADIOBUTTON as u32),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Slider => (
                    TRACKBAR_CLASSW,
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(TBS_HORZ),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::SpinBox => (
                    w!("EDIT"),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_CLIPSIBLINGS
                        | WINDOW_STYLE(ES_NUMBER as u32),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Separator => (
                    w!("STATIC"),
                    WS_CHILD | WS_VISIBLE | SS_ETCHEDHORZ,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Tabs => (
                    w!("SysTabControl32"),
                    WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_TABSTOP,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Image => (
                    w!("STATIC"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | SS_OWNERDRAW,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::DatePicker => (
                    DATETIMEPICK_CLASSW,
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(DTS_SHORTDATEFORMAT),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::LinkLabel => (
                    w!("STATIC"),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(SS_NOTIFY),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::ListView => (
                    w!("LISTBOX"),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_VSCROLL
                        | WINDOW_STYLE(LBS_NOTIFY as u32),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::TreeView => (
                    w!("LISTBOX"),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_VSCROLL
                        | WINDOW_STYLE(LBS_NOTIFY as u32),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::FileChooserDialog => {
                    let (button_width, button_height) = spec.size.unwrap_or((220, 36));
                    (
                        w!("BUTTON"),
                        WS_CHILD | WS_VISIBLE,
                        self.parent_hwnd(spec.parent)?,
                        spec.position.map(|value| value.0).unwrap_or(0),
                        spec.position.map(|value| value.1).unwrap_or(0),
                        button_width,
                        button_height,
                    )
                }
                WidgetKind::AlertDialog => {
                    let (button_width, button_height) = spec.size.unwrap_or((180, 40));
                    (
                        w!("BUTTON"),
                        WS_CHILD | WS_VISIBLE,
                        self.parent_hwnd(spec.parent)?,
                        spec.position.map(|value| value.0).unwrap_or(0),
                        spec.position.map(|value| value.1).unwrap_or(0),
                        button_width,
                        button_height,
                    )
                }
                WidgetKind::TextInput => (
                    w!("EDIT"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::TextArea => (
                    w!("EDIT"),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_VSCROLL
                        | WINDOW_STYLE(ES_MULTILINE as u32)
                        | WINDOW_STYLE(ES_AUTOVSCROLL as u32),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::VulkanCanvas => (
                    w!("STATIC"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Checkbox => (
                    w!("BUTTON"),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::ComboBox => (
                    w!("COMBOBOX"),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_VSCROLL
                        | WS_TABSTOP
                        | WINDOW_STYLE(CBS_DROPDOWNLIST),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::ProgressBar => (
                    w!("msctls_progress32"),
                    WS_CHILD | WS_VISIBLE,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::DataList => (
                    w!("LISTBOX"),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_VSCROLL
                        | WINDOW_STYLE(LBS_NOTIFY as u32),
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::DataGrid => (
                    w!("NgrsDataGrid"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | WS_VSCROLL | WS_HSCROLL,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Canvas => (
                    PCWSTR(self.class_name.as_ptr()),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
            };

            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_ptr,
                PCWSTR(text_w.as_ptr()),
                style,
                x,
                y,
                width,
                height,
                Some(parent),
                Some(HMENU(null_mut())),
                Some(self.hinstance),
                None,
            )
            .map_err(|e| GuiError::Backend(e.to_string()))?;

            if hwnd.0.is_null() {
                return Err(GuiError::Backend("CreateWindowExW failed".to_owned()));
            }

            if spec.kind == WidgetKind::Window {
                self.last_window_hwnd = Some(hwnd);
            }
            if spec.kind == WidgetKind::LinkLabel {
                apply_link_style(hwnd);
            }

            self.widgets.insert(
                spec.id,
                NativeWidget {
                    hwnd,
                    kind: spec.kind,
                },
            );

            if serves_accessibility(spec.kind) {
                write_a11y_snapshot(hwnd, a11y_snapshot_for_spec(spec));
            }

            if spec.kind == WidgetKind::Container {
                self.container_directions.insert(
                    spec.id,
                    spec.container_direction
                        .unwrap_or(ContainerDirection::Vertical),
                );
            }

            if matches!(spec.kind, WidgetKind::GroupBox | WidgetKind::SplitPane) {
                self.container_directions.insert(
                    spec.id,
                    spec.container_direction
                        .unwrap_or(ContainerDirection::Vertical),
                );
            }

            if spec.kind == WidgetKind::ComboBox {
                populate_combo_box(hwnd, spec);
            }

            if spec.kind == WidgetKind::ProgressBar {
                set_progress_bar_value(hwnd, spec);
            }

            if spec.kind == WidgetKind::DatePicker {
                // Seed the native control from the declarative value; a
                // malformed value leaves the picker at today's date rather
                // than failing the whole creation (GTK's entry shows
                // whatever it is given).
                if let Some(value) = &spec.date_value {
                    let _ = apply_iso_date(hwnd, value);
                }
            }

            if spec.kind == WidgetKind::Image {
                // Decode eagerly so the first paint has the raster. Like GTK,
                // a broken declarative path does not fail widget creation;
                // `set_image_source` reports it with a typed error.
                if let Some(source) = &spec.image_source {
                    let _ = apply_image_source(hwnd, source);
                }
            }

            if spec.kind == WidgetKind::SpinBox {
                if let Some(buddy) = create_spin_buddy(hwnd, parent, self.hinstance) {
                    self.spin_buddies.insert(spec.id, buddy);
                }
            }

            // Mirror the GTK backend: apply the declarative range/step/value
            // to the native control at creation time.
            if matches!(spec.kind, WidgetKind::Slider | WidgetKind::SpinBox) {
                let (min, max) = spec.range.unwrap_or((0, 100));
                let step = spec.step.unwrap_or(1).max(1);
                let value = spec.value.unwrap_or(min);
                let _ = self.set_range(spec.id, min, max);
                let _ = self.set_step(spec.id, step);
                let _ = self.set_value(spec.id, value);
            }

            if spec.kind == WidgetKind::Canvas {
                // Seed from a declarative spec so the first paint already has
                // the scene; `set_canvas_scene` handles later replacements.
                if let Some(scene) = &spec.canvas_scene {
                    if !scene
                        .primitives
                        .iter()
                        .any(|primitive| matches!(primitive, CanvasPrimitive::Image { .. }))
                    {
                        let boxed = Box::into_raw(Box::new(scene.clone()));
                        let _ =
                            SetPropW(hwnd, w!("NGRS_CANVAS_SCENE"), Some(HANDLE(boxed as *mut _)));
                    }
                }
            }

            if spec.kind == WidgetKind::DataList {
                set_data_list_items(hwnd, &spec.data_list_items);
            }

            if spec.kind == WidgetKind::TextInput {
                install_text_input_subclass(hwnd);
            }

            if spec.kind == WidgetKind::ListView {
                set_data_list_items(hwnd, &spec.data_list_items);
            }

            if spec.kind == WidgetKind::DataGrid && !spec.data_grid_rows.is_empty() {
                // Legacy rows support is now mapped to setting a SimpleDataGridModel
                let model = Box::new(crate::widgets::SimpleDataGridModel {
                    rows: spec.data_grid_rows.clone(),
                });
                self.set_data_grid_model(spec.id, model)?;
            }

            if spec.kind == WidgetKind::TreeView {
                set_data_list_items(hwnd, &tree_rows(spec));
            }

            if let Some(color) = spec.background_color {
                self.set_background_color(spec.id, color)?;
            }

            if spec.kind == WidgetKind::AlertDialog {
                self.alert_levels
                    .insert(spec.id, spec.alert_level.unwrap_or(AlertLevel::Info));
            }

            if let Some(value) = spec.value {
                self.widget_values.insert(spec.id, value);
            }
            if let Some(range) = spec.range {
                self.widget_ranges.insert(spec.id, range);
            }
            if let Some(step) = spec.step {
                self.widget_steps.insert(spec.id, step);
            }
            if let Some(selected_index) = spec.selected_index {
                self.widget_selected_indices.insert(spec.id, selected_index);
            }
            if let Some(source) = &spec.image_source {
                self.image_sources.insert(spec.id, source.clone());
            }
            if let Some(date_value) = &spec.date_value {
                self.date_values.insert(spec.id, date_value.clone());
            }
            if let Some(link_url) = &spec.link_url {
                self.link_urls.insert(spec.id, link_url.clone());
            }
            if spec.kind == WidgetKind::LinkLabel {
                self.link_texts
                    .insert(spec.id, spec.text.clone().unwrap_or_default());
            }
        }

        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        unsafe {
            let handle = CreateMenu().map_err(|e| GuiError::Backend(e.to_string()))?;
            if handle.0.is_null() {
                return Err(GuiError::Backend("CreateMenu failed".to_owned()));
            }
            self.menus.insert(menu_id, handle);
        }
        Ok(())
    }

    fn add_submenu(&mut self, parent_id: MenuId, submenu_id: MenuId, text: &str) -> GuiResult<()> {
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, MF_POPUP};
            let parent_handle = self.menus.get(&parent_id).copied().ok_or_else(|| {
                GuiError::Backend(format!("Parent menu not found: {}", parent_id.0))
            })?;

            let submenu_handle = CreatePopupMenu().map_err(|e| GuiError::Backend(e.to_string()))?;
            if submenu_handle.0.is_null() {
                return Err(GuiError::Backend("CreatePopupMenu failed".to_owned()));
            }

            let text_w = to_wide(text);
            AppendMenuW(
                parent_handle,
                MF_POPUP,
                submenu_handle.0 as usize,
                PCWSTR(text_w.as_ptr()),
            )
            .map_err(|e| GuiError::Backend(e.to_string()))?;

            self.menus.insert(submenu_id, submenu_handle);
            // Submenu items are rendered inside a drop-down, where Windows
            // right-aligns text after a tab character.
            self.popup_menus.insert(submenu_id);
        }
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(menu) = self.menus.get(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        let command_id = self.next_menu_command;
        self.next_menu_command = self.next_menu_command.saturating_add(1);

        // Windows right-aligns the text after a tab inside drop-down menus
        // but concatenates it in menu-bar captions, where shortcuts are not
        // conventionally shown (GTK registers them as app accelerators and
        // never renders them). Only popup items carry the tab separator.
        let display_text = match shortcut {
            Some(value) if self.popup_menus.contains(&menu_id) => format!("{text}\t{value}"),
            _ => text.to_owned(),
        };
        let text_w = to_wide(&display_text);
        unsafe {
            AppendMenuW(
                *menu,
                MF_STRING,
                command_id as usize,
                PCWSTR(text_w.as_ptr()),
            )
            .map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        self.menu_commands.insert(command_id, (menu_id, item_id));
        if let Some(value) = shortcut {
            let Some(binding) = parse_shortcut_binding(value) else {
                return Err(GuiError::Backend(format!(
                    "Invalid shortcut format: {value}"
                )));
            };
            self.menu_shortcuts.insert(binding, (menu_id, item_id));
        }
        Ok(())
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(window) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        let Some(menu) = self.menus.get(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        unsafe {
            SetMenu(window.hwnd, Some(*menu)).map_err(|e| GuiError::Backend(e.to_string()))?;
            DrawMenuBar(window.hwnd).map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let Some(menu) = self.menus.get(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        // Store the menu handle as a window prop so the shared `window_proc`
        // can pop it up on WM_CONTEXTMENU without global state.
        unsafe {
            let _ = SetPropW(widget.hwnd, w!("NGRS_CONTEXT_MENU"), Some(HANDLE(menu.0)));
        }
        self.context_menus.insert(widget_id, menu_id);
        Ok(())
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        // MessageBoxW is modal and returns the button that was pressed; the
        // response is queued and surfaced through `poll_event`/`wait_event`.
        let parent = self.last_window_hwnd.unwrap_or(HWND(null_mut()));
        let title_w = to_wide(title);
        let message_w = to_wide(message);
        let result = unsafe {
            MessageBoxW(
                Some(parent),
                PCWSTR(message_w.as_ptr()),
                PCWSTR(title_w.as_ptr()),
                MB_YESNO | MB_ICONQUESTION,
            )
        };
        let confirmed = result == IDYES;
        self.pending_events
            .push_back(UiEvent::DialogResponse { token, confirmed });
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let text = match widget.kind {
            WidgetKind::TextArea => to_multiline_text(text),
            WidgetKind::LinkLabel => {
                // Keep the plain label so an unconfigured link still reports
                // something when activated.
                self.link_texts.insert(widget_id, text.to_owned());
                text.to_owned()
            }
            _ => text.to_owned(),
        };
        let text_w = to_wide(&text);
        unsafe {
            SetWindowTextW(widget.hwnd, PCWSTR(text_w.as_ptr()))
                .map_err(|e| GuiError::Backend(e.to_string()))?;
        }
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(widget.kind, WidgetKind::Checkbox | WidgetKind::RadioButton) {
            return Err(GuiError::UnsupportedWidget("set_checked"));
        }

        unsafe {
            let state = if checked { BST_CHECKED } else { BST_UNCHECKED };
            SendMessageW(
                widget.hwnd,
                BM_SETCHECK,
                Some(WPARAM(state)),
                Some(LPARAM(0)),
            );
        }
        Ok(())
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            widget.kind,
            WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::ProgressBar
        ) {
            return Err(GuiError::UnsupportedWidget("set_value"));
        }

        self.widget_values.insert(widget_id, value);
        match widget.kind {
            WidgetKind::ProgressBar => unsafe {
                const PBM_SETPOS: u32 = 0x0402;
                SendMessageW(
                    widget.hwnd,
                    PBM_SETPOS,
                    Some(WPARAM(value.max(0) as usize)),
                    Some(LPARAM(0)),
                );
            },
            WidgetKind::Slider => unsafe {
                // wParam is the redraw flag.
                SendMessageW(
                    widget.hwnd,
                    TBM_SETPOS,
                    Some(WPARAM(1)),
                    Some(LPARAM(value as isize)),
                );
            },
            _ => {
                let value_w = to_wide(&value.to_string());
                unsafe {
                    SetWindowTextW(widget.hwnd, PCWSTR(value_w.as_ptr()))
                        .map_err(|e| GuiError::Backend(e.to_string()))?;
                }
                // Keep the stepper's position in sync so its arrows continue
                // from the programmatic value.
                if let Some(buddy) = self.spin_buddies.get(&widget_id).copied() {
                    unsafe {
                        SendMessageW(
                            buddy,
                            UDM_SETPOS32,
                            Some(WPARAM(0)),
                            Some(LPARAM(value as isize)),
                        );
                    }
                }
            }
        }

        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(widget.kind, WidgetKind::Slider | WidgetKind::SpinBox) {
            return Err(GuiError::UnsupportedWidget("set_range"));
        }

        self.widget_ranges.insert(widget_id, (min, max));
        match widget.kind {
            WidgetKind::Slider => unsafe {
                // The trackbar range message carries MAKELONG(min, max).
                SendMessageW(
                    widget.hwnd,
                    TBM_SETRANGE,
                    Some(WPARAM(1)),
                    Some(LPARAM(makelong(min, max))),
                );
            },
            _ => {
                if let Some(buddy) = self.spin_buddies.get(&widget_id).copied() {
                    unsafe {
                        SendMessageW(
                            buddy,
                            UDM_SETRANGE32,
                            Some(WPARAM(0)),
                            Some(LPARAM(makelong(min, max))),
                        );
                    }
                }
            }
        }
        Ok(())
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(widget.kind, WidgetKind::Slider | WidgetKind::SpinBox) {
            return Err(GuiError::UnsupportedWidget("set_step"));
        }

        self.widget_steps.insert(widget_id, step);
        if widget.kind == WidgetKind::Slider {
            unsafe {
                // Keyboard arrow step for the trackbar; the up-down buddy
                // keeps the stored step (its acceleration table is not a
                // plain increment).
                SendMessageW(
                    widget.hwnd,
                    TBM_SETLINESIZE,
                    Some(WPARAM(1)),
                    Some(LPARAM(step as isize)),
                );
            }
        }
        Ok(())
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            widget.kind,
            WidgetKind::Tabs | WidgetKind::ComboBox | WidgetKind::DataList | WidgetKind::ListView
        ) {
            return Err(GuiError::UnsupportedWidget("set_selected_index"));
        }

        self.widget_selected_indices.insert(widget_id, index);
        if matches!(widget.kind, WidgetKind::DataList | WidgetKind::ListView) {
            const LB_SETCURSEL: u32 = 0x0186;
            unsafe {
                SendMessageW(
                    widget.hwnd,
                    LB_SETCURSEL,
                    Some(WPARAM(index)),
                    Some(LPARAM(0)),
                );
            }
        }
        if widget.kind == WidgetKind::ComboBox {
            unsafe {
                SendMessageW(widget.hwnd, CB_SETCURSEL, Some(WPARAM(index)), Some(LPARAM(0)));
            }
        }
        if widget.kind == WidgetKind::Tabs {
            let tabs_hwnd = widget.hwnd;
            unsafe {
                SendMessageW(tabs_hwnd, TCM_SETCURSEL, Some(WPARAM(index)), Some(LPARAM(0)));
            }
            // Keep page visibility and geometry in sync with the strip.
            self.apply_tab_selection(widget_id, index);
            let _ = self.layout_tab_pages(widget_id);
        }
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            widget.kind,
            WidgetKind::DataList | WidgetKind::ListView | WidgetKind::TreeView
        ) {
            return Err(GuiError::UnsupportedWidget("set_selected_indices"));
        }

        unsafe {
            const LBS_MULTIPLESEL: u32 = 0x0008;
            const LB_SETSEL: u32 = 0x0185;

            let style = GetWindowLongW(widget.hwnd, GWL_STYLE) as u32;
            if style & LBS_MULTIPLESEL == 0 {
                SetWindowLongPtrW(widget.hwnd, GWL_STYLE, (style | LBS_MULTIPLESEL) as isize);
            }

            // Clear the current selection, then apply the requested set.
            SendMessageW(widget.hwnd, LB_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            for index in indices {
                SendMessageW(
                    widget.hwnd,
                    LB_SETSEL,
                    Some(WPARAM(1)),
                    Some(LPARAM(*index as isize)),
                );
            }
        }
        Ok(())
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            widget.kind,
            WidgetKind::DataList | WidgetKind::ListView | WidgetKind::TreeView
        ) {
            return Err(GuiError::UnsupportedWidget("set_row_drag"));
        }

        if source {
            self.row_drag_sources.insert(widget_id);
        } else {
            self.row_drag_sources.remove(&widget_id);
        }
        if target {
            self.row_drop_targets.insert(widget_id);
        } else {
            self.row_drop_targets.remove(&widget_id);
        }
        Ok(())
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // Non-positive dimensions mean "no preference" (GTK parity: a zero
        // `set_size_request` is not a size). `Ui::compute_layout` emits `0x0`
        // for nodes taffy cannot measure, which must not collapse the native
        // window; those widgets fall back to automatic layout instead.
        if width <= 0 && height <= 0 {
            return Ok(());
        }
        let explicit_size = width > 0 && height > 0;
        let (applied_width, applied_height) = if explicit_size {
            (width, height)
        } else {
            let mut rect = RECT::default();
            let _ = unsafe { GetWindowRect(widget.hwnd, &mut rect) };
            let current_width = (rect.right - rect.left).max(1);
            let current_height = (rect.bottom - rect.top).max(1);
            (
                if width > 0 { width } else { current_width },
                if height > 0 { height } else { current_height },
            )
        };

        unsafe {
            SetWindowPos(
                widget.hwnd,
                Some(HWND(null_mut())),
                0,
                0,
                applied_width,
                applied_height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        if explicit_size {
            self.explicit_sizes.insert(widget_id, (width, height));
        } else {
            self.explicit_sizes.remove(&widget_id);
        }
        self.reflow_from(widget_id)?;
        Ok(())
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(widget.kind, WidgetKind::DataList | WidgetKind::ListView) {
            return Err(GuiError::UnsupportedWidget("set_data_list_items"));
        }

        unsafe {
            set_data_list_items(widget.hwnd, items);
        }
        Ok(())
    }

    fn set_data_grid_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_rows"));
        }

        unsafe {
            set_data_grid_rows(widget.hwnd, rows).map_err(|e| GuiError::Backend(e.to_string()))?;
        }
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if self.widgets[&widget_id].kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_model"));
        }

        let hwnd = self.widgets[&widget_id].hwnd;
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{
                GetWindowLongPtrW, SetWindowLongPtrW, GWLP_USERDATA,
            };
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            let (mut frozen_rows, mut frozen_cols) = (0, 0);
            let mut selection = std::collections::HashSet::new();
            if !ptr.is_null() {
                let old_state = Box::from_raw(ptr);
                frozen_rows = old_state.frozen_rows;
                frozen_cols = old_state.frozen_cols;
                selection = old_state.selection;
            }

            let row_count = model.row_count();
            let col_count = model.col_count();

            let state = Box::new(DataGridState {
                model,
                frozen_rows,
                frozen_cols,
                selection,
                active_editor: None,
            });
            let thin_ptr = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, thin_ptr as isize);

            let mut rect = windows::Win32::Foundation::RECT::default();
            windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect)
                .map_err(|error| GuiError::Backend(error.to_string()))?;

            use windows::Win32::UI::Controls::SetScrollInfo;
            let mut si = windows::Win32::UI::WindowsAndMessaging::SCROLLINFO {
                cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::SCROLLINFO>()
                    as u32,
                fMask: windows::Win32::UI::WindowsAndMessaging::SIF_RANGE
                    | windows::Win32::UI::WindowsAndMessaging::SIF_PAGE,
                nMin: 0,
                nMax: (row_count as i32 * 24) - 1,
                nPage: (rect.bottom - rect.top) as u32,
                ..Default::default()
            };
            SetScrollInfo(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::SB_VERT,
                &si,
                true,
            );

            si.nMax = (col_count as i32 * 120) - 1;
            si.nPage = (rect.right - rect.left) as u32;
            SetScrollInfo(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::SB_HORZ,
                &si,
                true,
            );

            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
        }

        Ok(())
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        _row: usize,
        _height: i32,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(())
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        _col: usize,
        _width: i32,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(())
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        rows: usize,
        cols: usize,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if self.widgets[&widget_id].kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_frozen_panes"));
        }
        let hwnd = self.widgets[&widget_id].hwnd;
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA};
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            if !ptr.is_null() {
                let state = &mut *ptr;
                state.frozen_rows = rows;
                state.frozen_cols = cols;
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
            }
        }
        Ok(())
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if self.widgets[&widget_id].kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_selection"));
        }
        let hwnd = self.widgets[&widget_id].hwnd;
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA};
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            if !ptr.is_null() {
                let state = &mut *ptr;
                state.selection.clear();
                for &(r, c) in selection {
                    state.selection.insert((r, c));
                }
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
            }
        }
        Ok(())
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[crate::TreeItem]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::TreeView {
            return Err(GuiError::UnsupportedWidget("set_tree_items"));
        }

        let rows: Vec<String> = items.iter().flat_map(|item| item.indented_rows()).collect();
        unsafe {
            set_data_list_items(widget.hwnd, &rows);
        }
        Ok(())
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        unsafe {
            SetWindowPos(
                widget.hwnd,
                Some(HWND(null_mut())),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        // The container origin is not an absolute anchor: `Ui::compute_layout`
        // emits `(0, 0)` for every node it cannot lay out, and GTK maps
        // `set_position` to margins where a zero offset still lets the box flow
        // its children. Non-origin positions anchor the widget in place.
        if x != 0 || y != 0 {
            self.explicit_positions.insert(widget_id, (x, y));
        } else {
            self.explicit_positions.remove(&widget_id);
        }
        self.reflow_from(widget_id)?;
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let hwnd = widget.hwnd;

        self.widget_background_colors.insert(widget_id, color);

        unsafe {
            // Replace any previous background brush stored on the window prop
            // so the shared `window_proc` can answer WM_CTLCOLOR* without any
            // backend state.
            let old = GetPropW(hwnd, w!("NGRS_BG_BRUSH"));
            if !old.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(old.0));
            }
            let brush = CreateSolidBrush(COLORREF(
                (color.r as u32) | ((color.g as u32) << 8) | ((color.b as u32) << 16),
            ));
            if brush.0.is_null() {
                return Err(GuiError::Backend("CreateSolidBrush failed".to_owned()));
            }
            let _ = SetPropW(hwnd, w!("NGRS_BG_BRUSH"), Some(HANDLE(brush.0)));
        }
        Ok(())
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::AlertDialog {
            return Err(GuiError::UnsupportedWidget("set_alert_level"));
        }

        self.alert_levels.insert(widget_id, level);
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::Image {
            return Err(GuiError::UnsupportedWidget("set_image_source"));
        }

        let hwnd = widget.hwnd;
        // Decode first: a failed decode must leave the previous asset intact.
        unsafe {
            apply_image_source(hwnd, source)?;
        }
        self.image_sources.insert(widget_id, source.to_owned());
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::DatePicker {
            return Err(GuiError::UnsupportedWidget("set_date_value"));
        }

        let picker_hwnd = widget.hwnd;
        apply_iso_date(picker_hwnd, iso_date)?;
        self.date_values.insert(widget_id, iso_date.to_owned());
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::LinkLabel {
            return Err(GuiError::UnsupportedWidget("set_link_url"));
        }

        self.link_urls.insert(widget_id, url.to_owned());
        Ok(())
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            widget.kind,
            WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
        ) {
            return Err(GuiError::UnsupportedWidget("set_container_direction"));
        }

        self.container_directions.insert(widget_id, direction);
        self.reflow_from(widget_id)?;

        Ok(())
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        _vertical: bool,
        _horizontal: bool,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            widget.kind,
            WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
        ) {
            return Err(GuiError::UnsupportedWidget("set_container_scroll"));
        }

        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::VulkanCanvas {
            return Err(GuiError::UnsupportedWidget("draw_demo_cube"));
        }

        self.demo_cube_widgets.insert(widget_id);
        unsafe {
            draw_colored_cube_gdi(widget.hwnd).map_err(|e| GuiError::Backend(e.to_string()))?;
        }
        Ok(())
    }

    fn get_vulkan_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<VulkanCanvasHandle> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::VulkanCanvas {
            return Err(GuiError::UnsupportedWidget("get_vulkan_canvas_handle"));
        }

        Ok(VulkanCanvasHandle::Win32 {
            hwnd: widget.hwnd.0 as usize,
            hinstance: self.hinstance.0 as usize,
        })
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        let Some(parent_widget) = self.widgets.get(&parent) else {
            return Err(GuiError::WidgetNotFound(parent.0));
        };
        let Some(child_widget) = self.widgets.get(&child) else {
            return Err(GuiError::WidgetNotFound(child.0));
        };

        let parent_is_tabs = parent_widget.kind == WidgetKind::Tabs;

        unsafe {
            let current_style = GetWindowLongW(child_widget.hwnd, GWL_STYLE) as u32;
            let updated_style = (current_style | WS_CHILD.0) & !WS_POPUP.0;
            SetWindowLongW(child_widget.hwnd, GWL_STYLE, updated_style as i32);

            SetParent(child_widget.hwnd, Some(parent_widget.hwnd))
                .map_err(|e| GuiError::Backend(e.to_string()))?;

            SetWindowPos(
                child_widget.hwnd,
                Some(HWND(null_mut())),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
            .map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        self.widget_parents.insert(child, parent);
        self.child_order
            .entry(parent)
            .or_default()
            .retain(|id| *id != child);
        self.child_order.entry(parent).or_default().push(child);
        self.reflow_from(parent)?;

        if parent_is_tabs {
            self.register_tab_page(parent, child)?;
        }

        // A `SpinBox`'s stepper is a separate sibling control created while
        // the edit still lived under the top-level window; move it to the
        // edit's real parent and re-anchor it to the edit's right edge.
        if let Some(buddy) = self.spin_buddies.get(&child).copied() {
            let edit_hwnd = self.widgets.get(&child).map(|widget| widget.hwnd);
            let parent_hwnd = self.widgets.get(&parent).map(|widget| widget.hwnd);
            if let (Some(edit_hwnd), Some(parent_hwnd)) = (edit_hwnd, parent_hwnd) {
                unsafe {
                    let _ = SetParent(buddy, Some(parent_hwnd));
                    SendMessageW(
                        buddy,
                        UDM_SETBUDDY,
                        Some(WPARAM(edit_hwnd.0 as usize)),
                        Some(LPARAM(0)),
                    );
                    // `SetParent` keeps the old screen position interpreted
                    // in the new parent, which can push the stepper outside
                    // the parent's client area; place it explicitly on the
                    // edit's right edge instead.
                    const UPDOWN_WIDTH: i32 = 16;
                    let mut edit_rect = RECT::default();
                    if GetWindowRect(edit_hwnd, &mut edit_rect).is_ok() {
                        let mut top_left = POINT {
                            x: edit_rect.left,
                            y: edit_rect.top,
                        };
                        let mut bottom_right = POINT {
                            x: edit_rect.right,
                            y: edit_rect.bottom,
                        };
                        let _ = ScreenToClient(parent_hwnd, &mut top_left);
                        let _ = ScreenToClient(parent_hwnd, &mut bottom_right);
                        let height = (bottom_right.y - top_left.y).max(1);
                        let _ = SetWindowPos(
                            buddy,
                            Some(HWND(null_mut())),
                            bottom_right.x - UPDOWN_WIDTH,
                            top_left.y,
                            UPDOWN_WIDTH,
                            height,
                            SWP_NOACTIVATE,
                        );
                        // The move happens before the window is first shown;
                        // queue a paint so the arrows are not left blank.
                        let _ = InvalidateRect(Some(buddy), None, true);
                    }
                }
            }
        }

        Ok(())
    }

    fn set_canvas_scene(&mut self, widget_id: WidgetId, scene: &CanvasScene) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::Canvas {
            return Err(GuiError::UnsupportedWidget("set_canvas_scene"));
        }
        if scene
            .primitives
            .iter()
            .any(|primitive| matches!(primitive, CanvasPrimitive::Image { .. }))
        {
            // GDI cannot decode image files; report the gap instead of
            // silently skipping the primitive (typed canvas images are owned
            // by the drawing epic, B-125).
            return Err(GuiError::UnsupportedWidget("canvas_image"));
        }
        let hwnd = widget.hwnd;
        self.canvas_scenes.insert(widget_id, scene.clone());
        unsafe {
            // The native window owns the painted scene through a property so
            // `window_proc` can replay it during `WM_PAINT`.
            let existing = GetPropW(hwnd, w!("NGRS_CANVAS_SCENE"));
            if !existing.0.is_null() {
                drop(Box::from_raw(existing.0 as *mut CanvasScene));
            }
            let boxed = Box::into_raw(Box::new(scene.clone()));
            let _ = SetPropW(hwnd, w!("NGRS_CANVAS_SCENE"), Some(HANDLE(boxed as *mut _)));
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
        Ok(())
    }

    fn reparent(&mut self, widget_id: WidgetId, new_parent: WidgetId) -> GuiResult<()> {
        // Drop the old child-order entry, then re-attach (SetParent moves the
        // native window without destroying it).
        if let Some(old_parent) = self.widget_parents.get(&widget_id).copied() {
            self.child_order
                .entry(old_parent)
                .or_default()
                .retain(|id| *id != widget_id);
        }
        self.add_child(new_parent, widget_id)
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        unsafe {
            let _ = ShowWindow(widget.hwnd, SW_SHOW);
        }

        self.reflow_from(widget_id)?;

        // Tab pages are child windows kept outside the automatic layout;
        // realign them with their control once it has its final size.
        let tab_ids: Vec<WidgetId> = self.tab_pages.keys().copied().collect();
        for tabs_id in tab_ids {
            let _ = self.layout_tab_pages(tabs_id);
        }

        // `SpinBox` steppers overlay their edit; repaint them after layout so
        // an edit repaint cannot leave the arrows blank.
        let buddies: Vec<HWND> = self.spin_buddies.values().copied().collect();
        for buddy in buddies {
            unsafe {
                let _ = InvalidateRect(Some(buddy), None, true);
            }
        }

        let demo_widgets: Vec<WidgetId> = self.demo_cube_widgets.iter().copied().collect();
        for demo_id in demo_widgets {
            if let Some(native) = self.widgets.get(&demo_id) {
                unsafe {
                    let _ = draw_colored_cube_gdi(native.hwnd);
                }
            }
        }

        Ok(())
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        unsafe {
            let _ = ShowWindow(widget.hwnd, SW_HIDE);
        }
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let hwnd = match self.widgets.get(&widget_id) {
            Some(widget) => widget.hwnd,
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        };

        unsafe {
            // Child controls do not run `window_proc`, so release their
            // background brush here before the window dies.
            let prop = GetPropW(hwnd, w!("NGRS_BG_BRUSH"));
            if !prop.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(prop.0));
            }
            // Link statics own an underlined font created by
            // `apply_link_style`.
            let link_font = GetPropW(hwnd, w!("NGRS_LINK_FONT"));
            if !link_font.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(link_font.0));
            }
            // Image statics own a decoded bitmap parked in a window prop.
            let asset_prop = GetPropW(hwnd, w!("NGRS_IMAGE_ASSET"));
            if !asset_prop.0.is_null() {
                let asset = Box::from_raw(asset_prop.0 as *mut ImageAsset);
                let _ = DeleteObject(HGDIOBJ(asset.bitmap.0));
            }
            let _ = DestroyWindow(hwnd);
        }

        // A removed tab page leaves a stale header behind unless the strip
        // item is deleted; renumber it and land the selection on a real page.
        let mut removed_page: Option<(WidgetId, usize)> = None;
        for (tabs_id, pages) in self.tab_pages.iter_mut() {
            if let Some(position) = pages.iter().position(|&page| page == widget_id) {
                pages.remove(position);
                removed_page = Some((*tabs_id, position));
                break;
            }
        }
        if let Some((tabs_id, position)) = removed_page {
            if let Some(tab_hwnd) = self.widgets.get(&tabs_id).map(|widget| widget.hwnd) {
                unsafe {
                    let _ = SendMessageW(
                        tab_hwnd,
                        TCM_DELETEITEM,
                        Some(WPARAM(position)),
                        Some(LPARAM(0)),
                    );
                }
            }
            let page_count = self.tab_pages.get(&tabs_id).map_or(0, Vec::len);
            let selected = self
                .widget_selected_indices
                .get(&tabs_id)
                .copied()
                .unwrap_or(0)
                .min(page_count.saturating_sub(1));
            self.widget_selected_indices.insert(tabs_id, selected);
            if let Some(tab_hwnd) = self.widgets.get(&tabs_id).map(|widget| widget.hwnd) {
                unsafe {
                    let _ = SendMessageW(
                        tab_hwnd,
                        TCM_SETCURSEL,
                        Some(WPARAM(selected)),
                        Some(LPARAM(0)),
                    );
                }
            }
            self.apply_tab_selection(tabs_id, selected);
        } else {
            self.tab_pages.remove(&widget_id);
        }

        self.widgets.remove(&widget_id);
        self.widget_parents.remove(&widget_id);
        self.child_order.remove(&widget_id);
        for children in self.child_order.values_mut() {
            children.retain(|&id| id != widget_id);
        }
        self.demo_cube_widgets.remove(&widget_id);
        self.canvas_scenes.remove(&widget_id);
        self.tooltips.remove(&widget_id);
        self.tooltip_controls.remove(&widget_id);
        self.link_urls.remove(&widget_id);
        self.link_texts.remove(&widget_id);
        if let Some(buddy) = self.spin_buddies.remove(&widget_id) {
            unsafe {
                let _ = DestroyWindow(buddy);
            }
        }
        Ok(())
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        unsafe {
            let _ = EnableWindow(widget.hwnd, enabled);
            if serves_accessibility(widget.kind) {
                update_a11y_snapshot(widget.hwnd, widget.kind, |snapshot| {
                    snapshot.state.enabled = enabled;
                });
            }
        }
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if widget.kind == WidgetKind::LinkLabel {
            // Statics have no `BM_CLICK`; queue the same event a real
            // activation produces.
            let url = self
                .link_urls
                .get(&widget_id)
                .cloned()
                .filter(|value| !value.is_empty())
                .or_else(|| self.link_texts.get(&widget_id).cloned())
                .unwrap_or_default();
            self.pending_events
                .push_back(UiEvent::LinkActivated { widget_id, url });
            return Ok(());
        }

        unsafe {
            let _ = SendMessageW(widget.hwnd, BM_CLICK, Some(WPARAM(0)), Some(LPARAM(0)));
        }
        Ok(())
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        // Roaming app data, e.g. C:\Users\<name>\AppData\Roaming.
        Ok(std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir))
    }

    fn set_clipboard_text(&mut self, text: &str) -> GuiResult<()> {
        if text.is_empty() {
            return Ok(());
        }

        unsafe {
            OpenClipboard(self.last_window_hwnd)
                .map_err(|e| GuiError::Backend(format!("OpenClipboard failed: {e}")))?;
            let result = (|| {
                EmptyClipboard()
                    .map_err(|e| GuiError::Backend(format!("EmptyClipboard failed: {e}")))?;
                let wide = to_wide(text);
                let global = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)
                    .map_err(|e| GuiError::Backend(format!("GlobalAlloc failed: {e}")))?;
                let ptr = GlobalLock(global);
                if ptr.is_null() {
                    return Err(GuiError::Backend("GlobalLock failed".to_owned()));
                }
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr as *mut u16, wide.len());
                    let _ = GlobalUnlock(global);
                }
                SetClipboardData(CF_UNICODETEXT_FORMAT, Some(HANDLE(global.0)))
                    .map_err(|e| GuiError::Backend(format!("SetClipboardData failed: {e}")))?;
                Ok(())
            })();
            let _ = CloseClipboard();
            result
        }
    }

    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        unsafe {
            OpenClipboard(self.last_window_hwnd)
                .map_err(|e| GuiError::Backend(format!("OpenClipboard failed: {e}")))?;
            let result = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT_FORMAT)
                    .map_err(|e| GuiError::Backend(format!("GetClipboardData failed: {e}")))?;
                if handle.0.is_null() {
                    return Ok(None);
                }
                let bytes = GlobalSize(HGLOBAL(handle.0)) as usize;
                if bytes < 2 {
                    return Ok(None);
                }
                let ptr = GlobalLock(HGLOBAL(handle.0));
                if ptr.is_null() {
                    return Ok(None);
                }
                let slice = std::slice::from_raw_parts(ptr as *const u16, bytes / 2);
                let len = slice
                    .iter()
                    .position(|&value| value == 0)
                    .unwrap_or(slice.len());
                let text = String::from_utf16_lossy(&slice[..len]);
                let _ = GlobalUnlock(HGLOBAL(handle.0));
                Ok(Some(text))
            })();
            let _ = CloseClipboard();
            result
        }
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !serves_accessibility(widget.kind) {
            return Err(GuiError::UnsupportedCapability(
                "accessible name on standard controls (tracked in B-209)".to_owned(),
            ));
        }
        let (hwnd, kind) = (widget.hwnd, widget.kind);
        unsafe {
            update_a11y_snapshot(hwnd, kind, |snapshot| {
                snapshot.name = Some(name.to_owned());
            });
        }
        Ok(())
    }

    fn set_accessible_description(
        &mut self,
        widget_id: WidgetId,
        description: &str,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !serves_accessibility(widget.kind) {
            return Err(GuiError::UnsupportedCapability(
                "accessible description on standard controls (tracked in B-209)".to_owned(),
            ));
        }
        let (hwnd, kind) = (widget.hwnd, widget.kind);
        unsafe {
            update_a11y_snapshot(hwnd, kind, |snapshot| {
                snapshot.description = Some(description.to_owned());
            });
        }
        Ok(())
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let hwnd = widget.hwnd;
        let wide = to_wide(text);

        unsafe {
            // Re-use an existing per-widget tooltip control when possible; the
            // control is a child of the tool window, so it dies with it.
            let control = match self.tooltip_controls.get(&widget_id) {
                Some(&control) => {
                    let tool = TTTOOLINFOW {
                        cbSize: size_of::<TTTOOLINFOW>() as u32,
                        uFlags: TTF_IDISHWND | TTF_SUBCLASS,
                        hwnd,
                        uId: hwnd.0 as usize,
                        lpszText: PWSTR(wide.as_ptr() as *mut u16),
                        ..Default::default()
                    };
                    let _ = SendMessageW(
                        control,
                        TTM_SETTOOLINFOW,
                        Some(WPARAM(0)),
                        Some(LPARAM(&tool as *const TTTOOLINFOW as isize)),
                    );
                    control
                }
                None => {
                    let control = CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        TOOLTIPS_CLASSW,
                        None,
                        WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP),
                        0,
                        0,
                        0,
                        0,
                        Some(hwnd),
                        None,
                        Some(self.hinstance),
                        None,
                    )
                    .map_err(|e| GuiError::Backend(format!("tooltip control failed: {e}")))?;
                    let _ = SendMessageW(control, TTM_ACTIVATE, Some(WPARAM(1)), Some(LPARAM(0)));
                    let _ = SendMessageW(
                        control,
                        TTM_SETMAXTIPWIDTH,
                        Some(WPARAM(0)),
                        Some(LPARAM(300)),
                    );
                    let tool = TTTOOLINFOW {
                        cbSize: size_of::<TTTOOLINFOW>() as u32,
                        uFlags: TTF_IDISHWND | TTF_SUBCLASS,
                        hwnd,
                        uId: hwnd.0 as usize,
                        lpszText: PWSTR(wide.as_ptr() as *mut u16),
                        ..Default::default()
                    };
                    let _ = SendMessageW(
                        control,
                        TTM_ADDTOOLW,
                        Some(WPARAM(0)),
                        Some(LPARAM(&tool as *const TTTOOLINFOW as isize)),
                    );
                    control
                }
            };
            self.tooltip_controls.insert(widget_id, control);
        }

        self.tooltips.insert(widget_id, text.to_owned());
        Ok(())
    }

    fn wake_handle(&self) -> Option<std::sync::Arc<dyn Fn() + Send + Sync>> {
        const WM_USER_RANGE: u32 = 0x0400;
        // Force this thread's message queue into existence so a
        // `PostThreadMessageW` from a worker thread cannot fail with
        // ERROR_INVALID_THREAD_ID even before the first real pump.
        let mut msg = MSG::default();
        let _ = unsafe {
            PeekMessageW(
                &mut msg,
                Some(HWND(null_mut())),
                WM_USER_RANGE,
                WM_USER_RANGE,
                PM_NOREMOVE,
            )
        };
        let thread_id = unsafe { GetCurrentThreadId() };
        Some(std::sync::Arc::new(move || unsafe {
            let _ = PostThreadMessageW(thread_id, WM_TASK_WAKE, WPARAM(0), LPARAM(0));
        }))
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        loop {
            unsafe {
                let mut msg = MSG::default();
                let result = GetMessageW(&mut msg, Some(HWND(null_mut())), 0, 0).0;
                if result == -1 {
                    return Err(GuiError::Backend(format!(
                        "GetMessageW failed: {}",
                        GetLastError().0
                    )));
                }
                if result == 0 {
                    let window_id = self.widgets.iter().find_map(|(widget_id, native)| {
                        if native.kind == WidgetKind::Window {
                            Some(*widget_id)
                        } else {
                            None
                        }
                    });
                    return window_id
                        .map(|widget_id| UiEvent::WindowClosed { widget_id })
                        .ok_or_else(|| GuiError::Backend("No window registered".to_owned()));
                }

                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                if let Some(event) = self.map_message_to_event(&msg) {
                    return Ok(event);
                }
            }
        }
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        // Queued responses (e.g. from modal confirm dialogs) come first.
        if let Some(event) = self.pending_events.pop_front() {
            return Ok(Some(event));
        }
        unsafe {
            const WM_QUIT: u32 = 0x0012;
            let mut msg = MSG::default();
            if !PeekMessageW(&mut msg, Some(HWND(null_mut())), 0, 0, PM_REMOVE).as_bool() {
                return Ok(None);
            }

            if msg.message == WM_QUIT {
                let window_id = self.widgets.iter().find_map(|(widget_id, native)| {
                    if native.kind == WidgetKind::Window {
                        Some(*widget_id)
                    } else {
                        None
                    }
                });
                return Ok(window_id.map(|widget_id| UiEvent::WindowClosed { widget_id }));
            }

            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);

            Ok(self.map_message_to_event(&msg))
        }
    }
}

/// Parses an ISO `YYYY-MM-DD` date into the native `SYSTEMTIME` layout.
fn parse_iso_date(iso_date: &str) -> Option<SYSTEMTIME> {
    let mut parts = iso_date.split('-');
    let year = parts.next()?.trim().parse::<u16>().ok()?;
    let month = parts.next()?.trim().parse::<u16>().ok()?;
    let day = parts.next()?.trim().parse::<u16>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    Some(SYSTEMTIME {
        wYear: year,
        wMonth: month,
        wDay: day,
        ..Default::default()
    })
}

/// Applies an ISO date to a date picker; malformed input is a typed error
/// instead of a silent no-op.
fn apply_iso_date(picker_hwnd: HWND, iso_date: &str) -> GuiResult<()> {
    let Some(date) = parse_iso_date(iso_date) else {
        return Err(GuiError::Backend(format!(
            "invalid ISO date for set_date_value: {iso_date}"
        )));
    };

    unsafe {
        SendMessageW(
            picker_hwnd,
            DTM_SETSYSTEMTIME,
            Some(WPARAM(GDT_VALID.0 as usize)),
            Some(LPARAM(&date as *const SYSTEMTIME as isize)),
        );
    }
    Ok(())
}

/// Reads a date picker's current value as an ISO `YYYY-MM-DD` string.
unsafe fn read_iso_date(picker_hwnd: HWND) -> Option<String> {
    let mut date = SYSTEMTIME::default();
    let result = SendMessageW(
        picker_hwnd,
        DTM_GETSYSTEMTIME,
        Some(WPARAM(0)),
        Some(LPARAM(&mut date as *mut SYSTEMTIME as isize)),
    )
    .0;
    if result != GDT_VALID.0 as isize {
        return None;
    }

    Some(format!(
        "{:04}-{:02}-{:02}",
        date.wYear, date.wMonth, date.wDay
    ))
}

/// Decoded raster owned by an image widget: the GDI bitmap plus the source
/// pixel dimensions, parked in an `NGRS_IMAGE_ASSET` window property so
/// `window_proc` can paint it without backend state.
struct ImageAsset {
    bitmap: HBITMAP,
    width: i32,
    height: i32,
}

/// Starts GDI+ once per process. The token is intentionally kept for the
/// process lifetime: shutting GDI+ down would invalidate live bitmaps.
fn ensure_gdiplus() -> GuiResult<()> {
    use std::sync::OnceLock;
    static STARTUP: OnceLock<Result<(), String>> = OnceLock::new();

    STARTUP
        .get_or_init(|| {
            let input = GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            let mut token = 0usize;
            let status = unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
            if status.0 != 0 {
                return Err(format!("GdiplusStartup failed with status {}", status.0));
            }
            Ok(())
        })
        .clone()
        .map_err(GuiError::Backend)
}

/// Decodes a PNG/JPEG/GIF/BMP file into a GDI bitmap; missing or undecodable
/// files produce a typed error instead of a silent placeholder.
fn decode_image(path: &str) -> GuiResult<ImageAsset> {
    ensure_gdiplus()?;

    let path_w = to_wide(path);
    let mut bitmap: *mut GpBitmap = std::ptr::null_mut();
    let status = unsafe { GdipCreateBitmapFromFile(PCWSTR(path_w.as_ptr()), &mut bitmap) };
    if status.0 != 0 || bitmap.is_null() {
        return Err(GuiError::Backend(format!(
            "cannot decode image '{path}' (GDI+ status {})",
            status.0
        )));
    }

    let mut width = 0u32;
    let mut height = 0u32;
    let mut hbitmap = HBITMAP(std::ptr::null_mut());
    let status = unsafe {
        let _ = GdipGetImageWidth(bitmap as *mut GpImage, &mut width);
        let _ = GdipGetImageHeight(bitmap as *mut GpImage, &mut height);
        let created = GdipCreateHBITMAPFromBitmap(bitmap, &mut hbitmap, 0xFFFF_FFFF);
        let _ = GdipDisposeImage(bitmap as *mut GpImage);
        created
    };
    if status.0 != 0 || hbitmap.0.is_null() {
        return Err(GuiError::Backend(format!(
            "cannot convert image '{path}' to a bitmap (GDI+ status {})",
            status.0
        )));
    }

    Ok(ImageAsset {
        bitmap: hbitmap,
        width: width as i32,
        height: height as i32,
    })
}

/// Decodes `path` and parks the bitmap on the image control, replacing (and
/// releasing) any previous asset. The control repaints through `WM_DRAWITEM`.
unsafe fn apply_image_source(hwnd: HWND, path: &str) -> GuiResult<()> {
    let asset = decode_image(path)?;

    let old = GetPropW(hwnd, w!("NGRS_IMAGE_ASSET"));
    if !old.0.is_null() {
        let previous = Box::from_raw(old.0 as *mut ImageAsset);
        let _ = DeleteObject(HGDIOBJ(previous.bitmap.0));
    }
    let boxed = Box::into_raw(Box::new(asset));
    let _ = SetPropW(hwnd, w!("NGRS_IMAGE_ASSET"), Some(HANDLE(boxed as *mut _)));
    let _ = InvalidateRect(Some(hwnd), None, true);
    Ok(())
}

/// Paints an image static: clears the frame, then scales the decoded bitmap
/// to fit (preserving the aspect ratio) and centers it.
unsafe fn paint_image_asset(hdc: HDC, item_hwnd: HWND, rect: &RECT) {
    let _ = FillRect(hdc, rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));

    let prop = GetPropW(item_hwnd, w!("NGRS_IMAGE_ASSET"));
    if prop.0.is_null() {
        return;
    }
    let asset = &*(prop.0 as *const ImageAsset);
    if asset.width <= 0 || asset.height <= 0 {
        return;
    }

    let memory = CreateCompatibleDC(Some(hdc));
    if memory.0.is_null() {
        return;
    }
    let previous = SelectObject(memory, HGDIOBJ(asset.bitmap.0));

    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width > 0 && height > 0 {
        let scale = (width as f64 / asset.width as f64).min(height as f64 / asset.height as f64);
        let target_width = ((asset.width as f64 * scale).round() as i32).max(1);
        let target_height = ((asset.height as f64 * scale).round() as i32).max(1);
        let x = rect.left + (width - target_width) / 2;
        let y = rect.top + (height - target_height) / 2;
        let _ = SetStretchBltMode(hdc, HALFTONE);
        let _ = StretchBlt(
            hdc,
            x,
            y,
            target_width,
            target_height,
            Some(memory),
            0,
            0,
            asset.width,
            asset.height,
            SRCCOPY,
        );
    }

    let _ = SelectObject(memory, previous);
    let _ = DeleteDC(memory);
}

/// Bottom edge of a tab control's tab strip in client coordinates, used to
/// keep page content clear of the headers; falls back to a fixed inset while
/// the control has no measurable items yet.
unsafe fn tab_strip_inset(tab_hwnd: HWND) -> i32 {
    let count = SendMessageW(tab_hwnd, TCM_GETITEMCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0;
    if count <= 0 {
        return TAB_STRIP_FALLBACK_INSET;
    }

    let mut rect = RECT::default();
    let measured = SendMessageW(
        tab_hwnd,
        TCM_GETITEMRECT,
        Some(WPARAM(0)),
        Some(LPARAM(&mut rect as *mut _ as isize)),
    )
    .0;
    if measured == 0 {
        return TAB_STRIP_FALLBACK_INSET;
    }

    (rect.bottom + 2).max(0)
}

unsafe fn populate_combo_box(hwnd: HWND, spec: &WidgetSpec) {
    const CB_ADDSTRING: u32 = 0x0143;

    for item in combo_box_options(spec) {
        let item_w = to_wide(&item);
        SendMessageW(
            hwnd,
            CB_ADDSTRING,
            Some(WPARAM(0)),
            Some(LPARAM(item_w.as_ptr() as isize)),
        );
    }

    SendMessageW(hwnd, CB_SETCURSEL, Some(WPARAM(0)), Some(LPARAM(0)));
}

unsafe fn set_progress_bar_value(hwnd: HWND, spec: &WidgetSpec) {
    const PBM_SETPOS: u32 = 0x0402;
    const PBM_SETRANGE32: u32 = 0x0406;

    SendMessageW(hwnd, PBM_SETRANGE32, Some(WPARAM(0)), Some(LPARAM(100)));
    SendMessageW(
        hwnd,
        PBM_SETPOS,
        Some(WPARAM(parse_progress_percent(spec) as usize)),
        Some(LPARAM(0)),
    );
}

/// Packs two 16-bit limits into the `LONG` layout expected by the trackbar
/// range and up-down range messages.
fn makelong(low: i32, high: i32) -> isize {
    ((low & 0xFFFF) as isize) | (((high & 0xFFFF) as isize) << 16)
}

/// Creates the `msctls_updown32` stepper that belongs to a `SpinBox` edit:
/// right-aligned to its buddy, driving the buddy text with the current
/// position (`UDS_SETBUDDYINT`) and keeping arrow-key stepping enabled.
unsafe fn create_spin_buddy(edit: HWND, parent: HWND, hinstance: HINSTANCE) -> Option<HWND> {
    let updown = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        UPDOWN_CLASSW,
        PCWSTR::null(),
        WS_CHILD
            | WS_VISIBLE
            | WINDOW_STYLE(UDS_ALIGNRIGHT | UDS_SETBUDDYINT | UDS_ARROWKEYS | UDS_NOTHOUSANDS),
        0,
        0,
        16,
        24,
        Some(parent),
        Some(HMENU(null_mut())),
        Some(hinstance),
        None,
    )
    .ok()?;
    if updown.0.is_null() {
        return None;
    }
    SendMessageW(
        updown,
        UDM_SETBUDDY,
        Some(WPARAM(edit.0 as usize)),
        Some(LPARAM(0)),
    );
    Some(updown)
}

fn tree_rows(spec: &WidgetSpec) -> Vec<String> {
    if !spec.tree_items.is_empty() {
        let mut rows = Vec::new();
        for item in &spec.tree_items {
            rows.extend(item.indented_rows());
        }
        return rows;
    }

    spec.text
        .iter()
        .flat_map(|text| text.lines().map(ToOwned::to_owned))
        .collect()
}

unsafe fn set_data_list_items(hwnd: HWND, items: &[String]) {
    const LB_RESETCONTENT: u32 = 0x0184;
    const LB_ADDSTRING: u32 = 0x0180;

    SendMessageW(hwnd, LB_RESETCONTENT, Some(WPARAM(0)), Some(LPARAM(0)));
    for item in items {
        let value = to_wide(item);
        SendMessageW(
            hwnd,
            LB_ADDSTRING,
            Some(WPARAM(0)),
            Some(LPARAM(value.as_ptr() as isize)),
        );
    }
}

unsafe fn set_data_grid_rows(hwnd: HWND, rows: &[Vec<String>]) -> windows::core::Result<()> {
    let text = serialize_data_grid_rows(rows);
    let text_w = to_wide(&text);
    SetWindowTextW(hwnd, PCWSTR(text_w.as_ptr()))
}

unsafe fn draw_colored_cube_gdi(hwnd: HWND) -> windows::core::Result<()> {
    let mut rect = RECT::default();
    GetClientRect(hwnd, &mut rect)?;
    let width = (rect.right - rect.left).max(1) as f64;
    let height = (rect.bottom - rect.top).max(1) as f64;

    let hdc = GetDC(Some(hwnd));
    if hdc.0.is_null() {
        return Ok(());
    }

    let vertices = [
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];

    let yaw = 0.65_f64;
    let pitch = -0.45_f64;
    let (sy, cy) = yaw.sin_cos();
    let (sx, cx) = pitch.sin_cos();

    let transformed: Vec<[f64; 3]> = vertices
        .iter()
        .map(|v| {
            let x1 = v[0] * cy + v[2] * sy;
            let z1 = -v[0] * sy + v[2] * cy;
            let y2 = v[1] * cx - z1 * sx;
            let z2 = v[1] * sx + z1 * cx;
            [x1, y2, z2]
        })
        .collect();

    let projected: Vec<POINT> = transformed
        .iter()
        .map(|v| {
            let depth = v[2] + 4.0;
            let scale = (width.min(height) * 0.28) / depth;
            POINT {
                x: (width * 0.5 + v[0] * scale) as i32,
                y: (height * 0.52 - v[1] * scale) as i32,
            }
        })
        .collect();

    let mut faces = vec![
        ([4usize, 5, 6, 7], (235u8, 72u8, 87u8)),
        ([0usize, 1, 2, 3], (64u8, 184u8, 245u8)),
        ([0usize, 3, 7, 4], (77u8, 217u8, 133u8)),
        ([1usize, 2, 6, 5], (250u8, 181u8, 64u8)),
        ([3usize, 2, 6, 7], (184u8, 112u8, 245u8)),
        ([0usize, 1, 5, 4], (250u8, 138u8, 77u8)),
    ];

    faces.sort_by(|(a, _), (b, _)| {
        let az = a.iter().map(|idx| transformed[*idx][2]).sum::<f64>() / 4.0;
        let bz = b.iter().map(|idx| transformed[*idx][2]).sum::<f64>() / 4.0;
        az.partial_cmp(&bz).unwrap_or(Ordering::Equal)
    });

    for (face, (r, g, b)) in faces {
        let color = (r as u32) | ((g as u32) << 8) | ((b as u32) << 16);
        let brush = CreateSolidBrush(COLORREF(color));
        let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));

        let points = [
            projected[face[0]],
            projected[face[1]],
            projected[face[2]],
            projected[face[3]],
        ];
        let _ = Polygon(hdc, &points);

        let _ = SelectObject(hdc, old_brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }

    let _ = ReleaseDC(Some(hwnd), hdc);
    Ok(())
}

/// Packs a shared-model color into a GDI `COLORREF`.
fn colorref(color: Color) -> COLORREF {
    COLORREF((color.r as u32) | ((color.g as u32) << 8) | ((color.b as u32) << 16))
}

/// Replays a `CanvasScene` into `hdc` with GDI, in top-left scene
/// coordinates. Called from `window_proc`'s `WM_PAINT` handling for windows
/// carrying the `NGRS_CANVAS_SCENE` property (see `set_canvas_scene`).
///
/// Scenes containing `CanvasPrimitive::Image` are rejected before they are
/// stored, because GDI cannot decode image files.
unsafe fn paint_canvas_scene(hdc: HDC, scene: &CanvasScene) {
    // Deterministic white background, matching the other backends.
    let bounds = RECT {
        left: 0,
        top: 0,
        right: scene.logical_width.max(0.0) as i32,
        bottom: scene.logical_height.max(0.0) as i32,
    };
    let white = GetStockObject(WHITE_BRUSH);
    FillRect(hdc, &bounds, HBRUSH(white.0));

    for primitive in &scene.primitives {
        match primitive {
            CanvasPrimitive::Rect {
                rect,
                fill,
                stroke,
                stroke_width,
            } => {
                let gdi_rect = RECT {
                    left: rect.x,
                    top: rect.y,
                    right: rect.x + rect.width,
                    bottom: rect.y + rect.height,
                };
                if let Some(fill) = fill {
                    let brush = CreateSolidBrush(colorref(*fill));
                    FillRect(hdc, &gdi_rect, brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                }
                if let Some(stroke) = stroke {
                    let pen = CreatePen(
                        PS_SOLID,
                        i32::from((*stroke_width).max(1)),
                        colorref(*stroke),
                    );
                    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
                    // Hollow interior so only the frame is stroked.
                    let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = Rectangle(
                        hdc,
                        gdi_rect.left,
                        gdi_rect.top,
                        gdi_rect.right,
                        gdi_rect.bottom,
                    );
                    let _ = SelectObject(hdc, old_brush);
                    let _ = SelectObject(hdc, old_pen);
                    let _ = DeleteObject(HGDIOBJ(pen.0));
                }
            }
            CanvasPrimitive::Line {
                from,
                to,
                color,
                width,
            } => {
                let pen = CreatePen(PS_SOLID, i32::from((*width).max(1)), colorref(*color));
                let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
                let _ = MoveToEx(hdc, from.0, from.1, None);
                let _ = LineTo(hdc, to.0, to.1);
                let _ = SelectObject(hdc, old_pen);
                let _ = DeleteObject(HGDIOBJ(pen.0));
            }
            CanvasPrimitive::Text {
                pos,
                text,
                color,
                size,
            } => {
                let face = to_wide("Segoe UI");
                let font = CreateFontW(
                    -i32::from((*size).max(1)), // negative height = character height
                    0,
                    0,
                    0,
                    FW_NORMAL.0 as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    u32::from(DEFAULT_PITCH.0),
                    PCWSTR(face.as_ptr()),
                );
                let old_font = SelectObject(hdc, HGDIOBJ(font.0));
                let old_color = SetTextColor(hdc, colorref(*color));
                let old_mode = SetBkMode(hdc, TRANSPARENT);
                let chars: Vec<u16> = text.encode_utf16().collect();
                let _ = TextOutW(hdc, pos.0, pos.1, &chars);
                let _ = SetBkMode(hdc, BACKGROUND_MODE(old_mode as u32));
                let _ = SetTextColor(hdc, old_color);
                let _ = SelectObject(hdc, old_font);
                let _ = DeleteObject(HGDIOBJ(font.0));
            }
            CanvasPrimitive::Image { .. } => {
                // Rejected in `set_canvas_scene`; kept unreachable so a
                // future paint path cannot silently skip images.
            }
        }
    }
}

impl Win32Backend {
    fn parent_hwnd(&self, parent: Option<WidgetId>) -> GuiResult<HWND> {
        if let Some(parent_id) = parent {
            let Some(parent_widget) = self.widgets.get(&parent_id) else {
                return Err(GuiError::WidgetNotFound(parent_id.0));
            };
            Ok(parent_widget.hwnd)
        } else {
            self.last_window_hwnd.ok_or_else(|| {
                GuiError::Backend(
                    "Cannot create child widget before creating a parent window".to_owned(),
                )
            })
        }
    }

    /// Registers `page` with its `SysTabControl32` parent: inserts a tab-strip
    /// item (the shared model has no per-page header text, so pages use the
    /// same generic "Tab" label as the GTK notebook), then re-applies the
    /// active page so visibility and geometry follow the new item.
    fn register_tab_page(&mut self, tabs_id: WidgetId, page: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&page) {
            return Err(GuiError::WidgetNotFound(page.0));
        }
        let Some(tab_hwnd) = self.widgets.get(&tabs_id).map(|widget| widget.hwnd) else {
            return Err(GuiError::WidgetNotFound(tabs_id.0));
        };

        let position = self.tab_pages.get(&tabs_id).map_or(0, Vec::len);
        let label = to_wide("Tab");
        unsafe {
            let mut item = TCITEMW {
                mask: TCIF_TEXT,
                pszText: PWSTR(label.as_ptr() as *mut u16),
                cchTextMax: label.len() as i32,
                ..Default::default()
            };
            let inserted = SendMessageW(
                tab_hwnd,
                TCM_INSERTITEMW,
                Some(WPARAM(position)),
                Some(LPARAM(&mut item as *mut _ as isize)),
            )
            .0;
            if inserted < 0 {
                return Err(GuiError::Backend("TCM_INSERTITEMW failed".to_owned()));
            }
        }

        self.tab_pages.entry(tabs_id).or_default().push(page);
        let selected = self
            .widget_selected_indices
            .get(&tabs_id)
            .copied()
            .unwrap_or(0);
        self.apply_tab_selection(tabs_id, selected);
        self.layout_tab_pages(tabs_id)
    }

    /// Shows only the page at `index`; tab pages are child windows of the tab
    /// control, so page visibility is owned here rather than by the `Ui`
    /// layer (GTK's notebook behaves the same way).
    fn apply_tab_selection(&self, tabs_id: WidgetId, index: usize) {
        let Some(pages) = self.tab_pages.get(&tabs_id) else {
            return;
        };
        for (page_index, page_id) in pages.iter().enumerate() {
            if let Some(widget) = self.widgets.get(page_id) {
                unsafe {
                    let _ = ShowWindow(
                        widget.hwnd,
                        if page_index == index { SW_SHOW } else { SW_HIDE },
                    );
                }
            }
        }
    }

    /// Positions every page of a tab control inside its display area (below
    /// the tab strip). `Tabs` is not an automatic layout container, so pages
    /// are placed here instead of by `reflow_children`.
    fn layout_tab_pages(&self, tabs_id: WidgetId) -> GuiResult<()> {
        let Some(pages) = self.tab_pages.get(&tabs_id) else {
            return Ok(());
        };
        let Some(tab_hwnd) = self.widgets.get(&tabs_id).map(|widget| widget.hwnd) else {
            return Err(GuiError::WidgetNotFound(tabs_id.0));
        };

        let mut client = RECT::default();
        unsafe {
            GetClientRect(tab_hwnd, &mut client).map_err(|e| GuiError::Backend(e.to_string()))?;
        }
        let inset = unsafe { tab_strip_inset(tab_hwnd) };
        let x = 2;
        let y = inset;
        let width = (client.right - client.left - 4).max(1);
        let height = (client.bottom - inset - 2).max(1);

        for page_id in pages {
            if let Some(widget) = self.widgets.get(page_id) {
                unsafe {
                    let _ = SetWindowPos(
                        widget.hwnd,
                        Some(HWND(null_mut())),
                        x,
                        y,
                        width,
                        height,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }
        Ok(())
    }

    unsafe fn map_message_to_event(&mut self, msg: &MSG) -> Option<UiEvent> {
        const WM_COMMAND: u32 = 0x0111;
        const WM_KEYDOWN: u32 = 0x0100;
        const WM_SYSKEYDOWN: u32 = 0x0104;
        const WM_CLOSE: u32 = 0x0010;
        const WM_DESTROY: u32 = 0x0002;
        const WM_SIZE: u32 = 0x0005;
        const BN_CLICKED: u16 = 0;
        const CBN_SELCHANGE: u16 = 1;
        const LBN_SELCHANGE: u16 = 1;
        const LBN_DBLCLK: u16 = 3;
        const EN_CHANGE: u16 = 0x0300;

        if msg.message == WM_TASK_WAKE {
            return Some(UiEvent::TasksPending);
        }

        if msg.message == WM_CLOSE {
            if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                return Some(UiEvent::WindowClosed { widget_id });
            }
        }

        if msg.message == WM_DESTROY {
            if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                return Some(UiEvent::WindowClosed { widget_id });
            }
        }

        if msg.message == WM_BRIDGED_TEXT_SUBMIT {
            if let Some((widget_id, native)) = self.find_widget_by_hwnd(msg.hwnd) {
                if native.kind == WidgetKind::TextInput {
                    return Some(UiEvent::TextSubmitted {
                        widget_id,
                        text: window_text(msg.hwnd),
                    });
                }
            }
        }

        if msg.message == WM_BRIDGED_DATE_CHANGE {
            // `SysDateTimePick32` reports `DTN_DATETIMECHANGE`; read the
            // control's value so the event carries an ISO date.
            let picker_hwnd = HWND(msg.wParam.0 as *mut _);
            if let Some((widget_id, native)) = self.find_widget_by_hwnd(picker_hwnd) {
                if native.kind == WidgetKind::DatePicker {
                    if let Some(iso_date) = read_iso_date(picker_hwnd) {
                        self.date_values.insert(widget_id, iso_date.clone());
                        return Some(UiEvent::DateChanged { widget_id, iso_date });
                    }
                }
            }
            return None;
        }

        if msg.message == WM_BRIDGED_TAB_SELECT {
            // `SysTabControl32` selection changes are bridged from
            // `window_proc`'s `WM_NOTIFY`; wParam carries the tab handle.
            let tab_hwnd = HWND(msg.wParam.0 as *mut _);
            if let Some((widget_id, native)) = self.find_widget_by_hwnd(tab_hwnd) {
                if native.kind == WidgetKind::Tabs {
                    let index = unsafe {
                        SendMessageW(tab_hwnd, TCM_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0
                    };
                    if index >= 0 {
                        let index = index as usize;
                        self.widget_selected_indices.insert(widget_id, index);
                        self.apply_tab_selection(widget_id, index);
                        return Some(UiEvent::SelectionChanged {
                            widget_id,
                            selected: Some(index.to_string()),
                            index: Some(index),
                        });
                    }
                }
            }
            return None;
        }

        if msg.message == WM_BRIDGED_HSCROLL {
            // Trackbar scrolls are bridged from `window_proc`; lParam keeps
            // the trackbar handle so the slider widget can be resolved.
            const TBM_GETPOS: u32 = 0x0400;
            let source_hwnd = HWND(msg.lParam.0 as *mut _);
            if let Some((widget_id, native)) = self.find_widget_by_hwnd(source_hwnd) {
                if native.kind == WidgetKind::Slider {
                    let value = unsafe {
                        SendMessageW(source_hwnd, TBM_GETPOS, Some(WPARAM(0)), Some(LPARAM(0))).0
                    } as i32;
                    self.widget_values.insert(widget_id, value);
                    return Some(UiEvent::ValueChanged { widget_id, value });
                }
            }
            return None;
        }

        if msg.message == WM_BRIDGED_GRID_SELECT
            || msg.message == WM_BRIDGED_GRID_ACTIVATE
            || msg.message == WM_BRIDGED_GRID_EDIT_FINISHED
        {
            // DataGrid subclass bridge: wParam carries the clicked line index.
            if let Some((widget_id, kind)) = self.find_widget_by_hwnd(msg.hwnd) {
                let index = Some(msg.wParam.0);
                if msg.message == WM_BRIDGED_GRID_SELECT {
                    return Some(UiEvent::SelectionChanged {
                        widget_id,
                        selected: Some(edit_line_text(msg.hwnd, msg.wParam.0)),
                        index,
                    });
                }
                if msg.message == WM_BRIDGED_GRID_EDIT_FINISHED {
                    let mut new_value = String::new();
                    if kind.kind == WidgetKind::DataGrid {
                        let ptr = unsafe {
                            windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                                msg.hwnd,
                                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                            ) as *mut DataGridState
                        };
                        if !ptr.is_null() {
                            let state = unsafe { &*ptr };
                            new_value = state.model.value_at(msg.wParam.0, msg.lParam.0 as usize);
                        }
                    }
                    return Some(UiEvent::GridCellEditingFinished {
                        widget_id,
                        row: msg.wParam.0,
                        col: msg.lParam.0 as usize,
                        new_value,
                    });
                }
                return Some(UiEvent::Activated { widget_id, index });
            }
        }

        if matches!(
            msg.message,
            WM_BRIDGED_POINTER_DOWN
                | WM_BRIDGED_POINTER_MOVE
                | WM_BRIDGED_POINTER_UP
                | WM_BRIDGED_KEY_DOWN
                | WM_BRIDGED_KEY_UP
        ) {
            let (widget_id, native) = self.find_widget_by_hwnd(msg.hwnd)?;
            if native.kind != WidgetKind::Canvas {
                return None;
            }
            if matches!(msg.message, WM_BRIDGED_KEY_DOWN | WM_BRIDGED_KEY_UP) {
                let event_key = format!("U+{:04X}", msg.wParam.0 & 0xFFFF);
                let ctrl = GetAsyncKeyState(0x11) < 0;
                let shift = GetAsyncKeyState(0x10) < 0;
                let alt = GetAsyncKeyState(0x12) < 0;
                return Some(if msg.message == WM_BRIDGED_KEY_DOWN {
                    UiEvent::KeyDown {
                        widget_id,
                        key: event_key,
                        ctrl,
                        shift,
                        alt,
                    }
                } else {
                    UiEvent::KeyUp {
                        widget_id,
                        key: event_key,
                        ctrl,
                        shift,
                        alt,
                    }
                });
            }
            let x = (msg.lParam.0 as u32 & 0xFFFF) as i16 as f32;
            let y = ((msg.lParam.0 as u32 >> 16) & 0xFFFF) as i16 as f32;
            return Some(match msg.message {
                WM_BRIDGED_POINTER_DOWN => UiEvent::PointerDown {
                    widget_id,
                    x,
                    y,
                    button: msg.wParam.0 as u8,
                },
                WM_BRIDGED_POINTER_UP => UiEvent::PointerUp {
                    widget_id,
                    x,
                    y,
                    button: msg.wParam.0 as u8,
                },
                _ => UiEvent::PointerMove { widget_id, x, y },
            });
        }

        if msg.message == WM_BRIDGED_DROP {
            // WM_LBUTTONUP bridge: if a row drag is in progress and the
            // release happened over a drop target, hit-test the row and emit.
            if let Some((source_widget, source_indices)) = self.active_drag.take() {
                let target_hwnd = HWND(msg.lParam.0 as *mut _);
                if let Some((target_widget, _)) = self.find_widget_by_hwnd(target_hwnd) {
                    if self.row_drop_targets.contains(&target_widget) {
                        let x = (msg.wParam.0 & 0xFFFF) as i32;
                        let y = ((msg.wParam.0 >> 16) & 0xFFFF) as i32;
                        let target_index = list_box_item_from_point(target_hwnd, x, y).unwrap_or(0);
                        let _ = source_widget;
                        return Some(UiEvent::Dropped {
                            widget_id: target_widget,
                            target_index,
                            source_indices,
                        });
                    }
                }
            }
            return None;
        }

        if msg.message == WM_SIZE {
            if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                let width = (msg.lParam.0 as u32 & 0xFFFF) as i32;
                let height = ((msg.lParam.0 as u32 >> 16) & 0xFFFF) as i32;
                // Automatic layout follows native resizes so auto-stacked
                // children and content-sized containers stay correct.
                let _ = self.reflow_from(widget_id);
                // Resizing moved any tab controls; realign their pages.
                let tab_ids: Vec<WidgetId> = self.tab_pages.keys().copied().collect();
                for tabs_id in tab_ids {
                    let _ = self.layout_tab_pages(tabs_id);
                }
                return Some(UiEvent::WindowResized {
                    widget_id,
                    width,
                    height,
                });
            }
        }

        if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
            let key_code = (msg.wParam.0 & 0xFFFF) as u16;
            let ctrl = GetAsyncKeyState(0x11) < 0;
            let alt = GetAsyncKeyState(0x12) < 0;
            let shift = GetAsyncKeyState(0x10) < 0;
            let binding = ShortcutBinding {
                key_code,
                ctrl,
                alt,
                shift,
            };
            if let Some((menu_id, item_id)) = self.menu_shortcuts.get(&binding) {
                return Some(UiEvent::MenuItemSelected {
                    menu_id: *menu_id,
                    item_id: *item_id,
                });
            }
        }

        if msg.message != WM_COMMAND && msg.message != WM_BRIDGED_COMMAND {
            return None;
        }

        let command_id = (msg.wParam.0 & 0xFFFF) as u16;
        if let Some((menu_id, item_id)) = self.menu_commands.get(&command_id) {
            return Some(UiEvent::MenuItemSelected {
                menu_id: *menu_id,
                item_id: *item_id,
            });
        }

        let notification_code = ((msg.wParam.0 >> 16) & 0xFFFF) as u16;
        let source_hwnd = HWND(msg.lParam.0 as *mut _);
        if source_hwnd.0.is_null() {
            return None;
        }

        let (widget_id, native) = self.find_widget_by_hwnd(source_hwnd)?;

        match native.kind {
            WidgetKind::Button if notification_code == BN_CLICKED => {
                Some(UiEvent::Clicked { widget_id })
            }
            WidgetKind::FileChooserDialog if notification_code == BN_CLICKED => {
                let selected = choose_file_with_dialog(source_hwnd);
                Some(UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    index: None,
                })
            }
            WidgetKind::AlertDialog if notification_code == BN_CLICKED => {
                let level = self
                    .alert_levels
                    .get(&widget_id)
                    .copied()
                    .unwrap_or(AlertLevel::Info);
                show_alert_dialog(source_hwnd, &window_text(source_hwnd), level);
                None
            }
            WidgetKind::Checkbox if notification_code == BN_CLICKED => {
                let state =
                    SendMessageW(source_hwnd, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0)));
                Some(UiEvent::Toggled {
                    widget_id,
                    checked: state.0 == BST_CHECKED as isize,
                })
            }
            WidgetKind::RadioButton if notification_code == BN_CLICKED => {
                let state =
                    SendMessageW(source_hwnd, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0)));
                Some(UiEvent::Toggled {
                    widget_id,
                    checked: state.0 == BST_CHECKED as isize,
                })
            }
            WidgetKind::TextInput if notification_code == EN_CHANGE => Some(UiEvent::TextChanged {
                widget_id,
                text: window_text(source_hwnd),
            }),
            WidgetKind::TextArea if notification_code == EN_CHANGE => Some(UiEvent::TextChanged {
                widget_id,
                text: from_multiline_text(&window_text(source_hwnd)),
            }),
            WidgetKind::SpinBox if notification_code == EN_CHANGE => {
                let value = window_text(source_hwnd).trim().parse::<i32>().unwrap_or(0);
                Some(UiEvent::ValueChanged { widget_id, value })
            }
            WidgetKind::VulkanCanvas => None,
            WidgetKind::ComboBox if notification_code == CBN_SELCHANGE => {
                const CB_GETCURSEL: u32 = 0x0147;
                let index =
                    SendMessageW(source_hwnd, CB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0
                        as i32;
                Some(UiEvent::SelectionChanged {
                    widget_id,
                    selected: Some(window_text(source_hwnd)),
                    index: (index >= 0).then_some(index as usize),
                })
            }
            WidgetKind::LinkLabel if notification_code == BN_CLICKED => {
                let url = self
                    .link_urls
                    .get(&widget_id)
                    .cloned()
                    .filter(|value| !value.is_empty())
                    .or_else(|| self.link_texts.get(&widget_id).cloned())
                    .unwrap_or_else(|| window_text(source_hwnd));
                Some(UiEvent::LinkActivated { widget_id, url })
            }
            WidgetKind::DataList | WidgetKind::ListView | WidgetKind::TreeView
                if notification_code == LBN_DBLCLK
                    && self.row_drag_sources.contains(&widget_id) =>
            {
                // Listbox-based first cut: double-click picks up the selected
                // rows; the drop lands on WM_LBUTTONUP over a drop target.
                let indices = list_box_selected_indices(source_hwnd);
                if indices.is_empty() {
                    None
                } else {
                    self.active_drag = Some((widget_id, indices.clone()));
                    Some(UiEvent::DragStarted { widget_id, indices })
                }
            }
            WidgetKind::DataList | WidgetKind::ListView | WidgetKind::TreeView
                if notification_code == LBN_DBLCLK =>
            {
                // Non-drag-source double-click activates the row.
                let (_, index) = list_box_selection(source_hwnd);
                Some(UiEvent::Activated { widget_id, index })
            }
            WidgetKind::DataList | WidgetKind::ListView | WidgetKind::TreeView
                if notification_code == LBN_SELCHANGE =>
            {
                const LBS_MULTIPLESEL: u32 = 0x0008;
                let style = GetWindowLongW(source_hwnd, GWL_STYLE) as u32;
                if style & LBS_MULTIPLESEL != 0 {
                    let indices = list_box_selected_indices(source_hwnd);
                    Some(UiEvent::MultiSelectionChanged { widget_id, indices })
                } else {
                    let (selected, index) = list_box_selection(source_hwnd);
                    Some(UiEvent::SelectionChanged {
                        widget_id,
                        selected,
                        index,
                    })
                }
            }
            _ => None,
        }
    }

    fn find_widget_by_hwnd(&self, hwnd: HWND) -> Option<(WidgetId, NativeWidget)> {
        self.widgets.iter().find_map(|(widget_id, native)| {
            if native.hwnd == hwnd {
                Some((*widget_id, *native))
            } else {
                None
            }
        })
    }
}

fn parse_shortcut_binding(shortcut: &str) -> Option<ShortcutBinding> {
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut key_code: Option<u16> = None;

    for token in shortcut
        .split('+')
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            other => {
                let code = match other {
                    "enter" | "return" => 0x0D,
                    "esc" | "escape" => 0x1B,
                    "tab" => 0x09,
                    "space" => 0x20,
                    "del" | "delete" => 0x2E,
                    _ if other.len() == 1 => other.as_bytes()[0].to_ascii_uppercase() as u16,
                    _ => {
                        let upper = other.to_ascii_uppercase();
                        if let Some(number) = upper.strip_prefix('F') {
                            if let Ok(value) = number.parse::<u16>() {
                                if (1..=24).contains(&value) {
                                    0x70 + (value - 1)
                                } else {
                                    return None;
                                }
                            } else {
                                return None;
                            }
                        } else {
                            return None;
                        }
                    }
                };
                key_code = Some(code);
            }
        }
    }

    Some(ShortcutBinding {
        key_code: key_code?,
        ctrl,
        alt,
        shift,
    })
}

unsafe fn list_box_selected_indices(hwnd: HWND) -> Vec<usize> {
    const LB_GETSELCOUNT: u32 = 0x0190;
    const LB_GETSELITEMS: u32 = 0x0191;

    let count = SendMessageW(hwnd, LB_GETSELCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0 as i32;
    if count <= 0 {
        return Vec::new();
    }

    let mut buffer = vec![0i32; count as usize];
    SendMessageW(
        hwnd,
        LB_GETSELITEMS,
        Some(WPARAM(count as usize)),
        Some(LPARAM(buffer.as_mut_ptr() as isize)),
    );
    buffer.into_iter().map(|value| value as usize).collect()
}

/// Hit-tests client coordinates against a listbox, returning the row index.
unsafe fn list_box_item_from_point(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    const LB_ITEMFROMPOINT: u32 = 0x0199;

    let packed = ((x as u16) as usize) | (((y as u16) as usize) << 16);
    let index = SendMessageW(
        hwnd,
        LB_ITEMFROMPOINT,
        Some(WPARAM(0)),
        Some(LPARAM(packed as isize)),
    )
    .0 as i32;
    (index >= 0).then_some(index as usize)
}

unsafe fn list_box_selection(hwnd: HWND) -> (Option<String>, Option<usize>) {
    const LB_GETCURSEL: u32 = 0x0188;
    const LB_GETTEXTLEN: u32 = 0x018A;
    const LB_GETTEXT: u32 = 0x0189;

    let index = SendMessageW(hwnd, LB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0 as i32;
    if index < 0 {
        return (None, None);
    }

    let length = SendMessageW(
        hwnd,
        LB_GETTEXTLEN,
        Some(WPARAM(index as usize)),
        Some(LPARAM(0)),
    )
    .0 as usize;
    let mut buffer = vec![0u16; length + 1];
    SendMessageW(
        hwnd,
        LB_GETTEXT,
        Some(WPARAM(index as usize)),
        Some(LPARAM(buffer.as_mut_ptr() as isize)),
    );
    (
        Some(String::from_utf16_lossy(&buffer[..length])),
        Some(index as usize),
    )
}

/// Subclasses a text input so pressing Enter emits `TextSubmitted` through
/// `WM_BRIDGED_TEXT_SUBMIT` while all other messages pass through untouched.
unsafe fn install_text_input_subclass(hwnd: HWND) {
    let original = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
    SetWindowLongPtrW(
        hwnd,
        GWLP_WNDPROC,
        edit_subclass_proc as *const () as usize as isize,
    );
    let _ = SetPropW(
        hwnd,
        w!("NGRS_ORIG_PROC"),
        Some(HANDLE(original as usize as *mut core::ffi::c_void)),
    );
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_KEYDOWN: u32 = 0x0100;
    if msg == WM_KEYDOWN && wparam.0 == VK_RETURN {
        let _ = PostMessageW(Some(hwnd), WM_BRIDGED_TEXT_SUBMIT, WPARAM(0), LPARAM(0));
        // Swallow Enter so the control doesn't beep; the submit event
        // carries the text and the backend maps it to `TextSubmitted`.
        return LRESULT(0);
    }

    let original = GetPropW(hwnd, w!("NGRS_ORIG_PROC"));
    if original.0.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let original_fn: WNDPROC = Some(std::mem::transmute::<
        usize,
        unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    >(original.0 as usize));
    CallWindowProcW(original_fn, hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn grid_editor_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_KEYDOWN: u32 = 0x0100;
    const VK_RETURN: usize = 0x0D;
    const VK_ESCAPE: usize = 0x1B;
    const WM_KILLFOCUS: u32 = 0x0008;

    if msg == WM_KEYDOWN && wparam.0 == VK_RETURN {
        let parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(parent),
            WM_BRIDGED_GRID_EDIT_FINISHED,
            wparam,
            lparam,
        );
        return LRESULT(0);
    }
    if msg == WM_KEYDOWN && wparam.0 == VK_ESCAPE {
        let parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(parent),
            WM_BRIDGED_GRID_EDIT_CANCELED,
            wparam,
            lparam,
        );
        return LRESULT(0);
    }
    if msg == WM_KILLFOCUS {
        let parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(parent),
            WM_BRIDGED_GRID_EDIT_FINISHED,
            wparam,
            lparam,
        );
    }

    let original = windows::Win32::UI::WindowsAndMessaging::GetPropW(hwnd, w!("NGRS_ORIG_PROC"));
    if original.0.is_null() {
        return windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let original_proc: windows::Win32::UI::WindowsAndMessaging::WNDPROC =
        std::mem::transmute(original.0);
    windows::Win32::UI::WindowsAndMessaging::CallWindowProcW(
        original_proc,
        hwnd,
        msg,
        wparam,
        lparam,
    )
}

/// Subclasses a read-only multiline DataGrid EDIT so clicks report the
/// clicked row: `WM_LBUTTONUP` → `WM_BRIDGED_GRID_SELECT` (SelectionChanged)
/// and `WM_LBUTTONDBLCLK` → `WM_BRIDGED_GRID_ACTIVATE` (Activated); the line
/// index is carried in wParam. All other messages pass through untouched.
#[allow(dead_code)]
unsafe fn install_data_grid_subclass(hwnd: HWND) {
    let original = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
    SetWindowLongPtrW(
        hwnd,
        GWLP_WNDPROC,
        data_grid_subclass_proc as *const () as usize as isize,
    );
    let _ = SetPropW(
        hwnd,
        w!("NGRS_ORIG_PROC"),
        Some(HANDLE(original as usize as *mut core::ffi::c_void)),
    );
}

#[allow(dead_code)]
unsafe extern "system" fn data_grid_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    if msg == WM_LBUTTONUP || msg == WM_LBUTTONDBLCLK {
        let x = (lparam.0 as u32 & 0xFFFF) as i32;
        let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i32;
        if let Some(line) = edit_line_at(hwnd, x, y) {
            let message = if msg == WM_LBUTTONUP {
                WM_BRIDGED_GRID_SELECT
            } else {
                WM_BRIDGED_GRID_ACTIVATE
            };
            let _ = PostMessageW(Some(hwnd), message, WPARAM(line), LPARAM(0));
        }
    }

    let original = GetPropW(hwnd, w!("NGRS_ORIG_PROC"));
    if original.0.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let original_fn: WNDPROC = Some(std::mem::transmute::<
        usize,
        unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    >(original.0 as usize));
    CallWindowProcW(original_fn, hwnd, msg, wparam, lparam)
}

/// Resolves a client-coordinate click in a multiline EDIT to its line index.
#[allow(dead_code)]
unsafe fn edit_line_at(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    const EM_CHARFROMPOS: u32 = 0x00D7;
    const EM_LINEFROMCHAR: u32 = 0x00C9;
    let packed = ((x as u32 & 0xFFFF) | ((y as u32 & 0xFFFF) << 16)) as isize;
    let char_index =
        SendMessageW(hwnd, EM_CHARFROMPOS, Some(WPARAM(0)), Some(LPARAM(packed))).0 as i32;
    if char_index < 0 {
        return None;
    }
    let line = SendMessageW(
        hwnd,
        EM_LINEFROMCHAR,
        Some(WPARAM(char_index as usize)),
        Some(LPARAM(0)),
    )
    .0 as i32;
    (line >= 0).then_some(line as usize)
}

/// Reads the text of a multiline EDIT line (first column of a DataGrid row).
unsafe fn edit_line_text(hwnd: HWND, line: usize) -> String {
    const EM_LINEINDEX: u32 = 0x00BB;
    const EM_LINELENGTH: u32 = 0x00C1;
    const EM_GETLINE: u32 = 0x00C4;
    let line_start = SendMessageW(hwnd, EM_LINEINDEX, Some(WPARAM(line)), Some(LPARAM(0))).0 as i32;
    if line_start < 0 {
        return String::new();
    }
    let length = SendMessageW(
        hwnd,
        EM_LINELENGTH,
        Some(WPARAM(line_start as usize)),
        Some(LPARAM(0)),
    )
    .0 as usize;
    let mut buffer = vec![0u16; length + 1];
    buffer[0] = length as u16;
    let copied = SendMessageW(
        hwnd,
        EM_GETLINE,
        Some(WPARAM(line)),
        Some(LPARAM(buffer.as_mut_ptr() as isize)),
    )
    .0 as usize;
    String::from_utf16_lossy(&buffer[..copied.min(length)])
}

unsafe fn window_text(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }

    let mut buffer = vec![0u16; (len as usize) + 1];
    let copied = GetWindowTextW(hwnd, &mut buffer);
    String::from_utf16_lossy(&buffer[..copied as usize])
}

unsafe fn top_level_window(mut hwnd: HWND) -> HWND {
    loop {
        let parent = GetParent(hwnd).unwrap_or(HWND(null_mut()));
        if parent.0.is_null() {
            return hwnd;
        }
        hwnd = parent;
    }
}

unsafe fn choose_file_with_dialog(owner_hint: HWND) -> Option<String> {
    let owner = top_level_window(owner_hint);
    let mut file_buffer = vec![0u16; 4096];
    let filter: Vec<u16> = "All Files\0*.*\0\0".encode_utf16().collect();

    let mut open = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFile: PWSTR(file_buffer.as_mut_ptr()),
        nMaxFile: file_buffer.len() as u32,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };

    if !GetOpenFileNameW(&mut open).as_bool() {
        return None;
    }

    let len = file_buffer
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(0);
    if len == 0 {
        return None;
    }

    Some(String::from_utf16_lossy(&file_buffer[..len]))
}

unsafe fn show_alert_dialog(owner_hint: HWND, message: &str, level: AlertLevel) {
    let owner = top_level_window(owner_hint);
    let text = if message.trim().is_empty() {
        "Alert".to_owned()
    } else {
        message.to_owned()
    };
    let title = match level {
        AlertLevel::Info => "Information",
        AlertLevel::Warning => "Warning",
        AlertLevel::Error => "Error",
    };
    let icon = match level {
        AlertLevel::Info => MB_ICONINFORMATION,
        AlertLevel::Warning => MB_ICONWARNING,
        AlertLevel::Error => MB_ICONERROR,
    };

    let text_w = to_wide(&text);
    let title_w = to_wide(title);
    let _ = MessageBoxW(
        Some(owner),
        PCWSTR(text_w.as_ptr()),
        PCWSTR(title_w.as_ptr()),
        MB_OK | icon,
    );
}

unsafe extern "system" fn data_grid_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_PAINT: u32 = 0x000F;
    const WM_DESTROY: u32 = 0x0002;
    const WM_VSCROLL: u32 = 0x0115;
    const WM_HSCROLL: u32 = 0x0114;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_SIZE: u32 = 0x0005;
    const WM_MOUSEWHEEL: u32 = 0x020A;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA};

    if msg == WM_GETOBJECT && lparam.0 as i32 == OBJID_CLIENT.0 {
        if let Some(snapshot) = read_a11y_snapshot(hwnd) {
            let accessible: IAccessible = NgrsAccessible::from_snapshot(snapshot, hwnd).into();
            return LresultFromObject(&IAccessible::IID, wparam, &accessible);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    if msg == WM_SIZE {
        let width = (lparam.0 & 0xFFFF) as u32;
        let height = ((lparam.0 >> 16) & 0xFFFF) as u32;

        use windows::Win32::UI::Controls::SetScrollInfo;
        use windows::Win32::UI::WindowsAndMessaging::{SB_HORZ, SB_VERT, SCROLLINFO, SIF_PAGE};
        let mut si = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_PAGE,
            ..Default::default()
        };
        si.nPage = height;
        unsafe {
            SetScrollInfo(hwnd, SB_VERT, &si, true);
        }
        si.nPage = width;
        unsafe {
            SetScrollInfo(hwnd, SB_HORZ, &si, true);
        }
        return LRESULT(0);
    }

    if msg == WM_VSCROLL || msg == WM_HSCROLL {
        use windows::Win32::UI::Controls::SetScrollInfo;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetScrollInfo, SB_HORZ, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBTRACK,
            SB_VERT, SCROLLINFO, SIF_ALL, SIF_POS,
        };
        let sb_type = if msg == WM_VSCROLL { SB_VERT } else { SB_HORZ };
        let request = (wparam.0 & 0xFFFF) as i32;
        let mut si = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_ALL,
            ..Default::default()
        };
        unsafe {
            let _ = GetScrollInfo(hwnd, sb_type, &mut si);
        }

        let mut pos = si.nPos;
        match windows::Win32::UI::WindowsAndMessaging::SCROLLBAR_COMMAND(request) {
            SB_LINEUP => pos -= 24, // Assuming uniform step for both for now
            SB_LINEDOWN => pos += 24,
            SB_PAGEUP => pos -= si.nPage as i32,
            SB_PAGEDOWN => pos += si.nPage as i32,
            SB_THUMBTRACK => pos = si.nTrackPos,
            _ => {}
        }

        let max_pos = (si.nMax - si.nPage as i32 + 1).max(0);
        pos = pos.clamp(si.nMin, max_pos);

        if pos != si.nPos {
            si.fMask = SIF_POS;
            si.nPos = pos;
            unsafe {
                SetScrollInfo(hwnd, sb_type, &si, true);
            }

            // For now, redraw everything instead of ScrollWindowEx to avoid artifacting
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
        }
        return LRESULT(0);
    }

    if msg == WM_MOUSEWHEEL {
        let delta = ((wparam.0 >> 16) as i16) as i32;
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(hwnd),
            WM_VSCROLL,
            windows::Win32::Foundation::WPARAM(if delta > 0 { 0 } else { 1 }),
            windows::Win32::Foundation::LPARAM(0),
        );
        return LRESULT(0);
    }

    if msg == WM_PAINT {
        let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
        let hdc = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
        if !ptr.is_null() {
            let state = &*ptr;
            let model = &state.model;
            let row_height = 24;
            let col_width = 120;

            use windows::Win32::UI::WindowsAndMessaging::{GetScrollPos, SB_HORZ, SB_VERT};
            let scroll_x = GetScrollPos(hwnd, SB_HORZ);
            let scroll_y = GetScrollPos(hwnd, SB_VERT);

            let max_rows = model.row_count();
            let max_cols = model.col_count();

            let r_start = (scroll_y / row_height).max(0) as usize;
            let r_end = (((scroll_y + (ps.rcPaint.bottom - ps.rcPaint.top)) / row_height) + 1)
                .max(0) as usize;
            let c_start = (scroll_x / col_width).max(0) as usize;
            let c_end = (((scroll_x + (ps.rcPaint.right - ps.rcPaint.left)) / col_width) + 1).max(0)
                as usize;

            let r_start = r_start.min(max_rows);
            let r_end = r_end.min(max_rows);
            let c_start = c_start.min(max_cols);
            let c_end = c_end.min(max_cols);

            let draw_cell = |r: usize, c: usize, is_frozen_r: bool, is_frozen_c: bool| {
                let y = if is_frozen_r {
                    r as i32 * row_height
                } else {
                    (r as i32 * row_height) - scroll_y
                };
                let x = if is_frozen_c {
                    c as i32 * col_width
                } else {
                    (c as i32 * col_width) - scroll_x
                };

                if !is_frozen_r && y < (state.frozen_rows as i32 * row_height) {
                    return;
                }
                if !is_frozen_c && x < (state.frozen_cols as i32 * col_width) {
                    return;
                }
                let attr = model.get_attr(r, c).unwrap_or_default();
                let is_selected = state.selection.contains(&(r, c));

                let mut rect = RECT {
                    left: x,
                    top: y,
                    right: x + col_width,
                    bottom: y + row_height,
                };
                let text = model.value_at(r, c);
                let mut text_w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();

                let bg_color = if is_selected {
                    0x00FFD7B3 // Light blue in BGR format
                } else if is_frozen_r || is_frozen_c {
                    0x00EEEEEE
                } else if let Some(color) = &attr.bg_color {
                    (color.b as u32) << 16 | (color.g as u32) << 8 | (color.r as u32)
                } else {
                    0x00FFFFFF
                };

                let text_color = if let Some(color) = &attr.text_color {
                    (color.b as u32) << 16 | (color.g as u32) << 8 | (color.r as u32)
                } else {
                    0x00000000
                };

                let brush = windows::Win32::Graphics::Gdi::CreateSolidBrush(
                    windows::Win32::Foundation::COLORREF(bg_color),
                );
                windows::Win32::Graphics::Gdi::FillRect(hdc, &rect as *const _, brush);
                let _ = windows::Win32::Graphics::Gdi::DeleteObject(
                    windows::Win32::Graphics::Gdi::HGDIOBJ(brush.0),
                );

                windows::Win32::Graphics::Gdi::SetTextColor(
                    hdc,
                    windows::Win32::Foundation::COLORREF(text_color),
                );
                windows::Win32::Graphics::Gdi::SetBkMode(
                    hdc,
                    windows::Win32::Graphics::Gdi::TRANSPARENT,
                );

                let mut hfont: Option<windows::Win32::Graphics::Gdi::HFONT> = None;
                let mut old_font = windows::Win32::Graphics::Gdi::HGDIOBJ::default();
                if attr.font_bold || attr.font_italic || attr.font_size.is_some() {
                    let weight = if attr.font_bold { 700 } else { 400 };
                    let italic = if attr.font_italic { 1 } else { 0 };
                    let size = attr.font_size.unwrap_or(14) as i32;
                    let height = -(size * 4 / 3);
                    let font = windows::Win32::Graphics::Gdi::CreateFontW(
                        height,
                        0,
                        0,
                        0,
                        weight,
                        italic,
                        0,
                        0,
                        windows::Win32::Graphics::Gdi::FONT_CHARSET(0),
                        windows::Win32::Graphics::Gdi::FONT_OUTPUT_PRECISION(0),
                        windows::Win32::Graphics::Gdi::FONT_CLIP_PRECISION(0),
                        windows::Win32::Graphics::Gdi::FONT_QUALITY(0),
                        0,
                        windows::core::PCWSTR(std::ptr::null()),
                    );
                    hfont = Some(font);
                    old_font = windows::Win32::Graphics::Gdi::SelectObject(
                        hdc,
                        windows::Win32::Graphics::Gdi::HGDIOBJ(font.0),
                    );
                }

                let mut dt_flags = windows::Win32::Graphics::Gdi::DT_SINGLELINE.0
                    | windows::Win32::Graphics::Gdi::DT_VCENTER.0;
                match attr
                    .alignment
                    .unwrap_or(crate::widgets::TextAlignment::Left)
                {
                    crate::widgets::TextAlignment::Left => {
                        dt_flags |= windows::Win32::Graphics::Gdi::DT_LEFT.0;
                        rect.left += 4;
                    }
                    crate::widgets::TextAlignment::Center => {
                        dt_flags |= windows::Win32::Graphics::Gdi::DT_CENTER.0;
                    }
                    crate::widgets::TextAlignment::Right => {
                        dt_flags |= windows::Win32::Graphics::Gdi::DT_RIGHT.0;
                        rect.right -= 4;
                    }
                }

                windows::Win32::Graphics::Gdi::DrawTextW(
                    hdc,
                    &mut text_w,
                    &mut rect as *mut _,
                    windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(dt_flags),
                );

                if let Some(font) = hfont {
                    windows::Win32::Graphics::Gdi::SelectObject(hdc, old_font);
                    let _ = windows::Win32::Graphics::Gdi::DeleteObject(
                        windows::Win32::Graphics::Gdi::HGDIOBJ(font.0),
                    );
                }

                let _ = windows::Win32::Graphics::Gdi::MoveToEx(hdc, x, y, None);
                let _ = windows::Win32::Graphics::Gdi::LineTo(hdc, x + col_width, y);
                let _ = windows::Win32::Graphics::Gdi::MoveToEx(hdc, x, y, None);
                let _ = windows::Win32::Graphics::Gdi::LineTo(hdc, x, y + row_height);
            };

            for r in r_start..r_end {
                for c in c_start..c_end {
                    draw_cell(r, c, false, false);
                }
            }

            for r in r_start..r_end {
                for c in 0..state.frozen_cols {
                    if c < max_cols {
                        draw_cell(r, c, false, true);
                    }
                }
            }

            for r in 0..state.frozen_rows {
                if r < max_rows {
                    for c in c_start..c_end {
                        draw_cell(r, c, true, false);
                    }
                }
            }

            for r in 0..state.frozen_rows {
                for c in 0..state.frozen_cols {
                    if r < max_rows && c < max_cols {
                        draw_cell(r, c, true, true);
                    }
                }
            }
        }

        let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
        return LRESULT(0);
    }

    if msg == WM_LBUTTONDOWN {
        use windows::Win32::UI::WindowsAndMessaging::{GetScrollPos, SB_HORZ, SB_VERT};
        let scroll_x = GetScrollPos(hwnd, SB_HORZ);
        let scroll_y = GetScrollPos(hwnd, SB_VERT);
        let x = ((lparam.0 as u32) & 0xFFFF) as i32 + scroll_x;
        let y = (((lparam.0 as u32) >> 16) & 0xFFFF) as i32 + scroll_y;
        let r = (y / 24) as usize;
        let c = (x / 120) as usize;
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(hwnd),
            WM_BRIDGED_GRID_SELECT,
            windows::Win32::Foundation::WPARAM(r),
            windows::Win32::Foundation::LPARAM(c as isize),
        );
    }

    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    if msg == WM_LBUTTONDBLCLK {
        use windows::Win32::UI::WindowsAndMessaging::{GetScrollPos, SB_HORZ, SB_VERT};
        let scroll_x = GetScrollPos(hwnd, SB_HORZ);
        let scroll_y = GetScrollPos(hwnd, SB_VERT);
        let x = ((lparam.0 as u32) & 0xFFFF) as i32 + scroll_x;
        let y = (((lparam.0 as u32) >> 16) & 0xFFFF) as i32 + scroll_y;
        let r = (y / 24) as usize;
        let c = (x / 120) as usize;

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
        if !ptr.is_null() {
            let state = &mut *ptr;
            if let Some(crate::widgets::GridCellEditor::Text) = state.model.get_editor(r, c) {
                // Determine if we clicked a frozen cell
                let is_frozen_r = r < state.frozen_rows;
                let is_frozen_c = c < state.frozen_cols;

                let rect_x = if is_frozen_c {
                    c as i32 * 120
                } else {
                    (c as i32 * 120) - scroll_x
                };
                let rect_y = if is_frozen_r {
                    r as i32 * 24
                } else {
                    (r as i32 * 24) - scroll_y
                };

                let hinst = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
                    .unwrap_or_default();
                let text = state.model.value_at(r, c);
                let text_w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();

                use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
                use windows::Win32::UI::WindowsAndMessaging::{
                    CreateWindowExW, SetPropW, SetWindowLongPtrW, GWLP_WNDPROC, WS_BORDER,
                    WS_CHILD, WS_VISIBLE,
                };
                let edit_hwnd = CreateWindowExW(
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                    w!("EDIT"),
                    windows::core::PCWSTR(text_w.as_ptr()),
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
                    rect_x,
                    rect_y,
                    120,
                    24,
                    Some(hwnd),
                    None,
                    Some(windows::Win32::Foundation::HINSTANCE(hinst.0)),
                    None,
                )
                .unwrap_or_default();

                if !edit_hwnd.is_invalid() {
                    let original = GetWindowLongPtrW(edit_hwnd, GWLP_WNDPROC);
                    SetWindowLongPtrW(
                        edit_hwnd,
                        GWLP_WNDPROC,
                        grid_editor_subclass_proc as *const () as usize as isize,
                    );
                    let _ = SetPropW(
                        edit_hwnd,
                        w!("NGRS_ORIG_PROC"),
                        Some(windows::Win32::Foundation::HANDLE(
                            original as usize as *mut core::ffi::c_void,
                        )),
                    );

                    state.active_editor = Some((r, c, edit_hwnd));
                    let _ = SetFocus(Some(edit_hwnd));
                }
            } else {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_GRID_ACTIVATE,
                    windows::Win32::Foundation::WPARAM(r),
                    windows::Win32::Foundation::LPARAM(c as isize),
                );
            }
        }
    }

    if msg == WM_BRIDGED_GRID_EDIT_FINISHED || msg == WM_BRIDGED_GRID_EDIT_CANCELED {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
        if !ptr.is_null() {
            let state = &mut *ptr;
            if let Some((r, c, edit_hwnd)) = state.active_editor.take() {
                if msg == WM_BRIDGED_GRID_EDIT_FINISHED {
                    let len =
                        windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(edit_hwnd);
                    if len >= 0 {
                        let mut buf = vec![0u16; (len + 1) as usize];
                        windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(
                            edit_hwnd, &mut buf,
                        );
                        let val = String::from_utf16_lossy(&buf[..len as usize]);
                        state.model.set_value_at(r, c, val);
                        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                            Some(hwnd),
                            WM_BRIDGED_GRID_EDIT_FINISHED,
                            windows::Win32::Foundation::WPARAM(r),
                            windows::Win32::Foundation::LPARAM(c as isize),
                        );
                    }
                }
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(edit_hwnd);
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
            }
        }
    }

    if msg == WM_DESTROY {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
        if !ptr.is_null() {
            let _ = Box::from_raw(ptr);
        }
        drop_a11y_snapshot(hwnd);
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Ui;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Accessibility::AccessibleObjectFromWindow;

    fn query_accessible(hwnd: HWND) -> IAccessible {
        let mut raw: *mut core::ffi::c_void = null_mut();
        unsafe {
            AccessibleObjectFromWindow(hwnd, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw)
                .expect("AccessibleObjectFromWindow");
        }
        assert!(
            !raw.is_null(),
            "WM_GETOBJECT must serve an accessible object"
        );
        unsafe { IAccessible::from_raw(raw) }
    }

    fn acc_name(object: &IAccessible, child: &VARIANT) -> String {
        unsafe { object.get_accName(child).expect("get_accName") }.to_string()
    }

    fn acc_description(object: &IAccessible, child: &VARIANT) -> String {
        unsafe {
            object
                .get_accDescription(child)
                .expect("get_accDescription")
        }
        .to_string()
    }

    fn acc_role(object: &IAccessible, child: &VARIANT) -> Option<i32> {
        let role = unsafe { object.get_accRole(child).expect("get_accRole") };
        variant_i4_value(&role)
    }

    fn acc_state(object: &IAccessible, child: &VARIANT) -> i32 {
        let state = unsafe { object.get_accState(child).expect("get_accState") };
        variant_i4_value(&state).expect("state flags")
    }

    fn has_default_action(object: &IAccessible, child: &VARIANT) -> bool {
        unsafe { object.get_accDefaultAction(child).is_ok() }
    }

    /// Smoke evidence for B-206: a named backend-owned widget answers MSAA
    /// queries with the shared CAP-001 metadata, and standard controls report
    /// the typed capability error instead of a silent no-op.
    #[test]
    fn accessible_object_exposes_shared_metadata() {
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

        let backend = Win32Backend::new("NgrsA11ySmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("A11y smoke"))
            .expect("window should be created");
        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");
        ui.attach(window, canvas).expect("attach should succeed");
        ui.set_accessible_name(canvas, "Live chart")
            .expect("accessible name should apply");
        ui.set_accessible_description(canvas, "Renders throughput over time")
            .expect("accessible description should apply");
        ui.show(window).expect("show should succeed");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let canvas_hwnd = ui.backend().widgets.get(&canvas).expect("canvas").hwnd;

        // Backend-owned windows answer WM_GETOBJECT from the shared model.
        let self_child = variant_i4(0);
        let accessible = query_accessible(canvas_hwnd);
        assert_eq!(acc_name(&accessible, &self_child), "Live chart");
        assert_eq!(
            acc_description(&accessible, &self_child),
            "Renders throughput over time"
        );
        assert_eq!(
            acc_role(&accessible, &self_child),
            Some(msaa_role(AccessibleRole::Canvas))
        );
        let flags = acc_state(&accessible, &self_child);
        assert_eq!(flags & STATE_SYSTEM_UNAVAILABLE, 0);
        assert_ne!(flags & STATE_SYSTEM_FOCUSABLE, 0);
        assert!(
            !has_default_action(&accessible, &self_child),
            "Canvas declares no default action"
        );
        drop(accessible);

        // Windows without an explicit name fall back to the window text.
        let window_object = query_accessible(window_hwnd);
        assert_eq!(acc_name(&window_object, &self_child), "A11y smoke");
        drop(window_object);

        // State changes are visible to the next query (the snapshot is live).
        ui.set_enabled(canvas, false)
            .expect("disable should succeed");
        let disabled = query_accessible(canvas_hwnd);
        let flags = acc_state(&disabled, &self_child);
        assert_ne!(
            flags & STATE_SYSTEM_UNAVAILABLE,
            0,
            "disabled widgets announce as unavailable"
        );
        drop(disabled);

        // Standard controls keep the system object and report the typed
        // capability error instead of silently ignoring the request.
        let button = ui
            .create(WidgetKind::Button, Some("Save"))
            .expect("button should be created");
        let err = ui
            .set_accessible_name(button, "Save document")
            .expect_err("standard controls are tracked in B-209");
        assert!(matches!(err, GuiError::UnsupportedCapability(_)));

        ui.remove(canvas).ok();
        ui.remove(window).ok();

        if initialized {
            unsafe { CoUninitialize() };
        }
    }

    /// Runtime evidence for B-213: every attached page owns a tab-strip item,
    /// inactive pages stay hidden, `set_selected_index` drives `TCM_SETCURSEL`,
    /// and a `TCN_SELCHANGE` notification reaches the pump as
    /// `UiEvent::SelectionChanged` while flipping page visibility.
    #[test]
    fn tab_strip_tracks_pages_and_selection() {
        use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;

        const WM_NOTIFY: u32 = 0x004E;

        let backend = Win32Backend::new("NgrsTabStripSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Tabs smoke"))
            .expect("window should be created");
        let tabs = ui
            .create(WidgetKind::Tabs, None)
            .expect("tabs should be created");
        let first = ui
            .create(WidgetKind::Label, Some("First page"))
            .expect("first page should be created");
        let second = ui
            .create(WidgetKind::Label, Some("Second page"))
            .expect("second page should be created");

        ui.attach(window, tabs).expect("attach tabs");
        ui.attach(tabs, first).expect("attach first page");
        ui.attach(tabs, second).expect("attach second page");
        ui.set_selected_index(tabs, 0).expect("select first page");
        ui.show(window).expect("show should succeed");

        let tabs_hwnd = ui.backend().widgets.get(&tabs).expect("tabs").hwnd;
        let first_hwnd = ui.backend().widgets.get(&first).expect("first").hwnd;
        let second_hwnd = ui.backend().widgets.get(&second).expect("second").hwnd;

        unsafe {
            let count =
                SendMessageW(tabs_hwnd, TCM_GETITEMCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0;
            assert_eq!(count, 2, "each attached page owns a tab-strip item");
        }
        unsafe {
            assert!(
                IsWindowVisible(first_hwnd).as_bool(),
                "the selected page is visible"
            );
            assert!(
                !IsWindowVisible(second_hwnd).as_bool(),
                "inactive pages stay hidden"
            );
        }

        // Page content is placed below the strip instead of over the headers.
        let mut tab_rect = RECT::default();
        let mut page_rect = RECT::default();
        unsafe {
            GetWindowRect(tabs_hwnd, &mut tab_rect).expect("tabs rect");
            GetWindowRect(first_hwnd, &mut page_rect).expect("page rect");
        }
        assert!(
            page_rect.top > tab_rect.top,
            "page content clears the tab strip"
        );

        // `set_selected_index` moves the visible selection.
        ui.set_selected_index(tabs, 1).expect("select second page");
        unsafe {
            let selected =
                SendMessageW(tabs_hwnd, TCM_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0;
            assert_eq!(selected, 1, "TCM_SETCURSEL follows set_selected_index");
            assert!(
                !IsWindowVisible(first_hwnd).as_bool(),
                "the previous page hides"
            );
            assert!(
                IsWindowVisible(second_hwnd).as_bool(),
                "the new page shows"
            );
        }

        // A user selection arrives at the parent as `WM_NOTIFY`; the backend
        // bridges it through the message pump as `SelectionChanged`.
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let header = NMHDR {
            hwndFrom: tabs_hwnd,
            idFrom: 0,
            code: TCN_SELCHANGE,
        };
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_NOTIFY,
                Some(WPARAM(0)),
                Some(LPARAM(&header as *const NMHDR as isize)),
            );
        }

        let mut selection = None;
        for _ in 0..64 {
            if let Some(UiEvent::SelectionChanged { widget_id, index, .. }) =
                ui.poll_event().expect("poll")
            {
                if widget_id == tabs {
                    selection = index;
                    break;
                }
            }
        }
        assert_eq!(
            selection,
            Some(1),
            "TCN_SELCHANGE surfaces SelectionChanged"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-214: the picker stores an ISO date through
    /// `DTM_SETSYSTEMTIME`, rejects malformed input with a typed error, and a
    /// `DTN_DATETIMECHANGE` notification reaches the pump as `DateChanged`.
    #[test]
    fn date_picker_round_trips_iso_dates() {
        const WM_NOTIFY: u32 = 0x004E;

        let backend = Win32Backend::new("NgrsDatePickerSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Date smoke"))
            .expect("window should be created");
        let picker = ui
            .create(WidgetKind::DatePicker, None)
            .expect("date picker should be created");
        ui.attach(window, picker).expect("attach picker");
        ui.set_date_value(picker, "2026-03-06")
            .expect("valid ISO dates apply");
        ui.show(window).expect("show should succeed");

        let picker_hwnd = ui.backend().widgets.get(&picker).expect("picker").hwnd;
        assert_eq!(
            unsafe { read_iso_date(picker_hwnd) },
            Some("2026-03-06".to_owned()),
            "DTM_GETSYSTEMTIME reflects the applied date"
        );

        let err = ui
            .set_date_value(picker, "not a date")
            .expect_err("malformed dates are rejected");
        assert!(matches!(err, GuiError::Backend(_)));
        assert_eq!(
            unsafe { read_iso_date(picker_hwnd) },
            Some("2026-03-06".to_owned()),
            "a rejected value leaves the control untouched"
        );

        // Simulate a user selection: move the control, then deliver the
        // notification the way the system does (WM_NOTIFY to the parent).
        let chosen = parse_iso_date("2024-02-29").expect("valid date");
        unsafe {
            SendMessageW(
                picker_hwnd,
                DTM_SETSYSTEMTIME,
                Some(WPARAM(GDT_VALID.0 as usize)),
                Some(LPARAM(&chosen as *const SYSTEMTIME as isize)),
            );
        }
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let header = NMHDR {
            hwndFrom: picker_hwnd,
            idFrom: 0,
            code: DTN_DATETIMECHANGE,
        };
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_NOTIFY,
                Some(WPARAM(0)),
                Some(LPARAM(&header as *const NMHDR as isize)),
            );
        }

        // Earlier programmatic sets may also have queued events; keep
        // draining until the notified date surfaces.
        let mut notified = false;
        for _ in 0..128 {
            if let Some(UiEvent::DateChanged { widget_id, iso_date }) =
                ui.poll_event().expect("poll")
            {
                if widget_id == picker && iso_date == "2024-02-29" {
                    notified = true;
                    break;
                }
            }
        }
        assert!(notified, "DTN_DATETIMECHANGE surfaces DateChanged");

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-216: the multiline `TextArea` edit stores line
    /// breaks as CRLF (so the control renders real lines), `set_text`
    /// normalizes LF too, and `EN_CHANGE` reports text back with `\n`.
    #[test]
    fn text_area_preserves_line_breaks() {
        const WM_COMMAND: u32 = 0x0111;
        const EN_CHANGE: u16 = 0x0300;

        let backend = Win32Backend::new("NgrsTextAreaSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("TextArea smoke"))
            .expect("window should be created");
        let area = ui
            .create(WidgetKind::TextArea, Some("Line 1\nLine 2\nLine 3"))
            .expect("text area should be created");
        ui.attach(window, area).expect("attach text area");
        ui.show(window).expect("show should succeed");

        let area_hwnd = ui.backend().widgets.get(&area).expect("text area").hwnd;
        assert_eq!(
            unsafe { window_text(area_hwnd) },
            "Line 1\r\nLine 2\r\nLine 3",
            "declarative text is stored with CRLF line breaks"
        );

        ui.set_text(area, "alpha\nbeta")
            .expect("set text should apply");
        assert_eq!(
            unsafe { window_text(area_hwnd) },
            "alpha\r\nbeta",
            "set_text normalizes LF to CRLF"
        );

        // Simulate a user edit: replace the control text the way the system
        // does, then deliver `EN_CHANGE` to the parent.
        let edited_w = to_wide("one\r\ntwo");
        unsafe {
            SetWindowTextW(area_hwnd, PCWSTR(edited_w.as_ptr())).expect("replace text");
        }
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_COMMAND,
                Some(WPARAM((EN_CHANGE as usize) << 16)),
                Some(LPARAM(area_hwnd.0 as isize)),
            );
        }

        let mut text = None;
        for _ in 0..64 {
            if let Some(UiEvent::TextChanged {
                widget_id,
                text: value,
            }) = ui.poll_event().expect("poll")
            {
                if widget_id == area {
                    text = Some(value);
                    break;
                }
            }
        }
        assert_eq!(
            text.as_deref(),
            Some("one\ntwo"),
            "EN_CHANGE surfaces text with LF line breaks"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-217: `LinkLabel` is an `SS_NOTIFY` static
    /// wearing the GTK link affordance (underlined stock-font variant + the
    /// blue-text marker the `WM_CTLCOLORSTATIC` answer uses), clicking it
    /// bridges `LinkActivated` with the configured URL, and `Ui::activate`
    /// behaves like a real click despite statics ignoring `BM_CLICK`.
    #[test]
    fn link_label_activates_with_url() {
        const WM_COMMAND: u32 = 0x0111;
        const BN_CLICKED: u16 = 0;

        let backend = Win32Backend::new("NgrsLinkLabelSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Link smoke"))
            .expect("window should be created");
        let link = ui
            .create(WidgetKind::LinkLabel, Some("Open project docs"))
            .expect("link should be created");
        ui.attach(window, link).expect("attach link");
        ui.set_link_url(link, "https://example.com/docs")
            .expect("set link URL");
        ui.show(window).expect("show should succeed");

        let link_hwnd = ui.backend().widgets.get(&link).expect("link").hwnd;
        assert_eq!(
            unsafe { window_text(link_hwnd) },
            "Open project docs",
            "the visible label stays plain text"
        );

        // The link font is an underlined variant of the stock GUI font.
        let font_prop = unsafe { GetPropW(link_hwnd, w!("NGRS_LINK_FONT")) };
        assert!(
            !font_prop.0.is_null(),
            "link statics own an underlined font"
        );
        let mut logfont = LOGFONTW::default();
        let copied = unsafe {
            GetObjectW(
                HGDIOBJ(font_prop.0),
                size_of::<LOGFONTW>() as i32,
                Some(&mut logfont as *mut LOGFONTW as *mut core::ffi::c_void),
            )
        };
        assert!(copied > 0, "the link font is a real LOGFONTW");
        assert_eq!(logfont.lfUnderline, 1, "the link font is underlined");
        assert!(
            !unsafe { GetPropW(link_hwnd, w!("NGRS_LINK")) }.0.is_null(),
            "the blue-text marker is attached"
        );
        assert!(
            !unsafe { GetPropW(link_hwnd, w!("NGRS_LINK_PROC")) }.0.is_null(),
            "the hand-cursor subclass is installed"
        );

        // A click arrives at the parent as `WM_COMMAND`/`STN_CLICKED`.
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_COMMAND,
                Some(WPARAM(BN_CLICKED as usize)),
                Some(LPARAM(link_hwnd.0 as isize)),
            );
        }

        let mut activated = None;
        for _ in 0..64 {
            if let Some(UiEvent::LinkActivated { widget_id, url }) = ui.poll_event().expect("poll")
            {
                if widget_id == link {
                    activated = Some(url);
                    break;
                }
            }
        }
        assert_eq!(
            activated.as_deref(),
            Some("https://example.com/docs"),
            "STN_CLICKED surfaces LinkActivated with the stored URL"
        );

        // `Ui::activate` must keep working even though statics ignore
        // `BM_CLICK`.
        ui.activate(link).expect("activate should succeed");
        let mut activated = None;
        for _ in 0..64 {
            if let Some(UiEvent::LinkActivated { widget_id, url }) = ui.poll_event().expect("poll")
            {
                if widget_id == link {
                    activated = Some(url);
                    break;
                }
            }
        }
        assert_eq!(
            activated.as_deref(),
            Some("https://example.com/docs"),
            "Ui::activate emits LinkActivated"
        );

        // `set_text` updates the visible label.
        ui.set_text(link, "Docs").expect("set text should apply");
        assert_eq!(
            unsafe { window_text(link_hwnd) },
            "Docs",
            "set_text updates the visible label"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-218: menu-bar captions carry only their label
    /// (Windows concatenates tab-separated shortcuts there), drop-down items
    /// keep the tab separator Windows right-aligns, and the shortcut stays
    /// registered in both cases.
    #[test]
    fn menu_shortcuts_render_by_menu_level() {
        use windows::Win32::UI::WindowsAndMessaging::{GetMenuStringW, GetSubMenu, MF_BYPOSITION};

        let backend = Win32Backend::new("NgrsMenuSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Menu smoke"))
            .expect("window should be created");
        let bar = ui.create_menu().expect("menu should be created");
        let about = ui
            .add_menu_item_with_shortcut(bar, "About", Some("Ctrl+A"))
            .expect("bar item should be created");
        let file = ui
            .add_submenu(bar, "File")
            .expect("submenu should be created");
        let quit = ui
            .add_menu_item_with_shortcut(file, "Quit", Some("Ctrl+Q"))
            .expect("popup item should be created");
        ui.attach_menu_to_window(window, bar)
            .expect("attach menu");
        ui.show(window).expect("show should succeed");

        let bar_handle = *ui.backend().menus.get(&bar).expect("bar handle");
        let mut buffer = [0u16; 64];
        let len = unsafe { GetMenuStringW(bar_handle, 0, Some(&mut buffer), MF_BYPOSITION) };
        let caption = String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
        assert_eq!(caption, "About", "menu-bar captions drop the shortcut text");

        let file_handle = unsafe { GetSubMenu(bar_handle, 1) };
        let len = unsafe { GetMenuStringW(file_handle, 0, Some(&mut buffer), MF_BYPOSITION) };
        let caption = String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
        assert_eq!(
            caption, "Quit\tCtrl+Q",
            "drop-down items keep the right-aligned accelerator"
        );

        let registered = |menu: MenuId, item: MenuItemId| {
            ui.backend()
                .menu_shortcuts
                .values()
                .any(|&(menu_id, item_id)| menu_id == menu && item_id == item)
        };
        assert!(registered(bar, about), "bar shortcut stays registered");
        assert!(registered(file, quit), "popup shortcut stays registered");

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-215: `set_image_source` decodes the packaged
    /// PNG through GDI+ into an owned bitmap (dimensions preserved), reports
    /// missing/undecodable files with a typed error, and leaves the previous
    /// asset in place when a later set fails.
    #[test]
    fn image_widget_decodes_raster_asset() {
        let asset_path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/assets/image.png");

        let backend = Win32Backend::new("NgrsImageSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Image smoke"))
            .expect("window should be created");
        let image = ui
            .create(WidgetKind::Image, None)
            .expect("image should be created");
        ui.attach(window, image).expect("attach image");
        ui.set_image_source(image, asset_path)
            .expect("the packaged asset decodes");
        ui.show(window).expect("show should succeed");

        let image_hwnd = ui.backend().widgets.get(&image).expect("image").hwnd;
        unsafe {
            let prop = GetPropW(image_hwnd, w!("NGRS_IMAGE_ASSET"));
            assert!(
                !prop.0.is_null(),
                "the decoded bitmap is parked on the control"
            );
            let asset = &*(prop.0 as *const ImageAsset);
            assert_eq!((asset.width, asset.height), (320, 200));
            assert!(!asset.bitmap.0.is_null());
        }

        let err = ui
            .set_image_source(image, "C:\\definitely\\missing\\image.png")
            .expect_err("missing files are typed errors");
        assert!(matches!(err, GuiError::Backend(_)));
        unsafe {
            let prop = GetPropW(image_hwnd, w!("NGRS_IMAGE_ASSET"));
            assert!(
                !prop.0.is_null(),
                "the previous asset survives a failed set"
            );
        }

        ui.remove(window).ok();
    }
}
