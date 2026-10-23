$env:NATIVE_GUI_KEYBOARD_AUTOCLOSE_MS = '6000'
$p = Start-Process target\debug\examples\gui_keyboard.exe -PassThru
Start-Sleep -Milliseconds 1500

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class WinTest {
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
    [DllImport("dwmapi.dll")]
    public static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int s);
    [DllImport("user32.dll")]
    public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
}
[StructLayout(LayoutKind.Sequential)]
public struct RECT {
    public int Left, Top, Right, Bottom;
}
"@

$h = (Get-Process -Id $p.Id).MainWindowHandle
Write-Host "HWND=$h"

$r1 = New-Object RECT
[WinTest]::GetWindowRect($h, [ref]$r1)
Write-Host "Unscaled GetWindowRect: $($r1.Left), $($r1.Top), $($r1.Right), $($r1.Bottom)"

$e1 = New-Object RECT
[WinTest]::DwmGetWindowAttribute($h, 9, [ref]$e1, 16)
Write-Host "DwmGetWindowAttribute: $($e1.Left), $($e1.Top), $($e1.Right), $($e1.Bottom)"

[WinTest]::SetThreadDpiAwarenessContext([IntPtr](-4)) # PerMonitorV2

$r2 = New-Object RECT
[WinTest]::GetWindowRect($h, [ref]$r2)
Write-Host "DpiAware GetWindowRect: $($r2.Left), $($r2.Top), $($r2.Right), $($r2.Bottom)"

Add-Type -AssemblyName System.Drawing

$w = $r2.Right - $r2.Left
$h_size = $r2.Bottom - $r2.Top
$bmp = New-Object System.Drawing.Bitmap $w, $h_size
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
[WinTest]::PrintWindow($h, $hdc, 2)
$g.ReleaseHdc($hdc)
$g.Dispose()

$bmp.Save("scratch/pw_test.png", [System.Drawing.Imaging.ImageFormat]::Png)
Write-Host "Saved scratch/pw_test.png ($w x $h_size)"
