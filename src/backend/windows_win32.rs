#![cfg(all(target_os = "windows", feature = "windows-backend"))]

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::mem::size_of;
use std::path::PathBuf;
use std::ptr::null_mut;

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    GetLastError, COLORREF, HANDLE, HGLOBAL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetDC,
    GetStockObject, InvalidateRect, LineTo, MoveToEx, Polygon, Rectangle, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, TextOutW, BACKGROUND_MODE, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, FW_NORMAL, HBRUSH, HDC, HGDIOBJ, NULL_BRUSH,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{
    TOOLTIPS_CLASSW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ACTIVATE, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH,
    TTM_SETTOOLINFOW, TTS_ALWAYSTIP, TTTOOLINFOW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetAsyncKeyState, ReleaseCapture, SetCapture,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallWindowProcW, CreateMenu, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, DrawMenuBar, GetClientRect, GetMessageW, GetParent, GetPropW,
    GetWindowLongPtrW, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW, LoadCursorW,
    MessageBoxW, PeekMessageW, PostMessageW, PostQuitMessage, PostThreadMessageW, RegisterClassW,
    SendMessageW, SetMenu, SetParent, SetPropW, SetWindowLongPtrW, SetWindowLongW, SetWindowPos,
    SetWindowTextW, ShowWindow, TrackPopupMenu, TranslateMessage, BM_CLICK, BM_SETCHECK,
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, ES_AUTOVSCROLL, ES_MULTILINE, GWLP_WNDPROC, GWL_STYLE,
    HMENU, IDC_ARROW, IDYES, LBS_NOTIFY, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION,
    MB_ICONWARNING, MB_OK, MB_YESNO, MF_STRING, MSG, PM_NOREMOVE, PM_REMOVE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW, WNDPROC, WS_BORDER,
    WS_CHILD, WS_HSCROLL, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::error::{GuiError, GuiResult};
use crate::{
    AlertLevel, Backend, CanvasPrimitive, CanvasScene, Color, ContainerDirection, MenuId,
    MenuItemId, UiEvent, VulkanCanvasHandle, WidgetId, WidgetKind, WidgetSpec,
};

const CF_UNICODETEXT_FORMAT: u32 = 13;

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

fn serialize_data_grid_rows(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|row| row.join("\t"))
        .collect::<Vec<String>>()
        .join("\n")
}

const BM_GETCHECK: u32 = 0x00F0;
const BST_UNCHECKED: usize = 0;
const BST_CHECKED: usize = 1;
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
    tooltips: HashMap<WidgetId, String>,
    tooltip_controls: HashMap<WidgetId, HWND>,
    menus: HashMap<MenuId, HMENU>,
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
                tooltips: HashMap::new(),
                tooltip_controls: HashMap::new(),
                menus: HashMap::new(),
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

    #[allow(dead_code)]
    fn preferred_size(&self, widget_id: WidgetId) -> GuiResult<(i32, i32)> {
        if let Some(size) = self.explicit_sizes.get(&widget_id).copied() {
            return Ok((size.0.max(1), size.1.max(1)));
        }

        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if !matches!(
            widget.kind,
            WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
        ) {
            return Ok(Self::default_widget_size(widget.kind));
        }

        let children = self
            .child_order
            .get(&widget_id)
            .cloned()
            .unwrap_or_default();
        if children.is_empty() {
            return Ok((0, 0));
        }

        let direction = self
            .container_directions
            .get(&widget_id)
            .copied()
            .unwrap_or(ContainerDirection::Vertical);

        let mut width = 0;
        let mut height = 0;
        for child_id in children {
            let (child_width, child_height) = self.preferred_size(child_id)?;
            match direction {
                ContainerDirection::Vertical => {
                    width = width.max(child_width);
                    height += child_height;
                }
                ContainerDirection::Horizontal => {
                    width += child_width;
                    height = height.max(child_height);
                }
            }
        }

        Ok((width.max(1), height.max(1)))
    }

    fn reflow_from(&mut self, _widget_id: WidgetId) -> GuiResult<()> {
        Ok(())
    }

    #[allow(dead_code)]
    fn reflow_children(&mut self, _parent_id: WidgetId) -> GuiResult<()> {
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

    if msg == WM_COMMAND {
        let parent = GetParent(hwnd).unwrap_or(HWND(null_mut()));
        if !parent.0.is_null() {
            SendMessageW(parent, msg, Some(wparam), Some(lparam));
            return LRESULT(0);
        }

        let _ = PostMessageW(Some(hwnd), WM_BRIDGED_COMMAND, wparam, lparam);
        return LRESULT(0);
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
        if GetParent(hwnd).unwrap_or(HWND(null_mut())).0.is_null() {
            PostQuitMessage(0);
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

impl Backend for Win32Backend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        let text_owned = spec.text.clone().unwrap_or_default();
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
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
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
                    WS_CHILD | WS_VISIBLE,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Slider => (
                    w!("EDIT"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::SpinBox => (
                    w!("EDIT"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Separator => (
                    w!("STATIC"),
                    WS_CHILD | WS_VISIBLE,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Tabs => (
                    w!("STATIC"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::Image => (
                    w!("STATIC"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::DatePicker => (
                    w!("EDIT"),
                    WS_CHILD | WS_VISIBLE | WS_BORDER,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::LinkLabel => (
                    w!("BUTTON"),
                    WS_CHILD | WS_VISIBLE,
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
                    WS_CHILD | WS_VISIBLE,
                    self.parent_hwnd(spec.parent)?,
                    spec.position.map(|value| value.0).unwrap_or(0),
                    spec.position.map(|value| value.1).unwrap_or(0),
                    640,
                    480,
                ),
                WidgetKind::ComboBox => (
                    w!("COMBOBOX"),
                    WS_CHILD | WS_VISIBLE,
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

            self.widgets.insert(
                spec.id,
                NativeWidget {
                    hwnd,
                    kind: spec.kind,
                },
            );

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

        let display_text = if let Some(value) = shortcut {
            format!("{text}\t{value}")
        } else {
            text.to_owned()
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
        let text_w = to_wide(text);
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
        if widget.kind == WidgetKind::ProgressBar {
            unsafe {
                const PBM_SETPOS: u32 = 0x0402;
                SendMessageW(
                    widget.hwnd,
                    PBM_SETPOS,
                    Some(WPARAM(value.max(0) as usize)),
                    Some(LPARAM(0)),
                );
            }
        } else {
            let value_w = to_wide(&value.to_string());
            unsafe {
                SetWindowTextW(widget.hwnd, PCWSTR(value_w.as_ptr()))
                    .map_err(|e| GuiError::Backend(e.to_string()))?;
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

        unsafe {
            SetWindowPos(
                widget.hwnd,
                Some(HWND(null_mut())),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        self.explicit_sizes.insert(widget_id, (width, height));
        self.reflow_from(widget_id)?;
        if let Some(parent_id) = self.widget_parents.get(&widget_id).copied() {
            self.reflow_from(parent_id)?;
        }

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

        self.explicit_positions.insert(widget_id, (x, y));
        if let Some(parent_id) = self.widget_parents.get(&widget_id).copied() {
            self.reflow_from(parent_id)?;
        }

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

        self.image_sources.insert(widget_id, source.to_owned());
        let text_w = to_wide(source);
        unsafe {
            SetWindowTextW(widget.hwnd, PCWSTR(text_w.as_ptr()))
                .map_err(|e| GuiError::Backend(e.to_string()))?;
        }
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if widget.kind != WidgetKind::DatePicker {
            return Err(GuiError::UnsupportedWidget("set_date_value"));
        }

        self.date_values.insert(widget_id, iso_date.to_owned());
        let text_w = to_wide(iso_date);
        unsafe {
            SetWindowTextW(widget.hwnd, PCWSTR(text_w.as_ptr()))
                .map_err(|e| GuiError::Backend(e.to_string()))?;
        }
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
            let _ = DestroyWindow(hwnd);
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
        Ok(())
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        unsafe {
            let _ = EnableWindow(widget.hwnd, enabled);
        }
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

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

unsafe fn populate_combo_box(hwnd: HWND, spec: &WidgetSpec) {
    const CB_ADDSTRING: u32 = 0x0143;
    const CB_SETCURSEL: u32 = 0x014E;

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
            WidgetKind::DatePicker if notification_code == EN_CHANGE => {
                Some(UiEvent::DateChanged {
                    widget_id,
                    iso_date: window_text(source_hwnd),
                })
            }
            WidgetKind::TextArea if notification_code == EN_CHANGE => Some(UiEvent::TextChanged {
                widget_id,
                text: window_text(source_hwnd),
            }),
            WidgetKind::Slider if notification_code == EN_CHANGE => {
                let value = window_text(source_hwnd).trim().parse::<i32>().unwrap_or(0);
                Some(UiEvent::ValueChanged { widget_id, value })
            }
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
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}
