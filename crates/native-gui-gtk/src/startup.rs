//! Process-wide GTK startup settings, applied just before GTK initializes.
//!
//! GTK reads a few switches from the environment while it initializes: which
//! glvnd EGL vendor libraries to load, and whether GDK may use OpenGL or
//! Vulkan at all. [`init`] sets those switches for the GTK backend's needs,
//! initializes GTK, and then puts the environment back exactly as it was, so
//! child processes the application starts never inherit them. A variable the
//! user (or the application) already set is never changed.
//!
//! Two things are decided here:
//!
//! - **Renderer** ([`GtkRenderer`]). The default, [`GtkRenderer::Gpu`], keeps
//!   GTK's own choice (its OpenGL renderer on most systems). With
//!   [`GtkRenderer::Software`], GDK's OpenGL and Vulkan support are switched
//!   off for the process and windows draw with GTK's cairo renderer. That
//!   skips the EGL driver setup GTK otherwise does while opening the display
//!   and again when the first window is realized, which is most of a bare
//!   window's time to first frame on X11 (about 50 ms on an RTX 3090 Ti host),
//!   at the cost of drawing on the CPU. Pick it with [`set_renderer`] before
//!   the backend is created, or with `NATIVE_GUI_GTK_RENDERER=software` (the
//!   environment wins over the code, so users can switch either way:
//!   `NATIVE_GUI_GTK_RENDERER=gpu`). A user-set `GSK_RENDERER` wins over both.
//! - **EGL vendor** (GPU renderer on X11 only). glvnd loads every installed
//!   EGL vendor library when GDK first touches EGL, so an NVIDIA system with
//!   Mesa installed also loads and probes Mesa (about 10 ms on a 5.5 GHz core) before NVIDIA's
//!   driver takes over. When every GPU in the machine is an NVIDIA GPU and the
//!   X server runs NVIDIA's driver (it advertises `NV-GLX`), only NVIDIA's
//!   vendor library is loaded. Nothing changes when
//!   `__EGL_VENDOR_LIBRARY_FILENAMES` or `__EGL_VENDOR_LIBRARY_DIRS` is set,
//!   on Wayland, on hybrid-GPU machines, or under Xvfb/VNC servers.
//!
//! `NATIVE_GUI_GTK_KEEP_ENV=1` turns all of this off; GTK then starts exactly
//! as it would without native-gui.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

use gtk4 as gtk;

/// Environment variable that picks the renderer (`software`/`cairo` or
/// `gpu`/`gl`); it overrides [`set_renderer`].
pub const RENDERER_ENV: &str = "NATIVE_GUI_GTK_RENDERER";
/// Environment variable that, when set to a non-empty value other than `0`,
/// leaves GTK's startup environment untouched.
pub const KEEP_ENV: &str = "NATIVE_GUI_GTK_KEEP_ENV";

/// How the GTK backend draws its windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GtkRenderer {
    /// GTK's default renderer choice (OpenGL on most systems, GPU-drawn).
    #[default]
    Gpu,
    /// GTK's cairo renderer with GDK's OpenGL and Vulkan support off for the
    /// whole process: faster first window, CPU-drawn frames.
    Software,
}

static REQUESTED: AtomicU8 = AtomicU8::new(0);

/// Chooses the renderer for this process. Call it before the GTK backend is
/// created (or before [`init`]); once GTK is initialized the choice is fixed
/// for the process. `NATIVE_GUI_GTK_RENDERER` overrides it.
pub fn set_renderer(renderer: GtkRenderer) {
    let value = match renderer {
        GtkRenderer::Gpu => 1,
        GtkRenderer::Software => 2,
    };
    REQUESTED.store(value, Ordering::Relaxed);
}

/// The renderer the next [`init`] will use: `NATIVE_GUI_GTK_RENDERER` when it
/// names one, else the [`set_renderer`] choice, else [`GtkRenderer::Gpu`].
pub fn requested_renderer() -> GtkRenderer {
    renderer_from(
        env(RENDERER_ENV).as_deref(),
        REQUESTED.load(Ordering::Relaxed),
    )
}

fn renderer_from(env_value: Option<&str>, requested: u8) -> GtkRenderer {
    match env_value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("software" | "cairo" | "cpu") => return GtkRenderer::Software,
        Some("gpu" | "gl" | "opengl" | "default") => return GtkRenderer::Gpu,
        _ => {}
    }
    if requested == 2 {
        GtkRenderer::Software
    } else {
        GtkRenderer::Gpu
    }
}

/// Applies the startup settings described in this module's documentation and
/// initializes GTK. Safe to call more than once; when GTK is already
/// initialized it does nothing and returns `Ok`.
pub fn init() -> Result<(), gtk::glib::BoolError> {
    if gtk::is_initialized() {
        return Ok(());
    }
    let plan = if keep_env() {
        Plan::default()
    } else {
        plan(
            &|name| env(name),
            requested_renderer(),
            (gtk::major_version(), gtk::minor_version()),
            &SystemProbe,
        )
    };
    let saved: Vec<(&'static str, Option<std::ffi::OsString>)> = plan
        .env
        .iter()
        .map(|(k, _)| (*k, std::env::var_os(k)))
        .collect();
    for (k, v) in &plan.env {
        std::env::set_var(k, v);
    }
    let result = gtk::init();
    // GDK parsed its debug/disable flags and glvnd read its vendor list while
    // GTK initialized; restore the environment so child processes inherit
    // the user's own values only.
    for (k, v) in saved {
        match v {
            Some(v) => std::env::set_var(k, v),
            None => std::env::remove_var(k),
        }
    }
    if result.is_ok() && plan.cairo_renderer {
        if let Some(display) = gtk::gdk::Display::default() {
            // GSK consults this display key before GSK_RENDERER and its own
            // GL/Vulkan probes, so every window of this display gets the
            // cairo renderer without exporting GSK_RENDERER to children.
            // With GL and Vulkan disabled above, GSK would fall back to
            // cairo anyway (after logging why the others failed).
            use gtk::glib::translate::ToGlibPtr;
            let object: *mut gtk::glib::gobject_ffi::GObject =
                display.upcast_ref::<gtk::glib::Object>().to_glib_none().0;
            // SAFETY: `object` is a live GdkDisplay; key and value are static C strings.
            unsafe {
                gtk::glib::gobject_ffi::g_object_set_data(
                    object,
                    c"gsk-renderer".as_ptr(),
                    c"cairo".as_ptr() as *mut c_void,
                );
            }
        }
    }
    result
}

use gtk::prelude::Cast;

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn keep_env() -> bool {
    env(KEEP_ENV).is_some_and(|v| v != "0")
}

/// What [`init`] changes for one start.
#[derive(Debug, Default, PartialEq, Eq)]
struct Plan {
    /// Variables set for the duration of `gtk::init` only.
    env: Vec<(&'static str, String)>,
    /// Pin every window of the default display to the cairo renderer.
    cairo_renderer: bool,
}

/// Host facts the plan depends on (a trait so tests can fake them).
trait Probe {
    /// Path of the NVIDIA glvnd EGL vendor file, when every GPU is an NVIDIA
    /// GPU and the X server runs NVIDIA's driver.
    fn nvidia_only_egl_vendor(&self) -> Option<PathBuf>;
}

fn append_flag(current: Option<String>, flag: &str, sep: char) -> String {
    match current {
        Some(cur) if cur.split([':', ';', ',', ' ', '\t']).any(|f| f == flag) => cur,
        Some(cur) => format!("{cur}{sep}{flag}"),
        None => flag.to_string(),
    }
}

fn plan(
    get: &dyn Fn(&str) -> Option<String>,
    renderer: GtkRenderer,
    (major, minor): (u32, u32),
    probe: &dyn Probe,
) -> Plan {
    let mut plan = Plan::default();
    // A user-chosen GSK renderer wins; leave GL and the EGL vendor to GTK.
    if get("GSK_RENDERER").is_some() {
        return plan;
    }
    match renderer {
        GtkRenderer::Software => {
            if (major, minor) >= (4, 16) {
                // GTK 4.16 moved the switches to GDK_DISABLE.
                let v = append_flag(get("GDK_DISABLE"), "gl", ',');
                plan.env
                    .push(("GDK_DISABLE", append_flag(Some(v), "vulkan", ',')));
            } else {
                let v = append_flag(get("GDK_DEBUG"), "gl-disable", ':');
                plan.env
                    .push(("GDK_DEBUG", append_flag(Some(v), "vulkan-disable", ':')));
            }
            plan.cairo_renderer = true;
        }
        GtkRenderer::Gpu => {
            if get("__EGL_VENDOR_LIBRARY_FILENAMES").is_some()
                || get("__EGL_VENDOR_LIBRARY_DIRS").is_some()
            {
                return plan;
            }
            // X11 only: GTK prefers Wayland whenever WAYLAND_DISPLAY is set
            // and GDK_BACKEND does not ask for X11 first.
            let backend = get("GDK_BACKEND").unwrap_or_default();
            let x11 = if backend.is_empty() || backend == "*" {
                get("WAYLAND_DISPLAY").is_none() && get("DISPLAY").is_some()
            } else {
                backend.split(',').next().is_some_and(|b| b.trim() == "x11")
                    && get("DISPLAY").is_some()
            };
            if !x11 {
                return plan;
            }
            let gl_off = get("GDK_DEBUG").is_some_and(|v| v.contains("gl-disable"))
                || get("GDK_DISABLE")
                    .is_some_and(|v| v.split([':', ';', ',', ' ', '\t']).any(|f| f == "gl"));
            if gl_off {
                return plan;
            }
            if let Some(path) = probe.nvidia_only_egl_vendor() {
                plan.env.push((
                    "__EGL_VENDOR_LIBRARY_FILENAMES",
                    path.to_string_lossy().into_owned(),
                ));
            }
        }
    }
    plan
}

struct SystemProbe;

impl Probe for SystemProbe {
    fn nvidia_only_egl_vendor(&self) -> Option<PathBuf> {
        if !all_gpus_nvidia(Path::new("/sys/class/drm")) {
            return None;
        }
        let vendor = nvidia_vendor_file(&egl_vendor_dirs())?;
        x_server_has_extension(c"NV-GLX").then_some(vendor)
    }
}

/// True when `/sys/class/drm` lists at least one GPU and all of them are
/// NVIDIA's (PCI vendor 0x10de).
fn all_gpus_nvidia(drm: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return false;
    };
    let mut seen = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(index) = name.strip_prefix("card") else {
            continue;
        };
        if index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(vendor) = std::fs::read_to_string(entry.path().join("device/vendor")) else {
            // A card without a PCI vendor (a virtual or platform display
            // device) is not NVIDIA's.
            return false;
        };
        if vendor.trim() != "0x10de" {
            return false;
        }
        seen += 1;
    }
    seen > 0
}

/// glvnd's default vendor search path: sysconfdir first, then datadir.
fn egl_vendor_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/etc/glvnd/egl_vendor.d"),
        PathBuf::from("/usr/share/glvnd/egl_vendor.d"),
    ]
}

/// The first vendor file in `dirs` whose library is NVIDIA's EGL driver.
fn nvidia_vendor_file(dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        files.sort();
        for file in files {
            if std::fs::read_to_string(&file).is_ok_and(|t| t.contains("libEGL_nvidia")) {
                return Some(file);
            }
        }
    }
    None
}

#[link(name = "X11")]
// SAFETY: declarations match libX11's public prototypes.
extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut c_void;
    fn XQueryExtension(
        display: *mut c_void,
        name: *const c_char,
        major_opcode: *mut c_int,
        first_event: *mut c_int,
        first_error: *mut c_int,
    ) -> c_int;
    fn XCloseDisplay(display: *mut c_void) -> c_int;
}

/// Asks the X server named by `DISPLAY` whether it has `extension`.
fn x_server_has_extension(extension: &CStr) -> bool {
    // SAFETY: XOpenDisplay(NULL) uses $DISPLAY; one query, closed before returning.
    unsafe {
        let display = XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return false;
        }
        let (mut op, mut ev, mut err) = (0, 0, 0);
        let present = XQueryExtension(display, extension.as_ptr(), &mut op, &mut ev, &mut err) != 0;
        XCloseDisplay(display);
        present
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Fake(Option<PathBuf>);
    impl Probe for Fake {
        fn nvidia_only_egl_vendor(&self) -> Option<PathBuf> {
            self.0.clone()
        }
    }

    fn run(
        vars: &[(&str, &str)],
        renderer: GtkRenderer,
        version: (u32, u32),
        nvidia: bool,
    ) -> Plan {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let probe =
            Fake(nvidia.then(|| PathBuf::from("/usr/share/glvnd/egl_vendor.d/10_nvidia.json")));
        plan(
            &|k| map.get(k).cloned().filter(|v| !v.is_empty()),
            renderer,
            version,
            &probe,
        )
    }

    #[test]
    fn renderer_choice_prefers_the_environment() {
        assert_eq!(renderer_from(None, 0), GtkRenderer::Gpu);
        assert_eq!(renderer_from(None, 2), GtkRenderer::Software);
        assert_eq!(renderer_from(Some("software"), 1), GtkRenderer::Software);
        assert_eq!(renderer_from(Some("Cairo"), 0), GtkRenderer::Software);
        assert_eq!(renderer_from(Some("gpu"), 2), GtkRenderer::Gpu);
        assert_eq!(renderer_from(Some("bogus"), 2), GtkRenderer::Software);
    }

    #[test]
    fn software_disables_gl_and_vulkan_with_the_flags_of_the_running_gtk() {
        let p = run(&[("DISPLAY", ":0")], GtkRenderer::Software, (4, 14), true);
        assert_eq!(
            p.env,
            vec![("GDK_DEBUG", "gl-disable:vulkan-disable".to_string())]
        );
        assert!(p.cairo_renderer);
        let p = run(
            &[("GDK_DEBUG", "frames")],
            GtkRenderer::Software,
            (4, 14),
            false,
        );
        assert_eq!(
            p.env,
            vec![("GDK_DEBUG", "frames:gl-disable:vulkan-disable".to_string())]
        );
        let p = run(
            &[("GDK_DISABLE", "dmabuf")],
            GtkRenderer::Software,
            (4, 18),
            false,
        );
        assert_eq!(p.env, vec![("GDK_DISABLE", "dmabuf,gl,vulkan".to_string())]);
    }

    #[test]
    fn a_user_chosen_gsk_renderer_is_left_alone() {
        let p = run(
            &[("GSK_RENDERER", "ngl"), ("DISPLAY", ":0")],
            GtkRenderer::Software,
            (4, 14),
            true,
        );
        assert_eq!(p, Plan::default());
        let p = run(
            &[("GSK_RENDERER", "cairo"), ("DISPLAY", ":0")],
            GtkRenderer::Gpu,
            (4, 14),
            true,
        );
        assert_eq!(p, Plan::default());
    }

    #[test]
    fn gpu_picks_the_nvidia_vendor_only_on_nvidia_only_x11() {
        let want = vec![(
            "__EGL_VENDOR_LIBRARY_FILENAMES",
            "/usr/share/glvnd/egl_vendor.d/10_nvidia.json".to_string(),
        )];
        assert_eq!(
            run(&[("DISPLAY", ":0")], GtkRenderer::Gpu, (4, 14), true).env,
            want
        );
        assert_eq!(
            run(
                &[("DISPLAY", ":0"), ("GDK_BACKEND", "x11")],
                GtkRenderer::Gpu,
                (4, 14),
                true
            )
            .env,
            want
        );
        // Not NVIDIA-only (hybrid GPUs, Xvfb, another driver).
        assert!(run(&[("DISPLAY", ":0")], GtkRenderer::Gpu, (4, 14), false)
            .env
            .is_empty());
        // Wayland session.
        assert!(run(
            &[("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "wayland-0")],
            GtkRenderer::Gpu,
            (4, 14),
            true
        )
        .env
        .is_empty());
        assert!(run(
            &[("DISPLAY", ":0"), ("GDK_BACKEND", "wayland,x11")],
            GtkRenderer::Gpu,
            (4, 14),
            true
        )
        .env
        .is_empty());
        // The user already picked vendors, or turned GL off.
        for var in [
            ("__EGL_VENDOR_LIBRARY_FILENAMES", "/x.json"),
            ("__EGL_VENDOR_LIBRARY_DIRS", "/x"),
            ("GDK_DEBUG", "gl-disable"),
            ("GDK_DISABLE", "gl"),
        ] {
            assert!(
                run(&[("DISPLAY", ":0"), var], GtkRenderer::Gpu, (4, 14), true)
                    .env
                    .is_empty()
            );
        }
        // No X display at all.
        assert!(run(&[], GtkRenderer::Gpu, (4, 14), true).env.is_empty());
    }

    #[test]
    fn gpu_detection_reads_drm_and_vendor_files() {
        let dir = std::env::temp_dir().join(format!("ngr-startup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let drm = dir.join("drm");
        let card = |name: &str, vendor: Option<&str>| {
            let dev = drm.join(name).join("device");
            std::fs::create_dir_all(&dev).unwrap();
            if let Some(v) = vendor {
                std::fs::write(dev.join("vendor"), format!("{v}\n")).unwrap();
            }
        };
        assert!(!all_gpus_nvidia(&drm));
        card("card1", Some("0x10de"));
        std::fs::create_dir_all(drm.join("card1-DP-2")).unwrap();
        std::fs::create_dir_all(drm.join("renderD128")).unwrap();
        assert!(all_gpus_nvidia(&drm));
        card("card0", Some("0x8086"));
        assert!(!all_gpus_nvidia(&drm));

        let a = dir.join("etc");
        let b = dir.join("share");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(
            b.join("50_mesa.json"),
            r#"{"ICD":{"library_path":"libEGL_mesa.so.0"}}"#,
        )
        .unwrap();
        assert_eq!(nvidia_vendor_file(&[a.clone(), b.clone()]), None);
        std::fs::write(
            b.join("10_nvidia.json"),
            r#"{"ICD":{"library_path":"libEGL_nvidia.so.0"}}"#,
        )
        .unwrap();
        assert_eq!(
            nvidia_vendor_file(&[a, b.clone()]),
            Some(b.join("10_nvidia.json"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
