// Startup probe for scripts/benchmarks/macos_startup_profile.py.
//
// Injected with DYLD_INSERT_LIBRARIES into a bare-window app (native-gui's
// gui_widget_window example or the macos_floor.swift floor app). It writes
// one line per startup milestone to $NGRS_PROBE_LOG:
//
//   <label> <mach_absolute_time> <thread cpu ns> <is_main_thread> <main-thread wait ticks>
//
// mach_absolute_time (CLOCK_UPTIME_RAW) is system-wide, so the driver's spawn
// and window-visible stamps sit on the same clock. Nothing here ships in the
// library; the probe exists only for profiling runs.
//
//   clang -O2 -dynamiclib -framework CoreFoundation \
//     -framework CoreGraphics -lobjc -o probe.dylib macos_startup_probe.m
#include <objc/objc.h>
#include <CoreFoundation/CoreFoundation.h>
#include <CoreGraphics/CoreGraphics.h>
#include <objc/runtime.h>
#include <objc/message.h>
#include <mach/mach_time.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <time.h>
#include <mach/mach.h>
#include <dispatch/dispatch.h>
#include <xpc/xpc.h>
#include <execinfo.h>
#include <dlfcn.h>

static int g_fd = -1;
static uint64_t g_order_front_done = 0;
static int g_window_inited = 0;
// Main-thread time spent blocked in IPC / waits (mach_msg, sync XPC,
// semaphores), so each stage can be split into CPU, IPC wait, and the rest.
static uint64_t g_wait_ticks = 0;
static int g_wait_depth = 0;

static void stamp(const char *label) {
    if (g_fd < 0) return;
    uint64_t t = mach_absolute_time();
    uint64_t cpu = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID);
    char buf[256];
    int n = snprintf(buf, sizeof buf, "%s %llu %llu %d %llu\n", label,
                     (unsigned long long)t, (unsigned long long)cpu,
                     pthread_main_np(), (unsigned long long)g_wait_ticks);
    if (n > 0) write(g_fd, buf, (size_t)n);
}

// Count-limited stamp so per-frame hooks do not flood the log.
#define STAMP_N(label, max) do { static int _c = 0; if (_c++ < (max)) stamp(label); } while (0)

// ---- interposed C functions -------------------------------------------
#define DYLD_INTERPOSE(_replacement, _replacee) \
  __attribute__((used)) static struct { const void *replacement; const void *replacee; } \
  _interpose_##_replacee __attribute__((section("__DATA,__interpose"))) = \
  { (const void *)(unsigned long)&_replacement, (const void *)(unsigned long)&_replacee };

extern int CGSMainConnectionID(void);
extern int _CGSDefaultConnection(void);
extern int SLSMainConnectionID(void) __attribute__((weak_import));

static int probe_CGSMainConnectionID(void) {
    static int first = 1;
    if (first) { first = 0; stamp("cgs_main_connection.begin"); int r = CGSMainConnectionID(); stamp("cgs_main_connection.end"); return r; }
    return CGSMainConnectionID();
}
DYLD_INTERPOSE(probe_CGSMainConnectionID, CGSMainConnectionID)

static int probe_CGSDefaultConnection(void) {
    static int first = 1;
    if (first) { first = 0; stamp("cgs_default_connection.begin"); int r = _CGSDefaultConnection(); stamp("cgs_default_connection.end"); return r; }
    return _CGSDefaultConnection();
}
DYLD_INTERPOSE(probe_CGSDefaultConnection, _CGSDefaultConnection)

#define WAIT_BEGIN uint64_t _wb = 0; int _top = 0; \
    if (pthread_main_np() && g_wait_depth++ == 0) { _top = 1; _wb = mach_absolute_time(); }
#define WAIT_END if (pthread_main_np()) { g_wait_depth--; if (_top) { \
    uint64_t _d = mach_absolute_time() - _wb; g_wait_ticks += _d; long_wait(_wb, _d); } }

// Main-thread waits longer than 1 ms are logged with the symbols that issued
// them so the IPC time can be attributed (WindowServer, LaunchServices, ...).
static void long_wait(uint64_t begin, uint64_t ticks) {
    static mach_timebase_info_data_t tb;
    if (!tb.denom) mach_timebase_info(&tb);
    if (g_fd < 0 || ticks * tb.numer / tb.denom < 1000000) return;
    void *frames[24];
    int n = backtrace(frames, 24);
    char buf[1400];
    int len = snprintf(buf, sizeof buf, "wait %llu %llu ", (unsigned long long)begin,
                       (unsigned long long)ticks);
    int shown = 0;
    for (int i = 2; i < n && shown < 8 && len < (int)sizeof buf - 160; i++) {
        Dl_info di;
        if (dladdr(frames[i], &di) && di.dli_sname) {
            const char *img = di.dli_fname ? strrchr(di.dli_fname, '/') : NULL;
            len += snprintf(buf + len, sizeof buf - len, "%s%s:%s", shown ? "|" : "",
                            img ? img + 1 : "?", di.dli_sname);
            shown++;
        }
    }
    buf[len++] = '\n';
    write(g_fd, buf, (size_t)len);
}

static mach_msg_return_t probe_mach_msg(mach_msg_header_t *m, mach_msg_option_t o,
    mach_msg_size_t ss, mach_msg_size_t rs, mach_port_name_t rn, mach_msg_timeout_t to,
    mach_port_name_t n) {
    if (!(o & MACH_RCV_MSG)) return mach_msg(m, o, ss, rs, rn, to, n);
    WAIT_BEGIN mach_msg_return_t r = mach_msg(m, o, ss, rs, rn, to, n); WAIT_END return r;
}
DYLD_INTERPOSE(probe_mach_msg, mach_msg)

static mach_msg_return_t probe_mach_msg_overwrite(mach_msg_header_t *m, mach_msg_option_t o,
    mach_msg_size_t ss, mach_msg_size_t rs, mach_port_name_t rn, mach_msg_timeout_t to,
    mach_port_name_t n, mach_msg_header_t *rm, mach_msg_size_t rl) {
    if (!(o & MACH_RCV_MSG)) return mach_msg_overwrite(m, o, ss, rs, rn, to, n, rm, rl);
    WAIT_BEGIN mach_msg_return_t r = mach_msg_overwrite(m, o, ss, rs, rn, to, n, rm, rl); WAIT_END return r;
}
DYLD_INTERPOSE(probe_mach_msg_overwrite, mach_msg_overwrite)

static xpc_object_t probe_xpc_sync(xpc_connection_t c, xpc_object_t msg) {
    WAIT_BEGIN xpc_object_t r = xpc_connection_send_message_with_reply_sync(c, msg); WAIT_END return r;
}
DYLD_INTERPOSE(probe_xpc_sync, xpc_connection_send_message_with_reply_sync)

static intptr_t probe_sema_wait(dispatch_semaphore_t s, dispatch_time_t t) {
    WAIT_BEGIN intptr_t r = dispatch_semaphore_wait(s, t); WAIT_END return r;
}
DYLD_INTERPOSE(probe_sema_wait, dispatch_semaphore_wait)

// Rust's runtime calls sigaction/signal before user main; the first call on
// the main thread marks "entered main" for Rust binaries.
static int probe_sigaction(int sig, const struct sigaction *act, struct sigaction *old) {
    if (pthread_main_np()) STAMP_N("first_sigaction", 1);
    return sigaction(sig, act, old);
}
DYLD_INTERPOSE(probe_sigaction, sigaction)

static void (*probe_signal(int sig, void (*fn)(int)))(int) {
    if (pthread_main_np()) STAMP_N("first_signal", 1);
    return signal(sig, fn);
}
DYLD_INTERPOSE(probe_signal, signal)

static int probe_nanosleep(const struct timespec *a, struct timespec *b) {
    if (pthread_main_np() && g_order_front_done) STAMP_N("main_sleep_after_show", 3);
    return nanosleep(a, b);
}
DYLD_INTERPOSE(probe_nanosleep, nanosleep)

// ---- ObjC swizzles -------------------------------------------------------
static IMP o_shared, o_policy, o_finish, o_run, o_activate, o_activate2,
    o_winit, o_mkfront, o_ofront, o_next, o_drawrect, o_themedraw,
    o_layerdisplay, o_catcommit, o_catflush, o_wdisplay, o_ctxdraw;

static id h_shared(id self, SEL _cmd) {
    static int first = 1;
    if (first) { first = 0; stamp("NSApplication.sharedApplication.begin");
        id r = ((id(*)(id, SEL))o_shared)(self, _cmd);
        stamp("NSApplication.sharedApplication.end"); return r; }
    return ((id(*)(id, SEL))o_shared)(self, _cmd);
}
static BOOL h_policy(id self, SEL _cmd, long p) {
    STAMP_N("setActivationPolicy.begin", 1);
    BOOL r = ((BOOL(*)(id, SEL, long))o_policy)(self, _cmd, p);
    STAMP_N("setActivationPolicy.end", 1); return r;
}
static void h_finish(id self, SEL _cmd) {
    STAMP_N("finishLaunching.begin", 1);
    ((void(*)(id, SEL))o_finish)(self, _cmd);
    STAMP_N("finishLaunching.end", 1);
}
static void h_run(id self, SEL _cmd) {
    STAMP_N("NSApplication.run.begin", 1);
    ((void(*)(id, SEL))o_run)(self, _cmd);
}
static void h_activate(id self, SEL _cmd, BOOL f) {
    STAMP_N("activateIgnoringOtherApps.begin", 1);
    ((void(*)(id, SEL, BOOL))o_activate)(self, _cmd, f);
    STAMP_N("activateIgnoringOtherApps.end", 1);
}
static void h_activate2(id self, SEL _cmd) {
    STAMP_N("activate.begin", 1);
    ((void(*)(id, SEL))o_activate2)(self, _cmd);
    STAMP_N("activate.end", 1);
}
static id h_winit(id self, SEL _cmd, CGRect r, unsigned long s, unsigned long b, BOOL d) {
    STAMP_N("NSWindow.init.begin", 1);
    id w = ((id(*)(id, SEL, CGRect, unsigned long, unsigned long, BOOL))o_winit)(self, _cmd, r, s, b, d);
    STAMP_N("NSWindow.init.end", 1); g_window_inited = 1; return w;
}
static void h_mkfront(id self, SEL _cmd, id sender) {
    STAMP_N("makeKeyAndOrderFront.begin", 1);
    ((void(*)(id, SEL, id))o_mkfront)(self, _cmd, sender);
    STAMP_N("makeKeyAndOrderFront.end", 1);
    if (!g_order_front_done) g_order_front_done = mach_absolute_time();
}
static void h_ofront(id self, SEL _cmd, id sender) {
    STAMP_N("orderFront.begin", 1);
    ((void(*)(id, SEL, id))o_ofront)(self, _cmd, sender);
    STAMP_N("orderFront.end", 1);
}
static id h_next(id self, SEL _cmd, unsigned long long m, id date, id mode, BOOL dq) {
    if (g_order_front_done) STAMP_N("nextEvent.begin", 4);
    id e = ((id(*)(id, SEL, unsigned long long, id, id, BOOL))o_next)(self, _cmd, m, date, mode, dq);
    if (g_order_front_done) STAMP_N("nextEvent.end", 4);
    return e;
}
static void h_drawrect(id self, SEL _cmd, CGRect r) {
    STAMP_N("NSView.drawRect", 3);
    ((void(*)(id, SEL, CGRect))o_drawrect)(self, _cmd, r);
}
static void h_themedraw(id self, SEL _cmd, CGRect r) {
    STAMP_N("NSThemeFrame.drawRect", 3);
    ((void(*)(id, SEL, CGRect))o_themedraw)(self, _cmd, r);
}
static void h_layerdisplay(id self, SEL _cmd) {
    STAMP_N("CALayer.display", 3);
    ((void(*)(id, SEL))o_layerdisplay)(self, _cmd);
}
static void h_ctxdraw(id self, SEL _cmd, CGContextRef c) {
    STAMP_N("CALayer.drawInContext", 3);
    ((void(*)(id, SEL, CGContextRef))o_ctxdraw)(self, _cmd, c);
}
static void h_catcommit(id self, SEL _cmd) {
    STAMP_N("CATransaction.commit.begin", 6);
    ((void(*)(id, SEL))o_catcommit)(self, _cmd);
    STAMP_N("CATransaction.commit.end", 6);
}
static void h_catflush(id self, SEL _cmd) {
    STAMP_N("CATransaction.flush.begin", 6);
    ((void(*)(id, SEL))o_catflush)(self, _cmd);
    STAMP_N("CATransaction.flush.end", 6);
}
static void h_wdisplay(id self, SEL _cmd) {
    STAMP_N("NSWindow.displayIfNeeded.begin", 3);
    ((void(*)(id, SEL))o_wdisplay)(self, _cmd);
    STAMP_N("NSWindow.displayIfNeeded.end", 3);
}

// Widget-construction detail: the calls a container + label + layout make
// between NSWindow init and makeKeyAndOrderFront.
static IMP o_tfinit, o_vinit, o_addsub, o_setcs, o_setframe, o_sysfont,
    o_setstr, o_fitting, o_intrinsic, o_cellsize, o_font, o_setfont;
#define AFTER_WINDOW (g_window_inited && !g_order_front_done)
static id h_tfinit(id self, SEL _cmd, CGRect r) {
    if (AFTER_WINDOW) STAMP_N("NSTextField.initWithFrame.begin", 2);
    id v = ((id(*)(id, SEL, CGRect))o_tfinit)(self, _cmd, r);
    if (AFTER_WINDOW) STAMP_N("NSTextField.initWithFrame.end", 2);
    return v;
}
static id h_vinit(id self, SEL _cmd, CGRect r) {
    if (AFTER_WINDOW) STAMP_N("NSView.initWithFrame.begin", 6);
    id v = ((id(*)(id, SEL, CGRect))o_vinit)(self, _cmd, r);
    if (AFTER_WINDOW) STAMP_N("NSView.initWithFrame.end", 6);
    return v;
}
static void h_addsub(id self, SEL _cmd, id v) {
    if (AFTER_WINDOW) STAMP_N("NSView.addSubview.begin", 4);
    ((void(*)(id, SEL, id))o_addsub)(self, _cmd, v);
    if (AFTER_WINDOW) STAMP_N("NSView.addSubview.end", 4);
}
static void h_setcs(id self, SEL _cmd, CGSize sz) {
    if (AFTER_WINDOW) STAMP_N("NSWindow.setContentSize.begin", 2);
    ((void(*)(id, SEL, CGSize))o_setcs)(self, _cmd, sz);
    if (AFTER_WINDOW) STAMP_N("NSWindow.setContentSize.end", 2);
}
static void h_setframe(id self, SEL _cmd, CGRect r, BOOL d) {
    if (AFTER_WINDOW) STAMP_N("NSWindow.setFrame.begin", 2);
    ((void(*)(id, SEL, CGRect, BOOL))o_setframe)(self, _cmd, r, d);
    if (AFTER_WINDOW) STAMP_N("NSWindow.setFrame.end", 2);
}
static id h_sysfont(id self, SEL _cmd, double sz) {
    STAMP_N("NSFont.systemFontOfSize.begin", 2);
    id f = ((id(*)(id, SEL, double))o_sysfont)(self, _cmd, sz);
    STAMP_N("NSFont.systemFontOfSize.end", 2);
    return f;
}
static void h_setstr(id self, SEL _cmd, id str) {
    if (AFTER_WINDOW) STAMP_N("NSControl.setStringValue.begin", 3);
    ((void(*)(id, SEL, id))o_setstr)(self, _cmd, str);
    if (AFTER_WINDOW) STAMP_N("NSControl.setStringValue.end", 3);
}
static CGSize h_fitting(id self, SEL _cmd) {
    if (AFTER_WINDOW) STAMP_N("NSView.fittingSize.begin", 3);
    CGSize r = ((CGSize(*)(id, SEL))o_fitting)(self, _cmd);
    if (AFTER_WINDOW) STAMP_N("NSView.fittingSize.end", 3);
    return r;
}
static CGSize h_intrinsic(id self, SEL _cmd) {
    if (AFTER_WINDOW) STAMP_N("NSTextField.intrinsicContentSize.begin", 3);
    CGSize r = ((CGSize(*)(id, SEL))o_intrinsic)(self, _cmd);
    if (AFTER_WINDOW) STAMP_N("NSTextField.intrinsicContentSize.end", 3);
    return r;
}
static CGSize h_cellsize(id self, SEL _cmd, CGRect b) {
    if (AFTER_WINDOW) STAMP_N("NSCell.cellSizeForBounds.begin", 3);
    CGSize r = ((CGSize(*)(id, SEL, CGRect))o_cellsize)(self, _cmd, b);
    if (AFTER_WINDOW) STAMP_N("NSCell.cellSizeForBounds.end", 3);
    return r;
}
static void h_setfont(id self, SEL _cmd, id f) {
    if (AFTER_WINDOW) STAMP_N("NSControl.setFont.begin", 3);
    ((void(*)(id, SEL, id))o_setfont)(self, _cmd, f);
    if (AFTER_WINDOW) STAMP_N("NSControl.setFont.end", 3);
}

static void swz(const char *cls, const char *sel, BOOL meta, IMP repl, IMP *orig) {
    Class c = objc_getClass(cls);
    if (!c) { char b[128]; snprintf(b, sizeof b, "missing_class:%s", cls); stamp(b); return; }
    if (meta) c = object_getClass((id)c);
    SEL s = sel_registerName(sel);
    // Only swap a method the class itself defines so a subclass hook does not
    // replace the superclass implementation for every class.
    unsigned int n = 0; Method *ms = class_copyMethodList(c, &n); Method m = NULL;
    for (unsigned int i = 0; i < n; i++) if (method_getName(ms[i]) == s) { m = ms[i]; break; }
    free(ms);
    if (!m) { char b[160]; snprintf(b, sizeof b, "missing_method:%s.%s", cls, sel); stamp(b); return; }
    *orig = method_setImplementation(m, repl);
}

// Runloop observer ordered after Core Animation's commit observer (2000000):
// the first callback after the window was ordered front marks "CA commit done".
static void rl_cb(CFRunLoopObserverRef o, CFRunLoopActivity a, void *info) {
    if (!g_order_front_done) return;
    if (a == kCFRunLoopBeforeWaiting) STAMP_N("runloop.beforeWaiting_after_ca", 3);
    else if (a == kCFRunLoopExit) STAMP_N("runloop.exit_after_ca", 3);
}

__attribute__((constructor)) static void probe_init(void) {
    const char *path = getenv("NGRS_PROBE_LOG");
    if (!path) return;
    g_fd = open(path, O_WRONLY | O_CREAT | O_APPEND, 0644);
    stamp("probe_constructor");
    swz("NSApplication", "sharedApplication", YES, (IMP)h_shared, &o_shared);
    swz("NSApplication", "setActivationPolicy:", NO, (IMP)h_policy, &o_policy);
    swz("NSApplication", "finishLaunching", NO, (IMP)h_finish, &o_finish);
    swz("NSApplication", "run", NO, (IMP)h_run, &o_run);
    swz("NSApplication", "activateIgnoringOtherApps:", NO, (IMP)h_activate, &o_activate);
    swz("NSApplication", "activate", NO, (IMP)h_activate2, &o_activate2);
    swz("NSApplication", "nextEventMatchingMask:untilDate:inMode:dequeue:", NO, (IMP)h_next, &o_next);
    swz("NSWindow", "initWithContentRect:styleMask:backing:defer:", NO, (IMP)h_winit, &o_winit);
    swz("NSWindow", "makeKeyAndOrderFront:", NO, (IMP)h_mkfront, &o_mkfront);
    swz("NSWindow", "orderFront:", NO, (IMP)h_ofront, &o_ofront);
    swz("NSWindow", "displayIfNeeded", NO, (IMP)h_wdisplay, &o_wdisplay);
    swz("NSView", "drawRect:", NO, (IMP)h_drawrect, &o_drawrect);
    swz("NSThemeFrame", "drawRect:", NO, (IMP)h_themedraw, &o_themedraw);
    swz("CALayer", "display", NO, (IMP)h_layerdisplay, &o_layerdisplay);
    swz("CALayer", "drawInContext:", NO, (IMP)h_ctxdraw, &o_ctxdraw);
    swz("CATransaction", "commit", YES, (IMP)h_catcommit, &o_catcommit);
    swz("CATransaction", "flush", YES, (IMP)h_catflush, &o_catflush);
    swz("NSTextField", "initWithFrame:", NO, (IMP)h_tfinit, &o_tfinit);
    swz("NSView", "initWithFrame:", NO, (IMP)h_vinit, &o_vinit);
    swz("NSView", "addSubview:", NO, (IMP)h_addsub, &o_addsub);
    swz("NSWindow", "setContentSize:", NO, (IMP)h_setcs, &o_setcs);
    swz("NSWindow", "setFrame:display:", NO, (IMP)h_setframe, &o_setframe);
    swz("NSFont", "systemFontOfSize:", YES, (IMP)h_sysfont, &o_sysfont);
    swz("NSControl", "setStringValue:", NO, (IMP)h_setstr, &o_setstr);
    swz("NSView", "fittingSize", NO, (IMP)h_fitting, &o_fitting);
    swz("NSTextField", "intrinsicContentSize", NO, (IMP)h_intrinsic, &o_intrinsic);
    swz("NSCell", "cellSizeForBounds:", NO, (IMP)h_cellsize, &o_cellsize);
    swz("NSControl", "setFont:", NO, (IMP)h_setfont, &o_setfont);
    CFRunLoopObserverRef obs = CFRunLoopObserverCreate(NULL,
        kCFRunLoopBeforeWaiting | kCFRunLoopExit, true, 2147483647, rl_cb, NULL);
    CFRunLoopAddObserver(CFRunLoopGetMain(), obs, kCFRunLoopCommonModes);
    stamp("probe_constructor.end");
}
