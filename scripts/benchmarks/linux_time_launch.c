// Linux (X11) window-timing helper for scripts/benchmarks/run_comparison_linux.py.
//
// Same protocol as NgrsBenchWin32.TimeLaunch on Windows and
// macos_time_launch.swift on macOS: start the clock immediately before
// spawning the process, then wait for a viewable, titled top-level window
// owned by that process id (and, when a loaded title is given, until the
// window is renamed). The helper listens for X events (CreateNotify and
// MapNotify on the root window, MapNotify and PropertyNotify on every new
// top-level window) and re-checks at least every 1 ms, so a window is seen as
// soon as the window manager maps it.
//
// Window owner: _NET_WM_PID, falling back to the X-Resource extension's
// client PID when a toolkit does not set _NET_WM_PID.
//
// Launch condition: before spawning, the helper resets its own scheduling to
// SCHED_OTHER, nice 0, and I/O class best-effort level 4 (the kernel
// defaults for an interactive desktop process). The child inherits all three.
//
// Usage:
//   linux_time_launch launch --exe PATH [--arg A ...] --title TITLE
//       [--loaded-title TITLE] [--timeout-ms 20000] [--workdir DIR]
//       [--keep-alive] [--also-children] [--env NAME=VALUE ...]
//   linux_time_launch priority
//
// --env sets a variable for the launched app only (the profiling script uses
// it for LD_PRELOAD). start_raw_ns / shown_raw_ns are CLOCK_MONOTONIC_RAW
// stamps of the spawn and of the detection, for lining up app-side traces.
//
// launch prints one JSON object to stdout and, unless --keep-alive, stops the
// process group before exiting.
//
// Build: cc -O2 -o linux_time_launch linux_time_launch.c -lX11 -lXRes

#define _GNU_SOURCE
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/XRes.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <sched.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

extern char **environ;

#define IOPRIO_CLASS_SHIFT 13
#define IOPRIO_CLASS_BE 2
#define IOPRIO_WHO_PROCESS 1
#define MAX_CAND 4096
#define MAX_PIDS 512

static unsigned long long raw_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC_RAW, &ts);
    return (unsigned long long)ts.tv_sec * 1000000000ull + (unsigned long long)ts.tv_nsec;
}

static double now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000.0 + ts.tv_nsec / 1e6;
}

static void die(const char *msg) {
    fprintf(stderr, "%s\n", msg);
    exit(2);
}

static int ignore_x_error(Display *d, XErrorEvent *e) {
    (void)d;
    (void)e;
    return 0;
}

static const char *sched_name(int p) {
    switch (p) {
    case SCHED_OTHER: return "SCHED_OTHER";
    case SCHED_BATCH: return "SCHED_BATCH";
    case SCHED_IDLE: return "SCHED_IDLE";
    case SCHED_FIFO: return "SCHED_FIFO";
    case SCHED_RR: return "SCHED_RR";
    default: return "unknown";
    }
}

static const char *io_class_name(int c) {
    switch (c) {
    case 0: return "none (follows nice)";
    case 1: return "realtime";
    case 2: return "best-effort";
    case 3: return "idle";
    default: return "unknown";
    }
}

// Reset this process to the default interactive launch condition.
static void normalize_priority(void) {
    struct sched_param sp = {0};
    sched_setscheduler(0, SCHED_OTHER, &sp);
    errno = 0;
    int cur = getpriority(PRIO_PROCESS, 0);
    if (errno == 0 && cur != 0) setpriority(PRIO_PROCESS, 0, 0);
    syscall(SYS_ioprio_set, IOPRIO_WHO_PROCESS, 0, (IOPRIO_CLASS_BE << IOPRIO_CLASS_SHIFT) | 4);
}

static void describe_priority(pid_t pid, char *buf, size_t n) {
    int pol = sched_getscheduler(pid);
    errno = 0;
    int nice_v = getpriority(PRIO_PROCESS, pid);
    long io = syscall(SYS_ioprio_get, IOPRIO_WHO_PROCESS, pid);
    int io_class = io >= 0 ? (int)(io >> IOPRIO_CLASS_SHIFT) : -1;
    int io_level = io >= 0 ? (int)(io & 0xff) : -1;
    snprintf(buf, n, "{\"policy\":\"%s\",\"nice\":%d,\"io_class\":\"%s\",\"io_level\":%d}",
             sched_name(pol), nice_v, io_class_name(io_class), io_level);
}

static void json_str(FILE *f, const char *s) {
    fputc('"', f);
    for (; s && *s; s++) {
        unsigned char c = (unsigned char)*s;
        if (c == '"' || c == '\\') { fputc('\\', f); fputc(c, f); }
        else if (c < 0x20) fprintf(f, "\\u%04x", c);
        else fputc(c, f);
    }
    fputc('"', f);
}

// Collect pid and all descendants by scanning /proc.
static int descendants(pid_t root, pid_t *out, int max) {
    int n = 0;
    out[n++] = root;
    static pid_t pids[65536], ppids[65536];
    int m = 0;
    DIR *d = opendir("/proc");
    if (!d) return n;
    struct dirent *e;
    while ((e = readdir(d)) && m < 65536) {
        if (e->d_name[0] < '0' || e->d_name[0] > '9') continue;
        char path[300], buf[512];
        snprintf(path, sizeof path, "/proc/%s/stat", e->d_name);
        int fd = open(path, O_RDONLY);
        if (fd < 0) continue;
        ssize_t r = read(fd, buf, sizeof buf - 1);
        close(fd);
        if (r <= 0) continue;
        buf[r] = 0;
        char *rp = strrchr(buf, ')');
        if (!rp) continue;
        int pp = 0;
        char st;
        if (sscanf(rp + 2, "%c %d", &st, &pp) != 2) continue;
        pids[m] = atoi(e->d_name);
        ppids[m] = pp;
        m++;
    }
    closedir(d);
    for (int i = 0; i < n && n < max; i++) {
        for (int j = 0; j < m && n < max; j++) {
            if (ppids[j] == out[i]) out[n++] = pids[j];
        }
    }
    return n;
}

typedef struct {
    Window w;
    long pid; // 0 = unknown yet, -1 = not resolvable
} Cand;

static Atom A_NET_WM_PID, A_NET_WM_NAME, A_UTF8;

static long window_pid(Display *d, Window w, int have_xres) {
    Atom type;
    int fmt;
    unsigned long n, after;
    unsigned char *data = NULL;
    long pid = 0;
    if (XGetWindowProperty(d, w, A_NET_WM_PID, 0, 1, False, XA_CARDINAL, &type, &fmt, &n, &after, &data) == Success &&
        data && n == 1 && fmt == 32) {
        pid = (long)*(unsigned long *)data;
    }
    if (data) XFree(data);
    if (pid > 0) return pid;
    if (have_xres) {
        XResClientIdSpec spec = {.client = w, .mask = XRES_CLIENT_ID_PID_MASK};
        long num = 0;
        XResClientIdValue *vals = NULL;
        if (XResQueryClientIds(d, 1, &spec, &num, &vals) == Success) {
            for (long i = 0; i < num; i++) {
                if (XResGetClientIdType(&vals[i]) == XRES_CLIENT_ID_PID) {
                    pid_t p = XResGetClientPid(&vals[i]);
                    if (p > 0) pid = p;
                }
            }
            XResClientIdsDestroy(num, vals);
        }
    }
    return pid > 0 ? pid : -1;
}

static int window_title(Display *d, Window w, char *buf, size_t n) {
    Atom type;
    int fmt;
    unsigned long cnt, after;
    unsigned char *data = NULL;
    buf[0] = 0;
    if (XGetWindowProperty(d, w, A_NET_WM_NAME, 0, 1024, False, A_UTF8, &type, &fmt, &cnt, &after, &data) == Success &&
        data && cnt > 0) {
        snprintf(buf, n, "%.*s", (int)cnt, (char *)data);
    }
    if (data) XFree(data);
    if (!buf[0]) {
        char *name = NULL;
        if (XFetchName(d, w, &name) && name) {
            snprintf(buf, n, "%s", name);
            XFree(name);
        }
    }
    return buf[0] != 0;
}

static int viewable(Display *d, Window w) {
    XWindowAttributes a;
    if (!XGetWindowAttributes(d, w, &a)) return 0;
    if (a.class != InputOutput || a.override_redirect) return 0;
    if (a.width < 2 || a.height < 2) return 0;
    return a.map_state == IsViewable;
}

static const char *arg_value(int argc, char **argv, const char *key) {
    for (int i = 0; i + 1 < argc; i++)
        if (!strcmp(argv[i], key)) return argv[i + 1];
    return NULL;
}

static int has_flag(int argc, char **argv, const char *key) {
    for (int i = 0; i < argc; i++)
        if (!strcmp(argv[i], key)) return 1;
    return 0;
}

static void stop_group(pid_t pid) {
    pid_t tree[MAX_PIDS];
    int n = descendants(pid, tree, MAX_PIDS);
    kill(-pid, SIGTERM);
    for (int i = 0; i < n; i++) kill(tree[i], SIGTERM);
    double t0 = now_ms();
    int status;
    while (now_ms() - t0 < 1500) {
        if (waitpid(pid, &status, WNOHANG) == pid) break;
        usleep(5000);
    }
    kill(-pid, SIGKILL);
    for (int i = 0; i < n; i++) kill(tree[i], SIGKILL);
    waitpid(pid, &status, 0);
}

static int run_launch(int argc, char **argv) {
    const char *exe = arg_value(argc, argv, "--exe");
    const char *title = arg_value(argc, argv, "--title");
    const char *loaded_title = arg_value(argc, argv, "--loaded-title");
    const char *to = arg_value(argc, argv, "--timeout-ms");
    const char *workdir = arg_value(argc, argv, "--workdir");
    int keep_alive = has_flag(argc, argv, "--keep-alive");
    int also_children = has_flag(argc, argv, "--also-children");
    if (!exe || !title) die("launch needs --exe and --title");
    double timeout = to ? atof(to) : 20000;

    char *cargv[64];
    int ca = 0;
    cargv[ca++] = (char *)exe;
    for (int i = 0; i + 1 < argc && ca < 62; i++)
        if (!strcmp(argv[i], "--arg")) cargv[ca++] = argv[++i];
    cargv[ca] = NULL;

    normalize_priority();
    Display *d = XOpenDisplay(NULL);
    if (!d) die("cannot open X display");
    XSetErrorHandler(ignore_x_error);
    int ev_base, err_base, have_xres = XResQueryExtension(d, &ev_base, &err_base);
    A_NET_WM_PID = XInternAtom(d, "_NET_WM_PID", False);
    A_NET_WM_NAME = XInternAtom(d, "_NET_WM_NAME", False);
    A_UTF8 = XInternAtom(d, "UTF8_STRING", False);
    Window root = DefaultRootWindow(d);
    XSelectInput(d, root, SubstructureNotifyMask);
    XSync(d, False);

    posix_spawn_file_actions_t fa;
    posix_spawn_file_actions_init(&fa);
    posix_spawn_file_actions_addopen(&fa, 0, "/dev/null", O_RDONLY, 0);
    posix_spawn_file_actions_addopen(&fa, 1, "/dev/null", O_WRONLY, 0);
    posix_spawn_file_actions_addopen(&fa, 2, "/dev/null", O_WRONLY, 0);
    if (workdir) posix_spawn_file_actions_addchdir_np(&fa, workdir);
    posix_spawnattr_t at;
    posix_spawnattr_init(&at);
    posix_spawnattr_setflags(&at, POSIX_SPAWN_SETPGROUP);
    posix_spawnattr_setpgroup(&at, 0);

    for (int i = 0; i + 1 < argc; i++)
        if (!strcmp(argv[i], "--env")) putenv(argv[++i]);

    pid_t pid;
    unsigned long long start_raw = raw_ns(), shown_raw = 0;
    double start = now_ms();
    if (posix_spawn(&pid, exe, &fa, &at, cargv, environ) != 0) die("failed to start process");

    Cand cand[MAX_CAND];
    int nc = 0;
    pid_t owners[MAX_PIDS];
    int nown = 1;
    owners[0] = pid;
    double last_tree = 0;
    double shown = -1, loaded = -1;
    char shown_title[1024] = "";
    int exact = 0, exited_early = 0;
    Window shown_win = 0;
    char child_prio[256] = "null";
    int got_prio = 0;

    while (now_ms() - start < timeout) {
        int status;
        if (waitpid(pid, &status, WNOHANG) == pid) {
            exited_early = 1;
            pid = -pid; // reaped
            break;
        }
        if (!got_prio) {
            describe_priority(pid, child_prio, sizeof child_prio);
            got_prio = 1;
        }
        while (XPending(d)) {
            XEvent ev;
            XNextEvent(d, &ev);
            if (ev.type == CreateNotify && ev.xcreatewindow.parent == root && !ev.xcreatewindow.override_redirect &&
                nc < MAX_CAND) {
                cand[nc].w = ev.xcreatewindow.window;
                cand[nc].pid = 0;
                XSelectInput(d, cand[nc].w, StructureNotifyMask | PropertyChangeMask);
                nc++;
            }
        }
        if (also_children && now_ms() - last_tree > 10) {
            nown = descendants(pid, owners, MAX_PIDS);
            last_tree = now_ms();
        }
        if (shown < 0) {
            Window fallback = 0;
            char fb_title[1024] = "";
            for (int i = 0; i < nc; i++) {
                if (cand[i].pid == -1) continue;
                if (!viewable(d, cand[i].w)) continue;
                if (cand[i].pid == 0) cand[i].pid = window_pid(d, cand[i].w, have_xres);
                int owned = 0;
                for (int k = 0; k < nown; k++)
                    if (cand[i].pid == owners[k]) owned = 1;
                if (!owned) {
                    if (cand[i].pid > 0 && !also_children) cand[i].pid = -1;
                    continue;
                }
                char t[1024];
                if (!window_title(d, cand[i].w, t, sizeof t)) continue;
                if (!strcmp(t, title)) {
                    fallback = cand[i].w;
                    snprintf(fb_title, sizeof fb_title, "%s", t);
                    exact = 1;
                    break;
                }
                if (!fallback) {
                    fallback = cand[i].w;
                    snprintf(fb_title, sizeof fb_title, "%s", t);
                }
            }
            if (fallback) {
                shown_raw = raw_ns();
                shown = now_ms() - start;
                shown_win = fallback;
                snprintf(shown_title, sizeof shown_title, "%s", fb_title);
                if (!loaded_title) break;
            }
        }
        if (shown >= 0 && loaded_title) {
            char t[1024];
            if (window_title(d, shown_win, t, sizeof t) && !strcmp(t, loaded_title)) {
                loaded = now_ms() - start;
                break;
            }
        }
        struct pollfd pfd = {.fd = ConnectionNumber(d), .events = POLLIN};
        if (!XPending(d)) poll(&pfd, 1, 1);
    }

    char self_prio[256];
    describe_priority(0, self_prio, sizeof self_prio);
    if (!keep_alive && pid > 0) stop_group(pid);
    XCloseDisplay(d);

    printf("{\"pid\":%d,", pid > 0 ? pid : -pid);
    if (shown >= 0) printf("\"shown_ms\":%.3f,", shown); else printf("\"shown_ms\":null,");
    if (loaded >= 0) printf("\"loaded_ms\":%.3f,", loaded); else printf("\"loaded_ms\":null,");
    printf("\"exited_early\":%s,\"shown_title\":", exited_early ? "true" : "false");
    json_str(stdout, shown_title);
    printf(",\"start_raw_ns\":%llu,\"shown_raw_ns\":%llu", start_raw, shown_raw);
    printf(",\"exact_title\":%s,\"helper_priority\":%s,\"child_priority\":%s,\"keep_alive\":%s}\n",
           exact ? "true" : "false", self_prio, child_prio, keep_alive ? "true" : "false");
    return 0;
}

int main(int argc, char **argv) {
    if (argc < 2) die("usage: linux_time_launch launch|priority ...");
    if (!strcmp(argv[1], "priority")) {
        normalize_priority();
        char b[256];
        describe_priority(0, b, sizeof b);
        printf("%s\n", b);
        return 0;
    }
    if (!strcmp(argv[1], "launch")) return run_launch(argc - 2, argv + 2);
    die("unknown command");
    return 2;
}
