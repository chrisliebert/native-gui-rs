//! Win32 system tray (notification-area) service (CAP-006, B-979).
//!
//! Implements the portable tray contract landed by B-957 (see
//! [`native_gui_core::tray`]) on the Win32 shell notification API:
//! `Shell_NotifyIconW` with a `NOTIFYICONDATAW` payload addressed at a lazily
//! created hidden top-level host window. The host window is what the shell
//! targets with callback messages and what receives the `TaskbarCreated`
//! broadcast when Explorer restarts.
//!
//! Event mapping onto the existing portable [`UiEvent`]s:
//!
//! | Shell notification | Portable event |
//! |---|---|
//! | `NIN_SELECT`, `NIN_KEYSELECT`, `WM_LBUTTONUP` | [`UiEvent::Clicked`] for `WidgetId(tray_icon_id)` |
//! | `WM_LBUTTONDBLCLK` | [`UiEvent::Activated`] for `WidgetId(tray_icon_id)` |
//! | `WM_CONTEXTMENU` with a bound menu | native popup, then [`UiEvent::MenuItemSelected`] |
//!
//! A secondary click on an icon without a bound [`MenuId`] reports no event,
//! matching the GTK StatusNotifierItem backend, which ignores
//! `SecondaryActivate`; a click that a bound context menu consumes is never
//! duplicated (CAP-006 section 4.2). The tray icon is not a `WidgetId` and
//! never enters the layout tree (CAP-006 section 4.1).
//!
//! Explorer-restart recovery: `TaskbarCreated` is registered once per process
//! and the host window answers the broadcast by re-issuing `NIM_ADD` for every
//! cached [`TrayIconSpec`] state, so an icon reappears without application
//! involvement (CAP-006 section 5.1).

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::OnceLock;

use crate::lazy_dll::Shell_NotifyIconW;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_STATE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NIM_SETVERSION, NIN_SELECT, NIS_HIDDEN, NOTIFYICONDATAW, NOTIFYICONDATAW_0,
    NOTIFYICON_VERSION_4, NOTIFY_ICON_STATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, FindWindowW,
    GetCursorPos, GetIconInfo, IsWindow, LoadIconW, PostMessageW, RegisterWindowMessageW,
    SetForegroundWindow, TrackPopupMenuEx, HICON, HMENU, ICONINFO, IDI_APPLICATION, MSG,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL, WS_EX_TOOLWINDOW, WS_POPUP,
};

use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::{MenuId, TrayIconId, TrayIconSpec, UiEvent, WidgetId};

use crate::{creation_failure, seed_creation_sentinel, to_wide, windows_error_from, Win32Backend};

/// Window class of the hidden host window that receives tray callbacks (B-979).
pub(crate) const TRAY_HOST_CLASS: &str = "NativeGuiTrayHost";

/// Shell callback message for every tray icon of this backend.
///
/// The shell sends this message to the icon's host window with the click
/// coordinates in `wParam` and the version-4 `(id << 16) | notification`
/// packing in `lParam`.
pub(crate) const WM_TRAY_CALLBACK: u32 = 0x8030;

/// Backend-bridged copy of a tray callback, observed by the event pump with the
/// owning `&mut Win32Backend` live (same hop as the other bridged messages).
pub(crate) const WM_BRIDGED_TRAY_EVENT: u32 = 0x8031;

/// Backend-bridged `TaskbarCreated` broadcast (Explorer restart recovery).
pub(crate) const WM_BRIDGED_TASKBAR_CREATED: u32 = 0x8032;

const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_CONTEXTMENU: u32 = 0x007B;

/// `NIN_KEYSELECT` (1025): the shell's keyboard-invocation notification, which
/// the `windows` crate does not export at 0.62.
const NIN_KEYSELECT: u32 = 1025;

/// Native state of one active tray icon (CAP-006, B-979): the Win32 mirror of
/// the GTK backend's `NativeTrayState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeTrayState {
    pub id: TrayIconId,
    pub tooltip: String,
    pub menu: Option<MenuId>,
    pub visible: bool,
    pub icon_bytes: Option<Vec<u8>>,
}

/// Icon art backing one tray icon.
///
/// The shell owns a copy of whatever `HICON` the backend hands it, so the
/// backend keeps the handle (and, for icons it rasterized itself, the bitmaps
/// behind it) alive until the icon is deleted from the shell.
#[derive(Debug)]
pub(crate) struct TrayIconArt {
    handle: HICON,
    /// `Some` when this backend created the handle from raw bytes and is
    /// therefore responsible for destroying it; the shared system application
    /// icon used as a fallback is never destroyed.
    owned: Option<(HBITMAP, HBITMAP)>,
}

impl TrayIconArt {
    /// The shared application icon used when a spec carries no raw bytes.
    fn stock() -> Option<Self> {
        // SAFETY: `LoadIconW(None, IDI_APPLICATION)` loads the process-wide shared application icon; the returned handle is borrowed, never destroyed by this backend, and is stored only for the shell to copy.
        let icon = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or(HICON(null_mut()));
        (!icon.is_invalid()).then_some(Self {
            handle: icon,
            owned: None,
        })
    }

    /// Rasterizes straight RGBA8 bytes into a premultiplied-BGRA Win32 icon
    /// (CAP-006 section 4.3).
    ///
    /// The byte buffer is a square, top-down, 4-bytes-per-pixel image: the
    /// portable [`TrayIconSpec`] carries no separate dimensions, so the edge
    /// length is derived from the buffer and anything that is not a whole
    /// square of pixels is rejected with the contract's typed error.
    pub(crate) fn from_rgba(bytes: &[u8]) -> GuiResult<Self> {
        if !bytes.len().is_multiple_of(4) {
            return Err(GuiError::Backend("Invalid tray icon dimensions".to_owned()));
        }
        let Some(side) = square_side(bytes.len() / 4) else {
            return Err(GuiError::Backend("Invalid tray icon dimensions".to_owned()));
        };
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            // A negative height selects a top-down DIB, matching RGBA row
            // order; the shell expects icon bitmaps in that order.
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO {
            bmiHeader: header,
            ..Default::default()
        };
        let mut bits: *mut c_void = null_mut();
        // SAFETY: `info` is a fully initialized 32-bpp BI_RGB header for a top-down bitmap and `bits` is a local out-parameter that stays live for this call; no pointer outlives the call.
        let color = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }
            .map_err(|error| windows_error_from("CreateDIBSection", &error))?;
        if bits.is_null() {
            // SAFETY: `color` is the live bitmap just returned by `CreateDIBSection` and is not referenced anywhere else yet.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(color.0));
            }
            return Err(GuiError::Backend(
                "CreateDIBSection returned no pixel storage".to_owned(),
            ));
        }
        // SAFETY: a successful 32-bpp DIB section points `bits` at exactly `width * height * 4` writable bytes, which is `bytes.len()` because `side` is the square root of the pixel count.
        let pixels = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), bytes.len()) };
        for (source, target) in
            std::iter::zip(bytes.as_chunks::<4>().0, pixels.as_chunks_mut::<4>().0)
        {
            let alpha = source[3] as u32;
            // Premultiplied BGRA out: Win32 alpha-blends 32-bpp icon bitmaps
            // and expects premultiplied channels.
            target[0] = premultiply(source[2], alpha);
            target[1] = premultiply(source[1], alpha);
            target[2] = premultiply(source[0], alpha);
            target[3] = source[3];
        }
        // 1-bpp AND mask: all-zero scan lines let the color bitmap's
        // alpha channel decide every pixel. 1-bpp scan lines are WORD aligned.
        let mask_stride = (side as usize).div_ceil(16) * 2;
        let mask_bits = vec![0u8; mask_stride * side as usize];
        let mask_ptr = mask_bits.as_ptr().cast::<c_void>();
        // SAFETY: `mask_ptr` points at one WORD-aligned, zeroed scan line per row as `CreateBitmap` expects for a `side` x `side` 1-bpp bitmap, and the buffer outlives the synchronous call (the system copies the bits).
        let mask = unsafe { CreateBitmap(side, side, 1, 1, Some(mask_ptr)) };
        if mask.is_invalid() {
            // SAFETY: reads the calling thread's error slot immediately after the failed `CreateBitmap` call and before any other API.
            let code = unsafe { GetLastError().0 };
            // SAFETY: `color` is the live bitmap created above and is not shared.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(color.0));
            }
            return Err(creation_failure("CreateBitmap", code));
        }
        let icon_info = ICONINFO {
            fIcon: windows::core::BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        // SAFETY: `icon_info` references the two live bitmaps created above; `CreateIconIndirect` copies the bitmap data into the new icon and retains no pointer into the structure.
        let icon = match unsafe { CreateIconIndirect(&icon_info) } {
            Ok(icon) if !icon.is_invalid() => icon,
            Ok(_) => {
                // SAFETY: both bitmaps were created in this call and are owned by it.
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(mask.0));
                    let _ = DeleteObject(HGDIOBJ(color.0));
                }
                return Err(GuiError::Backend(
                    "CreateIconIndirect returned no icon".to_owned(),
                ));
            }
            Err(error) => {
                // SAFETY: both bitmaps were created in this call and are owned by it.
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(mask.0));
                    let _ = DeleteObject(HGDIOBJ(color.0));
                }
                return Err(windows_error_from("CreateIconIndirect", &error));
            }
        };
        Ok(Self {
            handle: icon,
            owned: Some((mask, color)),
        })
    }

    /// The icon handle handed to the shell.
    pub(crate) fn handle(&self) -> HICON {
        self.handle
    }
}

impl Drop for TrayIconArt {
    fn drop(&mut self) {
        let Some((mask, color)) = self.owned.take() else {
            return;
        };
        // SAFETY: `self.handle` was created by `CreateIconIndirect` from the two bitmaps and is not referenced by any other owner (the shell copied its own image at `NIM_ADD`/`NIM_MODIFY` time).
        unsafe {
            let _ = DestroyIcon(self.handle);
            let _ = DeleteObject(HGDIOBJ(mask.0));
            let _ = DeleteObject(HGDIOBJ(color.0));
        }
    }
}

/// One tray icon tracked by the Win32 backend.
pub(crate) struct NativeTrayIcon {
    pub(crate) state: NativeTrayState,
    pub(crate) art: Option<TrayIconArt>,
    /// Whether the shell currently holds the icon (`NIM_ADD` succeeded and no
    /// `NIM_DELETE` or Explorer restart is pending).
    pub(crate) registered: bool,
}

impl Win32Backend {
    /// Reports whether this host currently exposes a notification area
    /// (CAP-006 capability gate).
    ///
    /// `NATIVE_GUI_DISABLE_SYSTEM_TRAY` forces a refusal and
    /// `NATIVE_GUI_FORCE_SYSTEM_TRAY` forces acceptance, mirroring the GTK backend's
    /// `NATIVE_GUI_DISABLE_SYSTEM_TRAY` / `NATIVE_GUI_FORCE_STATUS_NOTIFIER_HOST` overrides
    /// so the contract tests can drive both branches on a shell-less host.
    pub fn tray_icon_supported() -> bool {
        if std::env::var("NATIVE_GUI_DISABLE_SYSTEM_TRAY").is_ok() {
            return false;
        }
        if std::env::var("NATIVE_GUI_FORCE_SYSTEM_TRAY").is_ok() {
            return true;
        }
        // SAFETY: `FindWindowW` only inspects the window manager's top-level list for the literal class name and returns a borrowed handle; it retains no pointer and has no other side effects.
        unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }
            .map(|hwnd| !hwnd.0.is_null())
            .unwrap_or(false)
    }

    /// Number of tray icons registered with this backend (GTK parity).
    pub fn tray_icon_count(&self) -> usize {
        self.tray_icons.len()
    }

    /// Whether the given tray icon exists in this backend (GTK parity).
    pub fn has_tray_icon(&self, id: TrayIconId) -> bool {
        self.tray_icons.contains_key(&id)
    }

    /// Tooltip text of the given tray icon, if present (GTK parity).
    pub fn tray_icon_tooltip(&self, id: TrayIconId) -> Option<String> {
        self.tray_icons
            .get(&id)
            .map(|icon| icon.state.tooltip.clone())
    }

    /// Menu bound to the given tray icon, if present (GTK parity).
    pub fn tray_icon_menu(&self, id: TrayIconId) -> Option<Option<MenuId>> {
        self.tray_icons.get(&id).map(|icon| icon.state.menu)
    }

    /// Whether the given tray icon is visible (GTK parity).
    pub fn tray_icon_visible(&self, id: TrayIconId) -> Option<bool> {
        self.tray_icons.get(&id).map(|icon| icon.state.visible)
    }

    /// Whether the shell currently holds the icon (`NIM_ADD` succeeded) - the
    /// Win32 counterpart of the GTK backend's D-Bus registration check (GTK
    /// parity).
    pub fn tray_icon_is_registered(&self, id: TrayIconId) -> bool {
        self.tray_icons.get(&id).is_some_and(|icon| icon.registered)
    }

    /// Raw icon bytes stored for the given tray icon, if present (GTK / Cocoa parity).
    pub fn tray_icon_bytes(&self, id: TrayIconId) -> Option<Option<Vec<u8>>> {
        self.tray_icons
            .get(&id)
            .map(|icon| icon.state.icon_bytes.clone())
    }

    /// Native handle of the icon backing the given tray icon, if present.
    pub fn tray_icon_handle(&self, id: TrayIconId) -> Option<HICON> {
        self.tray_icons
            .get(&id)
            .and_then(|icon| icon.art.as_ref().map(TrayIconArt::handle))
    }

    /// Reads back the native pixels of a registered tray icon as straight-alpha RGBA (CAP-006, B-1007).
    ///
    /// Mirrors Cocoa's `tray_icon_native_state` readback for verifying that pixel
    /// bytes reach the underlying native Win32 icon.
    pub fn tray_icon_native_pixels(
        &self,
        id: TrayIconId,
    ) -> Option<GuiResult<(u32, u32, Vec<u8>)>> {
        let icon = self.tray_icons.get(&id)?;
        let art = icon.art.as_ref()?;
        let handle = art.handle();
        // SAFETY: `handle` is a live HICON held by this backend; `GetIconInfo` allocates bitmap handles which are deleted immediately, and `icon_to_rgba` safely inspects and converts the bitmaps to RGBA without retaining pointers.
        unsafe {
            let mut info = ICONINFO::default();
            if GetIconInfo(handle, &mut info).is_err() {
                return Some(Err(GuiError::Backend("GetIconInfo failed".to_owned())));
            }
            let mut bmp = BITMAP::default();
            let got_bmp = GetObjectW(
                HGDIOBJ(info.hbmColor.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bmp as *mut _ as *mut std::ffi::c_void),
            );
            if !info.hbmColor.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
            }
            if !info.hbmMask.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
            }
            if got_bmp == 0 {
                return Some(Err(GuiError::Backend("GetObjectW failed".to_owned())));
            }
            let side = bmp.bmWidth as u32;
            Some(crate::icon_to_rgba(handle, side))
        }
    }

    pub(crate) fn create_tray_icon_impl(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        if !Self::tray_icon_supported() {
            return Err(GuiError::UnsupportedCapability(
                "shell_notify_icon".to_owned(),
            ));
        }
        if spec.id.0 > u16::MAX as u64 {
            // NOTIFYICON_VERSION_4 packs the icon id into the high word of the
            // callback's `lParam`, so the shell cannot address a larger id.
            return Err(GuiError::Backend(
                "tray icon id exceeds the Win32 notification id space (65535)".to_owned(),
            ));
        }
        let host = self.ensure_tray_host()?;
        // Re-creating a live id must not leave the previous registration (same
        // host window and id) behind as a ghost icon; the shell identifies an
        // icon by that pair, so the old one is deleted first.
        if self.tray_icons.contains_key(&spec.id) {
            self.destroy_tray_icon_impl(spec.id)?;
        }
        let art = match spec.icon_bytes.as_deref() {
            Some(bytes) => Some(TrayIconArt::from_rgba(bytes)?),
            None => TrayIconArt::stock(),
        };
        let payload = icon_payload(
            host,
            spec.id,
            &spec.tooltip,
            spec.visible,
            art.as_ref().map(TrayIconArt::handle),
        );
        // SAFETY: `payload` is a fully initialized NOTIFYICONDATAW addressed at the live host window on this UI thread; `Shell_NotifyIconW` copies the struct and retains no pointer into it.
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &payload).as_bool() };
        if !added {
            return Err(GuiError::UnsupportedCapability(
                "shell_notify_icon".to_owned(),
            ));
        }
        let version = version_payload(host, spec.id);
        // SAFETY: same call contract as `NIM_ADD` above; opting in to NOTIFYICON_VERSION_4 is what makes the callback deliver the click coordinates in `wParam` and the id in the high word of `lParam`.
        let _ = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &version) };
        let showtip = showtip_payload(host, spec.id);
        // SAFETY: same call contract as `NIM_ADD` above; `NIF_SHOWTIP` is only valid once the version is 4, so the standard tooltip is re-enabled after `NIM_SETVERSION` rather than in the initial `NIM_ADD`.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &showtip) };
        self.tray_icons.insert(
            spec.id,
            NativeTrayIcon {
                state: NativeTrayState {
                    id: spec.id,
                    tooltip: spec.tooltip.clone(),
                    menu: spec.menu,
                    visible: spec.visible,
                    icon_bytes: spec.icon_bytes.clone(),
                },
                art,
                registered: true,
            },
        );
        Ok(spec.id)
    }

    pub(crate) fn destroy_tray_icon_impl(&mut self, id: TrayIconId) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.remove(&id) else {
            // GTK parity: destroying an unknown icon is a no-op.
            return Ok(());
        };
        if icon.registered {
            if let Some(host) = self.tray_host {
                let payload = address_payload(host, id);
                // SAFETY: `payload` names the icon that `NIM_ADD` registered for the live host window; the shell removes its copy before the backend drops the last owning handle.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &payload);
                }
            }
        }
        // `icon` drops here: an owned HICON and its bitmaps are destroyed, so
        // no ghost icon art outlives the tray icon (CAP-006 section 4.1).
        Ok(())
    }

    pub(crate) fn set_tray_icon_tooltip_impl(
        &mut self,
        id: TrayIconId,
        tooltip: &str,
    ) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get_mut(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        icon.state.tooltip = tooltip.to_owned();
        if icon.registered {
            if let Some(host) = self.tray_host {
                let payload = tooltip_payload(host, id, &icon.state.tooltip);
                // SAFETY: `payload` carries a NUL-terminated copy of the tooltip for the registered icon on the live host window and is copied by the shell.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &payload);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn set_tray_icon_menu_impl(
        &mut self,
        id: TrayIconId,
        menu: Option<MenuId>,
    ) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get_mut(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        icon.state.menu = menu;
        Ok(())
    }

    pub(crate) fn set_tray_icon_visible_impl(
        &mut self,
        id: TrayIconId,
        visible: bool,
    ) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get_mut(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        icon.state.visible = visible;
        if icon.registered {
            if let Some(host) = self.tray_host {
                let payload = state_payload(host, id, visible);
                // SAFETY: `payload` addresses the registered icon on the live host window; the shell reads only the state flags.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &payload);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn set_tray_icon_icon_impl(
        &mut self,
        id: TrayIconId,
        icon_bytes: Option<Vec<u8>>,
    ) -> GuiResult<()> {
        if !self.tray_icons.contains_key(&id) {
            return Err(GuiError::WidgetNotFound(id.0));
        }

        // Decode first: a refused payload leaves both the live icon and the
        // mirrored `icon_bytes` exactly as they were (transactional refusal).
        let new_art = match icon_bytes.as_deref() {
            Some(bytes) => Some(TrayIconArt::from_rgba(bytes)?),
            None => TrayIconArt::stock(),
        };

        let Some(icon) = self.tray_icons.get_mut(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };

        if icon.registered {
            if let Some(host) = self.tray_host {
                let payload =
                    icon_update_payload(host, id, new_art.as_ref().map(TrayIconArt::handle));
                // SAFETY: `payload` addresses the registered icon on the live host window; `Shell_NotifyIconW` synchronously copies the icon handle and retains no pointer into the struct.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &payload);
                }
            }
        }

        // Swap the art; dropping `old_art` destroys the previous HICON and its backing bitmaps if owned.
        let old_art = std::mem::replace(&mut icon.art, new_art);
        drop(old_art);
        icon.state.icon_bytes = icon_bytes;
        Ok(())
    }

    /// Maps a shell callback or `TaskbarCreated` broadcast into the portable
    /// event stream.
    ///
    /// `None` means "not a tray message"; `Some(None)` is a handled tray
    /// message that produces no application event.
    pub(crate) fn handle_tray_message(&mut self, msg: &MSG) -> Option<Option<UiEvent>> {
        if self.tray_host != Some(msg.hwnd) {
            return None;
        }
        match msg.message {
            WM_BRIDGED_TRAY_EVENT => Some(self.tray_notification_event(msg.wParam.0, msg.lParam.0)),
            WM_BRIDGED_TASKBAR_CREATED => {
                self.recover_tray_icons();
                Some(None)
            }
            _ => None,
        }
    }

    /// Deletes every tray icon from the shell and destroys the host window
    /// (called from `Drop`).
    pub(crate) fn shutdown_tray(&mut self) {
        let ids: Vec<TrayIconId> = self.tray_icons.keys().copied().collect();
        for id in ids {
            let Some(icon) = self.tray_icons.remove(&id) else {
                continue;
            };
            if !icon.registered {
                continue;
            }
            if let Some(host) = self.tray_host {
                let payload = address_payload(host, id);
                // SAFETY: `payload` names an icon this backend registered on the live host window; the shell removes its copy.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &payload);
                }
            }
        }
        if let Some(host) = self.tray_host.take() {
            // SAFETY: `host` was created by this backend on this UI thread and holds no child that outlives it; destroying it stops the class-level `TaskbarCreated` broadcast from reaching a backend being torn down.
            unsafe {
                let _ = DestroyWindow(host);
            }
        }
    }

    /// Re-issues `NIM_ADD` for every cached icon after Explorer restarted and
    /// broadcast `TaskbarCreated` (CAP-006 section 5.1).
    fn recover_tray_icons(&mut self) {
        let Some(host) = self.tray_host else {
            return;
        };
        let ids: Vec<TrayIconId> = self.tray_icons.keys().copied().collect();
        for id in ids {
            let Some(icon) = self.tray_icons.get_mut(&id) else {
                continue;
            };
            let payload = icon_payload(
                host,
                id,
                &icon.state.tooltip,
                icon.state.visible,
                icon.art.as_ref().map(TrayIconArt::handle),
            );
            // SAFETY: `payload` is a fully initialized NOTIFYICONDATAW for the live host window; the shell copies it and keeps its own icon copy.
            let added = unsafe { Shell_NotifyIconW(NIM_ADD, &payload).as_bool() };
            icon.registered = added;
            if added {
                let version = version_payload(host, id);
                // SAFETY: same call contract as `NIM_ADD` above.
                let _ = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &version) };
                let showtip = showtip_payload(host, id);
                // SAFETY: same call contract as `NIM_ADD` above; see `create_tray_icon_impl` for why `NIF_SHOWTIP` follows `NIM_SETVERSION`.
                let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &showtip) };
            }
        }
    }

    /// Builds the portable event for one version-4 tray callback.
    fn tray_notification_event(&mut self, wparam: usize, lparam: isize) -> Option<UiEvent> {
        let raw = lparam as u32;
        let notification = raw & 0xFFFF;
        let id = TrayIconId(((raw >> 16) & 0xFFFF) as u64);
        if !self.tray_icons.contains_key(&id) {
            return None;
        }
        match notification {
            NIN_SELECT | NIN_KEYSELECT | WM_LBUTTONUP => Some(UiEvent::Clicked {
                widget_id: WidgetId(id.0),
            }),
            // Win32 reports a double click as its own notification; the
            // portable activation event is the existing `UiEvent::Activated`.
            WM_LBUTTONDBLCLK => Some(UiEvent::Activated {
                widget_id: WidgetId(id.0),
                index: None,
            }),
            WM_CONTEXTMENU | WM_RBUTTONUP => {
                // A bound menu is presented natively and reports its selection
                // through `MenuItemSelected`; the click itself is consumed, so
                // no duplicate click event follows (CAP-006 section 4.2).
                self.tray_icons.get(&id).and_then(|icon| icon.state.menu)?;
                let (mut x, mut y) = decode_point(wparam);
                if x == 0 && y == 0 {
                    let mut point = POINT { x: 0, y: 0 };
                    // SAFETY: `point` is a local out-parameter that stays live across the call and the call retains no pointer.
                    if unsafe { GetCursorPos(&mut point) }.is_ok() {
                        x = point.x;
                        y = point.y;
                    }
                }
                self.show_tray_menu(id, x, y)
            }
            _ => None,
        }
    }

    /// Pops the icon's bound menu at the click point and maps the selected
    /// command to [`UiEvent::MenuItemSelected`].
    ///
    /// Implements the documented Win32 notification-icon menu idiom (CAP-006
    /// section 5.1): foreground the owning window, run `TrackPopupMenuEx`, then
    /// post `WM_NULL` so a click outside the menu dismisses it.
    fn show_tray_menu(&mut self, id: TrayIconId, x: i32, y: i32) -> Option<UiEvent> {
        let menu_id = self.tray_icons.get(&id).and_then(|icon| icon.state.menu)?;
        let menu = *self.menus.get(&menu_id)?;
        let host = self.tray_host?;
        // SAFETY: `host` is the live host window on this UI thread and `menu` is an HMENU owned by this backend; `TrackPopupMenuEx` runs a nested modal loop for the duration of the call and returns the selected command id without posting WM_COMMAND (TPM_NONOTIFY | TPM_RETURNCMD).
        let command = unsafe {
            let _ = SetForegroundWindow(host);
            let command = TrackPopupMenuEx(
                menu,
                (TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD).0,
                x,
                y,
                host,
                None,
            );
            let _ = PostMessageW(Some(host), WM_NULL, WPARAM(0), LPARAM(0));
            command
        };
        let command = command.0 as u16;
        if command == 0 {
            return None;
        }
        self.menu_commands
            .get(&command)
            .map(|(menu_id, item_id)| UiEvent::MenuItemSelected {
                menu_id: *menu_id,
                item_id: *item_id,
            })
    }

    /// Creates (once) the hidden top-level host window that receives tray
    /// callbacks and the `TaskbarCreated` broadcast.
    fn ensure_tray_host(&mut self) -> GuiResult<HWND> {
        if let Some(host) = self.tray_host {
            // SAFETY: `host` is a handle created by this backend on this UI thread; the liveness probe reads only the scalar handle.
            if unsafe { IsWindow(Some(host)).as_bool() } {
                return Ok(host);
            }
            self.tray_host = None;
        }
        let class_name = to_wide(TRAY_HOST_CLASS);
        // SAFETY: the class name buffer outlives the call, the instance handle is this backend's live module instance, and the returned window is owned by this UI thread; the parent is the explicit null handle used for top-level windows elsewhere in this backend.
        let created = unsafe {
            seed_creation_sentinel();
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(class_name.as_ptr()),
                w!("Native GUI Tray Host"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                Some(HWND(null_mut())),
                Some(HMENU(null_mut())),
                Some(self.hinstance),
                None,
            )
        };
        let host = match created {
            Ok(host) => host,
            Err(_) => {
                // SAFETY: reads the calling thread's error slot immediately after the failed creation call and before any other API.
                let code = unsafe { GetLastError().0 };
                return Err(creation_failure(
                    "CreateWindowExW (NativeGuiTrayHost)",
                    code,
                ));
            }
        };
        if host.0.is_null() {
            // SAFETY: same thread-local error read as above, still immediately after the failed creation call.
            let code = unsafe { GetLastError().0 };
            return Err(creation_failure(
                "CreateWindowExW (NativeGuiTrayHost)",
                code,
            ));
        }
        self.tray_host = Some(host);
        Ok(host)
    }
}

/// Window procedure of the hidden tray host window.
///
/// The procedure is deliberately stateless: it re-posts shell callbacks and the
/// `TaskbarCreated` broadcast as backend-bridged messages so the event pump
/// handles them with the owning `&mut Win32Backend` live, rather than reaching
/// into backend state from a callback Windows may run while the backend is
/// already borrowed.
pub(crate) unsafe extern "system" fn tray_host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows supplies this system-ABI callback for the live host window created by `ensure_tray_host`; the message payloads are scalar values that are only re-posted, and no pointer outlives the call.
    unsafe {
        if msg == WM_TRAY_CALLBACK {
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_TRAY_EVENT, wparam, lparam);
            return LRESULT(0);
        }
        if msg == taskbar_created_message() {
            let _ = PostMessageW(Some(hwnd), WM_BRIDGED_TASKBAR_CREATED, WPARAM(0), LPARAM(0));
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

/// The `TaskbarCreated` broadcast id, registered once per process.
///
/// Explorer re-broadcasts this registered message to every top-level window
/// after a restart, which is why the host window must be top-level rather than
/// message-only.
fn taskbar_created_message() -> u32 {
    static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();
    *TASKBAR_CREATED.get_or_init(|| {
        // SAFETY: `RegisterWindowMessageW` is a string-to-id lookup for the constant literal below; the returned id is process-global and no pointer is retained.
        unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
    })
}

/// `NIM_ADD` payload carrying the full icon description.
fn icon_payload(
    host: HWND,
    id: TrayIconId,
    tooltip: &str,
    visible: bool,
    icon: Option<HICON>,
) -> NOTIFYICONDATAW {
    let mut payload = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: host,
        uID: id.0 as u32,
        uFlags: NIF_MESSAGE | NIF_TIP | NIF_STATE,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: icon.unwrap_or(HICON(null_mut())),
        dwState: state_bits(visible),
        dwStateMask: NIS_HIDDEN,
        ..Default::default()
    };
    if icon.is_some() {
        payload.uFlags |= NIF_ICON;
    }
    write_tooltip(&mut payload.szTip, tooltip);
    payload
}

/// `NIM_MODIFY` payload that re-enables the standard tooltip.
///
/// `NIF_SHOWTIP` is only valid once `NOTIFYICON_VERSION_4` is in effect, so it
/// is applied after `NIM_SETVERSION` rather than in the initial `NIM_ADD`
/// (without it the shell suppresses the standard tooltip at version 4).
fn showtip_payload(host: HWND, id: TrayIconId) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: host,
        uID: id.0 as u32,
        uFlags: NIF_SHOWTIP,
        ..Default::default()
    }
}

/// `NIM_MODIFY` payload that updates only the tooltip.
fn tooltip_payload(host: HWND, id: TrayIconId, tooltip: &str) -> NOTIFYICONDATAW {
    let mut payload = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: host,
        uID: id.0 as u32,
        uFlags: NIF_TIP | NIF_SHOWTIP,
        ..Default::default()
    };
    write_tooltip(&mut payload.szTip, tooltip);
    payload
}

/// `NIM_MODIFY` payload that updates only the visibility state.
fn state_payload(host: HWND, id: TrayIconId, visible: bool) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: host,
        uID: id.0 as u32,
        uFlags: NIF_STATE,
        dwState: state_bits(visible),
        dwStateMask: NIS_HIDDEN,
        ..Default::default()
    }
}

/// `NIM_MODIFY` payload that updates only the icon art.
fn icon_update_payload(host: HWND, id: TrayIconId, icon: Option<HICON>) -> NOTIFYICONDATAW {
    let mut payload = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: host,
        uID: id.0 as u32,
        hIcon: icon.unwrap_or(HICON(null_mut())),
        ..Default::default()
    };
    if icon.is_some() {
        payload.uFlags |= NIF_ICON;
    }
    payload
}

/// `NIM_DELETE` payload: only the window and id address the icon.
fn address_payload(host: HWND, id: TrayIconId) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: host,
        uID: id.0 as u32,
        ..Default::default()
    }
}

/// `NIM_SETVERSION` payload selecting `NOTIFYICON_VERSION_4`.
fn version_payload(host: HWND, id: TrayIconId) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: host,
        uID: id.0 as u32,
        Anonymous: NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        },
        ..Default::default()
    }
}

fn state_bits(visible: bool) -> NOTIFY_ICON_STATE {
    if visible {
        NOTIFY_ICON_STATE(0)
    } else {
        NIS_HIDDEN
    }
}

/// Copies `tooltip` into a fixed shell string slot, truncating to fit and
/// always NUL-terminating.
fn write_tooltip(slot: &mut [u16; 128], tooltip: &str) {
    let wide = to_wide(tooltip);
    let len = wide.len().min(slot.len() - 1);
    slot[..len].copy_from_slice(&wide[..len]);
    for unit in &mut slot[len..] {
        *unit = 0;
    }
}

/// Splits a raw RGBA8 buffer into a square icon edge, or `None` when the pixel
/// count is not a positive perfect square.
fn square_side(pixels: usize) -> Option<i32> {
    if pixels == 0 {
        return None;
    }
    let side = (pixels as f64).sqrt().round();
    if side < 1.0 || side > i32::MAX as f64 {
        return None;
    }
    let side = side as usize;
    if side * side != pixels {
        return None;
    }
    Some(side as i32)
}

/// `channel * alpha / 255`, rounded, for premultiplied BGRA output.
fn premultiply(channel: u8, alpha: u32) -> u8 {
    ((channel as u32 * alpha + 127) / 255) as u8
}

/// Decodes the version-4 click coordinates packed into a callback `wParam`
/// (low word = x, high word = y).
fn decode_point(wparam: usize) -> (i32, i32) {
    let packed = wparam as u32;
    let x = (packed & 0xFFFF) as u16 as i16 as i32;
    let y = ((packed >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_side_accepts_perfect_squares_only() {
        assert_eq!(square_side(16 * 16), Some(16));
        assert_eq!(square_side(32 * 32), Some(32));
        assert_eq!(square_side(1), Some(1));
        assert_eq!(square_side(0), None);
        assert_eq!(square_side(15), None);
        assert_eq!(square_side(17), None);
    }

    #[test]
    fn premultiply_scales_channels_by_alpha() {
        assert_eq!(premultiply(255, 255), 255);
        assert_eq!(premultiply(255, 0), 0);
        assert_eq!(premultiply(0, 128), 0);
        assert_eq!(premultiply(200, 128), 100);
    }

    #[test]
    fn tooltip_slot_is_nul_terminated_and_truncated() {
        let mut slot = [0xFFFFu16; 128];
        write_tooltip(&mut slot, "Ready");
        assert_eq!(&slot[..6], &[82, 101, 97, 100, 121, 0]);
        assert_eq!(slot[6], 0);

        let long = "x".repeat(300);
        let mut slot = [0xFFFFu16; 128];
        write_tooltip(&mut slot, &long);
        assert_eq!(slot[127], 0);
        assert_eq!(slot[0], b'x' as u16);
    }

    #[test]
    fn decode_point_unpacks_signed_words() {
        let packed = ((40u32) << 16) | 30u32;
        assert_eq!(decode_point(packed as usize), (30, 40));
        let negative = (((-5i32 as u32) & 0xFFFF) << 16) | ((-9i32 as u32) & 0xFFFF);
        assert_eq!(decode_point(negative as usize), (-9, -5));
    }

    #[test]
    fn capability_gate_honours_environment_overrides() {
        // The override branch is pure environment inspection, so it is
        // deterministic on any host; the taskbar probe branch is covered by the
        // Windows contract tests.
        std::env::set_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY", "1");
        assert!(!Win32Backend::tray_icon_supported());
        std::env::remove_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY");
        std::env::set_var("NATIVE_GUI_FORCE_SYSTEM_TRAY", "1");
        assert!(Win32Backend::tray_icon_supported());
        std::env::remove_var("NATIVE_GUI_FORCE_SYSTEM_TRAY");
    }

    #[test]
    fn tray_icon_art_raster_pixels_reach_native_icon_and_refuse_invalid() {
        // 2x2 square straight-alpha RGBA raster:
        // (0,0) Red,   (1,0) Green
        // (0,1) Blue,  (1,1) White
        let raster_bytes = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let art = TrayIconArt::from_rgba(&raster_bytes).expect("valid raster should decode");
        assert!(!art.handle().is_invalid());

        // Read back the pixels from the native HICON to prove the pixels reached the native image.
        let (width, height, readback) =
            // SAFETY: `art.handle()` is a valid live HICON; `icon_to_rgba` allocates GDI resources and cleans them up before returning.
            unsafe { crate::icon_to_rgba(art.handle(), 2).expect("icon_to_rgba readback") };
        assert_eq!((width, height), (2, 2));
        assert_eq!(readback, raster_bytes);

        // An undecodable payload (not a multiple of 4 bytes) is refused with typed GuiError::Backend.
        let invalid_len = TrayIconArt::from_rgba(&[1, 2, 3, 4, 5, 6, 7]);
        assert!(
            matches!(invalid_len, Err(GuiError::Backend(_))),
            "7-byte payload must be rejected, got {invalid_len:?}"
        );

        // A non-square payload (8 bytes = 2 pixels) is also refused.
        let non_square = TrayIconArt::from_rgba(&[0; 8]);
        assert!(
            matches!(non_square, Err(GuiError::Backend(_))),
            "non-square payload must be rejected, got {non_square:?}"
        );
    }

    #[test]
    fn tray_icon_set_icon_swaps_pixels_transactionally_and_restores_default() {
        if !Win32Backend::tray_icon_supported() {
            return;
        }

        let mut backend = Win32Backend::new("NativeGuiTrayPixelTest").expect("create backend");
        let initial_red = [255, 0, 0, 255].repeat(4); // 2x2 red
        let spec = TrayIconSpec {
            id: TrayIconId(101),
            tooltip: "Initial Tray".to_owned(),
            menu: None,
            visible: true,
            icon_bytes: Some(initial_red.clone()),
        };
        backend
            .create_tray_icon_impl(&spec)
            .expect("create tray icon");

        // 1. Initial state has red pixels
        assert_eq!(
            backend.tray_icon_bytes(TrayIconId(101)),
            Some(Some(initial_red.clone()))
        );
        let (w, h, px) = backend
            .tray_icon_native_pixels(TrayIconId(101))
            .expect("has native pixels")
            .expect("read native pixels");
        assert_eq!((w, h), (2, 2));
        assert_eq!(px, initial_red);

        // 2. Swap pixels to blue
        let blue = [0, 0, 255, 255].repeat(4); // 2x2 blue
        backend
            .set_tray_icon_icon_impl(TrayIconId(101), Some(blue.clone()))
            .expect("swap icon pixels to blue");
        assert_eq!(
            backend.tray_icon_bytes(TrayIconId(101)),
            Some(Some(blue.clone()))
        );
        let (w, h, px) = backend
            .tray_icon_native_pixels(TrayIconId(101))
            .expect("has native pixels")
            .expect("read native pixels");
        assert_eq!((w, h), (2, 2));
        assert_eq!(px, blue);

        // 3. Undecodable payload is refused transactionally without modifying existing icon
        let refusal =
            backend.set_tray_icon_icon_impl(TrayIconId(101), Some(vec![1, 2, 3, 4, 5, 6, 7]));
        assert!(
            matches!(refusal, Err(GuiError::Backend(_))),
            "undecodable payload must be refused transactionally"
        );
        assert_eq!(
            backend.tray_icon_bytes(TrayIconId(101)),
            Some(Some(blue.clone()))
        );
        let (w, h, px) = backend
            .tray_icon_native_pixels(TrayIconId(101))
            .expect("has native pixels")
            .expect("read native pixels");
        assert_eq!((w, h), (2, 2));
        assert_eq!(px, blue);

        // 4. `None` restores the default platform icon
        backend
            .set_tray_icon_icon_impl(TrayIconId(101), None)
            .expect("restore default icon");
        assert_eq!(backend.tray_icon_bytes(TrayIconId(101)), Some(None));
        assert!(backend.tray_icon_handle(TrayIconId(101)).is_some());

        // 5. Unknown icon id returns WidgetNotFound
        let missing = backend.set_tray_icon_icon_impl(TrayIconId(9999), None);
        assert!(matches!(missing, Err(GuiError::WidgetNotFound(9999))));

        // Clean up
        backend
            .destroy_tray_icon_impl(TrayIconId(101))
            .expect("destroy icon");
    }

    #[test]
    fn tray_icon_ui_contract_set_tray_icon_icon() {
        if !Win32Backend::tray_icon_supported() {
            return;
        }

        let backend = Win32Backend::new("NativeGuiTrayUiContract").expect("create backend");
        let mut ui = native_gui_core::Ui::new(backend);
        let red = [255, 0, 0, 255].repeat(4);
        let id = match ui.create_tray_icon_with_icon("Ui Tray Test", red.clone()) {
            Ok(id) => id,
            Err(GuiError::UnsupportedCapability(_)) => return,
            Err(error) => panic!("unexpected tray creation failure: {error:?}"),
        };

        assert_eq!(ui.tray_icon(id).unwrap().icon_bytes, Some(red.clone()));
        assert_eq!(ui.backend().tray_icon_bytes(id), Some(Some(red.clone())));

        // Update to blue
        let blue = [0, 0, 255, 255].repeat(4);
        ui.set_tray_icon_icon(id, Some(blue.clone()))
            .expect("update to blue");
        assert_eq!(ui.tray_icon(id).unwrap().icon_bytes, Some(blue.clone()));
        assert_eq!(ui.backend().tray_icon_bytes(id), Some(Some(blue.clone())));

        // Refusal preserves state in both Ui spec and backend
        let refusal = ui.set_tray_icon_icon(id, Some(vec![1, 2, 3, 4, 5, 6, 7]));
        assert!(matches!(refusal, Err(GuiError::Backend(_))));
        assert_eq!(ui.tray_icon(id).unwrap().icon_bytes, Some(blue.clone()));
        assert_eq!(ui.backend().tray_icon_bytes(id), Some(Some(blue.clone())));

        // None clears pixels in both Ui spec and backend
        ui.set_tray_icon_icon(id, None).expect("clear pixels");
        assert_eq!(ui.tray_icon(id).unwrap().icon_bytes, None);
        assert_eq!(ui.backend().tray_icon_bytes(id), Some(None));

        ui.destroy_tray_icon(id).expect("destroy tray icon");
    }
}
