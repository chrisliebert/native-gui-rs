//! Downstream Common Controls v6 check (B-1578).
//!
//! `scripts/check_downstream_comctl6.ps1` copies this file into a crate
//! outside the repository and builds it there, so the binary gets none of the
//! repo's `.cargo/config.toml` rustflags or build-script manifests - exactly
//! what an app that depends on `native-gui` from crates.io or git sees.
//!
//! The app opens a window with a button, check box, radio button, edit,
//! combo box, progress bar and slider, then checks which comctl32 each
//! control's window class comes from. It prints one line per control and
//! exits 0 only when every control runs on Common Controls 6.x.
//! `NRG_DOWNSTREAM_AUTOCLOSE_MS` keeps the window up for a screenshot.

use native_gui::backend::windows_win32::Win32Backend;
use native_gui::{Ui, UiEvent, WidgetKind};
use std::time::{Duration, Instant};

#[repr(C)]
struct DllVersionInfo {
    cb: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleFileNameW(module: isize, buf: *mut u16, len: u32) -> u32;
    fn GetModuleHandleExW(flags: u32, address: isize, module: *mut isize) -> i32;
    fn GetProcAddress(module: isize, name: *const u8) -> *const core::ffi::c_void;
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn EnumChildWindows(parent: isize, f: extern "system" fn(isize, isize) -> i32, l: isize)
        -> i32;
    fn GetClassNameW(hwnd: isize, buf: *mut u16, len: i32) -> i32;
    #[cfg_attr(target_pointer_width = "32", link_name = "GetClassLongW")]
    fn GetClassLongPtrW(hwnd: isize, index: i32) -> isize;
}

const TITLE: &str = "Downstream comctl32 check";
const GCLP_WNDPROC: i32 = -24;
// GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | ..._UNCHANGED_REFCOUNT
const FROM_ADDRESS: u32 = 0x4 | 0x2;

/// (class name, module path, DllGetVersion "major.minor") for one control.
struct Control {
    class: String,
    module: String,
    version: Option<(u32, u32)>,
}

fn module_info(address: isize) -> (String, Option<(u32, u32)>) {
    // SAFETY: plain Win32 queries on this process's own modules with writable local buffers.
    unsafe {
        let mut module = 0isize;
        if GetModuleHandleExW(FROM_ADDRESS, address, &mut module) == 0 {
            return (String::from("?"), None);
        }
        let mut buf = [0u16; 1024];
        let n = GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32);
        let path = String::from_utf16_lossy(&buf[..n as usize]);
        let proc_ = GetProcAddress(module, c"DllGetVersion".as_ptr().cast());
        if proc_.is_null() {
            return (path, None);
        }
        let get: extern "system" fn(*mut DllVersionInfo) -> i32 = std::mem::transmute(proc_);
        let mut info = DllVersionInfo {
            cb: 20,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
        };
        let ok = get(&mut info) >= 0;
        (path, ok.then_some((info.major, info.minor)))
    }
}

extern "system" fn visit(hwnd: isize, out: isize) -> i32 {
    // SAFETY: `out` is the `Vec<Control>` passed by `controls` for the duration of EnumChildWindows.
    unsafe {
        let out = &mut *(out as *mut Vec<Control>);
        let mut buf = [0u16; 256];
        let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let (module, version) = module_info(GetClassLongPtrW(hwnd, GCLP_WNDPROC));
        out.push(Control {
            class,
            module,
            version,
        });
    }
    1
}

fn controls() -> Vec<Control> {
    let mut out = Vec::new();
    let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
    // SAFETY: the title is null-terminated and `out` outlives the enumeration.
    unsafe {
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        EnumChildWindows(window, visit, &mut out as *mut Vec<Control> as isize);
    }
    out
}

fn main() {
    let backend = Win32Backend::new("NrgDownstreamComctl6").expect("backend");
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some(TITLE)).unwrap();
    let column = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, column).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Push button")).unwrap();
    let check = ui
        .create(WidgetKind::Checkbox, Some("Checkbox option"))
        .unwrap();
    let radio = ui
        .create(WidgetKind::RadioButton, Some("Radio option"))
        .unwrap();
    let edit = ui
        .create(WidgetKind::TextInput, Some("Text input"))
        .unwrap();
    let combo = ui.create(WidgetKind::ComboBox, None).unwrap();
    let progress = ui.create(WidgetKind::ProgressBar, None).unwrap();
    let slider = ui.create(WidgetKind::Slider, None).unwrap();
    for widget in [button, check, radio, edit, combo, progress, slider] {
        ui.attach(column, widget).unwrap();
    }
    ui.set_checked(check, true).unwrap();
    ui.set_items(combo, &["First choice", "Second choice"])
        .unwrap();
    ui.set_text(edit, "Editable text").unwrap();
    ui.set_value(progress, 60).unwrap();
    ui.set_range(slider, 0, 100).unwrap();
    ui.set_value(slider, 40).unwrap();
    ui.set_container_padding(column, 16).unwrap();
    ui.set_flex_grow(column, 1.0).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 380, 340).unwrap();
    ui.show(window).unwrap();

    let linger = std::env::var("NRG_DOWNSTREAM_AUTOCLOSE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600u64);
    let start = Instant::now();
    let mut verdict = None;
    let mut closed = false;
    while !closed && start.elapsed() < Duration::from_millis(linger.max(600)) {
        ui.dispatch_events(|event| {
            if matches!(event, UiEvent::WindowClosed { .. }) {
                closed = true;
            }
        })
        .unwrap();
        if verdict.is_none() && start.elapsed() > Duration::from_millis(300) {
            let mut all_v6 = true;
            let mut seen = 0;
            for control in controls() {
                if control.class.starts_with("NrgDownstream") {
                    continue;
                }
                seen += 1;
                let v6 = control.version.is_some_and(|(major, _)| major >= 6);
                all_v6 &= v6;
                let version = control
                    .version
                    .map(|(major, minor)| format!("{major}.{minor}"))
                    .unwrap_or_else(|| String::from("none"));
                println!(
                    "{:<18} comctl32 {version:<5} {}",
                    control.class, control.module
                );
            }
            let ok = all_v6 && seen >= 7;
            println!(
                "RESULT {}",
                if ok { "common-controls-v6" } else { "CLASSIC" }
            );
            verdict = Some(ok);
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    std::process::exit(if verdict == Some(true) { 0 } else { 1 });
}
