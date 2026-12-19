# Automated Windows (Win32) GUI Screenshot Capture Script
# Captures native Win32 window screenshots for Native GUI examples.
#
# Captures are always cropped to the example's own top-level window:
#   1. the window of the launched process is located by enumeration (never the
#      foreground window, which may belong to the editor or another app),
#      console host windows are never selected (a console-subsystem example
#      also owns one, and it is often larger than the real GUI window), and
#      only windows whose class starts with "NativeGuiRs" are eligible,
#   2. window rectangles are read as physical pixels (thread DPI awareness),
#      so the crop matches the on-screen window exactly,
#   3. the window is raised above overlapping windows before the region is
#      copied from the screen.
# Example binaries embed an execution-level `asInvoker` manifest (root
# build.rs), so UAC installer detection cannot misclassify keyword-bearing
# names such as `gui_event_dispatch` ("dispatch" contains "patch") and every
# example launches from its original path in the caller's unelevated context;
# a launch refusal fails the capture loudly instead of prompting or copying.
# The desktop is never saved as a fallback; use -FullScreen to request it.
# With -Preview the example's builder preview window is captured beside the
# cell as <example>_preview.png.

[CmdletBinding()]
param(
    [ValidateSet('All', 'Widgets', 'Apps', 'Demos')]
    [string]$Category = 'All',

    # One or more example names (`-Example a,b` or repeated); explicit names
    # override -Category.
    [string[]]$Example = @(),

    [double]$Delay = 2.0,

    [double]$WindowTimeout = 15.0,

    [string]$OutputDir = 'docs\screenshots\windows',

    [switch]$SkipBuild,

    [switch]$FullScreen,

    # Also capture the example's builder preview where one exists.
    # After the main capture the example's own menu is driven: a design
    # template is seeded when the example offers one (an empty design previews
    # blank), then the preview command is invoked, and the second window it
    # opens is saved beside the cell as <example>_preview.png. Examples
    # without a preview menu item are skipped; a failed preview never fails
    # the cell capture.
    [switch]$Preview,

    # Capture action showcase tour steps
    [switch]$Showcase,
    [string[]]$Step = @(),

    # Print per-example settle timings and scoped environment overrides without
    # creating directories/fixtures, building, or launching processes.
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

# `Start-Process -Wait` also waits for every process the child started. The
# MSVC linker leaves vctip.exe (Visual Studio telemetry) running for minutes
# after cargo exits, which stalled each build step by up to 15 minutes. Wait
# for cargo itself only.
function Wait-CargoProcess([System.Diagnostics.Process]$Process) {
    $null = $Process.Handle  # keep the handle so ExitCode stays readable
    $Process.WaitForExit()
}
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

# Restores per-example capture-hook environment.
function Restore-CaptureEnv {
    param([hashtable]$Map)
    foreach ($name in $Map.Keys) {
        if ($null -eq $Map[$name]) {
            Remove-Item "Env:\$name" -ErrorAction SilentlyContinue
        }
        else {
            Set-Item "Env:\$name" $Map[$name]
        }
    }
}

# Every example process this script launches is tracked and stopped on all
# exit paths - normal completion, a failed example, a terminating error,
# Ctrl+C - so an interrupted capture cannot leave a resident example holding
# target\debug\examples\<name>.exe and blocking the next link step (LNK1104
# "cannot open file"). Diagnose leftovers with
# `scripts/check_stale_target_processes.ps1` (add -Kill to stop them).
$script:LaunchedExamples = New-Object System.Collections.Generic.List[object]

function Stop-LaunchedExamples {
    # Enumerate by index: `@($list)` over a generic list holding Process objects
    # throws "Argument types do not match" on Windows PowerShell 5.1.
    while ($script:LaunchedExamples.Count -gt 0) {
        $child = $script:LaunchedExamples[0]
        $script:LaunchedExamples.RemoveAt(0)
        if ($child -and -not $child.HasExited) {
            Stop-Process -Id $child.Id -Force -ErrorAction SilentlyContinue
        }
    }
}

# Add Win32 window discovery, geometry, and capture helpers
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public struct RECT {
    public int Left;
    public int Top;
    public int Right;
    public int Bottom;
}

public struct WIN32_POINT {
    public int X;
    public int Y;
}

public class Win32Capture {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumChildWindows(IntPtr hWndParent, EnumWindowsProc callback, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    public static extern bool ClientToScreen(IntPtr hWnd, ref WIN32_POINT lpPoint);

    [DllImport("user32.dll")]
    public static extern IntPtr GetParent(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool IsIconic(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int x, int y, int cx, int cy, uint flags);

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);

    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern IntPtr GetMenu(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern IntPtr GetSubMenu(IntPtr hMenu, int nPos);

    [DllImport("user32.dll")]
    public static extern int GetMenuItemCount(IntPtr hMenu);

    [DllImport("user32.dll")]
    public static extern uint GetMenuItemID(IntPtr hMenu, int nPos);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetMenuStringW(IntPtr hMenu, uint uIDItem, System.Text.StringBuilder lpString, int cchMax, uint flags);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowTextLength(IntPtr hWnd);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassNameW(IntPtr hWnd, System.Text.StringBuilder lpClassName, int nMaxCount);

    [DllImport("user32.dll", EntryPoint = "GetWindowLongW")]
    public static extern int GetWindowLong(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll")]
    public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);

    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern IntPtr GetThreadDpiAwarenessContext();

    [DllImport("user32.dll")]
    public static extern int GetAwarenessFromDpiAwarenessContext(IntPtr value);

    [DllImport("dwmapi.dll")]
    public static extern int DwmGetWindowAttribute(IntPtr hWnd, int attribute, out RECT value, int size);

    [DllImport("dwmapi.dll")]
    public static extern int DwmFlush();

    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);

    [DllImport("kernel32.dll")]
    public static extern uint GetCurrentThreadId();

    [DllImport("user32.dll")]
    public static extern bool BringWindowToTop(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool UpdateWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool RedrawWindow(IntPtr hWnd, IntPtr lprcUpdate, IntPtr hrgnUpdate, uint flags);

    public static readonly IntPtr HWND_TOPMOST = new IntPtr(-1);
    public static readonly IntPtr HWND_NOTOPMOST = new IntPtr(-2);
    public static readonly IntPtr DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = new IntPtr(-4);
    public const uint SWP_NOSIZE = 0x0001;
    public const uint SWP_NOMOVE = 0x0002;
    public const uint SWP_SHOWWINDOW = 0x0040;
    public const int SW_RESTORE = 9;
    public const int DWMWA_EXTENDED_FRAME_BOUNDS = 9;
    public const uint WM_COMMAND = 0x0111;
    private const int GWL_EXSTYLE = -20;
    private const int WS_EX_TOOLWINDOW = 0x00000080;

    /// <summary>
    /// Largest visible, titled, non-tool top-level window of the process.
    /// Console host windows and dialog boxes (#32770) are never candidates. When supplied, expectedClass
    /// restricts selection to the example's known native window class.
    /// </summary>
    public static IntPtr FindWindowForProcess(uint processId, string expectedClass) {
        IntPtr best = IntPtr.Zero;
        long bestArea = 0;
        IntPtr bestNative = IntPtr.Zero;
        long bestNativeArea = 0;
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            uint windowProcessId;
            GetWindowThreadProcessId(hWnd, out windowProcessId);
            if (windowProcessId != processId) { return true; }
            if (!IsWindowVisible(hWnd) || IsIconic(hWnd)) { return true; }
            if ((GetWindowLong(hWnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW) != 0) { return true; }
            if (GetWindowTextLength(hWnd) == 0) { return true; }
            string className = GetWindowClassName(hWnd);
            if (IsConsoleWindowClass(className)) { return true; }
            if (className.Equals("#32770", StringComparison.OrdinalIgnoreCase)) { return true; }
            if (!String.IsNullOrEmpty(expectedClass) && !className.Equals(expectedClass, StringComparison.OrdinalIgnoreCase)) { return true; }
            RECT rect;
            if (!GetWindowRect(hWnd, out rect)) { return true; }
            long width = rect.Right - rect.Left;
            long height = rect.Bottom - rect.Top;
            if (width < 80 || height < 80) { return true; }
            long area = width * height;
            if (className.StartsWith("NativeGuiRs", StringComparison.OrdinalIgnoreCase)) {
                if (area > bestNativeArea) {
                    bestNativeArea = area;
                    bestNative = hWnd;
                }
            } else if (String.IsNullOrEmpty(expectedClass)) {
                if (area > bestArea) {
                    bestArea = area;
                    best = hWnd;
                }
            }
            return true;
        }, IntPtr.Zero);
        if (!String.IsNullOrEmpty(expectedClass)) { return bestNative != IntPtr.Zero ? bestNative : best; }
        return bestNative != IntPtr.Zero ? bestNative : best;
    }

    /// <summary>Window class of a top-level window, or an empty string when unavailable.</summary>
    public static string GetWindowClassName(IntPtr hWnd) {
        System.Text.StringBuilder buffer = new System.Text.StringBuilder(256);
        int length = GetClassNameW(hWnd, buffer, buffer.Capacity);
        return length > 0 ? buffer.ToString(0, length) : string.Empty;
    }

    /// <summary>
    /// True for console host windows (classic conhost, ConPTY conhost, and
    /// Windows Terminal), which must never be captured as the example window.
    /// </summary>
    public static bool IsConsoleWindowClass(string className) {
        if (String.IsNullOrEmpty(className)) { return false; }
        return className.Equals("ConsoleWindowClass", StringComparison.OrdinalIgnoreCase)
            || className.Equals("PseudoConsoleWindow", StringComparison.OrdinalIgnoreCase)
            || className.Equals("CASCADIA_HOSTING_WINDOW_CLASS", StringComparison.OrdinalIgnoreCase);
    }

    /// <summary>Visible window frame without the invisible resize border of GetWindowRect.</summary>
    public static bool GetExtendedFrameBounds(IntPtr hWnd, out RECT rect) {
        try {
            if (DwmGetWindowAttribute(hWnd, DWMWA_EXTENDED_FRAME_BOUNDS, out rect, Marshal.SizeOf(typeof(RECT))) == 0) {
                return true;
            }
        } catch {
        }
        return GetWindowRect(hWnd, out rect);
    }

    /// <summary>
    /// Makes this thread per-monitor DPI aware so window rectangles are
    /// physical pixels. Returns the previous context, or IntPtr.Zero when the
    /// host cannot change awareness (caller then scales rectangles itself).
    /// </summary>
    public static IntPtr EnablePhysicalPixels() {
        try {
            return SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        } catch {
            return IntPtr.Zero;
        }
    }

    /// <summary>Display scale for hosts that remain DPI-unaware, else 1.0.</summary>
    public static double GetCoordinateScale(IntPtr hWnd) {
        try {
            int awareness = GetAwarenessFromDpiAwarenessContext(GetThreadDpiAwarenessContext());
            if (awareness != 0) { return 1.0; }
        } catch {
        }
        try {
            uint dpi = GetDpiForWindow(hWnd);
            if (dpi >= 96) { return dpi / 96.0; }
        } catch {
        }
        return 1.0;
    }

    public static RECT ToPhysical(RECT rect, double scale) {
        if (scale == 1.0) { return rect; }
        RECT physical;
        physical.Left = (int)Math.Round(rect.Left * scale);
        physical.Top = (int)Math.Round(rect.Top * scale);
        physical.Right = (int)Math.Round(rect.Right * scale);
        physical.Bottom = (int)Math.Round(rect.Bottom * scale);
        return physical;
    }

    public static void BringToFront(IntPtr hWnd) {
        IntPtr foreWnd = GetForegroundWindow();
        uint foreProcId;
        uint foreThread = GetWindowThreadProcessId(foreWnd, out foreProcId);
        uint appThread = GetCurrentThreadId();
        if (foreThread != 0 && foreThread != appThread) {
            AttachThreadInput(foreThread, appThread, true);
        }
        ShowWindow(hWnd, SW_RESTORE);
        SetWindowPos(hWnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        BringWindowToTop(hWnd);
        SetForegroundWindow(hWnd);
        if (foreThread != 0 && foreThread != appThread) {
            AttachThreadInput(foreThread, appThread, false);
        }
        // Flush only pending dirty regions across children (RDW_ALLCHILDREN | RDW_UPDATENOW);
        // avoid RDW_INVALIDATE | RDW_ERASE (0x0585) cross-process, which erases ListBox,
        // DataGrid, GroupBox, and Tabs mid-render.
        RedrawWindow(hWnd, IntPtr.Zero, IntPtr.Zero, 0x0180);
        UpdateWindow(hWnd);
    }

    public static void ReleaseTopMost(IntPtr hWnd) {
        SetWindowPos(hWnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    }

    /// <summary>
    /// First depth-first menu item whose label contains the match, as
    /// "label||id", or null when the window has no such item.
    /// </summary>
    public static string FindMenuItem(IntPtr hWnd, string match) {
        IntPtr bar = GetMenu(hWnd);
        if (bar == IntPtr.Zero) { return null; }
        return WalkMenu(bar, match);
    }

    private static string WalkMenu(IntPtr menu, string match) {
        int count = GetMenuItemCount(menu);
        for (int i = 0; i < count; i++) {
            uint id = GetMenuItemID(menu, i);
            if (id != 0u && id != 0xFFFFFFFFu) {
                System.Text.StringBuilder label = new System.Text.StringBuilder(256);
                GetMenuStringW(menu, id, label, label.Capacity, 0);
                string text = label.ToString().Replace("&", "");
                if (text.IndexOf(match, StringComparison.OrdinalIgnoreCase) >= 0) {
                    return text + "||" + id.ToString();
                }
            }
            IntPtr sub = GetSubMenu(menu, i);
            if (sub != IntPtr.Zero) {
                string inner = WalkMenu(sub, match);
                if (inner != null) { return inner; }
            }
        }
        return null;
    }

    /// <summary>
    /// Posts WM_COMMAND for the first menu item matching the label substring,
    /// exactly as a real menu click would. Returns the invoked
    /// "label (id N)" description, or null when no item matches.
    /// </summary>
    public static string PostMenuItem(IntPtr hWnd, string match) {
        string hit = FindMenuItem(hWnd, match);
        if (hit == null) { return null; }
        int separator = hit.LastIndexOf("||", StringComparison.Ordinal);
        string label = hit.Substring(0, separator);
        uint id = uint.Parse(hit.Substring(separator + 2));
        PostMessage(hWnd, WM_COMMAND, (IntPtr)id, IntPtr.Zero);
        return label + " (id " + id + ")";
    }

    /// <summary>
    /// Largest visible non-console top-level window of the process other than
    /// <paramref name="exclude"/> - used to pick up the builder preview window
    /// the preview command opens. A window whose class starts with
    /// "NativeGuiRs" is preferred, mirroring FindWindowForProcess.
    /// </summary>
    public static IntPtr FindSecondaryWindowForProcess(uint processId, IntPtr exclude) {
        IntPtr best = IntPtr.Zero;
        long bestArea = 0;
        IntPtr bestNative = IntPtr.Zero;
        long bestNativeArea = 0;
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            if (hWnd == exclude) { return true; }
            uint windowProcessId;
            GetWindowThreadProcessId(hWnd, out windowProcessId);
            if (windowProcessId != processId) { return true; }
            if (!IsWindowVisible(hWnd) || IsIconic(hWnd)) { return true; }
            if ((GetWindowLong(hWnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW) != 0) { return true; }
            string className = GetWindowClassName(hWnd);
            if (IsConsoleWindowClass(className)) { return true; }
            if (className.Equals("#32770", StringComparison.OrdinalIgnoreCase)) { return true; }
            RECT rect;
            if (!GetWindowRect(hWnd, out rect)) { return true; }
            long width = rect.Right - rect.Left;
            long height = rect.Bottom - rect.Top;
            if (width < 80 || height < 80) { return true; }
            long area = width * height;
            if (area > bestArea) { bestArea = area; best = hWnd; }
            if (className.StartsWith("NativeGuiRs", StringComparison.OrdinalIgnoreCase) && area > bestNativeArea) {
                bestNativeArea = area;
                bestNative = hWnd;
            }
            return true;
        }, IntPtr.Zero);
        return bestNative != IntPtr.Zero ? bestNative : best;
    }
}
'@

$WidgetExamples = @(
    'gui_widget_window',
    'gui_widget_container',
    'gui_widget_container_directions',
    'gui_widget_container_scroll',
    'gui_widget_label',
    'gui_widget_link_label',
    'gui_widget_button',
    'gui_widget_checkbox',
    'gui_widget_radio_button',
    'gui_widget_combo_box',
    'gui_widget_slider',
    'gui_widget_spin_box',
    'gui_widget_separator',
    'gui_widget_group_box',
    'gui_widget_tabs',
    'gui_widget_image',
    'gui_widget_date_picker',
    'gui_widget_calendar',
    'gui_widget_list_view',
    'gui_widget_tree_view',
    'gui_widget_split_pane',
    'gui_widget_progress_bar',
    'gui_widget_rich_text',
    'gui_widget_canvas',
    'gui_widget_property_grid',
    'gui_widget_styled_text',
    'gui_widget_webview',
    'gui_widget_data_list',
    'gui_widget_data_grid',
    'gui_widget_toolbar',
    'gui_widget_text_input',
    'gui_widget_text_area',
    'gui_widget_alert_dialog',
    'gui_widget_file_chooser_dialog',
    'gui_widget_color_dialog',
    'gui_widget_font_dialog',
    'gui_dialog_confirm',
    'gui_widget_multi_select',
    'gui_widget_background_colors',
    'gui_widget_theme',
    'gui_widget_vulkan_canvas'
)

$AppExamples = @(
    'gui_todo_board',
    'gui_file_manager',
    'gui_batch_renamer',
    'gui_text_editor',
    'gui_calculator',
    'gui_wysiwyg_editor',
    'gui_controls_lab',
    'gui_preferences',
    'gui_wizard',
    'gui_drawing_board',
    'gui_photo_gallery',
    'gui_example_browser',
    'gui_csv_editor',
    'gui_http_inspector',
    'gui_job_runner',
    'gui_log_viewer',
    'gui_markdown_editor',
    'gui_sqlite_explorer'
)

$DemoExamples = @(
    'gui_multi_widget',
    'gui_spin_control',
    'gui_declarative_demo',
    'gui_event_dispatch',
    'gui_menu_example',
    'gui_gpu_paint',
    'gui_background_tasks',
    'gui_process_monitor',
    'gui_taborder',
    'gui_keyboard',
    'gui_access',
    'gui_artprov',
    'gui_calendar_planner',
    'gui_download_manager',
    'gui_folder_watcher',
    'gui_socket_chat',
    'gui_spreadsheet',
    'gui_form_validation',
    'gui_multi_state_tabs',
    'gui_tray_icon',
    'gui_multi_select_dropdown'
)

$RootDir = Split-Path -Parent $PSScriptRoot
Set-Location $RootDir

$TargetExamples = @()

if ($Example.Count -gt 0) {
    foreach ($entry in $Example) {
        foreach ($sub in ($entry -split ',')) {
            $trimmed = $sub.Trim()
            if (-not [string]::IsNullOrEmpty($trimmed)) {
                $TargetExamples += $trimmed
            }
        }
    }
} elseif ($Showcase) {
    Get-ChildItem -Path (Join-Path $RootDir "apps\native-gui-examples\examples") -Filter "gui_*.rs" | ForEach-Object {
        $content = [System.IO.File]::ReadAllText($_.FullName)
        if ($content -match "showcase::mode_from_env") {
            $TargetExamples += $_.BaseName
        }
    }
} else {
    if ($Category -eq 'All' -or $Category -eq 'Widgets') { $TargetExamples += $WidgetExamples }
    if ($Category -eq 'All' -or $Category -eq 'Apps') { $TargetExamples += $AppExamples }
    if ($Category -eq 'All' -or $Category -eq 'Demos') { $TargetExamples += $DemoExamples }
}

$DefaultOutDir = Join-Path $RootDir 'docs\screenshots\windows'
$BaseOutDir = if ([System.IO.Path]::IsPathRooted($OutputDir)) { $OutputDir } else { Join-Path $RootDir $OutputDir }
$IsCanonicalOutput = [System.IO.Path]::GetFullPath($BaseOutDir).TrimEnd('\', '/') -ieq [System.IO.Path]::GetFullPath($DefaultOutDir).TrimEnd('\', '/')
$WidgetsOutDir = Join-Path $BaseOutDir "widgets"
$AppsOutDir = Join-Path $BaseOutDir "apps"
$DemosOutDir = Join-Path $BaseOutDir "demos"
$ShowcaseOutDir = Join-Path $BaseOutDir "showcase"

if (-not $DryRun) {
    New-Item -ItemType Directory -Force -Path $BaseOutDir | Out-Null
    New-Item -ItemType Directory -Force -Path $WidgetsOutDir | Out-Null
    New-Item -ItemType Directory -Force -Path $AppsOutDir | Out-Null
    New-Item -ItemType Directory -Force -Path $DemosOutDir | Out-Null
    if ($Showcase) {
        New-Item -ItemType Directory -Force -Path $ShowcaseOutDir | Out-Null
    }
}

Write-Host "========================================================" -ForegroundColor Cyan
Write-Host " native-gui Windows Screenshot Capture Tool" -ForegroundColor Cyan
Write-Host " Target Category: $Category | Examples to capture: $($TargetExamples.Count)" -ForegroundColor Cyan
Write-Host " Output Directory: $BaseOutDir" -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan

function Test-UniformBitmap {
    param([System.Drawing.Bitmap]$Bitmap)
    $stepX = [Math]::Max(1, [int]($Bitmap.Width / 16))
    $stepY = [Math]::Max(1, [int]($Bitmap.Height / 16))
    $first = $Bitmap.GetPixel(0, 0)
    for ($x = 0; $x -lt $Bitmap.Width; $x += $stepX) {
        for ($y = 0; $y -lt $Bitmap.Height; $y += $stepY) {
            $pixel = $Bitmap.GetPixel($x, $y)
            if ($pixel.R -ne $first.R -or $pixel.G -ne $first.G -or $pixel.B -ne $first.B) {
                return $false
            }
        }
    }
    return $true
}

# Captures one window via PrintWindow by combining PW_RENDERFULLCONTENT (flags=2)
# for the Windows 11 DWM frame, text `Static` labels, and `SysMonthCal32`
# calendars with synchronous WM_PRINT (flags=0) for the client area. On
# locked/unattended Windows 11 desktops DWM composition can stall on ListBox rows,
# owner-drawn buttons (ODT_BUTTON), and RichEdit lines under flags=2 alone, while
# full-client flags=0 blanks `SysMonthCal32` and can drop the bottom-most text
# `Static` child in Z-order; restoring non-empty text `Static` and `SysMonthCal32`
# rects from flags=2 yields both complete child controls and labels.
function Capture-PrintWindowBitmap {
    param(
        [IntPtr]$hWnd,
        [int]$Inset = 0,
        [double]$Scale = 1.0
    )
    $nativeRect = New-Object RECT
    if (-not [Win32Capture]::GetExtendedFrameBounds($hWnd, [ref]$nativeRect)) { return $null }
    $winRect = New-Object RECT
    if (-not [Win32Capture]::GetWindowRect($hWnd, [ref]$winRect)) { return $null }
    $clientRect = New-Object RECT
    $hasClient = [Win32Capture]::GetClientRect($hWnd, [ref]$clientRect)
    $clientPt = New-Object WIN32_POINT
    if ($hasClient) {
        $hasClient = [Win32Capture]::ClientToScreen($hWnd, [ref]$clientPt)
    }

    $pw2RestoreRects = New-Object System.Collections.Generic.List[RECT]
    $childProc = [Win32Capture+EnumWindowsProc]{
        param([IntPtr]$child, [IntPtr]$lParam)
        if (-not [Win32Capture]::IsWindowVisible($child)) { return $true }
        $cls = [Win32Capture]::GetWindowClassName($child)
        $restoreFromPw2 = ($cls -eq 'SysMonthCal32')
        if (-not $restoreFromPw2 -and $cls -eq 'Static' -and [Win32Capture]::GetWindowTextLength($child) -gt 0) {
            $staticType = [Win32Capture]::GetWindowLong($child, -16) -band 0x1F
            # Text alignment types: SS_LEFT(0), SS_CENTER(1), SS_RIGHT(2), SS_SIMPLE(0xB), SS_LEFTNOWORDWRAP(0xC)
            $restoreFromPw2 = ($staticType -in @(0, 1, 2, 0xB, 0xC))
        }
        if ($restoreFromPw2) {
            $cr = New-Object RECT
            if ([Win32Capture]::GetWindowRect($child, [ref]$cr)) {
                $parent = [Win32Capture]::GetParent($child)
                if ($parent -ne [IntPtr]::Zero -and $parent -ne $hWnd) {
                    $pr = New-Object RECT
                    if ([Win32Capture]::GetWindowRect($parent, [ref]$pr)) {
                        $cr.Left = [Math]::Max($cr.Left, $pr.Left)
                        $cr.Top = [Math]::Max($cr.Top, $pr.Top)
                        $cr.Right = [Math]::Min($cr.Right, $pr.Right)
                        $cr.Bottom = [Math]::Min($cr.Bottom, $pr.Bottom)
                    }
                }
                if ($Scale -ne 1.0) { $cr = [Win32Capture]::ToPhysical($cr, $Scale) }
                if (($cr.Right - $cr.Left) -gt 1 -and ($cr.Bottom - $cr.Top) -gt 1) {
                    $pw2RestoreRects.Add($cr)
                }
            }
        }
        return $true
    }
    [Win32Capture]::EnumChildWindows($hWnd, $childProc, [IntPtr]::Zero) | Out-Null

    if ($Scale -ne 1.0) {
        $winRect = [Win32Capture]::ToPhysical($winRect, $Scale)
        $nativeRect = [Win32Capture]::ToPhysical($nativeRect, $Scale)
        if ($hasClient) {
            $clientPt.X = [int][Math]::Round($clientPt.X * $Scale)
            $clientPt.Y = [int][Math]::Round($clientPt.Y * $Scale)
            $clientRect = [Win32Capture]::ToPhysical($clientRect, $Scale)
        }
    }
    if ($Inset -gt 0 -and ($nativeRect.Right - $nativeRect.Left) -gt ($Inset * 2) -and ($nativeRect.Bottom - $nativeRect.Top) -gt ($Inset * 2)) {
        $nativeRect.Left += $Inset
        $nativeRect.Top += $Inset
        $nativeRect.Right -= $Inset
        $nativeRect.Bottom -= $Inset
    }
    $fullWidth = $winRect.Right - $winRect.Left
    $fullHeight = $winRect.Bottom - $winRect.Top
    if ($fullWidth -le 50 -or $fullHeight -le 50) { return $null }
    $cropX = [Math]::Max(0, $nativeRect.Left - $winRect.Left)
    $cropY = [Math]::Max(0, $nativeRect.Top - $winRect.Top)
    $cropW = [Math]::Max(1, [Math]::Min($fullWidth - $cropX, $nativeRect.Right - $nativeRect.Left))
    $cropH = [Math]::Max(1, [Math]::Min($fullHeight - $cropY, $nativeRect.Bottom - $nativeRect.Top))
    if ($cropW -le 50 -or $cropH -le 50) { return $null }

    $pw2Bmp = New-Object System.Drawing.Bitmap $fullWidth, $fullHeight
    $pw2G = [System.Drawing.Graphics]::FromImage($pw2Bmp)
    $hdc2 = $pw2G.GetHdc()
    [Win32Capture]::PrintWindow($hWnd, $hdc2, 2) | Out-Null   # PW_RENDERFULLCONTENT
    $pw2G.ReleaseHdc($hdc2)
    $pw2G.Dispose()

    $outBmp = New-Object System.Drawing.Bitmap $pw2Bmp
    $graphics = [System.Drawing.Graphics]::FromImage($outBmp)

    if ($hasClient) {
        $cx = $clientPt.X - $winRect.Left
        $cy = $clientPt.Y - $winRect.Top
        $clLeft = [Math]::Max(0, $cx)
        $clTop = [Math]::Max(0, $cy)
        $clRight = [Math]::Min($fullWidth, $cx + ($clientRect.Right - $clientRect.Left))
        $clBottom = [Math]::Min($fullHeight, $cy + ($clientRect.Bottom - $clientRect.Top))
        if ($clRight -gt $clLeft -and $clBottom -gt $clTop) {
            $clientBmp = New-Object System.Drawing.Bitmap $fullWidth, $fullHeight
            $cg = [System.Drawing.Graphics]::FromImage($clientBmp)
            $chdc = $cg.GetHdc()
            [Win32Capture]::PrintWindow($hWnd, $chdc, 0) | Out-Null   # synchronous WM_PRINT
            $cg.ReleaseHdc($chdc)
            $cg.Dispose()
            $rect = New-Object System.Drawing.Rectangle $clLeft, $clTop, ($clRight - $clLeft), ($clBottom - $clTop)
            $graphics.DrawImage($clientBmp, $rect, $rect, [System.Drawing.GraphicsUnit]::Pixel)
            $clientBmp.Dispose()

            foreach ($sr in $pw2RestoreRects) {
                $rl = [Math]::Max($clLeft, $sr.Left - $winRect.Left)
                $rt = [Math]::Max($clTop, $sr.Top - $winRect.Top)
                $rr = [Math]::Min($clRight, $sr.Right - $winRect.Left)
                $rb = [Math]::Min($clBottom, $sr.Bottom - $winRect.Top)
                if ($rr -gt $rl -and $rb -gt $rt) {
                    $sRect = New-Object System.Drawing.Rectangle $rl, $rt, ($rr - $rl), ($rb - $rt)
                    $graphics.DrawImage($pw2Bmp, $sRect, $sRect, [System.Drawing.GraphicsUnit]::Pixel)
                }
            }
        }
    }
    $graphics.Dispose()
    $pw2Bmp.Dispose()

    $cropRect = New-Object System.Drawing.Rectangle $cropX, $cropY, $cropW, $cropH
    $bmp = $outBmp.Clone($cropRect, $outBmp.PixelFormat)
    $outBmp.Dispose()
    return $bmp
}

# Renders one window into its own bitmap via PrintWindow
# (PW_RENDERFULLCONTENT) and saves it as PNG. Used for the builder
# preview window, which may sit behind the editor window - a screen copy could
# pick up whatever overlaps it. Returns $false when the window is unreasonably
# small or renders blank.
function Save-PrintWindowCapture {
    param(
        [IntPtr]$hWnd,
        [string]$Path
    )
    $prevCtx = [Win32Capture]::EnablePhysicalPixels()
    $scale = if ($prevCtx -eq [IntPtr]::Zero) { [Win32Capture]::GetCoordinateScale($hWnd) } else { 1.0 }
    $bmp = Capture-PrintWindowBitmap -hWnd $hWnd -Inset 0 -Scale $scale
    if ($null -eq $bmp) { return $false }

    if (Test-UniformBitmap $bmp) {
        $bmp.Dispose()
        return $false
    }
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return $true
}

$SuccessCount = 0
$FailCount = 0

# The capture loop runs inside a try/finally so every tracked example
# process is stopped on all exit paths, including Ctrl+C (finally blocks still
# run while the pipeline stops).
try {
foreach ($ex in $TargetExamples) {
    Write-Host "`n>>> Processing [$ex]..." -ForegroundColor Yellow

    # E2E Scenario-driven capture: delegate dialog & multi-state flows to native-gui-e2e
    $e2eScenarios = @()
    if ($ex -in $e2eScenarios) {
        Write-Host "  Executing E2E scenario capture for $ex..."
        # The seeder writes the canonical apps/ or widgets/ asset and nothing
        # at the lane root; verify exactly what it produced.
        $e2eSubfolder = if ($ex -in $AppExamples) { $AppsOutDir } elseif ($ex -eq 'gui_gpu_paint') { $DemosOutDir } else { $WidgetsOutDir }
        $e2eDest = Join-Path $e2eSubfolder "$ex.png"
        try {
            $e2eProc = Start-Process -FilePath "cargo" -ArgumentList "test --features e2e,windows-backend --test e2e_gallery_scenarios test_seed_windows_gallery_captures -- --nocapture" -NoNewWindow -PassThru
            Wait-CargoProcess $e2eProc
            if ($e2eProc.ExitCode -eq 0 -and (Test-Path $e2eDest)) {
                Write-Host "  [OK] E2E scenario captured: $e2eDest" -ForegroundColor Green
                $SuccessCount++
                continue
            }
        }
        catch {
            Write-Host "  E2E scenario runner fallback to executable launch..."
        }
    }

    # Examples that enable deterministic screenshot mode across every platform
    # lane (mirrors capture_linux_screenshots.sh).
    $screenshotModeExamples = @(
        'gui_gpu_paint',
        'gui_todo_board',
        'gui_download_manager',
        'gui_socket_chat',
        'gui_sqlite_explorer'
    )

    # Decouple extra settle intervals from env/fixture setup so examples like
    # gui_download_manager, gui_socket_chat, and gui_sqlite_explorer still get
    # NATIVE_GUI_SCREENSHOT_MODE=1.
    $extraSettle = switch ($ex) {
        'gui_photo_gallery'    { 4 }
        'gui_download_manager' { 1 }
        'gui_socket_chat'      { 0.5 }
        # Its custom menu and toolbar intermittently miss the default settle
        # interval; match the longer wait that produced complete frames.
        'gui_sqlite_explorer'  { 3 }
        default                { 0 }
    }

    if ($DryRun) {
        $plannedEnv = @()
        if ($ex -in $screenshotModeExamples) {
            $plannedEnv += 'NATIVE_GUI_SCREENSHOT_MODE=1'
        } else {
            $plannedEnv += 'NATIVE_GUI_SCREENSHOT_MODE=<unset>'
        }
        if ($ex -eq 'gui_tray_icon') {
            $plannedEnv += 'NATIVE_GUI_FORCE_SYSTEM_TRAY=1'
        }
        if ($ex -eq 'gui_multi_select_dropdown') {
            $plannedEnv += 'NATIVE_GUI_DROPDOWN_OPEN=1'
        }
        if ($ex -eq 'gui_photo_gallery') {
            $plannedEnv += 'NATIVE_GUI_GALLERY_FOLDER=<scratch-samples>'
            $plannedEnv += 'APPDATA=<scratch-appdata>'
        }
        if ($ex -eq 'gui_download_manager') {
            $plannedEnv += 'APPDATA=<scratch-download-manager-appdata>'
        }
        if ($ex -eq 'gui_file_manager') {
            $plannedEnv += 'NATIVE_GUI_FILE_MANAGER_FOLDER=<public-sample-home>'
            $plannedEnv += 'APPDATA=<scratch-appdata>'
        }
        if ($ex -eq 'gui_batch_renamer') {
            $plannedEnv += 'NATIVE_GUI_BATCH_RENAMER_FOLDER=<scratch-batch-renamer>'
        }
        if ($ex -eq 'gui_preferences' -or $ex -eq 'gui_wysiwyg_editor') {
            $plannedEnv += 'APPDATA=<public-capture-appdata>'
        }
        Write-Host "  [DRY-RUN] $ex : settle=${Delay}s + ${extraSettle}s | $($plannedEnv -join ', ')" -ForegroundColor Cyan
        $SuccessCount++
        continue
    }

    if (-not $SkipBuild) {
        Write-Host "  Building $ex (windows-backend)..."
        try {
            # The WebView example also needs the opt-in `webview` feature.
            $features = if ($ex -eq 'gui_widget_webview') { 'windows-backend,webview' } else { 'windows-backend' }
            $buildProc = Start-Process -FilePath "cargo" -ArgumentList "build --features $features --example $ex" -NoNewWindow -PassThru
            Wait-CargoProcess $buildProc
            $buildExitCode = $buildProc.ExitCode
        }
        catch {
            $buildExitCode = -1
        }
        if ($buildExitCode -ne 0) {
            Write-Host "  [FAIL] Failed to build $ex" -ForegroundColor Red
            $FailCount++
            continue
        }
    }

    $cargoTarget = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $RootDir "target" }
    $exePath = Join-Path $cargoTarget "debug\examples\$ex.exe"
    if (-not (Test-Path $exePath)) {
        Write-Host "  [FAIL] Binary not found at $exePath" -ForegroundColor Red
        $FailCount++
        continue
    }

    # The photo-gallery example documents
    # `NATIVE_GUI_GALLERY_FOLDER` as the capture hook (its header, lines 11-14), so
    # seed a deterministic synthetic sample set and pin APPDATA before
    # launch. A documented re-capture must never scan (or commit) the
    # machine's personal Pictures folder, and the frames must stay
    # reproducible across machines.
    $envRestore = @{}
    $fixture = $null

    $envRestore['NATIVE_GUI_SCREENSHOT_MODE'] = $env:NATIVE_GUI_SCREENSHOT_MODE
    if ($ex -in $screenshotModeExamples) {
        $env:NATIVE_GUI_SCREENSHOT_MODE = '1'
    }
    else {
        Remove-Item 'Env:\NATIVE_GUI_SCREENSHOT_MODE' -ErrorAction SilentlyContinue
    }

    if ($ex -eq 'gui_tray_icon') {
        # Mirror headless Linux/CI tray capability override
        # (`crates/native-gui-win32/src/tray.rs:259`), cleanly scoped per child.
        # Note: on shell-less sessions without Explorer (`Shell_TrayWnd`),
        # `Shell_NotifyIconW(NIM_ADD)` in `tray.rs:392` still gates on a live shell.
        $envRestore['NATIVE_GUI_FORCE_SYSTEM_TRAY'] = $env:NATIVE_GUI_FORCE_SYSTEM_TRAY
        $env:NATIVE_GUI_FORCE_SYSTEM_TRAY = '1'
    }

    if ($ex -eq 'gui_multi_select_dropdown') {
        # The example starts collapsed; picture the open option list
        # (Rust/Python checked) on every lane.
        $envRestore['NATIVE_GUI_DROPDOWN_OPEN'] = $env:NATIVE_GUI_DROPDOWN_OPEN
        $env:NATIVE_GUI_DROPDOWN_OPEN = '1'
    }

    if ($ex -eq 'gui_photo_gallery') {
        $samples = Join-Path $RootDir "target\capture-samples\sample-photos"
        if (Test-Path $samples) { Remove-Item -Path $samples -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $samples | Out-Null
        $makeSamples = Join-Path $RootDir "scripts\make_gallery_samples.py"
        python $makeSamples $samples
        $scratchAppData = Join-Path $RootDir "target\capture-appdata"
        New-Item -ItemType Directory -Force -Path $scratchAppData | Out-Null
        $envRestore['NATIVE_GUI_GALLERY_FOLDER'] = $env:NATIVE_GUI_GALLERY_FOLDER
        $envRestore['APPDATA'] = $env:APPDATA
        $env:NATIVE_GUI_GALLERY_FOLDER = $samples
        $env:APPDATA = $scratchAppData
    }
    elseif ($ex -eq 'gui_download_manager') {
        # Isolate APPDATA so stale completed-download logs cannot suppress the
        # deterministic screenshot-mode history seed.
        $fixture = Join-Path $RootDir "target\capture-appdata\download-manager"
        if (Test-Path $fixture) { Remove-Item -Path $fixture -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $fixture | Out-Null
        $envRestore['APPDATA'] = $env:APPDATA
        $env:APPDATA = $fixture
    }
    elseif ($ex -eq 'gui_file_manager') {
        # The file manager defaults to the machine's real
        # home directory; seed a deterministic fixture tree and pin APPDATA
        # (bookmarks live under it) so captures contain no personal state and
        # stay reproducible across machines. The fixture lives under the
        # shared Public profile, so even the breadcrumb/path input shows no
        # personal user name; it is removed again after the capture.
        # Same tree, names and dates as the Linux lane's /tmp/sample-home,
        # so the two captures show the same listing.
        $fixture = Join-Path $env:PUBLIC "sample-home"
        if (Test-Path $fixture) { Remove-Item -Path $fixture -Recurse -Force }
        foreach ($dir in 'Documents', 'Projects') {
            New-Item -ItemType Directory -Force -Path (Join-Path $fixture $dir) | Out-Null
        }
        $fixtureFiles = @{
            'Readme.txt'             = "Synthetic screenshot sample. No personal files.`n"
            'Documents\Notes.txt'    = "Example project notes.`n"
            'Projects\Tasks.csv'     = "task,status`nExample task,Done`n"
        }
        foreach ($name in $fixtureFiles.Keys) {
            [System.IO.File]::WriteAllText((Join-Path $fixture $name), $fixtureFiles[$name])
        }
        $fixtureDate = Get-Date -Year 2024 -Month 1 -Day 1 -Hour 0 -Minute 0 -Second 0
        Get-ChildItem -Path $fixture -Recurse | ForEach-Object { $_.LastWriteTime = $fixtureDate }
        (Get-Item $fixture).LastWriteTime = $fixtureDate
        $scratchAppData = Join-Path $RootDir "target\capture-appdata"
        New-Item -ItemType Directory -Force -Path $scratchAppData | Out-Null
        $envRestore['NATIVE_GUI_FILE_MANAGER_FOLDER'] = $env:NATIVE_GUI_FILE_MANAGER_FOLDER
        $envRestore['APPDATA'] = $env:APPDATA
        $env:NATIVE_GUI_FILE_MANAGER_FOLDER = $fixture
        $env:APPDATA = $scratchAppData
    }
    elseif ($ex -eq 'gui_batch_renamer') {
        $fixture = Join-Path $RootDir "target\capture-samples\batch-renamer-fixture"
        if (Test-Path $fixture) { Remove-Item -Path $fixture -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $fixture | Out-Null
        [System.IO.File]::WriteAllText((Join-Path $fixture "invoice.txt"), "Synthetic invoice fixture.`n")
        [System.IO.File]::WriteAllText((Join-Path $fixture "photo.txt"), "Synthetic photo fixture.`n")
        [System.IO.File]::WriteAllText((Join-Path $fixture "report.txt"), "Synthetic report fixture.`n")
        $envRestore['NATIVE_GUI_BATCH_RENAMER_FOLDER'] = $env:NATIVE_GUI_BATCH_RENAMER_FOLDER
        $env:NATIVE_GUI_BATCH_RENAMER_FOLDER = $fixture
    }
    elseif ($ex -eq 'gui_preferences' -or $ex -eq 'gui_wysiwyg_editor') {
        # r6b review: both examples keep state under APPDATA. Preferences
        # prints its preferences.json path, so the real profile leaked the
        # capture machine's user name into Fig 16.2; the WYSIWYG editor
        # restores a leftover design or autosave journal instead of opening
        # the starter template with its first control selected, so the
        # Windows frame showed no inspector (Fig 32.1). Give both a fresh,
        # empty profile under the shared Public folder, which also keeps the
        # printed path free of a personal user name.
        $fixture = Join-Path $env:PUBLIC "native-gui-capture-appdata"
        if (Test-Path $fixture) { Remove-Item -Path $fixture -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $fixture | Out-Null
        $envRestore['APPDATA'] = $env:APPDATA
        $env:APPDATA = $fixture
    }

    $steps = @('')
    if ($Showcase) {
        $steps = @()
        $pinfo = New-Object System.Diagnostics.ProcessStartInfo
        $pinfo.FileName = (Resolve-Path $exePath).Path
        $pinfo.EnvironmentVariables['NATIVE_GUI_SHOWCASE_LIST'] = '1'
        $pinfo.UseShellExecute = $false
        $pinfo.RedirectStandardOutput = $true
        $listProc = [System.Diagnostics.Process]::Start($pinfo)
        $output = $listProc.StandardOutput.ReadToEnd()
        $listProc.WaitForExit()
        foreach ($line in ($output -split "`r?`n")) {
            $s = $line.Trim()
            if ([string]::IsNullOrEmpty($s)) { continue }
            if ($Step.Count -gt 0 -and ($s -notin $Step)) { continue }
            $steps += $s
        }
        if ($steps.Count -eq 0) {
            Write-Host "  [SKIP] $ex : no showcase tour steps found" -ForegroundColor DarkGray
            Restore-CaptureEnv $envRestore
            if ($fixture -and ($ex -eq 'gui_file_manager' -or $ex -eq 'gui_preferences' -or $ex -eq 'gui_wysiwyg_editor' -or $ex -eq 'gui_download_manager')) {
                Remove-Item -Path $fixture -Recurse -Force -ErrorAction SilentlyContinue
            }
            continue
        }
        $exShowcaseDir = Join-Path $ShowcaseOutDir $ex
        if (-not (Test-Path $exShowcaseDir)) {
            New-Item -ItemType Directory -Force -Path $exShowcaseDir | Out-Null
        }
    }

    foreach ($stepId in $steps) {
        $stepEnvRestore = @{}
        if ($Showcase -and -not [string]::IsNullOrEmpty($stepId)) {
            $stepEnvRestore['NATIVE_GUI_SHOWCASE_STEP'] = $env:NATIVE_GUI_SHOWCASE_STEP
            $env:NATIVE_GUI_SHOWCASE_STEP = $stepId
            $destPath = Join-Path $ShowcaseOutDir (Join-Path $ex "$stepId.png")
            Write-Host "  Launching $ex (step $stepId)..."
        } else {
            $subfolder = if ($ex -in $AppExamples) { $AppsOutDir } elseif ($ex -eq 'gui_gpu_paint') { $DemosOutDir } else { $WidgetsOutDir }
            $destPath = Join-Path $subfolder "$ex.png"
            Write-Host "  Launching $ex..."
        }

        # Example binaries embed an execution-level `asInvoker` manifest (root
        # build.rs), so UAC installer detection cannot treat keyword-bearing names
        # such as "gui_event_dispatch" ("patch") as installers and the original
        # path launches in this unelevated context. Nothing is ever elevated and no
        # security setting is changed; a launch refusal is a hard failure (the former
        # neutral-name-copy workaround was removed).
        $proc = $null
        $launchError = $null
        try {
            $proc = Start-Process -FilePath $exePath -PassThru
        }
        catch {
            $launchError = $_.Exception.Message
        }
        if ($null -ne $proc) {
            $script:LaunchedExamples.Add($proc)
        }

        if ($null -eq $proc) {
            Restore-CaptureEnv $stepEnvRestore
            Write-Host "  [FAIL] Could not launch $ex : $launchError" -ForegroundColor Red
            $FailCount++
            continue
        }

        try {
            # Locate the example's own top-level window. The foreground window is
            # never used: it may belong to the editor or another application.
            $expectedClass = if ($ex -eq 'gui_artprov') { 'NativeGuiRsArtprov' } else { '' }
            $hWnd = [IntPtr]::Zero
            $deadline = (Get-Date).AddSeconds($WindowTimeout)
            while ((Get-Date) -lt $deadline) {
                Start-Sleep -Milliseconds 250
                $proc.Refresh()
                if ($proc.HasExited) { break }
                $hWnd = [Win32Capture]::FindWindowForProcess([uint32]$proc.Id, $expectedClass)
                if ($hWnd -ne [IntPtr]::Zero) { break }
            }

            if ($hWnd -eq [IntPtr]::Zero) {
                Write-Host "  [FAIL] No visible example window appeared within $WindowTimeout s" -ForegroundColor Red
                $FailCount++
                continue
            }

            # Raise and activate window immediately so it renders while settling.
            [Win32Capture]::BringToFront($hWnd)

            # Let the UI settle before capturing.
            Start-Sleep -Seconds $Delay
            if ($extraSettle -gt 0) {
                Start-Sleep -Seconds $extraSettle
            }

            $captured = $false

        if (-not $FullScreen) {
            # Window rectangles are DPI-virtualized unless the thread is made
            # DPI aware, which would shift every crop; read them as physical
            # pixels so the bitmap matches the screen exactly.
            $prevContext = [Win32Capture]::EnablePhysicalPixels()
            $scale = 1.0
            if ($prevContext -eq [IntPtr]::Zero) {
                $scale = [Win32Capture]::GetCoordinateScale($hWnd)
            }

            $winRect = New-Object RECT
            [Win32Capture]::GetWindowRect($hWnd, [ref]$winRect) | Out-Null
            $extRect = New-Object RECT
            [Win32Capture]::GetExtendedFrameBounds($hWnd, [ref]$extRect) | Out-Null
            if ($scale -ne 1.0) {
                $winRect = [Win32Capture]::ToPhysical($winRect, $scale)
                $extRect = [Win32Capture]::ToPhysical($extRect, $scale)
            }

            # Drop the one-pixel DWM frame/shadow artifact at the bounds so no
            # desktop pixel can leak into the capture.
            $extRect.Left += 1
            $extRect.Top += 1
            $extRect.Right -= 1
            $extRect.Bottom -= 1

            $width = $extRect.Right - $extRect.Left
            $height = $extRect.Bottom - $extRect.Top

            if ($width -gt 50 -and $height -gt 50) {
                # Bring the window forward and flush only genuinely pending invalid
                # regions (RDW_ALLCHILDREN | RDW_UPDATENOW = 0x0180) without
                # RDW_INVALIDATE | RDW_ERASE (0x0585) which wipes already-painted
                # child surfaces right before capture.
                [Win32Capture]::BringToFront($hWnd)
                [Win32Capture]::RedrawWindow($hWnd, [IntPtr]::Zero, [IntPtr]::Zero, 0x0180) | Out-Null
                [Win32Capture]::UpdateWindow($hWnd) | Out-Null
                Start-Sleep -Milliseconds 150
                [Win32Capture]::DwmFlush() | Out-Null

                $bmp = New-Object System.Drawing.Bitmap $width, $height
                $graphics = [System.Drawing.Graphics]::FromImage($bmp)
                $screenCopyOk = $false
                try {
                    $graphics.CopyFromScreen($extRect.Left, $extRect.Top, 0, 0, (New-Object System.Drawing.Size $width, $height))
                    $screenCopyOk = -not (Test-UniformBitmap $bmp)
                }
                catch {
                    $screenCopyOk = $false
                }
                $graphics.Dispose()

                if (-not $screenCopyOk) {
                    # Copying failed (locked or fully occluded screen); render
                    # via shared DPI-scaled PrintWindow helper (PW_RENDERFULLCONTENT).
                    $bmp.Dispose()
                    $bmp = Capture-PrintWindowBitmap -hWnd $hWnd -Inset 1 -Scale $scale
                }

                [Win32Capture]::ReleaseTopMost($hWnd)

                if ($null -eq $bmp -or (Test-UniformBitmap $bmp)) {
                    if ($null -ne $bmp) { $bmp.Dispose() }
                    Write-Host "  [FAIL] Capture of $ex produced a blank image" -ForegroundColor Red
                    $FailCount++
                    continue
                }

                $bmp.Save($destPath, [System.Drawing.Imaging.ImageFormat]::Png)
                $bmp.Dispose()
                $captured = $true
                Write-Host "  [OK] Saved window capture -> $destPath" -ForegroundColor Green
            }
        }
        else {
            $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
            $bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
            $graphics = [System.Drawing.Graphics]::FromImage($bmp)
            $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
            $graphics.Dispose()
            $bmp.Save($destPath, [System.Drawing.Imaging.ImageFormat]::Png)
            $bmp.Dispose()
            $captured = $true
            Write-Host "  [OK] Saved full screen capture (-FullScreen) -> $destPath" -ForegroundColor Green
        }

        if (-not $captured) {
            Write-Host "  [FAIL] No window capture produced for $ex" -ForegroundColor Red
            $FailCount++
        }
        else {
            $SuccessCount++

            # The builder evidence wants an editor + preview pair per
            # lane. The preview is opened through the example's own menu - a
            # design template first when the example offers one (an empty
            # design previews blank), then the preview command - and the
            # window it opens is saved beside the cell as <ex>_preview.png.
            if ($Preview) {
                $seeded = [Win32Capture]::PostMenuItem($hWnd, 'Dialog form')
                if ($seeded) {
                    Write-Host "  [info] seeded a design via menu item: $seeded"
                    Start-Sleep -Milliseconds 1500
                }
                $posted = [Win32Capture]::PostMenuItem($hWnd, 'Run Preview')
                if (-not $posted) { $posted = [Win32Capture]::PostMenuItem($hWnd, 'Preview') }
                if (-not $posted) {
                    Write-Host '  [skip] no preview menu item on this example'
                }
                else {
                    Write-Host "  [info] opened the preview via menu item: $posted"
                    $previewHwnd = [IntPtr]::Zero
                    $previewDeadline = (Get-Date).AddSeconds(10)
                    while ((Get-Date) -lt $previewDeadline) {
                        Start-Sleep -Milliseconds 250
                        $proc.Refresh()
                        if ($proc.HasExited) { break }
                        $previewHwnd = [Win32Capture]::FindSecondaryWindowForProcess([uint32]$proc.Id, $hWnd)
                        if ($previewHwnd -ne [IntPtr]::Zero) { break }
                    }
                    if ($previewHwnd -eq [IntPtr]::Zero) {
                        Write-Host '  [warn] the preview command opened no second window within 10 s'
                    }
                    else {
                        Start-Sleep -Milliseconds 800
                        $previewDest = Join-Path $subfolder "${ex}_preview.png"
                        if (Save-PrintWindowCapture $previewHwnd $previewDest) {
                            Write-Host "  [OK] Saved preview capture -> $previewDest" -ForegroundColor Green
                        }
                        else {
                            Write-Host '  [warn] preview window capture was blank or too small'
                        }
                    }
                }
            }
        }
    }
    catch {
        Write-Host "  [FAIL] Error capturing screenshot: $_" -ForegroundColor Red
        $FailCount++
    }
    finally {
        if ($proc) {
            if (-not $proc.HasExited) {
                Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            }
            [void]$script:LaunchedExamples.Remove($proc)
        }
        Restore-CaptureEnv $stepEnvRestore
    }
    }
    # Restore any per-example capture-hook environment.
    Restore-CaptureEnv $envRestore
    # The file-manager fixture is scratch state; leave no trace.
    if ($ex -eq 'gui_file_manager' -or $ex -eq 'gui_preferences' -or $ex -eq 'gui_wysiwyg_editor' -or $ex -eq 'gui_download_manager') {
        if ($fixture) {
            Remove-Item -Path $fixture -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
}
finally {
    # Nothing this script launched may survive it.
    Stop-LaunchedExamples
}

Write-Host "`n========================================================" -ForegroundColor Cyan
Write-Host " Capture Complete! Success: $SuccessCount | Failed: $FailCount" -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan

if ($DryRun) {
    Write-Host "`nDry-run mode: skipping gallery/manifest update." -ForegroundColor DarkGray
} elseif ($IsCanonicalOutput) {
    Write-Host "`nUpdating cross-platform gallery and manifest..." -ForegroundColor Cyan
    python scripts/update_screenshot_gallery.py
} else {
    Write-Host "`nSkipping gallery/manifest update for custom -OutputDir ($BaseOutDir)." -ForegroundColor DarkGray
}
