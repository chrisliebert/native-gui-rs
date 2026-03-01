#![cfg(all(target_os = "windows", feature = "windows-backend"))]

use std::collections::HashMap;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, LoadCursorW, PostQuitMessage,
    RegisterClassW, SendMessageW, SetWindowTextW, ShowWindow, TranslateMessage, UpdateWindow,
    BM_SETCHECK, BST_CHECKED, BST_UNCHECKED, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, HMENU,
    IDC_ARROW, MSG, SW_SHOW, WINDOW_EX_STYLE, WNDCLASSW, WS_BORDER, WS_CHILD, WS_OVERLAPPEDWINDOW,
    WS_VISIBLE,
};

use crate::error::{GuiError, GuiResult};
use crate::{Backend, WidgetId, WidgetKind, WidgetSpec};

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Clone, Copy)]
struct NativeWidget {
    hwnd: HWND,
    kind: WidgetKind,
}

pub struct Win32Backend {
    widgets: HashMap<WidgetId, NativeWidget>,
    hinstance: HINSTANCE,
    class_name: Vec<u16>,
}

impl Win32Backend {
    pub fn new(class_name: &str) -> GuiResult<Self> {
        unsafe {
            let hinstance = GetModuleHandleW(None).map_err(|e| GuiError::Backend(e.to_string()))?;
            let class_name_w = to_wide(class_name);
            let cursor = LoadCursorW(None, IDC_ARROW).map_err(|e| GuiError::Backend(e.to_string()))?;

            let wc = WNDCLASSW {
                hCursor: cursor,
                hInstance: hinstance,
                lpszClassName: PCWSTR(class_name_w.as_ptr()),
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(window_proc),
                hbrBackground: HBRUSH(16),
                ..Default::default()
            };

            let atom = RegisterClassW(&wc);
            if atom == 0 {
                let err = GetLastError();
                if err.0 != 1410 {
                    return Err(GuiError::Backend(format!("RegisterClassW failed: {}", err.0)));
                }
            }

            Ok(Self {
                widgets: HashMap::new(),
                hinstance,
                class_name: class_name_w,
            })
        }
    }

    pub fn run_message_loop() -> GuiResult<()> {
        unsafe {
            let mut msg = MSG::default();
            loop {
                let result = GetMessageW(&mut msg, HWND(0), 0, 0).0;
                if result == -1 {
                    return Err(GuiError::Backend("GetMessageW failed".to_owned()));
                }
                if result == 0 {
                    break;
                }
                TranslateMessage(&msg);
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
    const WM_DESTROY: u32 = 0x0002;
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

impl Backend for Win32Backend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        let text_owned = spec.text.clone().unwrap_or_default();
        let text_w = to_wide(&text_owned);

        unsafe {
            let (class_ptr, style, parent) = match spec.kind {
                WidgetKind::Window => (
                    PCWSTR(self.class_name.as_ptr()),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    HWND(0),
                ),
                WidgetKind::Container => (w!("STATIC"), WS_CHILD | WS_VISIBLE, self.parent_hwnd(spec.parent)?),
                WidgetKind::Label => (w!("STATIC"), WS_CHILD | WS_VISIBLE, self.parent_hwnd(spec.parent)?),
                WidgetKind::Button => (w!("BUTTON"), WS_CHILD | WS_VISIBLE, self.parent_hwnd(spec.parent)?),
                WidgetKind::TextInput => (w!("EDIT"), WS_CHILD | WS_VISIBLE | WS_BORDER, self.parent_hwnd(spec.parent)?),
                WidgetKind::Checkbox => (w!("BUTTON"), WS_CHILD | WS_VISIBLE, self.parent_hwnd(spec.parent)?),
                WidgetKind::ComboBox => (w!("COMBOBOX"), WS_CHILD | WS_VISIBLE, self.parent_hwnd(spec.parent)?),
                WidgetKind::ProgressBar => (w!("msctls_progress32"), WS_CHILD | WS_VISIBLE, self.parent_hwnd(spec.parent)?),
            };

            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_ptr,
                PCWSTR(text_w.as_ptr()),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                640,
                480,
                parent,
                HMENU(0),
                self.hinstance,
                None,
            );

            if hwnd.0 == 0 {
                return Err(GuiError::Backend("CreateWindowExW failed".to_owned()));
            }

            self.widgets.insert(
                spec.id,
                NativeWidget {
                    hwnd,
                    kind: spec.kind,
                },
            );
        }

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
        if widget.kind != WidgetKind::Checkbox {
            return Err(GuiError::UnsupportedWidget("set_checked"));
        }

        unsafe {
            let state = if checked { BST_CHECKED } else { BST_UNCHECKED };
            SendMessageW(widget.hwnd, BM_SETCHECK, WPARAM(state.0 as usize), LPARAM(0));
        }
        Ok(())
    }

    fn add_child(&mut self, _parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&child) {
            return Err(GuiError::WidgetNotFound(child.0));
        }
        Ok(())
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        unsafe {
            ShowWindow(widget.hwnd, SW_SHOW);
            UpdateWindow(widget.hwnd).map_err(|e| GuiError::Backend(e.to_string()))?;
        }

        Ok(())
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
            Ok(HWND(0))
        }
    }
}
