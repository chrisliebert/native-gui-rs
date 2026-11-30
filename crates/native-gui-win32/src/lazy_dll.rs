//! System DLLs that only some apps need, loaded on first use.
//!
//! The common dialogs (comdlg32), the tray icon, drag and drop and stock
//! icons (shell32), image decoding (gdiplus), assistive technology (oleacc,
//! uiautomationcore), COM (ole32) and the dark title bar (dwmapi) are not
//! needed to put a window on screen. As ordinary imports the loader maps all
//! of them before `main` runs, which cost about 1.8 ms of the 11 ms a bare
//! window took to appear on a Core i9-12900KS. Each wrapper here keeps the
//! signature of the `windows` crate function it replaces and resolves the
//! export from System32 the first time it is called; an app that never opens
//! a dialog or a tray icon never loads those DLLs.
//!
//! The registry read the backend does at startup goes through the
//! `api-ms-win-core-registry` API set, which is served by kernelbase (always
//! loaded), instead of pulling in advapi32.
//!
//! Every DLL here ships with every supported Windows version, so the
//! fallbacks (a failed call, as if the API reported an error) are not
//! expected to run.

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::core::{IUnknown, Interface, Param, BOOL, BSTR, GUID, HRESULT, PCSTR, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    ERROR_PROC_NOT_FOUND, E_POINTER, HMODULE, HWND, LPARAM, LRESULT, WIN32_ERROR, WPARAM,
};
use windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE;
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::Graphics::GdiPlus::{
    GdiplusStartupInput, GdiplusStartupOutput, GenericError, GpBitmap, GpImage, Status,
};
use windows::Win32::System::Com::{CLSCTX, COINIT};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::System::Registry::{HKEY, REG_ROUTINE_FLAGS, REG_VALUE_TYPE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IRawElementProviderSimple, NotificationKind, NotificationProcessing, UIA_EVENT_ID,
    UIA_PROPERTY_ID,
};
#[cfg(feature = "widgets-pickers")]
use windows::Win32::UI::Controls::Dialogs::{CHOOSECOLORW, CHOOSEFONTW, OPENFILENAMEW};
#[cfg(feature = "widgets-pickers")]
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
#[cfg(feature = "widgets-pickers")]
use windows::Win32::UI::Shell::BROWSEINFOW;
use windows::Win32::UI::Shell::{
    HDROP, NOTIFYICONDATAW, NOTIFY_ICON_MESSAGE, SHGSI_FLAGS, SHSTOCKICONID, SHSTOCKICONINFO,
};
use windows::Win32::UI::WindowsAndMessaging::HICON;

/// Maps `name` from System32 only (no application-directory or current-
/// directory search), so a planted DLL next to the exe is never picked up.
fn load_system_dll(name: PCWSTR) -> usize {
    // SAFETY: `name` is a static null-terminated DLL name; the module is never freed, so the handle stays valid for the life of the process.
    unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .map_or(0, |module| module.0 as usize)
}

macro_rules! system_dll {
    ($fn_name:ident, $dll:literal) => {
        fn $fn_name() -> Option<HMODULE> {
            static MODULE: OnceLock<usize> = OnceLock::new();
            let raw = *MODULE.get_or_init(|| load_system_dll(windows::core::w!($dll)));
            (raw != 0).then(|| HMODULE(raw as *mut c_void))
        }
    };
}

#[cfg(feature = "widgets-pickers")]
system_dll!(comdlg32, "comdlg32.dll");
system_dll!(dwmapi, "dwmapi.dll");
system_dll!(gdiplus, "gdiplus.dll");
system_dll!(oleacc, "oleacc.dll");
system_dll!(ole32, "ole32.dll");
system_dll!(shell32, "shell32.dll");
system_dll!(uiautomationcore, "uiautomationcore.dll");
system_dll!(registry_api_set, "api-ms-win-core-registry-l1-1-0.dll");
system_dll!(advapi32, "advapi32.dll");

/// Resolves one export once and caches it; `None` when the DLL or the export
/// is missing.
macro_rules! export {
    ($module:expr, $name:literal, $ty:ty) => {{
        static ADDRESS: OnceLock<usize> = OnceLock::new();
        let address = *ADDRESS.get_or_init(|| {
            $module
                // SAFETY: `module` is a live, never-freed module handle and the name is a static null-terminated export name.
                .and_then(|module| unsafe {
                    GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr()))
                })
                .map_or(0, |f| f as usize)
        });
        // SAFETY: the address was resolved for exactly this export, whose documented signature is `$ty`.
        (address != 0).then(|| unsafe { std::mem::transmute::<usize, $ty>(address) })
    }};
}

fn missing() -> windows::core::Error {
    windows::core::Error::from_hresult(ERROR_PROC_NOT_FOUND.to_hresult())
}

// ---- dwmapi ---------------------------------------------------------------

pub(crate) unsafe fn DwmSetWindowAttribute(
    hwnd: HWND,
    attribute: DWMWINDOWATTRIBUTE,
    value: *const c_void,
    size: u32,
) -> windows::core::Result<()> {
    type F = unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> HRESULT;
    match export!(dwmapi(), "DwmSetWindowAttribute", F) {
        // SAFETY: the caller upholds DwmSetWindowAttribute's contract for `value`/`size`.
        Some(f) => unsafe { f(hwnd, attribute.0 as u32, value, size) }.ok(),
        None => Err(missing()),
    }
}

pub(crate) unsafe fn DwmGetWindowAttribute(
    hwnd: HWND,
    attribute: DWMWINDOWATTRIBUTE,
    value: *mut c_void,
    size: u32,
) -> windows::core::Result<()> {
    type F = unsafe extern "system" fn(HWND, u32, *mut c_void, u32) -> HRESULT;
    match export!(dwmapi(), "DwmGetWindowAttribute", F) {
        // SAFETY: the caller upholds DwmGetWindowAttribute's contract for `value`/`size`.
        Some(f) => unsafe { f(hwnd, attribute.0 as u32, value, size) }.ok(),
        None => Err(missing()),
    }
}

// ---- gdiplus --------------------------------------------------------------

pub(crate) unsafe fn GdiplusStartup(
    token: *mut usize,
    input: *const GdiplusStartupInput,
    output: *mut GdiplusStartupOutput,
) -> Status {
    type F = unsafe extern "system" fn(
        *mut usize,
        *const GdiplusStartupInput,
        *mut GdiplusStartupOutput,
    ) -> Status;
    match export!(gdiplus(), "GdiplusStartup", F) {
        // SAFETY: forwarded unchanged; the caller upholds GdiplusStartup's contract.
        Some(f) => unsafe { f(token, input, output) },
        None => GenericError,
    }
}

pub(crate) unsafe fn GdipCreateBitmapFromFile<P0>(
    filename: P0,
    bitmap: *mut *mut GpBitmap,
) -> Status
where
    P0: Param<PCWSTR>,
{
    type F = unsafe extern "system" fn(PCWSTR, *mut *mut GpBitmap) -> Status;
    match export!(gdiplus(), "GdipCreateBitmapFromFile", F) {
        // SAFETY: forwarded unchanged; the caller upholds the GDI+ contract.
        Some(f) => unsafe { f(filename.param().abi(), bitmap) },
        None => GenericError,
    }
}

pub(crate) unsafe fn GdipCreateHBITMAPFromBitmap(
    bitmap: *mut GpBitmap,
    hbitmap: *mut HBITMAP,
    background: u32,
) -> Status {
    type F = unsafe extern "system" fn(*mut GpBitmap, *mut HBITMAP, u32) -> Status;
    match export!(gdiplus(), "GdipCreateHBITMAPFromBitmap", F) {
        // SAFETY: forwarded unchanged; the caller upholds the GDI+ contract.
        Some(f) => unsafe { f(bitmap, hbitmap, background) },
        None => GenericError,
    }
}

pub(crate) unsafe fn GdipDisposeImage(image: *mut GpImage) -> Status {
    type F = unsafe extern "system" fn(*mut GpImage) -> Status;
    match export!(gdiplus(), "GdipDisposeImage", F) {
        // SAFETY: forwarded unchanged; the caller upholds the GDI+ contract.
        Some(f) => unsafe { f(image) },
        None => GenericError,
    }
}

pub(crate) unsafe fn GdipGetImageWidth(image: *mut GpImage, width: *mut u32) -> Status {
    type F = unsafe extern "system" fn(*mut GpImage, *mut u32) -> Status;
    match export!(gdiplus(), "GdipGetImageWidth", F) {
        // SAFETY: forwarded unchanged; the caller upholds the GDI+ contract.
        Some(f) => unsafe { f(image, width) },
        None => GenericError,
    }
}

pub(crate) unsafe fn GdipGetImageHeight(image: *mut GpImage, height: *mut u32) -> Status {
    type F = unsafe extern "system" fn(*mut GpImage, *mut u32) -> Status;
    match export!(gdiplus(), "GdipGetImageHeight", F) {
        // SAFETY: forwarded unchanged; the caller upholds the GDI+ contract.
        Some(f) => unsafe { f(image, height) },
        None => GenericError,
    }
}

// ---- ole32 ----------------------------------------------------------------

pub(crate) unsafe fn CoInitializeEx(reserved: Option<*const c_void>, coinit: COINIT) -> HRESULT {
    type F = unsafe extern "system" fn(*const c_void, u32) -> HRESULT;
    match export!(ole32(), "CoInitializeEx", F) {
        // SAFETY: forwarded unchanged; COM initialization takes no borrowed pointers.
        Some(f) => unsafe { f(reserved.unwrap_or(std::ptr::null()), coinit.0 as u32) },
        None => ERROR_PROC_NOT_FOUND.to_hresult(),
    }
}

pub(crate) unsafe fn CoUninitialize() {
    type F = unsafe extern "system" fn();
    if let Some(f) = export!(ole32(), "CoUninitialize", F) {
        // SAFETY: the caller pairs this with a successful CoInitializeEx on the same thread.
        unsafe { f() }
    }
}

pub(crate) unsafe fn CoCreateInstance<P1, T>(
    clsid: *const GUID,
    outer: P1,
    context: CLSCTX,
) -> windows::core::Result<T>
where
    P1: Param<IUnknown>,
    T: Interface,
{
    type F = unsafe extern "system" fn(
        *const GUID,
        *mut c_void,
        CLSCTX,
        *const GUID,
        *mut *mut c_void,
    ) -> HRESULT;
    let f = export!(ole32(), "CoCreateInstance", F).ok_or_else(missing)?;
    let mut raw = std::ptr::null_mut();
    // SAFETY: `raw` receives an owned interface pointer of type `T` on success.
    unsafe {
        f(clsid, outer.param().abi(), context, &T::IID, &mut raw).ok()?;
        if raw.is_null() {
            return Err(E_POINTER.into());
        }
        Ok(T::from_raw(raw))
    }
}

#[cfg(feature = "widgets-pickers")]
pub(crate) unsafe fn OleInitialize(reserved: Option<*const c_void>) -> windows::core::Result<()> {
    type F = unsafe extern "system" fn(*const c_void) -> HRESULT;
    match export!(ole32(), "OleInitialize", F) {
        // SAFETY: forwarded unchanged; OLE initialization takes no borrowed pointers.
        Some(f) => unsafe { f(reserved.unwrap_or(std::ptr::null())) }.ok(),
        None => Err(missing()),
    }
}

// ---- oleacc ---------------------------------------------------------------

pub(crate) unsafe fn LresultFromObject<P2>(riid: *const GUID, wparam: WPARAM, punk: P2) -> LRESULT
where
    P2: Param<IUnknown>,
{
    type F = unsafe extern "system" fn(*const GUID, WPARAM, *mut c_void) -> LRESULT;
    match export!(oleacc(), "LresultFromObject", F) {
        // SAFETY: forwarded unchanged; oleacc takes its own reference on the object.
        Some(f) => unsafe { f(riid, wparam, punk.param().abi()) },
        None => LRESULT(0),
    }
}

pub(crate) unsafe fn CreateStdAccessibleObject(
    hwnd: HWND,
    idobject: i32,
    riid: *const GUID,
    object: *mut *mut c_void,
) -> windows::core::Result<()> {
    type F = unsafe extern "system" fn(HWND, i32, *const GUID, *mut *mut c_void) -> HRESULT;
    match export!(oleacc(), "CreateStdAccessibleObject", F) {
        // SAFETY: forwarded unchanged; `object` receives an owned interface pointer.
        Some(f) => unsafe { f(hwnd, idobject, riid, object) }.ok(),
        None => Err(missing()),
    }
}

pub(crate) unsafe fn AccessibleObjectFromWindow(
    hwnd: HWND,
    id: u32,
    riid: *const GUID,
    object: *mut *mut c_void,
) -> windows::core::Result<()> {
    type F = unsafe extern "system" fn(HWND, u32, *const GUID, *mut *mut c_void) -> HRESULT;
    match export!(oleacc(), "AccessibleObjectFromWindow", F) {
        // SAFETY: forwarded unchanged; `object` receives an owned interface pointer.
        Some(f) => unsafe { f(hwnd, id, riid, object) }.ok(),
        None => Err(missing()),
    }
}

// ---- uiautomationcore -----------------------------------------------------

pub(crate) unsafe fn UiaClientsAreListening() -> BOOL {
    type F = unsafe extern "system" fn() -> BOOL;
    match export!(uiautomationcore(), "UiaClientsAreListening", F) {
        // SAFETY: takes no arguments.
        Some(f) => unsafe { f() },
        None => BOOL(0),
    }
}

pub(crate) unsafe fn UiaHostProviderFromHwnd(
    hwnd: HWND,
) -> windows::core::Result<IRawElementProviderSimple> {
    type F = unsafe extern "system" fn(HWND, *mut *mut c_void) -> HRESULT;
    let f = export!(uiautomationcore(), "UiaHostProviderFromHwnd", F).ok_or_else(missing)?;
    let mut raw = std::ptr::null_mut();
    // SAFETY: `raw` receives an owned provider pointer on success.
    unsafe {
        f(hwnd, &mut raw).ok()?;
        if raw.is_null() {
            return Err(E_POINTER.into());
        }
        Ok(IRawElementProviderSimple::from_raw(raw))
    }
}

pub(crate) unsafe fn UiaReturnRawElementProvider<P3>(
    hwnd: HWND,
    wparam: WPARAM,
    lparam: LPARAM,
    element: P3,
) -> LRESULT
where
    P3: Param<IRawElementProviderSimple>,
{
    type F = unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut c_void) -> LRESULT;
    match export!(uiautomationcore(), "UiaReturnRawElementProvider", F) {
        // SAFETY: forwarded unchanged from WM_GETOBJECT; UIA takes its own reference.
        Some(f) => unsafe { f(hwnd, wparam, lparam, element.param().abi()) },
        None => LRESULT(0),
    }
}

pub(crate) unsafe fn UiaRaiseAutomationEvent<P0>(
    provider: P0,
    id: UIA_EVENT_ID,
) -> windows::core::Result<()>
where
    P0: Param<IRawElementProviderSimple>,
{
    type F = unsafe extern "system" fn(*mut c_void, UIA_EVENT_ID) -> HRESULT;
    match export!(uiautomationcore(), "UiaRaiseAutomationEvent", F) {
        // SAFETY: the provider is borrowed for the duration of the call.
        Some(f) => unsafe { f(provider.param().abi(), id) }.ok(),
        None => Err(missing()),
    }
}

pub(crate) unsafe fn UiaRaiseAutomationPropertyChangedEvent<P0>(
    provider: P0,
    id: UIA_PROPERTY_ID,
    old_value: &VARIANT,
    new_value: &VARIANT,
) -> windows::core::Result<()>
where
    P0: Param<IRawElementProviderSimple>,
{
    type F = unsafe extern "system" fn(*mut c_void, UIA_PROPERTY_ID, VARIANT, VARIANT) -> HRESULT;
    match export!(
        uiautomationcore(),
        "UiaRaiseAutomationPropertyChangedEvent",
        F
    ) {
        // SAFETY: the VARIANTs are passed by value as bitwise copies, matching the `windows` crate binding; UIA does not take ownership of them.
        Some(f) => unsafe {
            f(
                provider.param().abi(),
                id,
                std::mem::transmute_copy(old_value),
                std::mem::transmute_copy(new_value),
            )
        }
        .ok(),
        None => Err(missing()),
    }
}

pub(crate) unsafe fn UiaRaiseNotificationEvent<P0>(
    provider: P0,
    kind: NotificationKind,
    processing: NotificationProcessing,
    display: &BSTR,
    activity_id: &BSTR,
) -> windows::core::Result<()>
where
    P0: Param<IRawElementProviderSimple>,
{
    type F = unsafe extern "system" fn(
        *mut c_void,
        NotificationKind,
        NotificationProcessing,
        *mut c_void,
        *mut c_void,
    ) -> HRESULT;
    match export!(uiautomationcore(), "UiaRaiseNotificationEvent", F) {
        // SAFETY: the BSTRs are borrowed as raw pointers for the duration of the call, matching the `windows` crate binding.
        Some(f) => unsafe {
            f(
                provider.param().abi(),
                kind,
                processing,
                std::mem::transmute_copy(display),
                std::mem::transmute_copy(activity_id),
            )
        }
        .ok(),
        None => Err(missing()),
    }
}

pub(crate) unsafe fn UiaDisconnectProvider<P0>(provider: P0) -> windows::core::Result<()>
where
    P0: Param<IRawElementProviderSimple>,
{
    type F = unsafe extern "system" fn(*mut c_void) -> HRESULT;
    match export!(uiautomationcore(), "UiaDisconnectProvider", F) {
        // SAFETY: the provider is borrowed for the duration of the call.
        Some(f) => unsafe { f(provider.param().abi()) }.ok(),
        None => Err(missing()),
    }
}

// ---- comdlg32 -------------------------------------------------------------

#[cfg(feature = "widgets-pickers")]
pub(crate) unsafe fn GetOpenFileNameW(param: *mut OPENFILENAMEW) -> BOOL {
    type F = unsafe extern "system" fn(*mut OPENFILENAMEW) -> BOOL;
    match export!(comdlg32(), "GetOpenFileNameW", F) {
        // SAFETY: forwarded unchanged; the caller owns the structure and its buffers.
        Some(f) => unsafe { f(param) },
        None => BOOL(0),
    }
}

#[cfg(feature = "widgets-pickers")]
pub(crate) unsafe fn GetSaveFileNameW(param: *mut OPENFILENAMEW) -> BOOL {
    type F = unsafe extern "system" fn(*mut OPENFILENAMEW) -> BOOL;
    match export!(comdlg32(), "GetSaveFileNameW", F) {
        // SAFETY: forwarded unchanged; the caller owns the structure and its buffers.
        Some(f) => unsafe { f(param) },
        None => BOOL(0),
    }
}

#[cfg(feature = "widgets-pickers")]
pub(crate) unsafe fn ChooseColorW(param: *mut CHOOSECOLORW) -> BOOL {
    type F = unsafe extern "system" fn(*mut CHOOSECOLORW) -> BOOL;
    match export!(comdlg32(), "ChooseColorW", F) {
        // SAFETY: forwarded unchanged; the caller owns the structure.
        Some(f) => unsafe { f(param) },
        None => BOOL(0),
    }
}

#[cfg(feature = "widgets-pickers")]
pub(crate) unsafe fn ChooseFontW(param: *mut CHOOSEFONTW) -> BOOL {
    type F = unsafe extern "system" fn(*mut CHOOSEFONTW) -> BOOL;
    match export!(comdlg32(), "ChooseFontW", F) {
        // SAFETY: forwarded unchanged; the caller owns the structure and its LOGFONTW.
        Some(f) => unsafe { f(param) },
        None => BOOL(0),
    }
}

// ---- shell32 --------------------------------------------------------------

pub(crate) unsafe fn Shell_NotifyIconW(
    message: NOTIFY_ICON_MESSAGE,
    data: *const NOTIFYICONDATAW,
) -> BOOL {
    type F = unsafe extern "system" fn(NOTIFY_ICON_MESSAGE, *const NOTIFYICONDATAW) -> BOOL;
    match export!(shell32(), "Shell_NotifyIconW", F) {
        // SAFETY: forwarded unchanged; the shell copies the structure.
        Some(f) => unsafe { f(message, data) },
        None => BOOL(0),
    }
}

pub(crate) unsafe fn DragAcceptFiles(hwnd: HWND, accept: bool) {
    type F = unsafe extern "system" fn(HWND, BOOL);
    if let Some(f) = export!(shell32(), "DragAcceptFiles", F) {
        // SAFETY: takes a window handle and a flag.
        unsafe { f(hwnd, accept.into()) }
    }
}

pub(crate) unsafe fn DragFinish(hdrop: HDROP) {
    type F = unsafe extern "system" fn(HDROP);
    if let Some(f) = export!(shell32(), "DragFinish", F) {
        // SAFETY: the caller passes the HDROP from WM_DROPFILES exactly once.
        unsafe { f(hdrop) }
    }
}

pub(crate) unsafe fn DragQueryFileW(hdrop: HDROP, index: u32, file: Option<&mut [u16]>) -> u32 {
    type F = unsafe extern "system" fn(HDROP, u32, PWSTR, u32) -> u32;
    let Some(f) = export!(shell32(), "DragQueryFileW", F) else {
        return 0;
    };
    let (ptr, len) = match file {
        Some(buffer) => (
            buffer.as_mut_ptr(),
            u32::try_from(buffer.len()).unwrap_or(u32::MAX),
        ),
        None => (std::ptr::null_mut(), 0),
    };
    // SAFETY: `ptr`/`len` describe a live, writable buffer (or null/0 to query the length).
    unsafe { f(hdrop, index, PWSTR(ptr), len) }
}

pub(crate) unsafe fn SHGetStockIconInfo(
    id: SHSTOCKICONID,
    flags: SHGSI_FLAGS,
    info: *mut SHSTOCKICONINFO,
) -> windows::core::Result<()> {
    type F = unsafe extern "system" fn(SHSTOCKICONID, SHGSI_FLAGS, *mut SHSTOCKICONINFO) -> HRESULT;
    match export!(shell32(), "SHGetStockIconInfo", F) {
        // SAFETY: forwarded unchanged; the caller initializes `cbSize`.
        Some(f) => unsafe { f(id, flags, info) }.ok(),
        None => Err(missing()),
    }
}

pub(crate) unsafe fn SHDefExtractIconW<P0>(
    icon_file: P0,
    index: i32,
    flags: u32,
    large: Option<*mut HICON>,
    small: Option<*mut HICON>,
    size: u32,
) -> HRESULT
where
    P0: Param<PCWSTR>,
{
    type F = unsafe extern "system" fn(PCWSTR, i32, u32, *mut HICON, *mut HICON, u32) -> HRESULT;
    match export!(shell32(), "SHDefExtractIconW", F) {
        // SAFETY: forwarded unchanged; the out pointers are live or null.
        Some(f) => unsafe {
            f(
                icon_file.param().abi(),
                index,
                flags,
                large.unwrap_or(std::ptr::null_mut()),
                small.unwrap_or(std::ptr::null_mut()),
                size,
            )
        },
        None => ERROR_PROC_NOT_FOUND.to_hresult(),
    }
}

#[cfg(feature = "widgets-pickers")]
pub(crate) unsafe fn SHBrowseForFolderW(info: *const BROWSEINFOW) -> *mut ITEMIDLIST {
    type F = unsafe extern "system" fn(*const BROWSEINFOW) -> *mut ITEMIDLIST;
    match export!(shell32(), "SHBrowseForFolderW", F) {
        // SAFETY: forwarded unchanged; the caller owns the structure and its buffers.
        Some(f) => unsafe { f(info) },
        None => std::ptr::null_mut(),
    }
}

#[cfg(feature = "widgets-pickers")]
pub(crate) unsafe fn SHGetPathFromIDListW(pidl: *const ITEMIDLIST, path: &mut [u16; 260]) -> BOOL {
    type F = unsafe extern "system" fn(*const ITEMIDLIST, PWSTR) -> BOOL;
    match export!(shell32(), "SHGetPathFromIDListW", F) {
        // SAFETY: `path` is a MAX_PATH buffer, as the API requires.
        Some(f) => unsafe { f(pidl, PWSTR(path.as_mut_ptr())) },
        None => BOOL(0),
    }
}

// ---- registry -------------------------------------------------------------

pub(crate) unsafe fn RegGetValueW<P1, P2>(
    hkey: HKEY,
    subkey: P1,
    value: P2,
    flags: REG_ROUTINE_FLAGS,
    value_type: Option<*mut REG_VALUE_TYPE>,
    data: Option<*mut c_void>,
    data_size: Option<*mut u32>,
) -> WIN32_ERROR
where
    P1: Param<PCWSTR>,
    P2: Param<PCWSTR>,
{
    type F = unsafe extern "system" fn(
        HKEY,
        PCWSTR,
        PCWSTR,
        REG_ROUTINE_FLAGS,
        *mut REG_VALUE_TYPE,
        *mut c_void,
        *mut u32,
    ) -> WIN32_ERROR;
    let f = export!(registry_api_set(), "RegGetValueW", F)
        .or_else(|| export!(advapi32(), "RegGetValueW", F));
    match f {
        // SAFETY: forwarded unchanged; the out pointers are live or null.
        Some(f) => unsafe {
            f(
                hkey,
                subkey.param().abi(),
                value.param().abi(),
                flags,
                value_type.unwrap_or(std::ptr::null_mut()),
                data.unwrap_or(std::ptr::null_mut()),
                data_size.unwrap_or(std::ptr::null_mut()),
            )
        },
        None => ERROR_PROC_NOT_FOUND,
    }
}
