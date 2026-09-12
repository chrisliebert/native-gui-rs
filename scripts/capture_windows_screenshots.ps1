# Automated Windows (Win32) GUI Screenshot Capture Script
# Captures native Win32 window screenshots for native-gui-rs examples.

[CmdletBinding()]
param(
    [ValidateSet('All', 'Widgets', 'Apps', 'Demos')]
    [string]$Category = 'All',

    [string]$Example = '',

    [double]$Delay = 2.0,

    [string]$OutputDir = 'docs\screenshots\windows',

    [switch]$SkipBuild,

    [switch]$FullScreen
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

# Add Win32 window geometry and capture helpers
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public struct RECT {
    public int Left;
    public int Top;
    public int Right;
    public int Bottom;
}

public class Win32Capture {
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
}
"@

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
    'gui_widget_list_view',
    'gui_widget_tree_view',
    'gui_widget_split_pane',
    'gui_widget_progress_bar',
    'gui_widget_data_list',
    'gui_widget_data_grid',
    'gui_widget_text_input',
    'gui_widget_text_area',
    'gui_widget_alert_dialog',
    'gui_widget_file_chooser_dialog',
    'gui_widget_background_colors',
    'gui_widget_vulkan_canvas'
)

$AppExamples = @(
    'gui_todo_board',
    'gui_file_manager',
    'gui_notepad',
    'gui_calculator',
    'gui_wysiwyg_editor',
    'gui_controls_lab',
    'gui_preferences'
)

$DemoExamples = @(
    'gui_multi_widget',
    'gui_spin_control',
    'gui_declarative_demo',
    'gui_event_dispatch',
    'gui_menu_example',
    'gui_vulkan_paint',
    'gui_background_tasks'
)

$TargetExamples = @()

if ($Example -ne '') {
    $TargetExamples += $Example
} else {
    if ($Category -eq 'All' -or $Category -eq 'Widgets') { $TargetExamples += $WidgetExamples }
    if ($Category -eq 'All' -or $Category -eq 'Apps') { $TargetExamples += $AppExamples }
    if ($Category -eq 'All' -or $Category -eq 'Demos') { $TargetExamples += $DemoExamples }
}

$RootDir = Split-Path -Parent $PSScriptRoot
Set-Location $RootDir

$BaseOutDir = Join-Path $RootDir $OutputDir
$WidgetsOutDir = Join-Path $BaseOutDir "widgets"
$AppsOutDir = Join-Path $BaseOutDir "apps"

New-Item -ItemType Directory -Force -Path $BaseOutDir | Out-Null
New-Item -ItemType Directory -Force -Path $WidgetsOutDir | Out-Null
New-Item -ItemType Directory -Force -Path $AppsOutDir | Out-Null

Write-Host "========================================================" -ForegroundColor Cyan
Write-Host " native-gui-rs Windows Screenshot Capture Tool" -ForegroundColor Cyan
Write-Host " Target Category: $Category | Examples to capture: $($TargetExamples.Count)" -ForegroundColor Cyan
Write-Host " Output Directory: $BaseOutDir" -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan

$SuccessCount = 0
$FailCount = 0

foreach ($ex in $TargetExamples) {
    Write-Host "`n>>> Processing [$ex]..." -ForegroundColor Yellow

    if (-not $SkipBuild) {
        Write-Host "  Building $ex (windows-backend)..."
        $buildProc = Start-Process -FilePath "cargo" -ArgumentList "build --features windows-backend --example $ex" -Wait -NoNewWindow -PassThru
        if ($buildProc.ExitCode -ne 0) {
            Write-Host "  [FAIL] Failed to build $ex" -ForegroundColor Red
            $FailCount++
            continue
        }
    }

    $exePath = "target\debug\examples\$ex.exe"
    if (-not (Test-Path $exePath)) {
        Write-Host "  [FAIL] Binary not found at $exePath" -ForegroundColor Red
        $FailCount++
        continue
    }

    Write-Host "  Launching $ex..."
    $proc = Start-Process -FilePath $exePath -PassThru
    Start-Sleep -Seconds $Delay

    try {
        $proc.Refresh()
        $hWnd = $proc.MainWindowHandle
        if ($null -eq $hWnd -or $hWnd -eq [IntPtr]::Zero) {
            $hWnd = [Win32Capture]::GetForegroundWindow()
        }

        $captured = $false
        if (-not $FullScreen -and $null -ne $hWnd -and $hWnd -ne [IntPtr]::Zero) {
            [Win32Capture]::SetForegroundWindow($hWnd) | Out-Null
            Start-Sleep -Milliseconds 200

            $rect = New-Object RECT
            if ([Win32Capture]::GetWindowRect($hWnd, [ref]$rect)) {
                $width = $rect.Right - $rect.Left
                $height = $rect.Bottom - $rect.Top
                if ($width -gt 50 -and $height -gt 50) {
                    $bmp = New-Object System.Drawing.Bitmap $width, $height
                    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
                    $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size $width, $height))

                    $subfolder = if ($ex -in $AppExamples) { $AppsOutDir } else { $WidgetsOutDir }
                    $destPath = Join-Path $subfolder "$ex.png"
                    $rootDestPath = Join-Path $BaseOutDir "$ex.png"

                    $bmp.Save($destPath, [System.Drawing.Imaging.ImageFormat]::Png)
                    $bmp.Save($rootDestPath, [System.Drawing.Imaging.ImageFormat]::Png)

                    $graphics.Dispose()
                    $bmp.Dispose()
                    $captured = $true
                    Write-Host "  [OK] Saved cropped window capture -> $destPath" -ForegroundColor Green
                }
            }
        }

        if (-not $captured) {
            $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
            $bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
            $graphics = [System.Drawing.Graphics]::FromImage($bmp)
            $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)

            $subfolder = if ($ex -in $AppExamples) { $AppsOutDir } else { $WidgetsOutDir }
            $destPath = Join-Path $subfolder "$ex.png"
            $rootDestPath = Join-Path $BaseOutDir "$ex.png"

            $bmp.Save($destPath, [System.Drawing.Imaging.ImageFormat]::Png)
            $bmp.Save($rootDestPath, [System.Drawing.Imaging.ImageFormat]::Png)

            $graphics.Dispose()
            $bmp.Dispose()
            Write-Host "  [OK] Saved full screen capture -> $destPath" -ForegroundColor Green
        }

        $SuccessCount++
    }
    catch {
        Write-Host "  [FAIL] Error capturing screenshot: $_" -ForegroundColor Red
        $FailCount++
    }
    finally {
        if ($proc -and -not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        }
    }
}

Write-Host "`n========================================================" -ForegroundColor Cyan
Write-Host " Capture Complete! Success: $SuccessCount | Failed: $FailCount" -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan

Write-Host "`nUpdating cross-platform gallery and manifest..." -ForegroundColor Cyan
python scripts/update_screenshot_gallery.py

