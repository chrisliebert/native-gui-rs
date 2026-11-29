//! Common Controls v6 for every process that links the backend (B-1580).
//!
//! Windows only draws themed ("visual styles") buttons, check boxes, edits,
//! combo boxes, progress bars and track bars, and only exports the v6-only
//! APIs (`Button_SetImageList`, `TaskDialogIndirect`, `LoadIconMetric`, ...),
//! when the thread's activation context binds `comctl32.dll` to the
//! `Microsoft.Windows.Common-Controls` 6.0 side-by-side assembly. Normally an
//! executable gets that from a manifest embedded at link time. A library
//! cannot add one to its dependents: Cargo only applies `rustc-link-arg`
//! from a build script, and `.cargo/config.toml` rustflags, to the package
//! or workspace that declares them, and `/MANIFEST:EMBED` is rejected in an
//! object's `.drectve` section (LNK4229). So an app that depends on
//! `native-gui` from outside this repository used to start with comctl32
//! 5.82, and every control it created drew in the classic Windows 95 style.
//!
//! The backend therefore does what `Application.EnableVisualStyles` does in
//! Windows Forms:
//!
//! 1. If the active context (the thread's, then the process default from the
//!    exe manifest) already redirects `comctl32.dll` - an app that embeds its
//!    own v6 manifest, or a build inside this repository - nothing changes.
//! 2. Otherwise it creates one activation context from a minimal manifest
//!    that names only the Common-Controls 6.0 dependency, and activates it on
//!    each thread that creates a backend. The context is never deactivated:
//!    windows and classes created on that thread keep resolving v6.
//! 3. The comctl32 exports the backend calls directly (image lists and
//!    window subclassing) are resolved from the module loaded under that
//!    context instead of being static imports. A static import binds at load
//!    time, before any code runs, so it would pin the v5 DLL and hand v5
//!    image lists to v6 controls.
//!
//! Every step is best effort: when the context cannot be created (for
//! example no writable temp directory for the manifest), controls fall back
//! to the classic look exactly as before instead of failing.

use std::cell::Cell;
use std::mem::size_of;
use std::sync::OnceLock;

use windows::core::{s, w, BOOL, PCSTR, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HMODULE};
#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{HBITMAP, HDC};
use windows::Win32::System::ApplicationInstallationAndServicing::{
    ActivateActCtx, CreateActCtxW, ACTCTXW,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
#[cfg(feature = "widgets-data")]
use windows::Win32::UI::Controls::INITCOMMONCONTROLSEX;
use windows::Win32::UI::Controls::{HIMAGELIST, IMAGELIST_CREATION_FLAGS};
#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
use windows::Win32::UI::Shell::SUBCLASSPROC;

/// The manifest the fallback context is created from. It declares only the
/// Common-Controls dependency so it cannot change anything else about the
/// process (DPI awareness stays with `declare_dpi_awareness`).
const COMCTL_V6_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

/// Where Common Controls v6 came from for the calling thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VisualStyles {
    /// The exe manifest (or an outer context) already selects v6.
    AlreadyActive,
    /// The backend's own activation context is active on this thread.
    Activated,
    /// v6 could not be activated; controls draw in the classic style.
    Unavailable,
}

thread_local! {
    static THREAD_STATE: Cell<Option<VisualStyles>> = const { Cell::new(None) };
}

/// The `DllGetVersion` major version of `module`, if it exports one.
pub(crate) fn module_major_version(module: HMODULE) -> Option<u32> {
    #[repr(C)]
    struct DllVersionInfo {
        cb_size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
    }
    // SAFETY: `module` is a live module handle and the export name a static null-terminated literal.
    let proc = unsafe { GetProcAddress(module, s!("DllGetVersion")) }?;
    let get_version: unsafe extern "system" fn(*mut DllVersionInfo) -> i32 =
        // SAFETY: comctl32's DllGetVersion has the documented `HRESULT (DLLVERSIONINFO*)` signature.
        unsafe { std::mem::transmute(proc) };
    let mut info = DllVersionInfo {
        cb_size: size_of::<DllVersionInfo>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
    };
    // SAFETY: `info` is a writable DLLVERSIONINFO with its size set, as DllGetVersion requires.
    (unsafe { get_version(&mut info) } >= 0).then_some(info.major)
}

/// The major version of the comctl32 that the calling thread's current
/// activation context resolves. Asking the loader is the reliable test:
/// even with no context active, the system default context redirects
/// `comctl32.dll` to the 5.82 side-by-side assembly, so "is it redirected"
/// alone cannot tell v5 from v6.
fn resolved_comctl32_major() -> Option<u32> {
    // SAFETY: Loads a system DLL by its well-known name under the current activation context; the reference is kept for the life of the process.
    let module = unsafe { LoadLibraryW(w!("comctl32.dll")) }.ok()?;
    module_major_version(module)
}

/// The process-wide fallback context, created once from
/// [`COMCTL_V6_MANIFEST`]. `None` when creation failed.
fn fallback_context() -> Option<isize> {
    static CONTEXT: OnceLock<Option<isize>> = OnceLock::new();
    *CONTEXT.get_or_init(|| {
        let path = std::env::temp_dir().join(format!(
            "native-gui-comctl6-{}.manifest",
            std::process::id()
        ));
        std::fs::write(&path, COMCTL_V6_MANIFEST).ok()?;
        let mut wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().collect();
        wide.push(0);
        let actctx = ACTCTXW {
            cbSize: size_of::<ACTCTXW>() as u32,
            lpSource: PCWSTR(wide.as_ptr()),
            ..Default::default()
        };
        // SAFETY: `actctx` is fully initialized and `lpSource` points at a null-terminated path that outlives the call; the manifest is parsed during the call, so the file can be removed afterwards.
        let created = unsafe { CreateActCtxW(&actctx) };
        let _ = std::fs::remove_file(&path);
        created.ok().map(|handle| handle.0 as isize)
    })
}

/// Makes sure Common Controls v6 is in effect on the calling thread before
/// it creates windows or loads comctl32. Idempotent per thread; the
/// activation is intentionally never popped.
pub(crate) fn ensure_visual_styles() -> VisualStyles {
    if let Some(state) = THREAD_STATE.with(Cell::get) {
        return state;
    }
    let state = if resolved_comctl32_major().is_some_and(|major| major >= 6) {
        VisualStyles::AlreadyActive
    } else {
        match fallback_context() {
            Some(handle) => {
                let mut cookie = 0usize;
                // SAFETY: `handle` is a live activation context owned for the life of the process; the cookie is written by the call and deliberately never used to deactivate, so the context stays on this thread's stack.
                match unsafe { ActivateActCtx(Some(HANDLE(handle as *mut _)), &mut cookie) } {
                    Ok(()) => VisualStyles::Activated,
                    Err(_) => VisualStyles::Unavailable,
                }
            }
            None => VisualStyles::Unavailable,
        }
    };
    THREAD_STATE.with(|cell| cell.set(Some(state)));
    state
}

/// The comctl32 module the backend calls into: v6 whenever
/// [`ensure_visual_styles`] could provide it.
pub(crate) fn comctl32() -> Option<HMODULE> {
    static MODULE: OnceLock<Option<isize>> = OnceLock::new();
    let raw = *MODULE.get_or_init(|| {
        ensure_visual_styles();
        // SAFETY: Loads a system DLL by its well-known name under the thread's activation context; the module is never freed, so the handle stays valid for the life of the process.
        unsafe { LoadLibraryW(w!("comctl32.dll")) }
            .ok()
            .map(|module| module.0 as isize)
    });
    raw.map(|module| HMODULE(module as *mut _))
}

/// Resolves one comctl32 export from [`comctl32`].
fn export(name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    let module = comctl32()?;
    // SAFETY: `module` is the live comctl32 handle and `name` a static null-terminated export name.
    unsafe { GetProcAddress(module, name) }
}

macro_rules! comctl_fn {
    ($cache:ident, $name:literal, $ty:ty) => {{
        static $cache: OnceLock<Option<usize>> = OnceLock::new();
        $cache
            .get_or_init(|| export(PCSTR(concat!($name, "\0").as_ptr())).map(|f| f as usize))
            // SAFETY: the address was resolved for exactly this export, whose documented signature is `$ty`.
            .map(|f| unsafe { std::mem::transmute::<usize, $ty>(f) })
    }};
}

type ImageListCreateFn =
    unsafe extern "system" fn(i32, i32, IMAGELIST_CREATION_FLAGS, i32, i32) -> HIMAGELIST;
type ImageListAddFn = unsafe extern "system" fn(HIMAGELIST, HBITMAP, HBITMAP) -> i32;
type ImageListDestroyFn = unsafe extern "system" fn(HIMAGELIST) -> BOOL;
type ImageListCountFn = unsafe extern "system" fn(HIMAGELIST) -> i32;
type ImageListIconSizeFn = unsafe extern "system" fn(HIMAGELIST, *mut i32, *mut i32) -> BOOL;
type ImageListDrawFn = unsafe extern "system" fn(HIMAGELIST, i32, HDC, i32, i32, u32) -> BOOL;
#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
type SetWindowSubclassFn = unsafe extern "system" fn(HWND, SUBCLASSPROC, usize, usize) -> BOOL;
#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
type DefSubclassProcFn = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;
#[cfg(feature = "widgets-data")]
type InitCommonControlsExFn = unsafe extern "system" fn(*const INITCOMMONCONTROLSEX) -> BOOL;

/// `ImageList_Create` from [`comctl32`]; a null list when unavailable.
pub(crate) unsafe fn image_list_create(
    cx: i32,
    cy: i32,
    flags: IMAGELIST_CREATION_FLAGS,
    initial: i32,
    grow: i32,
) -> HIMAGELIST {
    match comctl_fn!(F, "ImageList_Create", ImageListCreateFn) {
        // SAFETY: forwarded with the caller's arguments to the resolved export.
        Some(f) => unsafe { f(cx, cy, flags, initial, grow) },
        None => HIMAGELIST::default(),
    }
}

/// `ImageList_Add` from [`comctl32`]; `-1` when unavailable.
pub(crate) unsafe fn image_list_add(
    list: HIMAGELIST,
    image: HBITMAP,
    mask: Option<HBITMAP>,
) -> i32 {
    match comctl_fn!(F, "ImageList_Add", ImageListAddFn) {
        // SAFETY: forwarded with the caller's arguments to the resolved export.
        Some(f) => unsafe { f(list, image, mask.unwrap_or_default()) },
        None => -1,
    }
}

/// `ImageList_Destroy` from [`comctl32`].
pub(crate) unsafe fn image_list_destroy(list: HIMAGELIST) -> bool {
    match comctl_fn!(F, "ImageList_Destroy", ImageListDestroyFn) {
        // SAFETY: forwarded with the caller's argument to the resolved export.
        Some(f) => unsafe { f(list) }.as_bool(),
        None => false,
    }
}

/// `ImageList_GetImageCount` from [`comctl32`].
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) unsafe fn image_list_count(list: HIMAGELIST) -> i32 {
    match comctl_fn!(F, "ImageList_GetImageCount", ImageListCountFn) {
        // SAFETY: forwarded with the caller's argument to the resolved export.
        Some(f) => unsafe { f(list) },
        None => 0,
    }
}

/// `ImageList_GetIconSize` from [`comctl32`].
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) unsafe fn image_list_icon_size(list: HIMAGELIST, cx: &mut i32, cy: &mut i32) -> bool {
    match comctl_fn!(F, "ImageList_GetIconSize", ImageListIconSizeFn) {
        // SAFETY: forwarded with the caller's list and two writable out-parameters.
        Some(f) => unsafe { f(list, cx, cy) }.as_bool(),
        None => false,
    }
}

/// `ImageList_Draw` from [`comctl32`].
pub(crate) unsafe fn image_list_draw(
    list: HIMAGELIST,
    index: i32,
    hdc: HDC,
    x: i32,
    y: i32,
    flags: u32,
) -> bool {
    match comctl_fn!(F, "ImageList_Draw", ImageListDrawFn) {
        // SAFETY: forwarded with the caller's image list, index, DC, and coordinates.
        Some(f) => unsafe { f(list, index, hdc, x, y, flags) }.as_bool(),
        None => false,
    }
}

/// `SetWindowSubclass` from [`comctl32`].
#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
pub(crate) unsafe fn set_window_subclass(
    hwnd: HWND,
    proc: SUBCLASSPROC,
    id: usize,
    data: usize,
) -> bool {
    match comctl_fn!(F, "SetWindowSubclass", SetWindowSubclassFn) {
        // SAFETY: forwarded with the caller's arguments to the resolved export.
        Some(f) => unsafe { f(hwnd, proc, id, data) }.as_bool(),
        None => false,
    }
}

/// `DefSubclassProc` from [`comctl32`]; falls back to `DefWindowProcW`.
#[cfg(any(feature = "widgets-choice", feature = "widgets-data"))]
pub(crate) unsafe fn def_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match comctl_fn!(F, "DefSubclassProc", DefSubclassProcFn) {
        // SAFETY: forwarded with the caller's message arguments to the resolved export.
        Some(f) => unsafe { f(hwnd, msg, wparam, lparam) },
        // SAFETY: the same message arguments are valid for the default window procedure.
        None => unsafe {
            windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam)
        },
    }
}

/// `InitCommonControlsEx` from [`comctl32`], invoked after
/// [`ensure_visual_styles`] so the v6 context binds before any class is created.
#[cfg(feature = "widgets-data")]
pub(crate) fn init_common_controls_ex(icc: u32) -> bool {
    let info = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: windows::Win32::UI::Controls::INITCOMMONCONTROLSEX_ICC(icc),
    };
    match comctl_fn!(F, "InitCommonControlsEx", InitCommonControlsExFn) {
        // SAFETY: `info` is fully initialized with `dwSize` set to its struct size.
        Some(f) => unsafe { f(&info) }.as_bool(),
        None => false,
    }
}

/// The `DllGetVersion` major version of [`comctl32`] (6 for Common Controls
/// v6, 5 for the classic 5.82 DLL), or `None` when it cannot be read.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn comctl32_major_version() -> Option<u32> {
    comctl32().and_then(module_major_version)
}
