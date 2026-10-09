#![cfg(target_os = "windows")]
#![warn(unsafe_op_in_unsafe_fn)]

use std::cell::{Cell, Ref, RefCell};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::mem::{size_of, ManuallyDrop};
use std::path::PathBuf;
use std::ptr::null_mut;

use windows::core::{w, IUnknown, IUnknownImpl, Interface, BSTR, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, COLORREF, DISP_E_MEMBERNOTFOUND, E_INVALIDARG, E_NOTIMPL, HANDLE,
    HGLOBAL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, RPC_E_CHANGED_MODE, SIZE, SYSTEMTIME,
    S_FALSE, S_OK, VARIANT_FALSE, VARIANT_TRUE, WIN32_ERROR, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS,
    DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateDIBSection, CreateFontIndirectW, CreateFontW, CreatePen, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, EnumDisplayMonitors, FillRect, GetCurrentObject, GetDC, GetDIBits,
    GetMonitorInfoW, GetObjectW, GetStockObject, GetTextExtentPoint32W, GetWindowDC,
    InvalidateRect, LineTo, MapWindowPoints, MonitorFromWindow, MoveToEx, Polygon, Rectangle,
    ReleaseDC, ScreenToClient, SelectObject, SetBkColor, SetBkMode, SetStretchBltMode,
    SetTextColor, StretchBlt, TextOutW, BACKGROUND_MODE, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_GUI_FONT,
    DEFAULT_PITCH, DIB_RGB_COLORS, FF_MODERN, FIXED_PITCH, FW_NORMAL, HALFTONE, HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ,
    HMONITOR, LOGFONTW, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST, NULL_BRUSH,
    OBJ_FONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::Graphics::GdiPlus::{
    GdipCreateBitmapFromFile, GdipCreateHBITMAPFromBitmap, GdipDisposeImage, GdipGetImageHeight,
    GdipGetImageWidth, GdiplusStartup, GdiplusStartupInput, GpBitmap, GpImage,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemAlloc, CoTaskMemFree, CoUninitialize, IDispatch,
    IDispatch_Impl, IEnumString, IEnumString_Impl, ITypeInfo, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO, SAFEARRAY,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement};
use windows::Win32::System::SystemServices::{SS_CENTER, SS_ENDELLIPSIS, SS_LEFT, SS_RIGHT};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::{
    VariantClear, VARIANT, VT_BOOL, VT_BSTR, VT_DISPATCH, VT_EMPTY, VT_I4, VT_UNKNOWN,
};
use windows::Win32::UI::Accessibility::{
    AccessibleObjectFromWindow, CreateStdAccessibleObject, IAccessible, IAccessible_Impl,
    IRawElementProviderSimple, IRawElementProviderSimple_Impl, LresultFromObject, ProviderOptions,
    ProviderOptions_ServerSideProvider, ProviderOptions_UseComThreading, UIA_ButtonControlTypeId,
    UIA_CalendarControlTypeId, UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId,
    UIA_ControlTypePropertyId, UIA_DataGridControlTypeId, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_FrameworkIdPropertyId, UIA_FullDescriptionPropertyId,
    UIA_GroupControlTypeId, UIA_HasKeyboardFocusPropertyId, UIA_HelpTextPropertyId,
    UIA_HyperlinkControlTypeId, UIA_ImageControlTypeId, UIA_IsContentElementPropertyId,
    UIA_IsControlElementPropertyId, UIA_IsEnabledPropertyId, UIA_IsKeyboardFocusablePropertyId,
    UIA_IsOffscreenPropertyId, UIA_ListControlTypeId, UIA_NamePropertyId, UIA_PaneControlTypeId,
    UIA_ProgressBarControlTypeId, UIA_RadioButtonControlTypeId, UIA_SeparatorControlTypeId,
    UIA_SliderControlTypeId, UIA_SpinnerControlTypeId, UIA_TabControlTypeId, UIA_TextControlTypeId,
    UIA_ToolBarControlTypeId, UIA_TreeControlTypeId, UIA_WindowControlTypeId,
    UiaHostProviderFromHwnd, UiaReturnRawElementProvider, UiaRootObjectId, NAVDIR_DOWN,
    NAVDIR_FIRSTCHILD, NAVDIR_LASTCHILD, NAVDIR_LEFT, NAVDIR_NEXT, NAVDIR_PREVIOUS, NAVDIR_RIGHT,
    NAVDIR_UP, ROLE_SYSTEM_ALERT, ROLE_SYSTEM_CHECKBUTTON, ROLE_SYSTEM_COMBOBOX,
    ROLE_SYSTEM_DIALOG, ROLE_SYSTEM_DROPLIST, ROLE_SYSTEM_GRAPHIC, ROLE_SYSTEM_GROUPING,
    ROLE_SYSTEM_LINK, ROLE_SYSTEM_LIST, ROLE_SYSTEM_OUTLINE, ROLE_SYSTEM_PAGETABLIST,
    ROLE_SYSTEM_PANE, ROLE_SYSTEM_PROGRESSBAR, ROLE_SYSTEM_PUSHBUTTON, ROLE_SYSTEM_RADIOBUTTON,
    ROLE_SYSTEM_SEPARATOR, ROLE_SYSTEM_SLIDER, ROLE_SYSTEM_SPINBUTTON, ROLE_SYSTEM_STATICTEXT,
    ROLE_SYSTEM_TABLE, ROLE_SYSTEM_TEXT, ROLE_SYSTEM_TOOLBAR, ROLE_SYSTEM_WINDOW,
    UIA_CONTROLTYPE_ID, UIA_PATTERN_ID, UIA_PROPERTY_ID,
};
use windows::Win32::UI::Accessibility::{
    IRawElementProviderFragment, IRawElementProviderFragmentRoot,
    IRawElementProviderFragmentRoot_Impl, IRawElementProviderFragment_Impl, IScrollItemProvider,
    IScrollItemProvider_Impl, ISelectionItemProvider, ISelectionItemProvider_Impl,
    ISelectionProvider, ISelectionProvider_Impl, NavigateDirection, NavigateDirection_FirstChild,
    NavigateDirection_LastChild, NavigateDirection_NextSibling, NavigateDirection_Parent,
    NavigateDirection_PreviousSibling, NotificationKind_Other, NotificationProcessing_ImportantAll,
    NotifyWinEvent, UIA_AutomationFocusChangedEventId, UIA_AutomationIdPropertyId,
    UIA_DataItemControlTypeId, UIA_ExpandCollapsePatternId, UIA_InvokePatternId,
    UIA_IsScrollItemPatternAvailablePropertyId, UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_IsSelectionPatternAvailablePropertyId, UIA_LiveRegionChangedEventId,
    UIA_RangeValuePatternId, UIA_RangeValueValuePropertyId, UIA_ScrollItemPatternId,
    UIA_SelectionItemIsSelectedPropertyId, UIA_SelectionItemPatternId, UIA_SelectionPatternId,
    UIA_TogglePatternId, UIA_ValueValuePropertyId, UiaAppendRuntimeId, UiaClientsAreListening,
    UiaDisconnectProvider, UiaRaiseAutomationEvent, UiaRaiseAutomationPropertyChangedEvent,
    UiaRaiseNotificationEvent, UiaRect, UIA_EVENT_ID,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_OVERWRITEPROMPT,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{
    ImageList_Add, ImageList_Create, ImageList_Destroy, BCM_SETIMAGELIST, BTNS_AUTOSIZE,
    BTNS_BUTTON, BTNS_CHECK, BTNS_DROPDOWN, BTNS_GROUP, BTNS_SEP, BTNS_SHOWTEXT, BUTTON_IMAGELIST,
    BUTTON_IMAGELIST_ALIGN_LEFT, CCS_VERT, DATETIMEPICK_CLASSW, DRAWITEMSTRUCT, DTM_GETSYSTEMTIME,
    DTM_SETSYSTEMTIME, DTN_DATETIMECHANGE, DTS_SHORTDATEFORMAT, GDTR_MAX, GDTR_MIN, GDT_VALID,
    HIMAGELIST, ILC_COLOR32, ILC_MASK, I_IMAGENONE, MCM_GETCURSEL, MCM_SETCURSEL,
    MCM_SETFIRSTDAYOFWEEK, MCM_SETRANGE, MCN_SELCHANGE, MCN_SELECT, MONTHCAL_CLASSW, NMHDR,
    NMSELCHANGE, NMTBGETINFOTIPW, NMTBHOTITEM, NMTOOLBARW, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED,
    ODT_BUTTON, ODT_STATIC, TBBUTTON, TBM_SETLINESIZE, TBM_SETPOS, TBM_SETRANGE, TBN_DROPDOWN,
    TBN_GETINFOTIPW, TBN_HOTITEMCHANGE, TBSTATE_CHECKED, TBSTATE_ENABLED, TBSTATE_HIDDEN,
    TBSTATE_INDETERMINATE, TBSTYLE_FLAT, TBSTYLE_LIST, TBSTYLE_TOOLTIPS, TBS_HORZ, TB_ADDBUTTONS,
    TB_ADDSTRINGW, TB_AUTOSIZE, TB_BUTTONCOUNT, TB_BUTTONSTRUCTSIZE, TB_CHECKBUTTON,
    TB_DELETEBUTTON, TB_HITTEST, TB_SETIMAGELIST, TCIF_TEXT, TCITEMW, TCM_DELETEITEM,
    TCM_GETCURSEL, TCM_GETITEMCOUNT, TCM_GETITEMRECT, TCM_INSERTITEMW, TCM_SETCURSEL, TCM_SETITEMW,
    TCN_SELCHANGE, TOOLBARCLASSNAMEW, TOOLTIPS_CLASSW, TRACKBAR_CLASSW, TTF_IDISHWND, TTF_SUBCLASS,
    TTM_ACTIVATE, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH, TTM_SETTOOLINFOW, TTS_ALWAYSTIP, TTTOOLINFOW,
    UDM_SETBUDDY, UDM_SETPOS32, UDM_SETRANGE32, UDS_ALIGNRIGHT, UDS_ARROWKEYS, UDS_NOTHOUSANDS,
    UDS_SETBUDDYINT, UPDOWN_CLASSW,
};
use windows::Win32::UI::Controls::{
    LVCFMT_LEFT, LVCF_FMT, LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVHITTESTINFO, LVIF_STATE, LVIF_TEXT,
    LVIR_BOUNDS, LVIS_FOCUSED, LVIS_SELECTED, LVITEMW, LVM_DELETEALLITEMS, LVM_GETITEMCOUNT,
    LVM_GETITEMRECT, LVM_GETITEMTEXTW, LVM_GETNEXTITEM, LVM_GETTOPINDEX, LVM_HITTEST,
    LVM_INSERTCOLUMNW, LVM_INSERTITEMW, LVM_SCROLL, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMSTATE,
    LVM_SETITEMTEXTW, LVNI_SELECTED, LVN_ITEMCHANGED, LVS_EX_FULLROWSELECT, LVS_REPORT,
    LVS_SHOWSELALWAYS, LVS_SINGLESEL, NMLISTVIEW, NM_DBLCLK,
};
use windows::Win32::UI::Input::Ime::{
    ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, GCS_COMPSTR, GCS_RESULTSTR,
    IME_COMPOSITION_STRING,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetAsyncKeyState, GetFocus, IsWindowEnabled, ReleaseCapture, SetCapture, SetFocus,
};
use windows::Win32::UI::Shell::{
    CLSID_AutoComplete, DragAcceptFiles, DragFinish, DragQueryFileW, IAutoComplete2,
    IAutoCompleteDropDown, SHGetStockIconInfo, ACO_AUTOSUGGEST, HDROP, SHGSI_ICON, SHGSI_LARGEICON,
    SHGSI_SMALLICON, SHSTOCKICONID, SHSTOCKICONINFO, SIID_APPLICATION, SIID_DELETE,
    SIID_DOCNOASSOC, SIID_ERROR, SIID_FIND, SIID_FOLDER, SIID_HELP, SIID_INFO, SIID_SETTINGS,
    SIID_WARNING,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, AppendMenuW, CallWindowProcW, CreateMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyWindow, DispatchMessageW, DrawMenuBar, GetClassNameW, GetClientRect,
    GetIconInfo, GetMenu, GetMessageW, GetParent, GetPropW, GetSystemMetrics, GetWindow,
    GetWindowLongPtrW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    IsWindowVisible, LoadCursorW, LoadImageW, MessageBoxW, PeekMessageW, PostMessageW,
    PostQuitMessage, PostThreadMessageW, RegisterClassW, RemovePropW, SendMessageW, SetCursor,
    SetMenu, SetParent, SetPropW, SetWindowLongPtrW, SetWindowLongW, SetWindowPos, SetWindowTextW,
    ShowWindow, SystemParametersInfoW, TrackPopupMenu, TranslateMessage, WindowFromPoint, BM_CLICK,
    BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, BS_GROUPBOX, BS_OWNERDRAW,
    BS_TYPEMASK, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, ES_AUTOVSCROLL, ES_MULTILINE, ES_NUMBER,
    GET_WINDOW_CMD, GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE, GW_HWNDFIRST, GW_HWNDNEXT, GW_HWNDPREV,
    HICON, HMENU, ICONINFO, IDC_ARROW, IDC_HAND, IDYES, IMAGE_ICON, LBS_NOTIFY, LR_SHARED,
    MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO, MF_STRING,
    MSG, NONCLIENTMETRICSW, OBJID_CLIENT, PM_NOREMOVE, PM_REMOVE, SM_CXDRAG, SM_CYDRAG,
    SPI_GETNONCLIENTMETRICS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SW_HIDE, SW_SHOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DRAWITEM, WM_GETOBJECT,
    WNDCLASSW, WNDPROC, WS_BORDER, WS_CHILD, WS_CLIPSIBLINGS, WS_HSCROLL, WS_OVERLAPPEDWINDOW,
    WS_POPUP, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_FOCUS, EVENT_OBJECT_SELECTION, EVENT_OBJECT_VALUECHANGE, EVENT_SYSTEM_ALERT,
};

use native_gui_core::access::{AccessibilityState, AccessibleAction, AccessibleRole};
use native_gui_core::artprov::{ArtCapabilities, IconRole, IconSize, IconSource, StockIcon};
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::theme::{Theme, ThemeCapabilities, ThemeMode, ThemeOverride};
use native_gui_core::toolbar::{self, ToolDisplay, ToolId, ToolbarItem, ToolbarOrientation};
use native_gui_core::{
    AccessibleNotification, AlertLevel, Backend, CalendarDate, CalendarFirstDayOfWeek,
    CalendarSelectionMode, CanvasPrimitive, CanvasScene, CanvasSurface, Color, ColumnSpec,
    ContainerDirection, FileChooserMode, ImageFit, LabelAlignment, LabelWrap, MenuId, MenuItemId,
    PopupDismissReason, RichTextImage, TextRun, TimerCapabilities, TimerId, TimerSpec,
    TimerStopPolicy, TrayIconId, TrayIconSpec, UiEvent, WidgetId, WidgetKind, WidgetProperty,
    WidgetSpec,
};
use native_gui_core::windowing::{
    Stacking, WindowCapabilities, WindowOptions, WindowPlacement, WindowRole, WindowShape,
};

mod timer;
mod tray;
pub mod window;

pub use crate::tray::NativeTrayState;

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

/// `TBBUTTON.fsStyle` for one toolbar row (NPC-008a): auto-sized buttons that
/// show their text unless the tool is icon-only and has real art (B-483);
/// checkable tools add `BTNS_CHECK`, radio members add `BTNS_GROUP` so the
/// native control keeps the group exclusive itself, and dropdown tools add
/// `BTNS_DROPDOWN`.
fn toolbar_button_style(tool: &toolbar::ToolSpec) -> u8 {
    let mut style = BTNS_AUTOSIZE;
    let show_text = match tool.display {
        ToolDisplay::IconAndText | ToolDisplay::TextOnly => true,
        // Icon-only without art still needs its label, so the mode degrades
        // to text instead of rendering an empty button.
        ToolDisplay::IconOnly => tool.icon.is_none(),
    };
    if show_text {
        style |= BTNS_SHOWTEXT;
    }
    style |= if tool.dropdown {
        BTNS_DROPDOWN
    } else {
        BTNS_BUTTON
    };
    if tool.checkable {
        style |= BTNS_CHECK;
        if tool.radio_group.is_some() {
            style |= BTNS_GROUP;
        }
    }
    style as u8
}

/// Builds one toolbar icon as a 32-bpp top-down DIB section with premultiplied
/// alpha, ready for `ImageList_Add` (B-483).
///
/// The raster comes from the portable art provider via `render_stock_icon`;
/// `ILC_COLOR32` image-list cells expect premultiplied BGRA, so the pixels are
/// expanded here rather than through GDI+ (which would flatten the alpha in
/// its default overload).
fn toolbar_icon_bitmap(icon: &StockIcon) -> GuiResult<HBITMAP> {
    let width = icon.width.max(1) as i32;
    let height = icon.height.max(1) as i32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut core::ffi::c_void = null_mut();
    // SAFETY: width and height are positive dimensions from the same bitmap metadata; bits is initialized output storage and the returned HBITMAP is checked before the pixel pointer is used.
    let bitmap = unsafe {
        seed_creation_sentinel();
        CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .map_err(|_| creation_failure("CreateDIBSection", GetLastError().0))?
    };
    if bits.is_null() {
        // SAFETY: this HBITMAP was just created by CreateDIBSection and, because its bits pointer is null, it has not been selected into a DC.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
        return Err(GuiError::Backend(
            "toolbar icon DIB section returned no pixel storage".to_owned(),
        ));
    }
    let count = (width * height) as usize;
    // SAFETY: the DIB bits pointer is null-checked and the slice length is derived from the positive dimensions used to create that same bitmap.
    let target = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, count * 4) };
    for index in 0..count {
        let source = index * 4;
        let alpha = icon.pixels[source + 3] as u32;
        let premultiply = |channel: u8| ((channel as u32 * alpha + 127) / 255) as u8;
        target[source] = premultiply(icon.pixels[source + 2]);
        target[source + 1] = premultiply(icon.pixels[source + 1]);
        target[source + 2] = premultiply(icon.pixels[source]);
        target[source + 3] = icon.pixels[source + 3];
    }
    Ok(bitmap)
}

/// Builds a one-image `ILC_COLOR32` image list for a button icon
/// (ARTPROV-UI-005), reusing the B-483 premultiplied-alpha DIB path.
///
/// `Button_SetImageList` draws these cells at the left of a themed push
/// button with the caption beside them, which is why the Win32 mapping is an
/// image list rather than `BM_SETIMAGE` (measured: the `BS_ICON`-style
/// attach hides the label).
fn button_icon_list(icon: &StockIcon) -> GuiResult<HIMAGELIST> {
    let edge = icon.width.max(1) as i32;
    let list =
    // SAFETY: The image-list dimensions are positive; its returned handle is checked before use and remains owned until ImageList_Destroy.
    unsafe {
        seed_creation_sentinel();
        ImageList_Create(edge, edge, ILC_COLOR32 | ILC_MASK, 1, 1)
    };
    if list.0 == 0 {
        return Err(creation_failure(
            "ImageList_Create",
            // SAFETY: GetLastError reads the calling thread error slot immediately after the failed Win32 operation and takes no pointer arguments.
            unsafe { GetLastError().0 },
        ));
    }
    let hbitmap = match toolbar_icon_bitmap(icon) {
        Ok(bitmap) => bitmap,
        Err(error) => {
            destroy_image_list(Some(list));
            return Err(error);
        }
    };
    let added =
    // SAFETY: The image list and bitmap handles are live for the synchronous add; the bitmap is deleted only after the image list has copied it.
    unsafe {
        seed_creation_sentinel();
        ImageList_Add(list, hbitmap, None)
    };

    // SAFETY: The GDI object was created or acquired by this backend and is deleted only after deselection and last use.
    unsafe {
        let _ = DeleteObject(HGDIOBJ(hbitmap.0));
    }
    if added < 0 {
        destroy_image_list(Some(list));
        return Err(creation_failure(
            "ImageList_Add",
            // SAFETY: GetLastError reads the calling thread error slot immediately after the failed Win32 operation and takes no pointer arguments.
            unsafe { GetLastError().0 },
        ));
    }
    Ok(list)
}

/// Releases a toolbar icon image list created by `apply_toolbar_items`.
fn destroy_image_list(list: Option<HIMAGELIST>) {
    if let Some(list) = list {
        // SAFETY: The image list was created by this backend and is destroyed only after removal from any live control.
        unsafe {
            let _ = ImageList_Destroy(Some(list));
        }
    }
}

/// `TBBUTTON.fsState` for one toolbar row: disabled tools drop
/// `TBSTATE_ENABLED`, hidden tools carry `TBSTATE_HIDDEN`, and checkable
/// tools report their checked state.
fn toolbar_button_state(tool: &toolbar::ToolSpec) -> u8 {
    let mut state = 0u32;
    if tool.enabled {
        state |= TBSTATE_ENABLED;
    }
    if !tool.visible {
        state |= TBSTATE_HIDDEN;
    }
    if tool.checkable && tool.checked {
        state |= TBSTATE_CHECKED;
    } else if !tool.checkable && tool.checked {
        // Defensive: a checked state on a plain tool has no native
        // representation, so it is reported as indeterminate rather than
        // silently dropped.
        state |= TBSTATE_INDETERMINATE;
    }
    state as u8
}

/// Answers `TBN_GETINFOTIPW` from the toolbar's tooltip table: the table is a
/// double-null-terminated wide-string pool attached to the toolbar window by
/// `apply_toolbar_items`, with one entry per button (empty entries keep the
/// control's default label tooltip). Returns `true` when a tip was written.
unsafe fn fill_toolbar_tooltip(info: &mut NMTBGETINFOTIPW) -> bool {
    // SAFETY: The notification is borrowed for this callback; NATIVE_GUI_TOOLBAR_TIPS is the live toolbar-owned Vec, and pszText/cchTextMax are checked before the bounded UTF-16 copy.
    unsafe {
        let prop = GetPropW(info.hdr.hwndFrom, w!("NATIVE_GUI_TOOLBAR_TIPS"));
        if prop.0.is_null() || info.pszText.is_null() || info.cchTextMax <= 0 {
            return false;
        }
        let pool = &*(prop.0 as *const Vec<u16>);
        let mut offset = 0usize;
        for _ in 0..info.iItem.max(0) {
            while offset < pool.len() && pool[offset] != 0 {
                offset += 1;
            }
            // Step over the terminator; the pool is double-null terminated, so a
            // separator's empty entry simply advances by one.
            offset += 1;
            if offset >= pool.len() {
                return false;
            }
        }
        let start = offset;
        let mut end = start;
        while end < pool.len() && pool[end] != 0 {
            end += 1;
        }
        let text = &pool[start..end];
        if text.is_empty() {
            return false;
        }
        let capacity = info.cchTextMax.max(1) as usize;
        let copy = text.len().min(capacity - 1);
        std::ptr::copy_nonoverlapping(text.as_ptr(), info.pszText.0, copy);
        *info.pszText.0.add(copy) = 0;
        true
    }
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
/// of the system message font plus the marker property the `WM_CTLCOLORSTATIC`
/// answer uses to paint the label in link blue, and a subclass that shows the
/// hand cursor on hover.
unsafe fn apply_link_style(hwnd: HWND) {
    // SAFETY: The link HWND is a live child control; font/original-procedure handles are stored in its private properties until teardown, and the replacement uses the system WNDPROC ABI.
    unsafe {
        const WM_SETFONT: u32 = 0x0030;

        let mut logfont = scaled_message_logfont(hwnd);
        logfont.lfUnderline = 1;
        let font = CreateFontIndirectW(&logfont);
        if !font.0.is_null() {
            SendMessageW(
                hwnd,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
            let _ = SetPropW(hwnd, w!("NATIVE_GUI_LINK_FONT"), Some(HANDLE(font.0)));
        }

        // The marker carries the window handle itself: `GetPropW` only needs a
        // non-null value to tell link statics apart in `WM_CTLCOLORSTATIC`.
        let _ = SetPropW(hwnd, w!("NATIVE_GUI_LINK"), Some(HANDLE(hwnd.0)));
        let original = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        let _ = SetPropW(
            hwnd,
            w!("NATIVE_GUI_LINK_PROC"),
            Some(HANDLE(original as usize as *mut core::ffi::c_void)),
        );
        SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            link_static_proc as *const () as usize as isize,
        );
    }
}

/// Cursor behavior for a `LinkLabel` static: show the hand cursor on hover;
/// every other message passes through to the control's original procedure.
unsafe extern "system" fn link_static_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows supplies this system-ABI callback for the active window/message dispatch; message structures are borrowed only for that call and payload pointers are used only in matching message branches.
    unsafe {
        const WM_SETCURSOR: u32 = 0x0020;
        if msg == WM_SETCURSOR {
            if let Ok(cursor) = LoadCursorW(None, IDC_HAND) {
                let _ = SetCursor(Some(cursor));
            }
            return LRESULT(1);
        }

        let original = GetPropW(hwnd, w!("NATIVE_GUI_LINK_PROC"));
        if original.0.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let original_fn: WNDPROC = Some(std::mem::transmute::<
            usize,
            unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
        >(original.0 as usize));
        CallWindowProcW(original_fn, hwnd, msg, wparam, lparam)
    }
}

/// Measures `text` with the control's current font, for automatic sizing.
unsafe fn measure_text(hwnd: HWND, text: &str) -> Option<(i32, i32)> {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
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
}

fn label_static_style_bits(alignment: LabelAlignment, wrap: LabelWrap) -> u32 {
    let alignment_style = match alignment {
        LabelAlignment::Left => SS_LEFT.0,
        LabelAlignment::Center => SS_CENTER.0,
        LabelAlignment::Right => SS_RIGHT.0,
    };
    alignment_style
        | if wrap == LabelWrap::None {
            SS_ENDELLIPSIS.0
        } else {
            0
        }
}

fn apply_label_static_style(
    hwnd: HWND,
    alignment: LabelAlignment,
    wrap: LabelWrap,
) -> GuiResult<()> {
    // The low five style bits select the STATIC alignment; SS_ENDELLIPSIS is
    // independently managed to keep no-wrap labels from expanding.
    let managed = 0x1f | SS_ENDELLIPSIS.0;
    // SAFETY: `hwnd` is a live label control owned by this backend; style reads/writes and frame recalculation run synchronously on the UI thread.
    unsafe {
        let current = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let next = (current & !managed) | label_static_style_bits(alignment, wrap);
        if next != current {
            SetLastError(WIN32_ERROR(0));
            let previous = SetWindowLongPtrW(hwnd, GWL_STYLE, next as isize);
            if previous == 0 {
                let error = GetLastError();
                if error.0 != 0 {
                    return Err(windows_error("SetWindowLongPtrW(label style)", error.0));
                }
            }
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
            .map_err(|error| GuiError::Backend(error.to_string()))?;
        }
    }
    Ok(())
}

fn render_label_text(hwnd: HWND, text: &str, width: i32, wrap: LabelWrap) -> GuiResult<String> {
    native_gui_core::backend_support::label_wrap::wrap_label_text(text, width, wrap, |candidate| {
        // SAFETY: `hwnd` is the live label control being laid out; GDI selects its current font only for the duration of measurement.
        unsafe { measure_text(hwnd, candidate) }
            .map(|(measured, _)| measured)
            .ok_or_else(|| GuiError::Backend("failed to measure label text with GDI".to_owned()))
    })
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
/// Native focus transitions (`WM_SETFOCUS`/`WM_KILLFOCUS`), bridged from the
/// window procedures so the pump emits `UiEvent::FocusChanged` (B-224).
const WM_BRIDGED_FOCUS_IN: u32 = 0x8010;
const WM_BRIDGED_FOCUS_OUT: u32 = 0x8011;
/// Committed text input (`WM_CHAR`), bridged from the window procedures so
/// the pump emits `UiEvent::Char` (CAP-002c).
const WM_BRIDGED_CHAR: u32 = 0x8012;
/// IME composition lifecycle transitions (`WM_IME_STARTCOMPOSITION`,
/// `WM_IME_COMPOSITION` preedit updates, and `WM_IME_ENDCOMPOSITION`); the
/// pump reads the live preedit string when it maps a start/update message
/// (CAP-002c).
const WM_BRIDGED_IME_START: u32 = 0x8013;
const WM_BRIDGED_IME_UPDATE: u32 = 0x8014;
const WM_BRIDGED_IME_END: u32 = 0x8015;
/// IME commit result (`WM_IME_COMPOSITION | GCS_RESULTSTR`) for standard
/// text controls (B-228); the result string is snapshotted by
/// `control_subclass_proc` and popped by the pump as one `UiEvent::Char`.
const WM_BRIDGED_IME_COMMIT: u32 = 0x8016;
/// Bridged from `window_proc` when a guarded window receives `WM_CLOSE`
/// (PA-101f): the pump maps it to `UiEvent::CloseRequested` instead of
/// letting the window close.
const WM_BRIDGED_CLOSE_REQUEST: u32 = 0x8017;
/// Bridged from `window_proc` on top-level `WM_SIZE` (B-354). `WM_SIZE` is a
/// sent message, so the message pump never dequeues it; re-posting it lets
/// the pump reflow the automatic layout and emit `UiEvent::WindowResized`
/// for real window resizes. wParam/lParam carry the new client size.
const WM_BRIDGED_RESIZE: u32 = 0x8018;
/// Bridged from `window_proc` on top-level `WM_DPICHANGED` (CAP-005): sent
/// like `WM_SIZE`, so it is re-posted for the pump, which re-reads the
/// window's monitor and emits `UiEvent::DisplayChanged`.
const WM_BRIDGED_DPI_CHANGE: u32 = 0x8019;
/// Toolbar notifications (`TBN_DROPDOWN`) bridged from the parent's
/// `WM_NOTIFY` handling (NPC-008a); wParam carries the toolbar handle and
/// lParam the button index.
const WM_BRIDGED_TOOLBAR_DROPDOWN: u32 = 0x801A;
/// Toolbar hot-item transitions (`TBN_HOTITEMCHANGE`), bridged the same way;
/// lParam carries the new command id (`0` when the pointer left the bar).
const WM_BRIDGED_TOOLBAR_HOVER: u32 = 0x801B;
/// Toolbar context request (`WM_CONTEXTMENU` over a tool), bridged with the
/// screen coordinates so the pump can hit-test the tool; lParam packs x/y the
/// same way `WM_CONTEXTMENU` does.
const WM_BRIDGED_TOOLBAR_CONTEXT: u32 = 0x801C;
/// Listbox row-drag start (FS-311/B-485), bridged from
/// `control_subclass_proc` once the pointer has moved past the system drag
/// threshold with the left button down. A double-click therefore stays an
/// activation instead of arming a drag; the pump resolves the widget from the
/// message target and builds `DragStarted` from its current selection.
const WM_BRIDGED_DRAG_START: u32 = 0x801D;
const WM_BRIDGED_GRID_CELLS: u32 = 0x801E;
const WM_BRIDGED_CALENDAR_SELECT: u32 = 0x801F;
const WM_BRIDGED_CALENDAR_MONTH_CHANGE: u32 = 0x8020;
/// RichEdit selection change (`EN_SELCHANGE`), bridged from `window_proc`'s
/// `WM_NOTIFY` handling (MD-003c, B-797); wParam carries the control handle.
const WM_BRIDGED_RICH_EDIT_SELCHANGE: u32 = 0x8021;

const WM_SETREDRAW: u32 = 0x000B;
const EM_EXGETSEL: u32 = 0x0434;
const EM_EXSETSEL: u32 = 0x0437;
const EM_SETCHARFORMAT: u32 = 0x0444;
const EM_SETPARAFORMAT: u32 = 0x0447;
const EM_SETBKGNDCOLOR: u32 = 0x0443;
#[allow(dead_code)]
const EM_SETEVENTMASK: u32 = 0x0445;
const SCF_SELECTION: u32 = 0x0001;
#[allow(dead_code)]
const SCF_ALL: u32 = 0x0004;
const ENM_CHANGE: isize = 0x0001;
const ENM_SELCHANGE: isize = 0x0008_0000;
const EN_SELCHANGE: u32 = 0x0702;

const CFM_BOLD: u32 = 0x0000_0001;
const CFM_ITALIC: u32 = 0x0000_0002;
const CFM_UNDERLINE: u32 = 0x0000_0004;
const CFM_STRIKEOUT: u32 = 0x0000_0008;
#[allow(dead_code)]
const CFM_LINK: u32 = 0x0000_0020;
const CFM_SIZE: u32 = 0x8000_0000;
const CFM_COLOR: u32 = 0x4000_0000;
const CFM_FACE: u32 = 0x2000_0000;
const CFM_WEIGHT: u32 = 0x0040_0000;
const CFM_BACKCOLOR: u32 = 0x0400_0000;
const CFM_UNDERLINETYPE: u32 = 0x0080_0000;

const CFE_BOLD: u32 = 0x0000_0001;
const CFE_ITALIC: u32 = 0x0000_0002;
const CFE_UNDERLINE: u32 = 0x0000_0004;
const CFE_STRIKEOUT: u32 = 0x0000_0008;
#[allow(dead_code)]
const CFE_LINK: u32 = 0x0000_0020;

const CFU_UNDERLINE: u8 = 1;
const PFM_STARTINDENT: u32 = 0x0000_0001;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
#[allow(non_snake_case)]
struct CHARRANGE {
    cpMin: i32,
    cpMax: i32,
}

#[repr(C)]
#[allow(non_snake_case)]
struct CHARFORMAT2W {
    cbSize: u32,
    dwMask: u32,
    dwEffects: u32,
    yHeight: i32,
    yOffset: i32,
    crTextColor: COLORREF,
    bCharSet: u8,
    bPitchAndFamily: u8,
    szFaceName: [u16; 32],
    wWeight: u16,
    sSpacing: i16,
    crBackColor: COLORREF,
    lcid: u32,
    dwCookie: u32,
    sStyle: i16,
    wKerning: u16,
    bUnderlineType: u8,
    bAnimation: u8,
    bRevAuthor: u8,
    bReserved1: u8,
}

#[repr(C)]
#[allow(non_snake_case)]
struct PARAFORMAT {
    cbSize: u32,
    dwMask: u32,
    wNumbering: u16,
    wReserved: u16,
    dxStartIndent: i32,
    dxRightIndent: i32,
    dxOffset: i32,
    wAlignment: u16,
    cTabCount: i16,
    rgxTabs: [i32; 32],
}

fn ensure_msftedit_loaded() -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    static LOADED: AtomicBool = AtomicBool::new(false);
    static ATTEMPTED: AtomicBool = AtomicBool::new(false);
    if ATTEMPTED.load(Ordering::Relaxed) {
        return LOADED.load(Ordering::Relaxed);
    }
    ATTEMPTED.store(true, Ordering::Relaxed);
    // SAFETY: LoadLibraryW dynamically loads msftedit.dll to register the RichEdit 4.1 window class (MSFTEDIT_CLASS / RichEdit50W).
    let loaded = unsafe { LoadLibraryW(w!("msftedit.dll")).is_ok() };
    LOADED.store(loaded, Ordering::Relaxed);
    loaded
}

fn utf16_units_for_byte_offset(text: &str, byte_offset: usize) -> usize {
    let clamped = byte_offset.min(text.len());
    let valid_end = if text.is_char_boundary(clamped) {
        clamped
    } else {
        (0..=clamped)
            .rev()
            .find(|&idx| text.is_char_boundary(idx))
            .unwrap_or(0)
    };
    text[..valid_end].chars().map(char::len_utf16).sum()
}

/// `WM_DPICHANGED` itself; module scope so `window_proc` and the runtime
/// tests share one definition.
const WM_DPICHANGED: u32 = 0x02E0;
/// Thread message posted by `Backend::wake_handle` when a `UiProxy` queues a
/// background command; `Ui` translates it into an internal drain marker.
const WM_TASK_WAKE: u32 = 0x800D;
const VK_RETURN: usize = 0x0D;
const VK_SPACE: usize = 0x20;

#[derive(Clone, Copy)]
struct NativeWidget {
    hwnd: HWND,
    kind: WidgetKind,
}

impl NativeWidget {
    /// Rejects `property` when this widget's kind is outside its applicability
    /// row (B-380), using the shared `WidgetProperty` table.
    fn ensure_property(&self, property: WidgetProperty) -> GuiResult<()> {
        if property.supports(self.kind) {
            Ok(())
        } else {
            Err(GuiError::UnsupportedWidget(property.operation()))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ShortcutBinding {
    key_code: u16,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

pub struct DataGridState {
    pub model: Box<dyn native_gui_core::widgets::DataGridModel>,
    pub frozen_rows: usize,
    pub frozen_cols: usize,
    pub selection: std::collections::HashSet<(usize, usize)>,
    selection_gesture: native_gui_core::backend_support::grid_selection::GridSelectionGesture,
    pub active_editor: Option<(usize, usize, windows::Win32::Foundation::HWND)>,
    /// Per-row height overrides in device pixels (`set_data_grid_row_height`,
    /// GALLERY-012/B-362); absent rows use the DPI-scaled default.
    pub row_heights: std::collections::HashMap<usize, i32>,
    /// Per-column width overrides in device pixels (`set_data_grid_col_width`).
    pub col_widths: std::collections::HashMap<usize, i32>,
    /// B-872: cached effective device-pixel metrics (per-row/column sizes,
    /// their prefix sums, and the DPI they were built for). Cleared by every
    /// metric/model mutation; the reader also rebuilds when the DPI or the
    /// model dimensions stop matching, so a depleted cache can never be served.
    metrics: RefCell<Option<GridMetrics>>,
    /// B-872: bumped by `invalidate_grid_metrics`. A generation counter (not a
    /// `borrow_mut`) keeps invalidation panic-free when a read already holds a
    /// shared borrow of `metrics` — e.g. a scrollbar update re-enters
    /// `WM_SIZE` mid-read; the next read sees the new generation and rebuilds.
    metrics_generation: Cell<u64>,
}

impl DataGridState {
    /// Effective metrics for `dpi`, built on first use and reused until a
    /// mutation bumps the generation or the cached DPI/model shape stops
    /// matching (B-872). Callers share the same view the paint pass uses.
    fn grid_metrics(&self, dpi: u32) -> Ref<'_, GridMetrics> {
        let generation = self.metrics_generation.get();
        let stale = {
            // Shared peek: no long-lived mutable borrow, so the rebuild below
            // can read `self.model` while the slot is merely inspected.
            let slot = self.metrics.borrow();
            slot.as_ref().is_none_or(|metrics| {
                metrics.generation != generation
                    || metrics.dpi != dpi
                    || metrics.row_heights.len() != self.model.row_count()
                    || metrics.col_widths.len() != self.model.col_count()
            })
        };
        if stale {
            let fresh = GridMetrics::build(self, dpi, generation);
            *self.metrics.borrow_mut() = Some(fresh);
        }
        Ref::map(self.metrics.borrow(), |slot| {
            slot.as_ref()
                .expect("grid metrics are initialized before the shared borrow")
        })
    }

    /// Marks the cached metrics stale after a row/column/metric/model or DPI
    /// mutation (B-872). Only bumps a generation counter so it can never panic
    /// against an in-flight borrow.
    fn invalidate_grid_metrics(&self) {
        self.metrics_generation
            .set(self.metrics_generation.get().wrapping_add(1));
    }
}

/// Cached effective metrics for one data grid (B-872).
///
/// `data_grid_cell_at` and the paint pass read the same effective sizes on
/// every hit test and every frame, so the per-row/column sizes and their
/// prefix sums are built once here and reused until a metric, model, DPI, or
/// size change invalidates them.
#[derive(Debug, Clone)]
struct GridMetrics {
    /// `DataGridState::metrics_generation` the sizes were built for.
    generation: u64,
    /// `data_grid_window_dpi` value the sizes were scaled for.
    dpi: u32,
    row_heights: Vec<i32>,
    col_widths: Vec<i32>,
    row_tops: Vec<i32>,
    col_tops: Vec<i32>,
}

impl GridMetrics {
    /// Builds the effective metrics for `state` at `dpi`: stored overrides
    /// where present (non-positive values fall back), the DPI-scaled default
    /// otherwise, plus the `max(1)`-clamped prefix sums.
    fn build(state: &DataGridState, dpi: u32, generation: u64) -> Self {
        let default_height = data_grid_default_row_height(dpi);
        let default_width = data_grid_default_col_width(dpi);
        let row_heights: Vec<i32> = (0..state.model.row_count())
            .map(|row| {
                state
                    .row_heights
                    .get(&row)
                    .copied()
                    .filter(|height| *height > 0)
                    .unwrap_or(default_height)
            })
            .collect();
        let col_widths: Vec<i32> = (0..state.model.col_count())
            .map(|col| {
                state
                    .col_widths
                    .get(&col)
                    .copied()
                    .filter(|width| *width > 0)
                    .unwrap_or(default_width)
            })
            .collect();
        let row_tops = data_grid_prefix_tops(&row_heights);
        let col_tops = data_grid_prefix_tops(&col_widths);
        Self {
            generation,
            dpi,
            row_heights,
            col_widths,
            row_tops,
            col_tops,
        }
    }
}

/// B-555: maps the portable 0..=100 `split_ratio` percentage onto the pixel
/// position of the split pane's divider for its own main-axis extent (GTK
/// `split_position` parity, B-546).
fn split_position(ratio_percent: i32, extent: i32) -> i32 {
    (i64::from(extent) * i64::from(ratio_percent) / 100) as i32
}

/// Rounds a 96-DPI logical metric to device pixels for `dpi`.
fn scale_grid_metric(value: i32, dpi: u32) -> i32 {
    let scaled = ((value as i64 * dpi as i64) + 48) / 96;
    (scaled as i32).max(1)
}

/// Default grid row height for `dpi` (24 logical px at 96 DPI).
fn data_grid_default_row_height(dpi: u32) -> i32 {
    scale_grid_metric(24, dpi)
}

/// Default grid column width for `dpi` (120 logical px at 96 DPI).
fn data_grid_default_col_width(dpi: u32) -> i32 {
    scale_grid_metric(120, dpi)
}

/// The window's DPI, clamped to at least 96 so metrics never shrink.
fn data_grid_window_dpi(hwnd: windows::Win32::Foundation::HWND) -> u32 {
    let dpi =
    // SAFETY: hwnd is a live native window on the UI thread; GetDpiForWindow consumes only the scalar handle and returns a scalar DPI value.
    unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) };
    dpi.max(96)
}

/// Prefix sums of `sizes` (`[0, s0, s0+s1, ...]`), used for cell offsets.
fn data_grid_prefix_tops(sizes: &[i32]) -> Vec<i32> {
    let mut tops = Vec::with_capacity(sizes.len() + 1);
    tops.push(0);
    for size in sizes {
        let next = tops[tops.len() - 1] + (*size).max(1);
        tops.push(next);
    }
    tops
}

/// Maps client coordinates to a data-grid `(row, column)` with the same
/// effective metrics the paint pass uses (WINLAYOUT-005, B-501).
///
/// Row heights and column widths come from the DPI-scaled, override-aware
/// metrics (B-362), the frozen bands stick to the origin, and scrolled bands
/// add the scroll offsets — so a click resolves to the cell the user sees
/// instead of `y / 24` / `x / 120`.
unsafe fn data_grid_cell_at(
    hwnd: windows::Win32::Foundation::HWND,
    state: &DataGridState,
    x: i32,
    y: i32,
) -> (usize, usize) {
    // SAFETY: The HWND identifies the live owner-drawn grid whose GWLP_USERDATA owns DataGridState; indexes are checked against model bounds before row/column access.
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{GetScrollPos, SB_HORZ, SB_VERT};

        // Scroll positions first: the cached-metrics borrow then spans only
        // pure math, never a native call that could re-enter (B-872).
        let dpi = data_grid_window_dpi(hwnd);
        let scroll_x = GetScrollPos(hwnd, SB_HORZ);
        let scroll_y = GetScrollPos(hwnd, SB_VERT);
        let metrics = state.grid_metrics(dpi);

        let row = data_grid_axis_cell(y, scroll_y, &metrics.row_tops, state.frozen_rows);
        let col = data_grid_axis_cell(x, scroll_x, &metrics.col_tops, state.frozen_cols);
        let max_row = state.model.row_count().saturating_sub(1);
        let max_col = state.model.col_count().saturating_sub(1);
        (row.min(max_row), col.min(max_col))
    }
}

/// Resolves one axis of a data-grid hit test to a cell index.
///
/// `pos` is the client coordinate, `tops` the prefix sums of the effective
/// sizes, and `frozen` the number of pinned rows/columns; positions inside
/// the frozen band do not scroll, every other position adds the scroll
/// offset to reach the content coordinate the paint pass used.
fn data_grid_axis_cell(pos: i32, scroll: i32, tops: &[i32], frozen: usize) -> usize {
    let frozen_span = tops.get(frozen).copied().unwrap_or(0);
    let absolute = if frozen > 0 && pos >= 0 && pos < frozen_span {
        pos
    } else {
        pos + scroll
    };
    tops.partition_point(|top| *top <= absolute.max(0))
        .saturating_sub(1)
}

/// Installs a metrics-only grid state when none exists yet, so metric
/// setters called before rows/models are never silently dropped
/// (GALLERY-012, B-362).
unsafe fn grid_state_or_create(
    hwnd: windows::Win32::Foundation::HWND,
) -> GuiResult<*mut DataGridState> {
    // SAFETY: The HWND identifies the live owner-drawn grid whose GWLP_USERDATA owns DataGridState; indexes are checked against model bounds before row/column access.
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, GWLP_USERDATA,
        };
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
        if !ptr.is_null() {
            return Ok(ptr);
        }
        let state = Box::new(DataGridState {
            model: Box::new(native_gui_core::widgets::SimpleDataGridModel { rows: Vec::new() }),
            frozen_rows: 0,
            frozen_cols: 0,
            selection: std::collections::HashSet::new(),
            selection_gesture: Default::default(),
            active_editor: None,
            row_heights: std::collections::HashMap::new(),
            col_widths: std::collections::HashMap::new(),
            metrics: RefCell::new(None),
            metrics_generation: Cell::new(0),
        });
        let raw = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
        Ok(raw)
    }
}

/// Keeps the grid's scroll ranges in sync with its effective per-row/col
/// metrics (GALLERY-012, B-362).
fn refresh_data_grid_scrollbars(hwnd: windows::Win32::Foundation::HWND, state: &DataGridState) {
    use windows::Win32::UI::Controls::SetScrollInfo;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, SB_HORZ, SB_VERT, SCROLLINFO, SIF_PAGE, SIF_RANGE,
    };
    let dpi = data_grid_window_dpi(hwnd);
    // Scoped: the cached-metrics borrow must not span the scrollbar calls
    // below, which can re-enter the grid's `WM_SIZE` handler (B-872).
    let (total_height, total_width) = {
        let metrics = state.grid_metrics(dpi);
        (
            metrics.row_heights.iter().sum::<i32>(),
            metrics.col_widths.iter().sum::<i32>(),
        )
    };
    let mut rect = windows::Win32::Foundation::RECT::default();
    let _ =
    // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
    unsafe { GetClientRect(hwnd, &mut rect) };
    let mut si = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE,
        nMin: 0,
        nMax: (total_height - 1).max(0),
        nPage: (rect.bottom - rect.top).max(0) as u32,
        ..Default::default()
    };

    // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
    unsafe {
        SetScrollInfo(hwnd, SB_VERT, &si, true);
    }
    si.nMax = (total_width - 1).max(0);
    si.nPage = (rect.right - rect.left).max(0) as u32;

    // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
    unsafe {
        SetScrollInfo(hwnd, SB_HORZ, &si, true);
    }
}

pub struct Win32Backend {
    widgets: HashMap<WidgetId, NativeWidget>,
    demo_cube_widgets: HashSet<WidgetId>,
    container_directions: HashMap<WidgetId, ContainerDirection>,
    /// Uniform flow spacing between container children (DX-006b); the planner
    /// falls back to `AUTO_LAYOUT_GAP` when unset.
    container_gaps: HashMap<WidgetId, i32>,
    /// Uniform content inset between a container's edges and its flow
    /// children (DX-006b).
    container_paddings: HashMap<WidgetId, i32>,
    /// Creation-time `split_ratio` metadata (`0..=100`, B-555): the share of
    /// the split pane's own main axis given to its first flow child. Unset
    /// panes open at 50% (GTK B-546 parity).
    split_ratios: HashMap<WidgetId, u8>,
    /// Last item list applied to a list-box widget (DataList/ListView/
    /// TreeView), keyed by widget (B-568/DX-009): `set_data_list_items`
    /// patches changed rows in place instead of emptying and refilling the
    /// box whenever the row count is unchanged.
    data_list_items: HashMap<WidgetId, Vec<String>>,
    /// Last row matrix applied through `set_data_grid_rows` (B-568), so an
    /// unchanged apply is free and a changed one swaps the owner-drawn
    /// grid's storage without resetting its scroll or selection. Shared with
    /// the manager's spec as one `Arc` allocation (B-870).
    data_grid_rows: HashMap<WidgetId, std::sync::Arc<Vec<Vec<String>>>>,
    /// Columns applied to a columned `ListView` (WINWIDGET-012a, B-562),
    /// kept so a control-mode swap or a column replacement re-applies them.
    list_view_columns: HashMap<WidgetId, Vec<ColumnSpec>>,
    /// Rows applied through `set_list_rows` (kept for the same reason; the
    /// single-column contract renders from `data_list_items` instead).
    list_view_rows: HashMap<WidgetId, Vec<Vec<String>>>,
    /// `ListView` widgets whose native control is the columned report-mode
    /// `SysListView32` (B-562). An empty column list swaps back to the
    /// shipped `LISTBOX` path.
    columned_list_views: HashSet<WidgetId>,
    child_order: HashMap<WidgetId, Vec<WidgetId>>,
    /// Widgets hidden with `Ui::hide` (GALLERY-014, B-364). Hidden children
    /// are skipped by `layout_plan`, so their slot is freed for siblings
    /// (GTK box parity), and `hide`/`show` reflow the tree.
    hidden_widgets: HashSet<WidgetId>,
    widget_parents: HashMap<WidgetId, WidgetId>,
    explicit_sizes: HashMap<WidgetId, (i32, i32)>,
    explicit_positions: HashMap<WidgetId, (i32, i32)>,
    /// Layout size floors recorded by `set_min_size` (B-883). The automatic
    /// plan consults them as a lower bound, so a widget sized only with a
    /// minimum lays out at least that big instead of falling back to its
    /// natural size. Absent means "no minimum"; `(0, 0)` clears the entry.
    min_sizes: HashMap<WidgetId, (i32, i32)>,
    widget_background_colors: HashMap<WidgetId, Color>,
    /// Resolved theme applied by `set_theme` (CAP-004b); new widgets inherit
    /// it in `create_widget` and existing widgets are restyled in place.
    theme: Option<Theme>,
    /// Fonts created for theme typography / `ThemeOverride::FontSize` / the
    /// unthemed system message font (B-496). GDI fonts are not owned by the
    /// controls, so they are released here.
    theme_fonts: HashMap<WidgetId, HFONT>,
    /// Per-widget overrides re-applied after theme application so switching
    /// themes never clobbers them.
    theme_overrides: HashMap<WidgetId, Vec<ThemeOverride>>,
    /// Last OS light/dark preference observed, for de-duplicating
    /// `UiEvent::ThemeChanged` on `WM_SETTINGCHANGE` broadcasts (CAP-004c).
    last_system_theme: Option<(ThemeMode, bool)>,
    alert_levels: HashMap<WidgetId, AlertLevel>,
    widget_values: HashMap<WidgetId, i32>,
    widget_ranges: HashMap<WidgetId, (i32, i32)>,
    widget_steps: HashMap<WidgetId, i32>,
    widget_selected_indices: HashMap<WidgetId, usize>,
    image_sources: HashMap<WidgetId, String>,
    date_values: HashMap<WidgetId, String>,
    calendar_visible_months: HashMap<WidgetId, (i32, u32)>,
    link_urls: HashMap<WidgetId, String>,
    link_texts: HashMap<WidgetId, String>,
    tooltips: HashMap<WidgetId, String>,
    tooltip_controls: HashMap<WidgetId, HWND>,
    spin_buddies: HashMap<WidgetId, HWND>,
    tab_pages: HashMap<WidgetId, Vec<WidgetId>>,
    /// Page labels for `Tabs` widgets (B-349), seeded from `spec.tab_items`
    /// and updated by `set_tab_items`; consumed by `register_tab_page` so
    /// pages attached later pick their label up and by the removal path so
    /// the list stays index-aligned with the strip.
    tab_items: HashMap<WidgetId, Vec<String>>,
    /// Original label content and presentation settings. The native static
    /// receives inserted line breaks for measured wrapping, but the source
    /// text remains intact for later width/text changes.
    label_states: HashMap<WidgetId, NativeLabelState>,
    /// Advanced family hosts recorded by `host_advanced_control` (ADV-002b).
    #[cfg(feature = "property-grid")]
    property_grid_hosts: HashSet<WidgetId>,
    /// Bound PropertyGrid models per host (the spike keeps the Rust-owned
    /// model server-side so value application stays validated).
    #[cfg(feature = "property-grid")]
    property_grid_models: HashMap<WidgetId, native_gui_core::PropertyModel>,
    /// Node ids applied through `set_property_value`, in call order.
    #[cfg(feature = "property-grid")]
    property_grid_applied: Vec<(WidgetId, native_gui_core::PropertyId)>,
    /// Coalesced refresh counts per host.
    #[cfg(feature = "property-grid")]
    property_grid_refreshes: HashMap<WidgetId, usize>,
    menus: HashMap<MenuId, HMENU>,
    /// Submenus are rendered inside drop-downs, where Windows right-aligns
    /// text after a tab; menu-bar menus must not carry shortcut text.
    popup_menus: HashSet<MenuId>,
    menu_commands: HashMap<u16, (MenuId, MenuItemId)>,
    menu_shortcuts: HashMap<ShortcutBinding, (MenuId, MenuItemId)>,
    /// Shortcut text per item, kept so a relabel can rebuild the popup
    /// display string with its tab-aligned accelerator (MENU-002, B-395).
    menu_item_shortcuts: HashMap<MenuItemId, String>,
    /// Parent of every submenu, so `remove_submenu` can detach it from the
    /// owning bar (MENU-002, B-395).
    menu_submenu_parents: HashMap<MenuId, MenuId>,
    context_menus: HashMap<WidgetId, MenuId>,
    row_drag_sources: HashSet<WidgetId>,
    row_drop_targets: HashSet<WidgetId>,
    file_drop_targets: HashSet<WidgetId>,
    active_drag: Option<(WidgetId, Vec<usize>)>,
    pending_events: VecDeque<UiEvent>,
    canvas_scenes: HashMap<WidgetId, CanvasScene>,
    canvas_surfaces: HashMap<WidgetId, CanvasSurface>,
    /// Live IME preedit string per widget while a composition is active;
    /// used to de-duplicate repeated `WM_IME_COMPOSITION` notifications.
    ime_preedits: HashMap<WidgetId, String>,
    /// INPUT-001b: shell autocomplete bindings per `TextInput`, together
    /// with the popup-session state the commit/dismiss bridge observes.
    completions: HashMap<WidgetId, CompletionState>,
    /// True when this backend initialized COM on its thread for the
    /// autocomplete objects and therefore owns the matching
    /// `CoUninitialize` (INPUT-001b).
    com_initialized: bool,
    /// Pending high surrogate of a `WM_CHAR` pair: Win32 delivers non-BMP
    /// text as two messages that the pump joins into one `UiEvent::Char`.
    pending_high_surrogates: HashMap<WidgetId, u16>,
    /// Widget whose next bridged character must be dropped because a menu
    /// accelerator claimed the stroke that produced it (CAP-002c).
    accelerator_consumed_char: Option<WidgetId>,
    next_menu_command: u16,
    /// Native toolbars (NPC-008a) with their command-id blocks and applied
    /// rows; `set_toolbar_items` rebuilds both.
    toolbars: HashMap<WidgetId, ToolbarState>,
    /// Command id to (toolbar, tool) for the `WM_COMMAND`/`TBN_DROPDOWN`
    /// notifications that only carry the toolbar's internal command id.
    toolbar_commands: HashMap<u16, (WidgetId, ToolId)>,
    /// Next free internal command id for a toolbar button; ids are never
    /// reused inside a session, so a stale notification cannot name a tool
    /// that has since been replaced.
    next_toolbar_command: u16,
    /// ARTPROV-UI-005 (B-586): the image list currently attached to an
    /// icon-capable button (`Button`/`FileChooserDialog`), owned here so a
    /// replace or removal can destroy the previous list.
    button_icons: HashMap<WidgetId, HIMAGELIST>,
    hinstance: HINSTANCE,
    class_name: Vec<u16>,
    last_window_hwnd: Option<HWND>,
    rich_text_runs: HashMap<WidgetId, Vec<TextRun>>,
    rich_text_images: HashMap<WidgetId, Vec<RichTextImage>>,
    /// Posted dynamic accessibility notifications, kept for inspection and tests (B-721).
    pub posted_accessible_notifications: Vec<(WidgetId, AccessibleNotification)>,
    /// Active system tray icons registered with the shell (CAP-006, B-979).
    /// The icon is a `Ui`-level service, never a `WidgetId`, so it stays out
    /// of `widgets` and the layout tree.
    tray_icons: HashMap<TrayIconId, tray::NativeTrayIcon>,
    /// Hidden top-level host window that receives the shell's tray callbacks
    /// and the `TaskbarCreated` broadcast (B-979); created on first use.
    tray_host: Option<HWND>,
    /// Native timer engine managing one-shot and repeating timers (CAP-010, B-1049).
    timer_engine: timer::TimerEngine,
    /// Extended window options applied to top-level windows (CAP-008, B-1046).
    pub window_options: HashMap<WidgetId, WindowOptions>,
    /// Transient parent associations for top-level windows (B-1046).
    pub transient_parents: HashMap<WidgetId, WidgetId>,
    /// Active popups currently tracked by this backend (B-1046).
    pub active_popups: HashSet<WidgetId>,
}

/// Native state of one `WidgetKind::Toolbar` widget (NPC-008a).
#[derive(Debug, Clone)]
struct ToolbarState {
    /// First command id of this toolbar's button block; the nth button uses
    /// `base.wrapping_add(n as u16)`.
    base: u16,
    /// Applied rows in display order (separators included, so the position in
    /// this vector is the native button index), kept in step with user
    /// toggles so a radio switch can report one event per changed tool.
    items: Vec<ToolbarItem>,
    /// Orientation applied at creation; Win32 cannot restyle a toolbar
    /// between horizontal and vertical afterwards.
    orientation: ToolbarOrientation,
    /// Icon image list currently attached to the control (B-483), owned here
    /// so a rebuild can destroy the previous one; `None` when no tool renders
    /// an icon.
    image_list: Option<HIMAGELIST>,
}

#[derive(Debug, Clone)]
struct NativeLabelState {
    text: String,
    width: i32,
    alignment: LabelAlignment,
    wrap: LabelWrap,
}

impl Win32Backend {
    pub fn new(class_name: &str) -> GuiResult<Self> {
        // B-559 (WINDPI-001): every backend-owned window is created in a
        // Per-Monitor v2 process so `GetDpiForWindow` reports the display's
        // real DPI and the lane's metrics scale at the boundary. This runs
        // before any window exists (the API only succeeds before the process
        // has windows); a denied call - the exe manifest already declared an
        // awareness, or a pre-1607 system - is tolerated, not an error.
        declare_dpi_awareness();

        // SAFETY: The new helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
        unsafe {
            let hinstance =
                GetModuleHandleW(None).map_err(|e| windows_error_from("GetModuleHandleW", &e))?;
            let class_name_w = to_wide(class_name);
            let cursor =
                LoadCursorW(None, IDC_ARROW).map_err(|e| windows_error_from("LoadCursorW", &e))?;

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
                    return Err(windows_error("RegisterClassW", err.0));
                }
            }

            let grid_class_name_w = to_wide("NativeGuiDataGrid");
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
                    return Err(windows_error("RegisterClassW (NativeGuiDataGrid)", err.0));
                }
            }

            // B-979: the hidden top-level host window that receives tray
            // callbacks and Explorer's `TaskbarCreated` broadcast. It must be
            // top-level (message-only windows are skipped by broadcasts), so
            // the class is registered here like every other backend class.
            let tray_class_name_w = to_wide(tray::TRAY_HOST_CLASS);
            let tray_wc = WNDCLASSW {
                hCursor: cursor,
                hInstance: hinstance.into(),
                lpszClassName: PCWSTR(tray_class_name_w.as_ptr()),
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(tray::tray_host_proc),
                hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((5 + 1) as _),
                ..Default::default()
            };
            let tray_atom = RegisterClassW(&tray_wc);
            if tray_atom == 0 {
                let err = GetLastError();
                if err.0 != 1410 {
                    return Err(windows_error("RegisterClassW (NativeGuiTrayHost)", err.0));
                }
            }

            Ok(Self {
                widgets: HashMap::new(),
                demo_cube_widgets: HashSet::new(),
                container_directions: HashMap::new(),
                container_gaps: HashMap::new(),
                container_paddings: HashMap::new(),
                split_ratios: HashMap::new(),
                data_list_items: HashMap::new(),
                data_grid_rows: HashMap::new(),
                list_view_columns: HashMap::new(),
                list_view_rows: HashMap::new(),
                columned_list_views: HashSet::new(),
                child_order: HashMap::new(),
                hidden_widgets: HashSet::new(),
                widget_parents: HashMap::new(),
                explicit_sizes: HashMap::new(),
                explicit_positions: HashMap::new(),
                min_sizes: HashMap::new(),
                widget_background_colors: HashMap::new(),
                theme: None,
                theme_fonts: HashMap::new(),
                theme_overrides: HashMap::new(),
                last_system_theme: read_apps_use_light_theme().map(|m| (m, false)),
                alert_levels: HashMap::new(),
                widget_values: HashMap::new(),
                widget_ranges: HashMap::new(),
                widget_steps: HashMap::new(),
                widget_selected_indices: HashMap::new(),
                image_sources: HashMap::new(),
                date_values: HashMap::new(),
                calendar_visible_months: HashMap::new(),
                link_urls: HashMap::new(),
                link_texts: HashMap::new(),
                tooltips: HashMap::new(),
                tooltip_controls: HashMap::new(),
                spin_buddies: HashMap::new(),
                tab_pages: HashMap::new(),
                tab_items: HashMap::new(),
                label_states: HashMap::new(),
                menus: HashMap::new(),
                popup_menus: HashSet::new(),
                menu_item_shortcuts: HashMap::new(),
                menu_submenu_parents: HashMap::new(),
                menu_commands: HashMap::new(),
                menu_shortcuts: HashMap::new(),
                context_menus: HashMap::new(),
                row_drag_sources: HashSet::new(),
                row_drop_targets: HashSet::new(),
                file_drop_targets: HashSet::new(),
                active_drag: None,
                pending_events: VecDeque::new(),
                #[cfg(feature = "property-grid")]
                property_grid_hosts: HashSet::new(),
                #[cfg(feature = "property-grid")]
                property_grid_models: HashMap::new(),
                #[cfg(feature = "property-grid")]
                property_grid_applied: Vec::new(),
                #[cfg(feature = "property-grid")]
                property_grid_refreshes: HashMap::new(),
                canvas_scenes: HashMap::new(),
                canvas_surfaces: HashMap::new(),
                ime_preedits: HashMap::new(),
                pending_high_surrogates: HashMap::new(),
                completions: HashMap::new(),
                com_initialized: false,
                accelerator_consumed_char: None,
                next_menu_command: 1000,
                toolbars: HashMap::new(),
                toolbar_commands: HashMap::new(),
                next_toolbar_command: 20_000,
                button_icons: HashMap::new(),
                hinstance: hinstance.into(),
                class_name: class_name_w,
                last_window_hwnd: None,
                rich_text_runs: HashMap::new(),
                rich_text_images: HashMap::new(),
                posted_accessible_notifications: Vec::new(),
                tray_icons: HashMap::new(),
                tray_host: None,
                timer_engine: timer::TimerEngine::new(),
                window_options: HashMap::new(),
                transient_parents: HashMap::new(),
                active_popups: HashSet::new(),
            })
        }
    }

    /// Ensures COM is usable on this thread for the shell autocomplete
    /// objects, remembering whether this backend owns the initialization so
    /// `CoUninitialize` runs exactly once per matching `CoInitializeEx`
    /// (INPUT-001b). A thread the app already initialized (`S_FALSE`) or
    /// initialized in another apartment (`RPC_E_CHANGED_MODE`) is used
    /// as-is: in-process `CoCreateInstance` works in both cases and the
    /// balance stays with whoever initialized COM.
    fn ensure_com(&mut self) -> GuiResult<()> {
        if self.com_initialized {
            return Ok(());
        }
        let result =
        // SAFETY: The grid HWND is live and each SCROLLINFO is initialized locally; model totals/client dimensions determine nMax/nPage before the synchronous SetScrollInfo calls.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if result == S_OK {
            self.com_initialized = true;
            Ok(())
        } else if result == S_FALSE || result == RPC_E_CHANGED_MODE {
            Ok(())
        } else {
            Err(GuiError::Backend(format!(
                "CoInitializeEx failed for text completion: HRESULT 0x{:08X}",
                result.0 as u32
            )))
        }
    }

    /// INPUT-001b bridge: the shell autocomplete popup never announces a
    /// commit or a dismissal, so the pump observes the dropdown through
    /// `IAutoCompleteDropDown::GetDropDownStatus` plus the edit text and
    /// turns each visible-to-hidden transition into exactly one event (see
    /// [`completion_outcome`]). A composition in progress (CAP-002c IME
    /// preedit) freezes the observation because the keys belong to the
    /// composition, and any open session is dropped without reporting, so
    /// the lane never emits a completion event mid-composition.
    fn poll_completion_sessions(&mut self) -> Option<UiEvent> {
        let widgets: Vec<(WidgetId, HWND)> = self
            .completions
            .keys()
            .filter_map(|widget_id| {
                self.widgets
                    .get(widget_id)
                    .map(|widget| (*widget_id, widget.hwnd))
            })
            .collect();
        for (widget_id, hwnd) in widgets {
            let Some(state) = self.completions.get_mut(&widget_id) else {
                continue;
            };

            // SAFETY: The live HWND's NATIVE_GUI_IME_COMPOSING property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
            unsafe {
                if !GetPropW(hwnd, w!("NATIVE_GUI_IME_COMPOSING")).0.is_null() {
                    state.session = None;
                    continue;
                }
                let Some((flags, item)) = dropdown_status(&state.dropdown) else {
                    continue;
                };
                let visible = flags & ACDD_DROPDOWNVISIBLE != 0;
                if let SessionTransition::Closed(session) =
                    advance_completion_session(&mut state.session, visible, item)
                {
                    let text = window_text(hwnd);
                    return Some(completion_outcome(widget_id, &session, &text));
                }
            }
        }
        None
    }

    /// Resolves the internal command id and owning menu of a shared
    /// `MenuItemId` (MENU-002, B-395).
    fn resolve_menu_item(&self, item_id: MenuItemId) -> Option<(u16, MenuId)> {
        self.menu_commands
            .iter()
            .find(|(_, (_, stored))| *stored == item_id)
            .map(|(command, (menu_id, _))| (*command, *menu_id))
    }

    /// Builds the native caption for a menu row: drop-down items carry their
    /// accelerator after a tab (Windows right-aligns it there), menu-bar
    /// captions never do.
    fn menu_display_text(&self, menu_id: MenuId, text: &str, shortcut: Option<&str>) -> String {
        match shortcut {
            Some(value) if self.popup_menus.contains(&menu_id) => format!("{text}\t{value}"),
            _ => text.to_owned(),
        }
    }

    /// Redraws the menu bar that owns `menu` after a structural change; the
    /// walk follows the submenu parent chain so a popup edit still refreshes
    /// the attached bar (MENU-002, B-395).
    fn redraw_menus_for(&self, menu: HMENU) {
        let mut owner = menu;
        let mut owner_id = self
            .menus
            .iter()
            .find(|(_, handle)| handle.0 == menu.0)
            .map(|(id, _)| *id);
        while let Some(id) = owner_id {
            let Some(parent) = self.menu_submenu_parents.get(&id) else {
                break;
            };
            let Some(parent_handle) = self.menus.get(parent) else {
                break;
            };
            owner = *parent_handle;
            owner_id = Some(*parent);
        }

        // SAFETY: The redraw_menus_for helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
        unsafe {
            for widget in self.widgets.values() {
                let hmenu = GetMenu(widget.hwnd);
                if !hmenu.0.is_null() && hmenu.0 == owner.0 {
                    let _ = DrawMenuBar(widget.hwnd);
                }
            }
        }
    }

    /// Replaces a toolbar's native buttons and rebuilds its command-id block
    /// (NPC-008a). Shared by `create_widget` (declarative rows) and
    /// `set_toolbar_items`; the string pool and the tooltip table are
    /// re-created, and command ids are never reused inside a session so a
    /// stale notification cannot name a tool that has since been replaced.
    fn apply_toolbar_items(
        &mut self,
        widget_id: WidgetId,
        items: &[ToolbarItem],
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        let Some(native) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let hwnd = native.hwnd;
        self.toolbar_commands
            .retain(|_, (owner, _)| *owner != widget_id);

        // B-483: tool icons render the portable art provider into a
        // per-toolbar image list (theme-aware and DPI-scaled), matching the
        // `Ui::stock_icon` contract instead of fabricating lane-specific art.
        let previous_image_list = self
            .toolbars
            .get(&widget_id)
            .and_then(|state| state.image_list);
        let icon_scale = (data_grid_window_dpi(hwnd) / 96).clamp(1, 4);
        let icon_mode = self
            .theme
            .as_ref()
            .map(|theme| theme.mode)
            .unwrap_or(ThemeMode::Light);
        let icon_tools = items
            .iter()
            .filter(|item| {
                matches!(item, ToolbarItem::Tool(tool)
                    if tool.icon.is_some() && tool.display != ToolDisplay::TextOnly)
            })
            .count();
        let mut image_list = if icon_tools == 0 {
            None
        } else {
            let edge = (IconSize::Small.pixels() * icon_scale) as i32;
            let list =
            // SAFETY: The image-list dimensions are positive; its returned handle is checked before use and remains owned until ImageList_Destroy.
            unsafe {
                seed_creation_sentinel();
                ImageList_Create(edge, edge, ILC_COLOR32 | ILC_MASK, icon_tools as i32, 1)
            };
            if list.0 == 0 {
                return Err(creation_failure(
                    "ImageList_Create",
                    // SAFETY: GetLastError reads the calling thread error slot immediately after the failed Win32 operation and takes no pointer arguments.
                    unsafe { GetLastError().0 },
                ));
            }
            Some(list)
        };

        let base = self.next_toolbar_command;
        let mut next = base;
        let mut labels: Vec<u16> = Vec::new();
        let mut slots: Vec<(usize, usize)> = Vec::new();
        let mut tips: Vec<u16> = Vec::new();
        let mut buttons: Vec<TBBUTTON> = Vec::with_capacity(items.len());
        let mut slot = 0usize;
        for (index, item) in items.iter().enumerate() {
            // Every row (separators included) consumes a command-id slot so
            // the button index maps to `base + index`; separators leave the
            // id unregistered because nothing can report it.
            let command = next;
            next = next.wrapping_add(1);
            match item {
                ToolbarItem::Separator => {
                    buttons.push(TBBUTTON {
                        iBitmap: I_IMAGENONE,
                        fsStyle: BTNS_SEP as u8,
                        ..Default::default()
                    });
                    // Separators keep an (empty) entry so the tooltip table
                    // stays index-aligned with the button positions.
                    tips.push(0);
                }
                ToolbarItem::Tool(tool) => {
                    self.toolbar_commands.insert(command, (widget_id, tool.id));
                    labels.extend(tool.label.encode_utf16());
                    labels.push(0);
                    slots.push((index, slot));
                    slot += 1;
                    // Only tools that actually show art consume an image-list
                    // slot; `TextOnly` tools keep `I_IMAGENONE`.
                    let mut bitmap = I_IMAGENONE;
                    if tool.display != ToolDisplay::TextOnly {
                        if let (Some(role), Some(list)) = (tool.icon, image_list) {
                            let icon = native_gui_core::artprov::render_stock_icon(
                                role,
                                IconSize::Small,
                                icon_mode,
                                icon_scale,
                            );
                            let hbitmap = match toolbar_icon_bitmap(&icon) {
                                Ok(hbitmap) => hbitmap,
                                Err(error) => {
                                    destroy_image_list(image_list.take());
                                    return Err(error);
                                }
                            };
                            let added =
                            // SAFETY: The image list and bitmap handles are live for the synchronous add; the bitmap is deleted only after the image list has copied it.
                            unsafe {
                                seed_creation_sentinel();
                                ImageList_Add(list, hbitmap, None)
                            };

                            // SAFETY: The GDI object was created or acquired by this backend and is deleted only after deselection and last use.
                            unsafe {
                                let _ = DeleteObject(HGDIOBJ(hbitmap.0));
                            }
                            if added < 0 {
                                destroy_image_list(image_list.take());
                                return Err(creation_failure(
                                    "ImageList_Add",
                                    // SAFETY: GetLastError reads the calling thread error slot immediately after the failed Win32 operation and takes no pointer arguments.
                                    unsafe { GetLastError().0 },
                                ));
                            }
                            bitmap = added;
                        }
                    }
                    // An icon-only tool keeps its label as the tooltip source
                    // (NPC-007 `ToolDisplay` contract).
                    let tip = tool.tooltip.clone().unwrap_or_else(|| {
                        if tool.display == ToolDisplay::IconOnly {
                            tool.label.clone()
                        } else {
                            String::new()
                        }
                    });
                    tips.extend(tip.encode_utf16());
                    tips.push(0);
                    buttons.push(TBBUTTON {
                        iBitmap: bitmap,
                        idCommand: command as i32,
                        fsState: toolbar_button_state(tool),
                        fsStyle: toolbar_button_style(tool),
                        ..Default::default()
                    });
                }
            }
        }
        labels.push(0);
        tips.push(0);

        // SAFETY: The live HWND's NATIVE_GUI_TOOLBAR_TIPS property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            let existing =
                SendMessageW(hwnd, TB_BUTTONCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0 as i32;
            for _ in 0..existing {
                SendMessageW(hwnd, TB_DELETEBUTTON, Some(WPARAM(0)), Some(LPARAM(0)));
            }
            SendMessageW(
                hwnd,
                TB_BUTTONSTRUCTSIZE,
                Some(WPARAM(std::mem::size_of::<TBBUTTON>())),
                Some(LPARAM(0)),
            );
            let first = SendMessageW(
                hwnd,
                TB_ADDSTRINGW,
                Some(WPARAM(0)),
                Some(LPARAM(labels.as_ptr() as isize)),
            )
            .0 as i32;
            if first >= 0 {
                for (index, slot) in &slots {
                    buttons[*index].iString = (first + *slot as i32) as isize;
                }
            }
            if !buttons.is_empty() {
                let added = SendMessageW(
                    hwnd,
                    TB_ADDBUTTONS,
                    Some(WPARAM(buttons.len())),
                    Some(LPARAM(buttons.as_ptr() as isize)),
                )
                .0;
                if added == 0 {
                    destroy_image_list(image_list.take());
                    return Err(GuiError::Backend("TB_ADDBUTTONS failed".to_owned()));
                }
            }
            // Attach the rebuilt icon list (or clear a previous one when the
            // new rows carry no art).
            match image_list {
                Some(list) => {
                    SendMessageW(hwnd, TB_SETIMAGELIST, Some(WPARAM(0)), Some(LPARAM(list.0)));
                }
                None => {
                    SendMessageW(hwnd, TB_SETIMAGELIST, Some(WPARAM(0)), Some(LPARAM(0)));
                }
            }
            SendMessageW(hwnd, TB_AUTOSIZE, Some(WPARAM(0)), Some(LPARAM(0)));

            // Replace the tooltip table answered by `window_proc`'s
            // `TBN_GETINFOTIPW` handling.
            let previous = GetPropW(hwnd, w!("NATIVE_GUI_TOOLBAR_TIPS"));
            if !previous.0.is_null() {
                drop(Box::from_raw(previous.0 as *mut Vec<u16>));
                let _ = RemovePropW(hwnd, w!("NATIVE_GUI_TOOLBAR_TIPS"));
            }
            let boxed = Box::into_raw(Box::new(tips));
            let _ = SetPropW(hwnd, w!("NATIVE_GUI_TOOLBAR_TIPS"), Some(HANDLE(boxed as *mut _)));
        }

        self.toolbars.insert(
            widget_id,
            ToolbarState {
                base,
                items: items.to_vec(),
                orientation,
                image_list,
            },
        );
        // The rebuilt list replaced the previous one on the control, so the
        // old list can be released now.
        if let Some(previous) = previous_image_list {
            let still_attached = image_list.is_some_and(|list| list.0 == previous.0);
            if !still_attached {
                destroy_image_list(Some(previous));
            }
        }
        self.next_toolbar_command = next.max(base.wrapping_add(1));
        Ok(())
    }

    /// Resolves a toolbar button index to its `ToolId` using the recorded
    /// command-id block (NPC-008a).
    fn toolbar_tool_at_index(&self, widget_id: WidgetId, index: usize) -> Option<ToolId> {
        let state = self.toolbars.get(&widget_id)?;
        let command = state.base.wrapping_add(index as u16);
        self.toolbar_commands
            .get(&command)
            .map(|(_, tool_id)| *tool_id)
    }

    /// Resolves a toolbar command id back to its `ToolId`.
    fn toolbar_tool_for_command(&self, command: u16) -> Option<(WidgetId, ToolId)> {
        self.toolbar_commands.get(&command).copied()
    }

    /// The internal command id recorded for one tool of a toolbar.
    fn toolbar_command_of(&self, widget_id: WidgetId, tool_id: ToolId) -> Option<u16> {
        self.toolbar_commands
            .iter()
            .find_map(|(command, (owner, tool))| {
                (*owner == widget_id && *tool == tool_id).then_some(*command)
            })
    }

    /// Turns a native toolbar click into the shared interaction contract
    /// (NPC-008a): a disabled or hidden tool is ignored, a dropdown tool
    /// reports its menu request, a checkable tool toggles (with one
    /// `ToolToggled` per changed tool, so a radio switch also reports the
    /// peer it unchecked) and every other tool activates. When a toggle
    /// changes more than one tool, the extra events queue behind the first.
    fn handle_toolbar_command(&mut self, widget_id: WidgetId, tool_id: ToolId) -> Option<UiEvent> {
        let tool = {
            let state = self.toolbars.get(&widget_id)?;
            toolbar::find_tool(&state.items, tool_id)?.clone()
        };
        if !tool.enabled || !tool.visible {
            return None;
        }
        if tool.dropdown {
            return Some(UiEvent::ToolDropdown { widget_id, tool_id });
        }
        if !tool.checkable {
            return Some(UiEvent::ToolActivated { widget_id, tool_id });
        }

        let next = !tool.checked;
        let changes = {
            let state = self.toolbars.get_mut(&widget_id)?;
            toolbar::set_tool_state(&mut state.items, tool_id, next).ok()?
        };
        // The control toggles itself on a real click; this also makes a
        // synthetic command (scripts, tests) leave the native state matching
        // the shared model.
        let hwnd = self.widgets.get(&widget_id)?.hwnd;
        for (changed_id, checked) in &changes {
            if let Some(command) = self.toolbar_command_of(widget_id, *changed_id) {
                // SAFETY: The handle_toolbar_command helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
                unsafe {
                    SendMessageW(
                        hwnd,
                        TB_CHECKBUTTON,
                        Some(WPARAM(command as usize)),
                        Some(LPARAM(i32::from(*checked) as isize)),
                    );
                }
            }
        }

        let mut events = changes
            .iter()
            .map(|(changed_id, checked)| UiEvent::ToolToggled {
                widget_id,
                tool_id: *changed_id,
                checked: *checked,
            });
        let first = events.next()?;
        for event in events {
            self.pending_events.push_back(event);
        }
        Some(first)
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
            WidgetKind::Calendar => (240, 200),
            WidgetKind::LinkLabel => (220, 28),
            WidgetKind::ListView => (360, 220),
            WidgetKind::TreeView => (360, 220),
            WidgetKind::SplitPane => (360, 240),
            WidgetKind::FileChooserDialog => (220, 36),
            WidgetKind::AlertDialog => (180, 40),
            WidgetKind::Label => (120, 28),
            WidgetKind::TextInput => (240, 32),
            WidgetKind::TextArea => (320, 160),
            WidgetKind::RichText => (320, 160),
            WidgetKind::VulkanCanvas => (640, 480),
            WidgetKind::Checkbox => (160, 28),
            WidgetKind::ComboBox => (200, 32),
            WidgetKind::ProgressBar => (240, 24),
            WidgetKind::DataList => (320, 200),
            WidgetKind::DataGrid => (420, 240),
            WidgetKind::Container => (0, 0),
            WidgetKind::Canvas => (640, 480),
            WidgetKind::ColorDialog => (220, 36),
            WidgetKind::FontDialog => (220, 36),
            WidgetKind::Toolbar => (320, 32),
            _ => (100, 30),
        }
    }

    #[allow(dead_code)]
    fn client_size(&self, hwnd: HWND) -> GuiResult<(i32, i32)> {
        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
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
        let text =
        // SAFETY: The leaf_size helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
        unsafe { window_text(widget.hwnd) };
        if text.is_empty() {
            return (width, height);
        }
        if let Some((text_width, text_height)) =
            // SAFETY: The leaf_size helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
            unsafe { measure_text(widget.hwnd, &text) }
        {
            width = width.max(text_width + pad_x);
            height = height.max(text_height + pad_y);
        }
        (width, height)
    }

    /// Computes (but does not apply) the automatic layout of `parent_id`'s
    /// children inside the box the parent was assigned (`available`; `None`
    /// measures natural content sizes without clamping).
    ///
    /// Flow children (no explicit `set_position`) stack along the container
    /// direction, fill the assigned cross axis when they have no explicit
    /// size. When their combined main-axis size
    /// exceeds the assigned box they shrink proportionally (never below
    /// 1 px), so nested rows/panes pack inside their box instead of
    /// overflowing it. An explicit (non-origin) `set_position` pins a child
    /// in place and is never resized or reflowed.
    #[allow(clippy::type_complexity)]
    fn layout_plan(
        &self,
        parent_id: WidgetId,
        available: Option<(i32, i32)>,
    ) -> GuiResult<(Vec<(WidgetId, (i32, i32, i32, i32))>, (i32, i32))> {
        let children = self
            .child_order
            .get(&parent_id)
            .cloned()
            .unwrap_or_default();
        let parent_kind = self.widgets.get(&parent_id).map(|widget| widget.kind);
        let direction = self
            .container_directions
            .get(&parent_id)
            .copied()
            .unwrap_or_else(|| {
                // Defensive default mirroring `create_widget` (GTK parity).
                if parent_kind == Some(WidgetKind::SplitPane) {
                    ContainerDirection::Horizontal
                } else {
                    ContainerDirection::Vertical
                }
            });
        let horizontal = direction == ContainerDirection::Horizontal;

        // DX-006b: the container's uniform flow spacing and content inset.
        // Unset values keep the historical behaviour (taffy-free 8 px gap,
        // no inset).
        let gap = self
            .container_gaps
            .get(&parent_id)
            .copied()
            .unwrap_or(AUTO_LAYOUT_GAP)
            .max(0);
        let padding = self
            .container_paddings
            .get(&parent_id)
            .copied()
            .unwrap_or(0)
            .max(0);
        let inner_available = available
            .map(|(width, height)| ((width - 2 * padding).max(1), (height - 2 * padding).max(1)));

        struct Planned {
            id: WidgetId,
            anchored: Option<(i32, i32)>,
            width: i32,
            height: i32,
            /// `set_min_size` floor per axis (B-883); `0` means unconstrained.
            min_width: i32,
            min_height: i32,
        }

        let mut planned: Vec<Planned> = Vec::with_capacity(children.len());
        for child_id in children {
            let Some(widget) = self.widgets.get(&child_id) else {
                continue;
            };
            // Hidden children leave the flow entirely (GALLERY-014, B-364):
            // GTK boxes skip invisible children, and skipping them here lets
            // a reflow hand the freed slot to the following siblings.
            if self.hidden_widgets.contains(&child_id) {
                continue;
            }
            let (mut width, mut height) = self.preferred_size(child_id)?;
            let (min_width, min_height) = self
                .min_sizes
                .get(&child_id)
                .copied()
                .map(|(w, h)| (w.max(0), h.max(0)))
                .unwrap_or((0, 0));
            let explicit_size = self
                .explicit_sizes
                .get(&child_id)
                .is_some_and(|&(w, h)| w > 0 && h > 0);
            let anchored = self
                .explicit_positions
                .get(&child_id)
                .copied()
                .filter(|&(x, y)| x != 0 || y != 0);
            let fills_cross_axis = Self::is_layout_container(widget.kind)
                || matches!(
                    widget.kind,
                    WidgetKind::ListView
                        | WidgetKind::DataList
                        | WidgetKind::DataGrid
                        | WidgetKind::TreeView
                );
            if anchored.is_none() {
                if let Some((available_width, available_height)) = inner_available {
                    // Match GTK Box behavior: flow children without an
                    // explicit size fill the assigned cross axis.
                    if horizontal {
                        let cross = available_height.max(1);
                        height = if fills_cross_axis && !explicit_size {
                            cross
                        } else {
                            height.min(cross).max(1)
                        };
                    } else {
                        let cross = available_width.max(1);
                        width = if fills_cross_axis && !explicit_size {
                            cross
                        } else {
                            width.min(cross).max(1)
                        };
                    }
                }
            } else if !explicit_size {
                // Anchored children keep their position and explicit size,
                // but an auto-sized anchor must still respect the box its
                // parent assigned: `Ui::compute_layout` anchors a widget at
                // taffy's non-zero position while leaving its size at 0x0,
                // and the widget then kept its stale natural width - a
                // 360 px folder tree inside a 303 px column spilled over the
                // sibling pane (B-482).
                if let Some((available_width, available_height)) = inner_available {
                    if horizontal {
                        height = height.min(available_height.max(1)).max(1);
                    } else {
                        width = width.min(available_width.max(1)).max(1);
                    }
                }
            }

            // B-883: `set_min_size` is a floor, not a pin. Raise the
            // auto/explicit size to the recorded minimum per axis so a
            // min-size-only widget lays out at least its minimum instead of
            // falling back to its natural size.
            width = width.max(min_width);
            height = height.max(min_height);

            planned.push(Planned {
                id: child_id,
                anchored,
                width: width.max(1),
                height: height.max(1),
                min_width,
                min_height,
            });
        }

        // Anchored siblings are pinned by `Ui::compute_layout` (they carry
        // taffy's non-zero positions), so a flow child that would run into
        // one is bounded by it: shrink the flow child to end at the anchor's
        // start instead of painting over it (B-482: the file manager's split
        // pane inflated across the anchored progress/status row). Doing this
        // before the fit stage keeps one pass self-consistent; clamping only
        // at placement made the container record a smaller content size, and
        // the next pass' fit then shrank an explicit-sized sibling.
        {
            let mut cursor_main = if !horizontal && parent_kind == Some(WidgetKind::GroupBox) {
                GROUPBOX_TITLE_INSET + padding
            } else {
                padding
            };
            let anchored_starts: Vec<i32> = planned
                .iter()
                .filter_map(|child| child.anchored)
                .map(|(x, y)| if horizontal { x } else { y })
                .collect();
            for child in planned.iter_mut().filter(|child| child.anchored.is_none()) {
                let size = if horizontal {
                    child.width
                } else {
                    child.height
                };
                if let Some(start) = anchored_starts
                    .iter()
                    .copied()
                    .filter(|&start| start > cursor_main)
                    .min()
                {
                    let bounded = size.min((start - cursor_main).max(1));
                    if horizontal {
                        child.width = bounded;
                    } else {
                        child.height = bounded;
                    }
                }
                cursor_main += (if horizontal {
                    child.width
                } else {
                    child.height
                }) + gap;
            }
        }

        // B-555: honor the portable `split_ratio` when a split pane's two
        // flow children fill its own allocation - the first child takes
        // `ratio%` of the pane's main axis (GTK `split_position` parity,
        // B-546; an unset ratio opens at 50%), the second the remainder after
        // the flow gap. Both keep at least 1 px, the engine's documented
        // floor standing in for `GtkPaned`'s clamp to the children's minimum
        // requests. Panes with anchored children or another child count keep
        // the plain flow rules.
        if parent_kind == Some(WidgetKind::SplitPane) && planned.len() == 2 {
            let flow: Vec<usize> = planned
                .iter()
                .enumerate()
                .filter_map(|(index, child)| child.anchored.is_none().then_some(index))
                .collect();
            if let (2, Some((available_width, available_height))) = (flow.len(), inner_available) {
                let ratio = i32::from(
                    self.split_ratios
                        .get(&parent_id)
                        .copied()
                        .unwrap_or(50)
                        .min(100),
                );
                let extent = if horizontal {
                    available_width
                } else {
                    available_height
                }
                .max(1);
                let floor_main = |child: &Planned| {
                    (if horizontal {
                        child.min_width
                    } else {
                        child.min_height
                    })
                    .max(1)
                };
                // B-883: the ratio is a preference, not an override - a pane
                // carrying a `set_min_size` floor keeps at least that much.
                // The main-axis fit below reconciles any overflow using the
                // same floors.
                let first_main = split_position(ratio, extent)
                    .clamp(1, (extent - gap - 1).max(1))
                    .max(floor_main(&planned[flow[0]]));
                let second_main = (extent - gap - first_main)
                    .max(1)
                    .max(floor_main(&planned[flow[1]]));
                if horizontal {
                    planned[flow[0]].width = first_main;
                    planned[flow[1]].width = second_main;
                } else {
                    planned[flow[0]].height = first_main;
                    planned[flow[1]].height = second_main;
                }
            }
        }

        // Main-axis fit: shrink flow children proportionally when their
        // combined size (plus gaps) exceeds the space the parent assigned,
        // staying at >= 1 px each. Anchored children are never resized.
        if let Some((available_width, available_height)) = inner_available {
            let mut main_available = if horizontal {
                available_width
            } else {
                available_height
            };
            if !horizontal && parent_kind == Some(WidgetKind::GroupBox) {
                main_available -= GROUPBOX_TITLE_INSET;
            }
            let flow_count = planned
                .iter()
                .filter(|child| child.anchored.is_none())
                .count();
            if flow_count > 0 {
                let gaps = gap * (flow_count as i32 - 1);
                let main_of = |child: &Planned| {
                    if horizontal {
                        child.width
                    } else {
                        child.height
                    }
                };
                // B-883: the shrink stage never takes a flow child below its
                // `set_min_size` floor (at least 1 px).
                let min_of = |child: &Planned| {
                    if horizontal {
                        child.min_width
                    } else {
                        child.min_height
                    }
                    .max(1)
                };
                let total: i32 = planned
                    .iter()
                    .filter(|child| child.anchored.is_none())
                    .map(main_of)
                    .sum::<i32>()
                    + gaps;
                let mut overflow = total - main_available;
                if overflow > 0 && total > 0 {
                    let base: i64 = planned
                        .iter()
                        .filter(|child| child.anchored.is_none())
                        .map(|child| main_of(child).max(1) as i64)
                        .sum();
                    for child in planned.iter_mut().filter(|child| child.anchored.is_none()) {
                        let size = main_of(child).max(1);
                        let share = (overflow as i64 * size as i64 / base.max(1)) as i32;
                        let take = share.min((size - min_of(child)).max(0)).max(0);
                        if horizontal {
                            child.width -= take;
                        } else {
                            child.height -= take;
                        }
                        overflow -= take;
                    }
                    // Integer remainder: trim one pixel at a time while any
                    // flow child can still give.
                    while overflow > 0 {
                        let mut reduced = false;
                        for child in planned.iter_mut().filter(|child| child.anchored.is_none()) {
                            if overflow <= 0 {
                                break;
                            }
                            let can_give = if horizontal {
                                child.width > min_of(child)
                            } else {
                                child.height > min_of(child)
                            };
                            if can_give {
                                if horizontal {
                                    child.width -= 1;
                                } else {
                                    child.height -= 1;
                                }
                                overflow -= 1;
                                reduced = true;
                            }
                        }
                        if !reduced {
                            break;
                        }
                    }
                }
            }

            // Flexible panes consume unused main-axis space. A split pane is
            // the primary flexible child in vertical shells; a one-child
            // container also stretches its only child, matching GTK boxes.
            let flow_count = planned
                .iter()
                .filter(|child| child.anchored.is_none())
                .count();
            let total: i32 = planned
                .iter()
                .filter(|child| child.anchored.is_none())
                .map(|child| {
                    if horizontal {
                        child.width
                    } else {
                        child.height
                    }
                })
                .sum::<i32>()
                + gap * (flow_count.saturating_sub(1) as i32);
            if total < main_available {
                let split_index = planned.iter().position(|child| {
                    child.anchored.is_none()
                        && self
                            .widgets
                            .get(&child.id)
                            .is_some_and(|widget| widget.kind == WidgetKind::SplitPane)
                });
                let target = split_index.or_else(|| {
                    // A container with exactly one child stretches it to fill
                    // the assigned box (GTK box parity). Anchored siblings
                    // (explicit positions, including the positions
                    // `Ui::compute_layout` derives from taffy) keep their own
                    // rects, so a lone flow child must not be inflated over
                    // them - that hid the In Progress/Done columns of
                    // `gui_todo_board` under a full-width To Do column.
                    if flow_count == 1
                        && planned.len() == 1
                        && planned.first().is_some_and(|child| {
                            self.widgets
                                .get(&child.id)
                                .is_some_and(|widget| Self::is_layout_container(widget.kind))
                        })
                    {
                        planned.iter().position(|child| child.anchored.is_none())
                    } else {
                        None
                    }
                });
                if let Some(index) = target {
                    // Growth must stop at any anchored sibling that starts
                    // after the target: growing past it would paint the pane
                    // over that sibling (B-482: the file manager's split
                    // pane inflated over the anchored progress/status row).
                    let mut target_start = 0;
                    let mut cursor = 0;
                    for (position, child) in planned.iter().enumerate() {
                        if child.anchored.is_some() {
                            continue;
                        }
                        if position == index {
                            target_start = cursor;
                            break;
                        }
                        cursor += if horizontal {
                            child.width
                        } else {
                            child.height
                        } + gap;
                    }
                    let target_end = target_start
                        + if horizontal {
                            planned[index].width
                        } else {
                            planned[index].height
                        };
                    let mut extra = main_available - total;
                    for child in &planned {
                        if let Some((x, y)) = child.anchored {
                            let start = if horizontal { x } else { y };
                            if start >= target_end {
                                extra = extra.min(start - target_end);
                            }
                        }
                    }
                    let extra = extra.max(0);
                    if extra > 0 {
                        if horizontal {
                            planned[index].width += extra;
                        } else {
                            planned[index].height += extra;
                        }
                    }
                }
            }
        }

        let mut cursor_x = padding;
        // Group boxes draw their caption on the frame's top edge; start the
        // children below that band so nothing overlaps the title.
        let mut cursor_y = if parent_kind == Some(WidgetKind::GroupBox) {
            GROUPBOX_TITLE_INSET + padding
        } else {
            padding
        };
        let mut content_width = 0;
        let mut content_height = 0;
        let mut placements = Vec::with_capacity(planned.len());

        for child in &planned {
            let (x, y) = match child.anchored {
                Some(position) => position,
                None => (cursor_x, cursor_y),
            };
            placements.push((child.id, (x, y, child.width, child.height)));
            content_width = content_width.max(x + child.width);
            content_height = content_height.max(y + child.height);
            if child.anchored.is_none() {
                if horizontal {
                    cursor_x = x + child.width + gap;
                } else {
                    cursor_y = y + child.height + gap;
                }
            }
        }

        // The leading inset is already in the cursors above; add the trailing
        // inset so an auto-sized container reports the full content box.
        Ok((
            placements,
            (content_width + padding, content_height + padding),
        ))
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

        let (placements, (content_width, content_height)) = self.layout_plan(widget_id, None)?;
        if placements.is_empty() {
            return Ok((0, 0));
        }

        Ok((content_width.max(1), content_height.max(1)))
    }

    /// Applies automatic layout to `parent_id` and all nested containers:
    /// plans the children inside the parent's current box, assigns their
    /// rects, then lays out nested containers inside the sizes they were just
    /// given. Anchored children keep their explicit positions and sizes.
    fn reflow_children(&mut self, parent_id: WidgetId) -> GuiResult<()> {
        let Some(parent) = self.widgets.get(&parent_id) else {
            return Err(GuiError::WidgetNotFound(parent_id.0));
        };
        let available = self.client_size(parent.hwnd)?;

        let (placements, _content) = self.layout_plan(parent_id, Some(available))?;

        for (child_id, (x, y, width, height)) in &placements {
            let Some(child) = self.widgets.get(child_id) else {
                continue;
            };

            // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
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
        // Tab pages are child windows placed by `layout_tab_pages`, but the
        // shared layout pass (`Ui::compute_layout`) also writes taffy-derived
        // geometry for every node, pages included. Reassert the
        // strip-relative placement after every reflow so a control that was
        // just resized keeps its pages inside the display area instead of on
        // the headers (B-862).
        let tab_ids: Vec<WidgetId> = self.tab_pages.keys().copied().collect();
        for tabs_id in tab_ids {
            if self.widgets.contains_key(&tabs_id) {
                let _ = self.layout_tab_pages(tabs_id);
            }
        }
        Ok(())
    }

    pub fn run_message_loop() -> GuiResult<()> {
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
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
    // SAFETY: Windows supplies this system-ABI callback for the active window/message dispatch; message structures are borrowed only for that call and payload pointers are used only in matching message branches.
    unsafe {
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
        const WM_CHAR: u32 = 0x0102;
        const WM_SYSKEYDOWN: u32 = 0x0104;
        const WM_SYSKEYUP: u32 = 0x0105;
        const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
        const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
        const WM_IME_COMPOSITION: u32 = 0x010F;
        const WM_CONTEXTMENU: u32 = 0x007B;
        const WM_CLOSE: u32 = 0x0010;
        const WM_DESTROY: u32 = 0x0002;
        const WM_SETFOCUS: u32 = 0x0007;
        const WM_KILLFOCUS: u32 = 0x0008;
        const WM_PAINT: u32 = 0x000F;
        const WM_ERASEBKGND: u32 = 0x0014;
        const WM_CTLCOLORBTN: u32 = 0x0135;
        const WM_CTLCOLORDLG: u32 = 0x0136;
        const WM_CTLCOLOREDIT: u32 = 0x0133;
        const WM_CTLCOLORLISTBOX: u32 = 0x0134;
        const WM_CTLCOLORSCROLLBAR: u32 = 0x0137;
        const WM_CTLCOLORSTATIC: u32 = 0x0138;
        const WM_NOTIFY: u32 = 0x004E;
        const WM_DROPFILES: u32 = 0x0233;
        const WM_SIZE: u32 = 0x0005;

        if msg == WM_DROPFILES {
            return LRESULT(0);
        }

        if msg == WM_CLOSE {
            // PA-101f: a guarded window reports the request instead of closing;
            // the app answers through `set_close_guard` + `remove` and the window
            // stays alive in the meantime. Unguarded windows fall through to the
            // default handling (destroy + `WM_DESTROY`).
            if !GetPropW(hwnd, w!("NATIVE_GUI_CLOSE_GUARD")).0.is_null() {
                let _ = PostMessageW(Some(hwnd), WM_BRIDGED_CLOSE_REQUEST, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
        }

        if msg == WM_GETOBJECT {
            // MSAA clients (and the UIA MSAA bridge) ask for the client object.
            if lparam.0 as i32 == OBJID_CLIENT.0 {
                if let Some(snapshot) = read_a11y_snapshot(hwnd) {
                    let accessible: IAccessible =
                        NativeGuiAccessible::from_snapshot(snapshot, hwnd).into();
                    return LresultFromObject(&IAccessible::IID, wparam, &accessible);
                }
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            // UIA clients ask for the root object provider (DEFENSE-007b/B-554).
            if lparam.0 as i32 == UiaRootObjectId {
                if let Some(provider) = get_or_create_uia_provider(hwnd) {
                    return UiaReturnRawElementProvider(hwnd, wparam, lparam, &provider);
                }
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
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
            // WINWIDGET-012a (B-562): a columned `ListView` reports through
            // `WM_NOTIFY`; translate the two notifications the shared contract
            // names into the command vocabulary the pump already maps, so
            // selection and activation keep one event path across both ListView
            // control modes. Programmatic changes carry the silent marker, so
            // setters stay echo-free (the `LISTBOX` path never echoes either).
            if is_list_view_control(header.hwndFrom)
                && GetPropW(header.hwndFrom, w!("NATIVE_GUI_LISTVIEW_SILENT"))
                    .0
                    .is_null()
            {
                const LBN_SELCHANGE: usize = 1;
                const LBN_DBLCLK: usize = 3;

                if header.code == NM_DBLCLK {
                    let _ = PostMessageW(
                        Some(hwnd),
                        WM_COMMAND,
                        WPARAM(LBN_DBLCLK << 16),
                        LPARAM(header.hwndFrom.0 as isize),
                    );
                    return LRESULT(0);
                }
                if header.code == LVN_ITEMCHANGED {
                    let item = &*(lparam.0 as *const NMLISTVIEW);
                    // Only a real selection change is bridged; focus-only
                    // notifications stay silent.
                    if item.uChanged.0 & LVIF_STATE.0 != 0
                        && (item.uNewState ^ item.uOldState) & LVIS_SELECTED.0 != 0
                    {
                        let _ = PostMessageW(
                            Some(hwnd),
                            WM_COMMAND,
                            WPARAM(LBN_SELCHANGE << 16),
                            LPARAM(header.hwndFrom.0 as isize),
                        );
                        return LRESULT(0);
                    }
                }
            }
            if header.code == TCN_SELCHANGE {
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_TAB_SELECT,
                    WPARAM(header.hwndFrom.0 as usize),
                    LPARAM(0),
                );
                return LRESULT(0);
            }
            if header.code == EN_SELCHANGE {
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_RICH_EDIT_SELCHANGE,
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
            if header.code == MCN_SELECT {
                let sel = &*(lparam.0 as *const NMSELCHANGE);
                let packed = ((sel.stSelStart.wYear as usize) << 16)
                    | (((sel.stSelStart.wMonth as usize) & 0xFF) << 8)
                    | ((sel.stSelStart.wDay as usize) & 0xFF);
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_CALENDAR_SELECT,
                    WPARAM(header.hwndFrom.0 as usize),
                    LPARAM(packed as isize),
                );
                return LRESULT(0);
            }
            if header.code == MCN_SELCHANGE {
                let sel = &*(lparam.0 as *const NMSELCHANGE);
                let packed = ((sel.stSelStart.wYear as usize) << 16)
                    | (((sel.stSelStart.wMonth as usize) & 0xFF) << 8)
                    | ((sel.stSelStart.wDay as usize) & 0xFF);
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_CALENDAR_MONTH_CHANGE,
                    WPARAM(header.hwndFrom.0 as usize),
                    LPARAM(packed as isize),
                );
                return LRESULT(0);
            }
            if header.code == TBN_DROPDOWN {
                // NPC-008a: a dropdown tool asked for its menu; the app composes
                // it after the pump reports `UiEvent::ToolDropdown`.
                let toolbar = &*(lparam.0 as *const NMTOOLBARW);
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_TOOLBAR_DROPDOWN,
                    WPARAM(header.hwndFrom.0 as usize),
                    LPARAM(toolbar.iItem as isize),
                );
                return LRESULT(0);
            }
            if header.code == TBN_HOTITEMCHANGE {
                // `idNew` is the newly hot button's command id (0 when the
                // pointer left the bar).
                let hot = &*(lparam.0 as *const NMTBHOTITEM);
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_TOOLBAR_HOVER,
                    WPARAM(header.hwndFrom.0 as usize),
                    LPARAM(hot.idNew as isize),
                );
                return LRESULT(0);
            }
            if header.code == TBN_GETINFOTIPW {
                // Answered synchronously from the toolbar's tooltip table; an
                // empty entry leaves the control's default label tooltip.
                let info = &mut *(lparam.0 as *mut NMTBGETINFOTIPW);
                if fill_toolbar_tooltip(info) {
                    return LRESULT(1);
                }
            }
        }

        if msg == WM_SIZE {
            // `WM_SIZE` is a sent message, so the pump never dequeues it; re-post
            // it as a bridged message from top-level windows so the pump can
            // reflow the auto layout and emit `UiEvent::WindowResized` for real
            // resizes (B-354). Child resizes happen constantly during reflow and
            // must not echo back into the pump. Falls through to the default
            // handling so normal window behavior is unchanged.
            let top_level = GetParent(hwnd)
                .map(|parent| parent.0.is_null())
                .unwrap_or(true);
            if top_level {
                let width = (lparam.0 as u32 & 0xFFFF) as i32;
                let height = ((lparam.0 as u32 >> 16) & 0xFFFF) as i32;
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_RESIZE,
                    WPARAM(width as usize),
                    LPARAM(height as isize),
                );
            }
        }

        if msg == WM_DPICHANGED {
            // Also a sent message: re-post it so the pump can surface the typed
            // `UiEvent::DisplayChanged` for the window's (possibly new) monitor
            // (CAP-005). Falls through to the default handling so the window
            // still resizes to the suggested rectangle.
            let top_level = GetParent(hwnd)
                .map(|parent| parent.0.is_null())
                .unwrap_or(true);
            if top_level {
                let _ = PostMessageW(Some(hwnd), WM_BRIDGED_DPI_CHANGE, wparam, lparam);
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

        if msg == WM_KEYDOWN {
            // Raw key input is bridged for every widget the backend owns
            // (CAP-002c generalized the Canvas-only B-058 events); the pump
            // resolves menu accelerators before the widget sees `KeyDown`.
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_KEY_DOWN, wparam, lparam);
            return LRESULT(0);
        }

        if msg == WM_SYSKEYDOWN {
            // Alt combinations report as key events too, but the message must
            // keep its default handling (Alt+F4 and the system menu depend on
            // it), so this branch falls through to `DefWindowProcW`.
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_KEY_DOWN, wparam, lparam);
        }

        if msg == WM_KEYUP {
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_KEY_UP, wparam, lparam);
            return LRESULT(0);
        }

        if msg == WM_SYSKEYUP {
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_KEY_UP, wparam, lparam);
        }

        if msg == WM_CHAR {
            // Committed text: `TranslateMessage` generates `WM_CHAR` for direct
            // typing, and the IME/default processing generates it for commit
            // results. The pump joins surrogate pairs into one `UiEvent::Char`.
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_CHAR, wparam, lparam);
        }

        if msg == WM_IME_STARTCOMPOSITION
            || msg == WM_IME_COMPOSITION
            || msg == WM_IME_ENDCOMPOSITION
        {
            // IME composition lifecycle (CAP-002c). Backend-owned window classes
            // fall through to the default procedure, which turns commit results
            // (`GCS_RESULTSTR`) into `WM_CHAR` messages that the `WM_CHAR`
            // branch above bridges; only the preedit half is bridged here, so
            // these windows report one `Char` per commit. Standard controls
            // process commits internally without that `WM_CHAR`, so their
            // result strings are bridged by `control_subclass_proc` instead
            // (B-228).
            let is_preedit = msg != WM_IME_COMPOSITION || (lparam.0 as u32 & GCS_COMPSTR.0) != 0;
            if is_preedit {
                let bridge = match msg {
                    WM_IME_STARTCOMPOSITION => WM_BRIDGED_IME_START,
                    WM_IME_ENDCOMPOSITION => WM_BRIDGED_IME_END,
                    _ => WM_BRIDGED_IME_UPDATE,
                };
                let _ = PostMessageW(Some(hwnd), bridge, wparam, lparam);
            }
        }

        if msg == WM_SETFOCUS || msg == WM_KILLFOCUS {
            // Bridge native focus transitions (B-224) and fall through to the
            // default handling so the system focus state stays consistent.
            let bridge = if msg == WM_SETFOCUS {
                WM_BRIDGED_FOCUS_IN
            } else {
                WM_BRIDGED_FOCUS_OUT
            };
            let _ = PostMessageW(Some(hwnd), bridge, wparam, lparam);

            if msg == WM_KILLFOCUS {
                // Popup focus dismissal (B-1046)
                let dismiss_prop = GetPropW(hwnd, w!("NATIVE_GUI_POPUP_DISMISS_FOCUS"));
                if !dismiss_prop.0.is_null() {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    let _ = PostMessageW(
                        Some(hwnd),
                        crate::window::WM_BRIDGED_POPUP_DISMISSED,
                        WPARAM(2),
                        LPARAM(0),
                    );
                }
            }
        }

        if msg == WM_CONTEXTMENU {
            // NPC-008a: a right-click on a toolbar tool is a context request the
            // app answers by composing a menu, so the coordinates are bridged and
            // the pump hit-tests the tool (`UiEvent::ToolContext`). Widgets with
            // a menu attached through `attach_context_menu` keep the native popup
            // path below.
            let child = HWND(wparam.0 as *mut _);
            if !child.0.is_null() && !GetPropW(child, w!("NATIVE_GUI_TOOLBAR_TIPS")).0.is_null() {
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_TOOLBAR_CONTEXT,
                    WPARAM(child.0 as usize),
                    lparam,
                );
                return LRESULT(0);
            }
            // Pop up the menu attached via `attach_context_menu`. The chosen
            // command is bridged through WM_BRIDGED_COMMAND so the backend maps
            // it to `UiEvent::MenuItemSelected` like any other menu selection.
            let prop = GetPropW(hwnd, w!("NATIVE_GUI_CONTEXT_MENU"));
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
            let prop = GetPropW(child, w!("NATIVE_GUI_BG_BRUSH"));

            // Theme application (CAP-004b) records the resolved text and surface
            // colors as window props; per-widget overrides replace them.
            {
                let hdc = HDC(wparam.0 as *mut _);
                if let Some(foreground) = read_color_prop(child, w!("NATIVE_GUI_FG_COLOR")) {
                    let _ = SetTextColor(hdc, foreground);
                }
                if let Some(surface) = read_color_prop(child, w!("NATIVE_GUI_BG_COLOR")) {
                    let _ = SetBkColor(hdc, surface);
                }
            }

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
                let link = GetPropW(child, w!("NATIVE_GUI_LINK"));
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
                    // Static labels and option controls paint their background
                    // with the returned brush even when the DC is transparent, so
                    // on a themed surface answer with the nearest ancestor's
                    // theme brush; without one, keep the classic transparent
                    // fallback (the parent paints behind the control).
                    let mut ancestor = GetParent(child).unwrap_or_default();
                    while !ancestor.0.is_null() {
                        let ancestor_brush = GetPropW(ancestor, w!("NATIVE_GUI_BG_BRUSH"));
                        if !ancestor_brush.0.is_null() {
                            // Static text paints its box with the DC background
                            // color, so match it to the borrowed brush (B-253);
                            // the default white would box the glyphs and make
                            // themed labels illegible.
                            if let Some(color) = read_color_prop(ancestor, w!("NATIVE_GUI_BG_COLOR")) {
                                let hdc = HDC(wparam.0 as *mut _);
                                let _ = SetBkColor(hdc, color);
                            }
                            return LRESULT(ancestor_brush.0 as isize);
                        }
                        ancestor = GetParent(ancestor).unwrap_or_default();
                    }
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
            // the control instead of being clipped at its natural size, and
            // owner-drawn push buttons (a background color forced the style,
            // B-360) paint their filled face here.
            let item = &*(lparam.0 as *const DRAWITEMSTRUCT);
            if item.CtlType == ODT_STATIC {
                paint_image_asset(item.hDC, item.hwndItem, &item.rcItem);
                return LRESULT(1);
            }
            if item.CtlType == ODT_BUTTON {
                paint_background_button(item);
                return LRESULT(1);
            }
        }

        if msg == WM_ERASEBKGND {
            // Themed windows fill with their attached brush instead of the
            // class stock background (CAP-004b); controls keep the default path.
            let prop = GetPropW(hwnd, w!("NATIVE_GUI_BG_BRUSH"));
            if !prop.0.is_null() {
                let hdc = HDC(wparam.0 as *mut _);
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                let _ = FillRect(hdc, &rect, HBRUSH(prop.0));
                return LRESULT(1);
            }
        }

        if msg == WM_PAINT {
            // Canvas widgets replay their raster surface (PA-101a) and/or their
            // stored scene; both are attached as window properties by
            // `set_canvas_surface`/`set_canvas_scene`. The built-in demo cube is
            // a property too, so a later paint cannot erase it (B-457).
            let surface_prop = GetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SURFACE"));
            let scene_prop = GetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SCENE"));
            let demo_prop = GetPropW(hwnd, w!("NATIVE_GUI_DEMO_CUBE"));
            if !surface_prop.0.is_null() || !scene_prop.0.is_null() || !demo_prop.0.is_null() {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if !surface_prop.0.is_null() {
                    paint_canvas_surface(hdc, &*(surface_prop.0 as *const CanvasSurfaceProp));
                }
                if !scene_prop.0.is_null() {
                    paint_canvas_scene(
                        hdc,
                        &*(scene_prop.0 as *const CanvasScene),
                        surface_prop.0.is_null(),
                    );
                }
                if !demo_prop.0.is_null() && surface_prop.0.is_null() && scene_prop.0.is_null() {
                    let mut rect = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rect);
                    paint_colored_cube(hdc, rect.right - rect.left, rect.bottom - rect.top);
                }
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
        }

        if msg == WM_DESTROY {
            // Release the background brush attached by `set_background_color`
            // and clear the slot so no stale handle can be read back (B-556).
            let prop = GetPropW(hwnd, w!("NATIVE_GUI_BG_BRUSH"));
            if !prop.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(prop.0));
                let _ = RemovePropW(hwnd, w!("NATIVE_GUI_BG_BRUSH"));
            }
            // Theme application attaches the packed surface/text colors as
            // window props; they carry no allocation of their own.
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_BG_COLOR"));
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_FG_COLOR"));
            // Release the canvas scene attached by `set_canvas_scene`.
            let scene_prop = GetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SCENE"));
            if !scene_prop.0.is_null() {
                drop(Box::from_raw(scene_prop.0 as *mut CanvasScene));
            }
            // Release the raster surface attached by `set_canvas_surface`.
            let surface_prop = GetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SURFACE"));
            if !surface_prop.0.is_null() {
                drop(Box::from_raw(surface_prop.0 as *mut CanvasSurfaceProp));
            }
            // The demo-cube flag carries no allocation of its own.
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DEMO_CUBE"));
            // Release the toolbar tooltip table attached by `apply_toolbar_items`.
            let tips_prop = GetPropW(hwnd, w!("NATIVE_GUI_TOOLBAR_TIPS"));
            if !tips_prop.0.is_null() {
                drop(Box::from_raw(tips_prop.0 as *mut Vec<u16>));
            }
            // Release the UI Automation provider cache (DEFENSE-007b/B-554).
            drop_uia_provider(hwnd);
            // Release the accessibility snapshot attached by `create_widget`.
            drop_a11y_snapshot(hwnd);
            if GetParent(hwnd).unwrap_or(HWND(null_mut())).0.is_null() {
                PostQuitMessage(0);
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

/// Accessibility snapshot served by `WM_GETOBJECT` for every widget: the
/// backend-owned window classes (`Window`, `Container`, `SplitPane`,
/// `Canvas`, `DataGrid`) answer from their window procedures (the MSAA
/// client object for `OBJID_CLIENT` and the native UIA root provider for
/// `UiaRootObjectId`, DEFENSE-007/B-332), and standard controls answer from
/// the accessibility subclass installed by `create_widget` (B-221).
#[derive(Clone)]
struct A11ySnapshot {
    name: Option<String>,
    description: Option<String>,
    role: AccessibleRole,
    state: AccessibilityState,
    default_action: Option<&'static str>,
    /// Shared widget id carried from the creating spec (DEFENSE-007b, part
    /// d): served as the UIA automation id. `None` for snapshots synthesized
    /// without a spec.
    id: Option<WidgetId>,
}

/// Widget kinds whose window class is registered by this backend, so
/// `WM_GETOBJECT` reaches `window_proc` / `data_grid_window_proc`. Every
/// other kind is a standard control, which receives the accessibility
/// subclass installed by `create_widget` (B-221) instead.
fn backend_owned_window(kind: WidgetKind) -> bool {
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
        id: Some(spec.id),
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
        id: None,
    }
}

/// Replaces the accessibility snapshot stored on `hwnd`.
unsafe fn write_a11y_snapshot(hwnd: HWND, snapshot: A11ySnapshot) {
    // SAFETY: child.hwnd is a live child of its assigned parent; SetWindowPos receives scalar coordinates and dimensions from the computed layout plan.
    unsafe {
        drop_a11y_snapshot(hwnd);
        let boxed = Box::into_raw(Box::new(snapshot));
        let _ = SetPropW(hwnd, w!("NATIVE_GUI_A11Y"), Some(HANDLE(boxed as *mut _)));
    }
}

/// Releases the accessibility snapshot stored on `hwnd`.
unsafe fn drop_a11y_snapshot(hwnd: HWND) {
    // SAFETY: NATIVE_GUI_A11Y is a private property on the live HWND; its Box is installed, borrowed, removed and reconstructed only through the paired ownership helpers.
    unsafe {
        let prop = GetPropW(hwnd, w!("NATIVE_GUI_A11Y"));
        if !prop.0.is_null() {
            drop(Box::from_raw(prop.0 as *mut A11ySnapshot));
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_A11Y"));
        }
    }
}

/// Clones the accessibility snapshot stored on `hwnd`, when present.
unsafe fn read_a11y_snapshot(hwnd: HWND) -> Option<A11ySnapshot> {
    // SAFETY: NATIVE_GUI_A11Y is a private property on the live HWND; its Box is installed, borrowed, removed and reconstructed only through the paired ownership helpers.
    unsafe {
        let prop = GetPropW(hwnd, w!("NATIVE_GUI_A11Y"));
        if prop.0.is_null() {
            None
        } else {
            Some((*(prop.0 as *const A11ySnapshot)).clone())
        }
    }
}

/// Read-modify-write helper: reuses the existing snapshot, or seeds a default
/// one when the property is missing.
unsafe fn update_a11y_snapshot(
    hwnd: HWND,
    kind: WidgetKind,
    update: impl FnOnce(&mut A11ySnapshot),
) {
    // SAFETY: NATIVE_GUI_A11Y is a private property on the live HWND; its Box is installed, borrowed, removed and reconstructed only through the paired ownership helpers.
    unsafe {
        let mut snapshot = read_a11y_snapshot(hwnd).unwrap_or_else(|| fallback_snapshot(kind));
        update(&mut snapshot);
        write_a11y_snapshot(hwnd, snapshot);
    }
}

/// Subclasses a standard control so `WM_GETOBJECT` answers from the shared
/// CAP-001 snapshot (B-221), `WM_SETFOCUS`/`WM_KILLFOCUS` answer as bridged
/// `FocusChanged` events (B-224), and raw keys, committed characters, and
/// the IME composition lifecycle answer as the CAP-002c keyboard events.
/// The previous procedure is parked in a window property, so the subclass
/// composes with the other standard-control subclasses (`NATIVE_GUI_ORIG_PROC` for
/// Enter handling, `NATIVE_GUI_LINK_PROC` for the link cursor).
unsafe fn install_control_subclass(hwnd: HWND) {
    // SAFETY: hwnd is a live standard control on the UI thread; its current WNDPROC is saved in NATIVE_GUI_ORIG_PROC before installing the ABI-compatible subclass callback.
    unsafe {
        let original = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        let _ = SetPropW(
            hwnd,
            w!("NATIVE_GUI_A11Y_ORIG_PROC"),
            Some(HANDLE(original as usize as *mut core::ffi::c_void)),
        );
        SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            control_subclass_proc as *const () as usize as isize,
        );
    }
}

/// Serves the accessibility snapshot on `WM_GETOBJECT`, bridges focus
/// transitions, raw keys, committed characters, and the IME composition
/// lifecycle, and releases the snapshot on `WM_DESTROY` for standard
/// controls; every other message is forwarded to the control's previous
/// procedure so native behavior (text input, cursor changes, painting) is
/// untouched.
unsafe extern "system" fn control_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows supplies this system-ABI callback for the active window/message dispatch; message structures are borrowed only for that call and payload pointers are used only in matching message branches.
    unsafe {
        const WM_DESTROY: u32 = 0x0002;
        const WM_PAINT: u32 = 0x000F;
        const WM_SETFOCUS: u32 = 0x0007;
        const WM_KILLFOCUS: u32 = 0x0008;
        const WM_KEYDOWN: u32 = 0x0100;
        const WM_KEYUP: u32 = 0x0101;
        const WM_CHAR: u32 = 0x0102;
        const WM_SYSKEYDOWN: u32 = 0x0104;
        const WM_SYSKEYUP: u32 = 0x0105;
        const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
        const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
        const WM_IME_COMPOSITION: u32 = 0x010F;
        const WM_MOUSEMOVE: u32 = 0x0200;
        const WM_LBUTTONDOWN: u32 = 0x0201;
        const WM_LBUTTONUP: u32 = 0x0202;
        const WM_CAPTURECHANGED: u32 = 0x0215;

        if msg == WM_GETOBJECT && lparam.0 as i32 == OBJID_CLIENT.0 {
            if let Some(snapshot) = read_a11y_snapshot(hwnd) {
                let accessible: IAccessible = NativeGuiAccessible::from_snapshot(snapshot, hwnd).into();
                return LresultFromObject(&IAccessible::IID, wparam, &accessible);
            }
        }
        // The `UiaRootObjectId` form of `WM_GETOBJECT` is forwarded untouched:
        // standard controls already ship native UI Automation providers, and the
        // shared metadata they expose to MSAA stays reachable through the UIA
        // MSAA bridge (DEFENSE-007/B-332 evaluation).
        if msg == WM_SETFOCUS || msg == WM_KILLFOCUS {
            let bridge = if msg == WM_SETFOCUS {
                WM_BRIDGED_FOCUS_IN
            } else {
                WM_BRIDGED_FOCUS_OUT
            };
            let _ = PostMessageW(Some(hwnd), bridge, wparam, lparam);
        }
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            // Standard controls keep their native key handling; the bridge only
            // observes the stroke so the pump can report `KeyDown`/`KeyUp` and
            // apply accelerator precedence (CAP-002c).
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_KEY_DOWN, wparam, lparam);
        }
        if msg == WM_KEYUP || msg == WM_SYSKEYUP {
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_KEY_UP, wparam, lparam);
        }
        if msg == WM_CHAR {
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_CHAR, wparam, lparam);
        }
        if msg == WM_IME_STARTCOMPOSITION {
            // INPUT-001b: the completion bridge observes the shell popup rather
            // than consuming keys, so it records when a composition owns the
            // keyboard and stays silent until the composition ends (CAP-002c).
            let _ = SetPropW(hwnd, w!("NATIVE_GUI_IME_COMPOSING"), Some(HANDLE(hwnd.0)));
        }
        if msg == WM_IME_ENDCOMPOSITION {
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_IME_COMPOSING"));
        }
        if msg == WM_IME_STARTCOMPOSITION
            || msg == WM_IME_COMPOSITION
            || msg == WM_IME_ENDCOMPOSITION
        {
            // IME commit results (B-228): a standard text control processes its
            // composition internally, so the committed text never reaches the
            // application as `WM_CHAR` (direct typing still does, and stays on
            // that path with no second event here). Snapshot the result string
            // while the IME context holds it and bridge the commit so the pump
            // reports the CAP-002c `UiEvent::Char`.
            if msg == WM_IME_COMPOSITION && (lparam.0 as u32 & GCS_RESULTSTR.0) != 0 {
                if let Some(text) = read_ime_result(hwnd) {
                    if !text.is_empty() {
                        store_ime_result(hwnd, text);
                    }
                }
                let _ = PostMessageW(Some(hwnd), WM_BRIDGED_IME_COMMIT, wparam, lparam);
            }
            // The preedit half of `WM_IME_COMPOSITION` carries the composition
            // lifecycle alongside the control's own handling (CAP-002c).
            let is_preedit = msg != WM_IME_COMPOSITION || (lparam.0 as u32 & GCS_COMPSTR.0) != 0;
            if is_preedit {
                let bridge = match msg {
                    WM_IME_STARTCOMPOSITION => WM_BRIDGED_IME_START,
                    WM_IME_ENDCOMPOSITION => WM_BRIDGED_IME_END,
                    _ => WM_BRIDGED_IME_UPDATE,
                };
                let _ = PostMessageW(Some(hwnd), bridge, wparam, lparam);
            }
        }
        if msg == WM_LBUTTONDOWN && !GetPropW(hwnd, w!("NATIVE_GUI_DRAG_SOURCE")).0.is_null() {
            // Row drag arming (FS-311/B-485): remember where the press landed.
            // The drag only starts once the pointer moves past the system drag
            // threshold, so a plain click or double-click keeps its native
            // behavior (selection, `LBN_DBLCLK` -> `Activated`).
            let packed = ((lparam.0 as u32) & 0xFFFF) | (((lparam.0 as u32) >> 16) & 0xFFFF) << 16;
            let _ = SetPropW(
                hwnd,
                w!("NATIVE_GUI_DRAG_PRESS"),
                Some(HANDLE(packed as usize as *mut core::ffi::c_void)),
            );
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DRAG_ACTIVE"));
        }
        if msg == WM_MOUSEMOVE
            && !GetPropW(hwnd, w!("NATIVE_GUI_DRAG_SOURCE")).0.is_null()
            && !GetPropW(hwnd, w!("NATIVE_GUI_DRAG_PRESS")).0.is_null()
            && GetPropW(hwnd, w!("NATIVE_GUI_DRAG_ACTIVE")).0.is_null()
        {
            let press = GetPropW(hwnd, w!("NATIVE_GUI_DRAG_PRESS")).0 as usize;
            let press_x = ((press & 0xFFFF) as u16) as i16 as i32;
            let press_y = (((press >> 16) & 0xFFFF) as u16) as i16 as i32;
            let current_x = (((lparam.0 as u32) & 0xFFFF) as u16) as i16 as i32;
            let current_y = ((((lparam.0 as u32) >> 16) & 0xFFFF) as u16) as i16 as i32;
            let threshold_x = GetSystemMetrics(SM_CXDRAG).max(2);
            let threshold_y = GetSystemMetrics(SM_CYDRAG).max(2);
            if (current_x - press_x).abs() > threshold_x
                || (current_y - press_y).abs() > threshold_y
            {
                // Mark the drag before bridging so further moves stay silent.
                let _ = SetPropW(hwnd, w!("NATIVE_GUI_DRAG_ACTIVE"), Some(HANDLE(hwnd.0)));
                let _ = PostMessageW(Some(hwnd), WM_BRIDGED_DRAG_START, wparam, lparam);
            }
        }
        if msg == WM_LBUTTONUP && !GetPropW(hwnd, w!("NATIVE_GUI_DRAG_SOURCE")).0.is_null() {
            // A release only completes a drag when the pointer actually crossed
            // the threshold; the drop target is resolved in screen space because
            // the release goes to the captured drag source, not to the control
            // under the pointer (cross-control drops: grid -> tree/places).
            let dragging = !GetPropW(hwnd, w!("NATIVE_GUI_DRAG_ACTIVE")).0.is_null();
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DRAG_PRESS"));
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DRAG_ACTIVE"));
            if dragging {
                let mut point = POINT {
                    x: (((lparam.0 as u32) & 0xFFFF) as u16) as i16 as i32,
                    y: ((((lparam.0 as u32) >> 16) & 0xFFFF) as u16) as i16 as i32,
                };
                let _ = ClientToScreen(hwnd, &mut point);
                let target = WindowFromPoint(point);
                let mut local = point;
                let _ = ScreenToClient(target, &mut local);
                let packed = ((local.x as u16) as usize) | (((local.y as u16) as usize) << 16);
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_DROP,
                    WPARAM(packed),
                    LPARAM(target.0 as isize),
                );
            }
        }
        if msg == WM_CAPTURECHANGED && !GetPropW(hwnd, w!("NATIVE_GUI_DRAG_SOURCE")).0.is_null() {
            // The press was lost (another window took capture): disarm without
            // bridging a drop.
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DRAG_PRESS"));
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DRAG_ACTIVE"));
        }
        if msg == WM_DESTROY {
            drop_uia_provider(hwnd);
            drop_a11y_snapshot(hwnd);
            drop_ime_result(hwnd);
        }

        if msg == WM_PAINT {
            // `VulkanCanvas` is a standard STATIC control, so its own paint would
            // erase the built-in demo cube; when the window carries the flag,
            // replay the cube here instead (B-457).
            let demo_prop = GetPropW(hwnd, w!("NATIVE_GUI_DEMO_CUBE"));
            if !demo_prop.0.is_null() {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                paint_colored_cube(hdc, rect.right - rect.left, rect.bottom - rect.top);
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
        }

        let original = GetPropW(hwnd, w!("NATIVE_GUI_A11Y_ORIG_PROC"));
        if original.0.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let original_fn: WNDPROC = Some(std::mem::transmute::<
            usize,
            unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
        >(original.0 as usize));
        CallWindowProcW(original_fn, hwnd, msg, wparam, lparam)
    }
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
        Role::Toolbar => ROLE_SYSTEM_TOOLBAR,
    };
    value as i32
}

fn variant_i4(value: i32) -> VARIANT {
    let mut variant = VARIANT::default();

    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
    unsafe {
        (*variant.Anonymous.Anonymous).vt = VT_I4;
        (*variant.Anonymous.Anonymous).Anonymous.lVal = value;
    }
    variant
}

fn variant_i4_value(variant: &VARIANT) -> Option<i32> {
    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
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

fn variant_dispatch(object: IDispatch) -> VARIANT {
    let mut variant = VARIANT::default();

    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
    unsafe {
        (*variant.Anonymous.Anonymous).vt = VT_DISPATCH;
        (*variant.Anonymous.Anonymous).Anonymous.pdispVal = ManuallyDrop::new(Some(object));
    }
    variant
}

/// Reads the navigated-to accessible object out of an `accNavigate` result.
#[cfg(test)]
fn variant_dispatch_value(variant: &VARIANT) -> Option<IDispatch> {
    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
    unsafe {
        if (*variant.Anonymous.Anonymous).vt != VT_DISPATCH {
            return None;
        }
        ManuallyDrop::into_inner((*variant.Anonymous.Anonymous).Anonymous.pdispVal.clone())
    }
}

fn variant_is_empty(variant: &VARIANT) -> bool {
    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
    unsafe { (*variant.Anonymous.Anonymous).vt == VT_EMPTY }
}

/// System standard accessible object for `hwnd`, when oleacc provides one for
/// its window class. Delegating the members the shared model does not
/// describe keeps the system behavior (item children, values, default
/// actions, hit-testing) intact for the windows whose `WM_GETOBJECT` this
/// backend now answers itself.
fn standard_accessible(hwnd: HWND) -> Option<IAccessible> {
    // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
    unsafe {
        let mut raw: *mut core::ffi::c_void = null_mut();
        CreateStdAccessibleObject(hwnd, OBJID_CLIENT.0, &IAccessible::IID, &mut raw).ok()?;
        if raw.is_null() {
            None
        } else {
            Some(IAccessible::from_raw(raw))
        }
    }
}

/// Accessible object of another window, used for parent and sibling
/// navigation.
fn accessible_dispatch(hwnd: HWND) -> Option<IDispatch> {
    // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
    unsafe {
        let mut raw: *mut core::ffi::c_void = null_mut();
        AccessibleObjectFromWindow(hwnd, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw)
            .ok()?;
        if raw.is_null() {
            return None;
        }
        let accessible = IAccessible::from_raw(raw);
        // `from_raw` owns the reference oleacc handed out; the `cast` query
        // holds its own reference to the same object.
        accessible.cast::<IDispatch>().ok()
    }
}

fn sibling_window(hwnd: HWND, cmd: GET_WINDOW_CMD) -> Option<HWND> {
    // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
    unsafe { GetWindow(hwnd, cmd).ok().filter(|next| !next.0.is_null()) }
}

fn is_visible_window(hwnd: HWND) -> bool {
    // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
    unsafe { IsWindowVisible(hwnd).as_bool() }
}

/// Length of the overlap between two 1-D intervals (negative when apart).
fn interval_overlap(start_a: i32, end_a: i32, start_b: i32, end_b: i32) -> i64 {
    (end_a.min(end_b) - start_a.max(start_b)) as i64
}

/// Distance to `to` for an arrow direction: `None` when `to` does not lie in
/// that direction from `from` (no room, or only overlapping).
fn direction_gap(navdir: u32, from: &RECT, to: &RECT) -> Option<i64> {
    let horizontal = interval_overlap(from.left, from.right, to.left, to.right) > 0;
    let vertical = interval_overlap(from.top, from.bottom, to.top, to.bottom) > 0;
    let gap = match navdir {
        NAVDIR_UP if horizontal => from.top as i64 - to.bottom as i64,
        NAVDIR_DOWN if horizontal => to.top as i64 - from.bottom as i64,
        NAVDIR_LEFT if vertical => from.left as i64 - to.right as i64,
        NAVDIR_RIGHT if vertical => to.left as i64 - from.right as i64,
        _ => return None,
    };
    (gap >= 0).then_some(gap)
}

/// MSAA object served by `WM_GETOBJECT`.
///
/// The shared CAP-001 model describes per-widget metadata, not a tree, so the
/// object answers name/description/role/state/default action from the
/// snapshot and delegates everything else to the system standard object
/// (`CreateStdAccessibleObject`) when one exists — system-provided children,
/// values, hit-testing, and default actions stay available. When no system
/// object exists (custom window classes), parent/sibling navigation falls
/// back to walking window handles and location to the window rect, so the
/// replacement never loses the navigation the system object would provide.
#[windows::core::implement(IAccessible)]
struct NativeGuiAccessible {
    snapshot: A11ySnapshot,
    hwnd: isize,
    standard: Option<IAccessible>,
}

impl NativeGuiAccessible {
    fn from_snapshot(snapshot: A11ySnapshot, hwnd: HWND) -> Self {
        Self {
            snapshot,
            hwnd: hwnd.0 as isize,
            standard: standard_accessible(hwnd),
        }
    }

    fn handle(&self) -> HWND {
        HWND(self.hwnd as *mut core::ffi::c_void)
    }

    fn window_text(&self) -> Option<String> {
        // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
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

        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
        unsafe { GetWindowRect(self.handle(), &mut rect)? };
        Ok(rect)
    }

    /// Roles whose accessible value is the control's text (fallback when the
    /// system standard object cannot answer).
    fn text_value_role(&self) -> bool {
        matches!(
            self.snapshot.role,
            AccessibleRole::TextInput
                | AccessibleRole::TextArea
                | AccessibleRole::SpinBox
                | AccessibleRole::ComboBox
        )
    }

    /// Sibling navigation through window handles (B-221): `NEXT`/`PREVIOUS`
    /// return the next visible z-order sibling and the arrow directions the
    /// nearest visible sibling with an overlapping edge in that direction.
    fn navigate_window(&self, navdir: u32) -> Option<VARIANT> {
        let hwnd = self.handle();
        match navdir {
            NAVDIR_NEXT | NAVDIR_PREVIOUS => {
                let step = if navdir == NAVDIR_NEXT {
                    GW_HWNDNEXT
                } else {
                    GW_HWNDPREV
                };
                let mut current = hwnd;
                loop {
                    let next = sibling_window(current, step)?;
                    if is_visible_window(next) {
                        return accessible_dispatch(next).map(variant_dispatch);
                    }
                    current = next;
                }
            }
            NAVDIR_UP | NAVDIR_DOWN | NAVDIR_LEFT | NAVDIR_RIGHT => {
                let mut source = RECT::default();

                // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
                unsafe { GetWindowRect(hwnd, &mut source).ok()? };
                let mut best: Option<(i64, HWND)> = None;
                let mut current = sibling_window(hwnd, GW_HWNDFIRST);
                while let Some(candidate) = current {
                    if candidate != hwnd && is_visible_window(candidate) {
                        let mut rect = RECT::default();
                        if
                        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
                        unsafe { GetWindowRect(candidate, &mut rect).is_ok() } {
                            if let Some(gap) = direction_gap(navdir, &source, &rect) {
                                if best.is_none_or(|(best_gap, _)| gap < best_gap) {
                                    best = Some((gap, candidate));
                                }
                            }
                        }
                    }
                    current = sibling_window(candidate, GW_HWNDNEXT);
                }
                best.and_then(|(_, target)| accessible_dispatch(target).map(variant_dispatch))
            }
            _ => None,
        }
    }
}

#[allow(non_snake_case)]
impl IAccessible_Impl for NativeGuiAccessible_Impl {
    fn accParent(&self) -> windows::core::Result<IDispatch> {
        // Prefer the parent window's own accessible object (queried through
        // its `WM_GETOBJECT`). The harness-owned standard object resolves
        // child controls to a degraded proxy — a window role reported with
        // the control's own rectangle and name — so it is only the fallback
        // (top-level widgets, whose parent is the desktop).
        let parent =
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { GetParent(self.handle()) }.unwrap_or_default();
        if !parent.0.is_null() {
            if let Some(dispatch) = accessible_dispatch(parent) {
                return Ok(dispatch);
            }
        }
        if let Some(standard) = &self.standard {
            if let Ok(parent) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.accParent() }
            {
                return Ok(parent);
            }
        }
        Err(no_impl())
    }

    fn accChildCount(&self) -> windows::core::Result<i32> {
        if let Some(standard) = &self.standard {
            if let Ok(count) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.accChildCount() }
            {
                return Ok(count);
            }
        }
        // The shared model describes per-widget metadata, not a tree, so
        // windows without a system object report no children.
        Ok(0)
    }

    fn get_accChild(&self, varchild: &VARIANT) -> windows::core::Result<IDispatch> {
        if let Some(standard) = &self.standard {
            if let Ok(child) =
                // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
                unsafe { standard.get_accChild(varchild) }
            {
                return Ok(child);
            }
        }
        Err(invalid_arg())
    }

    fn get_accName(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if self.is_self(varchild) {
            if let Some(name) = &self.snapshot.name {
                return Ok(BSTR::from(name.as_str()));
            }
        }
        if let Some(standard) = &self.standard {
            if let Ok(name) =
                // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
                unsafe { standard.get_accName(varchild) }
            {
                if !name.is_empty() {
                    return Ok(name);
                }
            }
        }
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        self.window_text()
            .map(|value| BSTR::from(value.as_str()))
            .ok_or_else(member_not_found)
    }

    fn get_accValue(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if let Some(standard) = &self.standard {
            if let Ok(value) =
                // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
                unsafe { standard.get_accValue(varchild) }
            {
                if !value.is_empty() {
                    return Ok(value);
                }
            }
        }
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        if self.text_value_role() {
            if let Some(text) = self.window_text() {
                return Ok(BSTR::from(text.as_str()));
            }
        }
        Err(member_not_found())
    }

    fn get_accDescription(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if self.is_self(varchild) {
            if let Some(description) = self.snapshot.description.as_deref() {
                return Ok(BSTR::from(description));
            }
        }
        if let Some(standard) = &self.standard {
            if let Ok(description) =
                // SAFETY: VT_DISPATCH is checked before cloning the matching ManuallyDrop interface field, so the returned IDispatch owns its reference.
                unsafe { standard.get_accDescription(varchild) }
            {
                if !description.is_empty() {
                    return Ok(description);
                }
            }
        }
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        Err(member_not_found())
    }

    fn get_accRole(&self, varchild: &VARIANT) -> windows::core::Result<VARIANT> {
        if self.is_self(varchild) {
            return Ok(variant_i4(msaa_role(self.snapshot.role)));
        }
        if let Some(standard) = &self.standard {
            if let Ok(role) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.get_accRole(varchild) }
            {
                return Ok(role);
            }
        }
        Err(invalid_arg())
    }

    fn get_accState(&self, varchild: &VARIANT) -> windows::core::Result<VARIANT> {
        if self.is_self(varchild) {
            return Ok(variant_i4(msaa_state(&self.snapshot.state)));
        }
        if let Some(standard) = &self.standard {
            if let Ok(state) =
                // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
                unsafe { standard.get_accState(varchild) }
            {
                return Ok(state);
            }
        }
        Err(invalid_arg())
    }

    fn get_accHelp(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if let Some(standard) = &self.standard {
            if let Ok(help) =
                // SAFETY: hwnd is live and IsWindowVisible consumes only its scalar handle, returning a BOOL without exposing a pointer.
                unsafe { standard.get_accHelp(varchild) }
            {
                if !help.is_empty() {
                    return Ok(help);
                }
            }
        }
        Err(member_not_found())
    }

    fn get_accHelpTopic(
        &self,
        pszhelpfile: *mut BSTR,
        varchild: &VARIANT,
    ) -> windows::core::Result<i32> {
        if let Some(standard) = &self.standard {
            if let Ok(topic) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.get_accHelpTopic(pszhelpfile, varchild) }
            {
                return Ok(topic);
            }
        }
        Err(member_not_found())
    }

    fn get_accKeyboardShortcut(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if let Some(standard) = &self.standard {
            if let Ok(shortcut) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.get_accKeyboardShortcut(varchild) }
            {
                if !shortcut.is_empty() {
                    return Ok(shortcut);
                }
            }
        }
        Err(member_not_found())
    }

    fn accFocus(&self) -> windows::core::Result<VARIANT> {
        if let Some(standard) = &self.standard {
            if let Ok(focus) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.accFocus() }
            {
                if !variant_is_empty(&focus) {
                    return Ok(focus);
                }
            }
        }
        Ok(
            if
            // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
            unsafe { GetFocus() } == self.handle() {
                variant_i4(0)
            } else {
                VARIANT::default()
            },
        )
    }

    fn accSelection(&self) -> windows::core::Result<VARIANT> {
        if let Some(standard) = &self.standard {
            if let Ok(selection) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.accSelection() }
            {
                if !variant_is_empty(&selection) {
                    return Ok(selection);
                }
            }
        }
        Ok(VARIANT::default())
    }

    fn get_accDefaultAction(&self, varchild: &VARIANT) -> windows::core::Result<BSTR> {
        if self.is_self(varchild) {
            if let Some(action) = self.snapshot.default_action {
                return Ok(BSTR::from(action));
            }
        }
        if let Some(standard) = &self.standard {
            if let Ok(action) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.get_accDefaultAction(varchild) }
            {
                if !action.is_empty() {
                    return Ok(action);
                }
            }
        }
        if !self.is_self(varchild) {
            return Err(invalid_arg());
        }
        Err(member_not_found())
    }

    fn accSelect(&self, flagsselect: i32, varchild: &VARIANT) -> windows::core::Result<()> {
        if let Some(standard) = &self.standard {
            return
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { standard.accSelect(flagsselect, varchild) };
        }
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
            if let Some(standard) = &self.standard {
                return
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe {
                    standard.accLocation(pxleft, pytop, pcxwidth, pcyheight, varchild)
                };
            }
            return Err(invalid_arg());
        }
        let rect = self.window_rect()?;

        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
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

    fn accNavigate(&self, navdir: i32, varstart: &VARIANT) -> windows::core::Result<VARIANT> {
        if !self.is_self(varstart) {
            // Child elements are the standard object's to navigate.
            if let Some(standard) = &self.standard {
                if let Ok(target) =
                    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
                    unsafe { standard.accNavigate(navdir, varstart) }
                {
                    if !variant_is_empty(&target) {
                        return Ok(target);
                    }
                }
            }
            return Ok(VARIANT::default());
        }

        match navdir as u32 {
            NAVDIR_NEXT | NAVDIR_PREVIOUS | NAVDIR_UP | NAVDIR_DOWN | NAVDIR_LEFT
            | NAVDIR_RIGHT => {
                if let Some(target) = self.navigate_window(navdir as u32) {
                    return Ok(target);
                }
                if let Some(standard) = &self.standard {
                    if let Ok(target) =
                        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                        unsafe { standard.accNavigate(navdir, varstart) }
                    {
                        if !variant_is_empty(&target) {
                            return Ok(target);
                        }
                    }
                }
                Ok(VARIANT::default())
            }
            NAVDIR_FIRSTCHILD | NAVDIR_LASTCHILD => {
                if let Some(standard) = &self.standard {
                    if let Ok(target) =
                        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                        unsafe { standard.accNavigate(navdir, varstart) }
                    {
                        if !variant_is_empty(&target) {
                            return Ok(target);
                        }
                    }
                }
                Ok(VARIANT::default())
            }
            _ => Err(invalid_arg()),
        }
    }

    fn accHitTest(&self, xleft: i32, ytop: i32) -> windows::core::Result<VARIANT> {
        // Points outside the window never hit it (or its children), even
        // though the system standard object reports simple controls as hit.
        let rect = self.window_rect()?;
        let inside =
            xleft >= rect.left && xleft < rect.right && ytop >= rect.top && ytop < rect.bottom;
        if !inside || !is_visible_window(self.handle()) {
            return Ok(VARIANT::default());
        }
        if let Some(standard) = &self.standard {
            if let Ok(hit) =
                // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
                unsafe { standard.accHitTest(xleft, ytop) }
            {
                if !variant_is_empty(&hit) {
                    return Ok(hit);
                }
            }
        }
        Ok(variant_i4(0))
    }

    fn accDoDefaultAction(&self, varchild: &VARIANT) -> windows::core::Result<()> {
        if let Some(standard) = &self.standard {
            return
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { standard.accDoDefaultAction(varchild) };
        }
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
impl IDispatch_Impl for NativeGuiAccessible_Impl {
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

thread_local! {
    /// Depth guard for `GetPatternProvider`'s host delegation: a host
    /// provider that routed a pattern query back through `WM_GETOBJECT`
    /// would otherwise build a fresh element provider and loop, so the
    /// delegated lookup is attempted exactly once per query.
    static UIA_PATTERN_DELEGATION_DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// UIA control type for a shared CAP-001 role (DEFENSE-007/B-332).
///
/// Mirrors [`msaa_role`] wherever UIA has an equivalent control type: a
/// dialog and an alert keep the window type (UIA has no dedicated control
/// type for either) and a canvas announces as a graphic, exactly like the
/// MSAA role it replaces.
fn uia_control_type(role: AccessibleRole) -> UIA_CONTROLTYPE_ID {
    use AccessibleRole as Role;
    match role {
        Role::Window | Role::Dialog | Role::Alert => UIA_WindowControlTypeId,
        Role::Container | Role::SplitPane => UIA_PaneControlTypeId,
        Role::Label => UIA_TextControlTypeId,
        Role::Button => UIA_ButtonControlTypeId,
        Role::CheckBox => UIA_CheckBoxControlTypeId,
        Role::RadioButton => UIA_RadioButtonControlTypeId,
        Role::Slider => UIA_SliderControlTypeId,
        Role::SpinBox => UIA_SpinnerControlTypeId,
        Role::ProgressBar => UIA_ProgressBarControlTypeId,
        Role::Separator => UIA_SeparatorControlTypeId,
        Role::Group => UIA_GroupControlTypeId,
        Role::TabList => UIA_TabControlTypeId,
        Role::Image | Role::Canvas => UIA_ImageControlTypeId,
        Role::DatePicker => UIA_CalendarControlTypeId,
        Role::Link => UIA_HyperlinkControlTypeId,
        Role::TextInput => UIA_EditControlTypeId,
        Role::TextArea => UIA_DocumentControlTypeId,
        Role::ComboBox => UIA_ComboBoxControlTypeId,
        Role::List => UIA_ListControlTypeId,
        Role::Tree => UIA_TreeControlTypeId,
        Role::Table => UIA_DataGridControlTypeId,
        Role::Toolbar => UIA_ToolBarControlTypeId,
    }
}

fn variant_bool(value: bool) -> VARIANT {
    let mut variant = VARIANT::default();

    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
    unsafe {
        (*variant.Anonymous.Anonymous).vt = VT_BOOL;
        (*variant.Anonymous.Anonymous).Anonymous.boolVal =
            if value { VARIANT_TRUE } else { VARIANT_FALSE };
    }
    variant
}

fn variant_bstr(value: &str) -> VARIANT {
    let mut variant = VARIANT::default();

    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
    unsafe {
        (*variant.Anonymous.Anonymous).vt = VT_BSTR;
        (*variant.Anonymous.Anonymous).Anonymous.bstrVal = ManuallyDrop::new(BSTR::from(value));
    }
    variant
}

/// UI Automation root provider for the backend-owned window classes
/// (DEFENSE-007/B-332).
///
/// A UIA client asks a window for its element provider with `WM_GETOBJECT`
/// carrying the `UiaRootObjectId` object id. Standard controls answer for
/// themselves — user32/comctl32 ship native UIA providers, so the
/// accessibility subclass deliberately leaves that query alone — which left
/// the classes this backend registers (`Window`, `Container`, `SplitPane`,
/// `Canvas`, `DataGrid`) reachable only through the core's generic HWND
/// fallback and the MSAA-to-UIA bridge (identity mapped from `IAccessible`,
/// no control type of its own).
///
/// This provider answers the shared CAP-001 metadata as first-class UIA
/// properties (`UIA_NamePropertyId`, the description pair
/// `UIA_HelpTextPropertyId` / `UIA_FullDescriptionPropertyId`, the
/// [`uia_control_type`] of the role, and the enabled / focusable / focus /
/// offscreen state) and returns the host provider from
/// `get_HostRawElementProvider`, so everything it does not model — native
/// window handle, process id, bounding rectangle, and the MSAA-bridge
/// patterns — keeps its default behavior instead of regressing. Control
/// patterns (Invoke, Value, Selection, ScrollItem, ExpandCollapse) and live
/// region events are follow-up work; pattern queries currently resolve
/// through the host provider.
#[windows::core::implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot,
    ISelectionProvider
)]
struct NativeGuiUiaProvider {
    /// Snapshot captured when `WM_GETOBJECT` answered, used when the live
    /// window property is gone (the widget was removed).
    snapshot: A11ySnapshot,
    hwnd: isize,
}

impl NativeGuiUiaProvider {
    fn from_snapshot(snapshot: A11ySnapshot, hwnd: HWND) -> Self {
        Self {
            snapshot,
            hwnd: hwnd.0 as isize,
        }
    }

    fn handle(&self) -> HWND {
        HWND(self.hwnd as *mut core::ffi::c_void)
    }

    /// Current snapshot: the window property is the source of truth (the
    /// shared setters replace it), so state changes show up on the next
    /// query without waiting for another `WM_GETOBJECT`.
    fn snapshot_now(&self) -> A11ySnapshot {
        // SAFETY: The snapshot_now helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
        unsafe { read_a11y_snapshot(self.handle()) }.unwrap_or_else(|| self.snapshot.clone())
    }
}

/// Retrieves the cached root UI Automation provider for `hwnd`, or creates and caches
/// one if an accessibility snapshot is attached (DEFENSE-007b, part e).
fn get_or_create_uia_provider(hwnd: HWND) -> Option<IRawElementProviderSimple> {
    // SAFETY: The live HWND's NATIVE_GUI_UIA_PROVIDER property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
    unsafe {
        let prop = GetPropW(hwnd, w!("NATIVE_GUI_UIA_PROVIDER"));
        if !prop.0.is_null() {
            let provider_ref = &*(prop.0 as *const IRawElementProviderSimple);
            return Some(provider_ref.clone());
        }
        let snapshot = read_a11y_snapshot(hwnd)?;
        let provider: IRawElementProviderSimple =
            NativeGuiUiaProvider::from_snapshot(snapshot, hwnd).into();
        let boxed = Box::into_raw(Box::new(provider.clone()));
        let _ = SetPropW(hwnd, w!("NATIVE_GUI_UIA_PROVIDER"), Some(HANDLE(boxed as *mut _)));
        Some(provider)
    }
}

/// Disconnects and releases the cached UI Automation provider for `hwnd` (DEFENSE-007b, part e).
fn drop_uia_provider(hwnd: HWND) {
    // SAFETY: The live HWND's NATIVE_GUI_UIA_PROVIDER property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
    unsafe {
        let prop = GetPropW(hwnd, w!("NATIVE_GUI_UIA_PROVIDER"));
        if !prop.0.is_null() {
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_UIA_PROVIDER"));
            let boxed = Box::from_raw(prop.0 as *mut IRawElementProviderSimple);
            let _ = UiaDisconnectProvider(&*boxed);
            drop(boxed);
        }
    }
}

/// Raises a UIA property changed event if any UIA clients are listening (DEFENSE-007b, part c).
fn uia_notify_property_changed(
    hwnd: HWND,
    prop_id: UIA_PROPERTY_ID,
    mut old_value: VARIANT,
    mut new_value: VARIANT,
) {
    // SAFETY: standard is a live IAccessible reference and each coordinate output is initialized local i32 storage for this synchronous call.
    unsafe {
        if UiaClientsAreListening().as_bool() {
            if let Some(provider) = get_or_create_uia_provider(hwnd) {
                let _ = UiaRaiseAutomationPropertyChangedEvent(
                    &provider, prop_id, &old_value, &new_value,
                );
            }
        }
        let _ = VariantClear(&mut old_value);
        let _ = VariantClear(&mut new_value);
    }
}

/// Emits an MSAA / WinEvent notification for assistive technology.
fn notify_win_event(event: u32, hwnd: HWND, id_object: i32, id_child: i32) {
    // SAFETY: NotifyWinEvent is safe to call on a live HWND with standard object and child identifiers.
    unsafe {
        NotifyWinEvent(event, hwnd, id_object, id_child);
    }
}

/// Emits a UIA automation event when UIA clients are listening.
#[allow(dead_code)]
fn uia_notify_event(hwnd: HWND, event_id: UIA_EVENT_ID) {
    // SAFETY: get_or_create_uia_provider yields a valid provider for the live HWND, and UiaRaiseAutomationEvent is invoked synchronously.
    unsafe {
        if UiaClientsAreListening().as_bool() {
            if let Some(provider) = get_or_create_uia_provider(hwnd) {
                let _ = UiaRaiseAutomationEvent(&provider, event_id);
            }
        }
    }
}

/// Emits a UIA notification announcement event for screen readers.
fn uia_notify_announcement(hwnd: HWND, text: &str) {
    // SAFETY: Provider and BSTR string payloads are valid for the synchronous notification call.
    unsafe {
        if UiaClientsAreListening().as_bool() {
            if let Some(provider) = get_or_create_uia_provider(hwnd) {
                let display = windows::core::BSTR::from(text);
                let activity = windows::core::BSTR::from("nrg-announcement");
                let _ = UiaRaiseNotificationEvent(
                    &provider,
                    NotificationKind_Other,
                    NotificationProcessing_ImportantAll,
                    &display,
                    &activity,
                );
                let _ = UiaRaiseAutomationEvent(&provider, UIA_LiveRegionChangedEventId);
            }
        }
    }
}

/// Emits a UIA focus change event.
fn uia_notify_focus_changed(hwnd: HWND) {
    // SAFETY: Provider is valid for the live HWND and focus property change is raised synchronously.
    unsafe {
        if UiaClientsAreListening().as_bool() {
            if let Some(provider) = get_or_create_uia_provider(hwnd) {
                let _ = UiaRaiseAutomationEvent(&provider, UIA_AutomationFocusChangedEventId);
                let _ = UiaRaiseAutomationPropertyChangedEvent(
                    &provider,
                    UIA_HasKeyboardFocusPropertyId,
                    &variant_bool(false),
                    &variant_bool(true),
                );
            }
        }
    }
}

/// Emits a UIA selection item selected event.
fn uia_notify_selection_changed(hwnd: HWND) {
    // SAFETY: Provider is valid for the live HWND and selection property change is raised synchronously.
    unsafe {
        if UiaClientsAreListening().as_bool() {
            if let Some(provider) = get_or_create_uia_provider(hwnd) {
                let _ = UiaRaiseAutomationPropertyChangedEvent(
                    &provider,
                    UIA_SelectionItemIsSelectedPropertyId,
                    &variant_bool(false),
                    &variant_bool(true),
                );
            }
        }
    }
}

/// Emits a UIA value change event for RangeValue or Value patterns.
fn uia_notify_value_changed(hwnd: HWND, old_value: Option<i32>, new_value: i32) {
    let old_var = old_value.map(variant_i4).unwrap_or_default();
    let new_var = variant_i4(new_value);
    uia_notify_property_changed(hwnd, UIA_RangeValueValuePropertyId, old_var, new_var);
}

/// Emits a UIA text / value change event.
fn uia_notify_text_changed(hwnd: HWND, text: &str) {
    let old_var = VARIANT::default();
    let new_var = variant_bstr(text);
    uia_notify_property_changed(hwnd, UIA_ValueValuePropertyId, old_var, new_var);
}

#[allow(non_snake_case)]
impl IRawElementProviderSimple_Impl for NativeGuiUiaProvider_Impl {
    fn ProviderOptions(&self) -> windows::core::Result<ProviderOptions> {
        // Server-side provider hosted in an HWND. Non-grid classes answer
        // from window state (properties, focus, visibility) that is safe to
        // query from any thread. The `DataGrid` element additionally reads
        // the grid model, which is owned by the UI thread, so it does not
        // advertise `UseComThreading` and UIA keeps its queries on the UI
        // thread (DEFENSE-007b fragment/selection work).
        let mut options = ProviderOptions_ServerSideProvider;
        if self.snapshot_now().role != AccessibleRole::Table {
            options |= ProviderOptions_UseComThreading;
        }
        Ok(options)
    }

    fn GetPatternProvider(&self, patternid: UIA_PATTERN_ID) -> windows::core::Result<IUnknown> {
        // A pattern the role's action vocabulary declares and this provider
        // implements is answered with this element (DEFENSE-007b, part a).
        if uia_offers_pattern(self.snapshot_now().role, patternid) {
            return Ok(self.to_object().to_interface());
        }
        // Patterns this provider does not model stay available exactly as
        // the core's default provider offers them for this window.
        let delegated = UIA_PATTERN_DELEGATION_DEPTH.with(|depth| {
            if depth.get() > 0 {
                return None;
            }
            depth.set(depth.get() + 1);
            let pattern =
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe {
                UiaHostProviderFromHwnd(self.handle())
                    .ok()
                    .and_then(|host| host.GetPatternProvider(patternid).ok())
            };
            depth.set(depth.get() - 1);
            pattern
        });
        delegated.ok_or_else(no_impl)
    }

    // windows-rs generates the UIA id constants in mixed case, so using
    // them as pattern constants trips the naming lint by design.
    #[allow(non_upper_case_globals)]
    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows::core::Result<VARIANT> {
        let snapshot = self.snapshot_now();
        let value = match propertyid {
            // The shared name wins; without one the window text answers, the
            // same fallback the MSAA object uses. An empty VARIANT lets the
            // host provider fill anything else.
            UIA_NamePropertyId => snapshot
                .name
                .as_deref()
                .map(variant_bstr)
                .or_else(|| {
                    let text =
                    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
                    unsafe { window_text(self.handle()) };
                    (!text.is_empty()).then(|| variant_bstr(&text))
                })
                .unwrap_or_default(),
            // The shared description upgrades into both modern description
            // properties (the UIA equivalents of `accDescription`), so a
            // client that reads either one announces it.
            UIA_HelpTextPropertyId | UIA_FullDescriptionPropertyId => snapshot
                .description
                .as_deref()
                .map(variant_bstr)
                .unwrap_or_default(),
            UIA_ControlTypePropertyId => variant_i4(uia_control_type(snapshot.role).0),
            UIA_IsEnabledPropertyId => variant_bool(snapshot.state.enabled),
            // The MSAA projection treats an enabled widget as focusable and
            // a disabled one as unavailable; UIA splits that into two
            // properties.
            UIA_IsKeyboardFocusablePropertyId => variant_bool(snapshot.state.enabled),
            UIA_HasKeyboardFocusPropertyId => variant_bool(
                // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
                unsafe { GetFocus() } == self.handle(),
            ),
            UIA_IsContentElementPropertyId | UIA_IsControlElementPropertyId => variant_bool(true),
            UIA_IsOffscreenPropertyId => {
                variant_bool(
                    !(
                        // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
                        unsafe { IsWindowVisible(self.handle()) }.as_bool()
                    ),
                )
            }
            UIA_FrameworkIdPropertyId => variant_bstr("nrg"),
            // DEFENSE-007b (d): the shared widget id doubles as the UIA
            // automation id, so a client can target the element by the same
            // id the application model uses.
            UIA_AutomationIdPropertyId => snapshot
                .id
                .map(|id| variant_bstr(&id.0.to_string()))
                .unwrap_or_default(),
            // Part (a): the pattern is advertised only where the role's
            // action vocabulary declares it (Table/Select today).
            UIA_IsSelectionPatternAvailablePropertyId => {
                variant_bool(uia_offers_pattern(snapshot.role, UIA_SelectionPatternId))
            }
            UIA_ValueValuePropertyId => {
                let text =
                // SAFETY: The HWND is live on the UI thread; window_text returns owned Rust String.
                unsafe { window_text(self.handle()) };
                (!text.is_empty())
                    .then(|| variant_bstr(&text))
                    .unwrap_or_default()
            }
            _ => VARIANT::default(),
        };
        Ok(value)
    }

    fn HostRawElementProvider(&self) -> windows::core::Result<IRawElementProviderSimple> {
        // The documented pairing for an HWND-hosted provider: the core uses
        // the host provider for everything this provider leaves unmodelled.

        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { UiaHostProviderFromHwnd(self.handle()) }
    }
}

/// Maps one shared action onto the UIA control pattern that carries it
/// (DEFENSE-007b, part a): the vocabulary bridge that decides which patterns
/// an element of a role may offer.
fn uia_pattern_for_action(action: AccessibleAction) -> UIA_PATTERN_ID {
    match action {
        AccessibleAction::Press => UIA_InvokePatternId,
        AccessibleAction::Toggle => UIA_TogglePatternId,
        AccessibleAction::Increment | AccessibleAction::Decrement => UIA_RangeValuePatternId,
        AccessibleAction::Open | AccessibleAction::Expand | AccessibleAction::Collapse => {
            UIA_ExpandCollapsePatternId
        }
        AccessibleAction::Select => UIA_SelectionPatternId,
    }
}

/// Patterns this provider serves itself. Every shared action maps onto a UIA
/// pattern above, but only the backend-owned window classes reach this
/// provider, and only `Table` (the `DataGrid`) declares an action - its
/// `Select` vocabulary, served as the Selection pattern. The remaining
/// mappings are answered by the native providers of the standard controls
/// whose roles declare them (Button/CheckBox/ComboBox/Slider/List/Tree),
/// which the B-332 evaluation deliberately left in place, so no unreachable
/// pattern stubs ship here: a query outside this set keeps resolving through
/// the host provider exactly as before.
const UIA_IMPLEMENTED_PATTERNS: [UIA_PATTERN_ID; 1] = [UIA_SelectionPatternId];

/// Whether `pattern` is offered for `role`: declared by the role's action
/// vocabulary, mapped to a UIA pattern, and implemented by this provider.
fn uia_offers_pattern(role: AccessibleRole, pattern: UIA_PATTERN_ID) -> bool {
    UIA_IMPLEMENTED_PATTERNS.contains(&pattern)
        && role
            .default_actions()
            .iter()
            .any(|action| uia_pattern_for_action(*action) == pattern)
}

/// The null-interface answer UIA documents for "no element in this
/// direction" (and for optional out-parameters with nothing to return):
/// success with a null out-parameter. The wrapper around the null pointer is
/// moved straight into the caller's out-parameter by the generated vtable
/// shim and is never dereferenced or dropped, so `Release` cannot run on it.
fn uia_null_interface<T: Interface>() -> windows::core::Result<T> {
    Ok(
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { T::from_raw(core::ptr::null_mut()) },
    )
}

/// Runtime id of a fragment (DEFENSE-007b): the `UiaAppendRuntimeId` marker
/// followed by the parts identifying the element within its window.
unsafe fn uia_runtime_id(parts: &[i32]) -> *mut SAFEARRAY {
    // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
    unsafe {
        let array = SafeArrayCreateVector(VT_I4, 0, (parts.len() + 1) as u32);
        if array.is_null() {
            return array;
        }
        let mut values = Vec::with_capacity(parts.len() + 1);
        values.push(UiaAppendRuntimeId as i32);
        values.extend_from_slice(parts);
        for (index, value) in values.iter().enumerate() {
            let element = index as i32;
            let _ = SafeArrayPutElement(
                array,
                &element,
                value as *const i32 as *const core::ffi::c_void,
            );
        }
        array
    }
}

fn uia_rect(rect: &RECT) -> UiaRect {
    UiaRect {
        left: rect.left as f64,
        top: rect.top as f64,
        width: (rect.right - rect.left) as f64,
        height: (rect.bottom - rect.top) as f64,
    }
}

/// The element rectangle in screen coordinates, straight from the window.
fn uia_window_rect(hwnd: HWND) -> UiaRect {
    let mut rect = RECT::default();
    let _ =
    // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
    unsafe { GetWindowRect(hwnd, &mut rect) };
    uia_rect(&rect)
}

/// Raw `DataGridState` pointer for `hwnd`, when the window carries one
/// (DEFENSE-007b item providers read the grid model through it).
unsafe fn grid_state_ptr(hwnd: HWND) -> Option<*mut DataGridState> {
    // SAFETY: GWLP_USERDATA is the Box<DataGridState> installed for this live grid HWND; the pointer is null-checked and borrowed only on the owning UI thread.
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA};
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
        (!ptr.is_null()).then_some(ptr)
    }
}

unsafe fn grid_row_count(hwnd: HWND) -> usize {
    // SAFETY: The HWND identifies the live owner-drawn grid whose GWLP_USERDATA owns DataGridState; indexes are checked against model bounds before row/column access.
    unsafe { grid_state_ptr(hwnd).map_or(0, |ptr| (*ptr).model.row_count()) }
}

unsafe fn grid_row_is_selected(hwnd: HWND, row: usize) -> bool {
    // SAFETY: The HWND identifies the live owner-drawn grid whose GWLP_USERDATA owns DataGridState; indexes are checked against model bounds before row/column access.
    unsafe {
        grid_state_ptr(hwnd)
            .map(|ptr| (*ptr).selection.iter().any(|(r, _)| *r == row))
            .unwrap_or(false)
    }
}

/// Rows carrying at least one selected cell, in row order.
unsafe fn grid_selected_rows(hwnd: HWND) -> Vec<usize> {
    // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
    unsafe {
        let Some(ptr) = grid_state_ptr(hwnd) else {
            return Vec::new();
        };
        let state = &*ptr;
        let mut rows: Vec<usize> = state.selection.iter().map(|(row, _)| *row).collect();
        rows.sort_unstable();
        rows.dedup();
        rows
    }
}

/// The row's non-empty cell values joined for announcement; a row of empty
/// cells falls back to its index so the element is never nameless.
unsafe fn grid_row_name(hwnd: HWND, row: usize) -> String {
    // SAFETY: The HWND identifies the live owner-drawn grid whose GWLP_USERDATA owns DataGridState; indexes are checked against model bounds before row/column access.
    unsafe {
        let Some(ptr) = grid_state_ptr(hwnd) else {
            return format!("Row {}", row + 1);
        };
        let state = &*ptr;
        if row >= state.model.row_count() {
            return String::new();
        }
        let mut cells = Vec::new();
        for column in 0..state.model.col_count() {
            let value = state.model.value_at(row, column);
            if !value.trim().is_empty() {
                cells.push(value);
            }
        }
        if cells.is_empty() {
            format!("Row {}", row + 1)
        } else {
            cells.join(", ")
        }
    }
}

/// The row whose cell contains the client-space point, when one does.
unsafe fn grid_row_at_point(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    // SAFETY: The HWND identifies the live owner-drawn grid whose GWLP_USERDATA owns DataGridState; indexes are checked against model bounds before row/column access.
    unsafe {
        let ptr = grid_state_ptr(hwnd)?;
        let state = &*ptr;
        if state.model.row_count() == 0 {
            return None;
        }
        let (row, _) = data_grid_cell_at(hwnd, state, x, y);
        Some(row)
    }
}

/// The visible part of a row in screen coordinates (clipped by the window
/// and the frozen band), or `None` when the row is entirely offscreen.
unsafe fn grid_row_screen_rect(hwnd: HWND, row: usize) -> Option<RECT> {
    // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetScrollPos, SB_VERT};

        let ptr = grid_state_ptr(hwnd)?;
        let state = &*ptr;
        if row >= state.model.row_count() {
            return None;
        }
        let dpi = data_grid_window_dpi(hwnd);
        let scroll_y = GetScrollPos(hwnd, SB_VERT);
        let frozen = row < state.frozen_rows;
        // Scoped: the cached-metrics borrow must not span the native
        // geometry calls below, which can re-enter the window procedure (B-872).
        let (frozen_band, row_top, row_bottom, col_total) = {
            let metrics = state.grid_metrics(dpi);
            let row_tops = &metrics.row_tops;
            (
                row_tops.get(state.frozen_rows).copied().unwrap_or(0),
                row_tops[row],
                row_tops[row + 1],
                metrics.col_widths.iter().sum::<i32>(),
            )
        };
        let top = if frozen { row_top } else { row_top - scroll_y };
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let (clip_top, clip_bottom) = if frozen {
            (0, frozen_band)
        } else {
            (frozen_band, client.bottom)
        };
        let top = top.max(clip_top);
        let bottom = row_bottom.min(clip_bottom);
        let right = col_total.min(client.right).max(0);
        if bottom <= top || right <= 0 {
            return None;
        }
        let mut points = [
            POINT { x: 0, y: top },
            POINT {
                x: right,
                y: bottom,
            },
        ];
        let _ = MapWindowPoints(Some(hwnd), None, &mut points);
        Some(RECT {
            left: points[0].x,
            top: points[0].y,
            right: points[1].x,
            bottom: points[1].y,
        })
    }
}

/// Scrolls the grid so `row` is visible (the `ScrollItem` contract).
unsafe fn scroll_grid_row_into_view(hwnd: HWND, row: usize) {
    // SAFETY: The COM provider keeps pattern objects alive by reference counting while returning the requested interface.
    unsafe {
        use windows::Win32::UI::Controls::SetScrollPos;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetScrollInfo, SB_VERT, SCROLLINFO, SIF_ALL,
        };

        let Some(ptr) = grid_state_ptr(hwnd) else {
            return;
        };
        let state = &*ptr;
        if row >= state.model.row_count() {
            return;
        }
        let dpi = data_grid_window_dpi(hwnd);
        // Scoped: the cached-metrics borrow must not span the scroll calls
        // below, which can re-enter the window procedure (B-872).
        let target = {
            let metrics = state.grid_metrics(dpi);
            if row < state.frozen_rows {
                0
            } else {
                metrics.row_tops[row]
            }
        };
        let mut info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_ALL,
            ..Default::default()
        };
        if GetScrollInfo(hwnd, SB_VERT, &mut info).is_err() {
            return;
        }
        let max = (info.nMax - info.nPage as i32 + 1).max(info.nMin);
        let target = target.clamp(info.nMin, max);
        SetScrollPos(hwnd, SB_VERT, target, true);
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

/// Raw `CanvasScene` pointer for `hwnd`, when the window carries one
/// (DEFENSE-007b canvas item providers read the scene through it).
unsafe fn canvas_scene_ptr(hwnd: HWND) -> Option<*const CanvasScene> {
    // SAFETY: NATIVE_GUI_CANVAS_SCENE is a private property on this live HWND and points to backend-owned CanvasScene storage; the pointer is returned only while the UI-thread window property is present.
    unsafe {
        let prop = GetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SCENE"));
        if prop.0.is_null() {
            None
        } else {
            Some(prop.0 as *const CanvasScene)
        }
    }
}

unsafe fn canvas_primitive_count(hwnd: HWND) -> usize {
    // SAFETY: NATIVE_GUI_CANVAS_SCENE stores the backend-owned scene for this live HWND; primitive indexes are bounds-checked and the scene borrow stays within the UI-thread call.
    unsafe { canvas_scene_ptr(hwnd).map_or(0, |ptr| (*ptr).primitives.len()) }
}

unsafe fn canvas_primitive_name(hwnd: HWND, index: usize) -> String {
    // SAFETY: NATIVE_GUI_CANVAS_SCENE stores the backend-owned scene for this live HWND; primitive indexes are bounds-checked and the scene borrow stays within the UI-thread call.
    unsafe {
        let Some(ptr) = canvas_scene_ptr(hwnd) else {
            return format!("Primitive {}", index + 1);
        };
        let scene = &*ptr;
        match scene.primitives.get(index) {
            Some(CanvasPrimitive::Rect { .. }) => format!("Rect {}", index + 1),
            Some(CanvasPrimitive::Line { .. }) => format!("Line {}", index + 1),
            Some(CanvasPrimitive::Text { text, .. }) => {
                if text.trim().is_empty() {
                    format!("Text {}", index + 1)
                } else {
                    text.clone()
                }
            }
            Some(CanvasPrimitive::Image { source, .. }) => {
                if source.trim().is_empty() {
                    format!("Image {}", index + 1)
                } else {
                    source.clone()
                }
            }
            None => format!("Primitive {}", index + 1),
        }
    }
}

unsafe fn canvas_primitive_control_type(hwnd: HWND, index: usize) -> UIA_CONTROLTYPE_ID {
    // SAFETY: The provider HWND is valid for this UIA callback and the returned host provider is an owned COM interface reference.
    unsafe {
        let Some(ptr) = canvas_scene_ptr(hwnd) else {
            return UIA_PaneControlTypeId;
        };
        let scene = &*ptr;
        match scene.primitives.get(index) {
            Some(CanvasPrimitive::Text { .. }) => UIA_TextControlTypeId,
            Some(CanvasPrimitive::Image { .. }) => UIA_ImageControlTypeId,
            Some(CanvasPrimitive::Line { .. }) => UIA_SeparatorControlTypeId,
            Some(CanvasPrimitive::Rect { .. }) | None => UIA_PaneControlTypeId,
        }
    }
}

unsafe fn canvas_primitive_bounds(hwnd: HWND, index: usize) -> Option<(i32, i32, i32, i32)> {
    // SAFETY: NATIVE_GUI_CANVAS_SCENE stores the backend-owned scene for this live HWND; primitive indexes are bounds-checked and the scene borrow stays within the UI-thread call.
    unsafe {
        let ptr = canvas_scene_ptr(hwnd)?;
        let scene = &*ptr;
        let prim = scene.primitives.get(index)?;
        let (x, y, w, h) = match prim {
            CanvasPrimitive::Rect { rect, .. } => (rect.x, rect.y, rect.width, rect.height),
            CanvasPrimitive::Line {
                from, to, width, ..
            } => {
                let x = from.0.min(to.0);
                let y = from.1.min(to.1);
                let w = (from.0 - to.0).abs().max(*width as i32);
                let h = (from.1 - to.1).abs().max(*width as i32);
                (x, y, w, h)
            }
            CanvasPrimitive::Text {
                pos, text, size, ..
            } => {
                let h = (*size as i32).max(12);
                let w = (text.len() as i32 * (h / 2).max(6)).max(8);
                (pos.0, pos.1, w, h)
            }
            CanvasPrimitive::Image { rect, .. } => (rect.x, rect.y, rect.width, rect.height),
        };
        Some((x, y, w.max(1), h.max(1)))
    }
}

unsafe fn canvas_primitive_screen_rect(hwnd: HWND, index: usize) -> Option<RECT> {
    // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
    unsafe {
        let (x, y, w, h) = canvas_primitive_bounds(hwnd, index)?;
        let mut points = [POINT { x, y }, POINT { x: x + w, y: y + h }];
        let _ = MapWindowPoints(Some(hwnd), None, &mut points);
        Some(RECT {
            left: points[0].x,
            top: points[0].y,
            right: points[1].x,
            bottom: points[1].y,
        })
    }
}

unsafe fn canvas_primitive_at_point(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    // SAFETY: NATIVE_GUI_CANVAS_SCENE stores the backend-owned scene for this live HWND; primitive indexes are bounds-checked and the scene borrow stays within the UI-thread call.
    unsafe {
        let ptr = canvas_scene_ptr(hwnd)?;
        let count = (*ptr).primitives.len();
        for i in (0..count).rev() {
            if let Some((px, py, pw, ph)) = canvas_primitive_bounds(hwnd, i) {
                if x >= px && x < px + pw && y >= py && y < py + ph {
                    return Some(i);
                }
            }
        }
        None
    }
}

impl NativeGuiUiaProvider {
    /// The UIA fragment for one `DataGrid` row.
    fn row_fragment(&self, row: usize) -> IRawElementProviderFragment {
        NativeGuiUiaGridRow::new(self.handle(), row).into()
    }

    /// The UIA fragment for one `Canvas` primitive.
    fn canvas_fragment(&self, index: usize) -> IRawElementProviderFragment {
        NativeGuiUiaCanvasPrimitive::new(self.handle(), index).into()
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragment_Impl for NativeGuiUiaProvider_Impl {
    fn Navigate(
        &self,
        direction: NavigateDirection,
    ) -> windows::core::Result<IRawElementProviderFragment> {
        let hwnd = self.handle();
        if direction == NavigateDirection_FirstChild {
            if
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { canvas_primitive_count(hwnd) } > 0 {
                return Ok(self.canvas_fragment(0));
            }
            if
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { grid_row_count(hwnd) } > 0 {
                return Ok(self.row_fragment(0));
            }
            return uia_null_interface();
        }
        if direction == NavigateDirection_LastChild {
            let canvas_count =
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { canvas_primitive_count(hwnd) };
            if canvas_count > 0 {
                return Ok(self.canvas_fragment(canvas_count - 1));
            }
            let count =
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { grid_row_count(hwnd) };
            if count > 0 {
                return Ok(self.row_fragment(count - 1));
            }
            return uia_null_interface();
        }
        // A backend-owned window is a fragment root: no parent, no siblings.
        uia_null_interface()
    }

    fn GetRuntimeId(&self) -> windows::core::Result<*mut SAFEARRAY> {
        let hwnd = self.hwnd as u64;
        Ok(
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { uia_runtime_id(&[hwnd as u32 as i32, (hwnd >> 32) as u32 as i32]) },
        )
    }

    fn BoundingRectangle(&self) -> windows::core::Result<UiaRect> {
        Ok(uia_window_rect(self.handle()))
    }

    fn GetEmbeddedFragmentRoots(&self) -> windows::core::Result<*mut SAFEARRAY> {
        // No embedded fragment roots: success with a null safearray pointer.
        Ok(core::ptr::null_mut())
    }

    fn SetFocus(&self) -> windows::core::Result<()> {
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe {
            let _ = SetFocus(Some(self.handle()));
        }
        Ok(())
    }

    fn FragmentRoot(&self) -> windows::core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_object().to_interface())
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragmentRoot_Impl for NativeGuiUiaProvider_Impl {
    fn ElementProviderFromPoint(
        &self,
        x: f64,
        y: f64,
    ) -> windows::core::Result<IRawElementProviderFragment> {
        let hwnd = self.handle();
        let mut point = POINT {
            x: x as i32,
            y: y as i32,
        };
        let _ =
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { ScreenToClient(hwnd, &mut point) };
        if let Some(index) =
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { canvas_primitive_at_point(hwnd, point.x, point.y) }
        {
            return Ok(self.canvas_fragment(index));
        }
        if let Some(row) =
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { grid_row_at_point(hwnd, point.x, point.y) }
        {
            return Ok(self.row_fragment(row));
        }
        Ok(self.to_object().to_interface())
    }

    fn GetFocus(&self) -> windows::core::Result<IRawElementProviderFragment> {
        let hwnd = self.handle();
        // The focused element inside the grid is the row carrying the
        // selection; without one the grid itself holds focus.
        if
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { GetFocus() } == hwnd {
            if let Some(row) =
                // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
                unsafe { grid_selected_rows(hwnd) }.first()
            {
                return Ok(self.row_fragment(*row));
            }
        }
        Ok(self.to_object().to_interface())
    }
}

#[allow(non_snake_case)]
impl ISelectionProvider_Impl for NativeGuiUiaProvider_Impl {
    fn GetSelection(&self) -> windows::core::Result<*mut SAFEARRAY> {
        let hwnd = self.handle();
        let rows =
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { grid_selected_rows(hwnd) };
        // UIA expects the selection as a safearray of interface pointers
        // (`VT_UNKNOWN` elements holding `IRawElementProviderSimple`).
        let array =
        // SAFETY: The SAFEARRAY is live and owned by this operation; writes use its declared element type and indexes inside its allocated bounds.
        unsafe { SafeArrayCreateVector(VT_UNKNOWN, 0, rows.len() as u32) };
        if array.is_null() {
            return Err(windows::core::Error::from(
                windows::Win32::Foundation::E_OUTOFMEMORY,
            ));
        }
        for (index, row) in rows.iter().enumerate() {
            let provider: IUnknown = NativeGuiUiaGridRow::new(hwnd, *row).into();
            let raw = provider.as_raw();
            let element = index as i32;
            // `SafeArrayPutElement` takes the interface pointer itself for
            // `VT_UNKNOWN` elements (no extra indirection) and AddRefs it.
            let put =
                // SAFETY: The SAFEARRAY is live and owned by this operation; writes use its declared element type and indexes inside its allocated bounds.
                unsafe { SafeArrayPutElement(array, &element, raw as *const core::ffi::c_void) };
            if let Err(error) = put {
                // SAFETY: The SAFEARRAY is live and owned by this operation; writes use its declared element type and indexes inside its allocated bounds.
                unsafe {
                    let _ = SafeArrayDestroy(array);
                }
                return Err(error);
            }
        }
        Ok(array)
    }

    fn CanSelectMultiple(&self) -> windows::core::Result<windows::core::BOOL> {
        // The grid's selection model is a cell set; several rows can carry
        // selected cells at the same time.
        Ok(windows::core::BOOL(1))
    }

    fn IsSelectionRequired(&self) -> windows::core::Result<windows::core::BOOL> {
        Ok(windows::core::BOOL(0))
    }
}

/// UIA element provider for one `DataGrid` row (DEFENSE-007b, part b): the
/// row appears as a `DataItem` fragment under the grid element, announces
/// its cell values as its name, and serves the item half of the selection
/// contract plus `ScrollItem`.
#[windows::core::implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    ISelectionItemProvider,
    IScrollItemProvider
)]
struct NativeGuiUiaGridRow {
    grid: isize,
    row: usize,
}

impl NativeGuiUiaGridRow {
    fn new(grid: HWND, row: usize) -> Self {
        Self {
            grid: grid.0 as isize,
            row,
        }
    }

    fn handle(&self) -> HWND {
        HWND(self.grid as *mut core::ffi::c_void)
    }

    /// The grid element provider this row hangs from.
    fn grid_root_provider(&self) -> NativeGuiUiaProvider {
        let snapshot =
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { read_a11y_snapshot(self.handle()) }
            .unwrap_or_else(|| fallback_snapshot(WidgetKind::DataGrid));
        NativeGuiUiaProvider::from_snapshot(snapshot, self.handle())
    }

    /// Replaces the grid selection with this row and reports the change the
    /// same way a pointer click does.
    unsafe fn select_row(&self) {
        // SAFETY: The UIA row item is associated with a live grid HWND; its control-owned state pointer is borrowed for the selection update and the row is checked against row_count.
        unsafe {
            if let Some(ptr) = grid_state_ptr(self.handle()) {
                let state = &mut *ptr;
                if self.row < state.model.row_count() {
                    state.selection.clear();
                    state.selection.insert((self.row, 0));
                    state.selection_gesture.reset(&state.selection);
                    self.announce_selection();
                }
            }
        }
    }

    /// Adds this row to the grid selection without dropping the other rows.
    unsafe fn add_row_to_selection(&self) {
        // SAFETY: The UIA row item is associated with a live grid HWND; the control-owned state pointer is borrowed for the selection update and the row is checked against row_count.
        unsafe {
            if let Some(ptr) = grid_state_ptr(self.handle()) {
                let state = &mut *ptr;
                if self.row < state.model.row_count() {
                    state.selection.insert((self.row, 0));
                    self.announce_selection();
                }
            }
        }
    }

    unsafe fn remove_row_from_selection(&self) {
        // SAFETY: The UIA row item is associated with a live grid HWND; the control-owned state pointer is borrowed for the selection update and the row is checked against row_count.
        unsafe {
            if let Some(ptr) = grid_state_ptr(self.handle()) {
                let state = &mut *ptr;
                let before = state.selection.len();
                state.selection.retain(|(row, _)| *row != self.row);
                if state.selection.len() != before {
                    self.announce_selection();
                }
            }
        }
    }

    /// Repaint plus the bridged `SelectionChanged` a click posts.
    unsafe fn announce_selection(&self) {
        // SAFETY: The selected row and HWND belong to the live grid provider; the row name is copied from control-owned state and the UIA notification retains no borrowed pointer.
        unsafe {
            let hwnd = self.handle();
            let _ = InvalidateRect(Some(hwnd), None, true);
            let _ = PostMessageW(
                Some(hwnd),
                WM_BRIDGED_GRID_SELECT,
                WPARAM(self.row),
                LPARAM(0),
            );
        }
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderSimple_Impl for NativeGuiUiaGridRow_Impl {
    fn ProviderOptions(&self) -> windows::core::Result<ProviderOptions> {
        // Server-side provider; rows read the grid model, which the UI
        // thread owns, so UIA keeps its queries on the UI thread.
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, patternid: UIA_PATTERN_ID) -> windows::core::Result<IUnknown> {
        if patternid == UIA_SelectionItemPatternId || patternid == UIA_ScrollItemPatternId {
            return Ok(self.to_object().to_interface());
        }
        Err(no_impl())
    }

    // windows-rs generates the UIA id constants in mixed case, so using
    // them as pattern constants trips the naming lint by design.
    #[allow(non_upper_case_globals)]
    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows::core::Result<VARIANT> {
        let hwnd = self.handle();
        let row = self.row;
        let value = match propertyid {
            UIA_NamePropertyId => variant_bstr(&
            // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
            unsafe { grid_row_name(hwnd, row) }),
            UIA_AutomationIdPropertyId => variant_bstr(&format!("row-{row}")),
            UIA_ControlTypePropertyId => variant_i4(UIA_DataItemControlTypeId.0),
            UIA_IsEnabledPropertyId
            | UIA_IsKeyboardFocusablePropertyId
            | UIA_IsContentElementPropertyId
            | UIA_IsControlElementPropertyId
            | UIA_IsSelectionItemPatternAvailablePropertyId
            | UIA_IsScrollItemPatternAvailablePropertyId => variant_bool(true),
            UIA_SelectionItemIsSelectedPropertyId => {
                variant_bool(
                    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
                    unsafe { grid_row_is_selected(hwnd, row) },
                )
            }
            UIA_HasKeyboardFocusPropertyId => variant_bool(false),
            UIA_IsOffscreenPropertyId => {
                variant_bool(
                    // SAFETY: This COM/UIA method runs with a live provider/interface reference; outputs are initialized for the declared ABI and returned interfaces/arrays follow COM ownership.
                    unsafe { grid_row_screen_rect(hwnd, row) }.is_none(),
                )
            }
            UIA_FrameworkIdPropertyId => variant_bstr("nrg"),
            _ => VARIANT::default(),
        };
        Ok(value)
    }

    fn HostRawElementProvider(&self) -> windows::core::Result<IRawElementProviderSimple> {
        // Rows are not HWND-hosted: the grid window hosts the whole grid.
        uia_null_interface()
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragment_Impl for NativeGuiUiaGridRow_Impl {
    fn Navigate(
        &self,
        direction: NavigateDirection,
    ) -> windows::core::Result<IRawElementProviderFragment> {
        if direction == NavigateDirection_Parent {
            return Ok(self.grid_root_provider().into());
        }
        if direction == NavigateDirection_PreviousSibling {
            if self.row > 0 {
                return Ok(NativeGuiUiaGridRow::new(self.handle(), self.row - 1).into());
            }
            return uia_null_interface();
        }
        if direction == NavigateDirection_NextSibling {
            if self.row + 1 <
            // SAFETY: This COM/UIA method runs with a live provider/interface reference; outputs are initialized for the declared ABI and returned interfaces/arrays follow COM ownership.
            unsafe { grid_row_count(self.handle()) }
            {
                return Ok(NativeGuiUiaGridRow::new(self.handle(), self.row + 1).into());
            }
            return uia_null_interface();
        }
        // A row has no child fragments of its own.
        uia_null_interface()
    }

    fn GetRuntimeId(&self) -> windows::core::Result<*mut SAFEARRAY> {
        let hwnd = self.grid as u64;
        Ok(
            // SAFETY: The target HWND is live on its owning UI thread and SetFocus consumes only the handle, returning the previous focus HWND.
            unsafe {
                uia_runtime_id(&[
                    hwnd as u32 as i32,
                    (hwnd >> 32) as u32 as i32,
                    self.row as i32,
                ])
            },
        )
    }

    fn BoundingRectangle(&self) -> windows::core::Result<UiaRect> {
        Ok(match
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { grid_row_screen_rect(self.handle(), self.row) } {
                Some(rect) => uia_rect(&rect),
                // Offscreen rows report an empty rectangle.
                None => UiaRect {
                    left: 0.0,
                    top: 0.0,
                    width: 0.0,
                    height: 0.0,
                },
            })
    }

    fn GetEmbeddedFragmentRoots(&self) -> windows::core::Result<*mut SAFEARRAY> {
        Ok(core::ptr::null_mut())
    }

    fn SetFocus(&self) -> windows::core::Result<()> {
        // SAFETY: The root provider and target HWND remain alive for synchronous hit testing; returned UIA fragments are COM-owned references.
        unsafe {
            let _ = SetFocus(Some(self.handle()));
        }
        Ok(())
    }

    fn FragmentRoot(&self) -> windows::core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.grid_root_provider().into())
    }
}

#[allow(non_snake_case)]
impl ISelectionItemProvider_Impl for NativeGuiUiaGridRow_Impl {
    fn Select(&self) -> windows::core::Result<()> {
        // SAFETY: The root provider and target HWND remain alive for synchronous hit testing; returned UIA fragments are COM-owned references.
        unsafe { self.select_row() };
        Ok(())
    }

    fn AddToSelection(&self) -> windows::core::Result<()> {
        // SAFETY: GetFocus returns a scalar HWND for the calling UI thread; no borrowed pointer is dereferenced.
        unsafe { self.add_row_to_selection() };
        Ok(())
    }

    fn RemoveFromSelection(&self) -> windows::core::Result<()> {
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { self.remove_row_from_selection() };
        Ok(())
    }

    fn IsSelected(&self) -> windows::core::Result<windows::core::BOOL> {
        Ok(windows::core::BOOL(
            // SAFETY: The provider retains ownership of selected child interfaces through construction of the COM/UIA return value.
            unsafe { grid_row_is_selected(self.handle(), self.row) } as i32,
        ))
    }

    fn SelectionContainer(&self) -> windows::core::Result<IRawElementProviderSimple> {
        Ok(self.grid_root_provider().into())
    }
}

#[allow(non_snake_case)]
impl IScrollItemProvider_Impl for NativeGuiUiaGridRow_Impl {
    fn ScrollIntoView(&self) -> windows::core::Result<()> {
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { scroll_grid_row_into_view(self.handle(), self.row) };
        Ok(())
    }
}

/// UIA element provider for one `Canvas` primitive (DEFENSE-007b, part b): the
/// primitive appears as a virtual fragment under the canvas element, announces
/// its name and control type, and serves bounding rect and fragment navigation.
#[windows::core::implement(IRawElementProviderSimple, IRawElementProviderFragment)]
struct NativeGuiUiaCanvasPrimitive {
    canvas: isize,
    index: usize,
}

impl NativeGuiUiaCanvasPrimitive {
    fn new(canvas: HWND, index: usize) -> Self {
        Self {
            canvas: canvas.0 as isize,
            index,
        }
    }

    fn handle(&self) -> HWND {
        HWND(self.canvas as *mut core::ffi::c_void)
    }

    /// The canvas element provider this primitive hangs from.
    fn canvas_root_provider(&self) -> NativeGuiUiaProvider {
        let snapshot =
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { read_a11y_snapshot(self.handle()) }
            .unwrap_or_else(|| fallback_snapshot(WidgetKind::Canvas));
        NativeGuiUiaProvider::from_snapshot(snapshot, self.handle())
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderSimple_Impl for NativeGuiUiaCanvasPrimitive_Impl {
    fn ProviderOptions(&self) -> windows::core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }

    fn GetPatternProvider(&self, _patternid: UIA_PATTERN_ID) -> windows::core::Result<IUnknown> {
        uia_null_interface()
    }

    #[allow(non_upper_case_globals)]
    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows::core::Result<VARIANT> {
        let hwnd = self.handle();
        let index = self.index;
        let value = match propertyid {
            UIA_NamePropertyId => {
                let name =
                // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
                unsafe { canvas_primitive_name(hwnd, index) };
                if name.is_empty() {
                    VARIANT::default()
                } else {
                    variant_bstr(&name)
                }
            }
            UIA_AutomationIdPropertyId => variant_bstr(&format!("primitive-{}", index)),
            UIA_ControlTypePropertyId => {
                let ctype =
                // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
                unsafe { canvas_primitive_control_type(hwnd, index) };
                variant_i4(ctype.0)
            }
            UIA_IsEnabledPropertyId
            | UIA_IsContentElementPropertyId
            | UIA_IsControlElementPropertyId => variant_bool(true),
            UIA_IsKeyboardFocusablePropertyId | UIA_HasKeyboardFocusPropertyId => {
                variant_bool(false)
            }
            UIA_IsOffscreenPropertyId => {
                variant_bool(
                    // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
                    unsafe { canvas_primitive_screen_rect(hwnd, index) }.is_none(),
                )
            }
            UIA_FrameworkIdPropertyId => variant_bstr("nrg"),
            _ => VARIANT::default(),
        };
        Ok(value)
    }

    fn HostRawElementProvider(&self) -> windows::core::Result<IRawElementProviderSimple> {
        uia_null_interface()
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragment_Impl for NativeGuiUiaCanvasPrimitive_Impl {
    fn Navigate(
        &self,
        direction: NavigateDirection,
    ) -> windows::core::Result<IRawElementProviderFragment> {
        if direction == NavigateDirection_Parent {
            return Ok(self.canvas_root_provider().into());
        }
        if direction == NavigateDirection_PreviousSibling {
            if self.index > 0 {
                return Ok(NativeGuiUiaCanvasPrimitive::new(self.handle(), self.index - 1).into());
            }
            return uia_null_interface();
        }
        if direction == NavigateDirection_NextSibling {
            if self.index + 1 <
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { canvas_primitive_count(self.handle()) }
            {
                return Ok(NativeGuiUiaCanvasPrimitive::new(self.handle(), self.index + 1).into());
            }
            return uia_null_interface();
        }
        uia_null_interface()
    }

    fn GetRuntimeId(&self) -> windows::core::Result<*mut SAFEARRAY> {
        let hwnd = self.canvas as u64;
        Ok(
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe {
                uia_runtime_id(&[
                    hwnd as u32 as i32,
                    (hwnd >> 32) as u32 as i32,
                    self.index as i32,
                ])
            },
        )
    }

    fn BoundingRectangle(&self) -> windows::core::Result<UiaRect> {
        Ok(match
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { canvas_primitive_screen_rect(self.handle(), self.index) } {
                Some(rect) => uia_rect(&rect),
                None => UiaRect {
                    left: 0.0,
                    top: 0.0,
                    width: 0.0,
                    height: 0.0,
                },
            })
    }

    fn GetEmbeddedFragmentRoots(&self) -> windows::core::Result<*mut SAFEARRAY> {
        Ok(core::ptr::null_mut())
    }

    fn SetFocus(&self) -> windows::core::Result<()> {
        // SAFETY: self.handle() is a live provider HWND on the owning UI thread; SetFocus consumes only that scalar handle and returns the previous focus HWND.
        unsafe {
            let _ = SetFocus(Some(self.handle()));
        }
        Ok(())
    }

    fn FragmentRoot(&self) -> windows::core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.canvas_root_provider().into())
    }
}

impl Drop for Win32Backend {
    /// Balances the defensive `CoInitializeEx` this backend performs for the
    /// shell autocomplete objects (INPUT-001b); the objects themselves
    /// release through their smart pointers when the maps drop.
    fn drop(&mut self) {
        // B-979: tear the tray down first so the shell never keeps a ghost
        // icon and the host window dies before any later teardown touches the
        // class it was created from.
        self.shutdown_tray();
        if self.com_initialized {
            self.com_initialized = false;

            // SAFETY: CoUninitialize is paired with this backend's successful CoInitializeEx on the same UI thread; COM-owning maps have already been dropped.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

impl Win32Backend {
    /// Returns true if the widget is `ancestor` or a descendant of `ancestor`.
    pub fn is_widget_descendant_or_self(&self, widget: WidgetId, ancestor: WidgetId) -> bool {
        Self::is_descendant_or_self_with_parents(&self.widget_parents, widget, ancestor)
    }

    fn is_descendant_or_self_with_parents(
        parents: &HashMap<WidgetId, WidgetId>,
        widget: WidgetId,
        ancestor: WidgetId,
    ) -> bool {
        let mut curr = Some(widget);
        while let Some(id) = curr {
            if id == ancestor {
                return true;
            }
            curr = parents.get(&id).copied();
        }
        false
    }

    /// Cancels widget-scoped timers matching the target widget (or its descendants),
    /// purging any matching pending events.
    pub(crate) fn cancel_widget_timers(&mut self, target_widget: WidgetId, hiding: bool) {
        let widget_parents = &self.widget_parents;
        let cancelled = self.timer_engine.cancel_widget_timers(|scope, policy| {
            Self::is_descendant_or_self_with_parents(widget_parents, scope, target_widget)
                && (!hiding || policy == TimerStopPolicy::RemoveOrHide)
        });
        for timer_id in cancelled {
            self.pending_events.retain(
                |event| !matches!(event, UiEvent::TimerFired { timer: id, .. } if *id == timer_id),
            );
        }
    }

    /// Services due timers, pushing generated `TimerFired` events to `pending_events`.
    pub(crate) fn service_due_timers(&mut self) -> GuiResult<()> {
        let events = self.timer_engine.service_due_timers()?;
        for ev in events {
            self.pending_events.push_back(ev);
        }
        Ok(())
    }

    /// Reports native timer capabilities, supporting `NATIVE_GUI_DISABLE_TIMERS=1` override.
    pub fn timer_capabilities_impl(&self) -> TimerCapabilities {
        if std::env::var("NATIVE_GUI_DISABLE_TIMERS").map_or(false, |val| val == "1") {
            TimerCapabilities::none()
        } else {
            TimerCapabilities {
                timers: true,
                widget_timers: true,
            }
        }
    }

    /// Reports native timer capabilities, supporting `NATIVE_GUI_DISABLE_TIMERS=1` override.
    pub fn timer_capabilities(&self) -> TimerCapabilities {
        self.timer_capabilities_impl()
    }

    /// Starts a standalone one-shot or repeating timer.
    pub fn start_timer_impl(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        let caps = self.timer_capabilities_impl();
        if !caps.timers {
            return Err(GuiError::UnsupportedCapability("ui_timer".to_owned()));
        }
        self.timer_engine.start_timer(timer, spec)
    }

    /// Starts a standalone one-shot or repeating timer.
    pub fn start_timer(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        self.start_timer_impl(timer, spec)
    }

    /// Starts a timer bound to a widget lifecycle.
    pub fn start_widget_timer_impl(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        let caps = self.timer_capabilities_impl();
        if !caps.timers {
            return Err(GuiError::UnsupportedCapability("ui_timer".to_owned()));
        }
        if !caps.widget_timers {
            return Err(GuiError::UnsupportedCapability("widget_timer".to_owned()));
        }
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.timer_engine
            .start_widget_timer(timer, widget_id, spec, stop_policy)
    }

    /// Starts a timer bound to a widget lifecycle.
    pub fn start_widget_timer(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        self.start_widget_timer_impl(timer, widget_id, spec, stop_policy)
    }

    /// Cancels a live timer id.
    pub fn cancel_timer_impl(&mut self, timer: TimerId) -> GuiResult<()> {
        self.timer_engine.cancel_timer(timer)?;
        self.pending_events
            .retain(|event| !matches!(event, UiEvent::TimerFired { timer: id, .. } if *id == timer));
        Ok(())
    }

    /// Cancels a live timer id.
    pub fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        self.cancel_timer_impl(timer)
    }

    /// Returns true if the timer id is active.
    pub fn has_timer(&self, timer: TimerId) -> bool {
        self.timer_engine.has_timer(timer)
    }

    /// Returns the number of active timers.
    pub fn timer_count(&self) -> usize {
        self.timer_engine.timer_count()
    }

    /// Returns the deadline for the given timer id, if active.
    pub fn timer_deadline(&self, timer: TimerId) -> Option<std::time::Instant> {
        self.timer_engine.timer_deadline(timer)
    }

    /// Reports extended window capabilities on Win32 (CAP-008, B-1046).
    pub fn window_capabilities(&self) -> WindowCapabilities {
        crate::window::window_capabilities()
    }

    /// Reads options applied to a window widget.
    pub fn window_options(&self, widget_id: WidgetId) -> GuiResult<WindowOptions> {
        self.widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        Ok(self
            .window_options
            .get(&widget_id)
            .cloned()
            .unwrap_or_default())
    }

    /// Applies extended window options to an existing top-level native window (CAP-008, B-1046).
    pub fn set_window_options(
        &mut self,
        widget_id: WidgetId,
        options: &WindowOptions,
    ) -> GuiResult<()> {
        let native = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if native.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_window_options"));
        }

        let caps = self.window_capabilities();
        if !options.decorations && !caps.undecorated {
            return Err(GuiError::UnsupportedCapability("window_undecorated".to_owned()));
        }
        if options.stacking == Stacking::AlwaysOnTop && !caps.always_on_top {
            return Err(GuiError::UnsupportedCapability("window_always_on_top".to_owned()));
        }
        if options.opacity < 1.0 && !caps.uniform_translucency {
            return Err(GuiError::UnsupportedCapability("window_opacity".to_owned()));
        }
        if let WindowShape::Rounded { .. } = options.shape {
            if !caps.shape_rounded {
                return Err(GuiError::UnsupportedCapability("window_shape_rounded".to_owned()));
            }
        }
        if options.role == WindowRole::Popup && !caps.anchored_popups {
            return Err(GuiError::UnsupportedCapability("window_popup".to_owned()));
        }

        let owner_hwnd = if let Some(owner_id) = options.transient_for {
            let owner_native = self
                .widgets
                .get(&owner_id)
                .ok_or(GuiError::WidgetNotFound(owner_id.0))?;
            Some(owner_native.hwnd)
        } else {
            None
        };

        let anchor_hwnd = match options.placement {
            WindowPlacement::Anchored {
                widget_id: anchor_id,
                ..
            } => {
                let anchor_native = self
                    .widgets
                    .get(&anchor_id)
                    .ok_or(GuiError::WidgetNotFound(anchor_id.0))?;
                Some(anchor_native.hwnd)
            }
            _ => None,
        };

        crate::window::apply_window_options(
            native.hwnd,
            widget_id,
            options,
            owner_hwnd,
            anchor_hwnd,
        )?;

        self.window_options.insert(widget_id, options.clone());
        if let Some(owner_id) = options.transient_for {
            self.transient_parents.insert(widget_id, owner_id);
        } else {
            self.transient_parents.remove(&widget_id);
        }
        if options.role == WindowRole::Popup {
            self.active_popups.insert(widget_id);
        } else {
            self.active_popups.remove(&widget_id);
        }
        Ok(())
    }

    /// Dismisses a popup window without synthesizing a user-dismissal event (B-1046).
    pub fn dismiss_popup(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let native = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if native.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("dismiss_popup"));
        }
        Backend::hide(self, widget_id)?;
        self.active_popups.remove(&widget_id);
        Ok(())
    }
}

impl native_gui_core::ui::TextMeasure for Win32Backend {
    fn measure_text(
        &self,
        widget_id: native_gui_core::widgets::WidgetId,
        known_dimensions: native_gui_core::layout::Size<Option<f32>>,
        available_space: native_gui_core::layout::Size<native_gui_core::layout::AvailableSpace>,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        let _ = (widget_id, known_dimensions, available_space);
        None
    }
}

impl Backend for Win32Backend {
    type NativeHandle = (usize, usize);

    fn backend_name(&self) -> &'static str {
        "win32"
    }

    fn capture_window_rgba(
        &self,
        widget_id: WidgetId,
        include_decorations: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        Win32Backend::capture_window_rgba(self, widget_id, include_decorations)
    }

    fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        Win32Backend::capture_widget_rgba(self, widget_id)
    }

    fn native_read_text(&self, widget_id: WidgetId) -> GuiResult<Option<String>> {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_GETTEXT, WM_GETTEXTLENGTH};
        if let Ok(handle) = Backend::native_handle(self, widget_id) {
            let hwnd = HWND(handle.0 as *mut std::ffi::c_void);
            // SAFETY: `hwnd` is the live native handle of a widget this backend registered on the UI thread, and both messages are synchronous with the output buffer owned by this call and outliving the `WM_GETTEXT` that fills it.
            unsafe {
                let len = SendMessageW(hwnd, WM_GETTEXTLENGTH, Some(WPARAM(0)), Some(LPARAM(0))).0
                    as usize;
                let mut buf = vec![0u16; len + 1];
                let copied = SendMessageW(
                    hwnd,
                    WM_GETTEXT,
                    Some(WPARAM(buf.len())),
                    Some(LPARAM(buf.as_mut_ptr() as _)),
                )
                .0 as usize;
                buf.truncate(copied);
                return Ok(Some(String::from_utf16_lossy(&buf)));
            }
        }
        Ok(None)
    }

    fn native_read_checked(&self, widget_id: WidgetId) -> GuiResult<Option<bool>> {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, BM_GETCHECK};
        const BST_CHECKED: isize = 1;
        if let Ok(handle) = Backend::native_handle(self, widget_id) {
            let hwnd = HWND(handle.0 as *mut std::ffi::c_void);
            // SAFETY: `hwnd` is the live native handle of a check-state widget this backend registered on the UI thread, and `BM_GETCHECK` is a synchronous read whose input and output are scalars.
            unsafe {
                let state = SendMessageW(hwnd, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0)));
                return Ok(Some(state.0 == BST_CHECKED));
            }
        }
        Ok(None)
    }

    fn native_click(&self, widget_id: WidgetId) -> GuiResult<bool> {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, BM_CLICK, BM_SETCHECK};
        const BST_CHECKED: usize = 1;
        if let Ok(handle) = Backend::native_handle(self, widget_id) {
            let hwnd = HWND(handle.0 as *mut std::ffi::c_void);
            // SAFETY: `hwnd` is the live native handle of the widget looked up in `self.widgets` just below; the button messages are synchronous and send scalar values only, and any `BM_CLICK` notification they raise re-enters this backend through its own pump.
            unsafe {
                if let Some(spec) = self.widgets.get(&widget_id) {
                    if spec.kind == WidgetKind::Checkbox {
                        SendMessageW(
                            hwnd,
                            BM_SETCHECK,
                            Some(WPARAM(BST_CHECKED)),
                            Some(LPARAM(0)),
                        );
                    } else {
                        SendMessageW(hwnd, BM_CLICK, Some(WPARAM(0)), Some(LPARAM(0)));
                    }
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn native_type_text(&self, widget_id: WidgetId, text: &str) -> GuiResult<bool> {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
        const EM_REPLACESEL: u32 = 0x00C2;
        if let Ok(handle) = Backend::native_handle(self, widget_id) {
            let hwnd = HWND(handle.0 as *mut std::ffi::c_void);
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` is a NUL-terminated UTF-16 buffer owned by this call and outlives the synchronous `EM_REPLACESEL`, and `hwnd` is the live native handle of a text widget this backend registered on the UI thread.
            unsafe {
                SendMessageW(
                    hwnd,
                    EM_REPLACESEL,
                    Some(WPARAM(1)),
                    Some(LPARAM(wide.as_ptr() as isize)),
                );
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn native_close(&self, widget_id: WidgetId) -> GuiResult<bool> {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_CLOSE};
        if let Ok(handle) = Backend::native_handle(self, widget_id) {
            let hwnd = HWND(handle.0 as *mut std::ffi::c_void);
            // SAFETY: `hwnd` is the live native handle of a window this backend created on the UI thread, and `WM_CLOSE` is a synchronous message that carries no pointers.
            unsafe {
                SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
                return Ok(true);
            }
        }
        Ok(false)
    }
    #[cfg(feature = "property-grid")]
    fn host_advanced_control(
        &mut self,
        host: WidgetId,
        family: native_gui_core::advanced::AdvancedFamily,
    ) -> GuiResult<native_gui_core::advanced::AdvancedHostCapabilities> {
        if !self.widgets.contains_key(&host) {
            return Err(GuiError::WidgetNotFound(host.0));
        }
        match family {
            native_gui_core::advanced::AdvancedFamily::PropertyGrid => {
                self.property_grid_hosts.insert(host);
                Ok(native_gui_core::advanced::AdvancedHostCapabilities {
                    supported: true,
                    portable: true,
                    engine: None,
                    decisions: native_gui_core::advanced::DecisionCounters::new(),
                })
            }
            other => Err(GuiError::UnsupportedCapability(format!(
                "advanced_control_{}",
                other.as_str()
            ))),
        }
    }

    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        let display_text = spec.text.clone().unwrap_or_default();
        let text_owned = if spec.kind == WidgetKind::TextArea || spec.kind == WidgetKind::RichText {
            to_multiline_text(&display_text)
        } else {
            display_text
        };
        let text_w = to_wide(&text_owned);

        // SAFETY: This COM/UIA method runs with a live provider/interface reference; outputs are initialized for the declared ABI and returned interfaces/arrays follow COM ownership.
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
                    WS_CHILD
                        | WS_VISIBLE
                        | WINDOW_STYLE(label_static_style_bits(
                            spec.label_alignment,
                            spec.label_wrap,
                        )),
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
                    // `SS_NOTIFY` delivers single/double clicks as
                    // `STN_CLICKED`/`STN_DBLCLK` (PG-101); painting still runs
                    // through `SS_OWNERDRAW` + `WM_DRAWITEM`.
                    WS_CHILD | WS_VISIBLE | WS_BORDER | SS_OWNERDRAW | WINDOW_STYLE(SS_NOTIFY),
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
                WidgetKind::RichText => {
                    let class_name = if ensure_msftedit_loaded() {
                        w!("RichEdit50W")
                    } else {
                        w!("EDIT")
                    };
                    (
                        class_name,
                        WS_CHILD
                            | WS_VISIBLE
                            | WS_BORDER
                            | WS_VSCROLL
                            | WS_TABSTOP
                            | WINDOW_STYLE(ES_MULTILINE as u32)
                            | WINDOW_STYLE(ES_AUTOVSCROLL as u32),
                        self.parent_hwnd(spec.parent)?,
                        spec.position.map(|value| value.0).unwrap_or(0),
                        spec.position.map(|value| value.1).unwrap_or(0),
                        640,
                        480,
                    )
                }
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
                    w!("NativeGuiDataGrid"),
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
                WidgetKind::ColorDialog => {
                    // NPC-004 owns the `ChooseColorW` mapping; until it lands
                    // this lane refuses instead of faking a chooser.
                    return Err(GuiError::UnsupportedWidget("color_dialog"));
                }
                WidgetKind::FontDialog => {
                    // NPC-006 owns the `ChooseFontW` mapping; until it lands
                    // this lane refuses instead of faking a chooser.
                    return Err(GuiError::UnsupportedWidget("font_dialog"));
                }
                WidgetKind::Calendar => (
                    MONTHCAL_CLASSW,
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Toolbar => {
                    // NPC-008a: a native `TOOLBARCLASSNAMEW` in list mode
                    // (text beside a missing image) with tooltips. `CCS_VERT`
                    // is a creation-time style, so the declarative
                    // orientation is applied here and a later switch is
                    // reported as the typed `toolbar_vertical` capability.
                    let mut style = WS_CHILD
                        | WS_VISIBLE
                        | WS_TABSTOP
                        | WINDOW_STYLE(TBSTYLE_FLAT | TBSTYLE_TOOLTIPS | TBSTYLE_LIST);
                    if spec.toolbar_orientation == ToolbarOrientation::Vertical {
                        style |= WINDOW_STYLE(CCS_VERT as u32);
                    }
                    (
                        TOOLBARCLASSNAMEW,
                        style,
                        self.parent_hwnd(spec.parent)?,
                        spec.position.map(|value| value.0).unwrap_or(0),
                        spec.position.map(|value| value.1).unwrap_or(0),
                        320,
                        32,
                    )
                }
                _ => return Err(GuiError::UnsupportedWidget("unsupported widget kind")),
            };

            let hwnd = {
                seed_creation_sentinel();
                CreateWindowExW(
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
                .map_err(|_| creation_failure("CreateWindowExW", GetLastError().0))?
            };

            if hwnd.0.is_null() {
                return Err(creation_failure("CreateWindowExW", GetLastError().0));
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

            if spec.kind == WidgetKind::Label {
                let label_text = spec.text.as_deref().unwrap_or_default();
                let label_state = NativeLabelState {
                    text: label_text.to_owned(),
                    width: 640,
                    alignment: spec.label_alignment,
                    wrap: spec.label_wrap,
                };
                let rendered = match render_label_text(
                    hwnd,
                    label_text,
                    label_state.width,
                    label_state.wrap,
                ) {
                    Ok(rendered) => rendered,
                    Err(error) => {
                        self.widgets.remove(&spec.id);
                        return match DestroyWindow(hwnd) {
                            Ok(()) => Err(error),
                            Err(cleanup) => Err(GuiError::Backend(format!(
                                "{error}; failed to destroy incomplete label: {cleanup}"
                            ))),
                        };
                    }
                };
                let rendered_w = to_wide(&rendered);
                if let Err(error) = SetWindowTextW(hwnd, PCWSTR(rendered_w.as_ptr())) {
                    self.widgets.remove(&spec.id);
                    return match DestroyWindow(hwnd) {
                        Ok(()) => Err(GuiError::Backend(error.to_string())),
                        Err(cleanup) => Err(GuiError::Backend(format!(
                            "{error}; failed to destroy incomplete label: {cleanup}"
                        ))),
                    };
                }
                self.label_states.insert(spec.id, label_state);
            }

            // Every widget carries the shared CAP-001 snapshot. Backend-owned
            // window classes answer `WM_GETOBJECT` from `window_proc` /
            // `data_grid_window_proc`; standard controls get a subclass that
            // answers from the same snapshot (B-221) and bridges native focus
            // transitions (B-224).
            write_a11y_snapshot(hwnd, a11y_snapshot_for_spec(spec));
            if !backend_owned_window(spec.kind) {
                install_control_subclass(hwnd);
            }

            if spec.kind == WidgetKind::Container {
                self.container_directions.insert(
                    spec.id,
                    spec.container_direction
                        .unwrap_or(ContainerDirection::Vertical),
                );
            }

            if matches!(spec.kind, WidgetKind::GroupBox | WidgetKind::SplitPane) {
                // Split panes default to side-by-side panes (GTK parity: the
                // GTK backend maps a missing direction to Horizontal); group
                // boxes stack their children vertically.
                let default_direction = if spec.kind == WidgetKind::SplitPane {
                    ContainerDirection::Horizontal
                } else {
                    ContainerDirection::Vertical
                };
                self.container_directions.insert(
                    spec.id,
                    spec.container_direction.unwrap_or(default_direction),
                );
            }

            if spec.kind == WidgetKind::SplitPane {
                if let Some(ratio) = spec.split_ratio {
                    // Creation-time metadata (there is no ratio setter yet),
                    // clamped so a raw `>100` spec cannot overrun the extent.
                    self.split_ratios.insert(spec.id, ratio.min(100));
                }
            }

            if let Some(gap) = spec.container_gap {
                self.container_gaps.insert(spec.id, gap.max(0));
            }
            if let Some(padding) = spec.container_padding {
                self.container_paddings.insert(spec.id, padding.max(0));
            }

            if spec.kind == WidgetKind::ComboBox {
                populate_combo_box(hwnd, spec);
            }

            if spec.kind == WidgetKind::Toolbar {
                // Populate the native buttons and record the command-id block
                // from the declarative rows (NPC-008a).
                self.apply_toolbar_items(spec.id, &spec.toolbar_items, spec.toolbar_orientation)?;
            }

            if let Some(role) = spec.icon {
                if matches!(
                    spec.kind,
                    WidgetKind::Button | WidgetKind::FileChooserDialog
                ) {
                    // ARTPROV-UI-005 (B-586): a declarative icon applies
                    // after registration like the other creation-time spec
                    // fields.
                    self.set_icon(spec.id, Some(role))?;
                }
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

            if spec.kind == WidgetKind::Calendar {
                if let Some(date) = spec.calendar_selected_dates.first() {
                    let _ = apply_calendar_date(hwnd, *date);
                    self.calendar_visible_months
                        .insert(spec.id, (date.year, date.month));
                } else if let Some(date) = read_calendar_date(hwnd) {
                    self.calendar_visible_months
                        .insert(spec.id, (date.year, date.month));
                }
                if spec.calendar_min_date.is_some() || spec.calendar_max_date.is_some() {
                    let _ =
                        apply_calendar_bounds(hwnd, spec.calendar_min_date, spec.calendar_max_date);
                }
                if spec.calendar_first_day_of_week != CalendarFirstDayOfWeek::LocaleDefault {
                    let _ = apply_calendar_first_day_of_week(hwnd, spec.calendar_first_day_of_week);
                }
            }

            if spec.kind == WidgetKind::Image {
                // Decode eagerly so the first paint has the raster. Like GTK,
                // a broken declarative path does not fail widget creation;
                // `set_image_source` reports it with a typed error.
                if let Some(source) = &spec.image_source {
                    let _ = apply_image_source(hwnd, source);
                }
                // `paint_image_asset` reads the fit mode from this property.
                let _ = SetPropW(
                    hwnd,
                    w!("NATIVE_GUI_IMAGE_FIT"),
                    Some(HANDLE(image_fit_code(spec.image_fit) as usize as *mut _)),
                );
            }

            if spec.kind == WidgetKind::SpinBox {
                if let Some(buddy) = create_spin_buddy(hwnd, parent, self.hinstance)? {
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
                // the scene and surface; `set_canvas_scene`/`set_canvas_surface`
                // handle later replacements.
                if let Some(scene) = &spec.canvas_scene {
                    if !scene
                        .primitives
                        .iter()
                        .any(|primitive| matches!(primitive, CanvasPrimitive::Image { .. }))
                    {
                        let boxed = Box::into_raw(Box::new(scene.clone()));
                        let _ =
                            SetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SCENE"), Some(HANDLE(boxed as *mut _)));
                    }
                }
                if let Some(surface) = &spec.canvas_surface {
                    self.canvas_surfaces.insert(spec.id, surface.clone());
                    let boxed = Box::into_raw(Box::new(CanvasSurfaceProp::new(surface)));
                    let _ = SetPropW(
                        hwnd,
                        w!("NATIVE_GUI_CANVAS_SURFACE"),
                        Some(HANDLE(boxed as *mut _)),
                    );
                }
            }

            if spec.kind == WidgetKind::DataList {
                set_data_list_items(hwnd, &spec.data_list_items);
                // B-568: remember the applied items so the next setter call
                // patches changed rows instead of rebuilding the box.
                self.data_list_items
                    .insert(spec.id, spec.data_list_items.clone());
            }

            if spec.kind == WidgetKind::TextInput {
                install_text_input_subclass(hwnd);
                // INPUT-001b: a declarative completion list binds exactly as
                // `set_text_completion_items` would.
                if !spec.completion_items.is_empty() {
                    self.set_text_completion_items(spec.id, &spec.completion_items)?;
                }
            }

            if spec.kind == WidgetKind::RichText {
                // EM_SETEVENTMASK enables EN_CHANGE and EN_SELCHANGE notifications from the RichEdit control.
                let _ = SendMessageW(
                    hwnd,
                    EM_SETEVENTMASK,
                    Some(WPARAM(0)),
                    Some(LPARAM(ENM_CHANGE | ENM_SELCHANGE)),
                );
                if !spec.rich_text_runs.is_empty() {
                    self.set_rich_text_runs(spec.id, &spec.rich_text_runs)?;
                }
                if !spec.rich_text_images.is_empty() {
                    self.set_rich_text_images(spec.id, &spec.rich_text_images)?;
                }
            }

            if spec.kind == WidgetKind::ListView {
                set_data_list_items(hwnd, &spec.data_list_items);
                self.data_list_items
                    .insert(spec.id, spec.data_list_items.clone());
            }

            if spec.kind == WidgetKind::DataGrid && !spec.data_grid_rows.is_empty() {
                // Legacy rows support is now mapped to setting a SimpleDataGridModel
                let model = Box::new(native_gui_core::widgets::SimpleDataGridModel {
                    rows: spec.data_grid_rows.as_ref().clone(),
                });
                self.set_data_grid_model(spec.id, model)?;
            }

            if spec.kind == WidgetKind::TreeView {
                let rows = tree_rows(spec);
                set_data_list_items(hwnd, &rows);
                self.data_list_items.insert(spec.id, rows);
            }

            // An active theme (CAP-004b) styles the widget as it is created;
            // an explicit spec background below still wins for backgrounds.
            self.apply_widget_theme(spec.id, spec.kind, hwnd)?;

            if let Some(color) = spec.background_color {
                self.set_background_color(spec.id, color)?;
            }

            if spec.kind == WidgetKind::AlertDialog {
                self.alert_levels
                    .insert(spec.id, spec.alert_level.unwrap_or(AlertLevel::Info));
            }

            if spec.kind == WidgetKind::FileChooserDialog {
                // The click path reads the mode from this property (PG-103).
                let _ = SetPropW(
                    hwnd,
                    w!("NATIVE_GUI_FILE_CHOOSER_MODE"),
                    Some(HANDLE(
                        file_chooser_mode_code(spec.file_chooser_mode) as usize as *mut _,
                    )),
                );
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
            if spec.kind == WidgetKind::Tabs {
                // Labels supplied in the creation spec drive the strip as
                // pages attach; `set_tab_items` updates the same list.
                self.tab_items.insert(spec.id, spec.tab_items.clone());
            }
            if spec.file_drop_target {
                let _ = self.set_file_drop_target(spec.id, true);
            }

            if spec.kind == WidgetKind::ListView && !spec.list_columns.is_empty() {
                // WINWIDGET-012a (B-562): a declaratively columned list opens
                // on the report-mode control; the swap carries the creation
                // setup (font, theme, a11y, drag) to the new control.
                self.set_list_columns(spec.id, &spec.list_columns)?;
                if !spec.list_rows.is_empty() {
                    self.set_list_rows(spec.id, &spec.list_rows)?;
                }
            }
        }

        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        // SAFETY: The target HWND is live on its owning UI thread and SetFocus consumes only the handle, returning the previous focus HWND.
        unsafe {
            let handle = CreateMenu().map_err(|e| windows_error_from("CreateMenu", &e))?;
            if handle.0.is_null() {
                return Err(windows_error("CreateMenu", GetLastError().0));
            }
            self.menus.insert(menu_id, handle);
        }
        Ok(())
    }

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        _slot_id: MenuItemId,
        text: &str,
    ) -> GuiResult<()> {
        // SAFETY: GetLastError reads the calling thread error slot immediately after the failed Win32 operation and takes no pointer arguments.
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, MF_POPUP};
            let parent_handle = self.menus.get(&parent_id).copied().ok_or_else(|| {
                GuiError::Backend(format!("Parent menu not found: {}", parent_id.0))
            })?;

            let submenu_handle =
                CreatePopupMenu().map_err(|e| windows_error_from("CreatePopupMenu", &e))?;
            if submenu_handle.0.is_null() {
                return Err(windows_error("CreatePopupMenu", GetLastError().0));
            }

            let text_w = to_wide(text);
            AppendMenuW(
                parent_handle,
                MF_POPUP,
                submenu_handle.0 as usize,
                PCWSTR(text_w.as_ptr()),
            )
            .map_err(|e| windows_error_from("AppendMenuW", &e))?;

            self.menus.insert(submenu_id, submenu_handle);
            self.menu_submenu_parents.insert(submenu_id, parent_id);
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
        let display_text = self.menu_display_text(menu_id, text, shortcut);
        let text_w = to_wide(&display_text);

        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe {
            AppendMenuW(
                *menu,
                MF_STRING,
                command_id as usize,
                PCWSTR(text_w.as_ptr()),
            )
            .map_err(|e| windows_error_from("AppendMenuW", &e))?;
        }

        self.menu_commands.insert(command_id, (menu_id, item_id));
        if let Some(value) = shortcut {
            let Some(binding) = parse_shortcut_binding(value) else {
                return Err(GuiError::Backend(format!(
                    "Invalid shortcut format: {value}"
                )));
            };
            self.menu_item_shortcuts.insert(item_id, value.to_owned());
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

        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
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

        // SAFETY: The live HWND's NATIVE_GUI_CONTEXT_MENU property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
        unsafe {
            let _ = SetPropW(widget.hwnd, w!("NATIVE_GUI_CONTEXT_MENU"), Some(HANDLE(menu.0)));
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
        let result =
        // SAFETY: The owner HWND is null or live and UTF-16 dialog buffers remain allocated until the synchronous native dialog returns.
        unsafe {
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

    fn set_close_guard(&mut self, widget_id: WidgetId, guarded: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let hwnd = widget.hwnd;
        if guarded {
            // SAFETY: The live HWND's NATIVE_GUI_CLOSE_GUARD property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
            unsafe {
                // Presence of the property is the guard (the WM_CLOSE paths
                // test `is_null`), so store the real window handle instead
                // of a fabricated sentinel pointer.
                let _ = SetPropW(hwnd, w!("NATIVE_GUI_CLOSE_GUARD"), Some(HANDLE(hwnd.0)));
            }
        } else {
            // SAFETY: The live HWND's NATIVE_GUI_CLOSE_GUARD property is removed before its owned value is reclaimed, preventing stale reads or double release.
            unsafe {
                let _ = RemovePropW(hwnd, w!("NATIVE_GUI_CLOSE_GUARD"));
            }
        }
        Ok(())
    }

    fn set_menu_item_enabled(&mut self, item_id: MenuItemId, enabled: bool) -> GuiResult<()> {
        use windows::Win32::UI::WindowsAndMessaging::{
            EnableMenuItem, MF_BYCOMMAND, MF_DISABLED, MF_ENABLED, MF_GRAYED,
        };

        let resolved = self
            .menu_commands
            .iter()
            .find(|(_, (_, stored))| *stored == item_id)
            .map(|(command, (menu_id, _))| (*command, *menu_id));
        let Some((command_id, menu_id)) = resolved else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe {
            let flags = MF_BYCOMMAND
                | if enabled {
                    MF_ENABLED
                } else {
                    MF_GRAYED | MF_DISABLED
                };
            let previous = EnableMenuItem(menu, u32::from(command_id), flags);
            if previous.0 == -1 {
                return Err(GuiError::Backend(format!(
                    "Menu item not found in the attached menu: {}",
                    item_id.0
                )));
            }
            // The bar must be redrawn for the state to show immediately.
            for widget in self.widgets.values() {
                let hmenu = GetMenu(widget.hwnd);
                if !hmenu.0.is_null() && hmenu.0 == menu.0 {
                    let _ = DrawMenuBar(widget.hwnd);
                }
            }
        }
        Ok(())
    }

    fn set_menu_item_text(&mut self, item_id: MenuItemId, text: &str) -> GuiResult<()> {
        use windows::Win32::UI::WindowsAndMessaging::{ModifyMenuW, MF_BYCOMMAND, MF_STRING};

        let Some((command_id, menu_id)) = self.resolve_menu_item(item_id) else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        let shortcut = self.menu_item_shortcuts.get(&item_id).cloned();
        let display = self.menu_display_text(menu_id, text, shortcut.as_deref());
        let text_w = to_wide(&display);

        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe {
            ModifyMenuW(
                menu,
                u32::from(command_id),
                MF_BYCOMMAND | MF_STRING,
                command_id as usize,
                PCWSTR(text_w.as_ptr()),
            )
            .map_err(|e| {
                GuiError::Backend(format!("ModifyMenuW failed for item {}: {e}", item_id.0))
            })?;
        }
        self.redraw_menus_for(menu);
        Ok(())
    }

    fn insert_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        index: usize,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        use windows::Win32::UI::WindowsAndMessaging::{InsertMenuW, MF_BYPOSITION, MF_STRING};

        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        let command_id = self.next_menu_command;
        self.next_menu_command = self.next_menu_command.saturating_add(1);

        let display = self.menu_display_text(menu_id, text, shortcut);
        let text_w = to_wide(&display);

        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe {
            InsertMenuW(
                menu,
                index as u32,
                MF_BYPOSITION | MF_STRING,
                command_id as usize,
                PCWSTR(text_w.as_ptr()),
            )
            .map_err(|e| {
                GuiError::Backend(format!(
                    "InsertMenuW failed at index {index} in menu {}: {e}",
                    menu_id.0
                ))
            })?;
        }

        self.menu_commands.insert(command_id, (menu_id, item_id));
        if let Some(value) = shortcut {
            let Some(binding) = parse_shortcut_binding(value) else {
                return Err(GuiError::Backend(format!(
                    "Invalid shortcut format: {value}"
                )));
            };
            self.menu_item_shortcuts.insert(item_id, value.to_owned());
            self.menu_shortcuts.insert(binding, (menu_id, item_id));
        }
        self.redraw_menus_for(menu);
        Ok(())
    }

    fn remove_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        use windows::Win32::UI::WindowsAndMessaging::{DeleteMenu, MF_BYCOMMAND};

        let Some((command_id, menu_id)) = self.resolve_menu_item(item_id) else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe {
            DeleteMenu(menu, u32::from(command_id), MF_BYCOMMAND).map_err(|e| {
                GuiError::Backend(format!("DeleteMenu failed for item {}: {e}", item_id.0))
            })?;
        }
        self.menu_commands.remove(&command_id);
        self.menu_item_shortcuts.remove(&item_id);
        self.menu_shortcuts
            .retain(|_, (_, stored)| *stored != item_id);
        self.redraw_menus_for(menu);
        Ok(())
    }

    fn remove_submenu(&mut self, submenu_id: MenuId) -> GuiResult<()> {
        use windows::Win32::UI::WindowsAndMessaging::{
            DestroyMenu, RemoveMenu, MF_BYCOMMAND, MF_POPUP,
        };

        let Some(parent_id) = self.menu_submenu_parents.remove(&submenu_id) else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };
        let Some(parent) = self.menus.get(&parent_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Parent menu not found: {}",
                parent_id.0
            )));
        };
        let Some(submenu) = self.menus.get(&submenu_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };

        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe {
            RemoveMenu(parent, submenu.0 as usize as u32, MF_BYCOMMAND | MF_POPUP).map_err(
                |e| {
                    GuiError::Backend(format!(
                        "RemoveMenu failed for submenu {}: {e}",
                        submenu_id.0
                    ))
                },
            )?;
            let _ = DestroyMenu(submenu);
        }

        // Collect the detached subtree (nested submenus included) before the
        // bookkeeping is pruned.
        let mut detached = vec![submenu_id];
        let mut index = 0;
        while index < detached.len() {
            let current = detached[index];
            index += 1;
            for (child, parent) in &self.menu_submenu_parents {
                if *parent == current {
                    detached.push(*child);
                }
            }
        }
        for menu_id in detached {
            self.menus.remove(&menu_id);
            self.popup_menus.remove(&menu_id);
            self.menu_submenu_parents.remove(&menu_id);
            let commands: Vec<u16> = self
                .menu_commands
                .iter()
                .filter(|(_, (owner, _))| *owner == menu_id)
                .map(|(command, _)| *command)
                .collect();
            for command in commands {
                if let Some((_, item)) = self.menu_commands.remove(&command) {
                    self.menu_item_shortcuts.remove(&item);
                    self.menu_shortcuts.retain(|_, (_, stored)| *stored != item);
                }
            }
        }
        self.redraw_menus_for(parent);
        Ok(())
    }

    fn set_toolbar_items(&mut self, widget_id: WidgetId, items: &[ToolbarItem]) -> GuiResult<()> {
        let Some(state) = self.toolbars.get(&widget_id) else {
            return Err(match self.widgets.get(&widget_id) {
                None => GuiError::WidgetNotFound(widget_id.0),
                Some(_) => GuiError::UnsupportedWidget("set_toolbar_items"),
            });
        };
        let orientation = state.orientation;
        self.apply_toolbar_items(widget_id, items, orientation)
    }

    fn set_toolbar_orientation(
        &mut self,
        widget_id: WidgetId,
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        let Some(state) = self.toolbars.get(&widget_id) else {
            return Err(match self.widgets.get(&widget_id) {
                None => GuiError::WidgetNotFound(widget_id.0),
                Some(_) => GuiError::UnsupportedWidget("toolbar"),
            });
        };
        if state.orientation == orientation {
            return Ok(());
        }
        // `CCS_VERT` is a creation-time style, so Win32 cannot restyle a
        // toolbar between horizontal and vertical afterwards. Report the
        // shared capability id instead of quietly applying an approximation.
        Err(GuiError::UnsupportedCapability(
            "toolbar_vertical".to_owned(),
        ))
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let hwnd = widget.hwnd;
        let kind = widget.kind;
        let text = match kind {
            WidgetKind::TextArea | WidgetKind::RichText => to_multiline_text(text),
            WidgetKind::LinkLabel => {
                // Keep the plain label so an unconfigured link still reports
                // something when activated.
                self.link_texts.insert(widget_id, text.to_owned());
                text.to_owned()
            }
            _ => text.to_owned(),
        };
        let old_text = if kind == WidgetKind::Label {
            self.label_states
                .get(&widget_id)
                .ok_or_else(|| {
                    GuiError::Backend(format!("missing label state for widget {}", widget_id.0))
                })?
                .text
                .clone()
        } else {
            // SAFETY: The control HWND is live on the UI thread; its current text is copied into owned Rust storage.
            unsafe { window_text(hwnd) }
        };
        // B-809: SetWindowTextW on an edit control moves the caret to 0, so
        // echoing unchanged text from a TextChanged handler would reverse
        // typed input; identical text is a no-op.
        if old_text == text {
            return Ok(());
        }
        let rendered = if kind == WidgetKind::Label {
            let state = self.label_states.get(&widget_id).ok_or_else(|| {
                GuiError::Backend(format!("missing label state for widget {}", widget_id.0))
            })?;
            render_label_text(hwnd, &text, state.width, state.wrap)?
        } else {
            text.clone()
        };
        let text_w = to_wide(&rendered);

        // SAFETY: The control HWND is live on the UI thread; the UTF-16 buffer remains valid through the synchronous control call.
        unsafe {
            SetWindowTextW(hwnd, PCWSTR(text_w.as_ptr()))
                .map_err(|e| GuiError::Backend(e.to_string()))?;
        }
        if kind == WidgetKind::Label {
            self.label_states
                .get_mut(&widget_id)
                .expect("label state checked before native update")
                .text = text.clone();
        }
        let has_explicit_name =
        // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
        unsafe {
            read_a11y_snapshot(hwnd)
                .and_then(|s| s.name)
                .is_some()
        };
        if !has_explicit_name && old_text != text {
            let old_var = variant_bstr(&old_text);
            let new_var = variant_bstr(&text);
            uia_notify_property_changed(hwnd, UIA_NamePropertyId, old_var, new_var);
        }
        if old_text != text {
            notify_win_event(EVENT_OBJECT_VALUECHANGE, hwnd, OBJID_CLIENT.0, 0);
            uia_notify_text_changed(hwnd, &text);
        }
        Ok(())
    }

    fn set_label_alignment(
        &mut self,
        widget_id: WidgetId,
        alignment: LabelAlignment,
    ) -> GuiResult<()> {
        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        widget.ensure_property(WidgetProperty::LabelAlignment)?;
        let hwnd = widget.hwnd;
        let state = self.label_states.get(&widget_id).ok_or_else(|| {
            GuiError::Backend(format!("missing label state for widget {}", widget_id.0))
        })?;
        apply_label_static_style(hwnd, alignment, state.wrap)?;
        self.label_states
            .get_mut(&widget_id)
            .expect("label state checked before style update")
            .alignment = alignment;
        Ok(())
    }

    fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        widget.ensure_property(WidgetProperty::LabelWrap)?;
        let hwnd = widget.hwnd;
        let state = self.label_states.get(&widget_id).cloned().ok_or_else(|| {
            GuiError::Backend(format!("missing label state for widget {}", widget_id.0))
        })?;
        let rendered = render_label_text(hwnd, &state.text, state.width, wrap)?;
        let rendered_w = to_wide(&rendered);
        apply_label_static_style(hwnd, state.alignment, wrap)?;
        // SAFETY: The live label HWND and owned UTF-16 line buffer remain valid through the synchronous text update.
        unsafe {
            SetWindowTextW(hwnd, PCWSTR(rendered_w.as_ptr()))
                .map_err(|error| GuiError::Backend(error.to_string()))?;
        }
        self.label_states
            .get_mut(&widget_id)
            .expect("label state checked before text update")
            .wrap = wrap;
        Ok(())
    }

    fn set_text_selection(
        &mut self,
        widget_id: WidgetId,
        start: usize,
        end: usize,
    ) -> GuiResult<()> {
        const EM_SETSEL: u32 = 0x00B1;
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::TextSelection)?;
        // Edit-control selection offsets are UTF-16 code units while the
        // shared contract counts characters, so convert before applying:
        // a plain pass-through would be off by one per surrogate pair
        // (FS-312).
        let text =
        // SAFETY: The edit HWND is live on the UI thread; text and UTF-16 buffers remain valid through synchronous control calls and selection offsets are clamped to current text length.
        unsafe { window_text(widget.hwnd) };
        let start_units = utf16_units_for_chars(&text, start);
        let end_units = utf16_units_for_chars(&text, end);

        // SAFETY: The target HWND is live on the UI thread; synchronous EM_SETSEL parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            SendMessageW(
                widget.hwnd,
                EM_SETSEL,
                Some(WPARAM(start_units)),
                Some(LPARAM(end_units as isize)),
            );
        }
        Ok(())
    }

    fn set_rich_text_runs(&mut self, widget_id: WidgetId, runs: &[TextRun]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::RichTextRuns)?;
        let hwnd = widget.hwnd;
        self.rich_text_runs.insert(widget_id, runs.to_vec());

        let mut orig_sel = CHARRANGE { cpMin: 0, cpMax: 0 };
        // SAFETY: EM_EXGETSEL retrieves the current selection range from the live RichEdit control so it can be restored after styling.
        unsafe {
            let _ = SendMessageW(
                hwnd,
                EM_EXGETSEL,
                Some(WPARAM(0)),
                Some(LPARAM(&mut orig_sel as *mut _ as isize)),
            );
        }

        // SAFETY: WM_SETREDRAW with FALSE suspends control redrawing during batch formatting updates to prevent flicker.
        unsafe {
            let _ = SendMessageW(hwnd, WM_SETREDRAW, Some(WPARAM(0)), Some(LPARAM(0)));
        }

        // SAFETY: window_text reads the current control text from the UI thread.
        let text = unsafe { window_text(hwnd) };
        let clean_text = from_multiline_text(&text);

        for run in runs {
            let start_cp = utf16_units_for_byte_offset(&clean_text, run.range.start) as i32;
            let end_cp = utf16_units_for_byte_offset(&clean_text, run.range.end) as i32;
            if start_cp >= end_cp {
                continue;
            }
            let sel = CHARRANGE {
                cpMin: start_cp,
                cpMax: end_cp,
            };
            // SAFETY: EM_EXSETSEL positions the selection to the run's span before applying character/paragraph formatting.
            unsafe {
                let _ = SendMessageW(
                    hwnd,
                    EM_EXSETSEL,
                    Some(WPARAM(0)),
                    Some(LPARAM(&sel as *const _ as isize)),
                );
            }

            // SAFETY: Zeroed CHARFORMAT2W structure initialization for Win32 API.
            let mut cf: CHARFORMAT2W = unsafe { std::mem::zeroed() };
            cf.cbSize = std::mem::size_of::<CHARFORMAT2W>() as u32;

            if run.style.bold {
                cf.dwMask |= CFM_BOLD | CFM_WEIGHT;
                cf.dwEffects |= CFE_BOLD;
                cf.wWeight = 700;
            }
            if run.style.italic {
                cf.dwMask |= CFM_ITALIC;
                cf.dwEffects |= CFE_ITALIC;
            }
            if run.style.underline || run.style.link.is_some() {
                cf.dwMask |= CFM_UNDERLINE | CFM_UNDERLINETYPE;
                cf.dwEffects |= CFE_UNDERLINE;
                cf.bUnderlineType = CFU_UNDERLINE;
            }
            if run.style.strikethrough {
                cf.dwMask |= CFM_STRIKEOUT;
                cf.dwEffects |= CFE_STRIKEOUT;
            }
            if run.style.monospace {
                cf.dwMask |= CFM_FACE;
                let font_name = "Consolas";
                for (i, c) in font_name.encode_utf16().enumerate().take(31) {
                    cf.szFaceName[i] = c;
                }
            }
            if let Some(scale) = run.style.scale {
                cf.dwMask |= CFM_SIZE;
                cf.yHeight = ((scale * 200.0).round().max(100.0)) as i32;
            }
            if let Some(fg) = run.style.fg_color {
                cf.dwMask |= CFM_COLOR;
                cf.crTextColor = colorref(fg);
            } else if run.style.dimmed {
                cf.dwMask |= CFM_COLOR;
                cf.crTextColor = COLORREF(0x0080_8080);
            } else if run.style.link.is_some() {
                cf.dwMask |= CFM_COLOR;
                cf.crTextColor = COLORREF(0x00CC_6600);
            }
            if let Some(bg) = run.style.bg_color {
                cf.dwMask |= CFM_BACKCOLOR;
                cf.crBackColor = colorref(bg);
            }

            if cf.dwMask != 0 {
                // SAFETY: EM_SETCHARFORMAT with SCF_SELECTION applies the styled character attributes to the current selection.
                unsafe {
                    let _ = SendMessageW(
                        hwnd,
                        EM_SETCHARFORMAT,
                        Some(WPARAM(SCF_SELECTION as usize)),
                        Some(LPARAM(&cf as *const _ as isize)),
                    );
                }
            }

            if run.style.paragraph_indent > 0 {
                // SAFETY: Zeroed PARAFORMAT structure initialization for Win32 API.
                let mut pf: PARAFORMAT = unsafe { std::mem::zeroed() };
                pf.cbSize = std::mem::size_of::<PARAFORMAT>() as u32;
                pf.dwMask = PFM_STARTINDENT;
                pf.dxStartIndent = (run.style.paragraph_indent as i32) * 720;
                // SAFETY: EM_SETPARAFORMAT applies the paragraph indentation to the paragraph(s) in the selection.
                unsafe {
                    let _ = SendMessageW(
                        hwnd,
                        EM_SETPARAFORMAT,
                        Some(WPARAM(0)),
                        Some(LPARAM(&pf as *const _ as isize)),
                    );
                }
            }
        }

        // SAFETY: EM_EXSETSEL restores the user selection saved before restyling.
        unsafe {
            let _ = SendMessageW(
                hwnd,
                EM_EXSETSEL,
                Some(WPARAM(0)),
                Some(LPARAM(&orig_sel as *const _ as isize)),
            );
        }

        // SAFETY: WM_SETREDRAW with TRUE re-enables control redrawing, and InvalidateRect schedules a full repaint.
        unsafe {
            let _ = SendMessageW(hwnd, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));
            let _ = InvalidateRect(Some(hwnd), None, true);
        }

        Ok(())
    }

    fn set_rich_text_images(
        &mut self,
        widget_id: WidgetId,
        images: &[RichTextImage],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::RichTextImages)?;
        let hwnd = widget.hwnd;
        self.rich_text_images.insert(widget_id, images.to_vec());

        if images.is_empty() {
            return Ok(());
        }

        let mut sorted_images = images.to_vec();
        // Sort descending by offset so that inserting an image does not perturb earlier offsets.
        sorted_images.sort_by(|a, b| b.offset.cmp(&a.offset));

        let mut orig_sel = CHARRANGE { cpMin: 0, cpMax: 0 };
        // SAFETY: EM_EXGETSEL retrieves the current selection range from the live RichEdit control to restore after streaming images.
        unsafe {
            let _ = SendMessageW(
                hwnd,
                EM_EXGETSEL,
                Some(WPARAM(0)),
                Some(LPARAM(&mut orig_sel as *mut _ as isize)),
            );
        }

        // SAFETY: WM_SETREDRAW with FALSE suspends control redrawing during image insertion to avoid flicker.
        unsafe {
            let _ = SendMessageW(hwnd, WM_SETREDRAW, Some(WPARAM(0)), Some(LPARAM(0)));
        }

        // SAFETY: window_text reads the current control text from the UI thread.
        let text = unsafe { window_text(hwnd) };
        let clean_text = from_multiline_text(&text);

        for img in &sorted_images {
            let cp = utf16_units_for_byte_offset(&clean_text, img.offset) as i32;
            let sel = CHARRANGE {
                cpMin: cp,
                cpMax: cp,
            };
            // SAFETY: EM_EXSETSEL sets the insertion point at the character offset before streaming in the RTF image.
            unsafe {
                let _ = SendMessageW(
                    hwnd,
                    EM_EXSETSEL,
                    Some(WPARAM(0)),
                    Some(LPARAM(&sel as *const _ as isize)),
                );
            }

            if let Some(rtf_bytes) = format_image_rtf(img) {
                stream_in_rtf(hwnd, &rtf_bytes);
            }
        }

        // SAFETY: EM_EXSETSEL restores the user selection saved before image insertion.
        unsafe {
            let _ = SendMessageW(
                hwnd,
                EM_EXSETSEL,
                Some(WPARAM(0)),
                Some(LPARAM(&orig_sel as *const _ as isize)),
            );
        }

        // SAFETY: WM_SETREDRAW with TRUE re-enables control redrawing, and InvalidateRect schedules a full repaint.
        unsafe {
            let _ = SendMessageW(hwnd, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));
            let _ = InvalidateRect(Some(hwnd), None, true);
        }

        Ok(())
    }

    /// INPUT-001b: binds the shared completion list to the edit through the
    /// shell autocomplete object (`CLSID_AutoComplete`, `ACO_AUTOSUGGEST`
    /// over a [`CompletionEnumerator`]). An empty list turns completion off
    /// and releases the binding; other kinds report the shared table's typed
    /// refusal.
    fn set_text_completion_items(
        &mut self,
        widget_id: WidgetId,
        items: &[String],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::TextCompletion)?;
        let hwnd = widget.hwnd;

        if items.is_empty() {
            // Turning completion off drops the shell object (and its COM
            // reference) instead of binding an empty enumerator.
            self.completions.remove(&widget_id);
            return Ok(());
        }

        self.ensure_com()?;
        // The previous binding (if any) is replaced whole: the new object is
        // built first, so a failed rebind leaves the old one working.
        let state =
        // SAFETY: The edit HWND is live on the UI thread; text and UTF-16 buffers remain valid through synchronous control calls and selection offsets are clamped to current text length.
        unsafe { bind_completion(hwnd, items) }?;
        self.completions.insert(widget_id, state);
        Ok(())
    }

    fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::Monospace)?;
        let hwnd = widget.hwnd;
        if monospace {
            // SAFETY: The HWND is live; make_monospace_font creates an owned HFONT for Consolas.
            let font = unsafe { make_monospace_font(hwnd)? };
            if let Some(previous) = self.theme_fonts.insert(widget_id, font) {
                // SAFETY: The replaced GDI object was created by this backend and is deleted after replacement.
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(previous.0));
                }
            }
            // SAFETY: The HWND and font are live; apply_control_font sends WM_SETFONT and SetPropW stores it.
            unsafe {
                apply_control_font(hwnd, font);
                let _ = SetPropW(hwnd, w!("NATIVE_GUI_CONTROL_FONT"), Some(HANDLE(font.0)));
            }
        } else {
            self.apply_default_font(widget_id, hwnd)?;
        }
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::Checked)?;

        // SAFETY: The target HWND is live on the UI thread; synchronous BM_SETCHECK parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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
        widget.ensure_property(WidgetProperty::Value)?;

        let old_val = self.widget_values.insert(widget_id, value);
        match widget.kind {
            WidgetKind::ProgressBar =>
            // SAFETY: The target HWND is live on the UI thread; synchronous PBM_SETPOS parameters obey that control message's ABI and pointed-to inputs remain live through the call.
            unsafe {
                const PBM_SETPOS: u32 = 0x0402;
                SendMessageW(
                    widget.hwnd,
                    PBM_SETPOS,
                    Some(WPARAM(value.max(0) as usize)),
                    Some(LPARAM(0)),
                );
            },
            WidgetKind::Slider =>
            // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
            unsafe {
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

                // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
                unsafe {
                    SetWindowTextW(widget.hwnd, PCWSTR(value_w.as_ptr()))
                        .map_err(|e| GuiError::Backend(e.to_string()))?;
                }
                // Keep the stepper's position in sync so its arrows continue
                // from the programmatic value.
                if let Some(buddy) = self.spin_buddies.get(&widget_id).copied() {
                    // SAFETY: The target HWND is live on the UI thread; synchronous UDM_SETPOS32 parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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

        notify_win_event(EVENT_OBJECT_VALUECHANGE, widget.hwnd, OBJID_CLIENT.0, 0);
        uia_notify_value_changed(widget.hwnd, old_val, value);

        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::Range)?;

        self.widget_ranges.insert(widget_id, (min, max));
        match widget.kind {
            WidgetKind::Slider =>
            // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
            unsafe {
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
                    // SAFETY: The target HWND is live on the UI thread; synchronous UDM_SETRANGE32 parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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
        widget.ensure_property(WidgetProperty::Step)?;

        self.widget_steps.insert(widget_id, step);
        if widget.kind == WidgetKind::Slider {
            // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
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
        widget.ensure_property(WidgetProperty::SelectedIndex)?;

        self.widget_selected_indices.insert(widget_id, index);
        if widget.kind == WidgetKind::ListView && self.columned_list_views.contains(&widget_id) {
            // B-562: the report-mode control selects through item state.

            // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
            unsafe {
                list_view_select_index(widget.hwnd, index);
            }
        } else if matches!(widget.kind, WidgetKind::DataList | WidgetKind::ListView) {
            const LB_SETCURSEL: u32 = 0x0186;

            // SAFETY: The target HWND is live on the UI thread; synchronous LB_SETCURSEL parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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
            // SAFETY: The target HWND is live on the UI thread; synchronous CB_SETCURSEL parameters obey that control message's ABI and pointed-to inputs remain live through the call.
            unsafe {
                SendMessageW(
                    widget.hwnd,
                    CB_SETCURSEL,
                    Some(WPARAM(index)),
                    Some(LPARAM(0)),
                );
            }
        }
        if widget.kind == WidgetKind::Tabs {
            let tabs_hwnd = widget.hwnd;

            // SAFETY: The target HWND is live on the UI thread; synchronous TCM_SETCURSEL parameters obey that control message's ABI and pointed-to inputs remain live through the call.
            unsafe {
                SendMessageW(
                    tabs_hwnd,
                    TCM_SETCURSEL,
                    Some(WPARAM(index)),
                    Some(LPARAM(0)),
                );
            }
            // Keep page visibility and geometry in sync with the strip.
            self.apply_tab_selection(widget_id, index);
            let _ = self.layout_tab_pages(widget_id);
        }
        notify_win_event(
            EVENT_OBJECT_SELECTION,
            widget.hwnd,
            OBJID_CLIENT.0,
            (index + 1) as i32,
        );
        uia_notify_selection_changed(widget.hwnd);
        Ok(())
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::TabItems)?;
        let tabs_hwnd = widget.hwnd;
        self.tab_items.insert(widget_id, items.to_vec());

        // Existing strip items are relabelled in place; labels for pages
        // attached later are picked up by `register_tab_page`.

        // SAFETY: The live control HWND and model remain owned by the backend; item indexes are checked against current counts and UTF-16 buffers survive synchronous native insertion.
        unsafe {
            let count = SendMessageW(
                tabs_hwnd,
                TCM_GETITEMCOUNT,
                Some(WPARAM(0)),
                Some(LPARAM(0)),
            )
            .0;
            for index in 0..count.min(items.len() as isize) {
                let label = to_wide(&items[index as usize]);
                let mut item = TCITEMW {
                    mask: TCIF_TEXT,
                    pszText: PWSTR(label.as_ptr() as *mut u16),
                    cchTextMax: label.len() as i32,
                    ..Default::default()
                };
                let _ = SendMessageW(
                    tabs_hwnd,
                    TCM_SETITEMW,
                    Some(WPARAM(index as usize)),
                    Some(LPARAM(&mut item as *mut _ as isize)),
                );
            }
        }
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::SelectedIndices)?;

        if widget.kind == WidgetKind::ListView && self.columned_list_views.contains(&widget_id) {
            // B-562: multi-select drops `LVS_SINGLESEL` on the report view
            // (the list-box path toggles `LBS_MULTIPLESEL` instead).

            // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
            unsafe {
                let style = GetWindowLongW(widget.hwnd, GWL_STYLE) as u32;
                if style & LVS_SINGLESEL != 0 {
                    SetWindowLongPtrW(widget.hwnd, GWL_STYLE, (style & !LVS_SINGLESEL) as isize);
                }
                list_view_select_indices(widget.hwnd, indices);
            }
            let child_id = indices.first().map(|&i| (i + 1) as i32).unwrap_or(0);
            notify_win_event(
                EVENT_OBJECT_SELECTION,
                widget.hwnd,
                OBJID_CLIENT.0,
                child_id,
            );
            uia_notify_selection_changed(widget.hwnd);
            return Ok(());
        }

        // SAFETY: The target HWND is live on the UI thread; synchronous LB_SETSEL parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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
        let child_id = indices.first().map(|&i| (i + 1) as i32).unwrap_or(0);
        notify_win_event(
            EVENT_OBJECT_SELECTION,
            widget.hwnd,
            OBJID_CLIENT.0,
            child_id,
        );
        uia_notify_selection_changed(widget.hwnd);
        Ok(())
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::RowDrag)?;

        if source {
            self.row_drag_sources.insert(widget_id);
        } else {
            self.row_drag_sources.remove(&widget_id);
        }
        // The control subclass arms the drag from raw mouse input, so the
        // flag and the in-flight press state live as window properties
        // (FS-311/B-485).
        if let Some(hwnd) = self.widgets.get(&widget_id).map(|widget| widget.hwnd) {
            // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
            unsafe {
                if self.row_drag_sources.contains(&widget_id) {
                    let _ = SetPropW(hwnd, w!("NATIVE_GUI_DRAG_SOURCE"), Some(HANDLE(hwnd.0)));
                } else {
                    let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DRAG_SOURCE"));
                    let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DRAG_PRESS"));
                    let _ = RemovePropW(hwnd, w!("NATIVE_GUI_DRAG_ACTIVE"));
                }
            }
        }
        if target {
            self.row_drop_targets.insert(widget_id);
        } else {
            self.row_drop_targets.remove(&widget_id);
        }
        Ok(())
    }

    fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
        unsafe {
            DragAcceptFiles(widget.hwnd, enabled);
        }
        if enabled {
            self.file_drop_targets.insert(widget_id);
        } else {
            self.file_drop_targets.remove(&widget_id);
        }
        Ok(())
    }

    fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        self.widgets
            .get(&widget_id)
            .map(|widget| Self::leaf_size(self, widget))
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        // Pages hosted by a `Tabs` control are sized by `layout_tab_pages` to
        // the control's display area; a shared-layout size would shrink them
        // to their natural content size and let them sit on the strip
        // (B-862).
        if self.is_tab_page(widget_id) {
            return Ok(());
        }
        // Non-positive dimensions mean "no preference" (GTK parity: a zero
        // `set_size_request` is not a size). `Ui::compute_layout` emits `0x0`
        // for nodes taffy cannot measure, which must not collapse the native
        // window; those widgets fall back to automatic layout instead.
        if width <= 0 && height <= 0 {
            return Ok(());
        }
        let explicit_size = width > 0 && height > 0;
        let (applied_width, applied_height) = if explicit_size {
            if widget.kind == WidgetKind::Window {
                // Window sizes are content sizes (GTK parity): expand to the
                // frame the current window style requires so the client area
                // matches the requested size and taffy layouts computed for
                // it fit exactly (no clipped bottom/right edges).
                let mut rect = RECT {
                    left: 0,
                    top: 0,
                    right: width,
                    bottom: height,
                };

                // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
                unsafe {
                    let style = WINDOW_STYLE(GetWindowLongPtrW(widget.hwnd, GWL_STYLE) as u32);
                    let ex_style =
                        WINDOW_EX_STYLE(GetWindowLongPtrW(widget.hwnd, GWL_EXSTYLE) as u32);
                    let has_menu = !GetMenu(widget.hwnd).0.is_null();
                    let _ = AdjustWindowRectEx(&mut rect, style, has_menu, ex_style);
                }
                (rect.right - rect.left, rect.bottom - rect.top)
            } else {
                (width, height)
            }
        } else {
            let mut rect = RECT::default();
            let _ =
            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe { GetWindowRect(widget.hwnd, &mut rect) };
            let current_width = (rect.right - rect.left).max(1);
            let current_height = (rect.bottom - rect.top).max(1);
            (
                if width > 0 { width } else { current_width },
                if height > 0 { height } else { current_height },
            )
        };

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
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

        if let Some(mut state) = self.label_states.get(&widget_id).cloned() {
            state.width = applied_width;
            let rendered = render_label_text(widget.hwnd, &state.text, state.width, state.wrap)?;
            let rendered_w = to_wide(&rendered);
            // SAFETY: The live label HWND and owned UTF-16 line buffer remain valid through the synchronous text update.
            unsafe {
                SetWindowTextW(widget.hwnd, PCWSTR(rendered_w.as_ptr()))
                    .map_err(|error| GuiError::Backend(error.to_string()))?;
            }
            self.label_states.insert(widget_id, state);
        }

        if explicit_size {
            self.explicit_sizes.insert(widget_id, (width, height));
        } else {
            self.explicit_sizes.remove(&widget_id);
        }
        self.reflow_from(widget_id)?;
        Ok(())
    }

    /// Records a layout size floor for a widget (B-883).
    ///
    /// The automatic [`Self::layout_plan`] honours an explicit `set_size` box
    /// and a non-zero `set_position` anchor, but a widget sized *only* with a
    /// minimum used to fall back to its natural size - on a window that is
    /// not a layout root (so the taffy pass never runs, B-877) that let a
    /// min-sized list cover its neighbours. The floor stored here is applied
    /// as `max(natural, minimum)` per axis, including through the cross-axis
    /// cap, the main-axis fit shrink, and the split-ratio clamp, so a
    /// min-sized widget never lays out smaller than its minimum.
    fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        // Pages hosted by a `Tabs` control are placed by `layout_tab_pages`;
        // a plan floor would be overwritten by that pass (B-862), so ignore
        // it here exactly like `set_size`.
        if self.is_tab_page(widget_id) {
            return Ok(());
        }
        if width == 0 && height == 0 {
            self.min_sizes.remove(&widget_id);
        } else {
            self.min_sizes
                .insert(widget_id, (width.max(0), height.max(0)));
        }
        self.reflow_from(widget_id)?;
        Ok(())
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::DataListItems)?;
        let hwnd = widget.hwnd;

        // B-568 (DX-009): patch against the applied list so a keyed apply that
        // only rewrites row cells never empties and refills the box (which
        // would drop its selection and scroll anchor); a length change is the
        // design's rebuild case.
        let previous = self.data_list_items.get(&widget_id).cloned();

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
        unsafe {
            patch_data_list_items(hwnd, previous.as_deref(), items);
        }
        self.data_list_items.insert(widget_id, items.to_vec());
        Ok(())
    }

    fn set_list_columns(&mut self, widget_id: WidgetId, columns: &[ColumnSpec]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ListViewColumns)?;

        self.list_view_columns.insert(widget_id, columns.to_vec());
        if columns.is_empty() {
            // An empty column list returns the widget to the shipped
            // single-column `LISTBOX` contract (B-528).
            if self.columned_list_views.contains(&widget_id) {
                return self.recreate_list_view_control(widget_id, false);
            }
            return Ok(());
        }

        if self.columned_list_views.contains(&widget_id) {
            let hwnd = self.widgets[&widget_id].hwnd;

            // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
            unsafe {
                apply_list_view_columns(hwnd, columns);
            }
            // The column count changed too: re-apply the stored rows so the
            // cell bands match the new columns (cells beyond it are ignored).
            if let Some(rows) = self.list_view_rows.get(&widget_id).cloned() {
                // SAFETY: The live control HWND and model remain owned by the backend; item indexes are checked against current counts and UTF-16 buffers survive synchronous native insertion.
                unsafe {
                    apply_list_view_rows(hwnd, &rows);
                }
            }
            Ok(())
        } else {
            self.recreate_list_view_control(widget_id, true)
        }
    }

    fn set_list_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ListViewRows)?;
        let hwnd = widget.hwnd;

        self.list_view_rows.insert(widget_id, rows.to_vec());
        if self.columned_list_views.contains(&widget_id) {
            // SAFETY: The live control HWND and model remain owned by the backend; item indexes are checked against current counts and UTF-16 buffers survive synchronous native insertion.
            unsafe {
                apply_list_view_rows(hwnd, rows);
            }
        }
        Ok(())
    }

    fn clear_selection(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ClearSelection)?;

        match widget.kind {
            WidgetKind::ListView if self.columned_list_views.contains(&widget_id) => {
                // B-562: the report view clears item state for every item.
                let hwnd = widget.hwnd;

                // SAFETY: The clear_selection helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
                unsafe {
                    mark_list_view_silent(hwnd, || list_view_clear_selection(hwnd));
                }
            }
            WidgetKind::DataList | WidgetKind::ListView | WidgetKind::TreeView => {
                const LB_SETSEL: u32 = 0x0185;
                const LB_SETCURSEL: u32 = 0x0186;
                let hwnd = widget.hwnd;

                // SAFETY: The target HWND is live on the UI thread; synchronous LB_SETCURSEL parameters obey that control message's ABI and pointed-to inputs remain live through the call.
                unsafe {
                    // B-568: `-1` drops a single-selection box's current row;
                    // `LB_SETSEL` clears the multi-select bits when the box
                    // carries `LBS_MULTIPLESEL` (a no-op otherwise).
                    SendMessageW(
                        hwnd,
                        LB_SETCURSEL,
                        Some(WPARAM(usize::MAX)),
                        Some(LPARAM(0)),
                    );
                    SendMessageW(hwnd, LB_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                }
            }
            WidgetKind::DataGrid => {
                let hwnd = widget.hwnd;

                // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
                unsafe {
                    let state = grid_state_or_create(hwnd)?;
                    (*state).selection.clear();
                    (*state).selection_gesture.reset(&(*state).selection);
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
                }
            }
            _ => return Err(GuiError::UnsupportedWidget("clear_selection")),
        }
        self.widget_selected_indices.remove(&widget_id);
        Ok(())
    }

    fn visible_anchor_index(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget.kind {
            WidgetKind::ListView if self.columned_list_views.contains(&widget_id) => {
                // B-562: the report view's topmost visible item.
                let hwnd = widget.hwnd;
                let count =
                // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
                unsafe {
                    SendMessageW(hwnd, LVM_GETITEMCOUNT, Some(WPARAM(0)), Some(LPARAM(0)))
                }
                .0;
                if count <= 0 {
                    return Ok(None);
                }
                let top =
                // SAFETY: The target HWND is live on the UI thread; synchronous LVM_GETTOPINDEX parameters obey that control message's ABI and pointed-to inputs remain live through the call.
                unsafe {
                    SendMessageW(hwnd, LVM_GETTOPINDEX, Some(WPARAM(0)), Some(LPARAM(0)))
                }
                .0;
                if top < 0 {
                    return Ok(None);
                }
                Ok(Some(top as usize))
            }
            WidgetKind::DataList | WidgetKind::ListView => {
                const LB_GETCOUNT: u32 = 0x018B;
                const LB_GETTOPINDEX: u32 = 0x018E;
                let hwnd = widget.hwnd;
                // B-568: the topmost visible row of a list box.
                let count =
                    // SAFETY: The target HWND is live on the UI thread; synchronous LB_GETCOUNT parameters obey that control message's ABI and pointed-to inputs remain live through the call.
                    unsafe { SendMessageW(hwnd, LB_GETCOUNT, Some(WPARAM(0)), Some(LPARAM(0))) }.0;
                if count <= 0 {
                    return Ok(None);
                }
                let top =
                    // SAFETY: The target HWND is live on the UI thread; synchronous LB_GETTOPINDEX parameters obey that control message's ABI and pointed-to inputs remain live through the call.
                    unsafe { SendMessageW(hwnd, LB_GETTOPINDEX, Some(WPARAM(0)), Some(LPARAM(0))) }
                        .0;
                if top < 0 {
                    return Ok(None);
                }
                Ok(Some(top as usize))
            }
            WidgetKind::DataGrid => {
                let hwnd = widget.hwnd;

                // SAFETY: The visible_anchor_index helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
                unsafe {
                    use windows::Win32::UI::WindowsAndMessaging::{
                        GetWindowLongPtrW, GWLP_USERDATA,
                    };
                    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
                    if ptr.is_null() {
                        return Ok(None);
                    }
                    let state = &*ptr;
                    let row_count = state.model.row_count();
                    if row_count == 0 {
                        return Ok(None);
                    }
                    // B-568: the row whose band contains the grid's vertical
                    // scroll offset (device pixels).
                    let offset = grid_scroll_offset(hwnd);
                    if offset <= 0 {
                        return Ok(Some(0));
                    }
                    let metrics = state.grid_metrics(data_grid_window_dpi(hwnd));
                    let tops = &metrics.row_tops;
                    let row = tops.partition_point(|top| *top <= offset).saturating_sub(1);
                    Ok(Some(row.min(row_count.saturating_sub(1))))
                }
            }
            _ => Ok(None),
        }
    }

    fn scroll_to_row(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget.kind {
            WidgetKind::ListView if self.columned_list_views.contains(&widget_id) => {
                // B-562: the report view scrolls through `LVM_SCROLL`.
                let hwnd = widget.hwnd;

                // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
                unsafe {
                    list_view_scroll_to_index(hwnd, index);
                }
                Ok(())
            }
            WidgetKind::DataList | WidgetKind::ListView => {
                const LB_SETTOPINDEX: u32 = 0x0197;

                // SAFETY: The target HWND is live on the UI thread; synchronous LB_SETTOPINDEX parameters obey that control message's ABI and pointed-to inputs remain live through the call.
                unsafe {
                    SendMessageW(
                        widget.hwnd,
                        LB_SETTOPINDEX,
                        Some(WPARAM(index)),
                        Some(LPARAM(0)),
                    );
                }
                Ok(())
            }
            WidgetKind::DataGrid => {
                let hwnd = widget.hwnd;

                // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
                unsafe {
                    use windows::Win32::UI::Controls::SetScrollInfo;
                    use windows::Win32::UI::WindowsAndMessaging::{
                        GetScrollInfo, SB_VERT, SCROLLINFO, SIF_ALL, SIF_POS,
                    };
                    let state = grid_state_or_create(hwnd)?;
                    // Scoped: the cached-metrics borrow must not span the
                    // scroll calls below, which can re-enter the window
                    // procedure (B-872).
                    let target = {
                        let metrics = (*state).grid_metrics(data_grid_window_dpi(hwnd));
                        let tops = &metrics.row_tops;
                        tops[index.min(tops.len() - 1)]
                    };
                    let mut si = SCROLLINFO {
                        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                        fMask: SIF_ALL,
                        ..Default::default()
                    };
                    let _ = GetScrollInfo(hwnd, SB_VERT, &mut si);
                    let max_pos = (si.nMax - si.nPage as i32 + 1).max(0);
                    si.fMask = SIF_POS;
                    si.nPos = target.clamp(si.nMin, max_pos);
                    SetScrollInfo(hwnd, SB_VERT, &si, true);
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
                }
                Ok(())
            }
            _ => Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned())),
        }
    }

    fn rows_end_visible(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        match widget.kind {
            WidgetKind::ListView if self.columned_list_views.contains(&widget_id) => {
                const LVM_GETITEMCOUNT: u32 = 0x1004;
                const LVM_GETITEMRECT: u32 = 0x100E;
                const LVIR_BOUNDS: i32 = 0;
                let hwnd = widget.hwnd;
                // SAFETY: The live report-view HWND is owned by this backend; the output RECT remains valid through the synchronous message call.
                unsafe {
                    let count =
                        SendMessageW(hwnd, LVM_GETITEMCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0;
                    if count <= 0 {
                        return Ok(false);
                    }
                    let mut row = RECT {
                        left: LVIR_BOUNDS,
                        ..Default::default()
                    };
                    let result = SendMessageW(
                        hwnd,
                        LVM_GETITEMRECT,
                        Some(WPARAM((count - 1) as usize)),
                        Some(LPARAM(&mut row as *mut RECT as isize)),
                    )
                    .0;
                    if result == 0 {
                        return Err(GuiError::Backend(
                            "LVM_GETITEMRECT failed while checking the last visible row".to_owned(),
                        ));
                    }
                    let mut client = RECT::default();
                    GetClientRect(hwnd, &mut client)
                        .map_err(|error| GuiError::Backend(error.to_string()))?;
                    Ok(row.bottom > client.top && row.top < client.bottom)
                }
            }
            WidgetKind::DataList | WidgetKind::ListView => {
                const LB_GETCOUNT: u32 = 0x018B;
                const LB_GETITEMRECT: u32 = 0x0198;
                let hwnd = widget.hwnd;
                // SAFETY: The list HWND is live on the UI thread; the output RECT remains valid through the synchronous message call.
                unsafe {
                    let count = SendMessageW(hwnd, LB_GETCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0;
                    if count <= 0 {
                        return Ok(false);
                    }
                    let mut row = RECT::default();
                    let result = SendMessageW(
                        hwnd,
                        LB_GETITEMRECT,
                        Some(WPARAM((count - 1) as usize)),
                        Some(LPARAM(&mut row as *mut RECT as isize)),
                    )
                    .0;
                    if result < 0 {
                        return Err(GuiError::Backend(
                            "LB_GETITEMRECT failed while checking the last visible row".to_owned(),
                        ));
                    }
                    let mut client = RECT::default();
                    GetClientRect(hwnd, &mut client)
                        .map_err(|error| GuiError::Backend(error.to_string()))?;
                    Ok(row.bottom > client.top && row.top < client.bottom)
                }
            }
            WidgetKind::DataGrid => {
                // SAFETY: grid_state_ptr retrieves backend-owned state for the live HWND.
                let row_count = unsafe {
                    let Some(state) = grid_state_ptr(widget.hwnd) else {
                        return Ok(false);
                    };
                    (*state).model.row_count()
                };
                if row_count == 0 {
                    return Ok(false);
                }
                // SAFETY: The grid HWND and its model are backend-owned; the helper clips the final row to the live client viewport.
                unsafe { Ok(grid_row_screen_rect(widget.hwnd, row_count - 1).is_some()) }
            }
            _ => Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned())),
        }
    }

    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: std::sync::Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::DataGridRows)?;
        let hwnd = widget.hwnd;

        // B-568 (DX-009): an unchanged apply is free; a changed one swaps the
        // owner-drawn grid's rows in the shared model - a pointer-level swap
        // with no native item list - and `set_data_grid_model` preserves the
        // selection, metric overrides and scroll position, so keyed applies
        // never reflow.
        if self
            .data_grid_rows
            .get(&widget_id)
            .is_some_and(|applied| applied.as_ref() == rows.as_ref())
        {
            return Ok(());
        }

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
        unsafe {
            set_data_grid_rows(hwnd, &rows).map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        // The painter draws from the window's `DataGridState`, so the legacy
        // rows setter must install the same model the create path uses — a
        // window-text update alone leaves the grid visually empty.
        self.set_data_grid_model(
            widget_id,
            Box::new(native_gui_core::widgets::SimpleDataGridModel {
                rows: rows.as_ref().clone(),
            }),
        )?;
        // Retain the manager's Arc as the last-applied matrix (one shared
        // allocation, B-870); the fast path above still compares contents.
        self.data_grid_rows.insert(widget_id, rows);
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn native_gui_core::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        self.widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?
            .ensure_property(WidgetProperty::DataGridModel)?;

        // B-568: a model installed through the virtual path resets the rows
        // baseline, so the next `set_data_grid_rows` re-applies in full.
        self.data_grid_rows.remove(&widget_id);

        let hwnd = self.widgets[&widget_id].hwnd;

        // SAFETY: The HWND property is removed before its Box pointer is reconstructed, so this backend-owned allocation is reclaimed exactly once.
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{
                GetWindowLongPtrW, SetWindowLongPtrW, GWLP_USERDATA,
            };
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            let (mut frozen_rows, mut frozen_cols) = (0, 0);
            let mut selection = std::collections::HashSet::new();
            let mut row_heights = std::collections::HashMap::new();
            let mut col_widths = std::collections::HashMap::new();
            if !ptr.is_null() {
                let old_state = Box::from_raw(ptr);
                frozen_rows = old_state.frozen_rows;
                frozen_cols = old_state.frozen_cols;
                selection = old_state.selection;
                row_heights = old_state.row_heights;
                col_widths = old_state.col_widths;
            }

            let state = Box::new(DataGridState {
                model,
                frozen_rows,
                frozen_cols,
                selection,
                selection_gesture: Default::default(),
                active_editor: None,
                row_heights,
                col_widths,
                // A model swap invalidates the metrics, so start with an empty
                // cache (B-872).
                metrics: RefCell::new(None),
                metrics_generation: Cell::new(0),
            });
            let thin_ptr = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, thin_ptr as isize);

            refresh_data_grid_scrollbars(hwnd, &*thin_ptr);

            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
        }

        Ok(())
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::DataGridRowHeight)?;
        let hwnd = widget.hwnd;

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
        unsafe {
            let state = grid_state_or_create(hwnd)?;
            if height > 0 {
                (*state).row_heights.insert(row, height);
            } else {
                (*state).row_heights.remove(&row);
            }
            // B-872: the effective metrics changed, so drop the cached copy
            // before the scroll ranges and paint read it back.
            (*state).invalidate_grid_metrics();
            refresh_data_grid_scrollbars(hwnd, &*state);
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
        }
        Ok(())
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::DataGridColWidth)?;
        let hwnd = widget.hwnd;

        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates are checked against model dimensions before native updates.
        unsafe {
            let state = grid_state_or_create(hwnd)?;
            if width > 0 {
                (*state).col_widths.insert(col, width);
            } else {
                (*state).col_widths.remove(&col);
            }
            // B-872: the effective metrics changed, so drop the cached copy
            // before the scroll ranges and paint read it back.
            (*state).invalidate_grid_metrics();
            refresh_data_grid_scrollbars(hwnd, &*state);
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
        }
        Ok(())
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        rows: usize,
        cols: usize,
    ) -> GuiResult<()> {
        self.widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?
            .ensure_property(WidgetProperty::DataGridFrozenPanes)?;
        let hwnd = self.widgets[&widget_id].hwnd;

        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates are checked against model dimensions before native updates.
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
        self.widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?
            .ensure_property(WidgetProperty::DataGridSelection)?;
        let hwnd = self.widgets[&widget_id].hwnd;

        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates are checked against model dimensions before native updates.
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA};
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            if !ptr.is_null() {
                let state = &mut *ptr;
                state.selection.clear();
                for &(r, c) in selection {
                    state.selection.insert((r, c));
                }
                state.selection_gesture.reset(&state.selection);
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
            }
        }
        Ok(())
    }

    fn set_tree_items(
        &mut self,
        widget_id: WidgetId,
        items: &[native_gui_core::TreeItem],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::TreeItems)?;

        let rows: Vec<String> = items.iter().flat_map(|item| item.indented_rows()).collect();
        let previous = self.data_list_items.get(&widget_id).cloned();

        // SAFETY: The live control HWND and model remain owned by the backend; item indexes are checked against current counts and UTF-16 buffers survive synchronous native insertion.
        unsafe {
            patch_data_list_items(widget.hwnd, previous.as_deref(), &rows);
        }
        self.data_list_items.insert(widget_id, rows);
        Ok(())
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        // Pages hosted by a `Tabs` control are placed by `layout_tab_pages`
        // inside the control's display area, not by the shared layout; a
        // taffy-derived position would drag the page over the tab strip and
        // hide the headers (B-862).
        if self.is_tab_page(widget_id) {
            return Ok(());
        }

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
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
        let kind = widget.kind;

        self.widget_background_colors.insert(widget_id, color);

        // SAFETY: The live list/grid HWND receives a row index checked against item count before the synchronous scroll operation.
        unsafe {
            // Store the brush on the window so the shared `window_proc` can
            // answer WM_CTLCOLOR* without any backend state.
            attach_background_brush(hwnd, color)?;
            if kind == WidgetKind::RichText {
                let bg_cr = colorref(color);
                let _ = SendMessageW(
                    hwnd,
                    EM_SETBKGNDCOLOR,
                    Some(WPARAM(0)),
                    Some(LPARAM(bg_cr.0 as isize)),
                );
            }
            if kind == WidgetKind::Button {
                // Themed push buttons ignore `WM_CTLCOLORBTN`; flip them to
                // owner-draw so the face paints the attached brush (B-360).
                enable_owner_draw_button(hwnd, kind);
                let _ = InvalidateRect(Some(hwnd), None, true);
            }
        }
        Ok(())
    }

    fn set_theme(&mut self, theme: &Theme) -> GuiResult<()> {
        self.theme = Some(theme.clone());

        // Restyle every existing widget; widgets created later inherit the
        // theme from `create_widget`.
        let widgets: Vec<(WidgetId, WidgetKind, HWND)> = self
            .widgets
            .iter()
            .map(|(widget_id, widget)| (*widget_id, widget.kind, widget.hwnd))
            .collect();
        for (widget_id, kind, hwnd) in widgets {
            self.apply_widget_theme(widget_id, kind, hwnd)?;
        }
        Ok(())
    }

    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let (kind, hwnd) = (widget.kind, widget.hwnd);

        match theme_override {
            ThemeOverride::Background(color) => self.set_background_color(widget_id, color)?,
            ThemeOverride::Foreground(color) => {
                if !theme_text_kind(kind) {
                    return Err(GuiError::UnsupportedWidget("set_theme_override"));
                }

                // SAFETY: The live control HWND owns the installed image/theme resource; replacement and teardown release backend-owned handles only after deselection and last use.
                unsafe {
                    attach_foreground_color(hwnd, color);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            ThemeOverride::FontSize(size) => {
                // The custom-painted grid follows theme typography too, so
                // its explicit size override is supported (B-500); every
                // other non-text kind keeps the typed refusal.
                if !theme_text_kind(kind) && kind != WidgetKind::DataGrid {
                    return Err(GuiError::UnsupportedWidget("set_theme_override"));
                }
                self.apply_widget_font(widget_id, hwnd, size)?;
            }
            // Windowed Win32 controls have no portable padding knob; report
            // the typed capability error instead of silently ignoring it.
            ThemeOverride::Padding(_) => {
                return Err(GuiError::UnsupportedCapability(
                    "theme override padding".to_owned(),
                ))
            }
        }
        self.theme_overrides
            .entry(widget_id)
            .or_default()
            .push(theme_override);
        Ok(())
    }

    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let (kind, hwnd) = (widget.kind, widget.hwnd);

        self.theme_overrides.remove(&widget_id);
        self.widget_background_colors.remove(&widget_id);
        if let Some(font) = self.theme_fonts.remove(&widget_id) {
            // SAFETY: The GDI object was created or acquired by this backend and is deleted only after deselection and last use.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(font.0));
            }
        }

        // SAFETY: The live HWND's NATIVE_GUI_FG_COLOR property is removed before its owned value is reclaimed, preventing stale reads or double release.
        unsafe {
            detach_background_brush(hwnd);
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_FG_COLOR"));
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_CONTROL_FONT"));
        }

        // Fall back to the active theme (or to the system message font) so
        // clearing an override never leaves the widget unstyled.
        self.apply_widget_theme(widget_id, kind, hwnd)?;
        Ok(())
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::AlertLevel)?;

        self.alert_levels.insert(widget_id, level);
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ImageSource)?;

        let hwnd = widget.hwnd;
        // Decode first: a failed decode must leave the previous asset intact.

        // SAFETY: The live control HWND owns the installed image/theme resource; replacement and teardown release backend-owned handles only after deselection and last use.
        unsafe {
            apply_image_source(hwnd, source)?;
        }
        self.image_sources.insert(widget_id, source.to_owned());
        Ok(())
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ImageFit)?;

        let hwnd = widget.hwnd;

        // SAFETY: The HWND owns DataGridState in GWLP_USERDATA; the row index and positive height are validated before updating the row-height map.
        unsafe {
            let _ = SetPropW(
                hwnd,
                w!("NATIVE_GUI_IMAGE_FIT"),
                Some(HANDLE(image_fit_code(fit) as usize as *mut _)),
            );
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
        Ok(())
    }

    fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::FileChooserMode)?;

        let hwnd = widget.hwnd;

        // SAFETY: The live HWND's NATIVE_GUI_FILE_CHOOSER_MODE property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
        unsafe {
            let _ = SetPropW(
                hwnd,
                w!("NATIVE_GUI_FILE_CHOOSER_MODE"),
                Some(HANDLE(file_chooser_mode_code(mode) as usize as *mut _)),
            );
        }
        Ok(())
    }

    fn set_icon(&mut self, widget_id: WidgetId, icon: Option<IconRole>) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ButtonIcon)?;
        let hwnd = widget.hwnd;

        // Resolve the raster before touching any handle so a failed build
        // leaves the previous icon attached and owned (B-539's creation-
        // failure mapping covers the constructor paths).
        let prepared = icon
            .map(|role| {
                let scale = (data_grid_window_dpi(hwnd) / 96).clamp(1, 4);
                let mode = self
                    .theme
                    .as_ref()
                    .map(|theme| theme.mode)
                    .unwrap_or(ThemeMode::Light);
                let raster =
                    native_gui_core::artprov::render_stock_icon(role, IconSize::Small, mode, scale);
                button_icon_list(&raster)
            })
            .transpose()?;

        let previous = self.button_icons.remove(&widget_id);
        let applied =
        // SAFETY: The HWND owns DataGridState in GWLP_USERDATA; the column index and positive width are validated before updating the width map.
        unsafe {
            match prepared {
                Some(list) => {
                    // `Button_SetImageList` draws the image *beside* the label
                    // on a standard themed push button. The plain
                    // `BM_SETIMAGE` route was measured on this host to hide
                    // the caption (the image only sticks with `BS_ICON`,
                    // which suppresses the text), so the v6 image-list API is
                    // the mapping that keeps the icon additive.
                    let mut image_list = BUTTON_IMAGELIST {
                        himl: list,
                        margin: RECT {
                            left: 2,
                            top: 0,
                            right: 2,
                            bottom: 0,
                        },
                        uAlign: BUTTON_IMAGELIST_ALIGN_LEFT,
                    };
                    let answer = SendMessageW(
                        hwnd,
                        BCM_SETIMAGELIST,
                        Some(WPARAM(0)),
                        Some(LPARAM(&mut image_list as *mut BUTTON_IMAGELIST as isize)),
                    );
                    if answer.0 == 0 {
                        // Without a ComCtl32 v6 activation context the
                        // control cannot draw an image list; refuse with the
                        // typed capability error instead of dropping the art
                        // (the previous icon, if any, stays attached).
                        destroy_image_list(Some(list));
                        false
                    } else {
                        self.button_icons.insert(widget_id, list);
                        true
                    }
                }
                None => {
                    // An empty list detaches the image; the caption stays.
                    let mut image_list = BUTTON_IMAGELIST::default();
                    let _ = SendMessageW(
                        hwnd,
                        BCM_SETIMAGELIST,
                        Some(WPARAM(0)),
                        Some(LPARAM(&mut image_list as *mut BUTTON_IMAGELIST as isize)),
                    );
                    true
                }
            }
        };

        // SAFETY: The live control HWND owns the installed image/theme resource; replacement and teardown release backend-owned handles only after deselection and last use.
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
        match applied {
            true => {
                // The control no longer references the previous list once the
                // new image (or none) has been applied.
                if let Some(previous) = previous {
                    destroy_image_list(Some(previous));
                }
                Ok(())
            }
            false => {
                // Restore ownership of the still-attached previous list.
                if let Some(previous) = previous {
                    self.button_icons.insert(widget_id, previous);
                }
                Err(GuiError::UnsupportedCapability("button_icons".to_owned()))
            }
        }
    }

    fn set_calendar_selected_dates(
        &mut self,
        widget_id: WidgetId,
        dates: &[CalendarDate],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CalendarDates)?;
        if dates.is_empty() {
            return Err(GuiError::UnsupportedCapability(
                "calendar_empty_selection".to_owned(),
            ));
        }
        if dates.len() > 1 {
            return Err(GuiError::UnsupportedCapability(
                "calendar_multiple_selection".to_owned(),
            ));
        }
        let date = dates[0];
        apply_calendar_date(widget.hwnd, date)?;
        self.calendar_visible_months
            .insert(widget_id, (date.year, date.month));
        Ok(())
    }

    fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        min_date: Option<CalendarDate>,
        max_date: Option<CalendarDate>,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CalendarBounds)?;
        apply_calendar_bounds(widget.hwnd, min_date, max_date)
    }

    fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CalendarFirstDayOfWeek)?;
        apply_calendar_first_day_of_week(widget.hwnd, first_day)
    }

    fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: CalendarSelectionMode,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CalendarSelectionMode)?;
        if mode == CalendarSelectionMode::Single {
            Ok(())
        } else {
            Err(GuiError::UnsupportedCapability(
                "calendar_selection_mode".to_owned(),
            ))
        }
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::DateValue)?;

        let picker_hwnd = widget.hwnd;
        apply_iso_date(picker_hwnd, iso_date)?;
        self.date_values.insert(widget_id, iso_date.to_owned());
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::LinkUrl)?;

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
        widget.ensure_property(WidgetProperty::ContainerDirection)?;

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
        widget.ensure_property(WidgetProperty::ContainerScroll)?;

        Ok(())
    }

    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ContainerGap)?;

        self.container_gaps.insert(widget_id, gap.max(0));
        self.reflow_from(widget_id)?;

        Ok(())
    }

    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ContainerPadding)?;

        self.container_paddings.insert(widget_id, padding.max(0));
        self.reflow_from(widget_id)?;

        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::DrawDemoCube)?;

        self.demo_cube_widgets.insert(widget_id);

        // SAFETY: The target HWND is live and position values are scalar coordinates supplied by validated app geometry.
        unsafe {
            // Remember the cube as a window property so `WM_PAINT` replays
            // it; the immediate draw below is wiped by the next paint of the
            // canvas class background (B-457). The value is a presence marker
            // only (both checks test `GetPropW(..).0.is_null()`), so store the
            // real handle instead of a fabricated pointer (B-347 pattern).
            let _ = SetPropW(
                widget.hwnd,
                w!("NATIVE_GUI_DEMO_CUBE"),
                Some(HANDLE(widget.hwnd.0)),
            );
            draw_colored_cube_gdi(widget.hwnd).map_err(|e| GuiError::Backend(e.to_string()))?;
            let _ = InvalidateRect(Some(widget.hwnd), None, false);
        }
        Ok(())
    }

    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::NativeHandle)?;

        Ok((widget.hwnd.0 as usize, self.hinstance.0 as usize))
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        let Some(parent_widget) = self.widgets.get(&parent) else {
            return Err(GuiError::WidgetNotFound(parent.0));
        };
        let Some(child_widget) = self.widgets.get(&child) else {
            return Err(GuiError::WidgetNotFound(child.0));
        };

        let parent_is_tabs = parent_widget.kind == WidgetKind::Tabs;

        // SAFETY: The add_child helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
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
                // SAFETY: The add_child helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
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
        widget.ensure_property(WidgetProperty::CanvasScene)?;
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

        // SAFETY: The live HWND's NATIVE_GUI_CANVAS_SCENE property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            // The native window owns the painted scene through a property so
            // `window_proc` can replay it during `WM_PAINT`.
            let existing = GetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SCENE"));
            if !existing.0.is_null() {
                drop(Box::from_raw(existing.0 as *mut CanvasScene));
            }
            let boxed = Box::into_raw(Box::new(scene.clone()));
            let _ = SetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SCENE"), Some(HANDLE(boxed as *mut _)));
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
        Ok(())
    }

    fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &CanvasSurface,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CanvasSurface)?;
        let hwnd = widget.hwnd;
        self.canvas_surfaces.insert(widget_id, surface.clone());

        // SAFETY: The live HWND's NATIVE_GUI_CANVAS_SURFACE property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            // The native window owns the display bitmap through a property so
            // `window_proc` can blit it during `WM_PAINT`.
            let existing = GetPropW(hwnd, w!("NATIVE_GUI_CANVAS_SURFACE"));
            if !existing.0.is_null() {
                drop(Box::from_raw(existing.0 as *mut CanvasSurfaceProp));
            }
            let boxed = Box::into_raw(Box::new(CanvasSurfaceProp::new(surface)));
            let _ = SetPropW(
                hwnd,
                w!("NATIVE_GUI_CANVAS_SURFACE"),
                Some(HANDLE(boxed as *mut _)),
            );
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

        // SAFETY: The top-level HWND is live and its HICON remains owned by backend state until replacement or window teardown.
        unsafe {
            let _ = ShowWindow(widget.hwnd, SW_SHOW);
        }
        self.hidden_widgets.remove(&widget_id);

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
            // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
            unsafe {
                let _ = InvalidateRect(Some(buddy), None, true);
            }
        }

        let demo_widgets: Vec<WidgetId> = self.demo_cube_widgets.iter().copied().collect();
        for demo_id in demo_widgets {
            if let Some(native) = self.widgets.get(&demo_id) {
                // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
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

        // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
        unsafe {
            let _ = ShowWindow(widget.hwnd, SW_HIDE);
        }
        self.hidden_widgets.insert(widget_id);
        // Reflow so the freed slot is reclaimed (GALLERY-014, B-364).
        self.reflow_from(widget_id)?;

        // Keep overlay children aligned with the reflowed layout, mirroring
        // the `show` path.
        let tab_ids: Vec<WidgetId> = self.tab_pages.keys().copied().collect();
        for tabs_id in tab_ids {
            let _ = self.layout_tab_pages(tabs_id);
        }
        let buddies: Vec<HWND> = self.spin_buddies.values().copied().collect();
        for buddy in buddies {
            // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
            unsafe {
                let _ = InvalidateRect(Some(buddy), None, true);
            }
        }
        self.cancel_widget_timers(widget_id, true);
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let hwnd = match self.widgets.get(&widget_id) {
            Some(widget) => widget.hwnd,
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        };

        // Drop the per-widget keyboard state with the widget itself.
        self.ime_preedits.remove(&widget_id);
        self.pending_high_surrogates.remove(&widget_id);
        self.label_states.remove(&widget_id);
        self.rich_text_runs.remove(&widget_id);
        self.rich_text_images.remove(&widget_id);
        self.calendar_visible_months.remove(&widget_id);
        // INPUT-001b: the shell autocomplete object is referenced by the
        // control until it dies; disable it first so a dying edit cannot
        // drive it, then drop the binding to release the COM reference.
        if let Some(state) = self.completions.remove(&widget_id) {
            // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
            unsafe {
                let _ = state.auto_complete.Enable(false);
            }
        }
        if self.accelerator_consumed_char == Some(widget_id) {
            self.accelerator_consumed_char = None;
        }
        // Toolbar command blocks, recorded rows, and icon image lists die
        // with the control.
        if let Some(state) = self.toolbars.remove(&widget_id) {
            destroy_image_list(state.image_list);
        }
        // ARTPROV-UI-005 (B-586): a button's attached icon image list is
        // owned by the backend.
        if let Some(list) = self.button_icons.remove(&widget_id) {
            destroy_image_list(Some(list));
        }
        self.toolbar_commands
            .retain(|_, (owner, _)| *owner != widget_id);
        // Theme typography fonts are owned by the backend, not the control.
        if let Some(font) = self.theme_fonts.remove(&widget_id) {
            // SAFETY: The GDI object was created or acquired by this backend and is deleted only after deselection and last use.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(font.0));
            }
        }

        // SAFETY: The live HWND's NATIVE_GUI_BG_BRUSH property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            // The grid paint reads its UI font back through this prop
            // (B-500); drop it with the window so a stale handle can never
            // be selected.
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_CONTROL_FONT"));
            // Child controls do not run `window_proc`, so release their
            // background brush and clear the slot here before the window
            // dies (B-556, matching `detach_background_brush`).
            let prop = GetPropW(hwnd, w!("NATIVE_GUI_BG_BRUSH"));
            if !prop.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(prop.0));
                let _ = RemovePropW(hwnd, w!("NATIVE_GUI_BG_BRUSH"));
            }
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_BG_COLOR"));
            let _ = RemovePropW(hwnd, w!("NATIVE_GUI_FG_COLOR"));
            // Link statics own an underlined font created by
            // `apply_link_style`.
            let link_font = GetPropW(hwnd, w!("NATIVE_GUI_LINK_FONT"));
            if !link_font.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(link_font.0));
            }
            // Image statics own a decoded bitmap parked in a window prop.
            let asset_prop = GetPropW(hwnd, w!("NATIVE_GUI_IMAGE_ASSET"));
            if !asset_prop.0.is_null() {
                let asset = Box::from_raw(asset_prop.0 as *mut ImageAsset);
                let _ = DeleteObject(HGDIOBJ(asset.bitmap.0));
            }
            drop_uia_provider(hwnd);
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
            // Keep the page-label list index-aligned with the strip: item
            // texts shift down when `TCM_DELETEITEM` removes an item (B-349).
            if let Some(labels) = self.tab_items.get_mut(&tabs_id) {
                if position < labels.len() {
                    labels.remove(position);
                }
            }
            if let Some(tab_hwnd) = self.widgets.get(&tabs_id).map(|widget| widget.hwnd) {
                // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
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
                // SAFETY: The target HWND is live on the UI thread; synchronous TCM_SETCURSEL parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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
            self.tab_items.remove(&widget_id);
        }

        self.widgets.remove(&widget_id);
        self.widget_parents.remove(&widget_id);
        self.child_order.remove(&widget_id);
        for children in self.child_order.values_mut() {
            children.retain(|&id| id != widget_id);
        }
        self.hidden_widgets.remove(&widget_id);
        self.demo_cube_widgets.remove(&widget_id);
        self.canvas_scenes.remove(&widget_id);
        self.canvas_surfaces.remove(&widget_id);
        self.tooltips.remove(&widget_id);
        self.tooltip_controls.remove(&widget_id);
        self.link_urls.remove(&widget_id);
        self.link_texts.remove(&widget_id);
        if let Some(buddy) = self.spin_buddies.remove(&widget_id) {
            // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
            unsafe {
                let _ = DestroyWindow(buddy);
            }
        }
        self.cancel_widget_timers(widget_id, false);
        self.window_options.remove(&widget_id);
        self.transient_parents.remove(&widget_id);
        self.active_popups.remove(&widget_id);

        // Transient ownership cascade (B-1046): closing an owner window dismisses its transient popups
        let owned_popups: Vec<WidgetId> = self
            .transient_parents
            .iter()
            .filter_map(|(&popup, &owner)| if owner == widget_id { Some(popup) } else { None })
            .collect();
        for popup in owned_popups {
            self.active_popups.remove(&popup);
            self.transient_parents.remove(&popup);
            let _ = self.hide(popup);
            self.pending_events.push_back(UiEvent::PopupDismissed {
                widget_id: popup,
                reason: PopupDismissReason::OwnerClosed,
            });
        }
        Ok(())
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let old_enabled =
        // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
        unsafe {
            read_a11y_snapshot(widget.hwnd)
                .map(|s| s.state.enabled)
                .unwrap_or(true)
        };

        // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
        unsafe {
            let _ = EnableWindow(widget.hwnd, enabled);
            update_a11y_snapshot(widget.hwnd, widget.kind, |snapshot| {
                snapshot.state.enabled = enabled;
            });
        }
        if old_enabled != enabled {
            let old_var = variant_bool(old_enabled);
            let new_var = variant_bool(enabled);
            uia_notify_property_changed(widget.hwnd, UIA_IsEnabledPropertyId, old_var, new_var);
        }
        Ok(())
    }

    fn set_focus(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
        unsafe {
            // Hidden or disabled widgets cannot take keyboard focus; both
            // are reported instead of silently doing nothing.
            if !IsWindowVisible(widget.hwnd).as_bool() {
                return Err(GuiError::Backend("cannot focus a hidden widget".to_owned()));
            }
            if !IsWindowEnabled(widget.hwnd).as_bool() {
                return Err(GuiError::Backend(
                    "cannot focus a disabled widget".to_owned(),
                ));
            }
            // The focus transition itself arrives as a bridged
            // `WM_SETFOCUS`/`WM_KILLFOCUS` -> `UiEvent::FocusChanged`.
            SetFocus(Some(widget.hwnd))
                .map_err(|e| GuiError::Backend(format!("SetFocus failed: {e}")))?;
        }
        notify_win_event(EVENT_OBJECT_FOCUS, widget.hwnd, OBJID_CLIENT.0, 0);
        uia_notify_focus_changed(widget.hwnd);
        Ok(())
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; values are validated before the synchronous native control update and no borrowed caller buffer is retained.
        unsafe {
            // `WS_TABSTOP` is what native keyboard traversal reads; the
            // portable traversal lives in `Ui::focus_order`.
            let style = GetWindowLongW(widget.hwnd, GWL_STYLE) as u32;
            let updated = if focusable {
                style | WS_TABSTOP.0
            } else {
                style & !WS_TABSTOP.0
            };
            if updated != style {
                SetWindowLongW(widget.hwnd, GWL_STYLE, updated as i32);
            }
        }
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if widget.kind == WidgetKind::Image {
            // Owner-drawn statics ignore `BM_CLICK`; queue the same event a
            // real click produces (PG-101), mirroring the LinkLabel arm.
            self.pending_events
                .push_back(UiEvent::Clicked { widget_id });
            return Ok(());
        }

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

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            let _ = SendMessageW(widget.hwnd, BM_CLICK, Some(WPARAM(0)), Some(LPARAM(0)));
        }
        Ok(())
    }

    fn e2e_capability(
        &self,
        widget_id: WidgetId,
        operation: native_gui_core::Operation,
    ) -> GuiResult<native_gui_core::Capability> {
        use native_gui_core::{Capability, InputMode, Operation};
        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        Ok(
            if operation == Operation::Click && widget.kind == WidgetKind::Button {
                Capability::Supported {
                    mode: InputMode::SemanticNative,
                }
            } else {
                Capability::Unsupported {
                    reason: format!(
                        "{} has no Win32 E2E mapping for {:?}",
                        operation.name(),
                        widget.kind
                    ),
                }
            },
        )
    }

    fn e2e_click(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if widget.kind != WidgetKind::Button {
            return Err(GuiError::UnsupportedWidget("e2e.click"));
        }
        // SAFETY: The backend owns this live button HWND on the current UI thread; geometry/readiness calls and BM_CLICK use scalar, pointer-free payloads.
        unsafe {
            let mut bounds = RECT::default();
            GetClientRect(widget.hwnd, &mut bounds).map_err(|error| {
                GuiError::Backend(format!("e2e.click: GetClientRect failed: {error}"))
            })?;
            if !IsWindowVisible(widget.hwnd).as_bool()
                || !IsWindowEnabled(widget.hwnd).as_bool()
                || bounds.right <= bounds.left
                || bounds.bottom <= bounds.top
            {
                return Err(GuiError::Backend(
                    "e2e.readiness: Win32 button is hidden, disabled, or unallocated".into(),
                ));
            }
            SendMessageW(widget.hwnd, BM_CLICK, Some(WPARAM(0)), Some(LPARAM(0)));
        }
        Ok(())
    }

    fn e2e_poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.poll_event()
    }

    fn theme_capabilities(&self) -> ThemeCapabilities {
        ThemeCapabilities::all()
    }

    fn system_theme_mode(&self) -> Option<ThemeMode> {
        read_apps_use_light_theme()
    }

    fn art_capabilities(&self) -> ArtCapabilities {
        // System icons exist in both DPI variants; they do not follow the
        // application theme, so `theme_aware` stays honest at `false`.
        ArtCapabilities::native(true, false)
    }

    fn display_capabilities(&self) -> native_gui_core::DisplayCapabilities {
        native_gui_core::DisplayCapabilities::all()
    }

    fn gpu_surface_capabilities(&self) -> native_gui_core::GpuSurfaceCapabilities {
        native_gui_core::GpuSurfaceCapabilities {
            vulkan_surface: true,
            metal_surface: false,
            directx_surface: true,
            raw_window_handle: false,
            diagnostic_placeholder: false,
            headless_emulation: false,
        }
    }

    fn displays(&self) -> GuiResult<Vec<native_gui_core::DisplayInfo>> {
        let mut displays: Vec<native_gui_core::DisplayInfo> = Vec::new();
        let ok =
        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe {
            EnumDisplayMonitors(
                None,
                None,
                Some(collect_display_info),
                LPARAM(&mut displays as *mut Vec<native_gui_core::DisplayInfo> as isize),
            )
        };
        if !ok.as_bool() {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        }
        // Deterministic order: primary first, then left-to-right, top-to-bottom.
        displays.sort_by_key(|display| {
            (
                !display.primary,
                display.bounds.x,
                display.bounds.y,
                display.id,
            )
        });
        Ok(displays)
    }

    /// EVENT-009 (B-526): the display scale of the monitor hosting the
    /// widget's window, as an effective-DPI-over-96 factor. Win32 pointer
    /// events carry physical pixels under Per-Monitor v2; `Ui` automatically
    /// divides by this scale factor during pointer event dispatch so handlers
    /// receive logical coordinates matching Taffy layout space. A missing
    /// widget (or a DPI read that fails) falls back to `1.0`, the identity.
    fn widget_scale_factor(&self, widget_id: WidgetId) -> f64 {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return 1.0;
        };
        let dpi =
        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(widget.hwnd) };
        if dpi > 0 {
            dpi as f64 / 96.0
        } else {
            1.0
        }
    }

    fn native_stock_icon(&self, role: IconRole, size: IconSize) -> GuiResult<StockIcon> {
        let Some(system_art) = win32_stock_icon(role) else {
            return Err(native_gui_core::artprov::unsupported_native_icon(
                role,
                size,
                "no Win32 system icon for this role",
            ));
        };
        let mode = self
            .theme
            .as_ref()
            .map(|theme| theme.mode)
            .unwrap_or(ThemeMode::Light);

        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            match system_art {
                Win32StockIcon::Shell(stock_id) => {
                    load_shell_stock_icon(stock_id, role, size, mode)
                }
                Win32StockIcon::Resource(resource_id) => {
                    load_native_stock_icon(resource_id, role, size, mode)
                }
            }
        }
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

        // SAFETY: The source range is a valid slice, destination capacity is checked before copying, and the source and destination do not overlap.
        unsafe {
            OpenClipboard(self.last_window_hwnd)
                .map_err(|e| GuiError::Backend(format!("OpenClipboard failed: {e}")))?;
            let result = (|| {
                EmptyClipboard()
                    .map_err(|e| GuiError::Backend(format!("EmptyClipboard failed: {e}")))?;
                let wide = to_wide(text);
                let global = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)
                    .map_err(|e| windows_error_from("GlobalAlloc", &e))?;
                let ptr = GlobalLock(global);
                if ptr.is_null() {
                    return Err(windows_error("GlobalLock", GetLastError().0));
                }
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr as *mut u16, wide.len());
                    let _ = GlobalUnlock(global);
                }
                SetClipboardData(CF_UNICODETEXT_FORMAT, Some(HANDLE(global.0)))
                    .map_err(|e| windows_error_from("SetClipboardData", &e))?;
                Ok(())
            })();
            let _ = CloseClipboard();
            result
        }
    }

    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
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
        let (hwnd, kind) = (widget.hwnd, widget.kind);
        let (old_var, new_var) =
        // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
        unsafe {
            let old_name = read_a11y_snapshot(hwnd).and_then(|s| s.name);
            let old_var = old_name.as_deref().map(variant_bstr).unwrap_or_default();
            update_a11y_snapshot(hwnd, kind, |snapshot| {
                snapshot.name = Some(name.to_owned());
            });
            let new_var = variant_bstr(name);
            (old_var, new_var)
        };
        uia_notify_property_changed(hwnd, UIA_NamePropertyId, old_var, new_var);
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
        let (hwnd, kind) = (widget.hwnd, widget.kind);
        let (old_var, new_var) =
        // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
        unsafe {
            let old_desc = read_a11y_snapshot(hwnd).and_then(|s| s.description);
            let old_var = old_desc.as_deref().map(variant_bstr).unwrap_or_default();
            update_a11y_snapshot(hwnd, kind, |snapshot| {
                snapshot.description = Some(description.to_owned());
            });
            let new_var = variant_bstr(description);
            (old_var, new_var)
        };
        uia_notify_property_changed(hwnd, UIA_HelpTextPropertyId, old_var, new_var);
        Ok(())
    }

    fn post_accessible_notification(
        &mut self,
        widget_id: WidgetId,
        notification: AccessibleNotification,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let hwnd = widget.hwnd;

        self.posted_accessible_notifications
            .push((widget_id, notification.clone()));

        match notification {
            AccessibleNotification::ValueChanged => {
                notify_win_event(EVENT_OBJECT_VALUECHANGE, hwnd, OBJID_CLIENT.0, 0);
                let current = self.widget_values.get(&widget_id).copied().unwrap_or(0);
                uia_notify_value_changed(hwnd, None, current);
            }
            AccessibleNotification::TextChanged => {
                notify_win_event(EVENT_OBJECT_VALUECHANGE, hwnd, OBJID_CLIENT.0, 0);
                // SAFETY: hwnd is a live window handle on the UI thread for reading current text.
                let text = unsafe { window_text(hwnd) };
                uia_notify_text_changed(hwnd, &text);
            }
            AccessibleNotification::FocusChanged => {
                notify_win_event(EVENT_OBJECT_FOCUS, hwnd, OBJID_CLIENT.0, 0);
                uia_notify_focus_changed(hwnd);
            }
            AccessibleNotification::Announcement(message) => {
                notify_win_event(EVENT_SYSTEM_ALERT, hwnd, OBJID_CLIENT.0, 0);
                uia_notify_announcement(hwnd, &message);
            }
        }
        Ok(())
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let hwnd = widget.hwnd;
        let wide = to_wide(text);

        // SAFETY: The target HWND is live on its owning UI thread; SetFocus consumes the handle and returns only the previous focus HWND.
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
                    let control = {
                        seed_creation_sentinel();
                        CreateWindowExW(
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
                        .map_err(|_| {
                            creation_failure("CreateWindowExW (tooltip)", GetLastError().0)
                        })?
                    };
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
        let _ =
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            PeekMessageW(
                &mut msg,
                Some(HWND(null_mut())),
                WM_USER_RANGE,
                WM_USER_RANGE,
                PM_NOREMOVE,
            )
        };
        let thread_id =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { GetCurrentThreadId() };
        Some(std::sync::Arc::new(move ||
        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostThreadMessageW(thread_id, WM_TASK_WAKE, WPARAM(0), LPARAM(0));
        }))
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        self.service_due_timers()?;
        if let Some(event) = self.pending_events.pop_front() {
            return Ok(event);
        }
        loop {
            // SAFETY: GetLastError reads the calling thread error slot immediately after the failed Win32 operation and takes no pointer arguments.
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
                if let Some(event) = self.pending_events.pop_front() {
                    return Ok(event);
                }
                // INPUT-001b: a popup this message closed resolves its
                // completion session before the next message is pumped.
                if let Some(event) = self.poll_completion_sessions() {
                    return Ok(event);
                }
                self.service_due_timers()?;
                if let Some(event) = self.pending_events.pop_front() {
                    return Ok(event);
                }
            }
        }
    }

    /// Creates a native notification-area icon (CAP-006, B-979).
    ///
    /// Refusals are typed: a host without a notification area (or with
    /// `NATIVE_GUI_DISABLE_SYSTEM_TRAY` set) returns
    /// [`GuiError::UnsupportedCapability`] for `"shell_notify_icon"`, exactly
    /// like the GTK backend's StatusNotifierItem gate.
    fn create_tray_icon(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        self.create_tray_icon_impl(spec)
    }

    fn destroy_tray_icon(&mut self, id: TrayIconId) -> GuiResult<()> {
        self.destroy_tray_icon_impl(id)
    }

    fn set_tray_icon_tooltip(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        self.set_tray_icon_tooltip_impl(id, tooltip)
    }

    fn set_tray_icon_menu(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        self.set_tray_icon_menu_impl(id, menu)
    }

    fn set_tray_icon_visible(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        self.set_tray_icon_visible_impl(id, visible)
    }

    fn set_tray_icon_icon(&mut self, id: TrayIconId, icon_bytes: Option<Vec<u8>>) -> GuiResult<()> {
        self.set_tray_icon_icon_impl(id, icon_bytes)
    }

    fn timer_capabilities(&self) -> TimerCapabilities {
        self.timer_capabilities_impl()
    }

    fn start_timer(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        self.start_timer_impl(timer, spec)
    }

    fn start_widget_timer(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        self.start_widget_timer_impl(timer, widget_id, spec, stop_policy)
    }

    fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        self.cancel_timer_impl(timer)
    }

    fn window_capabilities(&self) -> WindowCapabilities {
        self.window_capabilities()
    }

    fn set_window_options(
        &mut self,
        widget_id: WidgetId,
        options: &WindowOptions,
    ) -> GuiResult<()> {
        self.set_window_options(widget_id, options)
    }

    fn dismiss_popup(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.dismiss_popup(widget_id)
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.service_due_timers()?;
        // Queued responses (e.g. from modal confirm dialogs or timer events) come first.
        if let Some(event) = self.pending_events.pop_front() {
            return Ok(Some(event));
        }

        // SAFETY: hwnd is a live native window; its scalar DPI result is converted to the shared scale factor without retaining pointers.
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

            if let Some(event) = self.map_message_to_event(&msg) {
                return Ok(Some(event));
            }
            if let Some(event) = self.pending_events.pop_front() {
                return Ok(Some(event));
            }
            // INPUT-001b: a popup this message closed resolves its
            // completion session before the next message is pumped.
            Ok(self.poll_completion_sessions())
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

    // SAFETY: The apply_iso_date helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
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
    // SAFETY: The read_iso_date helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
    unsafe {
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
}

fn systemtime_from_calendar_date(date: CalendarDate) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: date.year as u16,
        wMonth: date.month as u16,
        wDayOfWeek: 0,
        wDay: date.day as u16,
        ..Default::default()
    }
}

fn calendar_date_from_systemtime(st: &SYSTEMTIME) -> Option<CalendarDate> {
    if st.wYear == 0 || st.wMonth == 0 || st.wDay == 0 {
        return None;
    }
    let date = CalendarDate::new(st.wYear as i32, st.wMonth as u32, st.wDay as u32);
    if date.is_valid() {
        Some(date)
    } else {
        None
    }
}

fn apply_calendar_date(calendar_hwnd: HWND, date: CalendarDate) -> GuiResult<()> {
    if !date.is_valid() {
        return Err(GuiError::Backend(format!(
            "Invalid calendar date: {}-{}-{}",
            date.year, date.month, date.day
        )));
    }
    let st = systemtime_from_calendar_date(date);
    // SAFETY: The target HWND is live on the UI thread; synchronous MCM_SETCURSEL parameters obey that control message's ABI and pointed-to inputs remain live through the call.
    let ret = unsafe {
        SendMessageW(
            calendar_hwnd,
            MCM_SETCURSEL,
            Some(WPARAM(0)),
            Some(LPARAM(&st as *const SYSTEMTIME as isize)),
        )
    };
    if ret.0 == 0 {
        return Err(GuiError::Backend("Failed to set calendar date".to_owned()));
    }
    Ok(())
}

unsafe fn read_calendar_date(calendar_hwnd: HWND) -> Option<CalendarDate> {
    let mut st = SYSTEMTIME::default();
    // SAFETY: The target HWND is live on the UI thread; synchronous MCM_GETCURSEL writes only to the initialized output structure supplied here, which remains live until return.
    let ret = unsafe {
        SendMessageW(
            calendar_hwnd,
            MCM_GETCURSEL,
            Some(WPARAM(0)),
            Some(LPARAM(&mut st as *mut SYSTEMTIME as isize)),
        )
    };
    if ret.0 != 0 {
        calendar_date_from_systemtime(&st)
    } else {
        None
    }
}

fn apply_calendar_bounds(
    calendar_hwnd: HWND,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> GuiResult<()> {
    if let (Some(min), Some(max)) = (min_date, max_date) {
        if min > max {
            return Err(GuiError::Backend(
                "Minimum calendar date must not exceed maximum date".to_owned(),
            ));
        }
    }
    let mut range = [SYSTEMTIME::default(), SYSTEMTIME::default()];
    let mut flags = 0u32;
    if let Some(min) = min_date {
        if !min.is_valid() {
            return Err(GuiError::Backend(format!(
                "Invalid minimum calendar date: {}-{}-{}",
                min.year, min.month, min.day
            )));
        }
        range[0] = systemtime_from_calendar_date(min);
        flags |= GDTR_MIN;
    }
    if let Some(max) = max_date {
        if !max.is_valid() {
            return Err(GuiError::Backend(format!(
                "Invalid maximum calendar date: {}-{}-{}",
                max.year, max.month, max.day
            )));
        }
        range[1] = systemtime_from_calendar_date(max);
        flags |= GDTR_MAX;
    }
    // SAFETY: The target HWND is live on the UI thread; synchronous MCM_SETRANGE parameters obey that control message's ABI and pointed-to inputs remain live through the call.
    let ret = unsafe {
        SendMessageW(
            calendar_hwnd,
            MCM_SETRANGE,
            Some(WPARAM(flags as usize)),
            Some(LPARAM(range.as_ptr() as isize)),
        )
    };
    if ret.0 == 0 && flags != 0 {
        return Err(GuiError::Backend(
            "Failed to set calendar bounds".to_owned(),
        ));
    }
    Ok(())
}

fn apply_calendar_first_day_of_week(
    calendar_hwnd: HWND,
    first_day: CalendarFirstDayOfWeek,
) -> GuiResult<()> {
    let day: isize = match first_day {
        CalendarFirstDayOfWeek::LocaleDefault => -1,
        CalendarFirstDayOfWeek::Monday => 0,
        CalendarFirstDayOfWeek::Sunday => 6,
    };
    // SAFETY: The target HWND is live on the UI thread; synchronous MCM_SETFIRSTDAYOFWEEK parameters obey that control message's ABI.
    unsafe {
        SendMessageW(
            calendar_hwnd,
            MCM_SETFIRSTDAYOFWEEK,
            Some(WPARAM(0)),
            Some(LPARAM(day)),
        );
    }
    Ok(())
}

/// Win32 system art for one role (CAP-004d / B-581).
enum Win32StockIcon {
    /// Modern shell stock icon resolved through `SHGetStockIconInfo`
    /// (Vista+): the shell owns folders, files, the trash, find, help, and
    /// settings, so those roles get real shell art in both DPI variants.
    Shell(SHSTOCKICONID),
    /// Classic resource icon loaded with `LoadImageW`; kept for the roles the
    /// shell id set has no rendition for (`Question`).
    Resource(u16),
}

/// System art for the roles Win32 genuinely ships an icon for (B-581).
///
/// The shell stock-icon table covers the modern severities plus the object and
/// action roles the shell owns (folder, file, delete, find, help, settings);
/// `Question` has no shell id and keeps the legacy `IDI_QUESTION` resource.
/// Document/action verbs (New/Open/Save/Undo, …) and the navigation arrows
/// have no system icon at all and return the typed capability error instead
/// of a fabricated glyph — the portable renderer covers them on every lane.
fn win32_stock_icon(role: IconRole) -> Option<Win32StockIcon> {
    match role {
        IconRole::Application => Some(Win32StockIcon::Shell(SIID_APPLICATION)),
        IconRole::Error => Some(Win32StockIcon::Shell(SIID_ERROR)),
        IconRole::Warning => Some(Win32StockIcon::Shell(SIID_WARNING)),
        IconRole::Information => Some(Win32StockIcon::Shell(SIID_INFO)),
        IconRole::Question => Some(Win32StockIcon::Resource(32514)), // IDI_QUESTION
        IconRole::Folder => Some(Win32StockIcon::Shell(SIID_FOLDER)),
        IconRole::File => Some(Win32StockIcon::Shell(SIID_DOCNOASSOC)),
        IconRole::Delete => Some(Win32StockIcon::Shell(SIID_DELETE)),
        IconRole::Search => Some(Win32StockIcon::Shell(SIID_FIND)),
        IconRole::Help => Some(Win32StockIcon::Shell(SIID_HELP)),
        IconRole::Preferences => Some(Win32StockIcon::Shell(SIID_SETTINGS)),
        _ => None,
    }
}

/// Loads a classic resource icon (`IDI_*`) at the requested DPI variant and
/// converts it into the shared RGBA raster (CAP-004d).
unsafe fn load_native_stock_icon(
    system_id: u16,
    role: IconRole,
    size: IconSize,
    mode: ThemeMode,
) -> GuiResult<StockIcon> {
    // SAFETY: The live HWND snapshot is cloned/replaced through its private property and the new accessible name is owned String data.
    unsafe {
        let extent = size.pixels() as i32;
        let handle = LoadImageW(
            None,
            PCWSTR(system_id as usize as *const u16),
            IMAGE_ICON,
            extent,
            extent,
            LR_SHARED,
        )
        .map_err(|e| GuiError::Backend(format!("LoadImageW failed: {e}")))?;
        if handle.0.is_null() {
            return Err(GuiError::Backend(
                "LoadImageW returned no system icon".to_owned(),
            ));
        }

        let (width, height, pixels) = icon_to_rgba(HICON(handle.0), size.pixels())?;
        Ok(StockIcon {
            role,
            size,
            mode,
            // The native raster serves the requested variant directly; it carries
            // no additional density.
            scale: 1,
            source: IconSource::Native,
            width,
            height,
            pixels,
        })
    }
}

/// Loads a shell stock icon at the requested DPI variant and converts it into
/// the shared RGBA raster (B-581).
///
/// `SHGSI_ICON` hands the caller an `HICON` it owns, so the handle is
/// destroyed after the pixels are copied out; the small/large shell metrics
/// select the `IconSize` variant, and `icon_to_rgba` resamples when the
/// system metric differs from the requested edge.
unsafe fn load_shell_stock_icon(
    stock_id: SHSTOCKICONID,
    role: IconRole,
    size: IconSize,
    mode: ThemeMode,
) -> GuiResult<StockIcon> {
    // SAFETY: Bitmap/DC/image handles remain live for this GDI operation; dimensions bound pixel storage and each acquired or selected object is restored/released on the matching path.
    unsafe {
        let mut info = SHSTOCKICONINFO {
            cbSize: size_of::<SHSTOCKICONINFO>() as u32,
            ..Default::default()
        };
        let variant = match size {
            IconSize::Small => SHGSI_SMALLICON,
            IconSize::Large => SHGSI_LARGEICON,
        };
        SHGetStockIconInfo(stock_id, SHGSI_ICON | variant, &mut info)
            .map_err(|error| GuiError::Backend(format!("SHGetStockIconInfo failed: {error}")))?;
        if info.hIcon.0.is_null() {
            return Err(GuiError::Backend(
                "SHGetStockIconInfo returned no icon".to_owned(),
            ));
        }

        let raster = icon_to_rgba(info.hIcon, size.pixels());
        let _ = DestroyIcon(info.hIcon);
        let (width, height, pixels) = raster?;
        Ok(StockIcon {
            role,
            size,
            mode,
            scale: 1,
            source: IconSource::Native,
            width,
            height,
            pixels,
        })
    }
}

/// Converts an `HICON` into straight-alpha RGBA at the requested edge size.
pub(crate) unsafe fn icon_to_rgba(hicon: HICON, requested: u32) -> GuiResult<(u32, u32, Vec<u8>)> {
    // SAFETY: Bitmap/DC/image handles remain live for this GDI operation; dimensions bound pixel storage and each acquired or selected object is restored/released on the matching path.
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(hicon, &mut info)
            .map_err(|e| GuiError::Backend(format!("GetIconInfo failed: {e}")))?;

        let result = compose_icon_bitmaps(info.hbmColor, info.hbmMask, requested);

        // GetIconInfo hands over freshly created bitmaps that the caller owns.
        if !info.hbmColor.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        }
        if !info.hbmMask.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        }
        result
    }
}

/// Composes the color/mask bitmaps of an icon into RGBA.
///
/// Icons with a real alpha channel keep it; legacy icons (all-zero alpha) use
/// the AND mask for transparency, which is what `LoadImageW` returns for the
/// classic system icons.
unsafe fn compose_icon_bitmaps(
    color: HBITMAP,
    mask: HBITMAP,
    requested: u32,
) -> GuiResult<(u32, u32, Vec<u8>)> {
    // SAFETY: The captured UI-thread queue is initialized and the closure posts only a scalar wake message, never a pointer to temporary storage.
    unsafe {
        if color.0.is_null() {
            return Err(GuiError::Backend("icon has no color bitmap".to_owned()));
        }

        let mut bitmap = BITMAP::default();
        if GetObjectW(
            HGDIOBJ(color.0),
            size_of::<BITMAP>() as i32,
            Some(&mut bitmap as *mut BITMAP as *mut core::ffi::c_void),
        ) == 0
        {
            return Err(GuiError::Backend(
                "GetObjectW failed for the icon bitmap".to_owned(),
            ));
        }
        let source_width = bitmap.bmWidth.max(0) as u32;
        let source_height = bitmap.bmHeight.max(0) as u32;
        if source_width == 0 || source_height == 0 {
            return Err(GuiError::Backend("icon bitmap has no pixels".to_owned()));
        }

        let color_pixels = read_icon_bitmap_bgra(color, source_width, source_height)?;
        let mask_pixels = if mask.0.is_null() {
            None
        } else {
            read_icon_bitmap_bgra(mask, source_width, source_height).ok()
        };
        let has_alpha = color_pixels.chunks_exact(4).any(|px| px[3] != 0);

        let mut rgba = vec![0u8; (source_width * source_height * 4) as usize];
        for (index, chunk) in color_pixels.chunks_exact(4).enumerate() {
            let (b, g, r, alpha) = (chunk[0], chunk[1], chunk[2], chunk[3]);
            let alpha = if has_alpha {
                alpha
            } else {
                let masked_out = mask_pixels
                    .as_ref()
                    .and_then(|mask| mask.get(index * 4..index * 4 + 3))
                    .map(|px| px == [0, 0, 0])
                    .unwrap_or(false);
                if masked_out {
                    0
                } else {
                    255
                }
            };
            rgba[index * 4] = r;
            rgba[index * 4 + 1] = g;
            rgba[index * 4 + 2] = b;
            rgba[index * 4 + 3] = alpha;
        }

        if source_width == requested && source_height == requested {
            Ok((source_width, source_height, rgba))
        } else {
            native_gui_core::artprov::resample_rgba(
                &rgba,
                source_width,
                source_height,
                requested.max(1),
                requested.max(1),
            )
        }
    }
}

/// Reads a device-dependent bitmap as top-down BGRA quads via `GetDIBits`.
unsafe fn read_icon_bitmap_bgra(bitmap: HBITMAP, width: u32, height: u32) -> GuiResult<Vec<u8>> {
    // SAFETY: The backend owns the UI thread and HWND map while polling; MSG data is copied into UiEvent before native storage is reused.
    unsafe {
        let hdc = {
            seed_creation_sentinel();
            GetDC(None)
        };
        if hdc.0.is_null() {
            return Err(creation_failure("GetDC (icon decoding)", GetLastError().0));
        }

        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: height as i32,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buffer = vec![0u8; (width * height * 4) as usize];
        let lines = GetDIBits(
            hdc,
            bitmap,
            0,
            height,
            Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
            &mut header,
            DIB_RGB_COLORS,
        );
        let _ = ReleaseDC(None, hdc);

        if lines == 0 {
            return Err(GuiError::Backend(
                "GetDIBits failed for the icon bitmap".to_owned(),
            ));
        }

        // `GetDIBits` returns bottom-up rows for positive heights; flip to
        // top-down so the raster follows the shared row-major contract.
        let row = (width * 4) as usize;
        let mut flipped = vec![0u8; buffer.len()];
        for y in 0..height as usize {
            let source = y * row;
            let target = (height as usize - 1 - y) * row;
            flipped[target..target + row].copy_from_slice(&buffer[source..source + row]);
        }
        Ok(flipped)
    }
}

/// Decoded raster owned by an image widget: the GDI bitmap plus the source
/// pixel dimensions, parked in an `NATIVE_GUI_IMAGE_ASSET` window property so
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
            let status =
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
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
    let status =
    // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
    unsafe { GdipCreateBitmapFromFile(PCWSTR(path_w.as_ptr()), &mut bitmap) };
    if status.0 != 0 || bitmap.is_null() {
        return Err(GuiError::Backend(format!(
            "cannot decode image '{path}' (GDI+ status {})",
            status.0
        )));
    }

    let mut width = 0u32;
    let mut height = 0u32;
    let mut hbitmap = HBITMAP(std::ptr::null_mut());
    let status =
    // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
    unsafe {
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
    // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
    unsafe {
        let asset = decode_image(path)?;

        let old = GetPropW(hwnd, w!("NATIVE_GUI_IMAGE_ASSET"));
        if !old.0.is_null() {
            let previous = Box::from_raw(old.0 as *mut ImageAsset);
            let _ = DeleteObject(HGDIOBJ(previous.bitmap.0));
        }
        let boxed = Box::into_raw(Box::new(asset));
        let _ = SetPropW(hwnd, w!("NATIVE_GUI_IMAGE_ASSET"), Some(HANDLE(boxed as *mut _)));
        let _ = InvalidateRect(Some(hwnd), None, true);
        Ok(())
    }
}

/// Encodes an `ImageFit` for the `NATIVE_GUI_IMAGE_FIT` window property.
fn image_fit_code(fit: ImageFit) -> u32 {
    match fit {
        ImageFit::Contain => 0,
        ImageFit::Cover => 1,
        ImageFit::Fill => 2,
        ImageFit::None => 3,
    }
}

/// Decodes an `NATIVE_GUI_IMAGE_FIT` window-property value (unknown -> `Contain`).
fn image_fit_from_code(code: usize) -> ImageFit {
    match code {
        1 => ImageFit::Cover,
        2 => ImageFit::Fill,
        3 => ImageFit::None,
        _ => ImageFit::Contain,
    }
}

/// Destination and source rectangles for one `ImageFit` mode, relative to the
/// item rectangle. Extracted from the paint path so the math is unit-testable
/// without a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ImageFitGeometry {
    dest_x: i32,
    dest_y: i32,
    dest_w: i32,
    dest_h: i32,
    src_x: i32,
    src_y: i32,
    src_w: i32,
    src_h: i32,
}

/// Computes the `ImageFit` destination and source rectangles (PG-102).
///
/// Returns `None` for degenerate rectangles, which is also when the paint
/// path has nothing to draw. All modes center their destination; `Cover`
/// center-crops the source, `None` stays at the image's natural size.
fn image_fit_geometry(
    width: i32,
    height: i32,
    image_width: i32,
    image_height: i32,
    fit: ImageFit,
) -> Option<ImageFitGeometry> {
    if width <= 0 || height <= 0 || image_width <= 0 || image_height <= 0 {
        return None;
    }

    let (dest_w, dest_h, src_x, src_y, src_w, src_h) = match fit {
        ImageFit::Contain => {
            let scale =
                (width as f64 / image_width as f64).min(height as f64 / image_height as f64);
            (
                ((image_width as f64 * scale).round() as i32).max(1),
                ((image_height as f64 * scale).round() as i32).max(1),
                0,
                0,
                image_width,
                image_height,
            )
        }
        ImageFit::Cover => {
            let scale =
                (width as f64 / image_width as f64).max(height as f64 / image_height as f64);
            let src_w = ((width as f64 / scale).round() as i32).clamp(1, image_width);
            let src_h = ((height as f64 / scale).round() as i32).clamp(1, image_height);
            (
                width,
                height,
                (image_width - src_w) / 2,
                (image_height - src_h) / 2,
                src_w,
                src_h,
            )
        }
        ImageFit::Fill => (width, height, 0, 0, image_width, image_height),
        ImageFit::None => (image_width, image_height, 0, 0, image_width, image_height),
    };

    Some(ImageFitGeometry {
        dest_x: (width - dest_w) / 2,
        dest_y: (height - dest_h) / 2,
        dest_w,
        dest_h,
        src_x,
        src_y,
        src_w,
        src_h,
    })
}

/// Paints an image static: clears the frame, then applies the widget's
/// `ImageFit` mode (PG-102) through `image_fit_geometry`.
unsafe fn paint_image_asset(hdc: HDC, item_hwnd: HWND, rect: &RECT) {
    // SAFETY: Bitmap/DC/image handles remain live for this GDI operation; dimensions bound pixel storage and each acquired or selected object is restored/released on the matching path.
    unsafe {
        let _ = FillRect(hdc, rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));

        let prop = GetPropW(item_hwnd, w!("NATIVE_GUI_IMAGE_ASSET"));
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
        let fit = image_fit_from_code(GetPropW(item_hwnd, w!("NATIVE_GUI_IMAGE_FIT")).0 as usize);
        if let Some(geometry) = image_fit_geometry(width, height, asset.width, asset.height, fit) {
            let _ = SetStretchBltMode(hdc, HALFTONE);
            let _ = StretchBlt(
                hdc,
                rect.left + geometry.dest_x,
                rect.top + geometry.dest_y,
                geometry.dest_w,
                geometry.dest_h,
                Some(memory),
                geometry.src_x,
                geometry.src_y,
                geometry.src_w,
                geometry.src_h,
                SRCCOPY,
            );
        }

        let _ = SelectObject(memory, previous);
        let _ = DeleteDC(memory);
    }
}

/// Bottom edge of a tab control's tab strip in client coordinates, used to
/// keep page content clear of the headers; falls back to a fixed inset while
/// the control has no measurable items yet.
unsafe fn tab_strip_inset(tab_hwnd: HWND) -> i32 {
    // SAFETY: The tab HWND is live and TCM_GETITEMRECT writes to initialized local RECT storage for this synchronous query.
    unsafe {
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
}

unsafe fn populate_combo_box(hwnd: HWND, spec: &WidgetSpec) {
    // SAFETY: The combo HWND is live; each UTF-16 item buffer remains allocated until the synchronous CB_ADDSTRING message returns.
    unsafe {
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
}

unsafe fn set_progress_bar_value(hwnd: HWND, spec: &WidgetSpec) {
    // SAFETY: The progress HWND is live and the value is clamped to its configured range before the synchronous progress-bar message.
    unsafe {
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
}

/// Packs two 16-bit limits into the `LONG` layout expected by the trackbar
/// range and up-down range messages.
fn makelong(low: i32, high: i32) -> isize {
    ((low & 0xFFFF) as isize) | (((high & 0xFFFF) as isize) << 16)
}

/// Creates the `msctls_updown32` stepper that belongs to a `SpinBox` edit:
/// right-aligned to its buddy, driving the buddy text with the current
/// position (`UDS_SETBUDDYINT`) and keeping arrow-key stepping enabled.
unsafe fn create_spin_buddy(
    edit: HWND,
    parent: HWND,
    hinstance: HINSTANCE,
) -> GuiResult<Option<HWND>> {
    // SAFETY: Both spin and buddy HWNDs are live child controls on the same UI thread when the native buddy relation is set.
    unsafe {
        seed_creation_sentinel();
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
        .map_err(|_| creation_failure("CreateWindowExW (up-down stepper)", GetLastError().0))?;
        if updown.0.is_null() {
            return Err(creation_failure("CreateWindowExW", GetLastError().0));
        }
        SendMessageW(
            updown,
            UDM_SETBUDDY,
            Some(WPARAM(edit.0 as usize)),
            Some(LPARAM(0)),
        );
        Ok(Some(updown))
    }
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
    // SAFETY: GDI+ startup state/token is owned by this backend, initialized once before image decoding, and released only after successful startup.
    unsafe {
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
}

/// B-568 (DX-009): applies a new item list with the smallest native work.
///
/// A row whose text is unchanged is left alone; a changed row is rewritten in
/// place (`LB_DELETESTRING` + `LB_INSERTSTRING` at the same index) so the
/// box's selection and scroll anchor survive an update. A length change (rows
/// inserted or removed) is the design's rebuild case - the shared keyed layer
/// restores selection and anchor afterwards - and so is a first apply with no
/// recorded baseline.
unsafe fn patch_data_list_items(hwnd: HWND, previous: Option<&[String]>, items: &[String]) {
    // SAFETY: The list HWND is live; item indexes derive from the current count and UTF-16 buffers remain allocated through each synchronous message.
    unsafe {
        const LB_DELETESTRING: u32 = 0x0182;
        const LB_GETTOPINDEX: u32 = 0x018E;
        const LB_INSERTSTRING: u32 = 0x0181;
        const LB_SETTOPINDEX: u32 = 0x0197;

        let Some(previous) = previous.filter(|previous| previous.len() == items.len()) else {
            set_data_list_items(hwnd, items);
            return;
        };
        // The box repositions itself around the current selection when its items
        // churn, so the top visible row is saved and restored: a text-only patch
        // must not move the user's place (B-568).
        let anchor = SendMessageW(hwnd, LB_GETTOPINDEX, Some(WPARAM(0)), Some(LPARAM(0))).0;
        let mut patched = false;
        for (index, (old, new)) in previous.iter().zip(items).enumerate() {
            if old == new {
                continue;
            }
            patched = true;
            SendMessageW(hwnd, LB_DELETESTRING, Some(WPARAM(index)), Some(LPARAM(0)));
            let value = to_wide(new);
            SendMessageW(
                hwnd,
                LB_INSERTSTRING,
                Some(WPARAM(index)),
                Some(LPARAM(value.as_ptr() as isize)),
            );
        }
        if patched && anchor >= 0 {
            SendMessageW(
                hwnd,
                LB_SETTOPINDEX,
                Some(WPARAM(anchor as usize)),
                Some(LPARAM(0)),
            );
        }
    }
}

/// Vertical scroll offset of an owner-drawn grid in device pixels (B-568).
unsafe fn grid_scroll_offset(hwnd: HWND) -> i32 {
    // SAFETY: The HWND identifies the live owner-drawn grid whose GWLP_USERDATA owns DataGridState; indexes are checked against model bounds before row/column access.
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{GetScrollPos, SB_VERT};
        GetScrollPos(hwnd, SB_VERT)
    }
}

unsafe fn set_data_grid_rows(hwnd: HWND, rows: &[Vec<String>]) -> windows::core::Result<()> {
    // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates are checked against model dimensions before native updates.
    unsafe {
        let text = serialize_data_grid_rows(rows);
        let text_w = to_wide(&text);
        SetWindowTextW(hwnd, PCWSTR(text_w.as_ptr()))
    }
}

unsafe fn draw_colored_cube_gdi(hwnd: HWND) -> windows::core::Result<()> {
    // SAFETY: Bitmap/DC/image handles remain live for this GDI operation; dimensions bound pixel storage and each acquired or selected object is restored/released on the matching path.
    unsafe {
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect)?;
        let hdc = GetDC(Some(hwnd));
        if hdc.0.is_null() {
            return Ok(());
        }
        paint_colored_cube(hdc, rect.right - rect.left, rect.bottom - rect.top);
        let _ = ReleaseDC(Some(hwnd), hdc);
        Ok(())
    }
}

/// Draws the built-in colored cube into `hdc` for a `width` x `height`
/// canvas: six painter-sorted polygon faces around the canvas centre.
/// Shared by the immediate `draw_demo_cube` call and the `WM_PAINT` replay.
unsafe fn paint_colored_cube(hdc: HDC, width: i32, height: i32) {
    // SAFETY: The HDC is borrowed for the active paint dispatch; selected GDI objects are restored before returning.
    unsafe {
        let width = width.max(1) as f64;
        let height = height.max(1) as f64;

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
    }
}

/// Packs a shared-model color into a GDI `COLORREF`.
fn colorref(color: Color) -> COLORREF {
    COLORREF((color.r as u32) | ((color.g as u32) << 8) | ((color.b as u32) << 16))
}

/// Win32 failure codes that mean "the OS ran out of the resource this call
/// needs" rather than "the caller asked for something invalid" (PERF-005a).
/// The per-process GDI object quota, the USER handle quota, the paged-pool
/// quota, and plain memory pressure all arrive as ordinary `GetLastError`
/// codes on the brush/font/DC/control-creation paths this backend owns, so
/// they are classified here instead of being reported as opaque failures.
const RESOURCE_EXHAUSTION_CODES: [(u32, &str); 6] = [
    (8, "ERROR_NOT_ENOUGH_MEMORY"),
    (14, "ERROR_OUTOFMEMORY"),
    (1450, "ERROR_NO_SYSTEM_RESOURCES"),
    (1454, "ERROR_PAGEFILE_QUOTA"),
    (1455, "ERROR_COMMITMENT_LIMIT"),
    (1816, "ERROR_NOT_ENOUGH_QUOTA"),
];

/// Sentinel parked in the thread's last-error slot before a creation call
/// (PERF-005a). No GDI or User32 call produces this value, so an unchanged
/// slot proves the call reported nothing at all.
const CREATION_ERROR_SENTINEL: u32 = 0xE11D;

/// Symbolic name of `code` when it names a resource-exhaustion condition.
fn exhaustion_name(code: u32) -> Option<&'static str> {
    RESOURCE_EXHAUSTION_CODES
        .iter()
        .find(|(value, _)| *value == code)
        .map(|(_, name)| *name)
}

/// Parks [`CREATION_ERROR_SENTINEL`] in the last-error slot so the next
/// creation call can be classified even when it reports nothing (PERF-005a).
unsafe fn seed_creation_sentinel() {
    // SAFETY: SetLastError(0) resets only the calling thread error slot immediately before a creation API.
    unsafe {
        SetLastError(WIN32_ERROR(CREATION_ERROR_SENTINEL));
    }
}

/// Builds the typed error for a failed Win32 call that reports through
/// `GetLastError` (class registration, menus, clipboard, memory): a
/// resource-exhaustion code is classified with a stable `OS resources
/// exhausted` marker, every other code keeps its number so the failing call
/// is still diagnosable. The shared `GuiError` enum is additive here
/// (`GuiError::Backend`), so no error variant is invented for the lane.
fn windows_error(context: &'static str, code: u32) -> GuiError {
    match exhaustion_name(code) {
        Some(_) => GuiError::ResourceExhausted {
            operation: context,
            code: Some(code),
        },
        None if code == 0 => {
            GuiError::Backend(format!("{context} failed: no Win32 error code reported"))
        }
        None => GuiError::Backend(format!("{context} failed: Win32 error {code}")),
    }
}

/// Classifies a failed object-creation call (brush, font, pen, DC, bitmap,
/// image list, control window).
///
/// Creation calls are where the process's GDI and USER handle quotas actually
/// bite, and they do not report why they failed: measured on this host with
/// the GDI quota at its 10,000-object default, `CreateSolidBrush`, `GetDC`,
/// `CreateFontIndirectW`, and `CreatePen` all returned null and left the
/// last-error slot untouched - so a caller that only reads `GetLastError`
/// sees either nothing or a stale unrelated code. Every creation site
/// therefore parks [`CREATION_ERROR_SENTINEL`] in the slot first: an
/// untouched slot is the handle-quota signature and is reported as resource
/// exhaustion with the live GDI object count as evidence, while a code the
/// call did report is classified like any other failure.
fn creation_failure(context: &'static str, code: u32) -> GuiError {
    if code == CREATION_ERROR_SENTINEL || code == 0 {
        return GuiError::ResourceExhausted {
            operation: context,
            code: None,
        };
    }
    windows_error(context, code)
}

/// [`windows_error`] for a failure reported as a `windows`-crate `Error`:
/// the crate encodes the failing code through `HRESULT_FROM_WIN32`, so the
/// original Win32 code is recovered from the low 16 bits when the facility
/// matches and the error is classified like a raw `GetLastError` code.
fn windows_error_from(context: &'static str, error: &windows::core::Error) -> GuiError {
    let hresult = error.code().0 as u32;
    if hresult >> 16 == 0x8007 {
        windows_error(context, hresult & 0xFFFF)
    } else {
        GuiError::Backend(format!("{context} failed: {error}"))
    }
}

/// Reads the Windows "app mode" light/dark preference (CAP-004c):
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` →
/// `AppsUseLightTheme` (DWORD, non-zero = light).
fn read_apps_use_light_theme() -> Option<bool> {
... [truncated for diff preview]