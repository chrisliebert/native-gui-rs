# Temporary diagnostic script (B-209 investigation): dump child-window geometry of an example.
param([string]$Exe, [int]$WaitSeconds = 2)

$src = @'
using System;
using System.Text;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public class ChildProbe3 {
    public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc cb, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hWnd, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr hWnd, StringBuilder text, int max);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hWnd);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    static string Info(IntPtr h) {
        var sb = new StringBuilder(256); GetWindowTextW(h, sb, 256);
        var cn = new StringBuilder(64); GetClassNameW(h, cn, 64);
        RECT r; GetWindowRect(h, out r);
        return string.Format("hwnd={0} class={1} vis={2} text='{3}' rect=({4},{5})-({6},{7}) size={8}x{9}",
            h, cn, IsWindowVisible(h), sb, r.L, r.T, r.R, r.B, r.R - r.L, r.B - r.T);
    }
    public static string Run(uint targetPid) {
        var lines = new List<string>();
        IntPtr main = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr l) {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == targetPid && IsWindowVisible(h)) {
                var sb = new StringBuilder(256); GetWindowTextW(h, sb, 256);
                if (sb.Length > 0) { main = h; return false; }
            }
            return true;
        }, IntPtr.Zero);
        if (main == IntPtr.Zero) return "NO WINDOW";
        lines.Add("MAIN " + Info(main));
        EnumChildWindows(main, delegate(IntPtr h, IntPtr l) { lines.Add("CHILD " + Info(h)); return true; }, IntPtr.Zero);
        return string.Join("\n", lines);
    }
}
'@
Add-Type -TypeDefinition $src

$p = Start-Process -FilePath $Exe -PassThru
$deadline = (Get-Date).AddSeconds(15)
$result = "NO WINDOW"
while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500
    if ($p.HasExited) { $result = "PROCESS EXITED code=$($p.ExitCode)"; break }
    $result = [ChildProbe3]::Run([uint32]$p.Id)
    if ($result -ne "NO WINDOW") { break }
}
$result
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
