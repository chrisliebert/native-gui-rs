// Win32 measurement helpers for scripts/benchmarks/run_grid_comparison.ps1
// (B-1650). Everything here looks at the screen from outside the app: it reads
// the composed desktop with GDI BitBlt (what DWM shows, the same pixels a
// screenshot sees) and injects real mouse/keyboard input with mouse_event /
// keybd_event, so every framework is timed by one framework-neutral method.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public sealed class GridRect { public int X, Y, W, H; }

public sealed class LaunchResult {
    public Process Proc;
    public IntPtr Hwnd;
    public double WindowMs = -1;
    public double ReadyMs = -1;
    public string Title = "";
    public GridRect Client;
}

public sealed class ScrollResult {
    public double[] FrameTimestampsMs;
    public int Notches;
    public bool ReachedEnd;
    public double InputMs;
}

public sealed class Grabber : IDisposable {
    [StructLayout(LayoutKind.Sequential)]
    struct BITMAPINFOHEADER {
        public uint biSize; public int biWidth, biHeight; public ushort biPlanes, biBitCount;
        public uint biCompression, biSizeImage; public int biXPelsPerMeter, biYPelsPerMeter;
        public uint biClrUsed, biClrImportant;
    }
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
    [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr d, int x, int y, int w, int h, IntPtr s, int sx, int sy, uint rop);
    [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr dc, ref BITMAPINFOHEADER bmi, uint usage, out IntPtr bits, IntPtr sec, uint off);

    IntPtr screen, mem, bmp, old, bits;
    public readonly int W, H;
    public readonly int[] Px;

    public Grabber(int w, int h) {
        W = Math.Max(1, w); H = Math.Max(1, h);
        screen = GetDC(IntPtr.Zero);
        mem = CreateCompatibleDC(screen);
        BITMAPINFOHEADER bi = new BITMAPINFOHEADER();
        bi.biSize = (uint)Marshal.SizeOf(typeof(BITMAPINFOHEADER));
        bi.biWidth = W; bi.biHeight = -H; bi.biPlanes = 1; bi.biBitCount = 32;
        bmp = CreateDIBSection(mem, ref bi, 0, out bits, IntPtr.Zero, 0);
        old = SelectObject(mem, bmp);
        Px = new int[W * H];
    }

    public void Shot(int x, int y) {
        BitBlt(mem, 0, 0, W, H, screen, x, y, 0x00CC0020);
        Marshal.Copy(bits, Px, 0, Px.Length);
    }

    public ulong Hash() {
        ulong h = 1469598103934665603UL;
        int[] p = Px;
        for (int i = 0; i < p.Length; i++) { h ^= (uint)p[i]; h *= 1099511628211UL; }
        return h;
    }

    // Fractions of dark (text) and light (background) pixels.
    public void InkStats(out double dark, out double light) {
        int d = 0, l = 0;
        int[] p = Px;
        for (int i = 0; i < p.Length; i++) {
            int v = p[i];
            int r = (v >> 16) & 255, g = (v >> 8) & 255, b = v & 255;
            int mx = Math.Max(r, Math.Max(g, b));
            if (mx < 110) d++; else if (mx > 200) l++;
        }
        dark = (double)d / p.Length; light = (double)l / p.Length;
    }

    public void SavePng(string path) {
        using (var bmpOut = new System.Drawing.Bitmap(W, H, System.Drawing.Imaging.PixelFormat.Format32bppRgb)) {
            var data = bmpOut.LockBits(new System.Drawing.Rectangle(0, 0, W, H), System.Drawing.Imaging.ImageLockMode.WriteOnly, System.Drawing.Imaging.PixelFormat.Format32bppRgb);
            for (int row = 0; row < H; row++) {
                Marshal.Copy(Px, row * W, new IntPtr(data.Scan0.ToInt64() + (long)row * data.Stride), W);
            }
            bmpOut.UnlockBits(data);
            bmpOut.Save(path, System.Drawing.Imaging.ImageFormat.Png);
        }
    }

    public void Dispose() {
        if (mem != IntPtr.Zero) { SelectObject(mem, old); DeleteObject(bmp); DeleteDC(mem); mem = IntPtr.Zero; }
        if (screen != IntPtr.Zero) { ReleaseDC(IntPtr.Zero, screen); screen = IntPtr.Zero; }
    }
}

public static class GridBench {
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    // Physical pixels everywhere: without this, Windows scales the harness's
    // coordinates and screen reads on a display above 100%.
    public static string MakeDpiAware() {
        try { if (SetProcessDpiAwarenessContext(new IntPtr(-4))) return "process per-monitor v2"; } catch { }
        try { if (SetThreadDpiAwarenessContext(new IntPtr(-4)) != IntPtr.Zero) return "thread per-monitor v2"; } catch { }
        return "unaware";
    }
    public static uint WindowDpi(IntPtr h) { try { return GetDpiForWindow(h); } catch { return 0; } }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumWindowsProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint flags);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint f, int dx, int dy, int data, UIntPtr extra);
    [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr extra);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool attach);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("winmm.dll")] public static extern uint timeBeginPeriod(uint p);
    [DllImport("winmm.dll")] public static extern uint timeEndPeriod(uint p);

    public static IntPtr FindWindowForProcess(uint pid, string titlePrefix) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate (IntPtr h, IntPtr l) {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p != pid || !IsWindowVisible(h)) return true;
            StringBuilder t = new StringBuilder(256); GetWindowTextW(h, t, t.Capacity);
            if (t.ToString().StartsWith(titlePrefix)) { found = h; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static string Title(IntPtr h) {
        StringBuilder t = new StringBuilder(256); GetWindowTextW(h, t, t.Capacity); return t.ToString();
    }

    public static GridRect Client(IntPtr h) {
        RECT r; if (!GetClientRect(h, out r)) return null;
        POINT p = new POINT(); ClientToScreen(h, ref p);
        return new GridRect { X = p.X, Y = p.Y, W = r.Right - r.Left, H = r.Bottom - r.Top };
    }

    // True when the top-level window under (x, y) is `h` (nothing covers it).
    public static bool Owns(IntPtr h, int x, int y) {
        IntPtr w = WindowFromPoint(new POINT { X = x, Y = y });
        return w != IntPtr.Zero && GetAncestor(w, 2) == h;
    }

    public static void BringToFront(IntPtr h) {
        IntPtr fg = GetForegroundWindow();
        uint pid; uint fgThread = GetWindowThreadProcessId(fg, out pid);
        uint me = GetCurrentThreadId();
        if (fgThread != 0 && fgThread != me) AttachThreadInput(fgThread, me, true);
        ShowWindow(h, 9);
        BringWindowToTop(h);
        SetForegroundWindow(h);
        if (fgThread != 0 && fgThread != me) AttachThreadInput(fgThread, me, false);
    }

    // Launches `exe` and polls the screen until the grid is drawn: one band
    // across the first data rows and one across rows lower in the window must
    // both show text (dark pixels between 0.3% and 30%) on a light background
    // (more than 50% light pixels), and the window must own those pixels.
    // A blank, black (unpainted) or half-built frame fails the test.
    public static LaunchResult LaunchUntilReady(string exe, string args, string titlePrefix, int timeoutMs, bool bringToFront) {
        var res = new LaunchResult();
        var psi = new ProcessStartInfo(exe, args ?? "");
        psi.WorkingDirectory = System.IO.Path.GetDirectoryName(exe);
        psi.UseShellExecute = false;
        timeBeginPeriod(1);
        Grabber top = null, low = null;
        try {
            var sw = Stopwatch.StartNew();
            res.Proc = Process.Start(psi);
            uint pid = (uint)res.Proc.Id;
            bool fronted = false;
            while (sw.ElapsedMilliseconds < timeoutMs) {
                if (res.Hwnd == IntPtr.Zero) {
                    res.Hwnd = FindWindowForProcess(pid, titlePrefix);
                    if (res.Hwnd != IntPtr.Zero) res.WindowMs = sw.Elapsed.TotalMilliseconds;
                    else { if (res.Proc.HasExited) break; Thread.Sleep(1); continue; }
                }
                if (bringToFront && !fronted) { BringToFront(res.Hwnd); fronted = true; }
                GridRect c = Client(res.Hwnd);
                if (c == null || c.W < 600 || c.H < 400) { Thread.Sleep(1); continue; }
                int bw = Math.Min(c.W - 40, 940);
                if (top == null || top.W != bw) {
                    if (top != null) { top.Dispose(); low.Dispose(); }
                    top = new Grabber(bw, 40); low = new Grabber(bw, 96);
                }
                int topY = c.Y + 30, lowY = c.Y + (int)(c.H * 0.6);
                if (!Owns(res.Hwnd, c.X + 10 + bw / 2, topY + 20) || !Owns(res.Hwnd, c.X + 10 + bw / 2, lowY + 48)) {
                    Thread.Sleep(1); continue;
                }
                top.Shot(c.X + 10, topY); low.Shot(c.X + 10, lowY);
                double d1, l1, d2, l2;
                top.InkStats(out d1, out l1); low.InkStats(out d2, out l2);
                if (d1 > 0.003 && d1 < 0.3 && l1 > 0.5 && d2 > 0.003 && d2 < 0.3 && l2 > 0.5) {
                    res.ReadyMs = sw.Elapsed.TotalMilliseconds;
                    res.Client = c;
                    break;
                }
                if (res.Proc.HasExited) break;
            }
            if (res.Hwnd != IntPtr.Zero) res.Title = Title(res.Hwnd);
        } finally {
            timeEndPeriod(1);
            if (top != null) top.Dispose();
            if (low != null) low.Dispose();
        }
        return res;
    }

    static void Click(int x, int y) {
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
        mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
    }

    public static void MoveTo(int x, int y) { SetCursorPos(x, y); }

    public static void Key(byte vk) {
        keybd_event(vk, 0, 0, UIntPtr.Zero);
        keybd_event(vk, 0, 2, UIntPtr.Zero);
    }

    // Time from injected input to the first changed frame in the strip.
    static double WaitForChange(Grabber g, int x, int y, ulong baseline, Stopwatch sw, double t0, int timeoutMs) {
        while (sw.Elapsed.TotalMilliseconds - t0 < timeoutMs) {
            g.Shot(x, y);
            if (g.Hash() != baseline) return sw.Elapsed.TotalMilliseconds - t0;
        }
        return -1;
    }

    // Click-to-select: for each y, park the cursor, take a baseline of a
    // 12 px strip across the row, press and release the left button, and time
    // until the strip changes. Returns one latency per y (-1 = no change).
    public static double[] ClickLatencies(IntPtr h, int clickX, int[] ys, int stripX, int stripW, int settleMs) {
        var outp = new double[ys.Length];
        timeBeginPeriod(1);
        using (var g = new Grabber(stripW, 12)) {
            try {
                var sw = Stopwatch.StartNew();
                for (int i = 0; i < ys.Length; i++) {
                    MoveTo(clickX, ys[i]);
                    Thread.Sleep(settleMs);
                    g.Shot(stripX, ys[i] - 6);
                    ulong b = g.Hash();
                    double t0 = sw.Elapsed.TotalMilliseconds;
                    Click(clickX, ys[i]);
                    outp[i] = WaitForChange(g, stripX, ys[i] - 6, b, sw, t0, 2000);
                    Thread.Sleep(settleMs);
                }
            } finally { timeEndPeriod(1); }
        }
        return outp;
    }

    // Keypress-to-edit: click a cell to select it, wait, baseline the strip,
    // press F2 and time until the strip changes; Escape closes the editor.
    public static double[] EditLatencies(IntPtr h, int clickX, int[] ys, int stripX, int stripW, int settleMs) {
        var outp = new double[ys.Length];
        timeBeginPeriod(1);
        using (var g = new Grabber(stripW, 12)) {
            try {
                var sw = Stopwatch.StartNew();
                for (int i = 0; i < ys.Length; i++) {
                    MoveTo(clickX, ys[i]);
                    Thread.Sleep(settleMs);
                    Click(clickX, ys[i]);
                    Thread.Sleep(settleMs * 2);
                    g.Shot(stripX, ys[i] - 6);
                    ulong b = g.Hash();
                    double t0 = sw.Elapsed.TotalMilliseconds;
                    Key(0x71);
                    outp[i] = WaitForChange(g, stripX, ys[i] - 6, b, sw, t0, 2000);
                    Thread.Sleep(settleMs * 2);
                    Key(0x1B);
                    Thread.Sleep(settleMs * 2);
                }
            } finally { timeEndPeriod(1); }
        }
        return outp;
    }

    // Scroll: with the cursor over the grid, one input thread sends a wheel
    // notch (-120) every `notchMs` while this thread grabs a region of the
    // grid as fast as it can and records when its content changes. The run
    // stops `idleMs` after the last change (the end of the data) or at
    // `maxMs`. Changes that the display showed are frames the user saw.
    public static ScrollResult Scroll(int cursorX, int cursorY, int rx, int ry, int rw, int rh, int notchMs, int maxMs, int idleMs) {
        var res = new ScrollResult();
        var stamps = new List<double>();
        MoveTo(cursorX, cursorY);
        Thread.Sleep(300);
        timeBeginPeriod(1);
        using (var g = new Grabber(rw, rh)) {
            try {
                g.Shot(rx, ry);
                ulong last = g.Hash();
                var sw = Stopwatch.StartNew();
                bool stop = false;
                int notches = 0;
                var input = new Thread(() => {
                    double next = 0;
                    while (!Volatile.Read(ref stop)) {
                        double now = sw.Elapsed.TotalMilliseconds;
                        if (now >= next) {
                            mouse_event(0x0800, 0, 0, -120, UIntPtr.Zero);
                            Interlocked.Increment(ref notches);
                            next += notchMs;
                        } else {
                            Thread.Sleep(1);
                        }
                    }
                });
                input.Priority = ThreadPriority.AboveNormal;
                input.Start();
                double lastChange = 0;
                while (true) {
                    double now = sw.Elapsed.TotalMilliseconds;
                    if (now > maxMs) break;
                    if (stamps.Count > 0 && now - lastChange > idleMs) { res.ReachedEnd = true; break; }
                    if (stamps.Count == 0 && now > 3000) break;
                    g.Shot(rx, ry);
                    ulong hsh = g.Hash();
                    if (hsh != last) { last = hsh; lastChange = sw.Elapsed.TotalMilliseconds; stamps.Add(lastChange); }
                }
                Volatile.Write(ref stop, true);
                input.Join();
                res.Notches = notches;
                res.InputMs = sw.Elapsed.TotalMilliseconds;
            } finally { timeEndPeriod(1); }
        }
        res.FrameTimestampsMs = stamps.ToArray();
        return res;
    }

    public static void SaveClient(IntPtr h, string path) {
        GridRect c = Client(h);
        using (var g = new Grabber(c.W, c.H)) { g.Shot(c.X, c.Y); g.SavePng(path); }
    }
}

// A plain white full-screen window under the apps, so nothing behind a
// launched window (wallpaper, other apps' text) can be mistaken for its
// content while it starts. Closed when the run ends.
public static class Backdrop {
    static System.Windows.Forms.Form form;
    public static IntPtr Show() {
        IntPtr handle = IntPtr.Zero;
        var ready = new ManualResetEvent(false);
        var t = new Thread(() => {
            GridBench.MakeDpiAware();
            form = new System.Windows.Forms.Form();
            form.FormBorderStyle = System.Windows.Forms.FormBorderStyle.None;
            form.BackColor = System.Drawing.Color.White;
            form.StartPosition = System.Windows.Forms.FormStartPosition.Manual;
            form.Bounds = System.Windows.Forms.Screen.PrimaryScreen.Bounds;
            form.ShowInTaskbar = false;
            form.Text = "Grid benchmark backdrop";
            form.Shown += (s, e) => { handle = form.Handle; GridBench.BringToFront(form.Handle); ready.Set(); };
            System.Windows.Forms.Application.Run(form);
        });
        t.SetApartmentState(ApartmentState.STA);
        t.IsBackground = true;
        t.Start();
        ready.WaitOne(10000);
        return handle;
    }
    public static void Close() {
        if (form != null) { try { form.Invoke((Action)(() => form.Close())); } catch (Exception) { } }
    }
}
