// LD_PRELOAD timing shim for scripts/benchmarks/linux_startup_profile.py.
//
// Records CLOCK_MONOTONIC_RAW timestamps for the stages of a GTK4 app's
// startup without changing the app: the shim's constructor (dynamic
// loading done), main(), and spans around calls that cross a library
// boundary (the app into GTK/GLib, GTK into libX11, fontconfig, GIO D-Bus,
// dlopen, and EGL/GLX entry points that libepoxy resolves with dlsym or
// eglGetProcAddress). Calls GTK makes to itself are not visible here.
//
// Events go to the file named by NGPROF_OUT, one line each, written as they
// happen so nothing is lost when the harness kills the app:
//   <start_ns> <end_ns> <depth> <name> [detail]
//
// Build (linux_startup_profile.py does this):
//   cc -O2 -shared -fPIC -o linux_startup_profile_shim.so linux_startup_profile_shim.c -ldl
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static int out_fd = -1;
static __thread int depth = 0;
static int n_windows = 0;
static int iteration_logged = 0;

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC_RAW, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ull + (uint64_t)ts.tv_nsec;
}

static void emit(uint64_t a, uint64_t b, int d, const char *name, const char *detail) {
    if (out_fd < 0) return;
    char buf[512];
    int n = snprintf(buf, sizeof buf, "%llu %llu %d %s %s\n", (unsigned long long)a,
                     (unsigned long long)b, d, name, detail ? detail : "-");
    if (n > 0) (void)!write(out_fd, buf, (size_t)(n < (int)sizeof buf ? n : (int)sizeof buf - 1));
}

__attribute__((constructor(101))) static void shim_init(void) {
    uint64_t t = now_ns();
    const char *p = getenv("NGPROF_OUT");
    if (p && *p) out_fd = open(p, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
    // Children (WebKit, portals) must not inherit the shim.
    unsetenv("LD_PRELOAD");
    emit(t, t, 0, "shim_ctor", NULL);
}

static void *(*real_dlsym)(void *, const char *) = NULL;

static void *next_sym(const char *name) {
    if (!real_dlsym) {
        real_dlsym = (void *(*)(void *, const char *))dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.34");
        if (!real_dlsym) real_dlsym = (void *(*)(void *, const char *))dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.2.5");
    }
    return real_dlsym(RTLD_NEXT, name);
}

typedef uintptr_t (*fn6)(uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t);

#define SPAN(name, detail, call)                                   \
    do {                                                           \
        uint64_t _a = now_ns();                                    \
        int _d = depth++;                                          \
        call;                                                      \
        depth--;                                                   \
        emit(_a, now_ns(), _d, name, detail);                      \
    } while (0)

// Generic forwarders for functions with up to six integer/pointer args
// (x86_64 SysV passes those in registers, so any such signature forwards).
#define WRAP(name)                                                                     \
    uintptr_t name(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e,   \
                   uintptr_t f) {                                                      \
        static fn6 real;                                                               \
        if (!real) real = (fn6)next_sym(#name);                                        \
        uintptr_t r;                                                                   \
        SPAN(#name, NULL, r = real(a, b, c, d, e, f));                                 \
        return r;                                                                      \
    }

// Same for functions with up to twelve integer/pointer args: the extra ones
// travel on the stack and are copied through (reading unused slots of the
// caller's frame is harmless).
typedef uintptr_t (*fn12)(uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t,
                          uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t);
#define WRAP12(name)                                                                       \
    uintptr_t name(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e,       \
                   uintptr_t f, uintptr_t g, uintptr_t h, uintptr_t i, uintptr_t j,       \
                   uintptr_t k, uintptr_t l) {                                             \
        static fn12 real;                                                                  \
        if (!real) real = (fn12)next_sym(#name);                                           \
        uintptr_t r;                                                                       \
        SPAN(#name, NULL, r = real(a, b, c, d, e, f, g, h, i, j, k, l));                   \
        return r;                                                                          \
    }

// The app's calls into GTK / GIO.
WRAP(gtk_init)
WRAP(gtk_init_check)
WRAP(gtk_application_new)
WRAP(g_application_register)
WRAP(g_application_run)
WRAP(gtk_settings_get_default)
// libX11 calls made by GDK.
WRAP(XOpenDisplay)
WRAP(XMapWindow)
WRAP(XMapRaised)
WRAP(XSync)
// Fontconfig and Pango font setup.
WRAP(FcInit)
WRAP(FcInitLoadConfigAndFonts)
WRAP(FcConfigBuildFonts)
WRAP(FcConfigParseAndLoad)
WRAP(FcFontSort)
WRAP(FcFontMatch)
WRAP(pango_cairo_font_map_get_default)
WRAP(pango_fc_font_map_load_fontset)
// D-Bus: session bus, accessibility bus, portals, settings.
WRAP(g_bus_get_sync)
WRAP(g_dbus_connection_new_for_address_sync)
// Theme / CSS loading done through GIO resources and files.
WRAP(gtk_css_provider_load_from_resource)
// GTK3 + WebKitGTK (the Tauri app): GDK is its own library there, so its
// display open and window show cross a library boundary too.
WRAP(gdk_display_open)
WRAP(gdk_window_show)
WRAP(gtk_widget_realize)
WRAP(webkit_web_context_new)
WRAP(webkit_web_context_new_with_website_data_manager)
WRAP(webkit_web_context_get_default)
WRAP(webkit_web_view_new)
WRAP(webkit_web_view_new_with_context)
WRAP(webkit_web_view_load_uri)
WRAP(webkit_web_view_load_html)
WRAP(webkit_settings_new)
WRAP(atk_bridge_adaptor_init)
// GIO work GTK does while starting: D-Bus proxies and calls, GSettings,
// GIO module scans (gvfs), resource and file loads.
WRAP12(g_dbus_proxy_new_sync)
WRAP12(g_dbus_proxy_new_for_bus_sync)
WRAP12(g_dbus_connection_call_sync)
WRAP(g_settings_new)
WRAP(g_settings_new_full)
WRAP(g_settings_schema_source_get_default)
WRAP(g_io_modules_scan_all_in_directory_with_scope)
WRAP(g_io_modules_load_all_in_directory_with_scope)
WRAP(g_vfs_get_default)
WRAP(g_file_load_contents)
WRAP(g_file_read)
WRAP(g_resources_lookup_data)
WRAP(g_application_get_dbus_connection)
WRAP(g_dbus_connection_export_action_group)
WRAP(g_dbus_connection_export_menu_model)
WRAP12(g_dbus_connection_register_object)

typedef void *(*ptr_fn)(void *);

// True when w is a GtkWindow (checked through GObject's type system, so
// windows built with g_object_new count too).
static int is_window(void *w) {
    static unsigned long (*win_type)(void);
    static int (*is_a)(void *, unsigned long);
    if (!win_type) win_type = (unsigned long (*)(void))next_sym("gtk_window_get_type");
    if (!is_a) is_a = (int (*)(void *, unsigned long))next_sym("g_type_check_instance_is_a");
    if (!w || !win_type || !is_a) return 0;
    return is_a(w, win_type());
}

void *gtk_window_new(void) {
    static void *(*real)(void);
    if (!real) real = (void *(*)(void))next_sym("gtk_window_new");
    void *r;
    SPAN("gtk_window_new", NULL, r = real());
    n_windows++;
    return r;
}

void *gtk_application_window_new(void *app) {
    static ptr_fn real;
    if (!real) real = (ptr_fn)next_sym("gtk_application_window_new");
    void *r;
    SPAN("gtk_application_window_new", NULL, r = real(app));
    n_windows++;
    return r;
}

void gtk_window_present(void *w) {
    static void (*real)(void *);
    if (!real) real = (void (*)(void *))next_sym("gtk_window_present");
    n_windows++;
    SPAN("gtk_window_present", NULL, real(w));
}

void gtk_widget_set_visible(void *w, int v) {
    static void (*real)(void *, int);
    if (!real) real = (void (*)(void *, int))next_sym("gtk_widget_set_visible");
    if (v && is_window(w)) {
        n_windows++;
        SPAN("window_set_visible", NULL, real(w, v));
    } else {
        real(w, v);
    }
}

void gtk_widget_show(void *w) {
    static void (*real)(void *);
    if (!real) real = (void (*)(void *))next_sym("gtk_widget_show");
    if (is_window(w)) {
        n_windows++;
        SPAN("window_show", NULL, real(w));
    } else {
        real(w);
    }
}

// GTK3 apps (tao/Tauri) show their window with gtk_widget_show_all.
void gtk_widget_show_all(void *w) {
    static void (*real)(void *);
    if (!real) real = (void (*)(void *))next_sym("gtk_widget_show_all");
    if (is_window(w)) {
        n_windows++;
        SPAN("window_show_all", NULL, real(w));
    } else {
        real(w);
    }
}

int g_main_context_iteration(void *ctx, int may_block) {
    static int (*real)(void *, int);
    if (!real) real = (int (*)(void *, int))next_sym("g_main_context_iteration");
    if (n_windows > 0 && iteration_logged < 8) {
        int r;
        iteration_logged++;
        SPAN("g_main_context_iteration", may_block ? "blocking" : "nonblocking", r = real(ctx, may_block));
        return r;
    }
    return real(ctx, may_block);
}

void *dlopen(const char *file, int flags) {
    static void *(*real)(const char *, int);
    if (!real) real = (void *(*)(const char *, int))next_sym("dlopen");
    void *r;
    const char *base = file ? strrchr(file, '/') : NULL;
    SPAN("dlopen", base ? base + 1 : (file ? file : "(self)"), r = real(file, flags));
    return r;
}

// EGL / GLX entry points. libepoxy resolves these with dlsym or
// eglGetProcAddress, so the shim hands back timing wrappers.
#define GLWRAP(name)                                                                        \
    static fn6 real_##name;                                                                 \
    static uintptr_t w_##name(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d,          \
                              uintptr_t e, uintptr_t f) {                                   \
        uintptr_t r;                                                                        \
        SPAN(#name, NULL, r = real_##name(a, b, c, d, e, f));                               \
        return r;                                                                           \
    }
#define GL_LIST(X)                       \
    X(eglGetDisplay)                     \
    X(eglGetPlatformDisplay)             \
    X(eglGetPlatformDisplayEXT)          \
    X(eglInitialize)                     \
    X(eglChooseConfig)                   \
    X(eglCreateContext)                  \
    X(eglMakeCurrent)                    \
    X(eglCreateWindowSurface)            \
    X(eglCreatePlatformWindowSurface)    \
    X(eglCreatePlatformWindowSurfaceEXT) \
    X(eglSwapBuffers)                    \
    X(eglSwapBuffersWithDamageEXT)       \
    X(eglSwapBuffersWithDamageKHR)       \
    X(glXChooseFBConfig)                 \
    X(glXCreateContextAttribsARB)        \
    X(glXCreateNewContext)               \
    X(glXMakeContextCurrent)             \
    X(glXSwapBuffers)                    \
    X(vkCreateInstance)                  \
    X(vkCreateDevice)                    \
    X(vkQueuePresentKHR)
GL_LIST(GLWRAP)

static void *(*real_egl_gpa)(const char *);
static void *(*real_glx_gpa)(const char *);
static void *w_eglGetProcAddress(const char *name);
static void *w_glXGetProcAddressARB(const char *name);

static void *maybe_wrap(const char *name, void *p) {
    if (!p || !name) return p;
    // libepoxy calls the loader's GetProcAddress through a pointer it got
    // from dlsym, so hand back wrappers for those too.
    if (!strcmp(name, "eglGetProcAddress")) {
        if (!real_egl_gpa) real_egl_gpa = (void *(*)(const char *))p;
        return (void *)w_eglGetProcAddress;
    }
    if (!strcmp(name, "glXGetProcAddressARB") || !strcmp(name, "glXGetProcAddress")) {
        if (!real_glx_gpa) real_glx_gpa = (void *(*)(const char *))p;
        return (void *)w_glXGetProcAddressARB;
    }
#define GLCHECK(n)                                \
    if (!strcmp(name, #n)) {                      \
        if (!real_##n) real_##n = (fn6)p;         \
        return (void *)w_##n;                     \
    }
    GL_LIST(GLCHECK)
    return p;
}

void *dlsym(void *h, const char *name) {
    if (!real_dlsym) next_sym("dlsym");
    return maybe_wrap(name, real_dlsym(h, name));
}

static void *w_eglGetProcAddress(const char *name) {
    return maybe_wrap(name, real_egl_gpa ? real_egl_gpa(name) : NULL);
}

static void *w_glXGetProcAddressARB(const char *name) {
    return maybe_wrap(name, real_glx_gpa ? real_glx_gpa(name) : NULL);
}

void *eglGetProcAddress(const char *name) {
    if (!real_egl_gpa) real_egl_gpa = (void *(*)(const char *))next_sym("eglGetProcAddress");
    return w_eglGetProcAddress(name);
}

void *glXGetProcAddressARB(const char *name) {
    if (!real_glx_gpa) real_glx_gpa = (void *(*)(const char *))next_sym("glXGetProcAddressARB");
    return w_glXGetProcAddressARB(name);
}

// main() itself: interpose __libc_start_main to wrap the app's main.
typedef int (*main_fn)(int, char **, char **);
static main_fn app_main;
static int timed_main(int argc, char **argv, char **envp) {
    uint64_t t = now_ns();
    emit(t, t, 0, "main", NULL);
    return app_main(argc, argv, envp);
}
int __libc_start_main(main_fn main, int argc, char **argv, void (*init)(void), void (*fini)(void),
                      void (*rtld_fini)(void), void *stack_end) {
    static int (*real)(main_fn, int, char **, void (*)(void), void (*)(void), void (*)(void), void *);
    real = (int (*)(main_fn, int, char **, void (*)(void), void (*)(void), void (*)(void), void *))next_sym(
        "__libc_start_main");
    app_main = main;
    return real(timed_main, argc, argv, init, fini, rtld_fini, stack_end);
}
