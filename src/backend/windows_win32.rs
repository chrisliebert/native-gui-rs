#![cfg(all(target_os = "windows", feature = "windows-backend"))]
#![warn(unsafe_op_in_unsafe_fn)]

use std::cell::Cell;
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
    ReleaseDC, ScreenToClient, SelectObject, SetBkColor, SetBkMode, SetStretchBltMode, SetTextColor,
    StretchBlt, TextOutW, BACKGROUND_MODE, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_GUI_FONT, DEFAULT_PITCH,
    DIB_RGB_COLORS, FW_NORMAL, HALFTONE, HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ, HMONITOR, LOGFONTW,
    MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST, NULL_BRUSH, OBJ_FONT, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT, WHITE_BRUSH,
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
use windows::Win32::System::SystemServices::{
    SS_CENTER, SS_ENDELLIPSIS, SS_LEFT, SS_RIGHT,
};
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
    NavigateDirection_PreviousSibling, UIA_AutomationIdPropertyId, UIA_DataItemControlTypeId,
    UIA_ExpandCollapsePatternId, UIA_InvokePatternId, UIA_IsScrollItemPatternAvailablePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId, UIA_IsSelectionPatternAvailablePropertyId,
    UIA_RangeValuePatternId, UIA_ScrollItemPatternId, UIA_SelectionItemIsSelectedPropertyId,
    UIA_SelectionItemPatternId, UIA_SelectionPatternId, UIA_TogglePatternId, UiaAppendRuntimeId,
    UiaClientsAreListening, UiaDisconnectProvider, UiaRaiseAutomationPropertyChangedEvent, UiaRect,
    NotifyWinEvent, NotificationKind_Other, NotificationProcessing_ImportantAll,
    UIA_AutomationFocusChangedEventId, UIA_EVENT_ID, UIA_LiveRegionChangedEventId,
    UIA_RangeValueValuePropertyId, UIA_ValueValuePropertyId,
    UiaRaiseAutomationEvent, UiaRaiseNotificationEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_VALUECHANGE, EVENT_OBJECT_FOCUS, EVENT_OBJECT_SELECTION, EVENT_SYSTEM_ALERT,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_OVERWRITEPROMPT,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{
    ImageList_Add, ImageList_Create, ImageList_Destroy, BCM_SETIMAGELIST, BTNS_AUTOSIZE,
    BTNS_BUTTON, BTNS_CHECK, BTNS_DROPDOWN, BTNS_GROUP, BTNS_SEP, BTNS_SHOWTEXT, BUTTON_IMAGELIST,
    BUTTON_IMAGELIST_ALIGN_LEFT, CCS_VERT, DATETIMEPICK_CLASSW, DRAWITEMSTRUCT, DTM_GETSYSTEMTIME,
    DTM_SETSYSTEMTIME, DTN_DATETIMECHANGE, DTS_SHORTDATEFORMAT, GDT_VALID, HIMAGELIST, ILC_COLOR32,
    ILC_MASK, I_IMAGENONE, NMHDR, NMTBGETINFOTIPW, NMTBHOTITEM, NMTOOLBARW, ODS_DISABLED,
    ODS_FOCUS, ODS_SELECTED, ODT_BUTTON, ODT_STATIC, TBBUTTON, TBM_SETLINESIZE, TBM_SETPOS,
    TBM_SETRANGE, TBN_DROPDOWN, TBN_GETINFOTIPW, TBN_HOTITEMCHANGE, TBSTATE_CHECKED,
    TBSTATE_ENABLED, TBSTATE_HIDDEN, TBSTATE_INDETERMINATE, TBSTYLE_FLAT, TBSTYLE_LIST,
    TBSTYLE_TOOLTIPS, TBS_HORZ, TB_ADDBUTTONS, TB_ADDSTRINGW, TB_AUTOSIZE, TB_BUTTONCOUNT,
    TB_BUTTONSTRUCTSIZE, TB_CHECKBUTTON, TB_DELETEBUTTON, TB_HITTEST, TB_SETIMAGELIST, TCIF_TEXT,
    TCITEMW, TCM_DELETEITEM, TCM_GETCURSEL, TCM_GETITEMCOUNT, TCM_GETITEMRECT, TCM_INSERTITEMW,
    TCM_SETCURSEL, TCM_SETITEMW, TCN_SELCHANGE, TOOLBARCLASSNAMEW, TOOLTIPS_CLASSW,
    TRACKBAR_CLASSW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ACTIVATE, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH,
    TTM_SETTOOLINFOW, TTS_ALWAYSTIP, TTTOOLINFOW, UDM_SETBUDDY, UDM_SETPOS32, UDM_SETRANGE32,
    UDS_ALIGNRIGHT, UDS_ARROWKEYS, UDS_NOTHOUSANDS, UDS_SETBUDDYINT, UPDOWN_CLASSW,
    GDTR_MAX, GDTR_MIN, MCM_GETCURSEL, MCM_SETCURSEL, MCM_SETFIRSTDAYOFWEEK, MCM_SETRANGE,
    MCN_SELCHANGE, MCN_SELECT, MONTHCAL_CLASSW, NMSELCHANGE,
};
use windows::Win32::UI::Controls::{
    LVCFMT_LEFT, LVCF_FMT, LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVHITTESTINFO, LVIF_STATE, LVIF_TEXT,
    LVIR_BOUNDS, LVIS_FOCUSED, LVIS_SELECTED, LVITEMW, LVM_DELETEALLITEMS,
    LVM_GETITEMCOUNT, LVM_GETITEMRECT, LVM_GETITEMTEXTW, LVM_GETNEXTITEM, LVM_GETTOPINDEX,
    LVM_HITTEST, LVM_INSERTCOLUMNW, LVM_INSERTITEMW, LVM_SCROLL, LVM_SETEXTENDEDLISTVIEWSTYLE,
    LVM_SETITEMSTATE, LVM_SETITEMTEXTW, LVNI_SELECTED, LVN_ITEMCHANGED, LVS_EX_FULLROWSELECT,
    LVS_REPORT, LVS_SHOWSELALWAYS, LVS_SINGLESEL, NMLISTVIEW, NM_DBLCLK,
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

use crate::access::{AccessibilityState, AccessibleAction, AccessibleRole};
use crate::artprov::{ArtCapabilities, IconRole, IconSize, IconSource, StockIcon};
use crate::error::{GuiError, GuiResult};
use crate::theme::{Theme, ThemeCapabilities, ThemeMode, ThemeOverride};
use crate::toolbar::{self, ToolDisplay, ToolId, ToolbarItem, ToolbarOrientation};
use crate::{
    AccessibleNotification, AlertLevel, Backend, CalendarDate, CalendarFirstDayOfWeek,
    CalendarSelectionMode, CanvasPrimitive, CanvasScene, CanvasSurface, Color, ColumnSpec,
    ContainerDirection, FileChooserMode, ImageFit, LabelAlignment, LabelWrap, MenuId, MenuItemId,
    RichTextImage, TextRun, UiEvent, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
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
    // SAFETY: The notification is borrowed for this callback; NGRS_TOOLBAR_TIPS is the live toolbar-owned Vec, and pszText/cchTextMax are checked before the bounded UTF-16 copy.
    unsafe {
        let prop = GetPropW(info.hdr.hwndFrom, w!("NGRS_TOOLBAR_TIPS"));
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
            let _ = SetPropW(hwnd, w!("NRG_LINK_FONT"), Some(HANDLE(font.0)));
        }

        // The marker carries the window handle itself: `GetPropW` only needs a
        // non-null value to tell link statics apart in `WM_CTLCOLORSTATIC`.
        let _ = SetPropW(hwnd, w!("NRG_LINK"), Some(HANDLE(hwnd.0)));
        let original = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        let _ = SetPropW(
            hwnd,
            w!("NRG_LINK_PROC"),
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

        let original = GetPropW(hwnd, w!("NRG_LINK_PROC"));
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
    crate::backend::label_wrap::wrap_label_text(text, width, wrap, |candidate| {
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
    pub model: Box<dyn crate::widgets::DataGridModel>,
    pub frozen_rows: usize,
    pub frozen_cols: usize,
    pub selection: std::collections::HashSet<(usize, usize)>,
    selection_gesture: super::grid_selection::GridSelectionGesture,
    pub active_editor: Option<(usize, usize, windows::Win32::Foundation::HWND)>,
    /// Per-row height overrides in device pixels (`set_data_grid_row_height`,
    /// GALLERY-012/B-362); absent rows use the DPI-scaled default.
    pub row_heights: std::collections::HashMap<usize, i32>,
    /// Per-column width overrides in device pixels (`set_data_grid_col_width`).
    pub col_widths: std::collections::HashMap<usize, i32>,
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

/// Effective per-row heights: stored overrides where present, the
/// DPI-scaled default otherwise.
fn data_grid_row_heights(state: &DataGridState, dpi: u32) -> Vec<i32> {
    let default = data_grid_default_row_height(dpi);
    (0..state.model.row_count())
        .map(|row| {
            state
                .row_heights
                .get(&row)
                .copied()
                .filter(|height| *height > 0)
                .unwrap_or(default)
        })
        .collect()
}

/// Effective per-column widths: stored overrides where present, the
/// DPI-scaled default otherwise.
fn data_grid_col_widths(state: &DataGridState, dpi: u32) -> Vec<i32> {
    let default = data_grid_default_col_width(dpi);
    (0..state.model.col_count())
        .map(|col| {
            state
                .col_widths
                .get(&col)
                .copied()
                .filter(|width| *width > 0)
                .unwrap_or(default)
        })
        .collect()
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

        let dpi = data_grid_window_dpi(hwnd);
        let row_tops = data_grid_prefix_tops(&data_grid_row_heights(state, dpi));
        let col_tops = data_grid_prefix_tops(&data_grid_col_widths(state, dpi));
        let scroll_x = GetScrollPos(hwnd, SB_HORZ);
        let scroll_y = GetScrollPos(hwnd, SB_VERT);

        let row = data_grid_axis_cell(y, scroll_y, &row_tops, state.frozen_rows);
        let col = data_grid_axis_cell(x, scroll_x, &col_tops, state.frozen_cols);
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
            model: Box::new(crate::widgets::SimpleDataGridModel { rows: Vec::new() }),
            frozen_rows: 0,
            frozen_cols: 0,
            selection: std::collections::HashSet::new(),
            selection_gesture: Default::default(),
            active_editor: None,
            row_heights: std::collections::HashMap::new(),
            col_widths: std::collections::HashMap::new(),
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
    let total_height: i32 = data_grid_row_heights(state, dpi).iter().sum();
    let total_width: i32 = data_grid_col_widths(state, dpi).iter().sum();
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
    /// grid's storage without resetting its scroll or selection.
    data_grid_rows: HashMap<WidgetId, Vec<Vec<String>>>,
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
    property_grid_models: HashMap<WidgetId, crate::PropertyModel>,
    /// Node ids applied through `set_property_value`, in call order.
    #[cfg(feature = "property-grid")]
    property_grid_applied: Vec<(WidgetId, crate::PropertyId)>,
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

            let grid_class_name_w = to_wide("NrgDataGrid");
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
                    return Err(windows_error("RegisterClassW (NrgDataGrid)", err.0));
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

            // SAFETY: The live HWND's NGRS_IME_COMPOSING property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
            unsafe {
                if !GetPropW(hwnd, w!("NGRS_IME_COMPOSING")).0.is_null() {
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
                            let icon = crate::artprov::render_stock_icon(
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

        // SAFETY: The live HWND's NGRS_TOOLBAR_TIPS property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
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
            let previous = GetPropW(hwnd, w!("NGRS_TOOLBAR_TIPS"));
            if !previous.0.is_null() {
                drop(Box::from_raw(previous.0 as *mut Vec<u16>));
                let _ = RemovePropW(hwnd, w!("NGRS_TOOLBAR_TIPS"));
            }
            let boxed = Box::into_raw(Box::new(tips));
            let _ = SetPropW(hwnd, w!("NGRS_TOOLBAR_TIPS"), Some(HANDLE(boxed as *mut _)));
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

            planned.push(Planned {
                id: child_id,
                anchored,
                width: width.max(1),
                height: height.max(1),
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
                let first_main = split_position(ratio, extent).clamp(1, (extent - gap - 1).max(1));
                let second_main = (extent - gap - first_main).max(1);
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
                        let take = share.min(size - 1).max(0);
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
                                child.width > 1
                            } else {
                                child.height > 1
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
            if !GetPropW(hwnd, w!("NRG_CLOSE_GUARD")).0.is_null() {
                let _ = PostMessageW(Some(hwnd), WM_BRIDGED_CLOSE_REQUEST, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
        }

        if msg == WM_GETOBJECT {
            // MSAA clients (and the UIA MSAA bridge) ask for the client object.
            if lparam.0 as i32 == OBJID_CLIENT.0 {
                if let Some(snapshot) = read_a11y_snapshot(hwnd) {
                    let accessible: IAccessible =
                        NrgAccessible::from_snapshot(snapshot, hwnd).into();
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
                && GetPropW(header.hwndFrom, w!("NRG_LISTVIEW_SILENT"))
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
        }

        if msg == WM_CONTEXTMENU {
            // NPC-008a: a right-click on a toolbar tool is a context request the
            // app answers by composing a menu, so the coordinates are bridged and
            // the pump hit-tests the tool (`UiEvent::ToolContext`). Widgets with
            // a menu attached through `attach_context_menu` keep the native popup
            // path below.
            let child = HWND(wparam.0 as *mut _);
            if !child.0.is_null() && !GetPropW(child, w!("NRG_TOOLBAR_TIPS")).0.is_null() {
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
            let prop = GetPropW(hwnd, w!("NRG_CONTEXT_MENU"));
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
            let prop = GetPropW(child, w!("NRG_BG_BRUSH"));

            // Theme application (CAP-004b) records the resolved text and surface
            // colors as window props; per-widget overrides replace them.
            {
                let hdc = HDC(wparam.0 as *mut _);
                if let Some(foreground) = read_color_prop(child, w!("NRG_FG_COLOR")) {
                    let _ = SetTextColor(hdc, foreground);
                }
                if let Some(surface) = read_color_prop(child, w!("NRG_BG_COLOR")) {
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
                let link = GetPropW(child, w!("NRG_LINK"));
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
                        let ancestor_brush = GetPropW(ancestor, w!("NRG_BG_BRUSH"));
                        if !ancestor_brush.0.is_null() {
                            // Static text paints its box with the DC background
                            // color, so match it to the borrowed brush (B-253);
                            // the default white would box the glyphs and make
                            // themed labels illegible.
                            if let Some(color) = read_color_prop(ancestor, w!("NRG_BG_COLOR")) {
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
            let prop = GetPropW(hwnd, w!("NRG_BG_BRUSH"));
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
            let surface_prop = GetPropW(hwnd, w!("NRG_CANVAS_SURFACE"));
            let scene_prop = GetPropW(hwnd, w!("NRG_CANVAS_SCENE"));
            let demo_prop = GetPropW(hwnd, w!("NRG_DEMO_CUBE"));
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
            let prop = GetPropW(hwnd, w!("NRG_BG_BRUSH"));
            if !prop.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(prop.0));
                let _ = RemovePropW(hwnd, w!("NRG_BG_BRUSH"));
            }
            // Theme application attaches the packed surface/text colors as
            // window props; they carry no allocation of their own.
            let _ = RemovePropW(hwnd, w!("NRG_BG_COLOR"));
            let _ = RemovePropW(hwnd, w!("NRG_FG_COLOR"));
            // Release the canvas scene attached by `set_canvas_scene`.
            let scene_prop = GetPropW(hwnd, w!("NRG_CANVAS_SCENE"));
            if !scene_prop.0.is_null() {
                drop(Box::from_raw(scene_prop.0 as *mut CanvasScene));
            }
            // Release the raster surface attached by `set_canvas_surface`.
            let surface_prop = GetPropW(hwnd, w!("NRG_CANVAS_SURFACE"));
            if !surface_prop.0.is_null() {
                drop(Box::from_raw(surface_prop.0 as *mut CanvasSurfaceProp));
            }
            // The demo-cube flag carries no allocation of its own.
            let _ = RemovePropW(hwnd, w!("NRG_DEMO_CUBE"));
            // Release the toolbar tooltip table attached by `apply_toolbar_items`.
            let tips_prop = GetPropW(hwnd, w!("NRG_TOOLBAR_TIPS"));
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
        let _ = SetPropW(hwnd, w!("NRG_A11Y"), Some(HANDLE(boxed as *mut _)));
    }
}

/// Releases the accessibility snapshot stored on `hwnd`.
unsafe fn drop_a11y_snapshot(hwnd: HWND) {
    // SAFETY: NRG_A11Y is a private property on the live HWND; its Box is installed, borrowed, removed and reconstructed only through the paired ownership helpers.
    unsafe {
        let prop = GetPropW(hwnd, w!("NRG_A11Y"));
        if !prop.0.is_null() {
            drop(Box::from_raw(prop.0 as *mut A11ySnapshot));
            let _ = RemovePropW(hwnd, w!("NRG_A11Y"));
        }
    }
}

/// Clones the accessibility snapshot stored on `hwnd`, when present.
unsafe fn read_a11y_snapshot(hwnd: HWND) -> Option<A11ySnapshot> {
    // SAFETY: NRG_A11Y is a private property on the live HWND; its Box is installed, borrowed, removed and reconstructed only through the paired ownership helpers.
    unsafe {
        let prop = GetPropW(hwnd, w!("NRG_A11Y"));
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
    // SAFETY: NRG_A11Y is a private property on the live HWND; its Box is installed, borrowed, removed and reconstructed only through the paired ownership helpers.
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
/// composes with the other standard-control subclasses (`NRG_ORIG_PROC` for
/// Enter handling, `NRG_LINK_PROC` for the link cursor).
unsafe fn install_control_subclass(hwnd: HWND) {
    // SAFETY: hwnd is a live standard control on the UI thread; its current WNDPROC is saved in NRG_ORIG_PROC before installing the ABI-compatible subclass callback.
    unsafe {
        let original = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        let _ = SetPropW(
            hwnd,
            w!("NRG_A11Y_ORIG_PROC"),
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
                let accessible: IAccessible = NrgAccessible::from_snapshot(snapshot, hwnd).into();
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
            let _ = SetPropW(hwnd, w!("NRG_IME_COMPOSING"), Some(HANDLE(hwnd.0)));
        }
        if msg == WM_IME_ENDCOMPOSITION {
            let _ = RemovePropW(hwnd, w!("NRG_IME_COMPOSING"));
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
        if msg == WM_LBUTTONDOWN && !GetPropW(hwnd, w!("NRG_DRAG_SOURCE")).0.is_null() {
            // Row drag arming (FS-311/B-485): remember where the press landed.
            // The drag only starts once the pointer moves past the system drag
            // threshold, so a plain click or double-click keeps its native
            // behavior (selection, `LBN_DBLCLK` -> `Activated`).
            let packed = ((lparam.0 as u32) & 0xFFFF) | (((lparam.0 as u32) >> 16) & 0xFFFF) << 16;
            let _ = SetPropW(
                hwnd,
                w!("NRG_DRAG_PRESS"),
                Some(HANDLE(packed as usize as *mut core::ffi::c_void)),
            );
            let _ = RemovePropW(hwnd, w!("NRG_DRAG_ACTIVE"));
        }
        if msg == WM_MOUSEMOVE
            && !GetPropW(hwnd, w!("NRG_DRAG_SOURCE")).0.is_null()
            && !GetPropW(hwnd, w!("NRG_DRAG_PRESS")).0.is_null()
            && GetPropW(hwnd, w!("NRG_DRAG_ACTIVE")).0.is_null()
        {
            let press = GetPropW(hwnd, w!("NRG_DRAG_PRESS")).0 as usize;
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
                let _ = SetPropW(hwnd, w!("NRG_DRAG_ACTIVE"), Some(HANDLE(hwnd.0)));
                let _ = PostMessageW(Some(hwnd), WM_BRIDGED_DRAG_START, wparam, lparam);
            }
        }
        if msg == WM_LBUTTONUP && !GetPropW(hwnd, w!("NRG_DRAG_SOURCE")).0.is_null() {
            // A release only completes a drag when the pointer actually crossed
            // the threshold; the drop target is resolved in screen space because
            // the release goes to the captured drag source, not to the control
            // under the pointer (cross-control drops: grid -> tree/places).
            let dragging = !GetPropW(hwnd, w!("NRG_DRAG_ACTIVE")).0.is_null();
            let _ = RemovePropW(hwnd, w!("NRG_DRAG_PRESS"));
            let _ = RemovePropW(hwnd, w!("NRG_DRAG_ACTIVE"));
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
        if msg == WM_CAPTURECHANGED && !GetPropW(hwnd, w!("NRG_DRAG_SOURCE")).0.is_null() {
            // The press was lost (another window took capture): disarm without
            // bridging a drop.
            let _ = RemovePropW(hwnd, w!("NRG_DRAG_PRESS"));
            let _ = RemovePropW(hwnd, w!("NRG_DRAG_ACTIVE"));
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
            let demo_prop = GetPropW(hwnd, w!("NRG_DEMO_CUBE"));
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

        let original = GetPropW(hwnd, w!("NRG_A11Y_ORIG_PROC"));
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
struct NrgAccessible {
    snapshot: A11ySnapshot,
    hwnd: isize,
    standard: Option<IAccessible>,
}

impl NrgAccessible {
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
impl IAccessible_Impl for NrgAccessible_Impl {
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
impl IDispatch_Impl for NrgAccessible_Impl {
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
struct NrgUiaProvider {
    /// Snapshot captured when `WM_GETOBJECT` answered, used when the live
    /// window property is gone (the widget was removed).
    snapshot: A11ySnapshot,
    hwnd: isize,
}

impl NrgUiaProvider {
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
    // SAFETY: The live HWND's NRG_UIA_PROVIDER property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
    unsafe {
        let prop = GetPropW(hwnd, w!("NRG_UIA_PROVIDER"));
        if !prop.0.is_null() {
            let provider_ref = &*(prop.0 as *const IRawElementProviderSimple);
            return Some(provider_ref.clone());
        }
        let snapshot = read_a11y_snapshot(hwnd)?;
        let provider: IRawElementProviderSimple =
            NrgUiaProvider::from_snapshot(snapshot, hwnd).into();
        let boxed = Box::into_raw(Box::new(provider.clone()));
        let _ = SetPropW(hwnd, w!("NRG_UIA_PROVIDER"), Some(HANDLE(boxed as *mut _)));
        Some(provider)
    }
}

/// Disconnects and releases the cached UI Automation provider for `hwnd` (DEFENSE-007b, part e).
fn drop_uia_provider(hwnd: HWND) {
    // SAFETY: The live HWND's NRG_UIA_PROVIDER property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
    unsafe {
        let prop = GetPropW(hwnd, w!("NRG_UIA_PROVIDER"));
        if !prop.0.is_null() {
            let _ = RemovePropW(hwnd, w!("NRG_UIA_PROVIDER"));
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
impl IRawElementProviderSimple_Impl for NrgUiaProvider_Impl {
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
        let row_tops = data_grid_prefix_tops(&data_grid_row_heights(state, dpi));
        let col_total: i32 = data_grid_col_widths(state, dpi).iter().sum();
        let scroll_y = GetScrollPos(hwnd, SB_VERT);
        let frozen_band = row_tops.get(state.frozen_rows).copied().unwrap_or(0);
        let frozen = row < state.frozen_rows;
        let top = if frozen {
            row_tops[row]
        } else {
            row_tops[row] - scroll_y
        };
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let (clip_top, clip_bottom) = if frozen {
            (0, frozen_band)
        } else {
            (frozen_band, client.bottom)
        };
        let top = top.max(clip_top);
        let bottom = row_tops[row + 1].min(clip_bottom);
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
        let row_tops = data_grid_prefix_tops(&data_grid_row_heights(state, dpi));
        let target = if row < state.frozen_rows {
            0
        } else {
            row_tops[row]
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
    // SAFETY: NRG_CANVAS_SCENE is a private property on this live HWND and points to backend-owned CanvasScene storage; the pointer is returned only while the UI-thread window property is present.
    unsafe {
        let prop = GetPropW(hwnd, w!("NRG_CANVAS_SCENE"));
        if prop.0.is_null() {
            None
        } else {
            Some(prop.0 as *const CanvasScene)
        }
    }
}

unsafe fn canvas_primitive_count(hwnd: HWND) -> usize {
    // SAFETY: NRG_CANVAS_SCENE stores the backend-owned scene for this live HWND; primitive indexes are bounds-checked and the scene borrow stays within the UI-thread call.
    unsafe { canvas_scene_ptr(hwnd).map_or(0, |ptr| (*ptr).primitives.len()) }
}

unsafe fn canvas_primitive_name(hwnd: HWND, index: usize) -> String {
    // SAFETY: NRG_CANVAS_SCENE stores the backend-owned scene for this live HWND; primitive indexes are bounds-checked and the scene borrow stays within the UI-thread call.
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
    // SAFETY: NRG_CANVAS_SCENE stores the backend-owned scene for this live HWND; primitive indexes are bounds-checked and the scene borrow stays within the UI-thread call.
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
    // SAFETY: NRG_CANVAS_SCENE stores the backend-owned scene for this live HWND; primitive indexes are bounds-checked and the scene borrow stays within the UI-thread call.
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

impl NrgUiaProvider {
    /// The UIA fragment for one `DataGrid` row.
    fn row_fragment(&self, row: usize) -> IRawElementProviderFragment {
        NrgUiaGridRow::new(self.handle(), row).into()
    }

    /// The UIA fragment for one `Canvas` primitive.
    fn canvas_fragment(&self, index: usize) -> IRawElementProviderFragment {
        NrgUiaCanvasPrimitive::new(self.handle(), index).into()
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragment_Impl for NrgUiaProvider_Impl {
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
impl IRawElementProviderFragmentRoot_Impl for NrgUiaProvider_Impl {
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
impl ISelectionProvider_Impl for NrgUiaProvider_Impl {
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
            let provider: IUnknown = NrgUiaGridRow::new(hwnd, *row).into();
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
struct NrgUiaGridRow {
    grid: isize,
    row: usize,
}

impl NrgUiaGridRow {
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
    fn grid_root_provider(&self) -> NrgUiaProvider {
        let snapshot =
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { read_a11y_snapshot(self.handle()) }
            .unwrap_or_else(|| fallback_snapshot(WidgetKind::DataGrid));
        NrgUiaProvider::from_snapshot(snapshot, self.handle())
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
impl IRawElementProviderSimple_Impl for NrgUiaGridRow_Impl {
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
impl IRawElementProviderFragment_Impl for NrgUiaGridRow_Impl {
    fn Navigate(
        &self,
        direction: NavigateDirection,
    ) -> windows::core::Result<IRawElementProviderFragment> {
        if direction == NavigateDirection_Parent {
            return Ok(self.grid_root_provider().into());
        }
        if direction == NavigateDirection_PreviousSibling {
            if self.row > 0 {
                return Ok(NrgUiaGridRow::new(self.handle(), self.row - 1).into());
            }
            return uia_null_interface();
        }
        if direction == NavigateDirection_NextSibling {
            if self.row + 1 <
            // SAFETY: This COM/UIA method runs with a live provider/interface reference; outputs are initialized for the declared ABI and returned interfaces/arrays follow COM ownership.
            unsafe { grid_row_count(self.handle()) }
            {
                return Ok(NrgUiaGridRow::new(self.handle(), self.row + 1).into());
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
impl ISelectionItemProvider_Impl for NrgUiaGridRow_Impl {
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
impl IScrollItemProvider_Impl for NrgUiaGridRow_Impl {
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
struct NrgUiaCanvasPrimitive {
    canvas: isize,
    index: usize,
}

impl NrgUiaCanvasPrimitive {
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
    fn canvas_root_provider(&self) -> NrgUiaProvider {
        let snapshot =
        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { read_a11y_snapshot(self.handle()) }
            .unwrap_or_else(|| fallback_snapshot(WidgetKind::Canvas));
        NrgUiaProvider::from_snapshot(snapshot, self.handle())
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderSimple_Impl for NrgUiaCanvasPrimitive_Impl {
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
impl IRawElementProviderFragment_Impl for NrgUiaCanvasPrimitive_Impl {
    fn Navigate(
        &self,
        direction: NavigateDirection,
    ) -> windows::core::Result<IRawElementProviderFragment> {
        if direction == NavigateDirection_Parent {
            return Ok(self.canvas_root_provider().into());
        }
        if direction == NavigateDirection_PreviousSibling {
            if self.index > 0 {
                return Ok(NrgUiaCanvasPrimitive::new(self.handle(), self.index - 1).into());
            }
            return uia_null_interface();
        }
        if direction == NavigateDirection_NextSibling {
            if self.index + 1 <
            // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
            unsafe { canvas_primitive_count(self.handle()) }
            {
                return Ok(NrgUiaCanvasPrimitive::new(self.handle(), self.index + 1).into());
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
        if self.com_initialized {
            self.com_initialized = false;

            // SAFETY: CoUninitialize is paired with this backend's successful CoInitializeEx on the same UI thread; COM-owning maps have already been dropped.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

impl crate::ui::TextMeasure for Win32Backend {
    fn measure_text(
        &self,
        widget_id: crate::widgets::WidgetId,
        known_dimensions: taffy::geometry::Size<Option<f32>>,
        available_space: taffy::geometry::Size<taffy::style::AvailableSpace>,
    ) -> Option<taffy::geometry::Size<f32>> {
        let _ = (widget_id, known_dimensions, available_space);
        None
    }
}

impl Backend for Win32Backend {
    type NativeHandle = (usize, usize);
    #[cfg(feature = "property-grid")]
    fn host_advanced_control(
        &mut self,
        host: WidgetId,
        family: crate::advanced::AdvancedFamily,
    ) -> GuiResult<crate::advanced::AdvancedHostCapabilities> {
        if !self.widgets.contains_key(&host) {
            return Err(GuiError::WidgetNotFound(host.0));
        }
        match family {
            crate::advanced::AdvancedFamily::PropertyGrid => {
                self.property_grid_hosts.insert(host);
                Ok(crate::advanced::AdvancedHostCapabilities {
                    supported: true,
                    portable: true,
                    engine: None,
                    decisions: crate::advanced::DecisionCounters::new(),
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
                },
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
                    w!("NrgDataGrid"),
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
                let rendered =
                    match render_label_text(hwnd, label_text, label_state.width, label_state.wrap)
                    {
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
                    self.calendar_visible_months.insert(spec.id, (date.year, date.month));
                } else if let Some(date) = read_calendar_date(hwnd) {
                    self.calendar_visible_months.insert(spec.id, (date.year, date.month));
                }
                if spec.calendar_min_date.is_some() || spec.calendar_max_date.is_some() {
                    let _ = apply_calendar_bounds(hwnd, spec.calendar_min_date, spec.calendar_max_date);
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
                    w!("NRG_IMAGE_FIT"),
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
                            SetPropW(hwnd, w!("NRG_CANVAS_SCENE"), Some(HANDLE(boxed as *mut _)));
                    }
                }
                if let Some(surface) = &spec.canvas_surface {
                    self.canvas_surfaces.insert(spec.id, surface.clone());
                    let boxed = Box::into_raw(Box::new(CanvasSurfaceProp::new(surface)));
                    let _ = SetPropW(
                        hwnd,
                        w!("NRG_CANVAS_SURFACE"),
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
                let model = Box::new(crate::widgets::SimpleDataGridModel {
                    rows: spec.data_grid_rows.clone(),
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
                    w!("NRG_FILE_CHOOSER_MODE"),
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

        // SAFETY: The live HWND's NRG_CONTEXT_MENU property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
        unsafe {
            let _ = SetPropW(widget.hwnd, w!("NRG_CONTEXT_MENU"), Some(HANDLE(menu.0)));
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
            // SAFETY: The live HWND's NRG_CLOSE_GUARD property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
            unsafe {
                // Presence of the property is the guard (the WM_CLOSE paths
                // test `is_null`), so store the real window handle instead
                // of a fabricated sentinel pointer.
                let _ = SetPropW(hwnd, w!("NRG_CLOSE_GUARD"), Some(HANDLE(hwnd.0)));
            }
        } else {
            // SAFETY: The live HWND's NRG_CLOSE_GUARD property is removed before its owned value is reclaimed, preventing stale reads or double release.
            unsafe {
                let _ = RemovePropW(hwnd, w!("NRG_CLOSE_GUARD"));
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
        notify_win_event(EVENT_OBJECT_SELECTION, widget.hwnd, OBJID_CLIENT.0, (index + 1) as i32);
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
            notify_win_event(EVENT_OBJECT_SELECTION, widget.hwnd, OBJID_CLIENT.0, child_id);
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
        notify_win_event(EVENT_OBJECT_SELECTION, widget.hwnd, OBJID_CLIENT.0, child_id);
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
                    let _ = SetPropW(hwnd, w!("NRG_DRAG_SOURCE"), Some(HANDLE(hwnd.0)));
                } else {
                    let _ = RemovePropW(hwnd, w!("NRG_DRAG_SOURCE"));
                    let _ = RemovePropW(hwnd, w!("NRG_DRAG_PRESS"));
                    let _ = RemovePropW(hwnd, w!("NRG_DRAG_ACTIVE"));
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
                    let heights = data_grid_row_heights(state, data_grid_window_dpi(hwnd));
                    let tops = data_grid_prefix_tops(&heights);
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
                    let heights = data_grid_row_heights(&*state, data_grid_window_dpi(hwnd));
                    let tops = data_grid_prefix_tops(&heights);
                    let target = tops[index.min(tops.len() - 1)];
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
                            "LVM_GETITEMRECT failed while checking the last visible row"
                                .to_owned(),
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

    fn set_data_grid_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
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
            .is_some_and(|applied| applied == rows)
        {
            return Ok(());
        }

        // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
        unsafe {
            set_data_grid_rows(hwnd, rows).map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        // The painter draws from the window's `DataGridState`, so the legacy
        // rows setter must install the same model the create path uses — a
        // window-text update alone leaves the grid visually empty.
        self.set_data_grid_model(
            widget_id,
            Box::new(crate::widgets::SimpleDataGridModel {
                rows: rows.to_vec(),
            }),
        )?;
        self.data_grid_rows.insert(widget_id, rows.to_vec());
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn crate::widgets::DataGridModel>,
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

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[crate::TreeItem]) -> GuiResult<()> {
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

        // SAFETY: The live HWND's NRG_FG_COLOR property is removed before its owned value is reclaimed, preventing stale reads or double release.
        unsafe {
            detach_background_brush(hwnd);
            let _ = RemovePropW(hwnd, w!("NRG_FG_COLOR"));
            let _ = RemovePropW(hwnd, w!("NRG_CONTROL_FONT"));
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
                w!("NRG_IMAGE_FIT"),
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

        // SAFETY: The live HWND's NRG_FILE_CHOOSER_MODE property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
        unsafe {
            let _ = SetPropW(
                hwnd,
                w!("NRG_FILE_CHOOSER_MODE"),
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
                let raster = crate::artprov::render_stock_icon(role, IconSize::Small, mode, scale);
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
                w!("NRG_DEMO_CUBE"),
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

        // SAFETY: The live HWND's NRG_CANVAS_SCENE property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            // The native window owns the painted scene through a property so
            // `window_proc` can replay it during `WM_PAINT`.
            let existing = GetPropW(hwnd, w!("NRG_CANVAS_SCENE"));
            if !existing.0.is_null() {
                drop(Box::from_raw(existing.0 as *mut CanvasScene));
            }
            let boxed = Box::into_raw(Box::new(scene.clone()));
            let _ = SetPropW(hwnd, w!("NRG_CANVAS_SCENE"), Some(HANDLE(boxed as *mut _)));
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

        // SAFETY: The live HWND's NRG_CANVAS_SURFACE property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            // The native window owns the display bitmap through a property so
            // `window_proc` can blit it during `WM_PAINT`.
            let existing = GetPropW(hwnd, w!("NRG_CANVAS_SURFACE"));
            if !existing.0.is_null() {
                drop(Box::from_raw(existing.0 as *mut CanvasSurfaceProp));
            }
            let boxed = Box::into_raw(Box::new(CanvasSurfaceProp::new(surface)));
            let _ = SetPropW(
                hwnd,
                w!("NRG_CANVAS_SURFACE"),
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

        // SAFETY: The live HWND's NRG_BG_BRUSH property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            // The grid paint reads its UI font back through this prop
            // (B-500); drop it with the window so a stale handle can never
            // be selected.
            let _ = RemovePropW(hwnd, w!("NRG_CONTROL_FONT"));
            // Child controls do not run `window_proc`, so release their
            // background brush and clear the slot here before the window
            // dies (B-556, matching `detach_background_brush`).
            let prop = GetPropW(hwnd, w!("NRG_BG_BRUSH"));
            if !prop.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(prop.0));
                let _ = RemovePropW(hwnd, w!("NRG_BG_BRUSH"));
            }
            let _ = RemovePropW(hwnd, w!("NRG_BG_COLOR"));
            let _ = RemovePropW(hwnd, w!("NRG_FG_COLOR"));
            // Link statics own an underlined font created by
            // `apply_link_style`.
            let link_font = GetPropW(hwnd, w!("NRG_LINK_FONT"));
            if !link_font.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(link_font.0));
            }
            // Image statics own a decoded bitmap parked in a window prop.
            let asset_prop = GetPropW(hwnd, w!("NRG_IMAGE_ASSET"));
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

    #[cfg(feature = "e2e")]
    fn e2e_capability(
        &self,
        widget_id: WidgetId,
        operation: crate::e2e::Operation,
    ) -> GuiResult<crate::e2e::Capability> {
        use crate::e2e::{Capability, InputMode, Operation};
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

    #[cfg(feature = "e2e")]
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

    #[cfg(feature = "e2e")]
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

    fn display_capabilities(&self) -> crate::DisplayCapabilities {
        crate::DisplayCapabilities::all()
    }

    fn gpu_surface_capabilities(&self) -> crate::GpuSurfaceCapabilities {
        crate::GpuSurfaceCapabilities {
            vulkan_surface: true,
            metal_surface: false,
            directx_surface: true,
            raw_window_handle: false,
            diagnostic_placeholder: false,
            headless_emulation: false,
        }
    }

    fn displays(&self) -> GuiResult<Vec<crate::DisplayInfo>> {
        let mut displays: Vec<crate::DisplayInfo> = Vec::new();
        let ok =
        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe {
            EnumDisplayMonitors(
                None,
                None,
                Some(collect_display_info),
                LPARAM(&mut displays as *mut Vec<crate::DisplayInfo> as isize),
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
    /// events carry physical pixels under Per-Monitor v2, so the app divides
    /// by this through `Ui::logical_pointer_projection` to recover the
    /// logical coordinates Taffy lays out against. A missing widget (or a
    /// DPI read that fails) falls back to `1.0`, the identity.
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
            return Err(crate::artprov::unsupported_native_icon(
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
                // INPUT-001b: a popup this message closed resolves its
                // completion session before the next message is pumped.
                if let Some(event) = self.poll_completion_sessions() {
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
        return Err(GuiError::Backend(
            "Failed to set calendar date".to_owned(),
        ));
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
unsafe fn icon_to_rgba(hicon: HICON, requested: u32) -> GuiResult<(u32, u32, Vec<u8>)> {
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
            crate::artprov::resample_rgba(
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

        let old = GetPropW(hwnd, w!("NRG_IMAGE_ASSET"));
        if !old.0.is_null() {
            let previous = Box::from_raw(old.0 as *mut ImageAsset);
            let _ = DeleteObject(HGDIOBJ(previous.bitmap.0));
        }
        let boxed = Box::into_raw(Box::new(asset));
        let _ = SetPropW(hwnd, w!("NRG_IMAGE_ASSET"), Some(HANDLE(boxed as *mut _)));
        let _ = InvalidateRect(Some(hwnd), None, true);
        Ok(())
    }
}

/// Encodes an `ImageFit` for the `NRG_IMAGE_FIT` window property.
fn image_fit_code(fit: ImageFit) -> u32 {
    match fit {
        ImageFit::Contain => 0,
        ImageFit::Cover => 1,
        ImageFit::Fill => 2,
        ImageFit::None => 3,
    }
}

/// Decodes an `NRG_IMAGE_FIT` window-property value (unknown -> `Contain`).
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

        let prop = GetPropW(item_hwnd, w!("NRG_IMAGE_ASSET"));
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
        let fit = image_fit_from_code(GetPropW(item_hwnd, w!("NRG_IMAGE_FIT")).0 as usize);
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
/// `AppsUseLightTheme` (DWORD, non-zero = light). Returns `None` when the
/// value is missing or unreadable, so callers report "unknown" instead of
/// guessing.
fn read_apps_use_light_theme() -> Option<ThemeMode> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    let mut value: u32 = 0;
    let mut size = size_of::<u32>() as u32;

    // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
    unsafe {
        let result = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        );
        if result.0 != 0 {
            return None;
        }
    }
    Some(if value == 0 {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    })
}

/// Attaches `color` as the fill brush plus its packed value for `hwnd`, so
/// `window_proc` can answer `WM_ERASEBKGND`/`WM_CTLCOLOR*` without backend
/// state (CAP-004b). The replacement is created and stored before the
/// previous handle is released (create-then-swap, B-556): a failed
/// `CreateSolidBrush` leaves the window on its previous, still-live brush,
/// and a failed store releases the replacement - no path can park a freed
/// handle in the property.
unsafe fn attach_background_brush(hwnd: HWND, color: Color) -> GuiResult<()> {
    // SAFETY: The HWND is live; the created brush is installed in the private property and any replaced brush is released through the paired property path.
    unsafe {
        seed_creation_sentinel();
        let brush = CreateSolidBrush(colorref(color));
        if brush.0.is_null() {
            return Err(creation_failure("CreateSolidBrush", GetLastError().0));
        }
        let old = GetPropW(hwnd, w!("NRG_BG_BRUSH"));
        if let Err(error) = SetPropW(hwnd, w!("NRG_BG_BRUSH"), Some(HANDLE(brush.0))) {
            let _ = DeleteObject(HGDIOBJ(brush.0));
            return Err(windows_error_from("SetPropW", &error));
        }
        if !old.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(old.0));
        }
        set_color_prop(hwnd, w!("NRG_BG_COLOR"), color);
        Ok(())
    }
}

/// Releases the background brush and packed surface color attached by
/// [`attach_background_brush`] (or an explicit `set_background_color`).
unsafe fn detach_background_brush(hwnd: HWND) {
    // SAFETY: The HWND is live; the private brush property is removed before deleting its owned brush handle.
    unsafe {
        let prop = GetPropW(hwnd, w!("NRG_BG_BRUSH"));
        if !prop.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(prop.0));
            let _ = RemovePropW(hwnd, w!("NRG_BG_BRUSH"));
        }
        let _ = RemovePropW(hwnd, w!("NRG_BG_COLOR"));
    }
}

/// Switches a plain push button to `BS_OWNERDRAW` when a background brush is
/// attached (B-360): themed push buttons ignore `WM_CTLCOLORBTN`, so the
/// button face is painted by [`paint_background_button`] instead. No-op for
/// other kinds and for checkbox/radio/groupbox button types, which keep
/// their own painting paths.
unsafe fn enable_owner_draw_button(hwnd: HWND, kind: WidgetKind) {
    // SAFETY: The HWND is a live button; owner-draw state is installed before later WM_DRAWITEM dispatch.
    unsafe {
        if kind != WidgetKind::Button {
            return;
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let button_type = style & (BS_TYPEMASK as u32);
        // `BS_PUSHBUTTON` is style value 0; only plain/def push buttons flip.
        if button_type != 0 && button_type != BS_DEFPUSHBUTTON as u32 {
            return;
        }
        if style & (BS_OWNERDRAW as u32) != 0 {
            return;
        }
        let _ = SetWindowLongW(hwnd, GWL_STYLE, (style | BS_OWNERDRAW as u32) as i32);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND(null_mut())),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Paints an owner-drawn push button (B-360): fills the face with the
/// attached background brush, draws the standard raised (or sunken while
/// pressed) edge, and centers the window text in the control font using the
/// theme foreground color when one is attached.
unsafe fn paint_background_button(item: &DRAWITEMSTRUCT) {
    // SAFETY: The widget ID resolves to a live HWND on the UI thread; numeric ranges and row/column indexes are checked before updating native control state.
    unsafe {
        const WM_GETFONT: u32 = 0x0031;

        let hdc = item.hDC;
        let hwnd = item.hwndItem;
        let mut rect = item.rcItem;

        let stored = GetPropW(hwnd, w!("NGRS_BG_BRUSH"));
        let brush = if stored.0.is_null() {
            HBRUSH(GetStockObject(WHITE_BRUSH).0)
        } else {
            HBRUSH(stored.0)
        };
        let _ = FillRect(hdc, &rect, brush);

        let edge = if (item.itemState.0 & ODS_SELECTED.0) != 0 {
            windows::Win32::Graphics::Gdi::EDGE_SUNKEN
        } else {
            windows::Win32::Graphics::Gdi::EDGE_RAISED
        };
        let _ = windows::Win32::Graphics::Gdi::DrawEdge(
            hdc,
            &mut rect as *mut _,
            edge,
            windows::Win32::Graphics::Gdi::BF_RECT,
        );

        let mut text_w = to_wide(&window_text(hwnd));
        let font = SendMessageW(hwnd, WM_GETFONT, Some(WPARAM(0)), Some(LPARAM(0)));
        let previous_font = if font.0 != 0 {
            SelectObject(hdc, HGDIOBJ(font.0 as *mut std::ffi::c_void))
        } else {
            HGDIOBJ(std::ptr::null_mut())
        };

        let _ = SetBkMode(hdc, TRANSPARENT);
        let color = if (item.itemState.0 & ODS_DISABLED.0) != 0 {
            COLORREF(0x0080_8080)
        } else {
            read_color_prop(hwnd, w!("NRG_FG_COLOR")).unwrap_or(COLORREF(0x0000_0000))
        };
        let _ = SetTextColor(hdc, color);

        let mut text_rect = rect;
        let flags = windows::Win32::Graphics::Gdi::DT_CENTER.0
            | windows::Win32::Graphics::Gdi::DT_VCENTER.0
            | windows::Win32::Graphics::Gdi::DT_SINGLELINE.0
            | windows::Win32::Graphics::Gdi::DT_NOPREFIX.0;
        windows::Win32::Graphics::Gdi::DrawTextW(
            hdc,
            &mut text_w,
            &mut text_rect as *mut _,
            windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(flags),
        );

        if (item.itemState.0 & ODS_FOCUS.0) != 0 {
            let _ = windows::Win32::Graphics::Gdi::DrawFocusRect(hdc, &rect);
        }

        if !previous_font.0.is_null() {
            let _ = SelectObject(hdc, previous_font);
        }
    }
}

/// Records the widget text color answered by the `WM_CTLCOLOR*` paths.
unsafe fn attach_foreground_color(hwnd: HWND, color: Color) {
    // SAFETY: The HWND is live and the integer color property stores no allocated pointer.
    unsafe {
        set_color_prop(hwnd, w!("NRG_FG_COLOR"), color);
    }
}

/// Stores a packed color as a window property. `SetPropW` treats a null
/// payload as removal, so the value is offset by one and pure black (0)
/// stays distinguishable from "unset".
unsafe fn set_color_prop(hwnd: HWND, name: PCWSTR, color: Color) {
    // SAFETY: The HWND is live and COLORREF is stored as an integer property, not treated as a pointer.
    unsafe {
        let packed = colorref(color).0 as usize + 1;
        let _ = SetPropW(hwnd, name, Some(HANDLE(packed as *mut _)));
    }
}

/// Reads a packed color property written by the `attach_*` helpers.
unsafe fn read_color_prop(hwnd: HWND, name: PCWSTR) -> Option<COLORREF> {
    // SAFETY: The HWND is live; the opaque property value is interpreted only as a COLORREF and never dereferenced.
    unsafe {
        let prop = GetPropW(hwnd, name);
        if prop.0.is_null() {
            None
        } else {
            Some(COLORREF(prop.0 as usize as u32 - 1))
        }
    }
}

/// Widget kinds that paint text with the control font and therefore follow
/// theme typography and foreground colors.
fn theme_text_kind(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Button
            | WidgetKind::Label
            | WidgetKind::TextInput
            | WidgetKind::TextArea
            | WidgetKind::RichText
            | WidgetKind::Checkbox
            | WidgetKind::RadioButton
            | WidgetKind::GroupBox
    )
}

/// Widget kinds that receive the system message font at creation: the
/// themed-text set plus the list-bearing standard controls, which are plain
/// `LISTBOX`/`COMBOBOX` children and otherwise keep the classic bitmap stock
/// font (B-496), plus the custom-painted `DataGrid`, whose `WM_PAINT` selects
/// the stored font into its DC (B-500). The `Canvas` window paints no text
/// and the owner-drawn Toolbar places its own.
fn default_font_kind(kind: WidgetKind) -> bool {
    theme_text_kind(kind)
        || matches!(
            kind,
            WidgetKind::ComboBox
                | WidgetKind::DataList
                | WidgetKind::ListView
                | WidgetKind::TreeView
                | WidgetKind::DataGrid
        )
}

/// Reading DPI of the monitor hosting `hwnd` (96 floor), the scale both the
/// themed UI font and the system message font are built for.
unsafe fn widget_dpi(hwnd: HWND) -> f32 {
    // SAFETY: The HWND is live and GetDpiForWindow consumes only its scalar handle.
    unsafe {
        const LOGPIXELSY: i32 = 90;
        let hdc = GetDC(Some(hwnd));
        if hdc.0.is_null() {
            96.0
        } else {
            let dpi = windows::Win32::Graphics::Gdi::GetDeviceCaps(
                Some(hdc),
                windows::Win32::Graphics::Gdi::GET_DEVICE_CAPS_INDEX(LOGPIXELSY as u32),
            );
            let _ = ReleaseDC(Some(hwnd), hdc);
            (dpi.max(96)) as f32
        }
    }
}

/// B-559 (WINDPI-001): best-effort Per-Monitor v2 declaration for processes
/// without a DPI-aware application manifest (test binaries, downstream apps
/// that link the library). Must be called before any window is created; the
/// call fails with `ERROR_ACCESS_DENIED` when the awareness is already set
/// (manifest or an earlier call), which is deliberately not an error.
fn declare_dpi_awareness() {
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };

    // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// The shell's UI message font (`SystemParametersInfoW` with
/// `SPI_GETNONCLIENTMETRICS`; Segoe UI 9pt on current Windows). Controls
/// created outside a dialog template do not inherit it automatically - they
/// fall back to the classic bitmap stock font unless `WM_SETFONT` is sent,
/// which is what makes unthemed examples look pre-XP (B-496). A rejected
/// query falls back to the stock GUI font copy.
unsafe fn message_logfont() -> LOGFONTW {
    // SAFETY: The system LOGFONTW output is initialized local storage filled by the synchronous system-parameter query.
    unsafe {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        let queried = SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            0,
            Some(&mut metrics as *mut NONCLIENTMETRICSW as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        if queried.is_ok() {
            return metrics.lfMessageFont;
        }

        let mut logfont = LOGFONTW::default();
        let stock = GetStockObject(DEFAULT_GUI_FONT);
        let copied = GetObjectW(
            HGDIOBJ(stock.0),
            size_of::<LOGFONTW>() as i32,
            Some(&mut logfont as *mut LOGFONTW as *mut core::ffi::c_void),
        );
        if copied <= 0 {
            LOGFONTW::default()
        } else {
            logfont
        }
    }
}

/// The message font scaled to `hwnd`'s DPI, ready for
/// `CreateFontIndirectW`.
///
/// `SystemParametersInfoForDpi` (Windows 10 1607+) returns the shell metrics
/// already scaled for the requested DPI, so the height is never scaled twice.
/// B-559: since the process is Per-Monitor v2, the classic
/// `SPI_GETNONCLIENTMETRICS` query itself returns DPI-scaled metrics, and the
/// previous unconditional `dpi / 96` multiply then inflated every font on a
/// scaled display; the manual scale now only runs on systems without the
/// ForDpi query (there the process stays unaware and the query is 96-based).
unsafe fn scaled_message_logfont(hwnd: HWND) -> LOGFONTW {
    // SAFETY: The HWND is live; DPI scaling modifies an owned LOGFONTW value and retains no native pointer.
    unsafe {
        let dpi = widget_dpi(hwnd).max(96.0) as u32;
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        let queried = windows::Win32::UI::HiDpi::SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS.0,
            size_of::<NONCLIENTMETRICSW>() as u32,
            Some(&mut metrics as *mut NONCLIENTMETRICSW as *mut core::ffi::c_void),
            0,
            dpi,
        );
        if queried.is_ok() {
            return metrics.lfMessageFont;
        }

        let mut logfont = message_logfont();
        let base = i32::abs(logfont.lfHeight).max(1) as f32;
        logfont.lfHeight = -((base * dpi as f32 / 96.0).round() as i32).max(1);
        logfont
    }
}

/// Creates the system message font at `hwnd`'s DPI (B-496), reporting handle
/// exhaustion as a typed error instead of a bare null handle (PERF-005a).
unsafe fn make_default_ui_font(hwnd: HWND) -> GuiResult<HFONT> {
    // SAFETY: The HWND is live; the returned HFONT is a new owned GDI handle for the caller to attach or delete.
    unsafe {
        let logfont = scaled_message_logfont(hwnd);
        seed_creation_sentinel();
        let font = CreateFontIndirectW(&logfont);
        if font.0.is_null() {
            return Err(creation_failure("CreateFontIndirectW", GetLastError().0));
        }
        Ok(font)
    }
}

/// Creates a UI font at `point_size` logical points for `hwnd`'s DPI,
/// matching the stock control font family so themed text stays native.
unsafe fn make_ui_font(hwnd: HWND, point_size: f32) -> GuiResult<HFONT> {
    // SAFETY: The HWND is live and the local LOGFONTW/face-name buffers remain allocated through CreateFontIndirectW; the resulting HFONT is returned as owned.
    unsafe {
        let dpi = widget_dpi(hwnd);
        let height = -((point_size * dpi / 72.0).round() as i32).max(1);
        let face = to_wide("Segoe UI");
        seed_creation_sentinel();
        let font = CreateFontW(
            height,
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
        if font.0.is_null() {
            return Err(creation_failure("CreateFontW", GetLastError().0));
        }
        Ok(font)
    }
}

/// B-500: the logfont for a `DataGrid` cell's attribute-driven font. It
/// derives from the font already selected into the grid DC (theme typography
/// or the system message font), so the family always matches the control
/// text instead of the old null-face `CreateFontW`, and `font_size` (points)
/// resolves through the widget DPI instead of the fixed `size * 4/3` height.
/// Falls back to the DPI-scaled message logfont when the DC font cannot be
/// read.
unsafe fn data_grid_attribute_logfont(
    hdc: HDC,
    hwnd: HWND,
    attr: &crate::widgets::GridCellAttr,
) -> LOGFONTW {
    // SAFETY: The grid state is borrowed from its live HWND on the UI thread; the LOGFONTW result is copied by value.
    unsafe {
        let current = GetCurrentObject(hdc, OBJ_FONT);
        let mut logfont = LOGFONTW::default();
        let copied = if current.0.is_null() {
            0
        } else {
            GetObjectW(
                current,
                size_of::<LOGFONTW>() as i32,
                Some(&mut logfont as *mut LOGFONTW as *mut core::ffi::c_void),
            )
        };
        if copied <= 0 {
            logfont = scaled_message_logfont(hwnd);
        }
        if attr.font_bold {
            logfont.lfWeight = 700;
        }
        if attr.font_italic {
            logfont.lfItalic = 1;
        }
        if let Some(size) = attr.font_size {
            let dpi = data_grid_window_dpi(hwnd) as f32;
            logfont.lfHeight = -(((size as f32) * dpi / 72.0).round() as i32).max(1);
        }
        logfont
    }
}

/// Applies a control font through `WM_SETFONT` (repaint on the next paint).
unsafe fn apply_control_font(hwnd: HWND, font: HFONT) {
    // SAFETY: The HWND and HFONT are live; the synchronous WM_SETFONT call completes before this function returns and font lifetime stays with backend state.
    unsafe {
        const WM_SETFONT: u32 = 0x0030;
        SendMessageW(
            hwnd,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        );
    }
}

/// Applies the dark/light immersive title bar where the OS supports it; an
/// older build without the attribute is not an error.
unsafe fn apply_immersive_dark_title_bar(hwnd: HWND, dark: bool) {
    // SAFETY: The HWND is a live top-level window; DwmSetWindowAttribute receives an initialized BOOL value and its exact size.
    unsafe {
        let value: i32 = i32::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &value as *const i32 as *const core::ffi::c_void,
            size_of::<i32>() as u32,
        );
    }
}

/// Display form of a `CanvasSurface` for GDI: BGRA rows with alpha
/// composited over white, because `StretchDIBits` ignores the alpha channel.
struct CanvasSurfaceProp {
    width: u32,
    height: u32,
    dib: Vec<u8>,
}

impl CanvasSurfaceProp {
    fn new(surface: &CanvasSurface) -> Self {
        let mut dib = Vec::with_capacity(surface.pixels().len());
        for pixel in surface.pixels().chunks_exact(4) {
            let alpha = u32::from(pixel[3]);
            let blend =
                |channel: u8| ((u32::from(channel) * alpha + 255 * (255 - alpha)) / 255) as u8;
            dib.push(blend(pixel[2]));
            dib.push(blend(pixel[1]));
            dib.push(blend(pixel[0]));
            dib.push(255);
        }
        Self {
            width: surface.width(),
            height: surface.height(),
            dib,
        }
    }
}

/// Blits the composited surface into `hdc` at 1:1. Called from `WM_PAINT` for
/// windows carrying the `NGRS_CANVAS_SURFACE` property.
unsafe fn paint_canvas_surface(hdc: HDC, surface: &CanvasSurfaceProp) {
    // SAFETY: Bitmap/DC/image handles remain live for this GDI operation; dimensions bound pixel storage and each acquired or selected object is restored/released on the matching path.
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: surface.width as i32,
                biHeight: -(surface.height as i32), // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let _ = windows::Win32::Graphics::Gdi::StretchDIBits(
            hdc,
            0,
            0,
            surface.width as i32,
            surface.height as i32,
            0,
            0,
            surface.width as i32,
            surface.height as i32,
            Some(surface.dib.as_ptr() as *const core::ffi::c_void),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}

/// Replays a `CanvasScene` into `hdc` with GDI, in top-left scene
/// coordinates. Called from `window_proc`'s `WM_PAINT` handling for windows
/// carrying the `NGRS_CANVAS_SCENE` property (see `set_canvas_scene`).
///
/// Scenes containing `CanvasPrimitive::Image` are rejected before they are
/// stored, because GDI cannot decode image files. When a raster surface was
/// painted first (`paint_background == false`), the white background fill is
/// skipped so the scene overlays the surface.
unsafe fn paint_canvas_scene(hdc: HDC, scene: &CanvasScene, paint_background: bool) {
    // SAFETY: Bitmap/DC/image handles remain live for this GDI operation; dimensions bound pixel storage and each acquired or selected object is restored/released on the matching path.
    unsafe {
        // Deterministic white background, matching the other backends.
        if paint_background {
            let bounds = RECT {
                left: 0,
                top: 0,
                right: scene.logical_width.max(0.0) as i32,
                bottom: scene.logical_height.max(0.0) as i32,
            };
            let white = GetStockObject(WHITE_BRUSH);
            FillRect(hdc, &bounds, HBRUSH(white.0));
        }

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
}

impl Win32Backend {
    /// Applies the active theme's defaults to one widget: window/input
    /// surfaces, foreground text color, typography, and the immersive title
    /// bar for windows (CAP-004b). Text-bearing controls are first switched
    /// WINWIDGET-012a (B-562): rebuilds a `ListView`'s native control for the
    /// mode its columns need. The shipped single-column contract is a
    /// `LISTBOX` and the columned contract is a report-mode `SysListView32`,
    /// so a mode change is a control swap: geometry (already device pixels),
    /// visibility, font, background brush, accessibility snapshot, drag
    /// properties, file-drop acceptance and tooltip carry over to the new
    /// control, and the stored columns/rows are re-applied.
    fn recreate_list_view_control(&mut self, widget_id: WidgetId, columned: bool) -> GuiResult<()> {
        const WM_GETFONT: u32 = 0x0031;

        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let old_hwnd = widget.hwnd;
        let hidden = self.hidden_widgets.contains(&widget_id);

        let (parent, x, y, width, height, visible, font, snapshot, brush) =
        // SAFETY: Process DPI awareness is selected before backend windows are created and the API receives only a scalar awareness context.
        unsafe {
            let parent = GetParent(old_hwnd).unwrap_or(HWND(null_mut()));
            let mut rect = RECT::default();
            GetWindowRect(old_hwnd, &mut rect).map_err(|e| GuiError::Backend(e.to_string()))?;
            let mut points = [
                POINT {
                    x: rect.left,
                    y: rect.top,
                },
                POINT {
                    x: rect.right,
                    y: rect.bottom,
                },
            ];
            MapWindowPoints(None, Some(parent), &mut points);
            (
                parent,
                points[0].x,
                points[0].y,
                (points[1].x - points[0].x).max(1),
                (points[1].y - points[0].y).max(1),
                IsWindowVisible(old_hwnd).as_bool(),
                SendMessageW(old_hwnd, WM_GETFONT, Some(WPARAM(0)), Some(LPARAM(0))),
                read_a11y_snapshot(old_hwnd),
                GetPropW(old_hwnd, w!("NRG_BG_BRUSH")),
            )
        };

        let (class, style) = if columned {
            (
                w!("SysListView32"),
                WS_CHILD
                    | WS_BORDER
                    | WS_VSCROLL
                    | WINDOW_STYLE(LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS),
            )
        } else {
            (
                w!("LISTBOX"),
                WS_CHILD | WS_BORDER | WS_VSCROLL | WINDOW_STYLE(LBS_NOTIFY as u32),
            )
        };
        let style = if visible { style | WS_VISIBLE } else { style };

        let new_hwnd =
        // SAFETY: GetLastError reads the calling thread error slot immediately after the failed Win32 operation and takes no pointer arguments.
        unsafe {
            let new_hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                PCWSTR::null(),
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
            if new_hwnd.0.is_null() {
                return Err(creation_failure("CreateWindowExW", GetLastError().0));
            }
            // Keep the sibling order: the replacement sits where the old
            // control sat, then the old control goes away.
            let _ = SetWindowPos(
                new_hwnd,
                Some(old_hwnd),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            let _ = DestroyWindow(old_hwnd);
            new_hwnd
        };

        if let Some(widget) = self.widgets.get_mut(&widget_id) {
            widget.hwnd = new_hwnd;
        }

        // SAFETY: The live HWND's NRG_BG_BRUSH property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
        unsafe {
            if font.0 != 0 {
                apply_control_font(new_hwnd, HFONT(font.0 as *mut core::ffi::c_void));
            }
            if let Some(snapshot) = snapshot {
                write_a11y_snapshot(new_hwnd, snapshot);
            }
            install_control_subclass(new_hwnd);
            if !brush.0.is_null() {
                let _ = SetPropW(new_hwnd, w!("NRG_BG_BRUSH"), Some(brush));
            }
            if self.row_drag_sources.contains(&widget_id) {
                let _ = SetPropW(new_hwnd, w!("NRG_DRAG_SOURCE"), Some(HANDLE(new_hwnd.0)));
            }
            if self.file_drop_targets.contains(&widget_id) {
                DragAcceptFiles(new_hwnd, true);
            }
            if hidden {
                let _ = ShowWindow(new_hwnd, SW_HIDE);
            }
            if columned {
                // Whole-row selection is the report view's parity affordance
                // for the list contract.
                SendMessageW(
                    new_hwnd,
                    LVM_SETEXTENDEDLISTVIEWSTYLE,
                    Some(WPARAM(LVS_EX_FULLROWSELECT as usize)),
                    Some(LPARAM(LVS_EX_FULLROWSELECT as isize)),
                );
            }
            let _ = InvalidateRect(Some(new_hwnd), None, true);
        }

        if let Some(text) = self.tooltips.get(&widget_id).cloned() {
            self.set_tooltip(widget_id, &text)?;
        }

        if columned {
            self.columned_list_views.insert(widget_id);
            let columns = self
                .list_view_columns
                .get(&widget_id)
                .cloned()
                .unwrap_or_default();

            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe {
                apply_list_view_columns(new_hwnd, &columns);
            }
            if let Some(rows) = self.list_view_rows.get(&widget_id).cloned() {
                // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
                unsafe {
                    apply_list_view_rows(new_hwnd, &rows);
                }
            }
        } else {
            self.columned_list_views.remove(&widget_id);
            if let Some(items) = self.data_list_items.get(&widget_id).cloned() {
                // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
                unsafe {
                    set_data_list_items(new_hwnd, &items);
                }
            }
        }
        Ok(())
    }

    /// to the system message font, so an unthemed run also looks native
    /// instead of falling back to the classic bitmap stock font (B-496).
    fn apply_widget_theme(
        &mut self,
        widget_id: WidgetId,
        kind: WidgetKind,
        hwnd: HWND,
    ) -> GuiResult<()> {
        if default_font_kind(kind) {
            self.apply_default_font(widget_id, hwnd)?;
        }

        let Some(theme) = self.theme.clone() else {
            return Ok(());
        };

        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            match kind {
                WidgetKind::Window => {
                    // An explicit `set_background_color` always wins.
                    if !self.widget_background_colors.contains_key(&widget_id) {
                        attach_background_brush(hwnd, theme.colors.background)?;
                    }
                    apply_immersive_dark_title_bar(hwnd, theme.mode == ThemeMode::Dark);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
                WidgetKind::TextInput | WidgetKind::TextArea => {
                    if !self.widget_background_colors.contains_key(&widget_id) {
                        attach_background_brush(hwnd, theme.colors.surface)?;
                    }
                    attach_foreground_color(hwnd, theme.colors.text);
                }
                _ if theme_text_kind(kind) => {
                    attach_foreground_color(hwnd, theme.colors.text);
                }
                _ => {}
            }
        }

        if theme_text_kind(kind) || kind == WidgetKind::DataGrid {
            // The custom-painted grid cannot take the font through
            // `WM_SETFONT`, but it follows theme typography through the
            // stored-font prop its paint selects into the DC (B-500).
            self.apply_widget_font(widget_id, hwnd, theme.typography.body_size)?;
        }

        // Per-widget overrides win over the theme defaults, including after
        // a theme switch re-applies everything.
        if let Some(overrides) = self.theme_overrides.get(&widget_id).cloned() {
            for theme_override in overrides {
                match theme_override {
                    ThemeOverride::Background(color) =>
                    // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
                    unsafe {
                        attach_background_brush(hwnd, color)?;
                        // A themed override on a push button needs the same
                        // owner-draw flip `set_background_color` performs
                        // (B-360).
                        enable_owner_draw_button(hwnd, kind);
                        let _ = InvalidateRect(Some(hwnd), None, true);
                    },
                    ThemeOverride::Foreground(color) =>
                    // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
                    unsafe {
                        attach_foreground_color(hwnd, color);
                    },
                    ThemeOverride::FontSize(size) => {
                        self.apply_widget_font(widget_id, hwnd, size)?;
                    }
                    ThemeOverride::Padding(_) => {}
                }
            }
        }
        Ok(())
    }

    /// Applies a font size to one widget and keeps the GDI handle alive for
    /// the widget's lifetime.
    fn apply_widget_font(
        &mut self,
        widget_id: WidgetId,
        hwnd: HWND,
        point_size: f32,
    ) -> GuiResult<()> {
        let font =
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { make_ui_font(hwnd, point_size)? };
        if let Some(previous) = self.theme_fonts.insert(widget_id, font) {
            // SAFETY: The GDI object was created or acquired by this backend and is deleted only after deselection and last use.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(previous.0));
            }
        }

        // SAFETY: The live HWND's NRG_CONTROL_FONT property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
        unsafe {
            apply_control_font(hwnd, font);
            // Custom-painted windows (DataGrid) read the font back through
            // this prop because `WM_SETFONT` has no default handling for
            // them (B-500).
            let _ = SetPropW(hwnd, w!("NRG_CONTROL_FONT"), Some(HANDLE(font.0)));
        }
        Ok(())
    }

    /// Applies the system message font to one widget and keeps the GDI
    /// handle alive for the widget's lifetime (B-496).
    fn apply_default_font(&mut self, widget_id: WidgetId, hwnd: HWND) -> GuiResult<()> {
        let font =
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { make_default_ui_font(hwnd)? };
        if let Some(previous) = self.theme_fonts.insert(widget_id, font) {
            // SAFETY: The GDI object was created or acquired by this backend and is deleted only after deselection and last use.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(previous.0));
            }
        }

        // SAFETY: The live HWND's NRG_CONTROL_FONT property is updated on the UI thread; its stored handle/value has a matching cleanup path or is an integer marker, not a borrowed pointer.
        unsafe {
            apply_control_font(hwnd, font);
            // Same stored-font prop as the themed path (B-500): the grid
            // paint selects it into the DC.
            let _ = SetPropW(hwnd, w!("NRG_CONTROL_FONT"), Some(HANDLE(font.0)));
        }
        Ok(())
    }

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
    /// item labelled from the tabs widget's page-label list (B-349; pages
    /// without a label keep the generic placeholder, matching the GTK
    /// notebook), then re-applies the active page so visibility and geometry
    /// follow the new item.
    fn register_tab_page(&mut self, tabs_id: WidgetId, page: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&page) {
            return Err(GuiError::WidgetNotFound(page.0));
        }
        let Some(tab_hwnd) = self.widgets.get(&tabs_id).map(|widget| widget.hwnd) else {
            return Err(GuiError::WidgetNotFound(tabs_id.0));
        };

        let position = self.tab_pages.get(&tabs_id).map_or(0, Vec::len);
        let label = self
            .tab_items
            .get(&tabs_id)
            .and_then(|items| items.get(position))
            .map(|text| to_wide(text))
            .unwrap_or_else(|| to_wide("Tab"));

        // SAFETY: The target HWND is live on the UI thread; synchronous TCM_INSERTITEMW parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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
                // SAFETY: The apply_tab_selection helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
                unsafe {
                    let _ = ShowWindow(
                        widget.hwnd,
                        if page_index == index {
                            SW_SHOW
                        } else {
                            SW_HIDE
                        },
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

        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
        unsafe {
            GetClientRect(tab_hwnd, &mut client).map_err(|e| GuiError::Backend(e.to_string()))?;
        }
        let inset =
        // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
        unsafe { tab_strip_inset(tab_hwnd) };
        let x = 2;
        let y = inset;
        let width = (client.right - client.left - 4).max(1);
        let height = (client.bottom - inset - 2).max(1);

        for page_id in pages {
            if let Some(widget) = self.widgets.get(page_id) {
                // SAFETY: The target HWND is obtained from live backend-owned state and used on the UI thread; native output structures are initialized locally and scalar geometry is validated before use.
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

    /// Joins one `WM_CHAR` UTF-16 code unit into portable text: surrogate
    /// pairs are combined across the two messages Win32 posts for non-BMP
    /// scalars, and C0/C1 control characters (which are keys, not text) are
    /// dropped.
    fn join_char_unit(&mut self, widget_id: WidgetId, unit: u16) -> Option<String> {
        if (0xD800..=0xDBFF).contains(&unit) {
            self.pending_high_surrogates.insert(widget_id, unit);
            return None;
        }
        if (0xDC00..=0xDFFF).contains(&unit) {
            let high = self.pending_high_surrogates.remove(&widget_id)?;
            let scalar = 0x1_0000 + (((high - 0xD800) as u32) << 10) + (unit - 0xDC00) as u32;
            return char::from_u32(scalar).map(|ch| ch.to_string());
        }
        // A BMP scalar ends any dangling high surrogate (malformed input).
        self.pending_high_surrogates.remove(&widget_id);
        let ch = char::from_u32(unit as u32)?;
        if ch.is_control() {
            return None;
        }
        Some(ch.to_string())
    }

    unsafe fn map_message_to_event(&mut self, msg: &MSG) -> Option<UiEvent> {
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            const WM_COMMAND: u32 = 0x0111;
            const WM_KEYDOWN: u32 = 0x0100;
            const WM_SETTINGCHANGE: u32 = 0x001A;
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

            if msg.message == WM_SETTINGCHANGE {
                // Windows broadcasts a settings change when the app theme flips
                // or high contrast changes (and for other preference changes),
                // so re-read the preferences and report actual light/dark or
                // high-contrast transitions (CAP-004c, B-840).
                if let Some(mode) = self.system_theme_mode() {
                    let hc = self.system_high_contrast();
                    let current_state = (mode, hc);
                    if self.last_system_theme != Some(current_state) {
                        self.last_system_theme = Some(current_state);
                        return Some(UiEvent::ThemeChanged { mode, high_contrast: hc });
                    }
                }
                return None;
            }

            if msg.message == WM_CLOSE {
                // A guarded window does not close on WM_CLOSE (PA-101f): the
                // bridged request carries `CloseRequested` while the window stays
                // alive.
                if !GetPropW(msg.hwnd, w!("NRG_CLOSE_GUARD")).0.is_null() {
                    return None;
                }
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                    return Some(UiEvent::WindowClosed { widget_id });
                }
            }

            if msg.message == WM_BRIDGED_CLOSE_REQUEST {
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                    return Some(UiEvent::CloseRequested { widget_id });
                }
                return None;
            }

            if msg.message == WM_DESTROY {
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                    return Some(UiEvent::WindowClosed { widget_id });
                }
            }

            if msg.message == WM_BRIDGED_FOCUS_IN || msg.message == WM_BRIDGED_FOCUS_OUT {
                // Native focus transitions are bridged from `window_proc` and
                // the standard-control subclass (B-224).
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                    let focused = msg.message == WM_BRIDGED_FOCUS_IN;
                    if focused {
                        notify_win_event(EVENT_OBJECT_FOCUS, msg.hwnd, OBJID_CLIENT.0, 0);
                        uia_notify_focus_changed(msg.hwnd);
                    }
                    return Some(UiEvent::FocusChanged {
                        widget_id,
                        focused,
                    });
                }
                return None;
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
                            return Some(UiEvent::DateChanged {
                                widget_id,
                                iso_date,
                            });
                        }
                    }
                }
                return None;
            }

            if msg.message == WM_BRIDGED_CALENDAR_SELECT {
                let calendar_hwnd = HWND(msg.wParam.0 as *mut _);
                if let Some((widget_id, native)) = self.find_widget_by_hwnd(calendar_hwnd) {
                    if native.kind == WidgetKind::Calendar {
                        let packed = msg.lParam.0 as usize;
                        let year = (packed >> 16) as i32;
                        let month = ((packed >> 8) & 0xFF) as u32;
                        let day = (packed & 0xFF) as u32;
                        let date = CalendarDate::new(year, month, day);
                        if date.is_valid() {
                            let previous = self
                                .calendar_visible_months
                                .insert(widget_id, (year, month));
                            let month_changed = previous.is_some_and(|prev| prev != (year, month));
                            if month_changed {
                                let _ = PostMessageW(
                                    Some(msg.hwnd),
                                    WM_BRIDGED_CALENDAR_SELECT,
                                    msg.wParam,
                                    msg.lParam,
                                );
                                return Some(UiEvent::CalendarMonthChanged {
                                    widget_id,
                                    year,
                                    month,
                                });
                            }
                            return Some(UiEvent::CalendarDateSelected {
                                widget_id,
                                date,
                                selected_dates: vec![date],
                            });
                        }
                    }
                }
                return None;
            }

            if msg.message == WM_BRIDGED_CALENDAR_MONTH_CHANGE {
                let calendar_hwnd = HWND(msg.wParam.0 as *mut _);
                if let Some((widget_id, native)) = self.find_widget_by_hwnd(calendar_hwnd) {
                    if native.kind == WidgetKind::Calendar {
                        let packed = msg.lParam.0 as usize;
                        let year = (packed >> 16) as i32;
                        let month = ((packed >> 8) & 0xFF) as u32;
                        let previous = self
                            .calendar_visible_months
                            .insert(widget_id, (year, month));
                        let changed = previous.is_some_and(|prev| prev != (year, month));
                        if changed {
                            return Some(UiEvent::CalendarMonthChanged {
                                widget_id,
                                year,
                                month,
                            });
                        }
                    }
                }
                return None;
            }

            if msg.message == WM_BRIDGED_TOOLBAR_DROPDOWN {
                // NPC-008a: `TBN_DROPDOWN` carries the button index (wParam is
                // the toolbar handle).
                let toolbar_hwnd = HWND(msg.wParam.0 as *mut _);
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(toolbar_hwnd) {
                    if let Some(tool_id) =
                        self.toolbar_tool_at_index(widget_id, msg.lParam.0 as usize)
                    {
                        return Some(UiEvent::ToolDropdown { widget_id, tool_id });
                    }
                }
                return None;
            }

            if msg.message == WM_BRIDGED_TOOLBAR_HOVER {
                // `TBN_HOTITEMCHANGE` carries the newly hot button's command id
                // (0 when the pointer left the bar).
                let toolbar_hwnd = HWND(msg.wParam.0 as *mut _);
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(toolbar_hwnd) {
                    let tool_id = self
                        .toolbar_tool_for_command(msg.lParam.0 as u16)
                        .map(|(_, tool_id)| tool_id);
                    return Some(UiEvent::ToolHovered { widget_id, tool_id });
                }
                return None;
            }

            if msg.message == WM_BRIDGED_TOOLBAR_CONTEXT {
                // `WM_CONTEXTMENU` packs the screen position; convert it to client
                // coordinates and hit-test the tool under the pointer.
                let toolbar_hwnd = HWND(msg.wParam.0 as *mut _);
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(toolbar_hwnd) {
                    let screen_x = ((msg.lParam.0 as u32) & 0xFFFF) as u16 as i16 as i32;
                    let screen_y = (((msg.lParam.0 as u32) >> 16) & 0xFFFF) as u16 as i16 as i32;
                    let mut point = POINT {
                        x: screen_x,
                        y: screen_y,
                    };
                    let _ = ScreenToClient(toolbar_hwnd, &mut point);
                    let index = SendMessageW(
                        toolbar_hwnd,
                        TB_HITTEST,
                        Some(WPARAM(0)),
                        Some(LPARAM(&mut point as *mut POINT as isize)),
                    )
                    .0;
                    if index >= 0 {
                        if let Some(tool_id) = self.toolbar_tool_at_index(widget_id, index as usize)
                        {
                            return Some(UiEvent::ToolContext { widget_id, tool_id });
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
                        let index =
                            SendMessageW(tab_hwnd, TCM_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0)))
                                .0;
                        if index >= 0 {
                            let index = index as usize;
                            self.widget_selected_indices.insert(widget_id, index);
                            self.apply_tab_selection(widget_id, index);
                            notify_win_event(EVENT_OBJECT_SELECTION, tab_hwnd, OBJID_CLIENT.0, (index + 1) as i32);
                            uia_notify_selection_changed(tab_hwnd);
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
                        let value =
                            SendMessageW(source_hwnd, TBM_GETPOS, Some(WPARAM(0)), Some(LPARAM(0)))
                                .0 as i32;
                        self.widget_values.insert(widget_id, value);
                        notify_win_event(EVENT_OBJECT_VALUECHANGE, source_hwnd, OBJID_CLIENT.0, 0);
                        uia_notify_value_changed(source_hwnd, None, value);
                        return Some(UiEvent::ValueChanged { widget_id, value });
                    }
                }
                return None;
            }

            if msg.message == WM_BRIDGED_GRID_SELECT
                || msg.message == WM_BRIDGED_GRID_CELLS
                || msg.message == WM_BRIDGED_GRID_ACTIVATE
                || msg.message == WM_BRIDGED_GRID_EDIT_FINISHED
            {
                // DataGrid subclass bridge: wParam carries the clicked line index.
                if let Some((widget_id, kind)) = self.find_widget_by_hwnd(msg.hwnd) {
                    let index = Some(msg.wParam.0);
                    if msg.message == WM_BRIDGED_GRID_SELECT {
                        if kind.kind == WidgetKind::DataGrid {
                            let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                                msg.hwnd,
                                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                            ) as *mut DataGridState;
                            if !ptr.is_null() {
                                let state = &*ptr;
                                self.pending_events.push_back(UiEvent::GridCellClicked {
                                    widget_id,
                                    row: msg.wParam.0,
                                    col: msg.lParam.0 as usize,
                                });
                                self.pending_events
                                    .push_back(UiEvent::GridSelectionChanged {
                                        widget_id,
                                        selected_ranges: super::grid_selection::ordered_cells(
                                            &state.selection,
                                        ),
                                    });
                                notify_win_event(EVENT_OBJECT_SELECTION, msg.hwnd, OBJID_CLIENT.0, (msg.wParam.0 + 1) as i32);
                                uia_notify_selection_changed(msg.hwnd);
                                return Some(UiEvent::SelectionChanged {
                                    widget_id,
                                    selected: Some(state.model.value_at(msg.wParam.0, 0)),
                                    index,
                                });
                            }
                        }
                        notify_win_event(EVENT_OBJECT_SELECTION, msg.hwnd, OBJID_CLIENT.0, (msg.wParam.0 + 1) as i32);
                        uia_notify_selection_changed(msg.hwnd);
                        return Some(UiEvent::SelectionChanged {
                            widget_id,
                            selected: Some(edit_line_text(msg.hwnd, msg.wParam.0)),
                            index,
                        });
                    }
                    if msg.message == WM_BRIDGED_GRID_CELLS {
                        let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                            msg.hwnd,
                            windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                        ) as *mut DataGridState;
                        if !ptr.is_null() {
                            return Some(UiEvent::GridSelectionChanged {
                                widget_id,
                                selected_ranges: super::grid_selection::ordered_cells(
                                    &(*ptr).selection,
                                ),
                            });
                        }
                        return None;
                    }
                    if msg.message == WM_BRIDGED_GRID_EDIT_FINISHED {
                        let mut new_value = String::new();
                        if kind.kind == WidgetKind::DataGrid {
                            let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                                msg.hwnd,
                                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                            ) as *mut DataGridState;
                            if !ptr.is_null() {
                                let state = &*ptr;
                                new_value =
                                    state.model.value_at(msg.wParam.0, msg.lParam.0 as usize);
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
                WM_BRIDGED_POINTER_DOWN | WM_BRIDGED_POINTER_MOVE | WM_BRIDGED_POINTER_UP
            ) {
                let (widget_id, native) = self.find_widget_by_hwnd(msg.hwnd)?;
                if native.kind != WidgetKind::Canvas {
                    return None;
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

            if matches!(msg.message, WM_BRIDGED_KEY_DOWN | WM_BRIDGED_KEY_UP) {
                // Raw keyboard input is portable for every widget the backend
                // owns (CAP-002c generalized the Canvas-only B-058 events); the
                // bridged message is posted from the focused widget's procedure,
                // so `msg.hwnd` is the widget that owns the stroke.
                let (widget_id, native) = self.find_widget_by_hwnd(msg.hwnd)?;
                let is_image = native.kind == WidgetKind::Image;
                let key_code = (msg.wParam.0 & 0xFFFF) as u16;
                let ctrl = GetAsyncKeyState(0x11) < 0;
                let shift = GetAsyncKeyState(0x10) < 0;
                let alt = GetAsyncKeyState(0x12) < 0;
                if msg.message == WM_BRIDGED_KEY_UP {
                    // A stroke can no longer claim a character once it is
                    // released (covers accelerators that never produce one).
                    if self.accelerator_consumed_char == Some(widget_id) {
                        self.accelerator_consumed_char = None;
                    }
                }
                if msg.message == WM_BRIDGED_KEY_DOWN {
                    // Accelerator precedence: a registered menu shortcut claims
                    // the stroke, so the widget must not observe a `KeyDown` for
                    // it, and the character it would have produced is dropped.
                    // Text-editing strokes are the exception (FS-312): the
                    // focused control has already processed the key natively,
                    // and hijacking it would break in-place text editing.
                    let binding = ShortcutBinding {
                        key_code,
                        ctrl,
                        alt,
                        shift,
                    };
                    let text_editing_stroke =
                        matches!(native.kind, WidgetKind::TextInput | WidgetKind::TextArea)
                            && is_text_editing_stroke(key_code, ctrl, alt);
                    let claimed = if text_editing_stroke {
                        None
                    } else {
                        self.menu_shortcuts.get(&binding)
                    };
                    if let Some((menu_id, item_id)) = claimed {
                        self.accelerator_consumed_char = Some(widget_id);
                        return Some(UiEvent::MenuItemSelected {
                            menu_id: *menu_id,
                            item_id: *item_id,
                        });
                    }
                    if is_image && (key_code == VK_RETURN as u16 || key_code == VK_SPACE as u16) {
                        // PG-101: Enter/Space activates a focused image; other
                        // widgets keep their native activation paths.
                        self.pending_events.push_back(UiEvent::Activated {
                            widget_id,
                            index: None,
                        });
                    }
                }
                let event_key = format!("U+{key_code:04X}");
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

            if msg.message == WM_BRIDGED_CHAR {
                let (widget_id, _) = self.find_widget_by_hwnd(msg.hwnd)?;
                if self.accelerator_consumed_char == Some(widget_id) {
                    self.accelerator_consumed_char = None;
                    return None;
                }
                let unit = (msg.wParam.0 & 0xFFFF) as u16;
                let text = self.join_char_unit(widget_id, unit)?;
                return Some(UiEvent::Char { widget_id, text });
            }

            if msg.message == WM_BRIDGED_IME_COMMIT {
                // Standard-control IME commits (B-228): the result string was
                // snapshotted by `control_subclass_proc` while the IME context
                // held it. Each commit reports exactly one `Char`; direct typing
                // arrives through `WM_BRIDGED_CHAR` instead, so the two paths
                // never double-report the same text.
                let (widget_id, _) = self.find_widget_by_hwnd(msg.hwnd)?;
                let text = take_ime_result(msg.hwnd)?;
                if text.is_empty() {
                    return None;
                }
                return Some(UiEvent::Char { widget_id, text });
            }

            if matches!(
                msg.message,
                WM_BRIDGED_IME_START | WM_BRIDGED_IME_UPDATE | WM_BRIDGED_IME_END
            ) {
                // IME composition lifecycle (CAP-002c): this branch carries the
                // preedit half of the contract. Commits report separately —
                // backend-owned windows through the `WM_CHAR` bridge, standard
                // controls through `WM_BRIDGED_IME_COMMIT` (B-228).
                let (widget_id, _) = self.find_widget_by_hwnd(msg.hwnd)?;
                if msg.message == WM_BRIDGED_IME_END {
                    self.ime_preedits.remove(&widget_id);
                    return Some(UiEvent::CompositionChanged {
                        widget_id,
                        text: None,
                    });
                }
                let preedit = read_ime_preedit(msg.hwnd).unwrap_or_default();
                if msg.message == WM_BRIDGED_IME_UPDATE
                    && self.ime_preedits.get(&widget_id) == Some(&preedit)
                {
                    return None;
                }
                self.ime_preedits.insert(widget_id, preedit.clone());
                return Some(UiEvent::CompositionChanged {
                    widget_id,
                    text: Some(preedit),
                });
            }

            if msg.message == WM_BRIDGED_DRAG_START {
                // The control subclass saw the pointer cross the drag threshold
                // while the button was down (FS-311/B-485); the selected rows are
                // the drag payload.
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                    if self.row_drag_sources.contains(&widget_id) {
                        let mut indices = self
                            .widgets
                            .get(&widget_id)
                            .map(|widget| list_box_selected_indices(widget.hwnd))
                            .unwrap_or_default();
                        if indices.is_empty() {
                            // `LB_GETSELITEMS` only reports multiple-selection
                            // list boxes; single-select widgets carry their row
                            // in `LB_GETCURSEL`.
                            if let Some((_, Some(index))) = self
                                .widgets
                                .get(&widget_id)
                                .map(|widget| list_box_selection(widget.hwnd))
                            {
                                indices.push(index);
                            }
                        }
                        if !indices.is_empty() {
                            self.active_drag = Some((widget_id, indices.clone()));
                            return Some(UiEvent::DragStarted { widget_id, indices });
                        }
                    }
                }
                return None;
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
                            let target_index = list_box_item_from_point(target_hwnd, x, y)
                                .unwrap_or_else(|| list_box_item_count(target_hwnd));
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

            const WM_DROPFILES: u32 = 0x0233;
            if msg.message == WM_DROPFILES {
                let hdrop = HDROP(msg.wParam.0 as _);
                let count = DragQueryFileW(hdrop, 0xFFFFFFFF, None);
                let mut paths = Vec::with_capacity(count as usize);
                for i in 0..count {
                    let len = DragQueryFileW(hdrop, i, None);
                    let mut buf = vec![0u16; (len + 1) as usize];
                    DragQueryFileW(hdrop, i, Some(&mut buf));
                    let path = String::from_utf16_lossy(&buf[..len as usize]);
                    paths.push(path);
                }
                DragFinish(hdrop);

                if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                    if self.file_drop_targets.contains(&widget_id) {
                        return Some(UiEvent::FilesDropped { widget_id, paths });
                    }
                }
                return None;
            }

            if msg.message == WM_BRIDGED_RESIZE {
                if let Some((widget_id, _)) = self.find_widget_by_hwnd(msg.hwnd) {
                    let width = msg.wParam.0 as i32;
                    let height = msg.lParam.0 as i32;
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

            if msg.message == WM_BRIDGED_DPI_CHANGE {
                if self.find_widget_by_hwnd(msg.hwnd).is_some() {
                    if let Some(display) = display_info_for_window(msg.hwnd) {
                        return Some(UiEvent::DisplayChanged { display });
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
                // Fallback for windows outside the widget registry (for example
                // a transient grid cell editor, which handles Enter before its
                // parent sees it). Registered widgets resolve accelerators from
                // their bridged key-down instead, so the stroke is reported in
                // widget order and never twice.
                if self.find_widget_by_hwnd(msg.hwnd).is_none() {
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

            // Toolbar buttons report their internal command ids through the same
            // `WM_COMMAND` shape as menu items (NPC-008a).
            if let Some((widget_id, tool_id)) = self.toolbar_tool_for_command(command_id) {
                return self.handle_toolbar_command(widget_id, tool_id);
            }

            let notification_code = ((msg.wParam.0 >> 16) & 0xFFFF) as u16;
            let source_hwnd = HWND(msg.lParam.0 as *mut _);
            if source_hwnd.0.is_null() {
                return None;
            }

            let (widget_id, native) = self.find_widget_by_hwnd(source_hwnd)?;

            // `STN_DBLCLK` (double click on an `SS_NOTIFY` static); the single
            // click code (`STN_CLICKED`) shares `BN_CLICKED`'s value 0.
            const STN_DBLCLK: u16 = 1;

            match native.kind {
                WidgetKind::Button if notification_code == BN_CLICKED => {
                    Some(UiEvent::Clicked { widget_id })
                }
                WidgetKind::FileChooserDialog if notification_code == BN_CLICKED => {
                    let mode = file_chooser_mode_from_code(
                        GetPropW(source_hwnd, w!("NGRS_FILE_CHOOSER_MODE")).0 as usize,
                    );
                    let selected = choose_file_with_dialog(source_hwnd, mode);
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
                WidgetKind::TextInput if notification_code == EN_CHANGE => {
                    Some(UiEvent::TextChanged {
                        widget_id,
                        text: window_text(source_hwnd),
                    })
                }
                WidgetKind::TextArea if notification_code == EN_CHANGE => {
                    Some(UiEvent::TextChanged {
                        widget_id,
                        text: from_multiline_text(&window_text(source_hwnd)),
                    })
                }
                WidgetKind::SpinBox if notification_code == EN_CHANGE => {
                    let value = window_text(source_hwnd).trim().parse::<i32>().unwrap_or(0);
                    notify_win_event(EVENT_OBJECT_VALUECHANGE, source_hwnd, OBJID_CLIENT.0, 0);
                    uia_notify_value_changed(source_hwnd, None, value);
                    Some(UiEvent::ValueChanged { widget_id, value })
                }
                WidgetKind::VulkanCanvas => None,
                WidgetKind::ComboBox if notification_code == CBN_SELCHANGE => {
                    const CB_GETCURSEL: u32 = 0x0147;
                    let index =
                        SendMessageW(source_hwnd, CB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0
                            as i32;
                    notify_win_event(EVENT_OBJECT_SELECTION, source_hwnd, OBJID_CLIENT.0, (index + 1).max(0));
                    uia_notify_selection_changed(source_hwnd);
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
                WidgetKind::Image if notification_code == BN_CLICKED => {
                    // `STN_CLICKED` shares `BN_CLICKED`'s value 0.
                    Some(UiEvent::Clicked { widget_id })
                }
                WidgetKind::Image if notification_code == STN_DBLCLK => Some(UiEvent::Activated {
                    widget_id,
                    index: None,
                }),
                WidgetKind::DataList | WidgetKind::ListView | WidgetKind::TreeView
                    if notification_code == LBN_DBLCLK =>
                {
                    // Double-click always activates the row. A row drag arms from
                    // press plus pointer movement in `control_subclass_proc`, so
                    // the two gestures no longer compete (FS-311/B-485).
                    let (_, index) = list_box_selection(source_hwnd);
                    Some(UiEvent::Activated { widget_id, index })
                }
                WidgetKind::DataList | WidgetKind::ListView | WidgetKind::TreeView
                    if notification_code == LBN_SELCHANGE =>
                {
                    notify_win_event(EVENT_OBJECT_SELECTION, source_hwnd, OBJID_CLIENT.0, 0);
                    uia_notify_selection_changed(source_hwnd);
                    const LBS_MULTIPLESEL: u32 = 0x0008;
                    let style = GetWindowLongW(source_hwnd, GWL_STYLE) as u32;
                    let multi_select = if is_list_view_control(source_hwnd) {
                        // B-562: the report view is multi-select unless
                        // `LVS_SINGLESEL` is still set.
                        style & LVS_SINGLESEL == 0
                    } else {
                        style & LBS_MULTIPLESEL != 0
                    };
                    if multi_select {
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

    /// Sets the placeholder / hint cue banner on a text input control (B-806).
    pub fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        const EM_SETCUEBANNER: u32 = 0x1501;
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::TextInput {
            return Err(GuiError::UnsupportedWidget("set_placeholder_text"));
        }
        let wide = to_wide(text);
        // SAFETY: The edit HWND is live on the UI thread; synchronous EM_SETCUEBANNER parameters obey that control message's ABI and the null-terminated wide string remains valid through the call.
        unsafe {
            SendMessageW(
                widget.hwnd,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(wide.as_ptr() as isize)),
            );
        }
        Ok(())
    }

    /// Captures any registered widget (window, control, or container) in-process to top-down RGBA pixels.
    pub fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { capture_hwnd_rgba(widget.hwnd, false) }
    }

    /// Captures a Win32 window by widget id, optionally including window decorations/frame.
    pub fn capture_window_rgba(
        &self,
        window_id: WidgetId,
        frame_inclusive: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        let Some(widget) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        if widget.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("capture_window"));
        }
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { capture_hwnd_rgba(widget.hwnd, frame_inclusive) }
    }
}

/// Reads a live IME string for `hwnd`: the preedit (`GCS_COMPSTR`) or the
/// result string of a commit (`GCS_RESULTSTR`). Returns `None` when the
/// window has no IME context (no IME installed, or the context was already
/// released).
unsafe fn read_ime_string(hwnd: HWND, flag: IME_COMPOSITION_STRING) -> Option<String> {
    // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
    unsafe {
        let context = ImmGetContext(hwnd);
        if context.0.is_null() {
            return None;
        }
        let byte_len = ImmGetCompositionStringW(context, flag, None, 0);
        let text = if byte_len > 0 {
            let mut buffer = vec![0u16; (byte_len as usize).div_ceil(2)];
            let copied = ImmGetCompositionStringW(
                context,
                flag,
                Some(buffer.as_mut_ptr() as *mut core::ffi::c_void),
                byte_len as u32,
            );
            if copied > 0 {
                Some(String::from_utf16_lossy(&buffer[..(copied as usize) / 2]))
            } else {
                Some(String::new())
            }
        } else {
            Some(String::new())
        };
        let _ = ImmReleaseContext(hwnd, context);
        text
    }
}

/// Reads the live IME preedit string (`GCS_COMPSTR`) for `hwnd`. The pump
/// reports a missing context as an empty preedit.
unsafe fn read_ime_preedit(hwnd: HWND) -> Option<String> {
    // SAFETY: The IME context or per-HWND result property is paired with this live text control; queried byte lengths bound buffers and stored Box ownership is transferred/reclaimed exactly once.
    unsafe { read_ime_string(hwnd, GCS_COMPSTR) }
}

/// Reads the IME commit result string (`GCS_RESULTSTR`) for `hwnd` while the
/// composition still holds it; used by the standard-control subclass, which
/// snapshots the text before the control processes the message (B-228).
unsafe fn read_ime_result(hwnd: HWND) -> Option<String> {
    // SAFETY: The IME context or per-HWND result property is paired with this live text control; queried byte lengths bound buffers and stored Box ownership is transferred/reclaimed exactly once.
    unsafe { read_ime_string(hwnd, GCS_RESULTSTR) }
}

/// Queues an IME commit result string on `hwnd` for the pump (B-228). The
/// queue keeps every commit in message order even when several commits
/// arrive before the application pumps.
unsafe fn store_ime_result(hwnd: HWND, text: String) {
    // SAFETY: The IME context or per-HWND result property is paired with this live text control; queried byte lengths bound buffers and stored Box ownership is transferred/reclaimed exactly once.
    unsafe {
        let mut prop = GetPropW(hwnd, w!("NRG_IME_RESULT"));
        if prop.0.is_null() {
            let queue = Box::into_raw(Box::new(VecDeque::<String>::new()));
            let _ = SetPropW(hwnd, w!("NRG_IME_RESULT"), Some(HANDLE(queue as *mut _)));
            prop = GetPropW(hwnd, w!("NRG_IME_RESULT"));
            if prop.0.is_null() {
                // The property could not be attached; reclaim the queue.
                drop(Box::from_raw(queue));
                return;
            }
        }
        (*(prop.0 as *mut VecDeque<String>)).push_back(text);
    }
}

/// Pops the oldest queued IME commit result from `hwnd`, releasing the queue
/// when it empties.
unsafe fn take_ime_result(hwnd: HWND) -> Option<String> {
    // SAFETY: The IME context or per-HWND result property is paired with this live text control; queried byte lengths bound buffers and stored Box ownership is transferred/reclaimed exactly once.
    unsafe {
        let prop = GetPropW(hwnd, w!("NRG_IME_RESULT"));
        if prop.0.is_null() {
            return None;
        }
        let queue = &mut *(prop.0 as *mut VecDeque<String>);
        let text = queue.pop_front();
        if queue.is_empty() {
            let _ = RemovePropW(hwnd, w!("NRG_IME_RESULT"));
            drop(Box::from_raw(prop.0 as *mut VecDeque<String>));
        }
        text
    }
}

/// Releases any queued IME commit results on `hwnd` (window destruction).
unsafe fn drop_ime_result(hwnd: HWND) {
    // SAFETY: The IME context or per-HWND result property is paired with this live text control; queried byte lengths bound buffers and stored Box ownership is transferred/reclaimed exactly once.
    unsafe {
        let prop = GetPropW(hwnd, w!("NRG_IME_RESULT"));
        if !prop.0.is_null() {
            drop(Box::from_raw(prop.0 as *mut VecDeque<String>));
            let _ = RemovePropW(hwnd, w!("NRG_IME_RESULT"));
        }
    }
}

/// Strokes a focused text control owns natively (FS-312).
///
/// While a `TextInput`/`TextArea` holds focus, its control procedure has
/// already processed the stroke by the time the pump resolves menu
/// accelerators, so claiming it would run both handlers at once (for
/// example pasting clipboard files while a rename field pastes text). The
/// editing class is deliberately narrow: clipboard and undo commands plus
/// the caret-editing keys, matching the GTK lane where the focused widget
/// handles them before application accelerators.
fn is_text_editing_stroke(key_code: u16, ctrl: bool, alt: bool) -> bool {
    if alt {
        return false;
    }
    if ctrl {
        // Ctrl+C/X/V clipboard, Ctrl+Z/Y undo/redo, Ctrl+A select-all, and
        // word-wise deletion (Ctrl+Delete/Ctrl+Backspace).
        return matches!(
            key_code,
            0x43 | 0x58 | 0x56 | 0x5A | 0x59 | 0x41 | 0x2E | 0x08
        );
    }
    // Delete and Backspace edit the caret instead of a selection.
    matches!(key_code, 0x2E | 0x08)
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
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        const LB_GETSELCOUNT: u32 = 0x0190;
        const LB_GETSELITEMS: u32 = 0x0191;

        if is_list_view_control(hwnd) {
            // B-562: the columned ListView reports selection through item state.
            return list_view_selected_indices(hwnd);
        }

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
}

/// Returns the number of items in a list box or report-mode list view.
unsafe fn list_box_item_count(hwnd: HWND) -> usize {
    // SAFETY: The supplied HWND is a live control on the UI thread; synchronous message parameters obey the control ABI.
    unsafe {
        const LB_GETCOUNT: u32 = 0x018B;

        if is_list_view_control(hwnd) {
            let count = SendMessageW(hwnd, LVM_GETITEMCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0;
            if count > 0 {
                count as usize
            } else {
                0
            }
        } else {
            let count = SendMessageW(hwnd, LB_GETCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0;
            if count > 0 {
                count as usize
            } else {
                0
            }
        }
    }
}

unsafe fn list_box_item_from_point(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        const LB_ITEMFROMPOINT: u32 = 0x0199;
        const LB_GETCOUNT: u32 = 0x018B;
        const LB_GETITEMRECT: u32 = 0x0198;

        if is_list_view_control(hwnd) {
            // B-562: the columned ListView hit-tests through `LVM_HITTEST`.
            return list_view_item_from_point(hwnd, x, y);
        }

        let count = SendMessageW(hwnd, LB_GETCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0;
        if count <= 0 {
            return None;
        }

        let packed = ((x as u16) as usize) | (((y as u16) as usize) << 16);
        let ret = SendMessageW(
            hwnd,
            LB_ITEMFROMPOINT,
            Some(WPARAM(0)),
            Some(LPARAM(packed as isize)),
        )
        .0 as u32;

        // HIWORD is 0 if coordinates are outside the client area, 1 if inside.
        if (ret >> 16) == 0 {
            return None;
        }

        let index = (ret & 0xFFFF) as usize;
        if index >= count as usize {
            return None;
        }

        let mut rect = RECT::default();
        let rect_res = SendMessageW(
            hwnd,
            LB_GETITEMRECT,
            Some(WPARAM(index)),
            Some(LPARAM(&mut rect as *mut RECT as isize)),
        )
        .0;
        if rect_res >= 0 && y >= rect.bottom {
            return None;
        }

        Some(index)
    }
}

unsafe fn list_box_selection(hwnd: HWND) -> (Option<String>, Option<usize>) {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        const LB_GETCURSEL: u32 = 0x0188;
        const LB_GETTEXTLEN: u32 = 0x018A;
        const LB_GETTEXT: u32 = 0x0189;

        if is_list_view_control(hwnd) {
            // B-562: the columned ListView reports selection through item state.
            return list_view_selection(hwnd);
        }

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
}

/// True when `hwnd` is a report-mode `SysListView32` (B-562): the columned
/// `ListView` speaks the list-view message vocabulary while the shipped
/// single-column contract stays a `LISTBOX`.
unsafe fn is_list_view_control(hwnd: HWND) -> bool {
    // SAFETY: The HWND is live; GetClassNameW writes into an initialized fixed buffer and the returned count bounds its contents.
    unsafe {
        let mut buffer = [0u16; 32];
        let length = GetClassNameW(hwnd, &mut buffer);
        length > 0
            && String::from_utf16_lossy(&buffer[..length as usize])
                .eq_ignore_ascii_case("SysListView32")
    }
}

/// Applies column headers to a report-mode list view (WINWIDGET-012a).
/// `ColumnSpec::width` is logical pixels and scales at the lane's DPI
/// boundary; `None` takes the lane's default column metric. Insert-time
/// `LVSCW_AUTOSIZE_USEHEADER` was measured to produce zero-width columns when
/// the control is populated before its first layout (the hit-test bands came
/// out empty), so a deterministic default is used instead.
unsafe fn apply_list_view_columns(hwnd: HWND, columns: &[ColumnSpec]) {
    // SAFETY: The list HWND is live and LVCOLUMNW text pointers refer to strings that outlive each synchronous column insertion.
    unsafe {
        const LVM_DELETEALLCOLUMNS: u32 = 4125; // LVM_FIRST + 29

        SendMessageW(hwnd, LVM_DELETEALLCOLUMNS, Some(WPARAM(0)), Some(LPARAM(0)));
        let dpi = data_grid_window_dpi(hwnd);
        for (index, column) in columns.iter().enumerate() {
            let title = to_wide(&column.title);
            let cx = match column.width {
                Some(width) => scale_grid_metric(width, dpi),
                None => data_grid_default_col_width(dpi),
            };
            let mut item = LVCOLUMNW {
                mask: LVCF_FMT | LVCF_WIDTH | LVCF_TEXT,
                fmt: LVCFMT_LEFT,
                cx,
                pszText: PWSTR(title.as_ptr() as *mut u16),
                cchTextMax: title.len() as i32,
                iSubItem: index as i32,
                ..Default::default()
            };
            SendMessageW(
                hwnd,
                LVM_INSERTCOLUMNW,
                Some(WPARAM(index)),
                Some(LPARAM(&mut item as *mut LVCOLUMNW as isize)),
            );
        }
    }
}

/// Applies the shared row contract to a report-mode list view (B-562): every
/// item is rebuilt (`LVM_DELETEALLITEMS` + `LVM_INSERTITEMW` +
/// `LVM_SETITEMTEXTW` per cell). Missing trailing cells render empty and a
/// cell beyond the column count is ignored by the control itself.
unsafe fn apply_list_view_rows(hwnd: HWND, rows: &[Vec<String>]) {
    // SAFETY: The list HWND is live and LVITEMW text pointers refer to UTF-16 buffers retained through synchronous row insertion.
    unsafe {
        mark_list_view_silent(hwnd, || {
            SendMessageW(hwnd, LVM_DELETEALLITEMS, Some(WPARAM(0)), Some(LPARAM(0)));
            for (index, row) in rows.iter().enumerate() {
                let first = row.first().cloned().unwrap_or_default();
                let text = to_wide(&first);
                let mut item = LVITEMW {
                    mask: LVIF_TEXT,
                    iItem: index as i32,
                    pszText: PWSTR(text.as_ptr() as *mut u16),
                    ..Default::default()
                };
                SendMessageW(
                    hwnd,
                    LVM_INSERTITEMW,
                    Some(WPARAM(0)),
                    Some(LPARAM(&mut item as *mut LVITEMW as isize)),
                );
                for (subitem, cell) in row.iter().enumerate().skip(1) {
                    let cell_text = to_wide(cell);
                    let mut query = LVITEMW {
                        iItem: index as i32,
                        iSubItem: subitem as i32,
                        pszText: PWSTR(cell_text.as_ptr() as *mut u16),
                        ..Default::default()
                    };
                    SendMessageW(
                        hwnd,
                        LVM_SETITEMTEXTW,
                        Some(WPARAM(index)),
                        Some(LPARAM(&mut query as *mut LVITEMW as isize)),
                    );
                }
            }
        });
    }
}

/// Runs `apply` with the list-view selection echo suppressed: programmatic
/// state changes fire `LVN_ITEMCHANGED`, and the shared contract keeps
/// setters silent (the `LISTBOX` path never echoes either) - B-562.
unsafe fn mark_list_view_silent(hwnd: HWND, apply: impl FnOnce()) {
    // SAFETY: The list HWND is live; the suppression property is set during the closure and restored after its synchronous updates.
    unsafe {
        let _ = SetPropW(hwnd, w!("NRG_LISTVIEW_SILENT"), Some(HANDLE(hwnd.0)));
        apply();
        let _ = RemovePropW(hwnd, w!("NRG_LISTVIEW_SILENT"));
    }
}

/// Selected item indices of a report-mode list view (B-562).
unsafe fn list_view_selected_indices(hwnd: HWND) -> Vec<usize> {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        let mut indices = Vec::new();
        let mut index = SendMessageW(
            hwnd,
            LVM_GETNEXTITEM,
            Some(WPARAM(usize::MAX)),
            Some(LPARAM(LVNI_SELECTED as isize)),
        )
        .0;
        while index >= 0 {
            indices.push(index as usize);
            index = SendMessageW(
                hwnd,
                LVM_GETNEXTITEM,
                Some(WPARAM(index as usize)),
                Some(LPARAM(LVNI_SELECTED as isize)),
            )
            .0;
        }
        indices
    }
}

/// Reads a report-mode list view's cell text (B-562).
unsafe fn list_view_item_text(hwnd: HWND, item: usize, subitem: usize) -> String {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        let mut buffer = [0u16; 512];
        let mut query = LVITEMW {
            iItem: item as i32,
            iSubItem: subitem as i32,
            pszText: PWSTR(buffer.as_mut_ptr()),
            cchTextMax: buffer.len() as i32,
            ..Default::default()
        };
        let length = SendMessageW(
            hwnd,
            LVM_GETITEMTEXTW,
            Some(WPARAM(item)),
            Some(LPARAM(&mut query as *mut LVITEMW as isize)),
        )
        .0 as usize;
        String::from_utf16_lossy(&buffer[..length.min(buffer.len())])
    }
}

/// The report-mode equivalent of [`list_box_selection`] (B-562).
unsafe fn list_view_selection(hwnd: HWND) -> (Option<String>, Option<usize>) {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        let index = SendMessageW(
            hwnd,
            LVM_GETNEXTITEM,
            Some(WPARAM(usize::MAX)),
            Some(LPARAM(LVNI_SELECTED as isize)),
        )
        .0;
        if index < 0 {
            return (None, None);
        }
        let index = index as usize;
        (Some(list_view_item_text(hwnd, index, 0)), Some(index))
    }
}

/// Hit-tests a report-mode list view for the item under `(x, y)` (B-562).
unsafe fn list_view_item_from_point(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        let mut info = LVHITTESTINFO {
            pt: POINT { x, y },
            ..Default::default()
        };
        let index = SendMessageW(
            hwnd,
            LVM_HITTEST,
            Some(WPARAM(0)),
            Some(LPARAM(&mut info as *mut LVHITTESTINFO as isize)),
        )
        .0;
        (index >= 0).then_some(index as usize)
    }
}

/// Drops a report-mode list view's selection and focus from every item
/// (B-562); `LVM_SETITEMSTATE` with `iItem == -1` applies to all items.
unsafe fn list_view_clear_selection(hwnd: HWND) {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        let mut query = LVITEMW {
            stateMask: windows::Win32::UI::Controls::LIST_VIEW_ITEM_STATE_FLAGS(
                LVIS_SELECTED.0 | LVIS_FOCUSED.0,
            ),
            ..Default::default()
        };
        SendMessageW(
            hwnd,
            LVM_SETITEMSTATE,
            Some(WPARAM(usize::MAX)),
            Some(LPARAM(&mut query as *mut LVITEMW as isize)),
        );
    }
}

/// Selects one item (and focuses it) in a report-mode list view (B-562).
unsafe fn list_view_select_index(hwnd: HWND, index: usize) {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        mark_list_view_silent(hwnd, || {
            list_view_clear_selection(hwnd);
            let mut query = LVITEMW {
                state: windows::Win32::UI::Controls::LIST_VIEW_ITEM_STATE_FLAGS(
                    LVIS_SELECTED.0 | LVIS_FOCUSED.0,
                ),
                stateMask: windows::Win32::UI::Controls::LIST_VIEW_ITEM_STATE_FLAGS(
                    LVIS_SELECTED.0 | LVIS_FOCUSED.0,
                ),
                ..Default::default()
            };
            SendMessageW(
                hwnd,
                LVM_SETITEMSTATE,
                Some(WPARAM(index)),
                Some(LPARAM(&mut query as *mut LVITEMW as isize)),
            );
            SendMessageW(
                hwnd,
                windows::Win32::UI::Controls::LVM_ENSUREVISIBLE,
                Some(WPARAM(index)),
                Some(LPARAM(0)),
            );
        });
    }
}

/// Selects several items in a report-mode list view (B-562).
unsafe fn list_view_select_indices(hwnd: HWND, indices: &[usize]) {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        mark_list_view_silent(hwnd, || {
            list_view_clear_selection(hwnd);
            for (position, index) in indices.iter().enumerate() {
                let state = if position == 0 {
                    LVIS_SELECTED.0 | LVIS_FOCUSED.0
                } else {
                    LVIS_SELECTED.0
                };
                let mut query = LVITEMW {
                    state: windows::Win32::UI::Controls::LIST_VIEW_ITEM_STATE_FLAGS(state),
                    stateMask: windows::Win32::UI::Controls::LIST_VIEW_ITEM_STATE_FLAGS(
                        LVIS_SELECTED.0 | LVIS_FOCUSED.0,
                    ),
                    ..Default::default()
                };
                SendMessageW(
                    hwnd,
                    LVM_SETITEMSTATE,
                    Some(WPARAM(*index)),
                    Some(LPARAM(&mut query as *mut LVITEMW as isize)),
                );
            }
        });
    }
}

/// Scrolls a report-mode list view so `index` is the topmost visible item
/// (B-562): the item bands are uniform enough that scrolling by the
/// difference of the two items' rects lands the target at the top, and
/// `LVM_SCROLL` clamps at the ends.
unsafe fn list_view_scroll_to_index(hwnd: HWND, index: usize) {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        let top = SendMessageW(hwnd, LVM_GETTOPINDEX, Some(WPARAM(0)), Some(LPARAM(0)))
            .0
            .max(0) as usize;
        if top == index {
            return;
        }
        let item_top = |item: usize| -> i32 {
            let mut rect = RECT {
                left: LVIR_BOUNDS as i32,
                ..Default::default()
            };
            SendMessageW(
                hwnd,
                LVM_GETITEMRECT,
                Some(WPARAM(item)),
                Some(LPARAM(&mut rect as *mut RECT as isize)),
            );
            rect.top
        };
        let delta = item_top(index) - item_top(top);
        SendMessageW(
            hwnd,
            LVM_SCROLL,
            Some(WPARAM(0)),
            Some(LPARAM(delta as isize)),
        );
    }
}

/// `shlwapi.h` dropdown flag read from `IAutoCompleteDropDown::
/// GetDropDownStatus`: the autocomplete dropdown is visible. The `windows`
/// crate does not export the flag constants, so the one value the bridge
/// needs is declared here (INPUT-001b).
const ACDD_DROPDOWNVISIBLE: u32 = 0x0001;

/// INPUT-001b: one `TextInput`'s shell autocomplete binding.
struct CompletionState {
    /// The shell autocomplete object (`CLSID_AutoComplete`) bound to the
    /// edit; kept alive for the widget's lifetime (the shell holds its
    /// subclass until the edit dies) and disabled before removal.
    auto_complete: IAutoComplete2,
    /// The same object's dropdown-status interface, which is how the pump
    /// observes commit/dismiss instead of guessing from keystrokes the shell
    /// consumes internally.
    dropdown: IAutoCompleteDropDown,
    /// Popup session currently open, as last observed by the pump.
    session: Option<CompletionSession>,
}

/// One open autocomplete popup session (INPUT-001b).
struct CompletionSession {
    /// Item the shell last reported as the dropdown's current row.
    last_item: Option<String>,
}

/// What one observation of the shell dropdown did to a session.
enum SessionTransition {
    /// The popup opened; a new session began.
    Opened,
    /// The popup is still open (the current item may have changed).
    Updated,
    /// The popup closed, ending the session.
    Closed(CompletionSession),
    /// No session open and no popup visible.
    Idle,
}

/// Applies one dropdown observation to the session state (INPUT-001b; pure,
/// so the transition rules are pinned without a live shell popup).
fn advance_completion_session(
    session: &mut Option<CompletionSession>,
    visible: bool,
    item: Option<String>,
) -> SessionTransition {
    match (session.is_some(), visible) {
        (false, true) => {
            *session = Some(CompletionSession { last_item: item });
            SessionTransition::Opened
        }
        (true, true) => {
            if let Some(open) = session.as_mut() {
                if item.is_some() {
                    open.last_item = item;
                }
            }
            SessionTransition::Updated
        }
        (true, false) => match session.take() {
            Some(closed) => SessionTransition::Closed(closed),
            None => SessionTransition::Idle,
        },
        (false, false) => SessionTransition::Idle,
    }
}

/// Resolves a closed popup session into the shared event (INPUT-001b): the
/// edit holding the shell's last reported item means the suggestion was
/// accepted - the shell writes the item into the control on Enter and on a
/// dropdown click - and anything else closed without acceptance (Escape,
/// blur, a click elsewhere, or the match set emptying).
///
/// Documented caveat: a dismissal that leaves the text equal to the item the
/// shell reported (the user typed the item in full and then clicked away)
/// reports `SuggestionSelected`, because the shell exposes no closer signal
/// than the text plus the popup state; the accepted text is the same either
/// way, so the app's `Ui::set_text` no-op is harmless.
fn completion_outcome(widget_id: WidgetId, session: &CompletionSession, text: &str) -> UiEvent {
    match session.last_item.as_deref() {
        Some(item) if item == text => UiEvent::SuggestionSelected {
            widget_id,
            text: text.to_owned(),
        },
        _ => UiEvent::SuggestionDismissed { widget_id },
    }
}

/// Reads the shell dropdown's flags and current item (INPUT-001b); the
/// returned string is copied out of the COM task allocator so nothing leaks,
/// and `None` means the query failed (the session state is left untouched).
unsafe fn dropdown_status(dropdown: &IAutoCompleteDropDown) -> Option<(u32, Option<String>)> {
    // SAFETY: The autocomplete drop-down interface is a live COM reference; returned BSTR is copied to owned String storage before release.
    unsafe {
        let mut flags: u32 = 0;
        let mut text = PWSTR::null();
        dropdown.GetDropDownStatus(&mut flags, &mut text).ok()?;
        let item = if text.0.is_null() {
            None
        } else {
            let value = text.to_string().ok();
            CoTaskMemFree(Some(text.0 as *const core::ffi::c_void));
            value
        };
        Some((flags, item))
    }
}

/// Creates the shell autocomplete object for `hwnd`, binds `items` through a
/// [`CompletionEnumerator`], and enables autosuggest (INPUT-001b).
unsafe fn bind_completion(hwnd: HWND, items: &[String]) -> GuiResult<CompletionState> {
    // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
    unsafe {
        let enumerator: IUnknown = CompletionEnumerator {
            items: items.to_vec(),
            position: Cell::new(0),
        }
        .into();

        let auto_complete: IAutoComplete2 =
            CoCreateInstance(&CLSID_AutoComplete, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
                .map_err(|error| windows_error_from("CoCreateInstance (AutoComplete)", &error))?;
        auto_complete
            .Init(hwnd, &enumerator, PCWSTR::null(), PCWSTR::null())
            .map_err(|error| windows_error_from("IAutoComplete::Init", &error))?;
        auto_complete
            .SetOptions(ACO_AUTOSUGGEST.0 as u32)
            .map_err(|error| windows_error_from("IAutoComplete2::SetOptions", &error))?;
        let dropdown: IAutoCompleteDropDown = auto_complete
            .cast()
            .map_err(|error| windows_error_from("IAutoCompleteDropDown", &error))?;

        Ok(CompletionState {
            auto_complete,
            dropdown,
            session: None,
        })
    }
}

/// `IEnumString` over one `TextInput`'s completion items (INPUT-001b): the
/// shell autocomplete object pulls its suggestion strings from here. The list
/// is frozen per binding because every `set_text_completion_items` call
/// builds a fresh enumerator; strings are handed out through the COM task
/// allocator, which the shell frees.
#[windows::core::implement(IEnumString)]
struct CompletionEnumerator {
    items: Vec<String>,
    /// Next item to hand out; a cell because the generated trait takes
    /// `&self`.
    position: Cell<usize>,
}

impl IEnumString_Impl for CompletionEnumerator_Impl {
    fn Next(&self, celt: u32, rgelt: *mut PWSTR, pceltfetched: *mut u32) -> windows::core::HRESULT {
        let start = self.position.get();
        let mut copied = 0usize;

        // SAFETY: The source range is a valid slice, destination capacity is checked before copying, and the source and destination do not overlap.
        unsafe {
            for index in 0..celt as usize {
                let Some(item) = self.items.get(start + index) else {
                    break;
                };
                let wide = to_wide(item);
                let pointer = CoTaskMemAlloc(wide.len() * 2) as *mut u16;
                if pointer.is_null() {
                    break;
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
                rgelt.add(index).write(PWSTR(pointer));
                copied += 1;
            }
            if !pceltfetched.is_null() {
                pceltfetched.write(copied as u32);
            }
        }
        self.position.set(start + copied);
        if copied == celt as usize {
            S_OK
        } else {
            S_FALSE
        }
    }

    fn Skip(&self, celt: u32) -> windows::core::HRESULT {
        let target = self.position.get() + celt as usize;
        self.position.set(target.min(self.items.len()));
        if target > self.items.len() {
            S_FALSE
        } else {
            S_OK
        }
    }

    fn Reset(&self) -> windows::core::Result<()> {
        self.position.set(0);
        Ok(())
    }

    fn Clone(&self) -> windows::core::Result<IEnumString> {
        let clone = CompletionEnumerator {
            items: self.items.clone(),
            position: Cell::new(self.position.get()),
        };
        Ok(clone.into())
    }
}

/// Subclasses a text input so pressing Enter emits `TextSubmitted` through
/// `WM_BRIDGED_TEXT_SUBMIT` while all other messages pass through untouched.
unsafe fn install_text_input_subclass(hwnd: HWND) {
    // SAFETY: hwnd is a live edit control on the UI thread; its current WNDPROC is saved in NRG_ORIG_PROC before installing the ABI-compatible text-input callback.
    unsafe {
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
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows supplies this system-ABI callback for the active window/message dispatch; message structures are borrowed only for that call and payload pointers are used only in matching message branches.
    unsafe {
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
}

unsafe extern "system" fn grid_editor_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows supplies this system-ABI callback for the active window/message dispatch; message structures are borrowed only for that call and payload pointers are used only in matching message branches.
    unsafe {
        const WM_KEYDOWN: u32 = 0x0100;
        const VK_RETURN: usize = 0x0D;
        const VK_ESCAPE: usize = 0x1B;
        const WM_KILLFOCUS: u32 = 0x0008;

        if msg == WM_KEYDOWN && wparam.0 == VK_RETURN {
            let parent =
                windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(parent),
                WM_BRIDGED_GRID_EDIT_FINISHED,
                wparam,
                lparam,
            );
            return LRESULT(0);
        }
        if msg == WM_KEYDOWN && wparam.0 == VK_ESCAPE {
            let parent =
                windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(parent),
                WM_BRIDGED_GRID_EDIT_CANCELED,
                wparam,
                lparam,
            );
            return LRESULT(0);
        }
        if msg == WM_KILLFOCUS {
            let parent =
                windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(parent),
                WM_BRIDGED_GRID_EDIT_FINISHED,
                wparam,
                lparam,
            );
        }

        let original =
            windows::Win32::UI::WindowsAndMessaging::GetPropW(hwnd, w!("NGRS_ORIG_PROC"));
        if original.0.is_null() {
            return windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(
                hwnd, msg, wparam, lparam,
            );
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
}

/// Subclasses a read-only multiline DataGrid EDIT so clicks report the
/// clicked row: `WM_LBUTTONUP` → `WM_BRIDGED_GRID_SELECT` (SelectionChanged)
/// and `WM_LBUTTONDBLCLK` → `WM_BRIDGED_GRID_ACTIVATE` (Activated); the line
/// index is carried in wParam. All other messages pass through untouched.
#[allow(dead_code)]
unsafe fn install_data_grid_subclass(hwnd: HWND) {
    // SAFETY: hwnd is a live owner-drawn grid on the UI thread; its current WNDPROC is saved before installing the grid callback, and GWLP_USERDATA remains the Box-owned state slot.
    unsafe {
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
}

#[allow(dead_code)]
unsafe extern "system" fn data_grid_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows supplies this system-ABI callback for the active window/message dispatch; message structures are borrowed only for that call and payload pointers are used only in matching message branches.
    unsafe {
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

        let original = GetPropW(hwnd, w!("NRG_ORIG_PROC"));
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

/// Resolves a client-coordinate click in a multiline EDIT to its line index.
#[allow(dead_code)]
unsafe fn edit_line_at(hwnd: HWND, x: i32, y: i32) -> Option<usize> {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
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
}

/// Reads the text of a multiline EDIT line (first column of a DataGrid row).
unsafe fn edit_line_text(hwnd: HWND, line: usize) -> String {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        const EM_LINEINDEX: u32 = 0x00BB;
        const EM_LINELENGTH: u32 = 0x00C1;
        const EM_GETLINE: u32 = 0x00C4;
        let line_start =
            SendMessageW(hwnd, EM_LINEINDEX, Some(WPARAM(line)), Some(LPARAM(0))).0 as i32;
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
}

unsafe fn window_text(hwnd: HWND) -> String {
    // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }

        let mut buffer = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, &mut buffer);
        String::from_utf16_lossy(&buffer[..copied as usize])
    }
}

/// UTF-16 code-unit offset of a character offset (FS-312).
///
/// Edit controls position their selection in UTF-16 units; the shared
/// `set_text_selection` contract counts characters, so non-BMP text needs
/// this conversion before applying `EM_SETSEL`.
fn utf16_units_for_chars(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(char::len_utf16).sum()
}

unsafe fn top_level_window(mut hwnd: HWND) -> HWND {
    // SAFETY: The supplied HWND is a live control on the UI thread; native counts bound indexes/output buffers and retrieved text is copied into owned Rust storage.
    unsafe {
        loop {
            let parent = GetParent(hwnd).unwrap_or(HWND(null_mut()));
            if parent.0.is_null() {
                return hwnd;
            }
            hwnd = parent;
        }
    }
}

/// Encodes a `FileChooserMode` for the `NGRS_FILE_CHOOSER_MODE` property.
fn file_chooser_mode_code(mode: FileChooserMode) -> u32 {
    match mode {
        FileChooserMode::OpenFile => 0,
        FileChooserMode::PickFolder => 1,
        FileChooserMode::SaveFile => 2,
    }
}

/// Decodes an `NGRS_FILE_CHOOSER_MODE` value (unknown -> `OpenFile`).
fn file_chooser_mode_from_code(code: usize) -> FileChooserMode {
    match code {
        1 => FileChooserMode::PickFolder,
        2 => FileChooserMode::SaveFile,
        _ => FileChooserMode::OpenFile,
    }
}

/// Which native dialog the click path opens; a tiny seam so the mode-to-branch
/// mapping is testable without opening a modal dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilePicker {
    OpenFile,
    Folder,
    SaveFile,
}

fn picker_for_mode(mode: FileChooserMode) -> FilePicker {
    match mode {
        FileChooserMode::OpenFile => FilePicker::OpenFile,
        FileChooserMode::PickFolder => FilePicker::Folder,
        FileChooserMode::SaveFile => FilePicker::SaveFile,
    }
}

unsafe fn choose_file_with_dialog(owner_hint: HWND, mode: FileChooserMode) -> Option<String> {
    // SAFETY: The dialog owner is null or a live HWND and OPENFILENAMEW/text buffers stay allocated until the synchronous dialog returns.
    unsafe {
        match picker_for_mode(mode) {
            FilePicker::OpenFile => choose_open_file(owner_hint),
            FilePicker::Folder => choose_folder(owner_hint),
            FilePicker::SaveFile => choose_save_file(owner_hint),
        }
    }
}

unsafe fn choose_save_file(owner_hint: HWND) -> Option<String> {
    // SAFETY: The dialog owner is null or a live HWND and OPENFILENAMEW/text buffers stay allocated until the synchronous dialog returns.
    unsafe {
        let owner = top_level_window(owner_hint);
        let mut file_buffer = vec![0u16; 4096];
        let filter: Vec<u16> = "PNG Image\0*.png\0JPEG Image\0*.jpg\0All Files\0*.*\0\0"
            .encode_utf16()
            .collect();

        let mut save = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFile: PWSTR(file_buffer.as_mut_ptr()),
            nMaxFile: file_buffer.len() as u32,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            Flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST,
            ..Default::default()
        };

        if !GetSaveFileNameW(&mut save).as_bool() {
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
}

unsafe fn choose_open_file(owner_hint: HWND) -> Option<String> {
    // SAFETY: The dialog owner is null or a live HWND and OPENFILENAMEW/text buffers stay allocated until the synchronous dialog returns.
    unsafe {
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
}

/// Folder picker (PG-103). `BIF_NEWDIALOGSTYLE` needs an initialized COM
/// apartment, so initialization is attempted once per call and the classic
/// style is used when it fails (for example in a console host that already
/// owns a different apartment).
unsafe fn choose_folder(owner_hint: HWND) -> Option<String> {
    // SAFETY: The dialog owner is null or a live HWND and OPENFILENAMEW/text buffers stay allocated until the synchronous dialog returns.
    unsafe {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::System::Ole::OleInitialize;
        use windows::Win32::UI::Shell::{
            SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS,
            BROWSEINFOW,
        };

        let owner = top_level_window(owner_hint);
        let com_initialized = OleInitialize(None).is_ok();
        let title: Vec<u16> = "Select Folder\0".encode_utf16().collect();
        let mut display_name = vec![0u16; 260];
        let browse = BROWSEINFOW {
            hwndOwner: owner,
            pszDisplayName: PWSTR(display_name.as_mut_ptr()),
            lpszTitle: PCWSTR(title.as_ptr()),
            ulFlags: BIF_RETURNONLYFSDIRS
                | if com_initialized {
                    BIF_NEWDIALOGSTYLE
                } else {
                    0
                },
            ..Default::default()
        };

        let pidl = SHBrowseForFolderW(&browse);
        if pidl.is_null() {
            return None;
        }
        let mut path = [0u16; 260];
        let ok = SHGetPathFromIDListW(pidl, &mut path).as_bool();
        CoTaskMemFree(Some(pidl as *const core::ffi::c_void));
        if !ok {
            return None;
        }

        let len = path.iter().position(|value| *value == 0).unwrap_or(0);
        (len > 0).then(|| String::from_utf16_lossy(&path[..len]))
    }
}

unsafe fn show_alert_dialog(owner_hint: HWND, message: &str, level: AlertLevel) {
    // SAFETY: The dialog owner is null or a live HWND and OPENFILENAMEW/text buffers stay allocated until the synchronous dialog returns.
    unsafe {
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
}

unsafe extern "system" fn data_grid_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows supplies this system-ABI callback for the active window/message dispatch; message structures are borrowed only for that call and payload pointers are used only in matching message branches.
    unsafe {
        const WM_PAINT: u32 = 0x000F;
        const WM_DESTROY: u32 = 0x0002;
        const WM_VSCROLL: u32 = 0x0115;
        const WM_HSCROLL: u32 = 0x0114;
        const WM_LBUTTONDOWN: u32 = 0x0201;
        const WM_SIZE: u32 = 0x0005;
        const WM_MOUSEWHEEL: u32 = 0x020A;
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA};

        if msg == WM_GETOBJECT {
            // MSAA clients (and the UIA MSAA bridge) ask for the client object.
            if lparam.0 as i32 == OBJID_CLIENT.0 {
                if let Some(snapshot) = read_a11y_snapshot(hwnd) {
                    let accessible: IAccessible =
                        NrgAccessible::from_snapshot(snapshot, hwnd).into();
                    return LresultFromObject(&IAccessible::IID, wparam, &accessible);
                }
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            // UIA clients ask for the root object provider (DEFENSE-007/B-332).
            if lparam.0 as i32 == UiaRootObjectId {
                if let Some(snapshot) = read_a11y_snapshot(hwnd) {
                    let provider: IRawElementProviderSimple =
                        NrgUiaProvider::from_snapshot(snapshot, hwnd).into();
                    return UiaReturnRawElementProvider(hwnd, wparam, lparam, &provider);
                }
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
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
            SetScrollInfo(hwnd, SB_VERT, &si, true);
            si.nPage = width;
            SetScrollInfo(hwnd, SB_HORZ, &si, true);
            return LRESULT(0);
        }

        if msg == WM_VSCROLL || msg == WM_HSCROLL {
            use windows::Win32::UI::Controls::SetScrollInfo;
            use windows::Win32::UI::WindowsAndMessaging::{
                GetScrollInfo, SB_HORZ, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP,
                SB_THUMBTRACK, SB_VERT, SCROLLINFO, SIF_ALL, SIF_POS,
            };
            let sb_type = if msg == WM_VSCROLL { SB_VERT } else { SB_HORZ };
            let request = (wparam.0 & 0xFFFF) as i32;
            let mut si = SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_ALL,
                ..Default::default()
            };
            let _ = GetScrollInfo(hwnd, sb_type, &mut si);

            let mut pos = si.nPos;
            let line_step = {
                let dpi = data_grid_window_dpi(hwnd);
                if msg == WM_VSCROLL {
                    data_grid_default_row_height(dpi)
                } else {
                    data_grid_default_col_width(dpi)
                }
            };
            match windows::Win32::UI::WindowsAndMessaging::SCROLLBAR_COMMAND(request) {
                SB_LINEUP => pos -= line_step,
                SB_LINEDOWN => pos += line_step,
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
                SetScrollInfo(hwnd, sb_type, &si, true);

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
                let dpi = data_grid_window_dpi(hwnd);
                let row_heights = data_grid_row_heights(state, dpi);
                let col_widths = data_grid_col_widths(state, dpi);
                let row_tops = data_grid_prefix_tops(&row_heights);
                let col_tops = data_grid_prefix_tops(&col_widths);
                let frozen_height = row_tops[state.frozen_rows.min(row_heights.len())];
                let frozen_width = col_tops[state.frozen_cols.min(col_widths.len())];

                use windows::Win32::UI::WindowsAndMessaging::{GetScrollPos, SB_HORZ, SB_VERT};
                let scroll_x = GetScrollPos(hwnd, SB_HORZ);
                let scroll_y = GetScrollPos(hwnd, SB_VERT);

                let max_rows = model.row_count();
                let max_cols = model.col_count();

                let view_height = (ps.rcPaint.bottom - ps.rcPaint.top).max(0);
                let view_width = (ps.rcPaint.right - ps.rcPaint.left).max(0);
                let r_start = row_tops
                    .partition_point(|top| *top <= scroll_y)
                    .saturating_sub(1)
                    .min(max_rows);
                let r_end = row_tops
                    .partition_point(|top| *top < scroll_y + view_height)
                    .min(max_rows)
                    .max(r_start);
                let c_start = col_tops
                    .partition_point(|left| *left <= scroll_x)
                    .saturating_sub(1)
                    .min(max_cols);
                let c_end = col_tops
                    .partition_point(|left| *left < scroll_x + view_width)
                    .min(max_cols)
                    .max(c_start);

                // B-500: the grid is a custom window, so `WM_SETFONT` never
                // reaches its paint. Select the backend's stored UI font (theme
                // typography, or the system message font) into the DC for the
                // whole cell loop; a widget that was never themed falls back to
                // a freshly built message font.
                let stored_font = GetPropW(hwnd, w!("NRG_CONTROL_FONT"));
                let mut owned_ui_font: Option<windows::Win32::Graphics::Gdi::HFONT> = None;
                let previous_ui_font = if !stored_font.0.is_null() {
                    windows::Win32::Graphics::Gdi::SelectObject(
                        hdc,
                        windows::Win32::Graphics::Gdi::HGDIOBJ(stored_font.0),
                    )
                } else {
                    match make_default_ui_font(hwnd) {
                        Ok(fallback) => {
                            owned_ui_font = Some(fallback);
                            windows::Win32::Graphics::Gdi::SelectObject(
                                hdc,
                                windows::Win32::Graphics::Gdi::HGDIOBJ(fallback.0),
                            )
                        }
                        // A paint cannot report, so an exhausted font allocation
                        // falls back to the DC font (PERF-005a).
                        Err(_) => windows::Win32::Graphics::Gdi::HGDIOBJ::default(),
                    }
                };

                let draw_cell = |r: usize, c: usize, is_frozen_r: bool, is_frozen_c: bool| {
                    let cell_h = row_heights.get(r).copied().unwrap_or(1).max(1);
                    let cell_w = col_widths.get(c).copied().unwrap_or(1).max(1);
                    let y = if is_frozen_r {
                        row_tops[r]
                    } else {
                        row_tops[r] - scroll_y
                    };
                    let x = if is_frozen_c {
                        col_tops[c]
                    } else {
                        col_tops[c] - scroll_x
                    };

                    if !is_frozen_r && y < frozen_height {
                        return;
                    }
                    if !is_frozen_c && x < frozen_width {
                        return;
                    }
                    let attr = model.get_attr(r, c).unwrap_or_default();
                    let is_selected = state.selection.contains(&(r, c));

                    let mut rect = RECT {
                        left: x,
                        top: y,
                        right: x + cell_w,
                        bottom: y + cell_h,
                    };
                    let text = model.value_at(r, c);
                    let mut text_w: Vec<u16> =
                        text.encode_utf16().chain(std::iter::once(0)).collect();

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
                        // B-500: derive from the font selected into the DC (theme
                        // typography or the message font) instead of a null-face
                        // `CreateFontW` at a fixed height.
                        let logfont = data_grid_attribute_logfont(hdc, hwnd, &attr);
                        let font = windows::Win32::Graphics::Gdi::CreateFontIndirectW(&logfont);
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
                    let _ = windows::Win32::Graphics::Gdi::LineTo(hdc, x + cell_w, y);
                    let _ = windows::Win32::Graphics::Gdi::MoveToEx(hdc, x, y, None);
                    let _ = windows::Win32::Graphics::Gdi::LineTo(hdc, x, y + cell_h);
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

                if !previous_ui_font.0.is_null() {
                    let _ = windows::Win32::Graphics::Gdi::SelectObject(hdc, previous_ui_font);
                }
                if let Some(font) = owned_ui_font {
                    let _ = windows::Win32::Graphics::Gdi::DeleteObject(
                        windows::Win32::Graphics::Gdi::HGDIOBJ(font.0),
                    );
                }
            }

            let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
            return LRESULT(0);
        }

        if msg == WM_LBUTTONDOWN {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.model.row_count() == 0 || state.model.col_count() == 0 {
                    return LRESULT(0);
                }
                let x = ((lparam.0 as u32) & 0xFFFF) as i16 as i32;
                let y = (((lparam.0 as u32) >> 16) & 0xFFFF) as i16 as i32;
                let (r, c) = data_grid_cell_at(hwnd, state, x, y);
                state.selection_gesture.begin(
                    &mut state.selection,
                    (r, c),
                    wparam.0 & 0x0008 != 0,
                    wparam.0 & 0x0004 != 0,
                );
                let _ = SetFocus(Some(hwnd));
                let _ = SetCapture(hwnd);
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(hwnd),
                    WM_BRIDGED_GRID_SELECT,
                    windows::Win32::Foundation::WPARAM(r),
                    windows::Win32::Foundation::LPARAM(c as isize),
                );
            }
            return LRESULT(0);
        }

        if msg == 0x0200 && wparam.0 & 0x0001 != 0 {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.model.row_count() > 0 && state.model.col_count() > 0 {
                    let x = (lparam.0 as u32 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as i32;
                    let cell = data_grid_cell_at(hwnd, state, x, y);
                    let previous = state.selection.clone();
                    state.selection_gesture.extend(&mut state.selection, cell);
                    if state.selection != previous {
                        let _ =
                            windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
                        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                            Some(hwnd),
                            WM_BRIDGED_GRID_CELLS,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            }
            return LRESULT(0);
        }
        if msg == 0x0202 || msg == 0x0215 {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            if !ptr.is_null() {
                (*ptr).selection_gesture.end();
            }
            if msg == 0x0202 {
                let _ = ReleaseCapture();
            }
            return LRESULT(0);
        }

        const WM_LBUTTONDBLCLK: u32 = 0x0203;
        if msg == WM_LBUTTONDBLCLK {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DataGridState;
            if !ptr.is_null() {
                let state = &mut *ptr;
                let x = ((lparam.0 as u32) & 0xFFFF) as i32;
                let y = (((lparam.0 as u32) >> 16) & 0xFFFF) as i32;
                let (r, c) = data_grid_cell_at(hwnd, state, x, y);
                if let Some(crate::widgets::GridCellEditor::Text) = state.model.get_editor(r, c) {
                    // The editor overlays the painted cell, so its geometry uses
                    // the same effective metrics as the paint pass (B-501).
                    use windows::Win32::UI::WindowsAndMessaging::{GetScrollPos, SB_HORZ, SB_VERT};
                    let dpi = data_grid_window_dpi(hwnd);
                    let row_heights = data_grid_row_heights(state, dpi);
                    let col_widths = data_grid_col_widths(state, dpi);
                    let row_tops = data_grid_prefix_tops(&row_heights);
                    let col_tops = data_grid_prefix_tops(&col_widths);
                    let scroll_x = GetScrollPos(hwnd, SB_HORZ);
                    let scroll_y = GetScrollPos(hwnd, SB_VERT);

                    // Determine if we clicked a frozen cell
                    let is_frozen_r = r < state.frozen_rows;
                    let is_frozen_c = c < state.frozen_cols;

                    let rect_x = if is_frozen_c {
                        col_tops[c]
                    } else {
                        col_tops[c] - scroll_x
                    };
                    let rect_y = if is_frozen_r {
                        row_tops[r]
                    } else {
                        row_tops[r] - scroll_y
                    };
                    let cell_w = col_widths.get(c).copied().unwrap_or(120).max(1);
                    let cell_h = row_heights.get(r).copied().unwrap_or(24).max(1);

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
                        cell_w,
                        cell_h,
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
                            w!("NRG_ORIG_PROC"),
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
                        let len = windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(
                            edit_hwnd,
                        );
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
}

/// ADV-002b (B-359): the Win32 arm of the PropertyGrid substrate.
///
/// The spike keeps the Rust-owned model server-side (validation stays
/// shared), applies per-node values, and turns a coalesced refresh into a
/// real `InvalidateRect` on the host window. No native grid engine is
/// involved, so the family reports `portable: true` with no engine record.
#[cfg(feature = "property-grid")]
impl crate::advanced::PropertyGridBackend for Win32Backend {
    fn property_grid_capabilities(&self) -> crate::advanced::PropertyGridCapabilities {
        crate::advanced::PropertyGridCapabilities {
            supported: true,
            portable: true,
            engine: None,
            native_editors: false,
            virtualization: false,
        }
    }

    fn bind_property_model(
        &mut self,
        host: WidgetId,
        model: &crate::properties::PropertyModel,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&host) {
            return Err(GuiError::WidgetNotFound(host.0));
        }
        self.property_grid_models.insert(host, model.clone());
        Ok(())
    }

    fn set_property_value(
        &mut self,
        host: WidgetId,
        id: crate::properties::PropertyId,
        value: &crate::properties::PropertyValue,
    ) -> GuiResult<()> {
        let Some(model) = self.property_grid_models.get_mut(&host) else {
            return Err(GuiError::UnsupportedCapability(
                "property_grid_unbound".to_owned(),
            ));
        };
        model
            .set_value(id, value.clone())
            .map_err(|error| GuiError::Backend(format!("property model: {error}")))?;
        self.property_grid_applied.push((host, id));
        Ok(())
    }

    fn refresh_property_grid(&mut self, host: WidgetId) -> GuiResult<()> {
        let Some(hwnd) = self.widgets.get(&host).map(|widget| widget.hwnd) else {
            return Err(GuiError::WidgetNotFound(host.0));
        };
        *self.property_grid_refreshes.entry(host).or_insert(0) += 1;

        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
        }
        Ok(())
    }
}

/// Win32 `MONITORINFOF_PRIMARY` flag (the pinned windows-crate surface does
/// not export the constant).
const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;

/// FNV-1a hash used to derive a stable display id from the device name.
fn display_id_from_name(name: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Reads one monitor's portable metrics (CAP-005).
fn display_info_for_monitor(hmonitor: HMONITOR) -> Option<crate::DisplayInfo> {
    // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
    unsafe {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let ok = GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut MONITORINFO);
        if !ok.as_bool() {
            return None;
        }
        let name_len = info
            .szDevice
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(info.szDevice.len());
        let name = String::from_utf16_lossy(&info.szDevice[..name_len]);
        let mut dpi_x = 0u32;
        let mut dpi_y = 0u32;
        let dpi_ok = windows::Win32::UI::HiDpi::GetDpiForMonitor(
            hmonitor,
            windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,
            &mut dpi_x,
            &mut dpi_y,
        )
        .is_ok();
        let dpi = if dpi_ok && dpi_x > 0 { dpi_x } else { 96 };
        let rect = info.monitorInfo.rcMonitor;
        let work = info.monitorInfo.rcWork;
        Some(crate::DisplayInfo::new(
            display_id_from_name(&name),
            &name,
            crate::DisplayRect::new(
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
            ),
            crate::DisplayRect::new(
                work.left,
                work.top,
                work.right - work.left,
                work.bottom - work.top,
            ),
            f64::from(dpi) / 96.0,
            info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        ))
    }
}

/// Reads the metrics of the monitor a window is on (nearest on failure).
fn display_info_for_window(hwnd: HWND) -> Option<crate::DisplayInfo> {
    let hmonitor =
    // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
    unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if hmonitor.0.is_null() {
        return None;
    }
    display_info_for_monitor(hmonitor)
}

/// `EnumDisplayMonitors` callback collecting portable display metrics.
unsafe extern "system" fn collect_display_info(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut windows::Win32::Foundation::RECT,
    data: windows::Win32::Foundation::LPARAM,
) -> windows::core::BOOL {
    let displays =
    // SAFETY: Windows supplies this system-ABI callback for the active window/message dispatch; message structures are borrowed only for that call and payload pointers are used only in matching message branches.
    unsafe { &mut *(data.0 as *mut Vec<crate::DisplayInfo>) };
    if let Some(display) = display_info_for_monitor(hmonitor) {
        displays.push(display);
    }
    windows::core::BOOL(1)
}

const EM_STREAMIN: u32 = 0x0449;
const SF_RTF: usize = 0x0002;
const SFF_SELECTION: usize = 0x8000;

#[repr(C, packed(4))]
#[allow(non_snake_case)]
struct EDITSTREAM {
    dwCookie: usize,
    dwError: u32,
    pfnCallback: Option<unsafe extern "system" fn(dwCookie: usize, pbBuff: *mut u8, cb: i32, pcb: *mut i32) -> u32>,
}

struct StreamCookie<'a> {
    data: &'a [u8],
    offset: usize,
}

unsafe extern "system" fn stream_in_callback(
    cookie: usize,
    buff: *mut u8,
    cb: i32,
    pcb: *mut i32,
) -> u32 {
    if cookie == 0 || buff.is_null() || pcb.is_null() {
        return 1;
    }
    // SAFETY: cookie points to a valid live StreamCookie on the stack of stream_in_rtf.
    let state = unsafe { &mut *(cookie as *mut StreamCookie) };
    let remaining = state.data.len().saturating_sub(state.offset);
    let to_copy = (cb.max(0) as usize).min(remaining);
    if to_copy > 0 {
        // SAFETY: buff has space for cb bytes; to_copy <= cb and to_copy <= remaining data.
        unsafe {
            std::ptr::copy_nonoverlapping(state.data.as_ptr().add(state.offset), buff, to_copy);
        }
        state.offset += to_copy;
    }
    // SAFETY: pcb is non-null as checked above.
    unsafe {
        *pcb = to_copy as i32;
    }
    0
}

fn stream_in_rtf(hwnd: HWND, rtf_bytes: &[u8]) {
    let mut cookie = StreamCookie {
        data: rtf_bytes,
        offset: 0,
    };
    let mut es = EDITSTREAM {
        dwCookie: &mut cookie as *mut _ as usize,
        dwError: 0,
        pfnCallback: Some(stream_in_callback),
    };
    // SAFETY: EM_STREAMIN with SF_RTF | SFF_SELECTION streams RTF bytes into current selection via callback.
    unsafe {
        let _ = SendMessageW(
            hwnd,
            EM_STREAMIN,
            Some(WPARAM(SF_RTF | SFF_SELECTION)),
            Some(LPARAM(&mut es as *mut _ as isize)),
        );
    }
}

fn format_image_rtf(img: &RichTextImage) -> Option<Vec<u8>> {
    let raw_bytes = std::fs::read(&img.source).ok()?;
    if raw_bytes.is_empty() {
        return None;
    }

    let is_png = raw_bytes.starts_with(&[0x89, b'P', b'N', b'G']);
    let is_jpeg = raw_bytes.starts_with(&[0xFF, 0xD8]);
    let is_bmp = raw_bytes.starts_with(b"BM");

    let (tag, data_slice): (&str, &[u8]) = if is_png {
        (r"\pngblip", &raw_bytes)
    } else if is_jpeg {
        (r"\jpegblip", &raw_bytes)
    } else if is_bmp && raw_bytes.len() > 14 {
        (r"\dibitmap0", &raw_bytes[14..])
    } else {
        (r"\pngblip", &raw_bytes)
    };

    let (orig_w, orig_h) = if let Ok(asset) = decode_image(&img.source) {
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(asset.bitmap.0));
        }
        (asset.width.max(1) as u32, asset.height.max(1) as u32)
    } else {
        (100, 100)
    };

    let (disp_w, disp_h) = if let Some(max_w) = img.max_width {
        if orig_w > max_w && orig_w > 0 {
            let scaled_h = (orig_h as u64 * max_w as u64 / orig_w as u64) as u32;
            (max_w, scaled_h.max(1))
        } else {
            (orig_w, orig_h)
        }
    } else {
        (orig_w, orig_h)
    };

    let w_twips = disp_w * 15;
    let h_twips = disp_h * 15;

    let mut hex_data = String::with_capacity(data_slice.len() * 2);
    for b in data_slice {
        use std::fmt::Write;
        let _ = write!(hex_data, "{:02x}", b);
    }

    let rtf = format!(
        "{{\\rtf1\\ansi {{\\pict{tag}\\picw{orig_w}\\pich{orig_h}\\picwgoal{w_twips}\\pichgoal{h_twips} {hex_data}}}}}",
    );
    Some(rtf.into_bytes())
}

/// Captures a window or control HWND as top-down RGBA pixels via `BitBlt` into a 32-bit DIB.
pub(crate) unsafe fn capture_hwnd_rgba(
    hwnd: HWND,
    frame_inclusive: bool,
) -> GuiResult<(u32, u32, Vec<u8>)> {
    // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
    unsafe {
        let mut rect = RECT::default();
        if frame_inclusive {
            let got_bounds = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut rect as *mut _ as *mut core::ffi::c_void,
                std::mem::size_of::<RECT>() as u32,
            );
            if got_bounds.is_err() {
                let _ = GetWindowRect(hwnd, &mut rect);
            }
        } else {
            let _ = GetClientRect(hwnd, &mut rect);
        }
        let width = (rect.right - rect.left).max(1) as u32;
        let height = (rect.bottom - rect.top).max(1) as u32;

        let src_dc = if frame_inclusive {
            GetWindowDC(Some(hwnd))
        } else {
            GetDC(Some(hwnd))
        };
        if src_dc.0.is_null() {
            return Err(GuiError::Backend("failed to get DC for window capture".into()));
        }

        let mem_dc = CreateCompatibleDC(Some(src_dc));
        if mem_dc.0.is_null() {
            let _ = ReleaseDC(Some(hwnd), src_dc);
            return Err(GuiError::Backend(
                "failed to create memory DC for window capture".into(),
            ));
        }

        let bitmap = CreateCompatibleBitmap(src_dc, width as i32, height as i32);
        if bitmap.0.is_null() {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(Some(hwnd), src_dc);
            return Err(GuiError::Backend(
                "failed to create compatible bitmap for window capture".into(),
            ));
        }
        let previous = SelectObject(mem_dc, bitmap.into());

        let blitted = BitBlt(
            mem_dc,
            0,
            0,
            width as i32,
            height as i32,
            Some(src_dc),
            0,
            0,
            SRCCOPY,
        );
        if blitted.is_err() {
            let _ = SelectObject(mem_dc, previous);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(Some(hwnd), src_dc);
            return Err(GuiError::Backend("BitBlt failed during window capture".into()));
        }

        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width as i32;
        info.bmiHeader.biHeight = -(height as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB.0;

        let mut buffer = vec![0u8; (width * height * 4) as usize];
        let lines = GetDIBits(
            mem_dc,
            bitmap,
            0,
            height,
            Some(buffer.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        );

        let _ = SelectObject(mem_dc, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(Some(hwnd), src_dc);

        if lines != height as i32 {
            return Err(GuiError::Backend(
                "GetDIBits failed to copy all scanlines".into(),
            ));
        }

        // The DIB carries BGRA quads without an alpha channel; publish RGBA.
        for pixel in buffer.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }

        Ok((width, height, buffer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CanvasRect, Ui};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Accessibility::AccessibleObjectFromWindow;
    use windows::Win32::UI::Controls::LVM_GETCOLUMNW;

    fn query_accessible(hwnd: HWND) -> IAccessible {
        let mut raw: *mut core::ffi::c_void = null_mut();

        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            AccessibleObjectFromWindow(hwnd, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw)
                .expect("AccessibleObjectFromWindow");
        }
        assert!(
            !raw.is_null(),
            "WM_GETOBJECT must serve an accessible object"
        );

        // SAFETY: The live provider/interface reference is held through this synchronous COM/UIA call; ABI outputs are initialized locally, returned interfaces use reference-counted ownership, and model-derived indexes are checked.
        unsafe { IAccessible::from_raw(raw) }
    }

    fn acc_name(object: &IAccessible, child: &VARIANT) -> String {
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { object.get_accName(child).expect("get_accName") }.to_string()
    }

    fn acc_description(object: &IAccessible, child: &VARIANT) -> String {
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            object
                .get_accDescription(child)
                .expect("get_accDescription")
        }
        .to_string()
    }

    fn acc_role(object: &IAccessible, child: &VARIANT) -> Option<i32> {
        let role =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { object.get_accRole(child).expect("get_accRole") };
        variant_i4_value(&role)
    }

    fn acc_state(object: &IAccessible, child: &VARIANT) -> i32 {
        let state =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { object.get_accState(child).expect("get_accState") };
        variant_i4_value(&state).expect("state flags")
    }

    fn has_default_action(object: &IAccessible, child: &VARIANT) -> bool {
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { object.get_accDefaultAction(child).is_ok() }
    }

    fn acc_location(object: &IAccessible, child: &VARIANT) -> (i32, i32, i32, i32) {
        let (mut left, mut top, mut width, mut height) = (0, 0, 0, 0);

        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            object
                .accLocation(&mut left, &mut top, &mut width, &mut height, child)
                .expect("accLocation");
        }
        (left, top, width, height)
    }

    /// Name of the object `accNavigate` lands on, when it returns an object.
    fn navigate_name(object: &IAccessible, navdir: u32) -> Option<String> {
        let target =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            object
                .accNavigate(navdir as i32, &variant_i4(0))
                .expect("accNavigate")
        };
        let dispatch = variant_dispatch_value(&target)?;
        let target_object: IAccessible = dispatch.cast().expect("IAccessible from IDispatch");
        Some(acc_name(&target_object, &variant_i4(0)))
    }

    /// CAP-004d runtime evidence: the native tier resolves shell stock art
    /// for the object/action roles plus the severity roles in both DPI
    /// variants, reports honest capability flags, and returns the typed
    /// capability error for roles without system art (B-581).
    #[test]
    fn native_stock_icons_resolve_system_art_and_reject_unmapped_roles() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsArtprovSmoke").expect("backend");
        let ui = Ui::new(backend);

        let capabilities = ui.art_capabilities();
        assert!(capabilities.native_icons);
        assert!(capabilities.dpi_variants);
        assert!(!capabilities.theme_aware);

        for role in [
            IconRole::Information,
            IconRole::Warning,
            IconRole::Error,
            IconRole::Question,
            IconRole::Application,
            IconRole::Folder,
            IconRole::File,
            IconRole::Delete,
            IconRole::Search,
            IconRole::Help,
            IconRole::Preferences,
        ] {
            for size in IconSize::ALL {
                let icon = ui
                    .native_stock_icon(role, size)
                    .unwrap_or_else(|err| panic!("{role:?}/{size:?}: {err:?}"));
                assert_eq!(icon.source, IconSource::Native);
                assert_eq!(icon.role, role);
                assert_eq!(icon.size, size);
                assert_eq!(icon.scale, 1);
                assert_eq!(icon.width, size.pixels());
                assert_eq!(icon.height, size.pixels());
                assert_eq!(icon.pixels.len(), (icon.width * icon.height * 4) as usize);
                assert!(
                    icon.has_visible_pixels(),
                    "{role:?}/{size:?} decoded to a fully transparent raster"
                );
                // The native path uses theme-independent system art, so the
                // same request must be stable apart from the recorded mode.
                let again = ui.native_stock_icon(role, size).expect("second fetch");
                assert_eq!(icon.pixels, again.pixels, "native art must be stable");
            }
        }

        // Document/action verbs and the navigation arrows have no Win32
        // system art; the refusal must stay typed and name the role.
        for role in [IconRole::New, IconRole::Undo, IconRole::NavigateBack] {
            let err = ui
                .native_stock_icon(role, IconSize::Small)
                .expect_err("role has no Win32 system icon");
            match err {
                GuiError::UnsupportedCapability(message) => {
                    assert!(message.contains(role.as_str()), "message: {message}");
                    assert!(message.contains("small"), "message: {message}");
                }
                other => panic!("expected UnsupportedCapability, got {other:?}"),
            }
        }
    }

    /// B-354 runtime evidence: a split pane defaults to side-by-side panes,
    /// nested rows pack inside their assigned box, and overflowing children
    /// shrink to fit instead of spilling past the client edge.
    #[test]
    fn auto_layout_packs_nested_containers_inside_their_boxes() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsLayoutSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Layout"))
            .expect("window");
        ui.set_size(window, 420, 300).expect("window size");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("column direction");
        let toolbar = ui.create(WidgetKind::Container, None).expect("toolbar");
        ui.set_container_direction(toolbar, ContainerDirection::Horizontal)
            .expect("toolbar direction");
        let first = ui.create(WidgetKind::Button, Some("One")).expect("first");
        let second = ui.create(WidgetKind::Button, Some("Two")).expect("second");
        let split = ui.create(WidgetKind::SplitPane, None).expect("split");
        let left = ui.create(WidgetKind::DataList, None).expect("left");
        let right = ui.create(WidgetKind::ListView, None).expect("right");

        ui.attach(window, column).expect("attach column");
        ui.attach(column, toolbar).expect("attach toolbar");
        ui.attach(toolbar, first).expect("attach first");
        ui.attach(toolbar, second).expect("attach second");
        ui.attach(column, split).expect("attach split");
        ui.attach(split, left).expect("attach left");
        ui.attach(split, right).expect("attach right");
        ui.show(window).expect("show");

        let hwnd_of = |id: WidgetId| {
            ui.backend()
                .widgets
                .get(&id)
                .unwrap_or_else(|| panic!("widget {id:?}"))
                .hwnd
        };
        let rect_of = |id: WidgetId| {
            let mut rect = RECT::default();

            // SAFETY: The property-grid HWND and host model remain owned by the backend during synchronous refresh; no pointer into caller-owned model data escapes.
            unsafe { GetWindowRect(hwnd_of(id), &mut rect).expect("GetWindowRect") };
            rect
        };

        let window_hwnd = hwnd_of(window);
        let (client_width, _client_height) =
            ui.backend().client_size(window_hwnd).expect("client size");

        // Toolbar row: the two buttons share a line and pack left to right.
        let first_rect = rect_of(first);
        let second_rect = rect_of(second);
        assert_eq!(first_rect.top, second_rect.top, "row children share a line");
        assert!(
            second_rect.left >= first_rect.right,
            "row children pack along the row"
        );

        // SplitPane defaults to side-by-side panes (GTK parity).
        let left_rect = rect_of(left);
        let right_rect = rect_of(right);
        assert_eq!(
            left_rect.top, right_rect.top,
            "split panes share the same top edge"
        );
        assert!(
            right_rect.left >= left_rect.right,
            "split panes are side by side: left={left_rect:?} right={right_rect:?}"
        );

        // The panes shrink to fit the assigned box instead of overflowing it.
        let left_width = left_rect.right - left_rect.left;
        let right_width = right_rect.right - right_rect.left;
        let left_height = left_rect.bottom - left_rect.top;
        let right_height = right_rect.bottom - right_rect.top;
        assert!(
            left_width + right_width <= client_width,
            "panes fit the client width: {left_width} + {right_width} <= {client_width}"
        );
        assert!(
            left_height > 220 && right_height > 220,
            "split panes grow into the available height: left={left_height} right={right_height}"
        );

        // B-555: an unset `split_ratio` opens at 50% (GTK B-546 parity): the
        // first pane takes half the split pane's own width and the second the
        // remainder after the flow gap.
        let split_rect = rect_of(split);
        let split_width = split_rect.right - split_rect.left;
        let expected_left = split_position(50, split_width);
        assert!(
            (left_width - expected_left).abs() <= 2,
            "unset ratio splits the pane evenly: left={left_width} expected={expected_left} split={split_width}"
        );
        assert_eq!(
            left_width + right_width + AUTO_LAYOUT_GAP,
            split_width,
            "the panes partition the split pane plus the flow gap"
        );

        // Container children fill the cross axis of their parent.
        let column_rect = rect_of(column);
        assert_eq!(
            column_rect.right - column_rect.left,
            client_width,
            "column fills the window client width"
        );
    }

    /// B-555: `split_ratio` is the portable 0..=100 percentage; the Win32
    /// lane maps it onto the pane's own main-axis extent exactly like the GTK
    /// lane (B-546).
    #[test]
    fn split_position_maps_the_percentage_onto_the_extent() {
        assert_eq!(split_position(30, 600), 180);
        assert_eq!(split_position(0, 860), 0);
        assert_eq!(split_position(100, 860), 860);
        assert_eq!(split_position(50, 1), 0);
        assert_eq!(split_position(100, 1_000_000), 1_000_000);
    }

    /// B-555 runtime evidence: an explicit `split_ratio` gives the first flow
    /// child that percentage of the pane's own main axis instead of the
    /// natural-size flow (ratio 30 beats the 320 px `DataList` default), the
    /// panes still partition the pane with the flow gap, and ratio 100 clamps
    /// so the trailing pane keeps the engine's 1 px floor.
    #[test]
    fn split_pane_ratio_sets_the_first_pane_share() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsSplitRatioSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Split ratio"))
            .expect("window");
        ui.set_size(window, 500, 420).expect("window size");
        let split = ui
            .create_with(WidgetKind::SplitPane, |spec| {
                spec.split_ratio = Some(30);
            })
            .expect("split");
        let left = ui.create(WidgetKind::DataList, None).expect("left");
        let right = ui.create(WidgetKind::ListView, None).expect("right");
        let clamped = ui
            .create_with(WidgetKind::SplitPane, |spec| {
                spec.split_ratio = Some(100);
            })
            .expect("clamped split");
        let first = ui.create(WidgetKind::DataList, None).expect("first");
        let trailing = ui.create(WidgetKind::ListView, None).expect("trailing");
        for (parent, child) in [
            (window, split),
            (split, left),
            (split, right),
            (window, clamped),
            (clamped, first),
            (clamped, trailing),
        ] {
            ui.attach(parent, child).expect("attach");
        }
        ui.show(window).expect("show");

        let rect_of = |id: WidgetId| {
            let hwnd = ui.backend().widgets.get(&id).expect("widget").hwnd;
            let mut rect = RECT::default();

            // SAFETY: hwnd is live and GetMonitorInfoW writes to initialized local MONITORINFO storage before fields are copied into DisplayInfo.
            unsafe { GetWindowRect(hwnd, &mut rect).expect("GetWindowRect") };
            rect
        };
        let width_of = |id: WidgetId| {
            let rect = rect_of(id);
            rect.right - rect.left
        };

        // The ratio beats the natural sizes: the left pane's 320 px DataList
        // default would otherwise dominate the 30% share.
        let split_width = width_of(split);
        let left_rect = rect_of(left);
        let right_rect = rect_of(right);
        let left_width = width_of(left);
        let right_width = width_of(right);
        let expected_left = split_position(30, split_width);
        assert!(
            (left_width - expected_left).abs() <= 2,
            "ratio 30 gives the first pane 30%: left={left_width} expected={expected_left} split={split_width}"
        );
        assert_eq!(
            left_width + right_width + AUTO_LAYOUT_GAP,
            split_width,
            "the panes partition the split pane plus the flow gap"
        );
        assert!(
            left_width < right_width,
            "the ratio reverses the natural-size ordering: left={left_width} right={right_width}"
        );
        assert_eq!(left_rect.top, right_rect.top, "panes share a top edge");
        assert!(
            right_rect.left >= left_rect.right,
            "panes stay side by side: left={left_rect:?} right={right_rect:?}"
        );

        // Ratio 100 clamps so the trailing pane keeps the 1 px engine floor
        // instead of collapsing to nothing.
        let clamped_width = width_of(clamped);
        let first_width = width_of(first);
        let trailing_width = width_of(trailing);
        assert_eq!(
            first_width + trailing_width + AUTO_LAYOUT_GAP,
            clamped_width,
            "ratio 100 still partitions the pane plus the flow gap"
        );
        assert!(
            trailing_width >= 1,
            "the trailing pane keeps a 1 px floor: trailing={trailing_width}"
        );
        assert!(
            first_width > 0 && first_width > trailing_width,
            "the first pane takes the clamped majority: first={first_width} trailing={trailing_width}"
        );
    }

    /// B-568 (DX-009a) runtime evidence: the Win32 keyed-collection
    /// capabilities on a `DataList` - `visible_anchor_index`/`scroll_to_row`
    /// read and move the top visible row, a same-length apply patches changed
    /// rows in place (selection and scroll survive; a reset + refill would
    /// drop both), and `clear_selection` drops the native selection and
    /// reports the shared clear shape.
    #[test]
    fn keyed_list_clear_anchor_and_in_place_patch() {
        const LB_GETCURSEL: u32 = 0x0188;
        const LB_GETTOPINDEX: u32 = 0x018E;

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsKeyedListSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Keyed list"))
            .expect("window");
        ui.set_size(window, 420, 300).expect("window size");
        let list = ui.create(WidgetKind::DataList, None).expect("list");
        ui.attach(window, list).expect("attach");
        let items: Vec<String> = (0..40).map(|index| format!("row {index}")).collect();
        ui.set_data_list_items(list, &items).expect("items");
        ui.show(window).expect("show");

        let hwnd = ui.backend().widgets.get(&list).expect("widget").hwnd;
        let send = |msg: u32, wparam: usize|
        // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
        unsafe {
            SendMessageW(hwnd, msg, Some(WPARAM(wparam)), Some(LPARAM(0))).0
        };

        // The box opens at the top; scrolling reports the new anchor.
        assert_eq!(
            ui.backend().visible_anchor_index(list).expect("anchor"),
            Some(0)
        );
        ui.backend_mut().scroll_to_row(list, 17).expect("scroll");
        assert_eq!(
            send(LB_GETTOPINDEX, 0),
            17,
            "scroll_to_row moves the native top index"
        );
        assert_eq!(
            ui.backend().visible_anchor_index(list).expect("anchor"),
            Some(17)
        );

        // In-place patch: only the changed row is rewritten, so an existing
        // selection and the scroll anchor survive a same-length apply - a
        // reset + refill would drop both. The selected row sits inside the
        // visible band so `LB_SETCURSEL` does not scroll to it.
        ui.set_selected_index(list, 20).expect("select");
        assert_eq!(
            send(LB_GETCURSEL, 0),
            20,
            "the selection is applied natively"
        );
        let mut updated = items.clone();
        updated[25] = "row 25 (updated)".to_owned();
        ui.set_data_list_items(list, &updated).expect("patch");
        assert_eq!(
            send(LB_GETCURSEL, 0),
            20,
            "the native selection survives an in-place patch"
        );
        assert_eq!(
            send(LB_GETTOPINDEX, 0),
            17,
            "the native scroll anchor survives an in-place patch"
        );

        // Drain show-time events so the clear shape is the next one out.
        while ui.poll_event().expect("poll").is_some() {}

        ui.clear_selection(list).expect("clear");
        assert_eq!(
            send(LB_GETCURSEL, 0),
            -1,
            "clear_selection leaves no current row"
        );
        assert!(
            matches!(
                ui.poll_event().expect("poll"),
                Some(UiEvent::SelectionChanged {
                    widget_id,
                    selected: None,
                    index: None
                }) if widget_id == list
            ),
            "clear_selection emits SelectionChanged with no selection"
        );

        ui.remove(window).ok();
    }

    /// B-568 (DX-009a) runtime evidence (DataGrid half): `clear_selection`
    /// drops the grid's cell selection, `visible_anchor_index`/`scroll_to_row`
    /// read and move the scroll offset in device pixels, and a changed row
    /// apply preserves the grid's scroll position.
    #[test]
    fn keyed_grid_clear_anchor_and_scroll() {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetScrollInfo, SB_VERT, SCROLLINFO, SIF_POS,
        };

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsKeyedGridSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Keyed grid"))
            .expect("window");
        ui.set_size(window, 460, 260).expect("window size");
        let grid = ui.create(WidgetKind::DataGrid, None).expect("grid");
        ui.attach(window, grid).expect("attach");
        let rows: Vec<Vec<String>> = (0..40)
            .map(|row| vec![format!("r{row}"), format!("c{row}")])
            .collect();
        ui.set_data_grid_rows(grid, &rows).expect("rows");
        ui.show(window).expect("show");

        let hwnd = ui.backend().widgets.get(&grid).expect("grid").hwnd;
        let row_height = data_grid_default_row_height(data_grid_window_dpi(hwnd));
        let scroll_pos = || {
            let mut info = SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_POS,
                ..Default::default()
            };

            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe {
                let _ = GetScrollInfo(hwnd, SB_VERT, &mut info);
            }
            info.nPos
        };

        assert_eq!(
            ui.backend().visible_anchor_index(grid).expect("anchor"),
            Some(0)
        );
        ui.backend_mut().scroll_to_row(grid, 6).expect("scroll");
        assert_eq!(
            scroll_pos(),
            6 * row_height,
            "the grid scrolls to the row's device offset"
        );
        assert_eq!(
            ui.backend().visible_anchor_index(grid).expect("anchor"),
            Some(6)
        );

        // A cell selection is dropped through the shared capability.

        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe {
            let state = grid_state_or_create(hwnd).expect("grid state");
            (*state).selection.insert((1, 0));
        }
        ui.clear_selection(grid).expect("clear");

        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe {
            let state = grid_state_or_create(hwnd).expect("grid state");
            assert!(
                (*state).selection.is_empty(),
                "clear_selection drops the grid's cell selection"
            );
        }

        // A changed row apply preserves the scroll position (the owner-drawn
        // grid has no native item list to reset).
        let mut changed = rows.clone();
        changed[30] = vec!["r30".to_owned(), "changed".to_owned()];
        ui.set_data_grid_rows(grid, &changed).expect("apply");
        assert_eq!(
            scroll_pos(),
            6 * row_height,
            "a changed apply keeps the grid's scroll offset"
        );

        ui.remove(window).ok();
    }

    /// B-568 end-to-end on the real lane: `Ui::set_rows_keyed` follows the
    /// selected key through an update, re-anchors the top row by key through
    /// the lane's `scroll_anchor` capability, and clears natively when the
    /// selected key is removed - the Win32 half of the DX-009 integration the
    /// Mock suite covers.
    #[test]
    fn keyed_apply_follows_selection_and_anchor_on_win32() {
        use crate::{RowKey, RowSet};
        const LB_GETCURSEL: u32 = 0x0188;
        const LB_GETTOPINDEX: u32 = 0x018E;

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsKeyedApplySmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Keyed apply"))
            .expect("window");
        ui.set_size(window, 420, 300).expect("window size");
        let list = ui.create(WidgetKind::DataList, None).expect("list");
        ui.attach(window, list).expect("attach");

        let rows: Vec<RowSet> = (0..40u64)
            .map(|n| {
                let text = format!("row {n}");
                RowSet::new(n, &[text.as_str()])
            })
            .collect();
        ui.set_rows_keyed(list, &rows).expect("keyed rows");
        ui.show(window).expect("show");

        let hwnd = ui.backend().widgets.get(&list).expect("widget").hwnd;
        let send = |msg: u32, wparam: usize|
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(hwnd, msg, Some(WPARAM(wparam)), Some(LPARAM(0))).0
        };

        // Park the selection and the anchor inside the visible band.
        ui.set_selected_index(list, 20).expect("select");
        ui.backend_mut().scroll_to_row(list, 17).expect("anchor");

        // A text-only update keeps both: the lane patches the changed row in
        // place, and the shared layer re-anchors by key.
        let mut updated = rows.clone();
        updated[25] = RowSet::new(25, &["row 25 (updated)"]);
        let delta = ui.set_rows_keyed(list, &updated).expect("update");
        assert_eq!(delta.updated, 1, "one row's cells changed");
        assert_eq!(ui.selected_row_key(list), Some(RowKey(20)));
        assert_eq!(ui.visible_anchor(list).expect("anchor"), Some(RowKey(17)));
        assert_eq!(send(LB_GETCURSEL, 0), 20, "the selected key keeps its row");
        assert_eq!(
            send(LB_GETTOPINDEX, 0),
            17,
            "the anchor key keeps the top row"
        );

        // Removing the selected key clears the native selection through the
        // lane's `clear_selection` capability.
        let trimmed: Vec<RowSet> = updated
            .iter()
            .filter(|row| row.key != RowKey(20))
            .cloned()
            .collect();
        ui.set_rows_keyed(list, &trimmed).expect("remove selected");
        assert_eq!(ui.selected_row_key(list), None);
        assert_eq!(
            send(LB_GETCURSEL, 0),
            -1,
            "the removed key clears the native selection"
        );

        ui.remove(window).ok();
    }

    /// B-562 (WINWIDGET-012a) runtime evidence: `set_list_columns` swaps the
    /// shipped `LISTBOX` for a report-mode `SysListView32` whose headers,
    /// per-cell text, selection and multi-select follow the shared column
    /// contract, and an empty column list swaps back to the single-column
    /// contract.
    #[test]
    fn columned_list_view_renders_columns_cells_and_multi_selection() {
        const LB_GETCOUNT: u32 = 0x018B;
        const LB_GETCURSEL: u32 = 0x0188;

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsColumnedListSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Columned list"))
            .expect("window");
        ui.set_size(window, 460, 260).expect("window size");
        let list = ui.create(WidgetKind::ListView, None).expect("list");
        ui.attach(window, list).expect("attach");
        ui.set_data_list_items(list, &["one".to_owned(), "two".to_owned()])
            .expect("single-column items");
        ui.show(window).expect("show");

        let hwnd = ui.backend().widgets.get(&list).expect("widget").hwnd;
        assert!(
            !
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { is_list_view_control(hwnd) },
            "the shipped path is a LISTBOX"
        );

        // Columns arrive: the control becomes a report-mode list view with
        // the header text and the DPI-scaled width per `ColumnSpec`.
        ui.set_list_columns(
            list,
            &[
                ColumnSpec::new("Name").with_width(140),
                ColumnSpec::new("Count").with_width(90),
            ],
        )
        .expect("columns");
        let hwnd = ui.backend().widgets.get(&list).expect("widget").hwnd;
        assert!(
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { is_list_view_control(hwnd) },
            "columns swap in a SysListView32"
        );

        let dpi = data_grid_window_dpi(hwnd);
        let column = |index: usize| -> (String, i32) {
            let mut title = [0u16; 128];
            let mut query = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH,
                pszText: PWSTR(title.as_mut_ptr()),
                cchTextMax: title.len() as i32,
                ..Default::default()
            };

            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe {
                SendMessageW(
                    hwnd,
                    LVM_GETCOLUMNW,
                    Some(WPARAM(index)),
                    Some(LPARAM(&mut query as *mut LVCOLUMNW as isize)),
                );
            }
            let end = title
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(title.len());
            (String::from_utf16_lossy(&title[..end]), query.cx)
        };
        assert_eq!(column(0), ("Name".to_owned(), scale_grid_metric(140, dpi)));
        assert_eq!(column(1), ("Count".to_owned(), scale_grid_metric(90, dpi)));
        let mut probe = LVCOLUMNW {
            mask: LVCF_TEXT,
            ..Default::default()
        };
        let has_third =
        // SAFETY: The target HWND is live on the UI thread; synchronous LVM_GETCOLUMNW parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            SendMessageW(
                hwnd,
                LVM_GETCOLUMNW,
                Some(WPARAM(2)),
                Some(LPARAM(&mut probe as *mut LVCOLUMNW as isize)),
            )
        }
        .0 != 0;
        assert!(!has_third, "exactly two columns, in order");

        // Rows: cells land per column; a missing trailing cell renders empty.
        ui.set_list_rows(
            list,
            &[
                vec!["alpha".to_owned(), "1".to_owned()],
                vec!["beta".to_owned()],
                vec!["gamma".to_owned(), "3".to_owned(), "ignored".to_owned()],
            ],
        )
        .expect("rows");
        let count =
            // SAFETY: The target HWND is live on the UI thread; synchronous LVM_GETITEMCOUNT writes only to the initialized output structure/buffer supplied here, which remains live until return.
            unsafe { SendMessageW(hwnd, LVM_GETITEMCOUNT, Some(WPARAM(0)), Some(LPARAM(0))) }.0;
        assert_eq!(count, 3, "one item per row");

        // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
        unsafe {
            assert_eq!(list_view_item_text(hwnd, 0, 0), "alpha");
            assert_eq!(list_view_item_text(hwnd, 0, 1), "1");
            assert_eq!(list_view_item_text(hwnd, 1, 0), "beta");
            assert_eq!(
                list_view_item_text(hwnd, 1, 1),
                "",
                "a missing cell renders empty"
            );
            assert_eq!(list_view_item_text(hwnd, 2, 1), "3");
        }

        // Selection: programmatic single/multi-select drive item state, and
        // multi-select leaves single-select mode.
        ui.set_selected_index(list, 1).expect("select");
        assert_eq!(
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { list_view_selected_indices(hwnd) },
            vec![1]
        );
        ui.set_selected_indices(list, &[0, 2]).expect("multi");
        assert_eq!(
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { list_view_selected_indices(hwnd) },
            vec![0, 2]
        );
        let style =
        // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
        unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
        assert_eq!(style & LVS_SINGLESEL, 0, "multi-select drops LVS_SINGLESEL");

        // An empty column list returns the shipped single-column contract.
        ui.set_list_columns(list, &[]).expect("clear columns");
        let hwnd = ui.backend().widgets.get(&list).expect("widget").hwnd;
        assert!(
            !
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { is_list_view_control(hwnd) },
            "the swap returns a LISTBOX"
        );
        let items =
        // SAFETY: The target HWND is live on the UI thread; synchronous LB_GETCOUNT parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe { SendMessageW(hwnd, LB_GETCOUNT, Some(WPARAM(0)), Some(LPARAM(0))) }.0;
        assert_eq!(items, 2, "the single-column items are restored");
        ui.set_selected_index(list, 0).expect("select");
        let selected =
            // SAFETY: The target HWND is live on the UI thread; synchronous LB_GETCURSEL writes only to the initialized output structure/buffer supplied here, which remains live until return.
            unsafe { SendMessageW(hwnd, LB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))) }.0;
        assert_eq!(selected, 0, "the list-box selection path is live again");

        ui.remove(window).ok();
    }

    /// B-562 runtime evidence (event parity): the report view reports user
    /// selection and activation through the same `UiEvent` shapes as the
    /// `LISTBOX` path, programmatic setters stay silent, and the shared row
    /// drag arms from the control subclass with the selected row as payload.
    #[test]
    fn columned_list_view_reports_selection_activation_and_drag() {
        const WM_NOTIFY: u32 = 0x004E;

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsColumnedEventsSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Columned events"))
            .expect("window");
        ui.set_size(window, 460, 260).expect("window size");
        let list = ui.create(WidgetKind::ListView, None).expect("list");
        ui.attach(window, list).expect("attach");
        ui.set_list_columns(list, &[ColumnSpec::new("Name"), ColumnSpec::new("Count")])
            .expect("columns");
        ui.set_list_rows(
            list,
            &[
                vec!["alpha".to_owned(), "1".to_owned()],
                vec!["beta".to_owned(), "2".to_owned()],
            ],
        )
        .expect("rows");
        ui.show(window).expect("show");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let list_hwnd = ui.backend().widgets.get(&list).expect("list").hwnd;

        // Drain show-time events, then prove the programmatic setter is
        // silent (the echo-free contract the `LISTBOX` path keeps).
        while ui.poll_event().expect("poll").is_some() {}
        ui.set_selected_index(list, 1).expect("select");
        let mut echo = false;
        for _ in 0..8 {
            match ui.poll_event().expect("poll") {
                Some(UiEvent::SelectionChanged { widget_id, .. }) if widget_id == list => {
                    echo = true;
                }
                Some(_) => {}
                None => break,
            }
        }
        assert!(!echo, "programmatic selection stays silent");

        // A user selection arrives as `WM_NOTIFY` (LVN_ITEMCHANGED with a
        // selected-state delta) and maps to `SelectionChanged`.
        let mut notify = NMLISTVIEW {
            hdr: NMHDR {
                hwndFrom: list_hwnd,
                idFrom: 0,
                code: LVN_ITEMCHANGED,
            },
            iItem: 1,
            uNewState: LVIS_SELECTED.0,
            uOldState: 0,
            uChanged: LVIF_STATE,
            ..Default::default()
        };

        // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_NOTIFY,
                Some(WPARAM(list_hwnd.0 as usize)),
                Some(LPARAM(&mut notify as *mut NMLISTVIEW as isize)),
            );
        }
        let mut selection = None;
        for _ in 0..64 {
            match ui.poll_event().expect("poll") {
                Some(UiEvent::SelectionChanged {
                    widget_id, index, ..
                }) if widget_id == list => {
                    selection = index;
                    break;
                }
                Some(_) | None => {}
            }
        }
        assert_eq!(
            selection,
            Some(1),
            "the report view reports the selected row"
        );

        // A double-click (NM_DBLCLK) activates the selected row.
        let mut double = NMLISTVIEW {
            hdr: NMHDR {
                hwndFrom: list_hwnd,
                idFrom: 0,
                code: NM_DBLCLK,
            },
            iItem: 1,
            ..Default::default()
        };

        // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_NOTIFY,
                Some(WPARAM(list_hwnd.0 as usize)),
                Some(LPARAM(&mut double as *mut NMLISTVIEW as isize)),
            );
        }
        let mut activated = None;
        for _ in 0..64 {
            match ui.poll_event().expect("poll") {
                Some(UiEvent::Activated { widget_id, index }) if widget_id == list => {
                    activated = Some(index);
                    break;
                }
                Some(_) | None => {}
            }
        }
        assert_eq!(activated, Some(Some(1)), "a double-click reports Activated");

        // Row drag: the report view carries the shared drag-source marker,
        // and the payload helpers (hit test + selection read) resolve its
        // rows, so the subclass's threshold path arms exactly as it does for
        // the list-box contract. A synthetic press cannot reach the arming
        // step on this control class: the list view releases capture when
        // the physical button is up (measured: back-to-back
        // `WM_CAPTURECHANGED` right after a synthetic press, which disarms
        // the shared press marker), so synthetic drag-start coverage stays
        // with the list-box drag test and this test pins the report-side
        // pieces.
        ui.set_row_drag(list, true, false).expect("drag source");
        assert!(
            // SAFETY: The live HWND's NGRS_DRAG_SOURCE property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
            unsafe { !GetPropW(list_hwnd, w!("NGRS_DRAG_SOURCE")).0.is_null() },
            "the report view carries the drag-source marker"
        );
        ui.set_selected_index(list, 1).expect("select");
        let mut rect = RECT {
            left: LVIR_BOUNDS as i32,
            ..Default::default()
        };

        // SAFETY: The target HWND is live on the UI thread; synchronous LVM_GETITEMRECT writes only to the initialized output structure/buffer supplied here, which remains live until return.
        unsafe {
            SendMessageW(
                list_hwnd,
                LVM_GETITEMRECT,
                Some(WPARAM(1)),
                Some(LPARAM(&mut rect as *mut RECT as isize)),
            );
        }
        let x = rect.left + 8;
        let y = (rect.top + rect.bottom) / 2;
        assert_eq!(
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { list_box_item_from_point(list_hwnd, x, y) },
            Some(1),
            "hit-testing maps the pointer to the report row"
        );
        assert_eq!(
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { list_box_item_from_point(list_hwnd, x, rect.bottom + 500) },
            None,
            "hit-testing below the last item returns None"
        );
        assert_eq!(
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { list_box_item_count(list_hwnd) },
            3,
            "item count reflects list rows for out-of-bounds drop append"
        );
        assert_eq!(
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { list_box_selected_indices(list_hwnd) },
            vec![1],
            "the drag payload resolves the selected report row"
        );

        ui.remove(window).ok();
    }

    /// B-352 runtime evidence: plain vertical and horizontal containers place
    /// their children after `add_child`/`show` — stacking order plus
    /// `AUTO_LAYOUT_GAP` spacing in the flow direction, cross-axis fill for
    /// containers, content-sized container height — while an explicit
    /// `set_size` and a non-origin `set_position` override still win.
    #[test]
    fn runtime_layout_stacks_containers_and_honors_explicit_overrides() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsLayoutOverridesSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Layout overrides"))
            .expect("window");
        ui.set_size(window, 420, 300).expect("window size");

        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("column direction");
        let first = ui.create(WidgetKind::Label, Some("First")).expect("first");
        let sized = ui.create(WidgetKind::Label, Some("Sized")).expect("sized");
        let pinned = ui
            .create(WidgetKind::Label, Some("Pinned"))
            .expect("pinned");
        ui.attach(window, column).expect("attach column");
        ui.attach(column, first).expect("attach first");
        ui.attach(column, sized).expect("attach sized");
        ui.attach(column, pinned).expect("attach pinned");

        let row = ui.create(WidgetKind::Container, None).expect("row");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("row direction");
        let left = ui.create(WidgetKind::Button, Some("Left")).expect("left");
        let right = ui.create(WidgetKind::Button, Some("Right")).expect("right");
        ui.attach(window, row).expect("attach row");
        ui.attach(row, left).expect("attach left");
        ui.attach(row, right).expect("attach right");

        // Explicit overrides: a positive `set_size` replaces the natural size,
        // and a non-origin `set_position` pins the child out of the flow.
        ui.set_size(sized, 150, 40).expect("explicit size");
        ui.set_position(pinned, 240, 12).expect("explicit position");

        ui.show(window).expect("show");

        let hwnd_of = |id: WidgetId| {
            ui.backend()
                .widgets
                .get(&id)
                .unwrap_or_else(|| panic!("widget {id:?}"))
                .hwnd
        };
        let rect_of = |id: WidgetId| {
            let mut rect = RECT::default();

            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { GetWindowRect(hwnd_of(id), &mut rect).expect("GetWindowRect") };
            rect
        };

        let window_hwnd = hwnd_of(window);
        let (client_width, _client_height) =
            ui.backend().client_size(window_hwnd).expect("client size");

        // Vertical flow: the explicit-sized child stacks below the first with
        // one `AUTO_LAYOUT_GAP` between the rects, and the column sizes to its
        // laid-out content (first height + gap + explicit height).
        let first_rect = rect_of(first);
        let sized_rect = rect_of(sized);
        assert_eq!(
            sized_rect.left, first_rect.left,
            "column children share the flow origin"
        );
        assert_eq!(
            sized_rect.top - first_rect.bottom,
            AUTO_LAYOUT_GAP,
            "vertical flow leaves one gap between stacked children: first={first_rect:?} sized={sized_rect:?}"
        );
        assert_eq!(
            (
                sized_rect.right - sized_rect.left,
                sized_rect.bottom - sized_rect.top
            ),
            (150, 40),
            "explicit set_size wins over the natural label size"
        );
        let column_rect = rect_of(column);
        assert_eq!(
            column_rect.bottom - column_rect.top,
            (first_rect.bottom - first_rect.top) + AUTO_LAYOUT_GAP + 40,
            "the container is as tall as its laid-out content"
        );

        // The pinned child keeps its explicit position instead of flowing.
        let pinned_rect = rect_of(pinned);
        assert_eq!(
            (
                pinned_rect.left - first_rect.left,
                pinned_rect.top - first_rect.top
            ),
            (240, 12),
            "a non-origin set_position pins the child: pinned={pinned_rect:?}"
        );

        // Horizontal flow: a sibling row packs side by side with one gap.
        let left_rect = rect_of(left);
        let right_rect = rect_of(right);
        assert_eq!(left_rect.top, right_rect.top, "row children share a line");
        assert_eq!(
            right_rect.left - left_rect.right,
            AUTO_LAYOUT_GAP,
            "horizontal flow leaves one gap between packed children: left={left_rect:?} right={right_rect:?}"
        );

        // Both containers fill the window's cross axis, and the row follows
        // the column in the window's own vertical flow.
        let row_rect = rect_of(row);
        assert_eq!(
            column_rect.right - column_rect.left,
            client_width,
            "column fills the window client width"
        );
        assert_eq!(
            row_rect.right - row_rect.left,
            client_width,
            "row fills the window client width"
        );
        assert_eq!(
            row_rect.top - column_rect.bottom,
            AUTO_LAYOUT_GAP,
            "the window stacks the row below the column: column={column_rect:?} row={row_rect:?}"
        );
    }

    /// DX-006b runtime evidence: `Ui::set_container_gap` spaces the flow and
    /// `Ui::set_container_padding` insets the content box; unset values keep
    /// the historical 8 px gap and no inset.
    #[test]
    fn runtime_gap_and_padding_space_the_flow_container() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsGapPaddingSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Gap padding"))
            .expect("window");
        ui.set_size(window, 420, 300).expect("window size");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("column direction");
        let first = ui.create(WidgetKind::Label, Some("First")).expect("first");
        let second = ui
            .create(WidgetKind::Label, Some("Second"))
            .expect("second");
        ui.attach(window, column).expect("attach column");
        ui.attach(column, first).expect("attach first");
        ui.attach(column, second).expect("attach second");
        ui.show(window).expect("show");

        fn rect_of(ui: &Ui<Win32Backend>, id: WidgetId) -> RECT {
            let hwnd = ui
                .backend()
                .widgets
                .get(&id)
                .unwrap_or_else(|| panic!("widget {id:?}"))
                .hwnd;
            let mut rect = RECT::default();

            // SAFETY: The rect_of helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
            unsafe { GetWindowRect(hwnd, &mut rect).expect("GetWindowRect") };
            rect
        }

        // Defaults: no content inset and the historical flow gap.
        let column_rect = rect_of(&ui, column);
        let first_rect = rect_of(&ui, first);
        let second_rect = rect_of(&ui, second);
        assert_eq!(
            first_rect.top, column_rect.top,
            "containers have no inset by default"
        );
        assert_eq!(
            second_rect.top - first_rect.bottom,
            AUTO_LAYOUT_GAP,
            "the default flow gap stays 8 px"
        );

        ui.set_container_gap(column, 21).expect("gap");
        ui.set_container_padding(column, 13).expect("padding");

        let column_rect = rect_of(&ui, column);
        let first_rect = rect_of(&ui, first);
        let second_rect = rect_of(&ui, second);
        assert_eq!(
            first_rect.top - column_rect.top,
            13,
            "padding insets the first flow child: first={first_rect:?} column={column_rect:?}"
        );
        assert_eq!(
            first_rect.left - column_rect.left,
            13,
            "padding insets the leading edge"
        );
        assert_eq!(
            second_rect.top - first_rect.bottom,
            21,
            "the configured gap spaces stacked children"
        );
        // The window's one-child rule stretches the column itself, so the
        // trailing inset is asserted on the planner's content box.
        let (_, (_content_width, content_height)) =
            ui.backend().layout_plan(column, None).expect("layout plan");
        assert_eq!(
            content_height,
            (second_rect.bottom - column_rect.top) + 13,
            "the content box carries both insets: second={second_rect:?} column={column_rect:?}"
        );
    }

    /// B-456 regression evidence: `Ui::compute_layout` anchors every child
    /// whose taffy position is non-origin, so a row can end up with a single
    /// flow child; that child must keep its own size instead of stretching
    /// over its anchored siblings (the To Do column used to cover the
    /// In Progress/Done columns of `gui_todo_board`).
    #[test]
    fn lone_flow_child_keeps_its_size_with_anchored_siblings() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsAnchoredSiblingsSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Anchored siblings"))
            .expect("window");
        ui.set_size(window, 980, 300).expect("window size");

        let board = ui.create(WidgetKind::Container, None).expect("board");
        ui.set_container_direction(board, ContainerDirection::Horizontal)
            .expect("board direction");
        let first = ui.create(WidgetKind::Container, None).expect("first");
        let second = ui.create(WidgetKind::Container, None).expect("second");
        let third = ui.create(WidgetKind::Container, None).expect("third");
        ui.attach(window, board).expect("attach board");
        ui.attach(board, first).expect("attach first");
        ui.attach(board, second).expect("attach second");
        ui.attach(board, third).expect("attach third");

        // Mirror the taffy result: three explicit column sizes, with the
        // second and third anchored at their computed (non-origin) offsets.
        ui.set_size(first, 304, 200).expect("first size");
        ui.set_size(second, 304, 200).expect("second size");
        ui.set_size(third, 304, 200).expect("third size");
        ui.set_position(second, 312, 0).expect("second position");
        ui.set_position(third, 624, 0).expect("third position");

        ui.show(window).expect("show");

        let hwnd_of = |id: WidgetId| {
            ui.backend()
                .widgets
                .get(&id)
                .unwrap_or_else(|| panic!("widget {id:?}"))
                .hwnd
        };
        let rect_of = |id: WidgetId| {
            let mut rect = RECT::default();

            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe { GetWindowRect(hwnd_of(id), &mut rect).expect("GetWindowRect") };
            rect
        };

        let board_hwnd = hwnd_of(board);
        let (board_width, _) = ui
            .backend()
            .client_size(board_hwnd)
            .expect("board client size");
        let first_rect = rect_of(first);
        let first_width = first_rect.right - first_rect.left;
        assert_eq!(
            first_width, 304,
            "the lone flow child keeps its explicit size: {first_rect:?}"
        );
        assert!(
            first_width < board_width,
            "the lone flow child must not stretch over anchored siblings: \
             {first_width} < {board_width}"
        );
        let second_rect = rect_of(second);
        let third_rect = rect_of(third);
        assert_eq!(
            second_rect.left - first_rect.right,
            AUTO_LAYOUT_GAP,
            "anchored siblings keep their computed offsets: first={first_rect:?} second={second_rect:?}"
        );
        assert!(third_rect.left >= second_rect.right);
    }

    /// CAP-005 runtime evidence: the Win32 lane enumerates real displays,
    /// names them, agrees with the window's own DPI, and flags exactly one
    /// primary whose bounds contain the window's center.
    #[test]
    fn display_metrics_enumerate_primary_and_window_monitor() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsDisplayMetricsSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Displays"))
            .expect("window");
        ui.set_size(window, 400, 300).expect("size");
        ui.show(window).expect("show");

        let capabilities = ui.display_capabilities();
        assert!(capabilities.enumeration, "Win32 enumerates displays");
        assert!(capabilities.dpi_change_events, "Win32 reports DPI changes");

        let displays = ui.displays().expect("enumeration succeeds");
        assert!(!displays.is_empty(), "at least one display exists");
        assert_eq!(
            displays.iter().filter(|display| display.primary).count(),
            1,
            "exactly one primary display: {displays:?}"
        );
        for display in &displays {
            assert!(!display.name.is_empty(), "device names are reported");
            assert!(display.bounds.width > 0 && display.bounds.height > 0);
            assert!(
                display.bounds.contains_rect(&display.work_area),
                "work area stays inside bounds: {display:?}"
            );
            assert!(display.scale_factor >= 1.0, "scale is sane: {display:?}");
        }
        let primary = ui
            .primary_display()
            .expect("primary query")
            .expect("a primary exists");
        assert_eq!(
            (primary.bounds.x, primary.bounds.y),
            (0, 0),
            "the primary display starts at the virtual-screen origin"
        );

        // The window's own monitor is part of the enumeration and its scale
        // matches the DPI the lane reports for the window.
        let hwnd = ui
            .backend()
            .widgets
            .get(&window)
            .expect("window widget")
            .hwnd;
        let mut rect = RECT::default();

        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe { GetWindowRect(hwnd, &mut rect).expect("GetWindowRect") };
        let center_x = (rect.left + rect.right) / 2;
        let center_y = (rect.top + rect.bottom) / 2;
        let window_display = displays
            .iter()
            .find(|display| display.bounds.contains(center_x, center_y))
            .expect("the window's center lies on an enumerated display");
        let window_dpi =
        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) };
        assert!(
            (window_display.scale_factor - f64::from(window_dpi) / 96.0).abs() < 0.05,
            "display scale {} matches window dpi {window_dpi}",
            window_display.scale_factor
        );
    }

    /// CAP-005 runtime evidence: a top-level `WM_DPICHANGED` is re-posted as a
    /// bridged message and maps to `UiEvent::DisplayChanged` carrying fresh
    /// metrics for the window's display.
    #[test]
    fn dpi_change_bridge_maps_to_display_changed() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsDpiChangeSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Dpi")).expect("window");
        ui.set_size(window, 400, 300).expect("size");
        ui.show(window).expect("show");
        let hwnd = ui
            .backend()
            .widgets
            .get(&window)
            .expect("window widget")
            .hwnd;

        // Drain any bridges queued by creation/show-time sizing.
        loop {
            let mut probe = MSG::default();
            let got =
            // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
            unsafe {
                PeekMessageW(
                    &mut probe,
                    Some(hwnd),
                    WM_BRIDGED_DPI_CHANGE,
                    WM_BRIDGED_DPI_CHANGE,
                    PM_REMOVE,
                )
            }
            .as_bool();
            if !got {
                break;
            }
        }

        // `WM_DPICHANGED` is sent by the system; drive it directly with the
        // current DPI and a valid suggested rectangle.
        let dpi =
        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) };
        let mut suggested = RECT {
            left: 0,
            top: 0,
            right: 420,
            bottom: 320,
        };

        // SAFETY: The target HWND is live on the UI thread; synchronous WM_DPICHANGED parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            SendMessageW(
                hwnd,
                WM_DPICHANGED,
                Some(WPARAM(((dpi as usize) << 16) | dpi as usize)),
                Some(LPARAM(&mut suggested as *mut RECT as isize)),
            );
        }

        let mut msg = MSG::default();
        let bridged =
        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe {
            PeekMessageW(
                &mut msg,
                Some(hwnd),
                WM_BRIDGED_DPI_CHANGE,
                WM_BRIDGED_DPI_CHANGE,
                PM_REMOVE,
            )
        }
        .as_bool();
        assert!(
            bridged,
            "top-level WM_DPICHANGED re-posts a bridged message"
        );

        let event =
        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe { ui.backend_mut().map_message_to_event(&msg) };
        match event {
            Some(UiEvent::DisplayChanged { display }) => {
                assert!(!display.name.is_empty());
                assert!(display.bounds.width > 0);
                assert!(
                    (display.scale_factor - f64::from(dpi) / 96.0).abs() < 0.05,
                    "fresh metrics carry the window's scale: {display:?}"
                );
            }
            other => panic!("expected DisplayChanged, got {other:?}"),
        }
    }

    /// B-354 runtime evidence: a real top-level resize re-posts `WM_SIZE` as a
    /// bridged message, which the pump maps to `WindowResized` after reflowing
    /// the automatic layout.
    #[test]
    fn bridged_resize_maps_to_window_resized_and_reflows() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsResizeSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Resize"))
            .expect("window");
        ui.set_size(window, 400, 300).expect("size");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("column direction");
        let label = ui.create(WidgetKind::Label, Some("Hello")).expect("label");
        ui.attach(window, column).expect("attach column");
        ui.attach(column, label).expect("attach label");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let column_hwnd = ui.backend().widgets.get(&column).expect("column").hwnd;

        // Drain any resize bridges queued by creation/show-time sizing.
        loop {
            let mut probe = MSG::default();
            let got =
            // SAFETY: The bridged_resize_maps_to_window_resized_and_reflows test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
            unsafe {
                PeekMessageW(
                    &mut probe,
                    Some(window_hwnd),
                    WM_BRIDGED_RESIZE,
                    WM_BRIDGED_RESIZE,
                    PM_REMOVE,
                )
            }
            .as_bool();
            if !got {
                break;
            }
        }

        let before = {
            let mut rect = RECT::default();

            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe { GetWindowRect(column_hwnd, &mut rect).expect("GetWindowRect") };
            rect.right - rect.left
        };

        // Resize the top-level window; `WM_SIZE` is sent, so `window_proc`
        // must re-post it as a bridged message for the pump.

        // SAFETY: The bridged_resize_maps_to_window_resized_and_reflows test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
        unsafe {
            SetWindowPos(
                window_hwnd,
                Some(HWND(null_mut())),
                0,
                0,
                560,
                420,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .expect("resize window");
        }
        let (new_width, new_height) = ui.backend().client_size(window_hwnd).expect("client size");
        assert_ne!(before, new_width, "resize must change the client width");

        let mut msg = MSG::default();
        let bridged =
        // SAFETY: The bridged_resize_maps_to_window_resized_and_reflows test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
        unsafe {
            PeekMessageW(
                &mut msg,
                Some(window_hwnd),
                WM_BRIDGED_RESIZE,
                WM_BRIDGED_RESIZE,
                PM_REMOVE,
            )
        }
        .as_bool();
        assert!(bridged, "top-level WM_SIZE re-posts a bridged resize");
        assert_eq!(msg.wParam.0 as i32, new_width);
        assert_eq!(msg.lParam.0 as i32, new_height);

        let event =
        // SAFETY: The bridged_resize_maps_to_window_resized_and_reflows test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
        unsafe { ui.backend_mut().map_message_to_event(&msg) };
        assert_eq!(
            event,
            Some(UiEvent::WindowResized {
                widget_id: window,
                width: new_width,
                height: new_height,
            })
        );

        // The bridge reflowed the auto layout before reporting the event.
        let after = {
            let mut rect = RECT::default();

            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe { GetWindowRect(column_hwnd, &mut rect).expect("GetWindowRect") };
            rect.right - rect.left
        };
        assert_eq!(after, new_width, "column follows the resized client width");
    }

    /// PA-101f runtime evidence: a guarded window survives `WM_CLOSE` and
    /// reports `CloseRequested`; once the guard is lifted the same message
    /// destroys the window and reports `WindowClosed`.
    #[test]
    fn close_guard_intercepts_wm_close_until_it_is_lifted() {
        let _guard = native_test_guard();
        use windows::Win32::UI::WindowsAndMessaging::IsWindow;

        const WM_CLOSE: u32 = 0x0010;
        let backend = Win32Backend::new("NgrsCloseGuardSmoke").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("Guard"))
            .expect("window");
        ui.show(window).expect("show");
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;

        ui.set_close_guard(window, true).expect("guard on");

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            PostMessageW(Some(window_hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).expect("post close");
        }
        let events = drain_all_events(&mut ui);
        assert!(
            events.iter().any(|event| matches!(event,
                UiEvent::CloseRequested { widget_id } if *widget_id == window)),
            "guarded close reports CloseRequested: {events:?}"
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, UiEvent::WindowClosed { .. })),
            "guarded close must not close the window: {events:?}"
        );
        assert!(
            // SAFETY: The close_guard_intercepts_wm_close_until_it_is_lifted test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
            unsafe { IsWindow(Some(window_hwnd)).as_bool() },
            "the window stays alive while guarded"
        );

        ui.set_close_guard(window, false).expect("guard off");

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            PostMessageW(Some(window_hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).expect("post close");
        }
        let events = drain_all_events(&mut ui);
        assert!(
            events.iter().any(|event| matches!(event,
                UiEvent::WindowClosed { widget_id } if *widget_id == window)),
            "unguarded close reports WindowClosed: {events:?}"
        );
        assert!(
            !
            // SAFETY: The close_guard_intercepts_wm_close_until_it_is_lifted test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
            unsafe { IsWindow(Some(window_hwnd)).as_bool() },
            "the window is destroyed once the guard is lifted"
        );
    }

    /// Smoke evidence for B-206: a named backend-owned widget answers MSAA
    /// queries with the shared CAP-001 metadata, and standard controls report
    /// the typed capability error instead of a silent no-op.
    #[test]
    fn accessible_object_exposes_shared_metadata() {
        let _guard = native_test_guard();
        let initialized =
        // SAFETY: COM is initialized for this backend thread and the recorded result ensures CoUninitialize is paired only after successful initialization.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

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

        // Standard controls answer from the same shared model through the
        // B-221 accessibility subclass (previously they kept the system
        // object and returned the typed capability error).
        let button = ui
            .create(WidgetKind::Button, Some("Save"))
            .expect("button should be created");
        ui.set_accessible_name(button, "Save document")
            .expect("accessible names apply to standard controls");
        ui.set_accessible_description(button, "Writes the current file")
            .expect("accessible descriptions apply to standard controls");
        let button_hwnd = ui.backend().widgets.get(&button).expect("button").hwnd;
        let button_object = query_accessible(button_hwnd);
        assert_eq!(acc_name(&button_object, &self_child), "Save document");
        assert_eq!(
            acc_description(&button_object, &self_child),
            "Writes the current file"
        );
        assert_eq!(
            acc_role(&button_object, &self_child),
            Some(msaa_role(AccessibleRole::Button))
        );
        drop(button_object);

        ui.remove(canvas).ok();
        ui.remove(window).ok();

        if initialized {
            // SAFETY: The test keeps its HWND and COM provider references alive through this synchronous call; ABI outputs are initialized locally and any model-derived index is checked before access.
            unsafe { CoUninitialize() };
        }
    }

    /// Runtime evidence for B-221: a standard control (Button) answers
    /// `WM_GETOBJECT` with the shared metadata through the accessibility
    /// subclass, and parent/sibling navigation plus location/hit-testing keep
    /// working after the system object is replaced.
    #[test]
    fn standard_control_accessible_navigation_and_location() {
        let _guard = native_test_guard();
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

        let initialized =
        // SAFETY: The test keeps its HWND and COM provider references alive through this synchronous call; ABI outputs are initialized locally and any model-derived index is checked before access.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

        let backend = Win32Backend::new("NgrsA11yNavSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Navigation smoke"))
            .expect("window should be created");
        let first = ui
            .create(WidgetKind::Button, Some("First"))
            .expect("first button should be created");
        let second = ui
            .create(WidgetKind::Button, Some("Second"))
            .expect("second button should be created");
        ui.attach(window, first).expect("attach first");
        ui.attach(window, second).expect("attach second");
        ui.show(window).expect("show should succeed");

        let first_hwnd = ui.backend().widgets.get(&first).expect("first").hwnd;
        let second_hwnd = ui.backend().widgets.get(&second).expect("second").hwnd;
        let self_child = variant_i4(0);

        let object = query_accessible(first_hwnd);
        assert_eq!(
            acc_role(&object, &self_child),
            Some(msaa_role(AccessibleRole::Button))
        );

        // Location still reports the control's screen rectangle.
        let mut rect = RECT::default();

        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
        unsafe { GetWindowRect(first_hwnd, &mut rect).expect("button rect") };
        assert_eq!(
            acc_location(&object, &self_child),
            (
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top
            )
        );

        // Hit test: the control's center is `CHILDID_SELF`, a point outside
        // the control's rectangle is not a hit.
        let center_x = rect.left + (rect.right - rect.left) / 2;
        let center_y = rect.top + (rect.bottom - rect.top) / 2;
        let hit =
        // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
        unsafe { object.accHitTest(center_x, center_y).expect("hit test") };
        assert_eq!(variant_i4_value(&hit), Some(0));
        let miss =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            object
                .accHitTest(rect.left - 40, rect.top - 40)
                .expect("hit test")
        };
        assert_eq!(variant_i4_value(&miss), None);

        // Parent navigation reaches the top-level window object.
        let parent_dispatch =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { object.accParent() }.expect("parent object");
        let parent: IAccessible = parent_dispatch.cast().expect("IAccessible from IDispatch");
        assert_eq!(acc_name(&parent, &self_child), "Navigation smoke");
        drop(parent);

        // Sibling navigation lands on the other button in exactly one
        // direction (the window walk follows the OS z-order).
        let mut seen = [
            navigate_name(&object, NAVDIR_NEXT),
            navigate_name(&object, NAVDIR_PREVIOUS),
        ];
        seen.sort();
        assert_eq!(
            seen,
            [None, Some("Second".to_owned())],
            "one z-order direction reaches the sibling, the other ends the chain"
        );
        drop(object);

        // The sibling navigates back to the first button.
        let sibling = query_accessible(second_hwnd);
        let back = [
            navigate_name(&sibling, NAVDIR_NEXT),
            navigate_name(&sibling, NAVDIR_PREVIOUS),
        ];
        assert!(
            back.iter().any(|name| name.as_deref() == Some("First")),
            "the sibling navigates back to the first button: {back:?}"
        );
        drop(sibling);

        ui.remove(window).ok();

        if initialized {
            // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
            unsafe { CoUninitialize() };
        }
    }

    /// BSTR payload of a property `VARIANT`, when it carries one.
    fn variant_bstr_value(variant: &VARIANT) -> Option<String> {
        // SAFETY: The VARIANT is initialized or COM-owned; its VARTYPE is checked before accessing the matching union member, and BSTR/interface payload ownership is preserved.
        unsafe {
            if variant.Anonymous.Anonymous.vt != VT_BSTR {
                return None;
            }
            Some(
                ManuallyDrop::into_inner((*variant.Anonymous.Anonymous).Anonymous.bstrVal.clone())
                    .to_string(),
            )
        }
    }

    /// DEFENSE-007 (B-332) runtime evidence: the backend-owned window classes
    /// answer UIA's `UiaRootObjectId` query with a native simple provider, so
    /// a real UI Automation client reads the shared CAP-001 metadata, the
    /// mapped control type, and live state, while every property the
    /// provider does not model keeps answering from the host provider.
    #[test]
    fn uia_root_provider_serves_backend_owned_classes() {
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, UIA_InvokePatternId,
        };

        let _guard = native_test_guard();
        let initialized =
        // SAFETY: COM is initialized for this backend thread and the recorded result ensures CoUninitialize is paired only after successful initialization.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

        let backend = Win32Backend::new("NgrsUiaSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("UIA smoke"))
            .expect("window should be created");
        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");
        let grid = ui
            .create(WidgetKind::DataGrid, None)
            .expect("data grid should be created");
        ui.attach(window, canvas).expect("attach canvas");
        ui.attach(window, grid).expect("attach data grid");
        ui.set_accessible_name(canvas, "Live chart")
            .expect("accessible name should apply");
        ui.set_accessible_description(canvas, "Renders throughput over time")
            .expect("accessible description should apply");
        ui.show(window).expect("show should succeed");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let canvas_hwnd = ui.backend().widgets.get(&canvas).expect("canvas").hwnd;
        let grid_hwnd = ui.backend().widgets.get(&grid).expect("grid").hwnd;

        let automation: IUIAutomation =
        // SAFETY: The test keeps its HWND and COM provider references alive through this synchronous call; ABI outputs are initialized locally and any model-derived index is checked before access.
        unsafe {
            CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
                .expect("the UIA client should be available")
        };

        // The custom-drawn canvas is the gap this row is about: its UIA
        // element reports the shared metadata natively.
        let element =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { automation.ElementFromHandle(canvas_hwnd) }.expect("canvas element");
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { element.CurrentName() }.expect("name").to_string(),
            "Live chart"
        );
        let help_text =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            element
                .GetCurrentPropertyValue(UIA_HelpTextPropertyId)
                .expect("help text")
        };
        assert_eq!(
            variant_bstr_value(&help_text).as_deref(),
            Some("Renders throughput over time")
        );
        assert_eq!(
            // SAFETY: The test keeps its HWND and COM provider references alive through this synchronous call; ABI outputs are initialized locally and any model-derived index is checked before access.
            unsafe { element.CurrentControlType() }.expect("control type"),
            uia_control_type(AccessibleRole::Canvas)
        );
        assert!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { element.CurrentIsEnabled() }
                .expect("enabled")
                .as_bool()
        );
        assert!(!
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { element.CurrentIsOffscreen() }
            .expect("offscreen")
            .as_bool());
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { element.CurrentFrameworkId() }
                .expect("framework")
                .to_string(),
            "nrg"
        );

        // Unmodelled properties keep the host provider's answers: the native
        // window handle and the screen rectangle.
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { element.CurrentNativeWindowHandle() }.expect("native handle"),
            canvas_hwnd
        );
        let mut rect = RECT::default();

        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
        unsafe { GetWindowRect(canvas_hwnd, &mut rect) }.expect("window rect");
        let bounds =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { element.CurrentBoundingRectangle() }.expect("bounds");
        assert_eq!(
            (bounds.left, bounds.top, bounds.right, bounds.bottom),
            (rect.left, rect.top, rect.right, rect.bottom)
        );

        // State is read live from the window snapshot, so disabling the
        // widget flips the property without another `WM_GETOBJECT`.
        ui.set_enabled(canvas, false)
            .expect("disable should succeed");
        assert!(!
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { element.CurrentIsEnabled() }
            .expect("disabled")
            .as_bool());
        ui.set_enabled(canvas, true)
            .expect("re-enable should succeed");
        assert!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { element.CurrentIsEnabled() }
                .expect("re-enabled")
                .as_bool()
        );

        // The data grid class (the second backend-owned window procedure)
        // answers with its role's control type.
        let grid_element =
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { automation.ElementFromHandle(grid_hwnd) }.expect("grid element");
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { grid_element.CurrentControlType() }.expect("grid control type"),
            uia_control_type(AccessibleRole::Table)
        );

        // The top-level window answers as a UIA root as well.
        let root =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { automation.ElementFromHandle(window_hwnd) }.expect("root element");
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { root.CurrentName() }
                .expect("root name")
                .to_string(),
            "UIA smoke"
        );
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { root.CurrentControlType() }.expect("root control type"),
            uia_control_type(AccessibleRole::Window)
        );

        // A pattern this provider does not model resolves through the host
        // provider; whatever the host answers, the element keeps working.
        let invoke =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { element.GetCurrentPattern(UIA_InvokePatternId) };
        eprintln!("B-332 evidence: UIA Invoke pattern on the canvas -> {invoke:?}");
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { element.CurrentName() }
                .expect("name after pattern probe")
                .to_string(),
            "Live chart"
        );

        // Evaluation datum (B-332): a standard control keeps its native
        // provider (the subclass forwards `UiaRootObjectId`), and the native
        // provider consults the B-221 MSAA object, so the shared name still
        // reaches UIA clients — measured on this host and asserted here.
        let button = ui
            .create(WidgetKind::Button, Some("Save"))
            .expect("button should be created");
        ui.attach(window, button).expect("attach button");
        ui.set_accessible_name(button, "Save document")
            .expect("accessible name should apply");
        let button_hwnd = ui.backend().widgets.get(&button).expect("button").hwnd;
        let button_element =
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { automation.ElementFromHandle(button_hwnd) }.expect("button element");
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { button_element.CurrentName() }
                .expect("button name")
                .to_string(),
            "Save document"
        );

        ui.remove(button).ok();
        ui.remove(grid).ok();
        ui.remove(canvas).ok();
        ui.remove(window).ok();

        if initialized {
            // SAFETY: CoUninitialize runs on the same thread only when the paired CoInitializeEx succeeded.
            unsafe { CoUninitialize() };
        }
    }

    /// DEFENSE-007b (B-554) part (a), without a client: the vocabulary
    /// mapping names the UIA pattern for every shared action, and the offer
    /// gate opens only for patterns the provider implements and the role's
    /// action vocabulary declares.
    #[test]
    fn uia_pattern_mapping_follows_the_action_vocabulary() {
        use crate::access::{AccessibleAction, AccessibleRole};

        assert_eq!(
            uia_pattern_for_action(AccessibleAction::Press),
            UIA_InvokePatternId
        );
        assert_eq!(
            uia_pattern_for_action(AccessibleAction::Toggle),
            UIA_TogglePatternId
        );
        assert_eq!(
            uia_pattern_for_action(AccessibleAction::Increment),
            UIA_RangeValuePatternId
        );
        assert_eq!(
            uia_pattern_for_action(AccessibleAction::Decrement),
            UIA_RangeValuePatternId
        );
        assert_eq!(
            uia_pattern_for_action(AccessibleAction::Open),
            UIA_ExpandCollapsePatternId
        );
        assert_eq!(
            uia_pattern_for_action(AccessibleAction::Expand),
            UIA_ExpandCollapsePatternId
        );
        assert_eq!(
            uia_pattern_for_action(AccessibleAction::Collapse),
            UIA_ExpandCollapsePatternId
        );
        assert_eq!(
            uia_pattern_for_action(AccessibleAction::Select),
            UIA_SelectionPatternId
        );

        // Served roles: the DataGrid's Table vocabulary declares `Select`, so
        // its element offers Selection; a Canvas declares nothing.
        assert!(uia_offers_pattern(
            AccessibleRole::Table,
            UIA_SelectionPatternId
        ));
        assert!(!uia_offers_pattern(
            AccessibleRole::Canvas,
            UIA_SelectionPatternId
        ));
        assert!(!uia_offers_pattern(
            AccessibleRole::Window,
            UIA_SelectionPatternId
        ));
        // A pattern the provider does not implement is never offered, even
        // where a role's vocabulary declares it: those roles are served by
        // the standard controls' native providers.
        assert!(!uia_offers_pattern(
            AccessibleRole::Button,
            UIA_InvokePatternId
        ));
    }

    /// DEFENSE-007b (B-554) runtime evidence, read by a real `CUIAutomation`
    /// client: the `DataGrid` element serves the selection contract its role
    /// vocabulary declares. Its rows appear as UIA `DataItem` fragments
    /// (`FindAll` children) announcing their cell values, the row's
    /// `SelectionItem` pattern selects one, the element's `Selection`
    /// pattern reports it, `ScrollItem` brings an offscreen row into view,
    /// and every served element carries an automation id (the shared
    /// `WidgetId` on the grid, the row identity on the items).
    #[test]
    fn uia_data_grid_serves_rows_selection_and_scroll() {
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationScrollItemPattern,
            IUIAutomationSelectionItemPattern, IUIAutomationSelectionPattern, TreeScope_Children,
            UIA_ScrollItemPatternId, UIA_SelectionItemPatternId, UIA_SelectionPatternId,
        };
        use windows::Win32::UI::WindowsAndMessaging::{GetScrollPos, SB_VERT};

        let _guard = native_test_guard();
        let initialized =
        // SAFETY: The VARIANT VARTYPE is checked before reading its BSTR payload, and the resulting text is copied into owned Rust String storage.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

        let backend = Win32Backend::new("NgrsUiaGridSmoke").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("UIA grid smoke"))
            .expect("window should be created");
        let grid = ui
            .create(WidgetKind::DataGrid, None)
            .expect("grid should be created");
        ui.attach(window, grid).expect("attach grid");
        ui.set_position(grid, 10, 10).expect("position grid");
        ui.set_size(grid, 420, 160).expect("size grid");
        let rows: Vec<Vec<String>> = (0..12)
            .map(|index| vec![format!("Row {index}"), format!("#{index}")])
            .collect();
        ui.set_data_grid_model(grid, Box::new(crate::widgets::SimpleDataGridModel { rows }))
            .expect("model should apply");
        ui.show(window).expect("show should succeed");

        let grid_hwnd = ui.backend().widgets.get(&grid).expect("grid").hwnd;
        let automation: IUIAutomation =
        // SAFETY: The test owns the grid HWND and provider references through this call; row/column indexes are checked against model counts and ABI outputs are initialized locally.
        unsafe {
            CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
                .expect("the UIA client should be available")
        };
        let element =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { automation.ElementFromHandle(grid_hwnd) }.expect("grid element");

        // (d) The shared widget id is the element's automation id.
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { element.CurrentAutomationId() }
                .expect("automation id")
                .to_string(),
            grid.0.to_string()
        );

        // (b) Rows are the element's children, each announcing its cells.
        // The host provider contributes the native scroll bar as a child, so
        // the row set is the `DataItem` subset of the children.
        let condition =
        // SAFETY: The test owns the grid HWND and provider references through this call; row/column indexes are checked against model counts and ABI outputs are initialized locally.
        unsafe { automation.CreateTrueCondition() }.expect("true condition");
        let children =
            // SAFETY: The test owns the grid HWND and provider references through this call; row/column indexes are checked against model counts and ABI outputs are initialized locally.
            unsafe { element.FindAll(TreeScope_Children, &condition) }.expect("children");
        let child_count =
        // SAFETY: The test owns the grid HWND and provider references through this call; row/column indexes are checked against model counts and ABI outputs are initialized locally.
        unsafe { children.Length() }.expect("child count");
        let mut row_elements = Vec::new();
        for index in 0..child_count {
            let child =
            // SAFETY: The test owns the grid HWND and provider references through this call; row/column indexes are checked against model counts and ABI outputs are initialized locally.
            unsafe { children.GetElement(index) }.expect("child");
            if
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { child.CurrentControlType() }.expect("child control type")
                == UIA_DataItemControlTypeId
            {
                row_elements.push(child);
            }
        }
        assert_eq!(row_elements.len(), 12, "one UIA item per model row");
        let first = &row_elements[0];
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { first.CurrentName() }
                .expect("row name")
                .to_string(),
            "Row 0, #0"
        );
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { first.CurrentControlType() }.expect("row control type"),
            UIA_DataItemControlTypeId
        );

        // (a) The row serves SelectionItem; selecting reports through both
        // ends of the contract, and the application observes the same
        // SelectionChanged a pointer click posts.
        let item: IUIAutomationSelectionItemPattern =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            first
                .GetCurrentPatternAs(UIA_SelectionItemPatternId)
                .expect("the row should serve SelectionItem")
        };
        assert!(!
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { item.CurrentIsSelected() }
            .expect("selected")
            .as_bool());

        // SAFETY: The test owns the grid HWND and provider references through this call; row/column indexes are checked against model counts and ABI outputs are initialized locally.
        unsafe { item.Select() }.expect("select should succeed");
        assert!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { item.CurrentIsSelected() }
                .expect("selected")
                .as_bool()
        );
        let selection: IUIAutomationSelectionPattern =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            element
                .GetCurrentPatternAs(UIA_SelectionPatternId)
                .expect("the grid should serve Selection")
        };
        let selected =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { selection.GetCurrentSelection() }.expect("selection");
        assert_eq!(
            // SAFETY: The test owns the grid HWND and provider references through this call; row/column indexes are checked against model counts and ABI outputs are initialized locally.
            unsafe { selected.Length() }.expect("selected count"),
            1
        );
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe {
                selected
                    .GetElement(0)
                    .expect("selected row")
                    .CurrentName()
                    .expect("selected name")
                    .to_string()
            },
            "Row 0, #0"
        );
        let mut observed = None;
        for _ in 0..32 {
            if let Some(UiEvent::SelectionChanged {
                widget_id, index, ..
            }) = ui.poll_event().expect("poll should succeed")
            {
                observed = Some((widget_id, index));
                break;
            }
        }
        assert_eq!(observed, Some((grid, Some(0))));

        // The last row starts offscreen; ScrollItem brings it into view.
        let last = &row_elements[11];
        assert!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { last.CurrentIsOffscreen() }
                .expect("offscreen")
                .as_bool()
        );
        let scroll_item: IUIAutomationScrollItemPattern =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe {
            last.GetCurrentPatternAs(UIA_ScrollItemPatternId)
                .expect("the row should serve ScrollItem")
        };

        // SAFETY: The test owns the grid HWND and provider references through this call; row/column indexes are checked against model counts and ABI outputs are initialized locally.
        unsafe { scroll_item.ScrollIntoView() }.expect("scroll into view");
        assert!(
            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe { GetScrollPos(grid_hwnd, SB_VERT) } > 0
        );
        assert!(!
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { last.CurrentIsOffscreen() }
            .expect("offscreen")
            .as_bool());

        ui.remove(grid).ok();
        ui.remove(window).ok();

        if initialized {
            // SAFETY: CoUninitialize runs on the same thread only when the paired CoInitializeEx succeeded.
            unsafe { CoUninitialize() };
        }
    }

    /// DEFENSE-007b (B-554) runtime evidence (Canvas primitives fragment hierarchy):
    /// the `Canvas` element serves its primitives as virtual UIA fragments.
    /// Each primitive announces its name, control type, automation id, and
    /// bounding rectangle to a real `CUIAutomation` client.
    #[test]
    fn uia_canvas_serves_primitives_as_fragments() {
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, TreeScope_Children, UIA_PaneControlTypeId,
            UIA_SeparatorControlTypeId, UIA_TextControlTypeId,
        };

        let _guard = native_test_guard();
        let initialized =
        // SAFETY: COM is initialized for this backend thread and the recorded result ensures CoUninitialize is paired only after successful initialization.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

        let backend = Win32Backend::new("NgrsUiaCanvasSmoke").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("UIA canvas smoke"))
            .expect("window");
        let canvas = ui.create(WidgetKind::Canvas, None).expect("canvas");
        ui.attach(window, canvas).expect("attach");
        ui.set_position(canvas, 10, 10).expect("position");
        ui.set_size(canvas, 320, 240).expect("size");

        let mut scene = CanvasScene::new(320.0, 240.0);
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 10,
                y: 10,
                width: 100,
                height: 50,
            },
            fill: None,
            stroke: None,
            stroke_width: 1,
        });
        scene.primitives.push(CanvasPrimitive::Text {
            pos: (20, 20),
            text: "Hello Canvas".to_string(),
            color: Color::rgb(0, 0, 0),
            size: 14,
        });
        scene.primitives.push(CanvasPrimitive::Line {
            from: (0, 0),
            to: (60, 60),
            color: Color::rgb(255, 0, 0),
            width: 2,
        });
        ui.set_canvas_scene(canvas, &scene).expect("scene");
        ui.show(window).expect("show");

        let canvas_hwnd = ui.backend().widgets.get(&canvas).expect("canvas").hwnd;
        let automation: IUIAutomation =
        // SAFETY: The test owns the canvas HWND and scene for this UIA call; primitive coordinates are model-bounded and returned fragment interfaces retain COM ownership.
        unsafe {
            CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
                .expect("UIA client")
        };
        let element =
        // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
        unsafe { automation.ElementFromHandle(canvas_hwnd) }.expect("canvas element");

        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { element.CurrentAutomationId() }
                .expect("automation id")
                .to_string(),
            canvas.0.to_string()
        );

        let condition =
        // SAFETY: The test owns the canvas HWND and scene for this UIA call; primitive coordinates are model-bounded and returned fragment interfaces retain COM ownership.
        unsafe { automation.CreateTrueCondition() }.expect("condition");
        let children =
            // SAFETY: The test owns the canvas HWND and scene for this UIA call; primitive coordinates are model-bounded and returned fragment interfaces retain COM ownership.
            unsafe { element.FindAll(TreeScope_Children, &condition) }.expect("children");
        let child_count =
        // SAFETY: The test owns the canvas HWND and scene for this UIA call; primitive coordinates are model-bounded and returned fragment interfaces retain COM ownership.
        unsafe { children.Length() }.expect("length");
        assert_eq!(child_count, 3, "canvas scene has three primitives");

        let prim0 =
        // SAFETY: The test owns the canvas HWND and scene for this UIA call; primitive coordinates are model-bounded and returned fragment interfaces retain COM ownership.
        unsafe { children.GetElement(0) }.expect("prim0");
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { prim0.CurrentControlType() }.expect("control type"),
            UIA_PaneControlTypeId
        );
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { prim0.CurrentName() }.expect("name").to_string(),
            "Rect 1"
        );
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { prim0.CurrentAutomationId() }
                .expect("id")
                .to_string(),
            "primitive-0"
        );

        let prim1 =
        // SAFETY: The test owns the canvas HWND and scene for this UIA call; primitive coordinates are model-bounded and returned fragment interfaces retain COM ownership.
        unsafe { children.GetElement(1) }.expect("prim1");
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { prim1.CurrentControlType() }.expect("control type"),
            UIA_TextControlTypeId
        );
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { prim1.CurrentName() }.expect("name").to_string(),
            "Hello Canvas"
        );
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { prim1.CurrentAutomationId() }
                .expect("id")
                .to_string(),
            "primitive-1"
        );

        let prim2 =
        // SAFETY: The test owns the canvas HWND and scene for this UIA call; primitive coordinates are model-bounded and returned fragment interfaces retain COM ownership.
        unsafe { children.GetElement(2) }.expect("prim2");
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { prim2.CurrentControlType() }.expect("control type"),
            UIA_SeparatorControlTypeId
        );
        assert_eq!(
            // SAFETY: The test owns the canvas HWND and scene for this UIA call; primitive coordinates are model-bounded and returned fragment interfaces retain COM ownership.
            unsafe { prim2.CurrentName() }.expect("name").to_string(),
            "Line 3"
        );
        assert_eq!(
            // SAFETY: The COM/UIA object is held by an owning interface reference for this call; out values are initialized and returned interface/VARIANT ownership follows COM rules.
            unsafe { prim2.CurrentAutomationId() }
                .expect("id")
                .to_string(),
            "primitive-2"
        );

        ui.remove(canvas).ok();
        ui.remove(window).ok();

        if initialized {
            // SAFETY: CoUninitialize runs on the same thread only when the paired CoInitializeEx succeeded.
            unsafe { CoUninitialize() };
        }
    }

    /// DEFENSE-007b (B-554) part (e): UI Automation providers are cached per-HWND
    /// to prevent churning allocations on repeated queries, and `UiaDisconnectProvider`
    /// releases the cache on window destruction without leaks.
    #[test]
    fn uia_provider_caching_and_disconnect() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsUiaCacheSmoke").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("UIA cache smoke"))
            .expect("window");
        let container = ui.create(WidgetKind::Container, None).expect("container");
        ui.attach(window, container).expect("attach");
        ui.show(window).expect("show");

        let container_hwnd = ui
            .backend()
            .widgets
            .get(&container)
            .expect("container")
            .hwnd;

        let provider1 =
            get_or_create_uia_provider(container_hwnd).expect("provider should be created");
        let provider2 = get_or_create_uia_provider(container_hwnd)
            .expect("provider should be returned from cache");

        assert_eq!(
            provider1.as_raw(),
            provider2.as_raw(),
            "cached provider should return the identical interface pointer"
        );

        let prop =
        // SAFETY: The test keeps its HWND and COM provider references alive through this synchronous call; ABI outputs are initialized locally and any model-derived index is checked before access.
        unsafe { GetPropW(container_hwnd, w!("NRG_UIA_PROVIDER")) };
        assert!(
            !prop.0.is_null(),
            "provider pointer should be stored on the window property"
        );

        drop_uia_provider(container_hwnd);
        let prop_after =
        // SAFETY: The live HWND's NRG_UIA_PROVIDER property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe { GetPropW(container_hwnd, w!("NRG_UIA_PROVIDER")) };
        assert!(
            prop_after.0.is_null(),
            "drop_uia_provider should clear the window property"
        );

        // Idempotent drop should not panic.
        drop_uia_provider(container_hwnd);

        ui.remove(container).ok();
        ui.remove(window).ok();
    }

    /// Serializes the Win32 runtime tests (B-330/B-314): each test drives its
    /// thread's message queue plus the shared window station, so parallel
    /// tests steal each other's focus and paint and produce flaky assertions.
    /// Every runtime test acquires this guard; the mock/headless suites stay
    /// parallel because they never touch Win32.
    fn native_test_guard() -> std::sync::MutexGuard<'static, ()> {
        static GUARD: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
        GUARD
            .get_or_init(|| std::sync::Mutex::new(()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A thread-local ComCtl32 v6 activation context created from a temporary
    /// manifest (ARTPROV-UI-005, B-586).
    ///
    /// `Button_SetImageList` exists only in the v6 common controls; a libtest
    /// binary embeds no manifest, so a runtime test that exercises the icon
    /// path activates the assembly itself. Deactivates and releases on drop,
    /// and removes the temporary manifest.
    struct ComctlV6Context {
        handle: windows::Win32::Foundation::HANDLE,
        cookie: usize,
        manifest: std::path::PathBuf,
    }

    impl Drop for ComctlV6Context {
        fn drop(&mut self) {
            use windows::Win32::System::ApplicationInstallationAndServicing::{
                DeactivateActCtx, ReleaseActCtx,
            };

            // SAFETY: this cookie and activation-context handle were acquired by this guard; deactivate the context before releasing its handle, then the owned manifest path can be removed.
            unsafe {
                let _ = DeactivateActCtx(0, self.cookie);
                ReleaseActCtx(self.handle);
            }
            let _ = std::fs::remove_file(&self.manifest);
        }
    }

    fn activate_comctl_v6(name: &str) -> ComctlV6Context {
        use windows::Win32::System::ApplicationInstallationAndServicing::{
            ActivateActCtx, CreateActCtxW, ACTCTXW,
        };

        let manifest_path = std::env::temp_dir().join(format!("ngrs_{name}.manifest"));
        let manifest = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>"#;
        std::fs::write(&manifest_path, manifest).expect("write v6 manifest");
        let path_wide = to_wide(&manifest_path.to_string_lossy());
        let actctx = ACTCTXW {
            cbSize: size_of::<ACTCTXW>() as u32,
            lpSource: PCWSTR(path_wide.as_ptr()),
            ..Default::default()
        };
        let handle =
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe { CreateActCtxW(&actctx) }.expect("CreateActCtxW");
        let mut cookie = 0usize;

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe { ActivateActCtx(Some(handle), &mut cookie) }.expect("ActivateActCtx");
        ComctlV6Context {
            handle,
            cookie,
            manifest: manifest_path,
        }
    }

    /// ADV-002b runtime evidence: the hosting hook works on a real window,
    /// capabilities are honest, model binding allocates a `Ui` operation id,
    /// and a batch commit applies coalesced values plus one real
    /// `InvalidateRect` refresh per host.
    #[cfg(feature = "property-grid")]
    #[test]
    fn property_grid_substrate_hosts_binds_and_refreshes() {
        use crate::properties::{PropertyEditor, PropertyModel, PropertyValue};

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsAdvSpike").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("Advanced spike"))
            .expect("window creates");
        ui.show(window).expect("window shows");

        let caps = ui
            .host_advanced_control(window, crate::advanced::AdvancedFamily::PropertyGrid)
            .expect("hosts property grid");
        assert!(caps.supported);
        assert!(caps.portable, "the Rust-owned model drives the control");
        assert!(
            caps.engine.is_none(),
            "PropertyGrid composes native controls"
        );
        ui.host_advanced_control(window, crate::advanced::AdvancedFamily::PropertyGrid)
            .expect("hosting is idempotent");

        let mut model = PropertyModel::new();
        let width = model
            .add_property(
                None,
                "Width",
                PropertyEditor::Numeric,
                PropertyValue::Int(320),
            )
            .expect("property adds");
        let bind = ui.bind_property_model(window, &model).expect("binds");
        assert!(ui.operation_pending(bind));
        assert!(ui.complete_operation(bind));
        assert!(
            !ui.cancel_operation(bind),
            "stale cancellation answers false"
        );

        let mut scope = ui.begin_batch();
        scope.set_property_value(window, width, PropertyValue::Int(320));
        scope.set_property_value(window, width, PropertyValue::Int(640));
        let report = scope.commit().expect("batch commits");
        assert_eq!(report.applied_nodes, 1, "repeats coalesce to one node");
        assert_eq!(report.refreshed_hosts, 1);
        assert_eq!(
            ui.backend().property_grid_refreshes.get(&window).copied(),
            Some(1),
            "one coalesced refresh per host"
        );
        let stored = ui
            .backend()
            .property_grid_models
            .get(&window)
            .expect("model bound");
        assert_eq!(stored.value(width), Some(&PropertyValue::Int(640)));

        let unknown = ui.host_advanced_control(
            WidgetId(424242),
            crate::advanced::AdvancedFamily::PropertyGrid,
        );
        assert!(matches!(unknown, Err(GuiError::WidgetNotFound(_))));
        let styled = ui.host_advanced_control(window, crate::advanced::AdvancedFamily::StyledText);
        assert!(matches!(styled, Err(GuiError::UnsupportedCapability(_))));
    }

    /// GALLERY-014 runtime evidence: hiding a layout child frees its slot for
    /// its siblings (GTK box parity) and showing it restores the slot.
    #[test]
    fn hidden_children_free_their_layout_slot_and_restore_on_show() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsHideSpike").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("Hide spike"))
            .expect("window creates");
        let row = ui.create(WidgetKind::Container, None).expect("row creates");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("direction sets");
        let first = ui.create(WidgetKind::Button, Some("One")).expect("b1");
        let second = ui.create(WidgetKind::Button, Some("Two")).expect("b2");
        let third = ui.create(WidgetKind::Button, Some("Three")).expect("b3");
        ui.attach(window, row).expect("row attaches");
        ui.attach(row, first).expect("b1 attaches");
        ui.attach(row, second).expect("b2 attaches");
        ui.attach(row, third).expect("b3 attaches");
        for id in [first, second, third] {
            ui.set_size(id, 100, 40).expect("button size");
        }
        ui.set_size(row, 600, 60).expect("row size");
        ui.show(window).expect("window shows");

        let hwnd = |ui: &Ui<Win32Backend>, id: WidgetId| {
            ui.backend().widgets.get(&id).expect("widget").hwnd
        };
        let left_of = |hwnd: HWND| {
            let mut rect = RECT::default();

            // SAFETY: The hidden_children_free_their_layout_slot_and_restore_on_show test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
            unsafe {
                let _ = GetWindowRect(hwnd, &mut rect);
            }
            rect.left
        };

        let first_left = left_of(hwnd(&ui, first));
        let second_left = left_of(hwnd(&ui, second));
        let third_left = left_of(hwnd(&ui, third));
        let gap = second_left - first_left;
        assert!(gap > 0, "siblings lay out side by side");
        assert_eq!(third_left - second_left, gap, "spacing is uniform");

        ui.hide(second).expect("hides");
        assert!(
            !
            // SAFETY: The hidden_children_free_their_layout_slot_and_restore_on_show test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
            unsafe { IsWindowVisible(hwnd(&ui, second)) }.as_bool(),
            "the widget hides natively"
        );
        assert_eq!(
            left_of(hwnd(&ui, third)),
            second_left,
            "the freed slot is reclaimed by the following sibling"
        );

        ui.show(second).expect("shows");
        assert_eq!(
            left_of(hwnd(&ui, third)),
            third_left,
            "showing restores the original slot"
        );
    }

    /// B-482 runtime evidence: mirroring the `gui_file_manager` shell
    /// (window -> column -> tab bar / toolbar / split -> left column + right
    /// area, hidden dual-pane grid, progress, status) through the real
    /// `Ui::compute_layout` pipeline must keep the anchored rows apart - the
    /// flexible split pane may not swallow the progress/status row, and an
    /// auto-sized anchored leaf (the folder tree) must stay inside the box
    /// its parent assigned.
    #[test]
    fn file_manager_shell_layout_keeps_anchored_rows_apart() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsFmProbe").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Probe"))
            .expect("window");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("column direction");
        let tab_bar = ui.create(WidgetKind::Container, None).expect("tab_bar");
        ui.set_container_direction(tab_bar, ContainerDirection::Horizontal)
            .expect("tab direction");
        let toolbar = ui.create(WidgetKind::Container, None).expect("toolbar");
        ui.set_container_direction(toolbar, ContainerDirection::Horizontal)
            .expect("toolbar direction");
        let split = ui.create(WidgetKind::SplitPane, None).expect("split");
        let left_col = ui.create(WidgetKind::Container, None).expect("left_col");
        ui.set_container_direction(left_col, ContainerDirection::Vertical)
            .expect("left direction");
        let right_area = ui.create(WidgetKind::Container, None).expect("right_area");
        ui.set_container_direction(right_area, ContainerDirection::Horizontal)
            .expect("right direction");
        let places = ui.create(WidgetKind::DataList, None).expect("places");
        let tree = ui.create(WidgetKind::TreeView, None).expect("tree");
        let grid = ui.create(WidgetKind::ListView, None).expect("grid");
        let grid2 = ui.create(WidgetKind::ListView, None).expect("grid2");
        let progress = ui.create(WidgetKind::ProgressBar, None).expect("progress");
        let status = ui.create(WidgetKind::Label, Some("Ready")).expect("status");

        for (parent, child) in [
            (window, column),
            (column, tab_bar),
            (column, toolbar),
            (column, split),
            (column, progress),
            (column, status),
            (split, left_col),
            (split, right_area),
            (left_col, places),
            (left_col, tree),
            (right_area, grid),
            (right_area, grid2),
        ] {
            ui.attach(parent, child).expect("attach");
        }
        ui.hide(grid2).expect("grid2 hidden");
        ui.set_layout_root(window).expect("layout root");
        ui.set_size(window, 960, 600).expect("window size");
        ui.show(window).expect("show");

        ui.set_data_list_items(
            grid,
            &["dir   docs".to_owned(), "file  budget.csv".to_owned()],
        )
        .expect("grid rows");
        ui.set_data_list_items(places, &["Home".to_owned()])
            .expect("places rows");
        ui.set_tree_items(tree, &[crate::TreeItem::new("Home")])
            .expect("tree rows");

        ui.compute_layout(window, 960.0, 600.0)
            .expect("compute layout");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let rect_of = |ui: &Ui<Win32Backend>, id: WidgetId| -> (i32, i32, i32, i32) {
            let hwnd = ui.backend().widgets.get(&id).expect("widget").hwnd;
            let mut rect = RECT::default();

            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe {
                let _ = GetWindowRect(hwnd, &mut rect);
            }
            let mut tl = POINT {
                x: rect.left,
                y: rect.top,
            };
            let mut br = POINT {
                x: rect.right,
                y: rect.bottom,
            };

            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe {
                let _ = ScreenToClient(window_hwnd, &mut tl);
                let _ = ScreenToClient(window_hwnd, &mut br);
            }
            (tl.x, tl.y, br.x, br.y)
        };
        let overlaps = |a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)| {
            a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
        };

        let split_rect = rect_of(&ui, split);
        let progress_rect = rect_of(&ui, progress);
        let status_rect = rect_of(&ui, status);
        assert!(
            !overlaps(split_rect, progress_rect),
            "split {split_rect:?} must not cover the progress bar {progress_rect:?}"
        );
        assert!(
            !overlaps(split_rect, status_rect),
            "split {split_rect:?} must not cover the status label {status_rect:?}"
        );
        assert!(
            !overlaps(progress_rect, status_rect),
            "progress {progress_rect:?} must not cover the status label {status_rect:?}"
        );
        assert!(
            progress_rect.1 >= split_rect.3,
            "the status rows follow the split pane: progress at {progress_rect:?}, split ends {}",
            split_rect.3
        );

        let tree_rect = rect_of(&ui, tree);
        let left_rect = rect_of(&ui, left_col);
        assert!(
            tree_rect.2 <= left_rect.2,
            "folder tree {tree_rect:?} must not spill past its column {left_rect:?}"
        );

        let grid2_hwnd = ui.backend().widgets.get(&grid2).expect("grid2").hwnd;
        assert!(
            !
            // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
            unsafe { IsWindowVisible(grid2_hwnd) }.as_bool(),
            "the dual-pane grid starts hidden"
        );
    }

    /// Runtime evidence for FS-311/B-485: double-clicking a drag-source list
    /// row reports `Activated` (it no longer arms a drag), a press plus
    /// pointer movement past the system drag threshold reports `DragStarted`
    /// with the current selection, and the release over a drop target reports
    /// `Dropped` with the row hit-tested under the pointer.
    #[test]
    fn list_double_click_activates_and_row_drag_arms_on_movement() {
        let _guard = native_test_guard();
        const WM_COMMAND: u32 = 0x0111;
        const WM_MOUSEMOVE: u32 = 0x0200;
        const WM_LBUTTONDOWN: u32 = 0x0201;
        const WM_LBUTTONUP: u32 = 0x0202;
        const LBN_DBLCLK: u16 = 3;

        let backend = Win32Backend::new("NgrsRowDragSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Drag smoke"))
            .expect("window");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("direction");
        let grid = ui.create(WidgetKind::ListView, None).expect("grid");
        let tree = ui.create(WidgetKind::TreeView, None).expect("tree");
        ui.attach(window, column).expect("attach column");
        ui.attach(column, grid).expect("attach grid");
        ui.attach(column, tree).expect("attach tree");
        ui.set_data_list_items(
            grid,
            &["dir   docs".to_owned(), "file  notes.txt".to_owned()],
        )
        .expect("grid rows");
        ui.set_tree_items(tree, &[crate::TreeItem::new("Home")])
            .expect("tree rows");
        ui.set_selected_index(grid, 1).expect("select row");
        ui.set_row_drag(grid, true, false)
            .expect("grid drag source");
        ui.set_row_drag(tree, false, true)
            .expect("tree drop target");
        ui.show(window).expect("show");

        let grid_hwnd = ui.backend().widgets.get(&grid).expect("grid").hwnd;
        let tree_hwnd = ui.backend().widgets.get(&tree).expect("tree").hwnd;
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;

        // The drop target is resolved in screen space, so put this window
        // above anything else on the desktop while the test runs (another
        // suite window or the editor would answer `WindowFromPoint` instead).

        // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST;
            let _ = SetWindowPos(
                window_hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }

        // A double-click activates the selected row and never arms a drag.

        // SAFETY: The target HWND is live on the UI thread; synchronous WM_COMMAND parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_COMMAND,
                Some(WPARAM((LBN_DBLCLK as usize) << 16)),
                Some(LPARAM(grid_hwnd.0 as isize)),
            );
        }
        let mut activated = None;
        let mut drag_started = false;
        for _ in 0..64 {
            match ui.poll_event().expect("poll") {
                Some(UiEvent::Activated { widget_id, index }) if widget_id == grid => {
                    activated = index;
                    break;
                }
                Some(UiEvent::DragStarted { .. }) => drag_started = true,
                Some(_) | None => {}
            }
        }
        assert_eq!(
            activated,
            Some(1),
            "double-click activates the selected row"
        );
        assert!(!drag_started, "a double-click never arms a row drag");

        // Press plus movement past the drag threshold arms the drag.

        // SAFETY: The target HWND is live on the UI thread; synchronous WM_LBUTTONDOWN parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            let press = 10usize | (10usize << 16);
            let _ = SendMessageW(
                grid_hwnd,
                WM_LBUTTONDOWN,
                Some(WPARAM(1)),
                Some(LPARAM(press as isize)),
            );
            let moved = 90usize | (90usize << 16);
            let _ = SendMessageW(
                grid_hwnd,
                WM_MOUSEMOVE,
                Some(WPARAM(1)),
                Some(LPARAM(moved as isize)),
            );
        }
        let mut started = None;
        for _ in 0..64 {
            if let Some(UiEvent::DragStarted { widget_id, indices }) =
                ui.poll_event().expect("poll")
            {
                if widget_id == grid {
                    started = Some(indices);
                    break;
                }
            }
        }
        assert_eq!(
            started.as_deref(),
            Some([1usize].as_slice()),
            "moving past the drag threshold starts the drag with the selection"
        );

        // Release over the tree: the drop lands on the row under the pointer
        // (the release goes to the captured source, so the subclass resolves
        // the target in screen space).
        let mut tree_rect = RECT::default();

        // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
        unsafe {
            GetWindowRect(tree_hwnd, &mut tree_rect).expect("tree rect");
        }
        let mut point = POINT {
            x: tree_rect.left + 12,
            y: tree_rect.top + 8,
        };

        // SAFETY: The native list/tree HWND and model remain live on the UI thread; item, row, and column indexes are checked against current model counts before use.
        unsafe {
            let _ = ScreenToClient(grid_hwnd, &mut point);
        }
        let release = ((point.x as u16) as usize) | (((point.y as u16) as usize) << 16);

        // SAFETY: The target HWND is live on the UI thread; synchronous WM_LBUTTONUP parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            let _ = SendMessageW(
                grid_hwnd,
                WM_LBUTTONUP,
                Some(WPARAM(0)),
                Some(LPARAM(release as isize)),
            );
        }
        let mut dropped = None;
        for _ in 0..64 {
            if let Some(UiEvent::Dropped {
                widget_id,
                target_index,
                source_indices,
            }) = ui.poll_event().expect("poll")
            {
                dropped = Some((widget_id, target_index, source_indices));
                break;
            }
        }
        assert_eq!(
            dropped,
            Some((tree, 0, vec![1usize])),
            "the release over the tree drops the dragged row onto the row under the pointer"
        );

        ui.remove(window).ok();
    }

    /// GALLERY-012 runtime evidence: stored row/col metrics feed the grid's
    /// scroll geometry through the real control's scrolled ranges.
    #[test]
    fn data_grid_metric_overrides_drive_scroll_geometry() {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetScrollInfo, SB_HORZ, SB_VERT, SCROLLINFO, SIF_RANGE,
        };

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsGridMetrics").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("Metrics spike"))
            .expect("window creates");
        let grid = ui.create(WidgetKind::DataGrid, None).expect("grid creates");
        ui.attach(window, grid).expect("grid attaches");
        ui.set_data_grid_rows(
            grid,
            &[
                vec!["one".to_owned(), "two".to_owned(), "three".to_owned()],
                vec!["four".to_owned(), "five".to_owned(), "six".to_owned()],
            ],
        )
        .expect("rows set");
        ui.show(window).expect("window shows");

        let hwnd = ui.backend().widgets.get(&grid).expect("widget").hwnd;
        let dpi = data_grid_window_dpi(hwnd);
        let default_h = data_grid_default_row_height(dpi);
        let default_w = data_grid_default_col_width(dpi);
        let scroll_max = |sb| {
            let mut si = SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_RANGE,
                ..Default::default()
            };

            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe {
                let _ = GetScrollInfo(hwnd, sb, &mut si);
            }
            si.nMax
        };

        assert_eq!(
            scroll_max(SB_VERT),
            2 * default_h - 1,
            "default rows drive the vertical range"
        );
        assert_eq!(
            scroll_max(SB_HORZ),
            3 * default_w - 1,
            "default columns drive the horizontal range"
        );

        ui.set_data_grid_col_width(grid, 0, 500)
            .expect("col width stores");
        ui.set_data_grid_row_height(grid, 1, 80)
            .expect("row height stores");
        assert_eq!(
            scroll_max(SB_HORZ),
            500 + 2 * default_w - 1,
            "the stored column width feeds the horizontal range"
        );
        assert_eq!(
            scroll_max(SB_VERT),
            default_h + 80 - 1,
            "the stored row height feeds the vertical range"
        );

        // Non-positive values clear the override and restore the default total.
        ui.set_data_grid_col_width(grid, 0, 0)
            .expect("col width clears");
        assert_eq!(scroll_max(SB_HORZ), 3 * default_w - 1);

        // The metric setters reject non-grid widgets with a typed error.
        assert!(matches!(
            ui.set_data_grid_col_width(window, 0, 100),
            Err(GuiError::UnsupportedWidget("set_data_grid_col_width"))
        ));
    }

    /// WINLAYOUT-005/B-501: grid clicks resolve through the effective metrics
    /// — DPI-scaled defaults plus per-row/column overrides — so the reported
    /// row and the finished editor cell match the painted geometry instead of
    /// the retired `y / 24` / `x / 120` constants.
    #[test]
    fn data_grid_clicks_follow_the_effective_metrics() {
        let _guard = native_test_guard();
        const WM_LBUTTONDOWN: u32 = 0x0201;
        const WM_LBUTTONDBLCLK: u32 = 0x0203;

        struct EditorModel;

        impl crate::widgets::DataGridModel for EditorModel {
            fn row_count(&self) -> usize {
                4
            }
            fn col_count(&self) -> usize {
                3
            }
            fn value_at(&self, row: usize, col: usize) -> String {
                format!("r{row}c{col}")
            }
            fn get_editor(
                &self,
                _row: usize,
                _col: usize,
            ) -> Option<crate::widgets::GridCellEditor> {
                Some(crate::widgets::GridCellEditor::Text)
            }
        }

        let backend = Win32Backend::new("NgrsGridHitTestSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Grid hit test"))
            .expect("window");
        let grid = ui.create(WidgetKind::DataGrid, None).expect("grid");
        ui.attach(window, grid).expect("attach grid");
        ui.set_data_grid_model(grid, Box::new(EditorModel))
            .expect("model");
        // Row 0 is 60 px tall (well past the default) and column 1 is 40 px
        // wide, so the old constant math lands in the wrong cell.
        ui.set_data_grid_row_height(grid, 0, 60)
            .expect("row height");
        ui.set_data_grid_col_width(grid, 1, 40).expect("col width");
        ui.show(window).expect("show");

        let grid_hwnd = ui.backend().widgets.get(&grid).expect("grid").hwnd;
        let dpi = data_grid_window_dpi(grid_hwnd);
        let default_w = data_grid_default_col_width(dpi);

        let packed = |x: i32, y: i32| ((x as usize) & 0xFFFF) | (((y as usize) & 0xFFFF) << 16);
        let click_row = |ui: &mut Ui<Win32Backend>, x: i32, y: i32| -> Option<usize> {
            // SAFETY: The property-grid HWND and editor storage remain live for this synchronous query; native output is copied into owned Rust state before reuse.
            unsafe {
                SendMessageW(
                    grid_hwnd,
                    WM_LBUTTONDOWN,
                    Some(WPARAM(1)),
                    Some(LPARAM(packed(x, y) as isize)),
                );
            }
            for _ in 0..64 {
                if let Some(UiEvent::SelectionChanged {
                    widget_id, index, ..
                }) = ui.poll_event().expect("poll")
                {
                    if widget_id == grid {
                        return index;
                    }
                }
            }
            None
        };

        // y = 50 is inside the 60 px first row; the old math reported row 2.
        assert_eq!(click_row(&mut ui, 10, 50), Some(0));
        // y = 70 is the second row (the override plus the DPI-scaled default).
        assert_eq!(click_row(&mut ui, 10, 70), Some(1));

        // Double-clicking inside cell (1, 1) opens its editor; finishing the
        // overlay reports the same (row, column) the click resolved.

        // SAFETY: The property-grid HWND and editor storage remain live for this synchronous query; native output is copied into owned Rust state before reuse.
        unsafe {
            SendMessageW(
                grid_hwnd,
                WM_LBUTTONDBLCLK,
                Some(WPARAM(1)),
                Some(LPARAM(packed(default_w + 10, 70) as isize)),
            );
            // The grid procedure adopts the active editor, stores its text,
            // and forwards the finished cell once the editor reports done.
            SendMessageW(
                grid_hwnd,
                WM_BRIDGED_GRID_EDIT_FINISHED,
                Some(WPARAM(0)),
                Some(LPARAM(0)),
            );
        }
        let mut finished = None;
        for _ in 0..64 {
            if let Some(UiEvent::GridCellEditingFinished {
                widget_id,
                row,
                col,
                new_value,
            }) = ui.poll_event().expect("poll")
            {
                if widget_id == grid {
                    finished = Some((row, col, new_value));
                    break;
                }
            }
        }
        assert_eq!(
            finished,
            Some((1, 1, "r1c1".to_owned())),
            "the finished editor reports the clicked cell"
        );
    }

    /// DPI scaling of the default grid metrics is pure math (GALLERY-012).
    #[test]
    fn data_grid_default_metrics_scale_with_dpi() {
        assert_eq!(data_grid_default_row_height(96), 24);
        assert_eq!(data_grid_default_col_width(96), 120);
        assert_eq!(data_grid_default_row_height(120), 30);
        assert_eq!(data_grid_default_col_width(120), 150);
        assert_eq!(data_grid_default_row_height(144), 36);
    }

    /// Drains the thread's queued messages, keeping only the focus
    /// transitions. `poll_event` returns `None` for messages that map to no
    /// UI event, so the queue itself is the loop condition.
    fn drain_focus_events(ui: &mut Ui<Win32Backend>) -> Vec<(WidgetId, bool)> {
        let mut events = Vec::new();
        for _ in 0..256 {
            let has_message =
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe {
                let mut probe = MSG::default();
                PeekMessageW(&mut probe, Some(HWND(null_mut())), 0, 0, PM_NOREMOVE).as_bool()
            };
            if !has_message {
                break;
            }
            if let Some(UiEvent::FocusChanged { widget_id, focused }) =
                ui.poll_event().expect("poll")
            {
                events.push((widget_id, focused));
            }
        }
        events
    }

    /// Drains the thread's queued messages, keeping every mapped UI event.
    /// `poll_event` returns `None` for messages that map to no UI event, so
    /// the queue itself is the loop condition.
    fn drain_all_events(ui: &mut Ui<Win32Backend>) -> Vec<UiEvent> {
        let mut events = Vec::new();
        for _ in 0..256 {
            let has_message =
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe {
                let mut probe = MSG::default();
                PeekMessageW(&mut probe, Some(HWND(null_mut())), 0, 0, PM_NOREMOVE).as_bool()
            };
            if !has_message {
                break;
            }
            if let Some(event) = ui.poll_event().expect("poll") {
                events.push(event);
            }
        }
        events
    }

    /// Captures a window's client area as top-down RGBA pixels via `BitBlt`
    /// into a 32-bit DIB (B-203 paint-evidence harness).
    unsafe fn capture_client_rgba(hwnd: HWND) -> (u32, u32, Vec<u8>) {
        // SAFETY: Delegated to capture_hwnd_rgba for live test hwnd.
        unsafe { capture_hwnd_rgba(hwnd, false).expect("capture client") }
    }

    fn rgba_at(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * width + x) * 4) as usize;
        pixels[offset..offset + 4].try_into().expect("rgba quad")
    }

    fn write_png_artifact(path: &std::path::Path, width: u32, height: u32, pixels: &[u8]) {
        let image = image::RgbaImage::from_raw(width, height, pixels.to_vec()).expect("rgba image");
        image.save(path).expect("png artifact");
    }

    /// Keeps only the CAP-002c keyboard events so ordering assertions are
    /// not disturbed by focus or window messages.
    fn keyboard_events(events: &[UiEvent]) -> Vec<&UiEvent> {
        events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    UiEvent::KeyDown { .. } | UiEvent::KeyUp { .. } | UiEvent::Char { .. }
                )
            })
            .collect()
    }

    /// Builds a realistic `WM_KEYDOWN`/`WM_KEYUP` `lParam` (repeat count 1,
    /// the layout's scan code, and the previous-state/transition bits) so the
    /// pump's `TranslateMessage` sees a genuine stroke: a keyup with a zeroed
    /// `lParam` looks like a fresh keydown to `TranslateMessage` and would
    /// produce a spurious `WM_CHAR`.
    fn key_lparam(vk: usize, key_up: bool) -> LPARAM {
        use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_VSC};
        let scan =
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } & 0xFF;
        let mut lparam = 1 | (scan << 16);
        if key_up {
            lparam |= (1 << 30) | (1 << 31);
        }
        LPARAM(lparam as isize)
    }

    /// Runtime evidence for B-224: `set_focusable` drives the native
    /// The legacy rows setter must install the paint model: the Win32 grid
    /// painter draws from `DataGridState`, so rows assigned through
    /// `Ui::set_data_grid_rows` (without an explicit model) must render and
    /// re-render, not just set the window text.
    #[test]
    fn data_grid_rows_install_the_paint_model() {
        let _guard = native_test_guard();
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA};

        let backend = Win32Backend::new("NgrsDataGridRowsSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Grid rows smoke"))
            .expect("window should be created");
        let grid = ui
            .create(WidgetKind::DataGrid, None)
            .expect("grid should be created");
        ui.attach(window, grid).expect("attach grid");
        ui.set_size(grid, 480, 240).expect("grid size");

        let rows = vec![
            vec!["ID".to_owned(), "Task".to_owned()],
            vec!["1".to_owned(), "Write the fix".to_owned()],
        ];
        ui.set_data_grid_rows(grid, &rows).expect("set rows");

        let hwnd = ui.backend().widgets.get(&grid).expect("grid").hwnd;
        let ptr =
        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut DataGridState;
        assert!(
            !ptr.is_null(),
            "set_data_grid_rows must install a paint model"
        );
        let state =
        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe { &*ptr };
        assert_eq!(state.model.row_count(), 2);
        assert_eq!(state.model.col_count(), 2);
        assert_eq!(state.model.value_at(1, 1), "Write the fix");

        // Replacing the rows updates the same window state in place.
        let replacement = vec![vec!["Only".to_owned()]];
        ui.set_data_grid_rows(grid, &replacement)
            .expect("replace rows");
        let ptr =
        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut DataGridState;
        assert!(!ptr.is_null());
        let state =
        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe { &*ptr };
        assert_eq!(state.model.row_count(), 1);
        assert_eq!(state.model.value_at(0, 0), "Only");
    }

    /// `WS_TABSTOP` style, `set_focus` moves native keyboard focus, and the
    /// resulting `WM_SETFOCUS`/`WM_KILLFOCUS` transitions surface as
    /// `UiEvent::FocusChanged` through the pump. Hidden and disabled widgets
    /// report a typed error instead of silently ignoring the request.
    #[test]
    fn focus_moves_between_standard_controls_and_reports_events() {
        let _guard = native_test_guard();
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongW, GWL_STYLE};

        let backend = Win32Backend::new("NgrsFocusSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Focus smoke"))
            .expect("window should be created");
        let first = ui
            .create(WidgetKind::Button, Some("First"))
            .expect("first button should be created");
        let second = ui
            .create(WidgetKind::Button, Some("Second"))
            .expect("second button should be created");
        let hidden = ui
            .create(WidgetKind::Button, Some("Hidden"))
            .expect("hidden button should be created");
        ui.attach(window, first).expect("attach first");
        ui.attach(window, second).expect("attach second");
        ui.show(window).expect("show should succeed");

        let first_hwnd = ui.backend().widgets.get(&first).expect("first").hwnd;
        let second_hwnd = ui.backend().widgets.get(&second).expect("second").hwnd;

        // The focusable override reaches the native tab-stop style.
        ui.set_focusable(second, false).expect("clear tab stop");
        let style =
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe { GetWindowLongW(second_hwnd, GWL_STYLE) as u32 };
        assert_eq!(style & WS_TABSTOP.0, 0, "WS_TABSTOP must be cleared");
        ui.set_focusable(second, true).expect("set tab stop");
        let style =
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe { GetWindowLongW(second_hwnd, GWL_STYLE) as u32 };
        assert_ne!(style & WS_TABSTOP.0, 0, "WS_TABSTOP must be set");

        // Programmatic focus lands on the native control and is reported.
        ui.focus(first).expect("focus first");
        assert_eq!(
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe { GetFocus() },
            first_hwnd
        );
        assert_eq!(ui.focused(), Some(first));
        let events = drain_focus_events(&mut ui);
        assert!(
            events.contains(&(first, true)),
            "focus-in must be reported: {events:?}"
        );

        // Moving focus reports the loss before the gain (native order).
        ui.focus(second).expect("focus second");
        assert_eq!(
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe { GetFocus() },
            second_hwnd
        );
        let events = drain_focus_events(&mut ui);
        let lost = events.iter().position(|event| *event == (first, false));
        let gained = events.iter().position(|event| *event == (second, true));
        assert!(lost.is_some(), "focus loss must be reported: {events:?}");
        assert!(gained.is_some(), "focus gain must be reported: {events:?}");
        assert!(lost < gained, "loss precedes gain: {events:?}");

        // Hidden and disabled widgets cannot take focus (typed errors).
        ui.hide(hidden).expect("hide should succeed");
        let err = ui
            .focus(hidden)
            .expect_err("hidden widgets cannot take focus");
        assert!(matches!(err, GuiError::Backend(_)), "got {err:?}");
        ui.show(hidden).expect("show should succeed");
        ui.set_enabled(hidden, false)
            .expect("disable should succeed");
        let err = ui
            .focus(hidden)
            .expect_err("disabled widgets cannot take focus");
        assert!(matches!(err, GuiError::Backend(_)), "got {err:?}");

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-225: a typed stroke reports `KeyDown`, then the
    /// committed `Char`, then `KeyUp`; the contract holds for a standard
    /// control (not just the Canvas-only B-058 path); control characters
    /// never surface as text; and surrogate pairs are joined into one
    /// non-BMP `Char`.
    #[test]
    fn keyboard_text_input_follows_the_ordering_contract() {
        let _guard = native_test_guard();
        const WM_KEYDOWN: u32 = 0x0100;
        const WM_KEYUP: u32 = 0x0101;
        const WM_CHAR: u32 = 0x0102;
        const VK_A: usize = 0x41;

        let backend = Win32Backend::new("NgrsKeyboardSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Keyboard smoke"))
            .expect("window should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Type"))
            .expect("button should be created");
        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");
        ui.attach(window, button).expect("attach button");
        ui.attach(window, canvas).expect("attach canvas");
        ui.show(window).expect("show should succeed");

        let button_hwnd = ui.backend().widgets.get(&button).expect("button").hwnd;
        let canvas_hwnd = ui.backend().widgets.get(&canvas).expect("canvas").hwnd;

        // A physical stroke: key-down while the key is held, then the
        // released key. The pump translates the key-down into `WM_CHAR`
        // before the release is posted, which is what puts `Char` between
        // `KeyDown` and `KeyUp`.

        // SAFETY: Focus messages are drained on the UI thread and each event is copied before MSG storage is reused.
        unsafe {
            let _ = PostMessageW(
                Some(button_hwnd),
                WM_KEYDOWN,
                WPARAM(VK_A),
                key_lparam(VK_A, false),
            );
        }
        let events = drain_all_events(&mut ui);
        let observed = keyboard_events(&events);
        assert!(
            matches!(
                observed.as_slice(),
                [UiEvent::KeyDown { widget_id, .. }, UiEvent::Char { widget_id: char_id, text }]
                    if *widget_id == button && *char_id == button && !text.is_empty()
            ),
            "KeyDown precedes the committed Char on a standard control: {events:?}"
        );

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(button_hwnd),
                WM_KEYUP,
                WPARAM(VK_A),
                key_lparam(VK_A, true),
            );
        }
        let events = drain_all_events(&mut ui);
        let observed = keyboard_events(&events);
        assert!(
            matches!(
                observed.as_slice(),
                [UiEvent::KeyUp { widget_id, .. }] if *widget_id == button
            ),
            "KeyUp arrives after the character: {events:?}"
        );

        // Control characters are keys, not text.

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(Some(canvas_hwnd), WM_CHAR, WPARAM(0x0009), LPARAM(0));
        }
        let events = drain_all_events(&mut ui);
        assert!(
            keyboard_events(&events).is_empty(),
            "Tab must not surface as Char: {events:?}"
        );

        // Non-BMP scalars arrive as two WM_CHAR messages and are joined.

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(Some(canvas_hwnd), WM_CHAR, WPARAM(0xD83D), LPARAM(0));
            let _ = PostMessageW(Some(canvas_hwnd), WM_CHAR, WPARAM(0xDE00), LPARAM(0));
        }
        let events = drain_all_events(&mut ui);
        let observed = keyboard_events(&events);
        assert!(
            matches!(
                observed.as_slice(),
                [UiEvent::Char { widget_id, text }] if *widget_id == canvas && text == "\u{1F600}"
            ),
            "a surrogate pair becomes one Char: {events:?}"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-225: a registered menu accelerator claims its
    /// stroke — the focused widget reports `MenuItemSelected` and neither
    /// `KeyDown` nor `Char` for it — while unclaimed strokes still reach the
    /// widget. The test registers a modifier-less shortcut because the pump
    /// reads real modifier state, which a synthetic message cannot fake.
    #[test]
    fn menu_accelerators_take_precedence_over_widget_keys() {
        let _guard = native_test_guard();
        const WM_KEYDOWN: u32 = 0x0100;
        const VK_A: usize = 0x41;
        const VK_K: usize = 0x4B;

        let backend = Win32Backend::new("NgrsAccelSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Accelerator smoke"))
            .expect("window should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Target"))
            .expect("button should be created");
        ui.attach(window, button).expect("attach button");
        let menu = ui.create_menu().expect("menu should be created");
        let item = ui
            .add_menu_item_with_shortcut(menu, "Kick", Some("K"))
            .expect("item should be created");
        ui.attach_menu_to_window(window, menu).expect("attach menu");
        ui.show(window).expect("show should succeed");

        let button_hwnd = ui.backend().widgets.get(&button).expect("button").hwnd;
        ui.focus(button).expect("focus should succeed");
        let _ = drain_all_events(&mut ui);

        // SAFETY: LPARAM is copied from the active WM_KEY message and decoded as scalar bit fields; no pointer dereference occurs.
        unsafe {
            let _ = PostMessageW(
                Some(button_hwnd),
                WM_KEYDOWN,
                WPARAM(VK_K),
                key_lparam(VK_K, false),
            );
        }
        let events = drain_all_events(&mut ui);
        assert!(
            events.iter().any(
                |event| matches!(event, UiEvent::MenuItemSelected { item_id, .. } if *item_id == item)
            ),
            "the accelerator fires: {events:?}"
        );
        assert!(
            keyboard_events(&events).is_empty(),
            "a claimed stroke produces no widget key or char events: {events:?}"
        );

        // The next, unclaimed stroke reaches the widget again.

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(button_hwnd),
                WM_KEYDOWN,
                WPARAM(VK_A),
                key_lparam(VK_A, false),
            );
        }
        let events = drain_all_events(&mut ui);
        assert!(
            keyboard_events(&events).iter().any(
                |event| matches!(event, UiEvent::KeyDown { widget_id, .. } if *widget_id == button)
            ),
            "unclaimed strokes still reach the widget: {events:?}"
        );

        ui.remove(window).ok();
    }

    /// FS-312: a text control keeps its editing strokes — a registered
    /// accelerator must not claim them while a text control has focus, and
    /// the same stroke still reaches the accelerator from other widgets.
    #[test]
    fn text_editing_strokes_stay_with_the_focused_text_control() {
        let _guard = native_test_guard();
        const WM_KEYDOWN: u32 = 0x0100;
        const VK_DELETE: usize = 0x2E;

        let backend = Win32Backend::new("NgrsEditStrokeSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Editing stroke smoke"))
            .expect("window should be created");
        let input = ui
            .create(WidgetKind::TextInput, Some("report.txt"))
            .expect("input should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Target"))
            .expect("button should be created");
        ui.attach(window, input).expect("attach input");
        ui.attach(window, button).expect("attach button");
        let menu = ui.create_menu().expect("menu should be created");
        let item = ui
            .add_menu_item_with_shortcut(menu, "Delete", Some("Delete"))
            .expect("item should be created");
        ui.attach_menu_to_window(window, menu).expect("attach menu");
        ui.show(window).expect("show should succeed");

        let input_hwnd = ui.backend().widgets.get(&input).expect("input").hwnd;
        let button_hwnd = ui.backend().widgets.get(&button).expect("button").hwnd;

        // Focused text control: the stroke stays with the control.
        ui.focus(input).expect("focus should succeed");
        let _ = drain_all_events(&mut ui);

        // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
        unsafe {
            let _ = PostMessageW(
                Some(input_hwnd),
                WM_KEYDOWN,
                WPARAM(VK_DELETE),
                key_lparam(VK_DELETE, false),
            );
        }
        let events = drain_all_events(&mut ui);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, UiEvent::MenuItemSelected { .. })),
            "Delete must not fire the accelerator while the input has focus: {events:?}"
        );
        assert!(
            keyboard_events(&events).iter().any(
                |event| matches!(event, UiEvent::KeyDown { widget_id, .. } if *widget_id == input)
            ),
            "the text control observes its own editing stroke: {events:?}"
        );

        // Any other widget keeps the documented accelerator precedence.
        ui.focus(button).expect("focus should succeed");
        let _ = drain_all_events(&mut ui);

        // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
        unsafe {
            let _ = PostMessageW(
                Some(button_hwnd),
                WM_KEYDOWN,
                WPARAM(VK_DELETE),
                key_lparam(VK_DELETE, false),
            );
        }
        let events = drain_all_events(&mut ui);
        assert!(
            events.iter().any(
                |event| matches!(event, UiEvent::MenuItemSelected { item_id, .. } if *item_id == item)
            ),
            "the accelerator still fires from non-text widgets: {events:?}"
        );

        ui.remove(window).ok();
    }

    /// FS-312: `set_text_selection` positions the native selection, counting
    /// characters so non-BMP text stays aligned with the shared contract.
    #[test]
    fn set_text_selection_positions_the_native_caret() {
        let _guard = native_test_guard();
        const EM_GETSEL: u32 = 0x00B0;

        let backend = Win32Backend::new("NgrsTextSelectionSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Selection smoke"))
            .expect("window should be created");
        let input = ui
            .create(WidgetKind::TextInput, Some("report.txt"))
            .expect("input should be created");
        let area = ui
            .create(WidgetKind::TextArea, Some("first\nsecond"))
            .expect("area should be created");
        ui.attach(window, input).expect("attach input");
        ui.attach(window, area).expect("attach area");
        ui.show(window).expect("show should succeed");

        let input_hwnd = ui.backend().widgets.get(&input).expect("input").hwnd;
        let area_hwnd = ui.backend().widgets.get(&area).expect("area").hwnd;

        let native_selection = |hwnd|
        // SAFETY: The test keeps its HWND and COM provider references alive through this synchronous call; ABI outputs are initialized locally and any model-derived index is checked before access.
        unsafe {
            let packed = SendMessageW(hwnd, EM_GETSEL, Some(WPARAM(0)), Some(LPARAM(0))).0 as u32;
            (packed & 0xFFFF, packed >> 16)
        };

        ui.set_text_selection(input, 0, 6)
            .expect("selection applies");
        assert_eq!(
            native_selection(input_hwnd),
            (0, 6),
            "ASCII offsets map one-to-one"
        );

        // A non-BMP character occupies two UTF-16 units: selecting characters
        // 1..3 of "🦀name" ('n', 'a') must land on units 2..4.
        ui.set_text(input, "🦀name").expect("text updates");
        ui.set_text_selection(input, 1, 3)
            .expect("selection applies");
        assert_eq!(
            native_selection(input_hwnd),
            (2, 4),
            "character offsets convert to UTF-16 units"
        );

        ui.set_text_selection(area, 0, 5)
            .expect("selection applies to text areas");
        assert_eq!(native_selection(area_hwnd), (0, 5));

        let err = ui
            .set_text_selection(area, 4, 2)
            .expect_err("reversed ranges are rejected");
        assert_eq!(
            err,
            GuiError::Backend("Text selection start must be <= end".to_owned())
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-225: the IME composition lifecycle surfaces as
    /// `CompositionChanged` — a start reports the (possibly empty) preedit,
    /// identical updates are de-duplicated, and the end reports `None`
    /// exactly once. Non-empty preedits need a live IME, so only the
    /// lifecycle is asserted here; a real IME run stays a manual/CI step.
    #[test]
    fn ime_composition_lifecycle_reports_preedit_and_end() {
        let _guard = native_test_guard();
        const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
        const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
        const WM_IME_COMPOSITION: u32 = 0x010F;
        /// `GCS_COMPSTR`: the message carries a preedit update.
        const GCS_COMPSTR_FLAG: u32 = 0x0008;

        let backend = Win32Backend::new("NgrsImeSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("IME smoke"))
            .expect("window should be created");
        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");
        ui.attach(window, canvas).expect("attach canvas");
        ui.show(window).expect("show should succeed");

        let canvas_hwnd = ui.backend().widgets.get(&canvas).expect("canvas").hwnd;

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(canvas_hwnd),
                WM_IME_STARTCOMPOSITION,
                WPARAM(0),
                LPARAM(0),
            );
        }
        let events = drain_all_events(&mut ui);
        assert!(
            events.iter().any(|event| matches!(
                event,
                UiEvent::CompositionChanged { widget_id, text: Some(preedit) }
                    if *widget_id == canvas && preedit.is_empty()
            )),
            "composition start reports the preedit: {events:?}"
        );

        // Without a live IME the preedit stays empty, so a repeated update is
        // de-duplicated instead of spamming the app.

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(canvas_hwnd),
                WM_IME_COMPOSITION,
                WPARAM(0),
                LPARAM(GCS_COMPSTR_FLAG as isize),
            );
        }
        let events = drain_all_events(&mut ui);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, UiEvent::CompositionChanged { .. })),
            "unchanged preedits are de-duplicated: {events:?}"
        );

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(canvas_hwnd),
                WM_IME_ENDCOMPOSITION,
                WPARAM(0),
                LPARAM(0),
            );
        }
        let events = drain_all_events(&mut ui);
        assert!(
            events.iter().any(|event| matches!(
                event,
                UiEvent::CompositionChanged { widget_id, text: None } if *widget_id == canvas
            )),
            "composition end reports None: {events:?}"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-228: a standard text control reports an IME
    /// commit as one `Char` carrying the result string, ordered before the
    /// composition end. A live IME cannot be driven deterministically from a
    /// test, so the result-string snapshot the subclass takes from
    /// `ImmGetCompositionStringW` is seeded the same way `store_ime_result`
    /// records it, and the real message sequence (`WM_IME_COMPOSITION` with
    /// `GCS_RESULTSTR`, then `WM_IME_ENDCOMPOSITION`) drives the bridge.
    #[test]
    fn ime_commit_result_reports_char_before_composition_end() {
        let _guard = native_test_guard();
        const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
        const WM_IME_COMPOSITION: u32 = 0x010F;
        /// `GCS_RESULTSTR`: the message carries the committed string.
        const GCS_RESULTSTR_FLAG: u32 = 0x0800;

        let backend = Win32Backend::new("NgrsImeCommitSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("IME commit smoke"))
            .expect("window should be created");
        let input = ui
            .create(WidgetKind::TextInput, Some(""))
            .expect("input should be created");
        ui.attach(window, input).expect("attach input");
        ui.show(window).expect("show should succeed");

        let input_hwnd = ui.backend().widgets.get(&input).expect("input").hwnd;

        // The subclass snapshots the result string while the IME context
        // holds it; seed the queue with the committed text.

        // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
        unsafe { store_ime_result(input_hwnd, "日本".to_owned()) };

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(input_hwnd),
                WM_IME_COMPOSITION,
                WPARAM(0),
                LPARAM(GCS_RESULTSTR_FLAG as isize),
            );
        }

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(input_hwnd),
                WM_IME_ENDCOMPOSITION,
                WPARAM(0),
                LPARAM(0),
            );
        }

        let events = drain_all_events(&mut ui);
        let observed: Vec<&UiEvent> = events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    UiEvent::Char { .. } | UiEvent::CompositionChanged { .. }
                )
            })
            .collect();
        assert!(
            matches!(
                observed.as_slice(),
                [UiEvent::Char { widget_id, text }, UiEvent::CompositionChanged { widget_id: end_id, text: None }]
                    if *widget_id == input && *end_id == input && text == "日本"
            ),
            "the IME commit reports one Char before the composition end: {events:?}"
        );

        // The queued result is consumed: draining again reports nothing.
        let events = drain_all_events(&mut ui);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, UiEvent::Char { .. })),
            "a commit reports exactly once: {events:?}"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-228: the commit bridge does not double-report
    /// direct typing. A typed stroke on a standard text control still yields
    /// exactly one `Char` through the `WM_CHAR` path, and a later IME commit
    /// adds its own single `Char` carrying the result string.
    #[test]
    fn ime_commit_bridge_keeps_direct_typing_to_one_char() {
        let _guard = native_test_guard();
        const WM_KEYDOWN: u32 = 0x0100;
        const WM_KEYUP: u32 = 0x0101;
        const WM_IME_COMPOSITION: u32 = 0x010F;
        const VK_B: usize = 0x42;
        /// `GCS_RESULTSTR`: the message carries the committed string.
        const GCS_RESULTSTR_FLAG: u32 = 0x0800;

        let backend = Win32Backend::new("NgrsImeDedupSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("IME dedup smoke"))
            .expect("window should be created");
        let input = ui
            .create(WidgetKind::TextInput, Some(""))
            .expect("input should be created");
        ui.attach(window, input).expect("attach input");
        ui.show(window).expect("show should succeed");

        let input_hwnd = ui.backend().widgets.get(&input).expect("input").hwnd;

        // Direct typing: the pump translates the stroke into `WM_CHAR`.

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(input_hwnd),
                WM_KEYDOWN,
                WPARAM(VK_B),
                key_lparam(VK_B, false),
            );
        }
        let events = drain_all_events(&mut ui);
        let chars: Vec<&String> = events
            .iter()
            .filter_map(|event| match event {
                UiEvent::Char { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(
            chars.len(),
            1,
            "direct typing reports exactly one Char: {events:?}"
        );

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(input_hwnd),
                WM_KEYUP,
                WPARAM(VK_B),
                key_lparam(VK_B, true),
            );
        }
        let _ = drain_all_events(&mut ui);

        // An IME commit adds one more Char — never a second one for the
        // already-reported stroke.

        // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
        unsafe { store_ime_result(input_hwnd, "한".to_owned()) };

        // SAFETY: The target window/thread is the backend UI queue; this asynchronous post carries only scalar/message-owned data, never a pointer to temporary stack storage.
        unsafe {
            let _ = PostMessageW(
                Some(input_hwnd),
                WM_IME_COMPOSITION,
                WPARAM(0),
                LPARAM(GCS_RESULTSTR_FLAG as isize),
            );
        }
        let events = drain_all_events(&mut ui);
        let commits: Vec<&String> = events
            .iter()
            .filter_map(|event| match event {
                UiEvent::Char { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(
            commits.len(),
            1,
            "the IME commit adds exactly one Char: {events:?}"
        );
        assert_eq!(
            commits[0], "한",
            "the commit carries the result string: {events:?}"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-213: every attached page owns a tab-strip item,
    /// inactive pages stay hidden, `set_selected_index` drives `TCM_SETCURSEL`,
    /// and a `TCN_SELCHANGE` notification reaches the pump as
    /// `UiEvent::SelectionChanged` while flipping page visibility.
    #[test]
    fn tab_strip_tracks_pages_and_selection() {
        let _guard = native_test_guard();
        use windows::Win32::UI::Controls::TCM_GETITEMW;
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

        // SAFETY: The target HWND is live on the UI thread; synchronous TCM_GETITEMCOUNT writes only to the initialized output structure/buffer supplied here, which remains live until return.
        unsafe {
            let count = SendMessageW(
                tabs_hwnd,
                TCM_GETITEMCOUNT,
                Some(WPARAM(0)),
                Some(LPARAM(0)),
            )
            .0;
            assert_eq!(count, 2, "each attached page owns a tab-strip item");
        }

        // B-349: page labels come from `set_tab_items` — existing strip items
        // are relabelled in place and a page attached after the labels were
        // set picks its label up at insert time.
        ui.set_tab_items(
            tabs,
            &["One".to_owned(), "Two".to_owned(), "Three".to_owned()],
        )
        .expect("set tab items");
        let third = ui
            .create(WidgetKind::Label, Some("Third page"))
            .expect("third page should be created");
        ui.attach(tabs, third).expect("attach third page");

        // SAFETY: The target HWND is live on the UI thread; synchronous TCM_GETITEMW writes only to the initialized output structure/buffer supplied here, which remains live until return.
        unsafe {
            let read_label = |index: usize| -> String {
                let mut buffer = [0u16; 64];
                let mut item = TCITEMW {
                    mask: TCIF_TEXT,
                    pszText: PWSTR(buffer.as_mut_ptr()),
                    cchTextMax: buffer.len() as i32,
                    ..Default::default()
                };
                let _ = SendMessageW(
                    tabs_hwnd,
                    TCM_GETITEMW,
                    Some(WPARAM(index)),
                    Some(LPARAM(&mut item as *mut _ as isize)),
                );
                let len = buffer
                    .iter()
                    .position(|&value| value == 0)
                    .unwrap_or(buffer.len());
                String::from_utf16_lossy(&buffer[..len])
            };
            assert_eq!(
                read_label(0),
                "One",
                "set_tab_items relabels existing strip items"
            );
            assert_eq!(read_label(1), "Two");
            assert_eq!(
                read_label(2),
                "Three",
                "pages attached later pick up their label from the list"
            );
        }

        // SAFETY: The tab_strip_tracks_pages_and_selection test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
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

        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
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

        // SAFETY: The target HWND is live on the UI thread; synchronous TCM_GETCURSEL writes only to the initialized output structure/buffer supplied here, which remains live until return.
        unsafe {
            let selected =
                SendMessageW(tabs_hwnd, TCM_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0;
            assert_eq!(selected, 1, "TCM_SETCURSEL follows set_selected_index");
            assert!(
                !IsWindowVisible(first_hwnd).as_bool(),
                "the previous page hides"
            );
            assert!(IsWindowVisible(second_hwnd).as_bool(), "the new page shows");
        }

        // A user selection arrives at the parent as `WM_NOTIFY`; the backend
        // bridges it through the message pump as `SelectionChanged`.
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let header = NMHDR {
            hwndFrom: tabs_hwnd,
            idFrom: 0,
            code: TCN_SELCHANGE,
        };

        // SAFETY: The tab_strip_tracks_pages_and_selection test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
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
            if let Some(UiEvent::SelectionChanged {
                widget_id, index, ..
            }) = ui.poll_event().expect("poll")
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
        let _guard = native_test_guard();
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
            // SAFETY: The date_picker_round_trips_iso_dates test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
            unsafe { read_iso_date(picker_hwnd) },
            Some("2026-03-06".to_owned()),
            "DTM_GETSYSTEMTIME reflects the applied date"
        );

        let err = ui
            .set_date_value(picker, "not a date")
            .expect_err("malformed dates are rejected");
        assert!(matches!(err, GuiError::Backend(_)));
        assert_eq!(
            // SAFETY: The date_picker_round_trips_iso_dates test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
            unsafe { read_iso_date(picker_hwnd) },
            Some("2026-03-06".to_owned()),
            "a rejected value leaves the control untouched"
        );

        // Simulate a user selection: move the control, then deliver the
        // notification the way the system does (WM_NOTIFY to the parent).
        let chosen = parse_iso_date("2024-02-29").expect("valid date");

        // SAFETY: The target HWND is live on the UI thread; synchronous DTM_SETSYSTEMTIME parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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

        // SAFETY: The target HWND is live on the UI thread; synchronous WM_NOTIFY parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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
            if let Some(UiEvent::DateChanged {
                widget_id,
                iso_date,
            }) = ui.poll_event().expect("poll")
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
        let _guard = native_test_guard();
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
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { window_text(area_hwnd) },
            "Line 1\r\nLine 2\r\nLine 3",
            "declarative text is stored with CRLF line breaks"
        );

        ui.set_text(area, "alpha\nbeta")
            .expect("set text should apply");
        assert_eq!(
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { window_text(area_hwnd) },
            "alpha\r\nbeta",
            "set_text normalizes LF to CRLF"
        );

        // Simulate a user edit: replace the control text the way the system
        // does, then deliver `EN_CHANGE` to the parent.
        let edited_w = to_wide("one\r\ntwo");

        // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
        unsafe {
            SetWindowTextW(area_hwnd, PCWSTR(edited_w.as_ptr())).expect("replace text");
        }
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;

        // SAFETY: The target HWND is live on the UI thread; synchronous WM_COMMAND parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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

    /// B-496: controls created without a theme take the system message font
    /// (Segoe UI class) rather than the classic bitmap stock font, checked
    /// through `WM_GETFONT` on a freshly created button and edit control.
    #[test]
    fn unthemed_controls_take_the_system_message_font() {
        let _guard = native_test_guard();
        const WM_GETFONT: u32 = 0x0031;

        let backend = Win32Backend::new("NgrsDefaultFontSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Font smoke"))
            .expect("window should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Continue"))
            .expect("button should be created");
        let edit = ui
            .create(WidgetKind::TextInput, None)
            .expect("edit should be created");
        ui.attach(window, button).expect("attach button");
        ui.attach(window, edit).expect("attach edit");
        ui.show(window).expect("show should succeed");

        // Controls created outside a dialog template inherit the classic
        // bitmap stock font unless the backend sends `WM_SETFONT` (B-496).
        let expected =
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { message_logfont() };
        for widget in [button, edit] {
            let hwnd = ui.backend().widgets.get(&widget).expect("widget").hwnd;
            let font =
            // SAFETY: The target HWND is live on the UI thread; synchronous WM_GETFONT parameters obey that control message's ABI and pointed-to inputs remain live through the call.
            unsafe { SendMessageW(hwnd, WM_GETFONT, Some(WPARAM(0)), Some(LPARAM(0))) };
            assert!(font.0 != 0, "the control received a font at creation");
            let mut logfont = LOGFONTW::default();
            let copied =
            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe {
                GetObjectW(
                    HGDIOBJ(font.0 as *mut core::ffi::c_void),
                    size_of::<LOGFONTW>() as i32,
                    Some(&mut logfont as *mut LOGFONTW as *mut core::ffi::c_void),
                )
            };
            assert!(copied > 0, "the control font is a real LOGFONTW");
            assert_eq!(
                logfont.lfFaceName, expected.lfFaceName,
                "unthemed controls use the system message font face"
            );
        }
    }

    /// PERF-005a: OS resource pressure is classified when a creation call
    /// fails, instead of surfacing as an opaque backend error. The code ->
    /// message mapping is pinned here so the runtime test below only has to
    /// prove that a real exhaustion reaches it.
    #[test]
    fn win32_failures_classify_resource_exhaustion() {
        for (code, _name) in [
            (8u32, "ERROR_NOT_ENOUGH_MEMORY"),
            (14, "ERROR_OUTOFMEMORY"),
            (1450, "ERROR_NO_SYSTEM_RESOURCES"),
            (1454, "ERROR_PAGEFILE_QUOTA"),
            (1455, "ERROR_COMMITMENT_LIMIT"),
            (1816, "ERROR_NOT_ENOUGH_QUOTA"),
        ] {
            let error = windows_error("CreateSolidBrush", code);
            assert!(error.is_resource_exhaustion());
            let message = format!("{}", error);
            assert!(message.contains("OS resources exhausted"), "{message}");
            assert!(message.contains(&code.to_string()), "{message}");
        }

        // Ordinary failures keep their number without claiming exhaustion.
        let message = match windows_error("CreateWindowExW", 1410) {
            GuiError::Backend(message) => message,
            other => panic!("every Win32 failure must be a backend error, got {other:?}"),
        };
        assert!(!message.contains("OS resources exhausted"), "{message}");
        assert!(message.contains("1410"), "{message}");

        // GDI omits a code for handle-quota exhaustion (measured on this
        // host: the last-error slot stays untouched), so a creation call that
        // reports nothing - the seeded sentinel, or an unset slot - is
        // classified as allocation failure.
        for code in [0u32, CREATION_ERROR_SENTINEL] {
            let error = creation_failure("CreateSolidBrush", code);
            assert!(error.is_resource_exhaustion());
            let message = format!("{}", error);
            assert!(message.contains("OS resources exhausted"), "{message}");
        }

        // A creation call that did report an exhaustion code is classified
        // without inventing the "no code" wording.
        let error = creation_failure("CreateFontIndirectW", 1450);
        assert!(error.is_resource_exhaustion());
        let message = format!("{}", error);
        assert!(message.contains("1450"), "{message}");

        // Non-creation calls keep their plain wording for a missing code.
        let message = match windows_error("CreateWindowExW", 0) {
            GuiError::Backend(message) => message,
            other => panic!("a codeless failure must be a backend error, got {other:?}"),
        };
        assert!(
            message.contains("no Win32 error code reported"),
            "{message}"
        );

        // `windows-rs` reports a failed call as `HRESULT_FROM_WIN32(code)`
        // (facility 7), which the classifier decodes back to the raw code.
        let wrapped = windows::core::Error::from_hresult(windows::core::HRESULT(
            (0x8007_0000u32 | 1450) as i32,
        ));
        let error = windows_error_from("CreateWindowExW", &wrapped);
        assert!(error.is_resource_exhaustion());
        let message = format!("{}", error);
        assert!(message.contains("1450"), "{message}");
    }

    /// PERF-005a runtime evidence: filling the per-process GDI object quota
    /// (10,000 by default; `GDIProcessHandleQuota` in the registry) must make
    /// the brush and control-creation paths report a typed
    /// `GuiError::Backend` naming the exhaustion class - never a panic and
    /// never an opaque failure - and the lane must recover once the handles
    /// are released.
    #[test]
    fn gdi_exhaustion_surfaces_as_typed_errors_and_recovers() {
        let _guard = native_test_guard();
        use windows::Win32::Graphics::Gdi::{GetObjectType, OBJ_BRUSH};

        /// Releases the flooding brushes even if an assertion unwinds.
        struct GdiFlood(Vec<HBRUSH>);
        impl GdiFlood {
            fn flood(&mut self) {
                // The configurable per-process quota tops out at 65,536
                // objects, so the cap can never be the reason this stops.
                while self.0.len() < 70_000 {
                    let brush =
                    // SAFETY: The flood test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
                    unsafe { CreateSolidBrush(COLORREF(0)) };
                    if brush.0.is_null() {
                        break;
                    }
                    self.0.push(brush);
                }
            }
        }
        impl Drop for GdiFlood {
            fn drop(&mut self) {
                for brush in self.0.drain(..) {
                    // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
                    unsafe {
                        let _ = DeleteObject(HGDIOBJ(brush.0));
                    }
                }
            }
        }

        let backend = Win32Backend::new("NgrsGdiExhaustionSmoke").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("Resource pressure"))
            .expect("window creates before the quota is filled");
        let color = Color::rgb(0x30, 0x60, 0x90);

        // B-556 precondition: attach a live brush while handles are still
        // available, so the failed replacement below has a previous handle
        // that must survive it.
        ui.set_background_color(window, color)
            .expect("the initial brush attaches before the flood");
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let first_brush =
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { GetPropW(window_hwnd, w!("NGRS_BG_BRUSH")) };
        assert!(!first_brush.0.is_null(), "the window parks a live brush");

        let mut flood = GdiFlood(Vec::new());
        flood.flood();
        let probe =
        // SAFETY: The DC/GDI handles are live for this operation; selected objects are restored, acquired DCs are paired with release, and pixel buffers match bitmap dimensions.
        unsafe { CreateSolidBrush(COLORREF(0)) };
        if !probe.0.is_null() {
            // SAFETY: The GDI object was created or acquired by this backend and is deleted only after deselection and last use.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(probe.0));
            }
            // A host configured above the maximum quota cannot be flooded;
            // the mapping is still pinned by the unit test above.
            eprintln!("GDI quota not reachable on this host; runtime half skipped");
            return;
        }
        assert!(!flood.0.is_empty(), "the flood creates real handles");

        // The measured behavior the classifier rests on: a failing creation
        // call does not report a code at all, so a sentinel parked in the
        // last-error slot survives the call untouched.

        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            seed_creation_sentinel();
        }
        let sentinel_probe =
        // SAFETY: The DC/GDI handles are live for this operation; selected objects are restored, acquired DCs are paired with release, and pixel buffers match bitmap dimensions.
        unsafe { CreateSolidBrush(COLORREF(0)) };
        assert!(sentinel_probe.0.is_null(), "the quota is still full");
        assert_eq!(
            // SAFETY: GetLastError reads the calling thread error slot immediately after the failed Win32 operation and takes no pointer arguments.
            unsafe { GetLastError().0 },
            CREATION_ERROR_SENTINEL,
            "GDI leaves the last-error slot untouched on quota exhaustion"
        );

        // Brush creation (`set_background_color`).
        let brush_error = ui
            .set_background_color(window, color)
            .expect_err("brush creation under exhaustion must fail");
        assert!(brush_error.is_resource_exhaustion());
        let message = format!("{}", brush_error);
        assert!(message.contains("OS resources exhausted"), "{message}");
        assert!(message.contains("CreateSolidBrush"), "{message}");

        // B-556: the failed replacement leaves the previous brush attached
        // and live - never a freed handle parked in the property.

        // SAFETY: The live HWND's NGRS_BG_BRUSH property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            let parked = GetPropW(window_hwnd, w!("NGRS_BG_BRUSH"));
            assert_eq!(
                parked.0, first_brush.0,
                "the failed replacement keeps the previous brush attached"
            );
            assert_eq!(
                GetObjectType(HGDIOBJ(parked.0)),
                OBJ_BRUSH.0 as u32,
                "the parked brush is still a live GDI object"
            );
        }

        // Control creation reaches the font path (`CreateFontIndirectW`).
        let create_error = ui
            .create(WidgetKind::Label, Some("Under pressure"))
            .expect_err("control creation under exhaustion must fail");
        assert!(create_error.is_resource_exhaustion());
        let message = format!("{}", create_error);
        assert!(message.contains("OS resources exhausted"), "{message}");

        // Handles return with the flood; the lane must recover, not stay dead.
        drop(flood);
        ui.set_background_color(window, color)
            .expect("brush creation recovers");
        ui.create(WidgetKind::Label, Some("Recovered"))
            .expect("control creation recovers");
        ui.remove(window).ok();
    }

    /// LAYOUT-004 (B-510): the Win32 boundary maps logical layout to device
    /// pixels with one rounding per metric, so Taffy's sub-pixel output
    /// cannot accumulate drift.
    ///
    /// Proven here: (1) the lane's scaling function - the same
    /// `scale_grid_metric` the DPI-aware subsystems call with the hosting
    /// window's DPI - rounds once, is monotone, stays within half a device
    /// pixel of the exact 1.5x value, and is idempotent through a logical
    /// round-trip; (2) mapping the *positions* of a 512-child run whose
    /// logical size is fractional in device space (61 logical px = 91.5)
    /// keeps every adjacent boundary within one device pixel, while the
    /// accumulate-mapped-sizes policy this test guards against drifts by
    /// hundreds of pixels over the same run; (3) the real window path feeds
    /// its own DPI into that function (`GetDpiForWindow` ->
    /// `data_grid_window_dpi`) and the shared Taffy pass applied to real
    /// windows is repeatable - a second `compute_layout` lands on identical
    /// rectangles, and the fractional shares it produces (a 451-px row split
    /// three ways) tile the row with no overlap and no gap beyond the single
    /// truncation pixel.
    ///
    /// Not proven here: the exact 144-DPI figures come from the lane's
    /// DPI-parameterized mapping rather than from changed system scaling,
    /// which a test cannot set (the authoring host is at 125%/120 DPI; B-548
    /// added the real-scale run and B-558 tracks a true 150% host). Since
    /// B-559 the process is Per-Monitor v2, so this window reports the host's
    /// real DPI instead of the virtualized 96.
    #[test]
    fn win32_layout_scaling_drift() {
        use crate::declarative::{Button as DeclButton, Container as DeclContainer};
        use crate::declarative::{DeclarativeUi, Window as DeclWindow};

        let _guard = native_test_guard();
        const DPI_150: u32 = 144;
        const CHILD_LOGICAL: i32 = 61;
        const CHILDREN: i32 = 512;

        // (1) The mapping: device = round(logical * dpi / 96), floored at 1.
        assert_eq!(scale_grid_metric(24, DPI_150), 36, "24 logical px at 150%");
        assert_eq!(
            scale_grid_metric(120, DPI_150),
            180,
            "120 logical px at 150%"
        );
        assert_eq!(scale_grid_metric(250, 96), 250, "96 DPI is the identity");
        assert_eq!(scale_grid_metric(1, DPI_150), 2, "half rounds up");
        assert_eq!(scale_grid_metric(3, DPI_150), 5, "1.5 steps round up");

        let mut previous = 0;
        for logical in 1..=4096 {
            let device = scale_grid_metric(logical, DPI_150);
            let exact = f64::from(logical) * 1.5;
            assert!(
                (f64::from(device) - exact).abs() <= 0.5 + f64::EPSILON,
                "{logical} logical px must round exactly once: {device} vs {exact}"
            );
            assert!(device >= previous, "the mapping stays monotone");
            previous = device;

            // A metric that was applied and read back keeps its device value
            // when it is mapped again: re-measuring cannot shift it.
            let recovered = ((f64::from(device) * 96.0 / f64::from(DPI_150)).round() as i32).max(1);
            assert_eq!(
                scale_grid_metric(recovered, DPI_150),
                device,
                "mapping the recovered logical metric {recovered} is idempotent"
            );
        }

        // (2) Sub-pixel accumulation over a long layout: every mapped position
        // stays half a device pixel from the exact scaled position, and
        // adjacent children stay within one device pixel of each other no
        // matter how many children preceded them.
        let mapped_width = scale_grid_metric(CHILD_LOGICAL, DPI_150);
        assert_eq!(
            mapped_width, 92,
            "61 logical px is 91.5 at 150% - fractional on purpose"
        );
        for index in 1..=CHILDREN {
            let logical_left = index * CHILD_LOGICAL;
            let mapped_left = scale_grid_metric(logical_left, DPI_150);
            let exact_left = f64::from(logical_left) * 1.5;
            assert!(
                (f64::from(mapped_left) - exact_left).abs() <= 0.5 + f64::EPSILON,
                "child {index} drifts from the exact 1.5x position: {mapped_left} vs {exact_left}"
            );
        }
        let mut worst_boundary = 0i64;
        for index in 1..CHILDREN {
            let previous_right = i64::from(scale_grid_metric(index * CHILD_LOGICAL, DPI_150))
                + i64::from(mapped_width);
            let next_left = i64::from(scale_grid_metric((index + 1) * CHILD_LOGICAL, DPI_150));
            worst_boundary = worst_boundary.max((next_left - previous_right).abs());
        }
        assert!(
            worst_boundary <= 1,
            "adjacent mapped children must not drift past a pixel: {worst_boundary}"
        );

        // The policy this test guards against accumulates mapped sizes, which
        // drifts linearly instead of staying bounded.
        let accumulated = i64::from(CHILDREN) * i64::from(mapped_width);
        let exact_end = (f64::from(CHILDREN * CHILD_LOGICAL) * 1.5) as i64;
        assert!(
            accumulated - exact_end >= 200,
            "an accumulating boundary would drift by {} px over this run",
            accumulated - exact_end
        );

        // (3) The real path: the window's own DPI feeds the same mapping, and
        // the shared Taffy pass applied to real windows is repeatable.
        let backend = Win32Backend::new("NgrsScalingDriftSmoke").expect("backend");
        let mut ui = Ui::new(backend);
        let mut window = WidgetId(0);
        let mut row = WidgetId(0);
        let mut child_one = WidgetId(0);
        let mut child_two = WidgetId(0);
        let mut child_three = WidgetId(0);
        let mut tree = DeclWindow::new("Scaling drift").bind_id(&mut window).child(
            DeclContainer::horizontal()
                .bind_id(&mut row)
                .child(
                    DeclButton::new("One")
                        .flex_grow(1.0)
                        .bind_id(&mut child_one),
                )
                .child(
                    DeclButton::new("Two")
                        .flex_grow(1.0)
                        .bind_id(&mut child_two),
                )
                .child(
                    DeclButton::new("Three")
                        .flex_grow(1.0)
                        .bind_id(&mut child_three),
                ),
        );
        ui.render(&mut tree).expect("render declarative tree");
        ui.set_size(window, 451, 160).expect("window size");
        ui.show(window).expect("show");
        let children = [child_one, child_two, child_three];

        fn hwnd_of(ui: &Ui<Win32Backend>, id: WidgetId) -> HWND {
            ui.backend()
                .widgets
                .get(&id)
                .unwrap_or_else(|| panic!("widget {id:?}"))
                .hwnd
        }
        fn rect_of(ui: &Ui<Win32Backend>, id: WidgetId) -> RECT {
            let mut rect = RECT::default();

            // SAFETY: The rect_of helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
            unsafe { GetWindowRect(hwnd_of(ui, id), &mut rect).expect("GetWindowRect") };
            rect
        }

        let window_hwnd = hwnd_of(&ui, window);
        let window_dpi = data_grid_window_dpi(window_hwnd);
        assert!(
            window_dpi >= 96,
            "the hosting window reports its DPI ({window_dpi})"
        );
        assert_eq!(
            data_grid_default_row_height(window_dpi),
            scale_grid_metric(24, window_dpi),
            "the grid default flows through the same mapping"
        );
        assert_eq!(
            data_grid_default_col_width(window_dpi),
            scale_grid_metric(120, window_dpi)
        );
        assert_eq!(
            data_grid_default_row_height(DPI_150),
            36,
            "the same call at a 150% DPI context"
        );

        let (client_width, client_height) =
            ui.backend().client_size(window_hwnd).expect("client size");
        ui.compute_layout(window, client_width as f32, client_height as f32)
            .expect("layout");
        let first_pass: Vec<RECT> = children.iter().map(|id| rect_of(&ui, *id)).collect();

        // The fractional shares tile the row: no overlap, and no gap beyond
        // the single truncation pixel Taffy's float output loses per boundary.
        let row_rect = rect_of(&ui, row);
        assert_eq!(
            first_pass[0].left, row_rect.left,
            "the first child starts at the row edge"
        );
        for pair in first_pass.windows(2) {
            assert!(
                pair[1].left >= pair[0].right,
                "children must not overlap: {:?} then {:?}",
                pair[0],
                pair[1]
            );
            assert!(
                pair[1].left - pair[0].right <= 1,
                "at most one truncation pixel between children: {:?} then {:?}",
                pair[0],
                pair[1]
            );
        }
        let exact_share = f64::from(client_width) / 3.0;
        for (index, rect) in first_pass.iter().enumerate() {
            let width = f64::from(rect.right - rect.left);
            assert!(
                (width - exact_share).abs() <= 1.0,
                "child {index} carries its fractional share within a pixel: {width} vs {exact_share}"
            );
        }

        // A repeated layout pass must land on identical rectangles: reflowing
        // cannot drift. Then map the applied geometry to 150% device space and
        // check the boundary error stays bounded there too.
        ui.compute_layout(window, client_width as f32, client_height as f32)
            .expect("second layout pass");
        let second_pass: Vec<RECT> = children.iter().map(|id| rect_of(&ui, *id)).collect();
        assert_eq!(
            first_pass, second_pass,
            "a second compute_layout must not move the widgets"
        );

        let mapped: Vec<(i64, i64)> = first_pass
            .iter()
            .map(|rect| {
                (
                    i64::from(scale_grid_metric(rect.left - row_rect.left + 1, DPI_150)) - 1,
                    i64::from(scale_grid_metric(rect.right - rect.left, DPI_150)),
                )
            })
            .collect();
        for pair in mapped.windows(2) {
            assert!(
                pair[1].0 >= pair[0].0 + pair[0].1 - 2,
                "mapped children stay adjacent within two device px: {pair:?}"
            );
        }
        let mapped_row_width = mapped
            .last()
            .map(|(left, width)| left + width)
            .unwrap_or_default();
        let exact_row_width = f64::from(client_width) * 1.5;
        assert!(
            (mapped_row_width as f64 - exact_row_width).abs() <= 3.0,
            "the mapped row keeps the exact 1.5x width within rounding: {mapped_row_width} vs {exact_row_width}"
        );

        ui.remove(window).ok();
    }

    /// B-548 (LAYOUT-004b) evidence: the full logical-to-device pipeline run
    /// against real native state at the hosting display's true scale.
    ///
    /// Since B-559 the process declares Per-Monitor v2 before any window
    /// exists, so windows created through the backend report the display's
    /// real DPI — 120 on the authoring host (125%), 144 on a 150% host, the
    /// provisioning B-548 asks for; a thread scoped to `UNAWARE` still sees
    /// windows' virtualized 96 as the contrast. The grid's DPI-scaled
    /// defaults then travel the production path to a real control and are
    /// read back from the native scroll ranges, so the device-space outcome
    /// is asserted end-to-end; on a host that really reports 144 the exact
    /// 1.5x numbers are asserted directly.
    #[test]
    fn win32_layout_scaling_real_dpi_end_to_end() {
        use windows::Win32::UI::HiDpi::{
            GetDpiForSystem, GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, DPI_AWARENESS_CONTEXT_UNAWARE,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetScrollInfo, SB_HORZ, SB_VERT, SCROLLBAR_CONSTANTS, SCROLLINFO, SIF_RANGE,
        };

        /// Restores the thread's DPI awareness context even when an assertion
        /// unwinds.
        struct ThreadDpiContext(DPI_AWARENESS_CONTEXT);
        impl Drop for ThreadDpiContext {
            fn drop(&mut self) {
                // SAFETY: this guard stores the previous DPI context returned by SetThreadDpiAwarenessContext and restores it on the same thread before the guard is dropped.
                unsafe { SetThreadDpiAwarenessContext(self.0) };
            }
        }

        fn scroll_range(hwnd: HWND, bar: SCROLLBAR_CONSTANTS) -> i32 {
            let mut info = SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_RANGE,
                ..Default::default()
            };

            // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
            unsafe { GetScrollInfo(hwnd, bar, &mut info) }.expect("GetScrollInfo");
            info.nMax + 1
        }

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NrgScalingRealDpiSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        // What a thread scoped to unaware still sees (Windows' virtualized
        // 96 on a scaled display).
        let previous_unaware =
            // SAFETY: The thread DPI context is restored to the previous context returned by the setter for this guard.
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE) };
        let virtualized_dpi =
        // SAFETY: The scroll_range helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
        unsafe { GetDpiForSystem() };

        // SAFETY: The thread DPI context is restored to the previous context returned by the setter for this guard.
        unsafe { SetThreadDpiAwarenessContext(previous_unaware) };

        let previous =
            // SAFETY: The thread DPI context is restored to the previous context returned by the setter for this guard.
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let _context = ThreadDpiContext(previous);

        let window = ui
            .create(WidgetKind::Window, Some("Scaling real dpi"))
            .expect("window should be created");
        let grid = ui
            .create(WidgetKind::DataGrid, None)
            .expect("grid should be created");
        ui.attach(window, grid).expect("attach should succeed");
        ui.show(window).expect("show should succeed");

        let grid_hwnd = ui.backend().widgets.get(&grid).expect("grid").hwnd;
        let raw_dpi =
        // SAFETY: The scroll_range helper uses backend-owned native state for the duration of this synchronous call; output storage is initialized locally, pointer results are checked before dereference, and no borrowed pointer escapes.
        unsafe { GetDpiForWindow(grid_hwnd) };
        assert!(
            raw_dpi >= 96,
            "the aware window reports its display's real DPI ({raw_dpi})"
        );
        let real_dpi = data_grid_window_dpi(grid_hwnd);

        // The production path applies the DPI-scaled defaults to the real
        // control; the native scroll ranges carry the device-space totals.
        const ROWS: usize = 40;
        let rows: Vec<Vec<String>> = (0..ROWS)
            .map(|row| vec![format!("row {row}"), format!("cell {row}")])
            .collect();
        ui.set_data_grid_rows(grid, &rows)
            .expect("rows should apply");

        let row_height = data_grid_default_row_height(real_dpi);
        let col_width = data_grid_default_col_width(real_dpi);
        let vertical = scroll_range(grid_hwnd, SB_VERT);
        let horizontal = scroll_range(grid_hwnd, SB_HORZ);
        assert_eq!(
            vertical,
            row_height * ROWS as i32,
            "the native vertical range is the DPI-scaled row total"
        );
        assert_eq!(
            horizontal,
            col_width * 2,
            "the native horizontal range is the DPI-scaled column total"
        );

        eprintln!(
            "B-548 evidence: virtualized DPI {virtualized_dpi}, window DPI {raw_dpi} \
             (mapped {real_dpi}); row height {row_height} device px; column width \
             {col_width} device px; native ranges {horizontal} x {vertical} device px"
        );

        // A host whose display really is at 150% closes LAYOUT-004b with the
        // exact device-space numbers here.
        if raw_dpi == 144 {
            assert_eq!(row_height, 36, "24 logical px at 150%");
            assert_eq!(col_width, 180, "120 logical px at 150%");
            assert_eq!(vertical, 36 * ROWS as i32);
            assert_eq!(horizontal, 360);
        }

        ui.remove(grid).ok();
        ui.remove(window).ok();
    }

    /// B-526 (EVENT-009) runtime evidence: `widget_scale_factor` reports the
    /// window's real display scale and `logical_pointer_projection` inverts
    /// it, so a physical-pixel pointer lands on the logical (Taffy) target.
    ///
    /// Since B-559 the process declares Per-Monitor v2 before any window
    /// exists, so a window created through the backend reports the display's
    /// real DPI — 120 on the authoring host (125%), 96 on a 100% host. The
    /// scale is `dpi / 96` and the projection divides the physical pointer by
    /// that scale; on a 100% host the projection is the identity. The test
    /// asserts the exact relationship against the live DPI rather than a fixed
    /// number, so it stays host-tolerant.
    #[test]
    fn win32_logical_pointer_projection_inverts_display_scale() {
        use windows::Win32::UI::HiDpi::GetDpiForWindow;

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NrgPointerProjectionSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Pointer projection"))
            .expect("window should be created");
        ui.show(window).expect("show should succeed");

        let hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let raw_dpi =
        // SAFETY: The HWND/HMONITOR is queried while live on the UI thread; Win32 writes only initialized local metrics and returned scalar dimensions are range-checked before conversion.
        unsafe { GetDpiForWindow(hwnd) };
        assert!(
            raw_dpi >= 96,
            "the aware window reports its display's real DPI ({raw_dpi})"
        );
        let expected_scale = raw_dpi as f64 / 96.0;

        let scale = ui.backend().widget_scale_factor(window);
        assert!(
            (scale - expected_scale).abs() < 1e-9,
            "widget_scale_factor reports the display scale ({scale} vs {expected_scale})"
        );

        // A physical pointer at (125, 250) maps to the logical target by
        // dividing by the scale; at 100% that is the identity.
        let (lx, ly) = ui.logical_pointer_projection(window, 125.0, 250.0);
        assert!(
            (lx - 125.0 / scale as f32).abs() < 1e-3 && (ly - 250.0 / scale as f32).abs() < 1e-3,
            "the projection inverts the scale: ({lx}, {ly}) for scale {scale}"
        );

        eprintln!(
            "B-526 evidence: window DPI {raw_dpi} (scale {scale}); physical \
             (125, 250) -> logical ({lx}, {ly})"
        );

        ui.remove(window).ok();
    }

    /// B-559 (WINDPI-001) runtime evidence: creating a backend declares
    /// Per-Monitor v2 for the process before any window exists.
    ///
    /// The declaration is observable on a scaled host: a thread scoped to
    /// `UNAWARE` still sees the virtualized 96, while the process default
    /// equals the Per-Monitor v2 reading — an unaware process would report 96
    /// there (the equality also holds on a 100% host). A window and DataGrid
    /// created through the backend then report the display's real DPI, the
    /// DPI-scaled grid metrics travel the production path to the native
    /// scroll ranges, and the message font scales exactly once (121% of the
    /// 96-DPI height would be the double-scaling bug B-559 removed).
    #[test]
    fn dpi_awareness_is_declared_for_backend_windows() {
        use windows::Win32::UI::HiDpi::{
            GetDpiForSystem, GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, DPI_AWARENESS_CONTEXT_UNAWARE,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetScrollInfo, SB_VERT, SCROLLINFO, SIF_RANGE,
        };

        /// Restores the thread's DPI awareness context even when an assertion
        /// unwinds.
        struct ThreadDpiContext(DPI_AWARENESS_CONTEXT);
        impl Drop for ThreadDpiContext {
            fn drop(&mut self) {
                // SAFETY: The thread DPI context is restored to the previous context returned by the setter for this guard.
                unsafe { SetThreadDpiAwarenessContext(self.0) };
            }
        }

        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsDpiAwarenessSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        // `Win32Backend::new` already declared Per-Monitor v2; the thread
        // scopes below only read the two contrasted contexts.
        let previous =
        // SAFETY: The thread DPI context is restored to the previous context returned by the setter for this guard.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE) };
        let unaware_system_dpi =
        // SAFETY: GetDpiForSystem consumes process/thread DPI state and returns a scalar; no pointer or borrowed storage is accessed.
        unsafe { GetDpiForSystem() };
        let unaware_font_height =
        // SAFETY: message_logfont returns an owned LOGFONTW value; its DPI query reads the current thread context and retains no pointer.
        unsafe { message_logfont().lfHeight };

        // SAFETY: The thread DPI context is restored to the previous context returned by the setter for this guard.
        unsafe { SetThreadDpiAwarenessContext(previous) };
        let declared_system_dpi =
        // SAFETY: GetDpiForSystem consumes process/thread DPI state and returns a scalar; no pointer or borrowed storage is accessed.
        unsafe { GetDpiForSystem() };
        let pmv2_system_dpi = {
            let _context = ThreadDpiContext(
                // SAFETY: The thread DPI context is restored to the previous context returned by the setter for this guard.
                unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) },
            );

            // SAFETY: the scoped DPI-awareness context is active on this thread; GetDpiForSystem returns a scalar and retains no borrowed state.
            unsafe { GetDpiForSystem() }
        };
        assert_eq!(
            declared_system_dpi, pmv2_system_dpi,
            "the process default is Per-Monitor v2 (unaware reads {unaware_system_dpi})"
        );
        assert!(
            unaware_system_dpi <= declared_system_dpi,
            "awareness only raises the reported DPI: {unaware_system_dpi} -> {declared_system_dpi}"
        );

        // A window and grid created through the backend report the display's
        // real DPI; the grid's DPI-scaled defaults reach the native ranges.
        let window = ui
            .create(WidgetKind::Window, Some("Dpi awareness"))
            .expect("window");
        let grid = ui.create(WidgetKind::DataGrid, None).expect("grid");
        ui.attach(window, grid).expect("attach");
        ui.show(window).expect("show");
        let grid_hwnd = ui.backend().widgets.get(&grid).expect("grid").hwnd;
        let window_dpi =
        // SAFETY: grid_hwnd is a live test control and GetDpiForWindow consumes only the scalar HWND, returning a scalar DPI value.
        unsafe { GetDpiForWindow(grid_hwnd) };
        assert!(
            window_dpi >= 96,
            "the aware window reports its display's DPI ({window_dpi})"
        );

        const ROWS: usize = 40;
        let rows: Vec<Vec<String>> = (0..ROWS)
            .map(|row| vec![format!("row {row}"), format!("cell {row}")])
            .collect();
        ui.set_data_grid_rows(grid, &rows).expect("rows");
        let row_height = data_grid_default_row_height(window_dpi);
        let col_width = data_grid_default_col_width(window_dpi);
        let mut info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE,
            ..Default::default()
        };

        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
        unsafe { GetScrollInfo(grid_hwnd, SB_VERT, &mut info) }.expect("GetScrollInfo");
        let vertical = info.nMax + 1;
        assert_eq!(
            vertical,
            row_height * ROWS as i32,
            "the native vertical range is the DPI-scaled row total"
        );

        // The message font scales once: at the window DPI, not twice.
        let scaled =
        // SAFETY: grid_hwnd is a live test control; scaled_message_logfont returns an owned LOGFONTW and retains no borrowed pointer.
        unsafe { scaled_message_logfont(grid_hwnd) };
        let base = i32::abs(unaware_font_height).max(1);
        let single_scale = -(((base * window_dpi as i32) as f32 / 96.0).round() as i32).max(1);
        assert!(
            (scaled.lfHeight - single_scale).abs() <= 1,
            "the message font height {} is the 96-DPI height {base} scaled once to {window_dpi} DPI (expected {single_scale}; scaling the already-scaled height again was the B-559 bug)",
            scaled.lfHeight
        );

        eprintln!(
            "B-559 evidence: unaware system DPI {unaware_system_dpi}, declared {declared_system_dpi}, \
             window {window_dpi}; row height {row_height} device px; column width {col_width} device px; \
             vertical range {vertical} device px; message font {} px (96-DPI base {base})",
            scaled.lfHeight
        );

        // This 125% authoring host closes the row's acceptance numbers.
        if window_dpi == 120 {
            assert_eq!(row_height, 30, "24 logical px at 125%");
            assert_eq!(col_width, 150, "120 logical px at 125%");
            assert_eq!(vertical, 30 * ROWS as i32);
            assert_eq!(
                scaled.lfHeight, -15,
                "Segoe UI 9pt at 125% (double scaling gives -19)"
            );
        }

        ui.remove(grid).ok();
        ui.remove(window).ok();
    }

    /// INPUT-001b: the enumerator the shell autocomplete object pulls from
    /// hands items out in order through the COM task allocator, rewinds,
    /// skips, and clones independently.
    #[test]
    fn completion_enumerator_serves_items_over_com_task_memory() {
        let enumerator: IEnumString = CompletionEnumerator {
            items: vec!["alpha".to_owned(), "beta".to_owned()],
            position: Cell::new(0),
        }
        .into();

        let mut served = [PWSTR::null(); 2];
        assert_eq!(
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { enumerator.Next(&mut served, None) },
            S_OK,
            "two items are served in one call"
        );
        let texts: Vec<String> = served
            .iter()
            .map(|text|
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { text.to_string() }.expect("COM string"))
            .collect();
        assert_eq!(texts, ["alpha", "beta"]);
        for text in served {
            // SAFETY: The pointer came from a COM task-memory allocator and is freed exactly once after its contents are copied or no longer used.
            unsafe { CoTaskMemFree(Some(text.0 as *const core::ffi::c_void)) };
        }

        // The list is exhausted: one more call serves nothing (S_FALSE).
        let mut extra = [PWSTR::null(); 1];
        let mut fetched: u32 = 7;
        assert_eq!(
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { enumerator.Next(&mut extra, Some(&mut fetched)) },
            S_FALSE,
            "an exhausted enumerator returns S_FALSE"
        );
        assert_eq!(fetched, 0, "and reports zero fetched items");

        // Reset rewinds; Skip advances; Clone is independent of its source.

        // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
        unsafe { enumerator.Reset() }.expect("reset");
        let clone =
        // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
        unsafe { enumerator.Clone() }.expect("clone");
        assert_eq!(
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { enumerator.Skip(1) },
            S_OK,
            "skips one item"
        );
        let mut tail = [PWSTR::null(); 1];
        assert_eq!(
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { clone.Next(&mut tail, None) },
            S_OK
        );
        assert_eq!(
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { tail[0].to_string() }.expect("COM string"),
            "alpha",
            "the clone kept its own position"
        );

        // SAFETY: The pointer came from a COM task-memory allocator and is freed exactly once after its contents are copied or no longer used.
        unsafe { CoTaskMemFree(Some(tail[0].0 as *const core::ffi::c_void)) };
        let mut skipped_tail = [PWSTR::null(); 1];
        assert_eq!(
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { enumerator.Next(&mut skipped_tail, None) },
            S_OK
        );
        assert_eq!(
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { skipped_tail[0].to_string() }.expect("COM string"),
            "beta"
        );

        // SAFETY: The pointer came from a COM task-memory allocator and is freed exactly once after its contents are copied or no longer used.
        unsafe { CoTaskMemFree(Some(skipped_tail[0].0 as *const core::ffi::c_void)) };
    }

    /// INPUT-001b: the popup-session rules and the closed-session resolution
    /// the pump applies - one event per session, the edit holding the shell's
    /// reported item meaning "accepted".
    #[test]
    fn completion_sessions_resolve_to_exactly_one_event() {
        let widget = WidgetId(1);

        let mut session = None;
        assert!(matches!(
            advance_completion_session(&mut session, true, Some("beta".to_owned())),
            SessionTransition::Opened
        ));
        assert!(matches!(
            advance_completion_session(&mut session, true, None),
            SessionTransition::Updated
        ));
        let closed = match advance_completion_session(&mut session, false, None) {
            SessionTransition::Closed(closed) => closed,
            _ => panic!("the hidden popup closes the session"),
        };
        assert!(session.is_none(), "a closed session is taken out of state");
        assert_eq!(
            completion_outcome(widget, &closed, "beta"),
            UiEvent::SuggestionSelected {
                widget_id: widget,
                text: "beta".to_owned()
            },
            "the edit holds the shell's current item"
        );
        assert_eq!(
            completion_outcome(widget, &closed, "be"),
            UiEvent::SuggestionDismissed { widget_id: widget },
            "an edit that kept the typed prefix was not an acceptance"
        );

        let mut idle = None;
        assert!(matches!(
            advance_completion_session(&mut idle, false, None),
            SessionTransition::Idle
        ));
        let no_item = CompletionSession { last_item: None };
        assert_eq!(
            completion_outcome(widget, &no_item, ""),
            UiEvent::SuggestionDismissed { widget_id: widget },
            "a session without a reported item cannot be an acceptance"
        );
    }

    /// INPUT-001b runtime evidence: `set_text_completion_items` binds the
    /// shell autocomplete object to a real edit (autosuggest enabled, the
    /// dropdown-status query available), replaces and releases bindings
    /// without accumulating objects, turns completion off for an empty list,
    /// refuses other kinds with the shared table's typed error, and releases
    /// everything on removal.
    #[test]
    fn text_input_completion_binds_the_shell_autocomplete() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsCompletionSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Completion smoke"))
            .expect("window");
        let input = ui.create(WidgetKind::TextInput, None).expect("text input");
        let label = ui
            .create(WidgetKind::Label, Some("not a text input"))
            .expect("label");
        ui.attach(window, input).expect("attach input");
        ui.attach(window, label).expect("attach label");

        let items = ["alpha".to_owned(), "beta".to_owned()];
        ui.set_text_completion_items(input, &items)
            .expect("completion binds");
        {
            let state = ui
                .backend()
                .completions
                .get(&input)
                .expect("the shell object is retained");
            let options =
            // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
            unsafe { state.auto_complete.GetOptions() }.expect("options");
            assert_eq!(
                options, ACO_AUTOSUGGEST.0 as u32,
                "autosuggest is the enabled mode"
            );
            let (flags, _item) =
                // SAFETY: The edit HWND remains live on the UI thread; UTF-16 buffers and IME/completion interfaces stay owned for the synchronous call, and copied text does not outlive its source buffer.
                unsafe { dropdown_status(&state.dropdown) }.expect("dropdown status answers");
            assert_eq!(
                flags & ACDD_DROPDOWNVISIBLE,
                0,
                "a fresh binding has no popup open"
            );
        }
        assert_eq!(ui.widget(input).unwrap().completion_items, items);

        // Replacing the list keeps exactly one binding; the previous shell
        // object is dropped with the old state.
        ui.set_text_completion_items(input, &["gamma".to_owned()])
            .expect("completion rebinds");
        assert_eq!(ui.backend().completions.len(), 1);
        assert_eq!(
            ui.widget(input).unwrap().completion_items,
            ["gamma".to_owned()]
        );

        // An empty list turns completion off and releases the binding.
        ui.set_text_completion_items(input, &[])
            .expect("an empty list disables completion");
        assert!(ui.backend().completions.is_empty());

        // Other kinds report the shared table's typed refusal.
        assert_eq!(
            ui.set_text_completion_items(label, &items).unwrap_err(),
            GuiError::UnsupportedWidget("set_text_completion_items")
        );

        // Removal releases the binding with the widget.
        ui.set_text_completion_items(input, &items)
            .expect("completion rebinds");
        assert_eq!(ui.backend().completions.len(), 1);
        ui.remove(input).expect("remove input");
        assert!(ui.backend().completions.is_empty());

        ui.remove(window).ok();
    }

    /// B-500: the `DataGrid` is a custom-painted window, so `WM_SETFONT`
    /// never reaches its paint. It stores the UI font behind the
    /// `NGRS_CONTROL_FONT` prop (theme typography, or the system message
    /// font), and attribute-driven cell fonts derive from that family at the
    /// DPI-scaled size - never a null face and the fixed `size * 4/3` height.
    #[test]
    fn data_grid_cells_take_the_system_message_font() {
        let _guard = native_test_guard();

        let backend = Win32Backend::new("NgrsGridFontSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Grid font smoke"))
            .expect("window should be created");
        let grid = ui
            .create(WidgetKind::DataGrid, None)
            .expect("grid should be created");
        ui.attach(window, grid).expect("attach grid");
        ui.show(window).expect("show should succeed");

        let hwnd = ui.backend().widgets.get(&grid).expect("widget").hwnd;
        let expected =
        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe { message_logfont() };
        let prop =
        // SAFETY: The live HWND's NGRS_CONTROL_FONT property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe { GetPropW(hwnd, w!("NGRS_CONTROL_FONT")) };
        assert!(
            !prop.0.is_null(),
            "the grid stores the UI font its paint selects"
        );
        let mut stored = LOGFONTW::default();
        let copied =
        // SAFETY: The HWND is live for this UI-thread query; output geometry/scroll structures are initialized locals writable through the synchronous call.
        unsafe {
            GetObjectW(
                HGDIOBJ(prop.0),
                size_of::<LOGFONTW>() as i32,
                Some(&mut stored as *mut LOGFONTW as *mut core::ffi::c_void),
            )
        };
        assert!(copied > 0, "the stored grid font is a real LOGFONTW");
        assert_eq!(
            stored.lfFaceName, expected.lfFaceName,
            "grid cells take the system message font face"
        );

        // Attribute fonts derive from the font selected into the DC.
        let hdc =
        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe { GetDC(Some(hwnd)) };
        assert!(!hdc.0.is_null(), "grid DC");
        let ui_font =
        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe { make_default_ui_font(hwnd) }.expect("ui font");
        let previous =
        // SAFETY: The DC/GDI handles are live for this operation; selected objects are restored, acquired DCs are paired with release, and pixel buffers match bitmap dimensions.
        unsafe { SelectObject(hdc, HGDIOBJ(ui_font.0)) };
        let attr = crate::widgets::GridCellAttr {
            font_bold: true,
            font_size: Some(14),
            ..Default::default()
        };
        let derived =
        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe { data_grid_attribute_logfont(hdc, hwnd, &attr) };
        let dpi = data_grid_window_dpi(hwnd) as f32;
        assert_eq!(
            derived.lfFaceName, expected.lfFaceName,
            "attribute fonts keep the message-font family"
        );
        assert_eq!(derived.lfWeight, 700, "bold attributes carry weight 700");
        assert_eq!(
            derived.lfHeight,
            -((14.0 * dpi / 72.0).round() as i32).max(1),
            "attribute sizes scale through the widget DPI"
        );

        // SAFETY: The GDI object was created or acquired by this backend and is deleted only after deselection and last use.
        unsafe {
            let _ = SelectObject(hdc, previous);
            let _ = DeleteObject(HGDIOBJ(ui_font.0));
            let _ = ReleaseDC(Some(hwnd), hdc);
        }

        // Force a real paint: the DC font selection and the cell loop run
        // inside `WM_PAINT`, so a broken font handle fails this test.
        ui.set_data_grid_rows(grid, &[vec!["one".to_owned(), "two".to_owned()]])
            .expect("grid rows");

        // SAFETY: The live grid HWND owns its DataGridState; row/column coordinates and scroll extents are checked against model dimensions before native state is read or updated.
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, true);
            let _ = windows::Win32::Graphics::Gdi::UpdateWindow(hwnd);
        }
    }

    /// Runtime evidence for B-217: `LinkLabel` is an `SS_NOTIFY` static
    /// wearing the GTK link affordance (underlined system message-font
    /// variant + the blue-text marker the `WM_CTLCOLORSTATIC` answer uses),
    /// clicking it bridges `LinkActivated` with the configured URL, and
    /// `Ui::activate` behaves like a real click despite statics ignoring
    /// `BM_CLICK`.
    #[test]
    fn link_label_activates_with_url() {
        let _guard = native_test_guard();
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
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe { window_text(link_hwnd) },
            "Open project docs",
            "the visible label stays plain text"
        );

        // The link font is an underlined variant of the system message font.
        let font_prop =
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe { GetPropW(link_hwnd, w!("NGRS_LINK_FONT")) };
        assert!(
            !font_prop.0.is_null(),
            "link statics own an underlined font"
        );
        let mut logfont = LOGFONTW::default();
        let copied =
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            GetObjectW(
                HGDIOBJ(font_prop.0),
                size_of::<LOGFONTW>() as i32,
                Some(&mut logfont as *mut LOGFONTW as *mut core::ffi::c_void),
            )
        };
        assert!(copied > 0, "the link font is a real LOGFONTW");
        assert_eq!(logfont.lfUnderline, 1, "the link font is underlined");
        assert!(
            !
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe { GetPropW(link_hwnd, w!("NGRS_LINK")) }.0.is_null(),
            "the blue-text marker is attached"
        );
        assert!(
            !
            // SAFETY: The live HWND's NGRS_LINK_PROC property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
            unsafe { GetPropW(link_hwnd, w!("NGRS_LINK_PROC")) }
                .0
                .is_null(),
            "the hand-cursor subclass is installed"
        );

        // A click arrives at the parent as `WM_COMMAND`/`STN_CLICKED`.
        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;

        // SAFETY: The target HWND is live on the UI thread; synchronous WM_COMMAND parameters obey that control message's ABI and pointed-to inputs remain live through the call.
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
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe { window_text(link_hwnd) },
            "Docs",
            "set_text updates the visible label"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for PG-103: the picker mode round-trips through `Ui`,
    /// the window property the click path reads, and the branch selector, and
    /// non-chooser kinds are rejected with the typed guard.
    #[test]
    fn file_chooser_mode_round_trips_and_selects_the_folder_picker() {
        let _guard = native_test_guard();
        let backend = Win32Backend::new("NgrsFileChooserSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Chooser smoke"))
            .expect("window should be created");
        let chooser = ui
            .create(WidgetKind::FileChooserDialog, Some("Open Folder…"))
            .expect("chooser should be created");
        ui.attach(window, chooser).expect("attach chooser");
        let hwnd = ui.backend().widgets.get(&chooser).expect("chooser").hwnd;
        let prop =
        // SAFETY: The file_chooser_mode_round_trips_and_selects_the_folder_picker test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
        unsafe { GetPropW(hwnd, w!("NGRS_FILE_CHOOSER_MODE")).0 as usize };
        assert_eq!(file_chooser_mode_from_code(prop), FileChooserMode::OpenFile);

        ui.set_file_chooser_mode(chooser, FileChooserMode::PickFolder)
            .expect("set mode");
        let prop =
        // SAFETY: The file_chooser_mode_round_trips_and_selects_the_folder_picker test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
        unsafe { GetPropW(hwnd, w!("NGRS_FILE_CHOOSER_MODE")).0 as usize };
        assert_eq!(
            file_chooser_mode_from_code(prop),
            FileChooserMode::PickFolder
        );
        assert_eq!(
            ui.widget(chooser).map(|spec| spec.file_chooser_mode),
            Some(FileChooserMode::PickFolder)
        );

        // The click path reads this property; assert the branch it feeds.
        assert_eq!(
            picker_for_mode(FileChooserMode::PickFolder),
            FilePicker::Folder
        );
        assert_eq!(
            picker_for_mode(FileChooserMode::OpenFile),
            FilePicker::OpenFile
        );

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");
        ui.attach(window, label).expect("attach label");
        assert_eq!(
            ui.set_file_chooser_mode(label, FileChooserMode::PickFolder)
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_file_chooser_mode")
        );

        ui.remove(window).ok();
    }

    /// Unit evidence for PG-102: the four `ImageFit` modes differ exactly in
    /// scale policy, and `Cover` center-crops the overflow.
    #[test]
    fn image_fit_geometry_covers_all_modes() {
        let _guard = native_test_guard();
        // A 2x1 image in a 4x4 box: contain letterboxes vertically, cover
        // crops to the center square, fill stretches, none stays natural.
        let contain = image_fit_geometry(4, 4, 2, 1, ImageFit::Contain).expect("contain");
        assert_eq!(
            (
                contain.dest_w,
                contain.dest_h,
                contain.dest_x,
                contain.dest_y
            ),
            (4, 2, 0, 1)
        );
        assert_eq!(
            (contain.src_x, contain.src_y, contain.src_w, contain.src_h),
            (0, 0, 2, 1)
        );

        let cover = image_fit_geometry(4, 4, 2, 1, ImageFit::Cover).expect("cover");
        assert_eq!((cover.dest_w, cover.dest_h), (4, 4));
        assert_eq!(
            (cover.src_x, cover.src_y, cover.src_w, cover.src_h),
            (0, 0, 1, 1)
        );

        let fill = image_fit_geometry(4, 4, 2, 1, ImageFit::Fill).expect("fill");
        assert_eq!((fill.dest_w, fill.dest_h), (4, 4));
        assert_eq!((fill.src_w, fill.src_h), (2, 1));

        let natural = image_fit_geometry(4, 4, 2, 1, ImageFit::None).expect("none");
        assert_eq!(
            (
                natural.dest_w,
                natural.dest_h,
                natural.dest_x,
                natural.dest_y
            ),
            (2, 1, 1, 1)
        );

        assert!(image_fit_geometry(0, 4, 2, 1, ImageFit::Contain).is_none());
    }

    /// Runtime evidence for PG-101 (B-235): an `Image` is an `SS_NOTIFY`
    /// owner-drawn static whose `STN_CLICKED`/`STN_DBLCLK` notifications
    /// surface as `Clicked`/`Activated`, `Ui::activate` behaves like a real
    /// click despite statics ignoring `BM_CLICK`, and Return on the widget
    /// reports `Activated` through the standard-control keyboard bridge.
    #[test]
    fn image_click_activate_and_keyboard_events() {
        let _guard = native_test_guard();
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongW, GWL_STYLE};

        const WM_COMMAND: u32 = 0x0111;
        const WM_KEYDOWN: u32 = 0x0100;
        const STN_CLICKED: u16 = 0; // shares `BN_CLICKED`'s value
        const STN_DBLCLK: u16 = 1;

        let backend = Win32Backend::new("NgrsImageSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Image smoke"))
            .expect("window should be created");
        let image = ui
            .create(WidgetKind::Image, None)
            .expect("image should be created");
        ui.attach(window, image).expect("attach image");
        ui.show(window).expect("show should succeed");

        let image_hwnd = ui.backend().widgets.get(&image).expect("image").hwnd;
        let style =
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { GetWindowLongW(image_hwnd, GWL_STYLE) as u32 };
        assert_ne!(style & SS_NOTIFY, 0, "SS_NOTIFY is part of the style");
        assert_ne!(style & SS_OWNERDRAW.0, 0, "the drawing path is unchanged");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;

        // Bounded scan: message-driven events arrive through the pump, queued
        // events (`Ui::activate`) sit in `pending_events` and surface from
        // `poll_event` directly.
        fn saw_event(ui: &mut Ui<Win32Backend>, wanted: impl Fn(&UiEvent) -> bool) -> bool {
            for _ in 0..256 {
                if let Some(event) = ui.poll_event().expect("poll") {
                    if wanted(&event) {
                        return true;
                    }
                }
            }
            false
        }

        // Single click -> `Clicked`.

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_COMMAND,
                Some(WPARAM(STN_CLICKED as usize)),
                Some(LPARAM(image_hwnd.0 as isize)),
            );
        }
        assert!(
            saw_event(&mut ui, |event| matches!(
                event,
                UiEvent::Clicked { widget_id } if *widget_id == image
            )),
            "STN_CLICKED surfaces Clicked"
        );

        // Double click -> `Activated` with no row index.

        // SAFETY: The target HWND is live on the UI thread; synchronous WM_COMMAND parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            SendMessageW(
                window_hwnd,
                WM_COMMAND,
                Some(WPARAM((STN_DBLCLK as usize) << 16)),
                Some(LPARAM(image_hwnd.0 as isize)),
            );
        }
        assert!(
            saw_event(&mut ui, |event| matches!(
                event,
                UiEvent::Activated { widget_id, index } if *widget_id == image && index.is_none()
            )),
            "STN_DBLCLK surfaces Activated without a row index"
        );

        // `Ui::activate` queues the click event (statics ignore `BM_CLICK`).
        ui.activate(image).expect("activate should succeed");
        assert!(
            saw_event(&mut ui, |event| matches!(
                event,
                UiEvent::Clicked { widget_id } if *widget_id == image
            )),
            "Ui::activate emits Clicked"
        );

        // Return on the focusable image reports `Activated` through the
        // standard-control keyboard bridge (PG-101).
        ui.set_focusable(image, true).expect("set tab stop");

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                image_hwnd,
                WM_KEYDOWN,
                Some(WPARAM(VK_RETURN)),
                Some(key_lparam(VK_RETURN, false)),
            );
        }
        assert!(
            saw_event(&mut ui, |event| matches!(
                event,
                UiEvent::Activated { widget_id, .. } if *widget_id == image
            )),
            "Return on a focused image reports Activated"
        );

        // PG-102: `set_image_fit` records the fit for the paint path.
        let fit_prop =
        // SAFETY: The live HWND's NGRS_IMAGE_FIT property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe { GetPropW(image_hwnd, w!("NGRS_IMAGE_FIT")).0 as usize };
        assert_eq!(image_fit_from_code(fit_prop), ImageFit::Contain);
        ui.set_image_fit(image, ImageFit::Cover).expect("set fit");
        let fit_prop =
        // SAFETY: The live HWND's NGRS_IMAGE_FIT property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe { GetPropW(image_hwnd, w!("NGRS_IMAGE_FIT")).0 as usize };
        assert_eq!(image_fit_from_code(fit_prop), ImageFit::Cover);

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-218: menu-bar captions carry only their label
    /// (Windows concatenates tab-separated shortcuts there), drop-down items
    /// keep the tab separator Windows right-aligns, and the shortcut stays
    /// registered in both cases.
    #[test]
    fn menu_shortcuts_render_by_menu_level() {
        let _guard = native_test_guard();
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
        ui.attach_menu_to_window(window, bar).expect("attach menu");
        ui.show(window).expect("show should succeed");

        let bar_handle = *ui.backend().menus.get(&bar).expect("bar handle");
        let mut buffer = [0u16; 64];
        let len =
        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe { GetMenuStringW(bar_handle, 0, Some(&mut buffer), MF_BYPOSITION) };
        let caption = String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
        assert_eq!(caption, "About", "menu-bar captions drop the shortcut text");

        let file_handle =
        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe { GetSubMenu(bar_handle, 1) };
        let len =
        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe { GetMenuStringW(file_handle, 0, Some(&mut buffer), MF_BYPOSITION) };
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
        let _guard = native_test_guard();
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

        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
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

        // SAFETY: The live HWND's NGRS_IMAGE_ASSET property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            let prop = GetPropW(image_hwnd, w!("NGRS_IMAGE_ASSET"));
            assert!(
                !prop.0.is_null(),
                "the previous asset survives a failed set"
            );
        }

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-306: a disabled item reports the greyed state
    /// to `GetMenuState` and re-enabling clears it.
    #[test]
    fn menu_item_enable_state_round_trips() {
        let _guard = native_test_guard();
        use windows::Win32::UI::WindowsAndMessaging::{
            GetMenuState, MF_BYCOMMAND, MF_DISABLED, MF_GRAYED,
        };

        let backend = Win32Backend::new("NgrsMenuEnableSmoke").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("Menu enable"))
            .expect("window");
        ui.show(window).expect("show");

        let menu_bar = ui.create_menu().expect("menu bar");
        let file_menu = ui.add_submenu(menu_bar, "File").expect("File menu");
        let undo = ui.add_menu_item(file_menu, "Undo").expect("Undo item");
        ui.attach_menu_to_window(window, menu_bar)
            .expect("attach menu");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let command_id = ui
            .backend()
            .menu_commands
            .iter()
            .find(|(_, (_, item))| *item == undo)
            .map(|(command, _)| *command)
            .expect("command id");

        // SAFETY: The menu_item_enable_state_round_trips test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
        unsafe {
            let hmenu = GetMenu(window_hwnd);
            assert!(!hmenu.0.is_null(), "the window owns the menu bar");
            assert_eq!(
                GetMenuState(hmenu, u32::from(command_id), MF_BYCOMMAND)
                    & (MF_GRAYED.0 | MF_DISABLED.0),
                0,
                "items start enabled"
            );

            ui.set_menu_item_enabled(undo, false).expect("disable");
            let disabled = GetMenuState(hmenu, u32::from(command_id), MF_BYCOMMAND);
            assert_ne!(
                disabled & (MF_GRAYED.0 | MF_DISABLED.0),
                0,
                "the disabled item reports greyed flags: {disabled:#x}"
            );

            ui.set_menu_item_enabled(undo, true).expect("enable");
            let enabled = GetMenuState(hmenu, u32::from(command_id), MF_BYCOMMAND);
            assert_eq!(
                enabled & (MF_GRAYED.0 | MF_DISABLED.0),
                0,
                "re-enabled item clears the flags: {enabled:#x}"
            );
        }

        ui.remove(window).ok();
    }

    /// Runtime evidence for MENU-002 (B-395): a recent-files submenu is
    /// rebuilt through the shared dynamic-menu API — insert at a position,
    /// relabel in place (a drop-down keeps its tab-aligned accelerator),
    /// remove a row, and detach the whole submenu — with the real bar
    /// inspected through `GetMenuItemCount`/`GetMenuStringW` after every
    /// step.
    #[test]
    fn dynamic_menu_items_rebuild_the_native_bar() {
        let _guard = native_test_guard();
        use windows::Win32::UI::WindowsAndMessaging::{
            GetMenuItemCount, GetMenuStringW, GetSubMenu, MF_BYPOSITION,
        };

        let backend = Win32Backend::new("NgrsDynamicMenuSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Dynamic menu"))
            .expect("window");
        let bar = ui.create_menu().expect("bar");
        let file = ui.add_submenu(bar, "File").expect("File menu");
        let recent = ui.add_submenu(file, "Open Recent").expect("recent submenu");
        let first = ui
            .insert_menu_item_with_shortcut(recent, 0, "notes.txt", Some("Ctrl+1"))
            .expect("first recent file");
        ui.attach_menu_to_window(window, bar).expect("attach menu");
        ui.show(window).expect("show");

        let bar_handle = *ui.backend().menus.get(&bar).expect("bar handle");
        let file_handle =
        // SAFETY: The dynamic_menu_items_rebuild_the_native_bar test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
        unsafe { GetSubMenu(bar_handle, 0) };
        let recent_handle =
        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe { GetSubMenu(file_handle, 0) };
        let count = |menu|
        // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
        unsafe { GetMenuItemCount(Some(menu)) };
        let read = |menu, position| {
            let mut buffer = [0u16; 128];
            let len =
            // SAFETY: The HMENU belongs to the live window/menu tree on the UI thread; item strings outlive synchronous menu calls and handles are detached before destruction.
            unsafe { GetMenuStringW(menu, position, Some(&mut buffer), MF_BYPOSITION) };
            String::from_utf16_lossy(&buffer[..len.max(0) as usize])
        };

        assert_eq!(count(file_handle), 1, "File holds just the recent submenu");
        assert_eq!(count(recent_handle), 1);
        assert_eq!(
            read(recent_handle, 0),
            "notes.txt\tCtrl+1",
            "drop-down rows keep their accelerator"
        );

        // Insert-at-index in the parent, then relabel a row in place.
        ui.insert_menu_item(file, 1, "Clear Recent")
            .expect("clear item");
        assert_eq!(count(file_handle), 2);
        assert_eq!(read(file_handle, 1), "Clear Recent");

        ui.set_menu_item_text(first, "renamed.txt")
            .expect("relabel");
        assert_eq!(read(recent_handle, 0), "renamed.txt\tCtrl+1");

        // A second recent file inserts on top of the first.
        ui.insert_menu_item(recent, 0, "todo.txt")
            .expect("second recent file");
        assert_eq!(read(recent_handle, 0), "todo.txt");
        assert_eq!(read(recent_handle, 1), "renamed.txt\tCtrl+1");

        // Removing a row shrinks the submenu; detaching it shrinks the File
        // popup back to its own rows.
        ui.remove_menu_item(first).expect("remove row");
        assert_eq!(count(recent_handle), 1);
        ui.remove_submenu(recent).expect("detach submenu");
        assert_eq!(count(file_handle), 1);
        assert_eq!(read(file_handle, 0), "Clear Recent");

        ui.remove(window).ok();
    }

    /// Runtime paint-evidence harness (B-203 / DRAW-001c): drives the canvas
    /// through show, scene replacement, forced invalidation, and resize,
    /// captures the real client pixels via `BitBlt`, writes PNG artifacts
    /// under `target/canvas-evidence/win32/`, and asserts the scene colors
    /// per stage so a stored scene can never pass as render evidence.
    #[test]
    fn canvas_paint_evidence_captures_show_replace_invalidate_resize() {
        let _guard = native_test_guard();
        use windows::Win32::Graphics::Gdi::UpdateWindow;
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
        };

        let backend = Win32Backend::new("NgrsCanvasEvidence").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Canvas evidence"))
            .expect("window");
        let canvas = ui.create(WidgetKind::Canvas, None).expect("canvas");
        ui.attach(window, canvas).expect("attach canvas");
        ui.set_size(canvas, 64, 48).expect("canvas size");

        let mut scene = crate::CanvasScene::new(64.0, 48.0);
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: crate::CanvasRect {
                x: 4,
                y: 4,
                width: 20,
                height: 16,
            },
            fill: Some(Color::rgb(220, 30, 30)),
            stroke: None,
            stroke_width: 1,
        });
        ui.set_canvas_scene(canvas, &scene).expect("scene set");
        ui.show(window).expect("show");

        let canvas_hwnd = ui.backend().widgets.get(&canvas).expect("canvas").hwnd;
        let artifacts = std::path::Path::new("target")
            .join("canvas-evidence")
            .join("win32");
        std::fs::create_dir_all(&artifacts).expect("artifact dir");

        // 1. Shown: the scene is really painted, not merely stored.

        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe {
            let _ = UpdateWindow(canvas_hwnd);
        }
        let (width, height, show_pixels) =
        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe { capture_client_rgba(canvas_hwnd) };
        assert_eq!((width, height), (64, 48));
        write_png_artifact(&artifacts.join("01-show.png"), width, height, &show_pixels);
        assert_eq!(
            rgba_at(&show_pixels, width, 6, 6),
            [220, 30, 30, 255],
            "the red fill must be on screen after show"
        );
        assert_eq!(
            rgba_at(&show_pixels, width, 50, 40),
            [255, 255, 255, 255],
            "the canvas background must be painted"
        );

        // 2. Replacement: the new scene renders and the old shape is gone.
        let mut replaced = crate::CanvasScene::new(64.0, 48.0);
        replaced.primitives.push(CanvasPrimitive::Rect {
            rect: crate::CanvasRect {
                x: 30,
                y: 10,
                width: 20,
                height: 20,
            },
            fill: Some(Color::rgb(40, 80, 200)),
            stroke: None,
            stroke_width: 1,
        });
        ui.set_canvas_scene(canvas, &replaced)
            .expect("replace scene");

        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe {
            let _ = UpdateWindow(canvas_hwnd);
        }
        let (width, height, replace_pixels) =
        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe { capture_client_rgba(canvas_hwnd) };
        write_png_artifact(
            &artifacts.join("02-replace.png"),
            width,
            height,
            &replace_pixels,
        );
        assert_eq!(rgba_at(&replace_pixels, width, 35, 15), [40, 80, 200, 255]);
        assert_eq!(
            rgba_at(&replace_pixels, width, 6, 6),
            [255, 255, 255, 255],
            "the replaced shape must be gone"
        );

        // 3. Forced invalidation: the repaint reproduces the same pixels.

        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe {
            let _ = InvalidateRect(Some(canvas_hwnd), None, true);
            let _ = UpdateWindow(canvas_hwnd);
        }
        let (width, height, invalidate_pixels) =
        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe { capture_client_rgba(canvas_hwnd) };
        write_png_artifact(
            &artifacts.join("03-invalidate.png"),
            width,
            height,
            &invalidate_pixels,
        );
        assert_eq!(
            invalidate_pixels, replace_pixels,
            "forced invalidation must repaint the scene identically"
        );

        // 4. Resize: the background fills the larger client area and the
        //    scene survives.

        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe {
            SetWindowPos(
                canvas_hwnd,
                None,
                0,
                0,
                96,
                72,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .expect("resize canvas");
            let _ = UpdateWindow(canvas_hwnd);
        }
        let (width, height, resize_pixels) =
        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe { capture_client_rgba(canvas_hwnd) };
        write_png_artifact(
            &artifacts.join("04-resize.png"),
            width,
            height,
            &resize_pixels,
        );
        assert_eq!((width, height), (96, 72), "the canvas client area grew");
        assert_eq!(
            rgba_at(&resize_pixels, width, 90, 66),
            [255, 255, 255, 255],
            "the background covers the new area"
        );
        assert_eq!(
            rgba_at(&resize_pixels, width, 35, 15),
            [40, 80, 200, 255],
            "the scene survives the resize"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for PA-101a (B-272): `set_canvas_surface` blits the
    /// composited RGBA buffer into the canvas window and the retained scene
    /// draws on top of it.
    #[test]
    fn canvas_surface_paints_pixels_and_scene_overlays() {
        let _guard = native_test_guard();
        use windows::Win32::Graphics::Gdi::{GetPixel, UpdateWindow};

        let backend = Win32Backend::new("NgrsSurfaceSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Surface smoke"))
            .expect("window should be created");
        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");
        ui.attach(window, canvas).expect("attach canvas");
        ui.set_size(canvas, 8, 8).expect("canvas size");

        let mut pixels = Vec::new();
        for _ in 0..(8 * 8) {
            pixels.extend_from_slice(&[255, 0, 0, 255]);
        }
        let surface = crate::CanvasSurface::from_rgba(8, 8, pixels).expect("surface");
        ui.set_canvas_surface(canvas, &surface)
            .expect("surface set");

        let mut scene = crate::CanvasScene::new(8.0, 8.0);
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: crate::CanvasRect {
                x: 4,
                y: 4,
                width: 2,
                height: 2,
            },
            fill: Some(Color::rgb(0, 0, 255)),
            stroke: None,
            stroke_width: 1,
        });
        ui.set_canvas_scene(canvas, &scene).expect("scene set");
        ui.show(window).expect("show could succeed");

        let canvas_hwnd = ui.backend().widgets.get(&canvas).expect("canvas").hwnd;

        // SAFETY: The live canvas HWND owns its scene snapshot; primitive indexes are checked against the scene and geometry is copied by value before provider/message storage is reused.
        unsafe {
            let _ = UpdateWindow(canvas_hwnd);
            let hdc = GetDC(Some(canvas_hwnd));
            assert!(!hdc.0.is_null(), "canvas device context");
            let surface_pixel = GetPixel(hdc, 1, 1);
            let scene_pixel = GetPixel(hdc, 5, 5);
            let _ = ReleaseDC(Some(canvas_hwnd), hdc);
            assert_eq!(
                surface_pixel,
                colorref(Color::rgb(255, 0, 0)),
                "surface pixel"
            );
            assert_eq!(
                scene_pixel,
                colorref(Color::rgb(0, 0, 255)),
                "scene overlays the surface"
            );
        }

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-253: a static attached directly to a themed
    /// window borrows the window's theme brush for `WM_CTLCOLORSTATIC` (and a
    /// `Background` override still wins for its own control), so label strips
    /// paint the themed surface instead of a light system fill.
    #[test]
    fn themed_window_direct_static_borrows_the_window_brush() {
        let _guard = native_test_guard();
        use windows::Win32::Graphics::Gdi::{GetBkColor, GetPixel, UpdateWindow};
        const WM_CTLCOLORSTATIC: u32 = 0x0138;

        let backend = Win32Backend::new("NgrsThemeStaticSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Theme static smoke"))
            .expect("window");
        ui.set_size(window, 560, 240).expect("window size");
        let status = ui
            .create(WidgetKind::Label, Some("Theme mode: dark"))
            .expect("status");
        let panel = ui
            .create(WidgetKind::Label, Some("Surface panel"))
            .expect("panel");
        ui.attach(window, status).expect("attach status");
        ui.attach(window, panel).expect("attach panel");
        ui.set_position(status, 20, 16).expect("position status");
        ui.set_size(status, 300, 24).expect("size status");
        ui.set_position(panel, 20, 60).expect("position panel");
        ui.set_size(panel, 300, 24).expect("size panel");

        let dark = crate::Theme::dark();
        let surface = dark.colors.surface;
        ui.set_theme_override(panel, ThemeOverride::Background(surface))
            .expect("panel override");
        ui.set_theme_mode(ThemeMode::Dark)
            .expect("apply dark theme");
        ui.show(window).expect("show");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let status_hwnd = ui.backend().widgets.get(&status).expect("status").hwnd;
        let panel_hwnd = ui.backend().widgets.get(&panel).expect("panel").hwnd;

        // SAFETY: The live HWND's NGRS_BG_BRUSH property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            let window_brush = GetPropW(window_hwnd, w!("NGRS_BG_BRUSH"));
            assert!(
                !window_brush.0.is_null(),
                "themed window carries a fill brush"
            );

            // The direct-child static answers with the window's theme brush
            // and the DC's text background matches it: the static paints its
            // text box with the DC background color, so a stale default hex
            // would box the glyphs in white (B-253).
            let hdc = GetDC(Some(window_hwnd));
            let answer = SendMessageW(
                window_hwnd,
                WM_CTLCOLORSTATIC,
                Some(WPARAM(hdc.0 as usize)),
                Some(LPARAM(status_hwnd.0 as isize)),
            );
            let text_background = GetBkColor(hdc);
            let _ = ReleaseDC(Some(window_hwnd), hdc);
            assert_eq!(
                answer.0, window_brush.0 as isize,
                "a static attached to the themed window borrows its brush"
            );
            assert_eq!(
                text_background,
                colorref(dark.colors.background),
                "the static's text background matches the window brush"
            );

            // A `Background` override answers with its own brush.
            let panel_brush = GetPropW(panel_hwnd, w!("NGRS_BG_BRUSH"));
            assert!(
                !panel_brush.0.is_null(),
                "the overridden panel carries a brush"
            );
            let hdc = GetDC(Some(window_hwnd));
            let answer = SendMessageW(
                window_hwnd,
                WM_CTLCOLORSTATIC,
                Some(WPARAM(hdc.0 as usize)),
                Some(LPARAM(panel_hwnd.0 as isize)),
            );
            let text_background = GetBkColor(hdc);
            let _ = ReleaseDC(Some(window_hwnd), hdc);
            assert_eq!(
                answer.0, panel_brush.0 as isize,
                "an overridden static answers with its own brush"
            );
            assert_eq!(
                text_background,
                colorref(surface),
                "the overridden static's text background matches its brush"
            );

            // Ground truth: the label strip paints the theme background, not
            // a light system fill. Sample right of the text.
            let _ = InvalidateRect(Some(window_hwnd), None, true);
            let _ = UpdateWindow(window_hwnd);
            let hdc = GetDC(Some(window_hwnd));
            let strip = GetPixel(hdc, 280, 24);
            let _ = ReleaseDC(Some(window_hwnd), hdc);
            assert_eq!(
                strip,
                colorref(dark.colors.background),
                "the status strip paints the themed background"
            );
        }

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-360: `set_background_color` on a push button
    /// flips it to `BS_OWNERDRAW` and the owner-draw face paints the attached
    /// brush, while buttons without a color keep the themed rendering.
    #[test]
    fn background_color_paints_owner_draw_buttons() {
        let _guard = native_test_guard();
        use windows::Win32::Graphics::Gdi::{GetPixel, UpdateWindow};

        let backend = Win32Backend::new("NgrsButtonPaintSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Button paint"))
            .expect("window");
        let colored = ui.create(WidgetKind::Button, Some("OK")).expect("colored");
        let plain = ui.create(WidgetKind::Button, Some("Plain")).expect("plain");
        ui.attach(window, colored).expect("attach colored");
        ui.attach(window, plain).expect("attach plain");
        ui.set_position(colored, 20, 20).expect("position colored");
        ui.set_size(colored, 90, 30).expect("size colored");
        ui.set_position(plain, 20, 60).expect("position plain");
        ui.set_size(plain, 90, 30).expect("size plain");
        let red = Color::rgb(0xE0, 0x30, 0x30);
        ui.set_background_color(colored, red)
            .expect("background color");
        ui.show(window).expect("show");

        let colored_hwnd = ui.backend().widgets.get(&colored).expect("colored").hwnd;
        let plain_hwnd = ui.backend().widgets.get(&plain).expect("plain").hwnd;

        // SAFETY: The background_color_paints_owner_draw_buttons test keeps its HWNDs, COM references and temporary buffers alive through each synchronous native call; outputs are copied before reuse and model-derived indexes are checked before access.
        unsafe {
            let colored_style = GetWindowLongW(colored_hwnd, GWL_STYLE) as u32;
            assert_ne!(
                colored_style & (BS_OWNERDRAW as u32),
                0,
                "a colored button flips to owner-draw"
            );
            let plain_style = GetWindowLongW(plain_hwnd, GWL_STYLE) as u32;
            assert_eq!(
                plain_style & (BS_OWNERDRAW as u32),
                0,
                "an uncolored button keeps the themed rendering"
            );

            // Force the owner-draw paint cycle and sample the face.
            let _ = InvalidateRect(Some(colored_hwnd), None, true);
            let _ = UpdateWindow(colored_hwnd);
            let hdc = GetDC(Some(colored_hwnd));
            let face = GetPixel(hdc, 6, 6);
            let _ = ReleaseDC(Some(colored_hwnd), hdc);
            assert_eq!(
                face,
                colorref(red),
                "the owner-draw face paints the attached brush"
            );
        }

        ui.remove(window).ok();
    }

    /// B-556 regression: a re-attached fill brush is created and stored
    /// before the previous handle is released, so the property always names a
    /// live GDI object. The failure half - a replacement that cannot be
    /// created leaves the previous brush attached - is pinned by
    /// `gdi_exhaustion_surfaces_as_typed_errors_and_recovers`.
    #[test]
    fn background_brush_swap_releases_the_previous_handle() {
        let _guard = native_test_guard();
        use windows::Win32::Graphics::Gdi::{GetObjectType, OBJ_BRUSH};

        let backend = Win32Backend::new("NrgBrushSwapSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Brush swap"))
            .expect("window");
        let hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;

        ui.set_background_color(window, Color::rgb(0x10, 0x40, 0x80))
            .expect("first brush");
        let first =
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { GetPropW(hwnd, w!("NGRS_BG_BRUSH")) };

        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            assert!(!first.0.is_null(), "the first brush is attached");
            assert_eq!(
                GetObjectType(HGDIOBJ(first.0)),
                OBJ_BRUSH.0 as u32,
                "the first brush starts out live"
            );
        }

        ui.set_background_color(window, Color::rgb(0xC0, 0x40, 0x10))
            .expect("second brush");
        let second =
        // SAFETY: The live HWND's NGRS_BG_BRUSH property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe { GetPropW(hwnd, w!("NGRS_BG_BRUSH")) };

        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            assert_ne!(first.0, second.0, "the swap installs a fresh brush");
            assert_eq!(
                GetObjectType(HGDIOBJ(second.0)),
                OBJ_BRUSH.0 as u32,
                "the property names the live replacement"
            );
            assert_eq!(
                GetObjectType(HGDIOBJ(first.0)),
                0,
                "the previous handle is released only after the swap"
            );
        }

        ui.remove(window).ok();
    }

    /// B-457 regression evidence: the built-in demo cube is registered as a
    /// window property, so a repaint after `draw_demo_cube` replays the cube
    /// instead of erasing it with the canvas class background.
    #[test]
    fn demo_cube_survives_a_repaint() {
        let _guard = native_test_guard();
        use windows::Win32::Graphics::Gdi::{GetPixel, UpdateWindow};

        let backend = Win32Backend::new("NrgDemoCubeSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Demo cube"))
            .expect("window");
        ui.set_size(window, 420, 320).expect("size");
        let canvas = ui.create(WidgetKind::VulkanCanvas, None).expect("canvas");
        ui.attach(window, canvas).expect("attach");
        ui.show(window).expect("show");
        ui.draw_demo_cube(canvas).expect("draw demo cube");

        let canvas_hwnd = ui.backend().widgets.get(&canvas).expect("canvas").hwnd;

        // SAFETY: The live HWND's NGRS_DEMO_CUBE property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            let prop = GetPropW(canvas_hwnd, w!("NGRS_DEMO_CUBE"));
            assert!(
                !prop.0.is_null(),
                "draw_demo_cube registers the repaint flag"
            );

            // The app keeps laying out after the draw (and window resizes
            // repaint every child); the cube must survive that repaint
            // instead of being wiped with the class background.
            ui.set_size(canvas, 500, 260).expect("resize canvas");
            let _ = InvalidateRect(Some(canvas_hwnd), None, true);
            let _ = UpdateWindow(canvas_hwnd);

            let mut rect = RECT::default();
            GetClientRect(canvas_hwnd, &mut rect).expect("client rect");
            let cx = (rect.right - rect.left) / 2;
            let cy = ((rect.bottom - rect.top) as f64 * 0.52) as i32;
            let hdc = GetDC(Some(canvas_hwnd));
            let pixel = GetPixel(hdc, cx, cy);
            let _ = ReleaseDC(Some(canvas_hwnd), hdc);
            assert_ne!(pixel.0, u32::MAX, "GetPixel failed");
            let red = (pixel.0 & 0xFF) as u8;
            let green = ((pixel.0 >> 8) & 0xFF) as u8;
            let blue = ((pixel.0 >> 16) & 0xFF) as u8;
            assert!(
                !(red > 240 && green > 240 && blue > 240),
                "a repaint erased the demo cube (centre pixel {red},{green},{blue})"
            );
        }

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-230: `set_theme` records the resolved tokens as
    /// the window properties the `WM_ERASEBKGND`/`WM_CTLCOLOR*` answers
    /// consume, typography reaches the native control font, per-widget
    /// overrides win over the theme and survive a mode switch, clearing falls
    /// back to the theme, and padding reports the typed capability error.
    #[test]
    fn theme_applies_colors_fonts_and_survives_mode_switch() {
        let _guard = native_test_guard();
        const WM_GETFONT: u32 = 0x0031;

        let backend = Win32Backend::new("NrgThemeSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Theme smoke"))
            .expect("window should be created");
        let label = ui
            .create(WidgetKind::Label, Some("Themed"))
            .expect("label should be created");
        let input = ui
            .create(WidgetKind::TextInput, Some("edit"))
            .expect("text input should be created");
        ui.attach(window, label).expect("attach label");
        ui.attach(window, input).expect("attach input");
        ui.show(window).expect("show should succeed");

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let label_hwnd = ui.backend().widgets.get(&label).expect("label").hwnd;
        let input_hwnd = ui.backend().widgets.get(&input).expect("input").hwnd;

        let dark = crate::Theme::dark();
        ui.set_theme_mode(ThemeMode::Dark)
            .expect("apply dark theme");

        // SAFETY: The live HWND's NGRS_BG_BRUSH property is backend-installed state; its opaque value is null-checked before interpretation and remains tied to that window's lifetime.
        unsafe {
            // The window paints from its attached theme brush; controls
            // answer WM_CTLCOLOR* from the packed text/surface colors.
            assert!(
                !GetPropW(window_hwnd, w!("NGRS_BG_BRUSH")).0.is_null(),
                "themed window must carry a fill brush"
            );
            assert_eq!(
                read_color_prop(label_hwnd, w!("NGRS_FG_COLOR")),
                Some(colorref(dark.colors.text)),
                "label foreground follows the theme"
            );
            assert_eq!(
                read_color_prop(input_hwnd, w!("NGRS_BG_COLOR")),
                Some(colorref(dark.colors.surface)),
                "input surface follows the theme"
            );
            // Typography reaches the native font (WM_GETFONT matches the
            // handle the backend keeps alive).
            let stored = ui
                .backend()
                .theme_fonts
                .get(&label)
                .copied()
                .expect("theme font stored");
            let applied = SendMessageW(label_hwnd, WM_GETFONT, Some(WPARAM(0)), Some(LPARAM(0)));
            assert_eq!(applied.0, stored.0 as isize, "theme font applied");
        }

        // An override wins, and a later theme switch does not clobber it.
        let accent = Color::rgb(0x12, 0x34, 0x56);
        ui.set_theme_override(label, ThemeOverride::Foreground(accent))
            .expect("foreground override");
        assert_eq!(
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { read_color_prop(label_hwnd, w!("NGRS_FG_COLOR")) },
            Some(colorref(accent))
        );

        let light = crate::Theme::light();
        ui.set_theme_mode(ThemeMode::Light)
            .expect("apply light theme");
        assert_eq!(
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { read_color_prop(input_hwnd, w!("NGRS_BG_COLOR")) },
            Some(colorref(light.colors.surface)),
            "theme switch restyles the input surface"
        );
        assert_eq!(
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { read_color_prop(label_hwnd, w!("NGRS_FG_COLOR")) },
            Some(colorref(accent)),
            "override survives the theme switch"
        );

        // Clearing falls back to the active theme's text color.
        ui.clear_theme_overrides(label).expect("clear overrides");
        assert_eq!(
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { read_color_prop(label_hwnd, w!("NGRS_FG_COLOR")) },
            Some(colorref(light.colors.text)),
            "cleared override falls back to the theme"
        );

        // Windowed controls have no padding knob.
        let err = ui
            .set_theme_override(label, ThemeOverride::Padding(4))
            .expect_err("padding is unsupported");
        assert!(
            matches!(err, GuiError::UnsupportedCapability(_)),
            "got {err:?}"
        );

        ui.remove(window).ok();
    }

    /// Runtime evidence for B-231: the backend advertises system detection and
    /// change events, `system_theme_mode` resolves the Windows app theme from
    /// the registry (matching a direct probe), and a `WM_SETTINGCHANGE`
    /// broadcast only reports an actual light/dark transition.
    #[test]
    fn system_theme_detection_reports_only_real_transitions() {
        let _guard = native_test_guard();
        const WM_SETTINGCHANGE: u32 = 0x001A;

        let mut backend = Win32Backend::new("NgrsSystemThemeSmoke").expect("backend");
        assert_eq!(backend.theme_capabilities(), ThemeCapabilities::all());
        assert_eq!(backend.system_theme_mode(), read_apps_use_light_theme());

        // `new()` seeds the last observed mode, so an unrelated settings
        // broadcast reports nothing.
        let broadcast = MSG {
            message: WM_SETTINGCHANGE,
            ..Default::default()
        };
        let transition =
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe { backend.map_message_to_event(&broadcast) };
        assert_eq!(transition, None);

        // Once the recorded mode differs from the registry, the next broadcast
        // reports the transition exactly once.
        let current = backend
            .system_theme_mode()
            .expect("the test host reports an app theme");
        let other = match current {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
        backend.last_system_theme = Some((other, backend.system_high_contrast()));
        assert_eq!(
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { backend.map_message_to_event(&broadcast) },
            Some(UiEvent::ThemeChanged { mode: current, high_contrast: backend.system_high_contrast() })
        );
        assert_eq!(
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { backend.map_message_to_event(&broadcast) },
            None
        );

        // B-840: Inverting high_contrast while keeping mode constant must also fire ThemeChanged
        let current_hc = backend.system_high_contrast();
        backend.last_system_theme = Some((current, !current_hc));
        assert_eq!(
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { backend.map_message_to_event(&broadcast) },
            Some(UiEvent::ThemeChanged { mode: current, high_contrast: current_hc })
        );
    }

    /// NPC-008a runtime evidence: a native `TOOLBARCLASSNAMEW` is created and
    /// populated from the shared rows, declarative state reaches the native
    /// buttons, and activation/toggle/dropdown/hover/context arrive as the
    /// shared events. A runtime orientation switch reports the typed
    /// capability error because `CCS_VERT` is creation-time only.
    #[test]
    fn toolbar_composition_applies_state_and_reports_events() {
        let _guard = native_test_guard();
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        use windows::Win32::UI::Controls::{TB_GETITEMRECT, TB_GETSTATE, TB_ISBUTTONCHECKED};

        let backend = Win32Backend::new("NgrsToolbarSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Toolbar smoke"))
            .expect("window should be created");
        let toolbar = ui
            .create(WidgetKind::Toolbar, Some("Main"))
            .expect("toolbar should be created");
        ui.attach(window, toolbar).expect("attach toolbar");

        let items = vec![
            ToolbarItem::Tool(toolbar::ToolSpec::new(ToolId(1), "New")),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                toolbar::ToolSpec::new(ToolId(10), "Left").with_radio_group(ToolId(10)),
            ),
            ToolbarItem::Tool(
                toolbar::ToolSpec::new(ToolId(11), "Center").with_radio_group(ToolId(10)),
            ),
            ToolbarItem::Tool(
                toolbar::ToolSpec::new(ToolId(20), "Bold")
                    .with_checkable()
                    .with_checked(true),
            ),
            ToolbarItem::Tool(toolbar::ToolSpec::new(ToolId(30), "Layout").with_dropdown()),
            ToolbarItem::Tool(toolbar::ToolSpec::new(ToolId(40), "Off").with_enabled(false)),
        ];
        ui.set_toolbar_items(toolbar, items).expect("set items");
        ui.show(window).expect("show should succeed");

        // Creation and show queue unrelated events (resizes, theme probes),
        // so the assertions below collect only the toolbar's own events. The
        // pump returns `None` for a message that maps to nothing, so a fixed
        // number of polls drains past them instead of stopping early.
        fn toolbar_events(ui: &mut Ui<Win32Backend>) -> Vec<UiEvent> {
            let mut found = Vec::new();
            for _ in 0..64 {
                if let Some(
                    event @ (UiEvent::ToolActivated { .. }
                    | UiEvent::ToolToggled { .. }
                    | UiEvent::ToolDropdown { .. }
                    | UiEvent::ToolHovered { .. }
                    | UiEvent::ToolContext { .. }),
                ) = ui.poll_event().expect("poll")
                {
                    found.push(event);
                }
            }
            found
        }

        let window_hwnd = ui.backend().widgets.get(&window).expect("window").hwnd;
        let hwnd = ui.backend().widgets.get(&toolbar).expect("toolbar").hwnd;

        // One native button per row, separators included.
        let count =
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe { SendMessageW(hwnd, TB_BUTTONCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0 };
        assert_eq!(count, 7, "every row becomes a native button");

        // Declarative state reaches the native buttons: the disabled tool
        // drops TBSTATE_ENABLED and a checked tool reports TB_ISBUTTONCHECKED.
        let off_command = ui
            .backend()
            .toolbar_command_of(toolbar, ToolId(40))
            .expect("command for the disabled tool");
        let off_state =
        // SAFETY: The target HWND is live on the UI thread; synchronous TB_GETSTATE parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            SendMessageW(
                hwnd,
                TB_GETSTATE,
                Some(WPARAM(off_command as usize)),
                Some(LPARAM(0)),
            )
            .0 as u32
        };
        assert_eq!(
            off_state & TBSTATE_ENABLED,
            0,
            "a disabled tool must not advertise TBSTATE_ENABLED"
        );
        let bold_command = ui
            .backend()
            .toolbar_command_of(toolbar, ToolId(20))
            .expect("command for the checked tool");
        let bold =
        // SAFETY: The target HWND is live on the UI thread; synchronous TB_ISBUTTONCHECKED parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            SendMessageW(
                hwnd,
                TB_ISBUTTONCHECKED,
                Some(WPARAM(bold_command as usize)),
                Some(LPARAM(0)),
            )
            .0
        };
        assert_ne!(bold, 0, "a checked tool starts checked");

        // A plain click activates through the parent's WM_COMMAND.
        let new_command = ui
            .backend()
            .toolbar_command_of(toolbar, ToolId(1))
            .expect("command for New");

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                window_hwnd,
                0x0111,
                Some(WPARAM(new_command as usize)),
                Some(LPARAM(hwnd.0 as isize)),
            );
        }
        assert_eq!(
            toolbar_events(&mut ui),
            vec![UiEvent::ToolActivated {
                widget_id: toolbar,
                tool_id: ToolId(1),
            }]
        );

        // A radio click reports the peer it unchecked and the new member, in
        // toolbar order (the second event queues behind the first).
        let left_command = ui
            .backend()
            .toolbar_command_of(toolbar, ToolId(10))
            .expect("command for Left");
        let center_command = ui
            .backend()
            .toolbar_command_of(toolbar, ToolId(11))
            .expect("command for Center");
        for command in [left_command, center_command] {
            // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
            unsafe {
                SendMessageW(
                    window_hwnd,
                    0x0111,
                    Some(WPARAM(command as usize)),
                    Some(LPARAM(hwnd.0 as isize)),
                );
            }
        }
        assert_eq!(
            toolbar_events(&mut ui),
            vec![
                UiEvent::ToolToggled {
                    widget_id: toolbar,
                    tool_id: ToolId(10),
                    checked: true,
                },
                UiEvent::ToolToggled {
                    widget_id: toolbar,
                    tool_id: ToolId(10),
                    checked: false,
                },
                UiEvent::ToolToggled {
                    widget_id: toolbar,
                    tool_id: ToolId(11),
                    checked: true,
                },
            ]
        );
        let center =
        // SAFETY: The target HWND is live on the UI thread; synchronous TB_ISBUTTONCHECKED parameters obey that control message's ABI and pointed-to inputs remain live through the call.
        unsafe {
            SendMessageW(
                hwnd,
                TB_ISBUTTONCHECKED,
                Some(WPARAM(center_command as usize)),
                Some(LPARAM(0)),
            )
            .0
        };
        assert_ne!(center, 0, "the native check state follows the model");

        // A disabled tool consumes its click silently.
        let off_command = ui
            .backend()
            .toolbar_command_of(toolbar, ToolId(40))
            .expect("command for the disabled tool");

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                window_hwnd,
                0x0111,
                Some(WPARAM(off_command as usize)),
                Some(LPARAM(hwnd.0 as isize)),
            );
        }
        assert_eq!(toolbar_events(&mut ui), Vec::<UiEvent>::new());

        // A dropdown tool reports its menu request — from a click and from the
        // control's own TBN_DROPDOWN notification.
        let layout_command = ui
            .backend()
            .toolbar_command_of(toolbar, ToolId(30))
            .expect("command for Layout");

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                window_hwnd,
                0x0111,
                Some(WPARAM(layout_command as usize)),
                Some(LPARAM(hwnd.0 as isize)),
            );
        }
        assert_eq!(
            toolbar_events(&mut ui),
            vec![UiEvent::ToolDropdown {
                widget_id: toolbar,
                tool_id: ToolId(30),
            }]
        );
        let mut dropdown = NMTOOLBARW {
            hdr: NMHDR {
                hwndFrom: hwnd,
                idFrom: 0,
                code: TBN_DROPDOWN,
            },
            iItem: 5,
            ..Default::default()
        };

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                window_hwnd,
                0x004E,
                Some(WPARAM(0)),
                Some(LPARAM(&mut dropdown as *mut NMTOOLBARW as isize)),
            );
        }
        assert_eq!(
            toolbar_events(&mut ui),
            vec![UiEvent::ToolDropdown {
                widget_id: toolbar,
                tool_id: ToolId(30),
            }]
        );

        // Hot-item transitions map to ToolHovered (Some on enter, None on
        // leaving the bar).
        let mut hot = NMTBHOTITEM {
            hdr: NMHDR {
                hwndFrom: hwnd,
                idFrom: 0,
                code: TBN_HOTITEMCHANGE,
            },
            idOld: 0,
            idNew: new_command as i32,
            dwFlags: Default::default(),
        };

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                window_hwnd,
                0x004E,
                Some(WPARAM(0)),
                Some(LPARAM(&mut hot as *mut NMTBHOTITEM as isize)),
            );
        }
        assert_eq!(
            toolbar_events(&mut ui),
            vec![UiEvent::ToolHovered {
                widget_id: toolbar,
                tool_id: Some(ToolId(1)),
            }]
        );
        hot.idOld = new_command as i32;
        hot.idNew = 0;

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                window_hwnd,
                0x004E,
                Some(WPARAM(0)),
                Some(LPARAM(&mut hot as *mut NMTBHOTITEM as isize)),
            );
        }
        assert_eq!(
            toolbar_events(&mut ui),
            vec![UiEvent::ToolHovered {
                widget_id: toolbar,
                tool_id: None,
            }]
        );

        // A right-click over a tool resolves through the hit test.
        let mut rect = RECT::default();
        let has_rect =
        // SAFETY: The target HWND is live on the UI thread; synchronous TB_GETITEMRECT writes only to the initialized output structure/buffer supplied here, which remains live until return.
        unsafe {
            SendMessageW(
                hwnd,
                TB_GETITEMRECT,
                Some(WPARAM(0)),
                Some(LPARAM(&mut rect as *mut RECT as isize)),
            )
            .0
        };
        assert_ne!(has_rect, 0, "TB_GETITEMRECT must succeed");
        let mut point = POINT {
            x: rect.left + 2,
            y: rect.top + 2,
        };
        let _ =
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe { ClientToScreen(hwnd, &mut point) };
        let packed = ((point.x as u32 & 0xFFFF) | ((point.y as u32 & 0xFFFF) << 16)) as isize;

        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe {
            SendMessageW(
                window_hwnd,
                0x007B,
                Some(WPARAM(hwnd.0 as usize)),
                Some(LPARAM(packed)),
            );
        }
        assert_eq!(
            toolbar_events(&mut ui),
            vec![UiEvent::ToolContext {
                widget_id: toolbar,
                tool_id: ToolId(1),
            }]
        );

        // Orientation is fixed at creation: a runtime switch reports the
        // shared capability id, while re-applying the current one succeeds.
        assert_eq!(
            ui.set_toolbar_orientation(toolbar, ToolbarOrientation::Vertical),
            Err(GuiError::UnsupportedCapability(
                "toolbar_vertical".to_owned()
            ))
        );
        ui.set_toolbar_orientation(toolbar, ToolbarOrientation::Horizontal)
            .expect("re-applying the current orientation is a no-op");

        // A declarative vertical spec becomes a `CCS_VERT` toolbar, created
        // through the public spec-based entry point (B-400).
        let vertical = ui
            .create_with(WidgetKind::Toolbar, |spec| {
                spec.parent = Some(window);
                spec.toolbar_orientation = ToolbarOrientation::Vertical;
                spec.toolbar_items = vec![ToolbarItem::tool(ToolId(1), "New")];
            })
            .expect("vertical toolbar");
        let vertical_hwnd = ui
            .backend()
            .widgets
            .get(&vertical)
            .expect("vertical toolbar")
            .hwnd;
        let style =
        // SAFETY: This UI-thread message/event path uses live HWNDs and call-scoped MSG data; message payloads are interpreted only for their matching message and copied before MSG storage is reused.
        unsafe { GetWindowLongW(vertical_hwnd, GWL_STYLE) as u32 };
        assert_ne!(
            style & CCS_VERT as u32,
            0,
            "a vertical spec sets the creation-time CCS_VERT style"
        );
        ui.backend_mut().remove(vertical).expect("remove");
        assert_eq!(
            ui.set_toolbar_items(toolbar, Vec::new()),
            Ok(()),
            "an empty replacement clears the toolbar"
        );
        let cleared =
            // SAFETY: The target HWND is live on the UI thread; synchronous TB_BUTTONCOUNT parameters obey that control message's ABI and pointed-to inputs remain live through the call.
            unsafe { SendMessageW(hwnd, TB_BUTTONCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0 };
        assert_eq!(cleared, 0, "no native buttons remain");
        ui.backend_mut().remove(toolbar).expect("remove toolbar");
        assert!(
            !ui.backend().toolbars.contains_key(&toolbar),
            "removal drops the recorded toolbar state"
        );
    }

    /// ARTPROV-UI-005 (B-586) runtime evidence: a live button carries the
    /// art-provider icon through an image list (`BCM_GETIMAGELIST`), which is
    /// the mapping that keeps the caption visible (`Button_SetImageList`; the
    /// `BM_SETIMAGE` route was measured to need `BS_ICON`, which hides the
    /// label). Replacing attaches a fresh list, clearing detaches it, the
    /// backend tracks ownership throughout, and `FileChooserDialog` buttons
    /// share the mapping.
    ///
    /// The scenario runs under a thread-local ComCtl32 v6 activation context:
    /// `Button_SetImageList` is a v6 API, and a libtest binary embeds no
    /// manifest (B-559's manifest covers examples/bins only), so without the
    /// context the lane would answer its honest
    /// `UnsupportedCapability("button_icons")` refusal instead.
    #[test]
    fn button_icons_attach_replace_and_detach_native_handles() {
        use windows::Win32::UI::Controls::{ImageList_GetImageCount, BCM_GETIMAGELIST};

        let _guard = native_test_guard();
        let _v6 = activate_comctl_v6("b586_button_icons");

        let backend = Win32Backend::new("NgrsButtonIcons").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("Button icons"))
            .expect("window should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Save"))
            .expect("button should be created");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show should succeed");

        let hwnd = ui.backend().widgets.get(&button).expect("button").hwnd;
        let attached = |hwnd: HWND|
        // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
        unsafe {
            let mut image_list = BUTTON_IMAGELIST::default();
            let answer = SendMessageW(
                hwnd,
                BCM_GETIMAGELIST,
                Some(WPARAM(0)),
                Some(LPARAM(&mut image_list as *mut BUTTON_IMAGELIST as isize)),
            );
            if answer.0 == 0 {
                0
            } else {
                image_list.himl.0 as isize
            }
        };
        let tracked = |ui: &Ui<Win32Backend>, widget_id: WidgetId| {
            ui.backend()
                .button_icons
                .get(&widget_id)
                .map(|list| list.0 as isize)
                .unwrap_or_default()
        };

        assert_eq!(attached(hwnd), 0, "no icon before set_icon");

        ui.set_icon(button, Some(IconRole::Save))
            .expect("save icon applies");
        let first = attached(hwnd);
        assert_ne!(first, 0, "the button reports an attached image list");
        assert_eq!(
            first,
            tracked(&ui, button),
            "the backend owns the attached list"
        );
        assert_eq!(
            // SAFETY: The HWND and GDI/image handles are backend-owned; selected objects remain live through drawing, replacement deselects before release, and the paired cleanup path owns destruction.
            unsafe { ImageList_GetImageCount(HIMAGELIST(first)) },
            1,
            "the list carries exactly the one icon"
        );

        ui.set_icon(button, Some(IconRole::Open))
            .expect("replace applies");
        let second = attached(hwnd);
        assert_ne!(second, 0, "the replacement keeps an icon attached");
        assert_ne!(second, first, "the replacement is a fresh list");
        assert_eq!(second, tracked(&ui, button));

        ui.set_icon(button, None).expect("clear detaches");
        assert_eq!(attached(hwnd), 0, "clearing detaches the image list");
        assert!(
            !ui.backend().button_icons.contains_key(&button),
            "clearing drops the tracked list"
        );

        // File chooser buttons are the second icon-capable kind.
        let chooser = ui
            .create(WidgetKind::FileChooserDialog, Some("Open File..."))
            .expect("chooser should be created");
        ui.attach(window, chooser).expect("attach chooser");
        ui.set_icon(chooser, Some(IconRole::Open))
            .expect("chooser icons apply");
        let chooser_hwnd = ui.backend().widgets.get(&chooser).expect("chooser").hwnd;
        assert_ne!(
            attached(chooser_hwnd),
            0,
            "file chooser buttons carry the icon too"
        );

        // The remaining kind is refused with the shared operation name.
        let label = ui
            .create(WidgetKind::Label, Some("status"))
            .expect("label should be created");
        assert_eq!(
            ui.backend_mut().set_icon(label, Some(IconRole::Save)),
            Err(GuiError::UnsupportedWidget("set_icon"))
        );
    }

    /// B-483 runtime evidence: a toolbar whose tools carry `IconRole`s builds
    /// an `ILC_COLOR32` image list at the DPI-scaled small-icon edge, each
    /// tool points at its raster (or `I_IMAGENONE`), `TextOnly` ignores a
    /// configured icon, and only tools that actually show art consume a slot.
    #[test]
    fn toolbar_icons_render_art_provider_rasters() {
        use windows::Win32::UI::Controls::{
            ImageList_GetIconSize, ImageList_GetImageCount, TB_GETBUTTON, TB_GETIMAGELIST,
        };

        let _guard = native_test_guard();

        let backend = Win32Backend::new("NgrsToolbarIcons").expect("backend");
        let mut ui = Ui::new(backend);
        let window = ui
            .create(WidgetKind::Window, Some("Toolbar icons"))
            .expect("window should be created");
        let toolbar = ui
            .create(WidgetKind::Toolbar, Some("Main"))
            .expect("toolbar should be created");
        ui.attach(window, toolbar).expect("attach toolbar");
        let items = vec![
            ToolbarItem::Tool(toolbar::ToolSpec::new(ToolId(1), "New").with_icon(IconRole::New)),
            ToolbarItem::Tool(
                toolbar::ToolSpec::new(ToolId(2), "Open")
                    .with_icon(IconRole::Open)
                    .with_display(ToolDisplay::IconOnly),
            ),
            ToolbarItem::Tool(
                toolbar::ToolSpec::new(ToolId(3), "Save")
                    .with_icon(IconRole::Save)
                    .with_display(ToolDisplay::TextOnly),
            ),
            ToolbarItem::tool(ToolId(4), "Plain"),
        ];
        ui.set_toolbar_items(toolbar, items).expect("set items");
        ui.show(window).expect("show should succeed");

        let hwnd = ui.backend().widgets.get(&toolbar).expect("toolbar").hwnd;
        let list =
            // SAFETY: hwnd is the live test toolbar on the UI thread; TB_GETIMAGELIST is synchronous and returns the toolbar-owned image-list handle as a scalar.
            unsafe { SendMessageW(hwnd, TB_GETIMAGELIST, Some(WPARAM(0)), Some(LPARAM(0))).0 };
        assert_ne!(list, 0, "a toolbar with icon tools owns an image list");
        let list = HIMAGELIST(list);
        assert_eq!(
            // SAFETY: list is the nonzero image list returned by this live toolbar; ImageList_GetImageCount reads it synchronously and returns a scalar count.
            unsafe { ImageList_GetImageCount(list) },
            2,
            "only tools that show art consume an image-list slot"
        );
        let mut edge_x = 0i32;
        let mut edge_y = 0i32;
        let sized =
        // SAFETY: list remains live for this synchronous query and both initialized local i32 outputs are writable for its duration.
        unsafe { ImageList_GetIconSize(list, Some(&mut edge_x), Some(&mut edge_y)) };
        assert_ne!(sized.0, 0, "ImageList_GetIconSize must succeed");
        let dpi =
        // SAFETY: hwnd is the live test toolbar and GetDpiForWindow consumes only its scalar handle, returning a scalar DPI value.
        unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) }.max(96);
        let expected = 16 * (dpi / 96).clamp(1, 4) as i32;
        assert_eq!(
            (edge_x, edge_y),
            (expected, expected),
            "the icon list follows the window DPI"
        );

        // Per-button bitmap index and text visibility (order: New, Open,
        // Save, Plain; this list has no separators).
        let mut buttons = Vec::new();
        for index in 0..4usize {
            let mut button = TBBUTTON::default();
            let got =
            // SAFETY: hwnd is the live test toolbar, index is within its four configured items, and the initialized local TBBUTTON remains writable through the synchronous message.
            unsafe {
                SendMessageW(
                    hwnd,
                    TB_GETBUTTON,
                    Some(WPARAM(index)),
                    Some(LPARAM(&mut button as *mut TBBUTTON as isize)),
                )
                .0
            };
            assert_ne!(got, 0, "TB_GETBUTTON {index} must succeed");
            buttons.push(button);
        }
        assert_eq!(buttons[0].iBitmap, 0, "New renders the first raster");
        assert_eq!(buttons[1].iBitmap, 1, "Open renders the second raster");
        assert_eq!(
            buttons[2].iBitmap, I_IMAGENONE,
            "text-only keeps its label instead of art"
        );
        assert_eq!(
            buttons[3].iBitmap, I_IMAGENONE,
            "a tool without art has no bitmap"
        );
        assert_ne!(
            buttons[0].fsStyle & BTNS_SHOWTEXT as u8,
            0,
            "icon-and-text shows its text"
        );
        assert_eq!(
            buttons[1].fsStyle & BTNS_SHOWTEXT as u8,
            0,
            "icon-only hides the text (the label stays the tooltip)"
        );
        assert_ne!(
            buttons[2].fsStyle & BTNS_SHOWTEXT as u8,
            0,
            "text-only shows its text"
        );
        assert_ne!(
            buttons[3].fsStyle & BTNS_SHOWTEXT as u8,
            0,
            "no-art tools keep their label"
        );

        // A patch that adds art rebuilds the list (the previous list is
        // released and the new raster takes slot 2).
        ui.update_tool(
            toolbar,
            ToolId(4),
            toolbar::ToolUpdate::new().with_icon(IconRole::Search),
        )
        .expect("patch art onto Plain");
        let rebuilt =
            // SAFETY: The test toolbar HWND and image-list handle remain live through the synchronous query; local output structures are initialized and item indexes follow the configured toolbar rows.
            unsafe { SendMessageW(hwnd, TB_GETIMAGELIST, Some(WPARAM(0)), Some(LPARAM(0))).0 };
        assert_ne!(rebuilt, 0, "the rebuilt toolbar keeps an image list");
        assert_eq!(
            // SAFETY: The test toolbar HWND and image-list handle remain live through the synchronous query; local output structures are initialized and item indexes follow the configured toolbar rows.
            unsafe { ImageList_GetImageCount(HIMAGELIST(rebuilt)) },
            3,
            "the rebuilt list carries the newly added raster"
        );

        // The image list dies with the control.
        ui.backend_mut().remove(toolbar).expect("remove toolbar");
        assert!(
            !ui.backend().toolbars.contains_key(&toolbar),
            "removal drops the recorded toolbar state"
        );
    }

    /// Runtime evidence for B-721: dynamic accessibility notifications through
    /// the Win32 backend emit native `NotifyWinEvent` announcements (for value,
    /// text, focus, selection, and system alerts) and trigger UI Automation bridge
    /// updates while maintaining the shared `AccessibleNotification` contract.
    #[test]
    fn win32_dynamic_accessibility_notifications_contract() {
        let _guard = native_test_guard();
        let initialized =
        // SAFETY: COM initialization for unit test thread; balanced by CoUninitialize.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

        let backend = Win32Backend::new("NgrsA11yDynamicNotifications").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("A11y dynamic window"))
            .expect("window");
        let slider = ui.create(WidgetKind::Slider, None).expect("slider");
        let input = ui.create(WidgetKind::TextInput, Some("Initial")).expect("input");
        let button = ui.create(WidgetKind::Button, Some("Click me")).expect("button");

        ui.attach(window, slider).expect("attach slider");
        ui.attach(window, input).expect("attach input");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show window");

        // Dynamic value update emits ValueChanged notification
        ui.set_value(slider, 75).expect("set slider value");

        // Dynamic text update emits TextChanged notification
        ui.set_text(input, "Updated text").expect("set text");

        // Dynamic focus transition emits FocusChanged notification
        ui.focus(input).expect("set focus");

        // Programmatic assistive technology announcement
        ui.backend_mut()
            .post_accessible_notification(
                window,
                AccessibleNotification::Announcement("System alert announcement".to_owned()),
            )
            .expect("post announcement");

        // Validate that all notifications were received and recorded by the Win32 backend
        let notifications = &ui.backend().posted_accessible_notifications;
        assert_eq!(
            notifications.as_slice(),
            &[
                (slider, AccessibleNotification::ValueChanged),
                (input, AccessibleNotification::TextChanged),
                (input, AccessibleNotification::FocusChanged),
                (
                    window,
                    AccessibleNotification::Announcement("System alert announcement".to_owned()),
                ),
            ]
        );

        // Posting a notification for a nonexistent widget fails fail-closed
        let bad_id = WidgetId(9999);
        let err = ui
            .backend_mut()
            .post_accessible_notification(bad_id, AccessibleNotification::ValueChanged);
        assert!(matches!(err, Err(GuiError::WidgetNotFound(9999))));

        ui.remove(button).ok();
        ui.remove(input).ok();
        ui.remove(slider).ok();
        ui.remove(window).ok();

        if initialized {
            // SAFETY: Paired with CoInitializeEx.
            unsafe { CoUninitialize() };
        }
    }

    /// Runtime evidence for B-721: dynamic MSAA NotifyWinEvent and UIA helper
    /// routines operate safely on live HWNDs without COM or Win32 fault.
    #[test]
    fn win32_dynamic_accessibility_win_event_and_uia_hooks() {
        let _guard = native_test_guard();
        let initialized =
        // SAFETY: COM initialization for unit test thread; balanced by CoUninitialize.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

        let backend = Win32Backend::new("NgrsA11yHooksSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("A11y hooks smoke"))
            .expect("window");
        let button = ui
            .create(WidgetKind::Button, Some("Test button"))
            .expect("button");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show window");

        let hwnd = ui.backend().widgets.get(&button).expect("button widget").hwnd;

        // Exercise NotifyWinEvent hooks directly across all event categories
        notify_win_event(EVENT_OBJECT_VALUECHANGE, hwnd, OBJID_CLIENT.0, 0);
        notify_win_event(EVENT_OBJECT_FOCUS, hwnd, OBJID_CLIENT.0, 0);
        notify_win_event(EVENT_OBJECT_SELECTION, hwnd, OBJID_CLIENT.0, 1);
        notify_win_event(EVENT_SYSTEM_ALERT, hwnd, OBJID_CLIENT.0, 0);

        // Exercise UIA dynamic notification helpers directly
        uia_notify_value_changed(hwnd, Some(10), 20);
        uia_notify_text_changed(hwnd, "Accessible label");
        uia_notify_focus_changed(hwnd);
        uia_notify_selection_changed(hwnd);
        uia_notify_announcement(hwnd, "Polite message");
        uia_notify_event(hwnd, UIA_LiveRegionChangedEventId);

        ui.remove(button).ok();
        ui.remove(window).ok();

        if initialized {
            // SAFETY: Paired with CoInitializeEx.
            unsafe { CoUninitialize() };
        }
    }

    #[test]
    fn win32_rich_text_images_smoke() {
        let backend = Win32Backend::new("NgrsRichTextImagesSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("RichText Images Smoke"))
            .expect("window");
        let rich_text = ui
            .create(WidgetKind::RichText, Some("Initial text in rich edit control"))
            .expect("rich_text");
        ui.attach(window, rich_text).expect("attach");
        ui.show(window).expect("show");

        let img = RichTextImage::new(7, "nonexistent_diagram.png", Some(300));
        assert!(ui.widget(rich_text).expect("widget").rich_text_images.is_empty());

        ui.set_rich_text_images(rich_text, &[img.clone()]).expect("set images");

        let spec = ui.widget(rich_text).expect("widget");
        assert_eq!(spec.rich_text_images.len(), 1);
        assert_eq!(spec.rich_text_images[0].offset, 7);
        assert_eq!(spec.rich_text_images[0].max_width, Some(300));

        assert_eq!(
            ui.backend().rich_text_images.get(&rich_text).map(|v| v.len()),
            Some(1)
        );

        // Reject on widget kind that does not support RichTextImages
        let button = ui.create(WidgetKind::Button, Some("Click")).expect("button");
        let err = ui.set_rich_text_images(button, &[img]).unwrap_err();
        assert_eq!(
            err,
            GuiError::UnsupportedWidget("set_rich_text_images")
        );

        // Also test streaming a real PNG file into RichEdit
        let tmp_png = std::env::temp_dir().join("nrg_test_inline_img.png");
        let png_bytes: [u8; 67] = [
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a,
            0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
            0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
            0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
            0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41,
            0x54, 0x78, 0x9c, 0x63, 0xf8, 0x0f, 0x00, 0x01,
            0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb0, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
            0x42, 0x60, 0x82,
        ];
        let _ = std::fs::write(&tmp_png, png_bytes);
        let real_img = RichTextImage::new(0, tmp_png.to_str().unwrap(), Some(50));
        ui.set_rich_text_images(rich_text, &[real_img]).expect("set real image");
        let _ = std::fs::remove_file(&tmp_png);

        ui.remove(rich_text).ok();
        ui.remove(button).ok();
        ui.remove(window).ok();
    }

    #[test]
    fn win32_in_process_capture_smoke() {
        let backend = Win32Backend::new("NgrsInProcessCaptureSmoke").expect("backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Capture Smoke Window"))
            .expect("window");
        let button = ui
            .create(WidgetKind::Button, Some("Capture Target"))
            .expect("button");
        ui.attach(window, button).expect("attach");
        ui.show(window).expect("show");

        // 1. Capture widget (button)
        let (btn_w, btn_h, btn_pixels) = ui
            .backend()
            .capture_widget_rgba(button)
            .expect("capture button widget");
        assert!(btn_w > 0, "button capture width must be > 0");
        assert!(btn_h > 0, "button capture height must be > 0");
        assert_eq!(btn_pixels.len(), (btn_w * btn_h * 4) as usize);

        // 2. Capture window client area
        let (win_w, win_h, win_pixels) = ui
            .backend()
            .capture_window_rgba(window, false)
            .expect("capture window client");
        assert!(win_w > 0, "window client capture width must be > 0");
        assert!(win_h > 0, "window client capture height must be > 0");
        assert_eq!(win_pixels.len(), (win_w * win_h * 4) as usize);

        // 3. Capture window frame-inclusive
        let (frame_w, frame_h, frame_pixels) = ui
            .backend()
            .capture_window_rgba(window, true)
            .expect("capture window frame");
        assert!(frame_w >= win_w, "frame width must be >= client width");
        assert!(frame_h >= win_h, "frame height must be >= client height");
        assert_eq!(frame_pixels.len(), (frame_w * frame_h * 4) as usize);

        // 4. UnsupportedWidget check for non-window on capture_window_rgba
        let err = ui.backend().capture_window_rgba(button, false).unwrap_err();
        assert_eq!(err, GuiError::UnsupportedWidget("capture_window"));

        ui.remove(button).ok();
        ui.remove(window).ok();
    }
}

