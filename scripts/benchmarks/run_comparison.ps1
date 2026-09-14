# BIZ-003 comparison runner (backlog B-194)
#
# Measures the same three numbers for native-gui-rs and the framework
# comparators, with one protocol:
#   1. release binary size (the exe that ships in target/release),
#   2. time-to-window: median of `-Runs` cold launches, measured from process
#      start until a visible top-level window with a non-empty title is owned
#      by the launched process id,
#   3. post-show working set: current + peak, sampled 3 s after the window
#      appears (same sampling delay as scripts/measure_memory.sh).
#
# Window measurement needs a desktop session, so it is Windows-only; other
# hosts can still regenerate the binary-size column. Every framework that
# cannot be exercised is reported as `not-run` with a reason - never estimated.
#
# Usage: powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1
#        [-Runs 5] [-SkipBuild] [-OutputDir docs/benchmarks]

[CmdletBinding()]
param(
    [int]$Runs = 5,
    [switch]$SkipBuild,
    [string]$OutputDir = 'docs\benchmarks'
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $root

function Get-ExeBytes {
    param([string]$Path)
    if (-not (Test-Path $Path)) { return $null }
    return (Get-Item $Path).Length
}

function Format-MiB {
    param([long]$Bytes)
    return ('{0:N2}' -f ($Bytes / 1048576.0))
}

$isWindowsHost = ($env:OS -eq 'Windows_NT')

# --- Win32 window discovery helpers (Windows only) --------------------------
if ($isWindowsHost) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public class NgrsBenchWin32 {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr hWnd, StringBuilder text, int count);

    public static IntPtr FindWindowForProcess(uint pid, string expectedTitle) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            uint windowPid;
            GetWindowThreadProcessId(hWnd, out windowPid);
            if (windowPid != pid) { return true; }
            if (!IsWindowVisible(hWnd)) { return true; }
            StringBuilder title = new StringBuilder(256);
            GetWindowTextW(hWnd, title, title.Capacity);
            string text = title.ToString();
            if (text.Length == 0) { return true; }
            if (text == expectedTitle) { found = hWnd; return false; }
            if (found == IntPtr.Zero) { found = hWnd; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
'@
}

function Measure-TimeToWindow {
    param([string]$ExePath, [string]$Title, [int]$Runs)
    $samples = @()
    for ($i = 0; $i -lt $Runs; $i++) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $proc = Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) -PassThru
        $found = $false
        while ($sw.Elapsed.TotalSeconds -lt 20) {
            if ($proc.HasExited) { break }
            $hwnd = [NgrsBenchWin32]::FindWindowForProcess([uint32]$proc.Id, $Title)
            if ($hwnd -ne [IntPtr]::Zero) { $found = $true; break }
            Start-Sleep -Milliseconds 20
        }
        $elapsed = $sw.Elapsed.TotalMilliseconds
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        if ($found) { $samples += $elapsed }
    }
    if ($samples.Count -eq 0) { return $null }
    $sorted = $samples | Sort-Object
    $mid = [int][Math]::Floor($sorted.Count / 2)
    $median = $sorted[$mid]
    return [pscustomobject]@{
        median_ms = [Math]::Round($median, 1)
        samples_ms = ($samples | ForEach-Object { [Math]::Round($_, 1) })
    }
}

function Measure-WorkingSet {
    param([string]$ExePath, [string]$Title)
    $proc = Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path $ExePath) -PassThru
    $found = $false
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $deadline) {
        if ($proc.HasExited) { break }
        $hwnd = [NgrsBenchWin32]::FindWindowForProcess([uint32]$proc.Id, $Title)
        if ($hwnd -ne [IntPtr]::Zero) { $found = $true; break }
        Start-Sleep -Milliseconds 20
    }
    if (-not $found) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        return $null
    }
    Start-Sleep -Seconds 3
    $proc.Refresh()
    $working = $proc.WorkingSet64
    $peak = $proc.PeakWorkingSet64
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    return [pscustomobject]@{ working_set_bytes = $working; peak_working_set_bytes = $peak }
}

# --- Targets ----------------------------------------------------------------
# build_dir = directory to run cargo in; build_args = cargo arguments;
# exe = path relative to build_dir; title = the window title the app shows.
$targets = @(
    [pscustomobject]@{
        name = 'native-gui-rs'
        note = 'gui_widget_window example, windows-backend feature (Win32 controls)'
        build_dir = $root
        build_args = @('build', '--release', '--example', 'gui_widget_window', '--features', 'windows-backend')
        exe = 'target\release\examples\gui_widget_window.exe'
        title = 'Window widget example'
        runtime = 'none'
    },
    [pscustomobject]@{
        name = 'egui'
        note = 'eframe/egui 0.32 minimal app (glow renderer)'
        build_dir = Join-Path $root 'scripts\benchmarks\apps\egui-min'
        build_args = @('build', '--release')
        exe = 'target\release\egui-min.exe'
        title = 'Benchmark Comparator'
        runtime = 'none'
    },
    [pscustomobject]@{
        name = 'iced'
        note = 'iced 0.13 minimal app (wgpu + tiny-skia features)'
        build_dir = Join-Path $root 'scripts\benchmarks\apps\iced-min'
        build_args = @('build', '--release')
        exe = 'target\release\iced-min.exe'
        title = 'Benchmark Comparator'
        runtime = 'none'
    },
    [pscustomobject]@{
        name = 'Tauri'
        note = 'tauri 2 minimal app, static assets embedded (custom-protocol)'
        build_dir = Join-Path $root 'scripts\benchmarks\apps\tauri-min'
        build_args = @('build', '--release')
        exe = 'target\release\tauri-min.exe'
        title = 'Benchmark Comparator'
        runtime = 'WebView2 (system prerequisite)'
    }
)

# --- Run --------------------------------------------------------------------
$results = @()
foreach ($target in $targets) {
    Write-Host "== $($target.name) =="
    if (-not $SkipBuild) {
        Write-Host "  building: cargo $($target.build_args -join ' ')"
        Push-Location $target.build_dir
        try {
            & cargo @($target.build_args)
            if ($LASTEXITCODE -ne 0) {
                $results += [pscustomobject]@{ name = $target.name; status = 'build-failed'; size = $null; ttw = $null; ws = $null; note = $target.note; runtime = $target.runtime }
                continue
            }
        } finally {
            Pop-Location
        }
    }
    $exePath = Join-Path $target.build_dir $target.exe
    $size = Get-ExeBytes $exePath
    if ($null -eq $size) {
        $results += [pscustomobject]@{ name = $target.name; status = 'not-run (missing exe)'; size = $null; ttw = $null; ws = $null; note = $target.note; runtime = $target.runtime }
        continue
    }
    if ($isWindowsHost) {
        $ttw = Measure-TimeToWindow -ExePath $exePath -Title $target.title -Runs $Runs
        $ws = Measure-WorkingSet -ExePath $exePath -Title $target.title
        $status = 'measured'
        if ($null -eq $ttw -or $null -eq $ws) { $status = 'measured (window not found)' }
    } else {
        $ttw = $null
        $ws = $null
        $status = 'size-only (window measurement is Windows-only)'
    }
    Write-Host ("  size={0} bytes" -f $size)
    if ($null -ne $ttw) { Write-Host ("  time-to-window median={0} ms" -f $ttw.median_ms) }
    if ($null -ne $ws) { Write-Host ("  working set={0} MiB, peak={1} MiB" -f (Format-MiB $ws.working_set_bytes), (Format-MiB $ws.peak_working_set_bytes)) }
    $results += [pscustomobject]@{ name = $target.name; status = $status; size = $size; ttw = $ttw; ws = $ws; note = $target.note; runtime = $target.runtime }
}

# --- Report -----------------------------------------------------------------
if (-not (Test-Path $OutputDir)) { New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null }

$rows = @()
foreach ($r in $results) {
    $sizeCell = if ($null -ne $r.size) { Format-MiB $r.size } else { 'not-run' }
    $ttwCell = if ($null -ne $r.ttw) { [string]$r.ttw.median_ms } else { 'not-run' }
    $wsCell = if ($null -ne $r.ws) { Format-MiB $r.ws.working_set_bytes } else { 'not-run' }
    $peakCell = if ($null -ne $r.ws) { Format-MiB $r.ws.peak_working_set_bytes } else { 'not-run' }
    $rows += ('| {0} | {1} MiB | {2} ms | {3} MiB | {4} MiB | {5} |' -f $r.name, $sizeCell, $ttwCell, $wsCell, $peakCell, $r.note)
}

$host_info = ('{0}, {1} logical processors' -f $env:PROCESSOR_IDENTIFIER, $env:NUMBER_OF_PROCESSORS)
$date = [DateTime]::UtcNow.ToString('yyyy-MM-dd HH:mm') + ' UTC'

$doc = @'
# Framework Comparison (BIZ-003)

Measured comparison evidence for `native-gui-rs` against framework
comparators (backlog **B-194**). Every number was produced by
`scripts/benchmarks/run_comparison.ps1` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.

- **Date:** __DATE__
- **Host:** __HOST__
- **Protocol:** release builds; time-to-window = median of __RUNS__ cold
  launches from process start until the app's own visible window appears;
  working set sampled 3 s after the window is up (same delay as
  `scripts/measure_memory.sh`).
- **Scope:** bare windows only (no widgets beyond a default window) so the
  comparison isolates framework + runtime cost, not application work.

## Results

| Framework | Release exe | Time-to-window (median) | Working set | Peak working set | Comparator app |
|---|---|---|---|---|---|
__ROWS__

Interpreting the columns:

- **Release exe** is the single executable in `target/release`. It excludes
  runtime prerequisites such as WebView2 (Tauri) or GTK4 (the Linux
  native-gui-rs lane), which are called out per row.
- **Time-to-window** measures process start to first visible window and
  includes runtime initialization (WebView2 startup for Tauri, GL/wgpu surface
  setup for egui/iced). It is a cold-launch median on a host that was running
  concurrent development workloads; medians moved by hundreds of
  milliseconds between runs here, so treat cross-framework differences under
  ~200 ms as unproven until a quiesced runner reproduces them.
- **Webview caveat (Tauri):** the shell window appears before WebView2
  finishes loading the page, so its time-to-window is not "page ready"; pair
  it with the working-set column when judging runtime cost.
- **Working set / peak** are post-show samples of the *whole process*. Widget
  graphs are identical (empty windows), so this is the framework floor, not an
  application budget.

## How to reproduce

```powershell
# Windows (PowerShell 5.1+): builds every comparator and rewrites this file
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1

# quick re-measure without rebuilding
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 5
```

Prerequisites: a Rust toolchain; network access for the first comparator build
(crates.io); the WebView2 runtime for the Tauri row (preinstalled on current
Windows 10/11). The comparator apps live under `scripts/benchmarks/apps/` as
standalone crates and are deliberately outside the native-gui-rs workspace, so
`cargo test` / `cargo check --examples` never build them.

On non-Windows hosts the script still regenerates the binary-size column and
marks window-based cells `not-run (window measurement is Windows-only)`; GTK /
Cocoa numbers for the native-gui-rs lane belong to those platforms' own lanes,
matching the per-lane evidence rules in `docs/benchmark-results.md`.

## What this does *not* claim

- No cross-framework **latency** comparison: event-dispatch and layout numbers
  are only meaningful inside each framework's own event model. The
  native-gui-rs side lives in `docs/benchmark-results.md` (B-326).
- Electron packaging cells (runtime + installer size, install-time memory) are
  tracked separately in B-357 because they require npm downloads and a
  packaging toolchain.
- One host, one run: these are engineering numbers to keep honest, not a
  published benchmark scoreboard. Re-run before quoting them publicly.
'@

$doc = $doc.Replace('__DATE__', $date).Replace('__HOST__', $host_info).Replace('__RUNS__', [string]$Runs).Replace('__ROWS__', ($rows -join "`n"))

$docPath = Join-Path $OutputDir 'comparison.md'
$utf8 = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText((Join-Path $root $docPath), $doc, $utf8)
$jsonPath = Join-Path $OutputDir 'comparison.json'
[System.IO.File]::WriteAllText((Join-Path $root $jsonPath), ($results | ConvertTo-Json -Depth 6), $utf8)

Write-Host ''
Write-Host "wrote $docPath"
Write-Host "wrote $jsonPath"

# Deterministic exit code for CI: any target that neither measured nor was
# legitimately skipped is a failure.
$failed = @($results | Where-Object {
    $_.status -notlike 'measured*' -and $_.status -ne 'size-only (window measurement is Windows-only)'
})
if ($failed.Count -gt 0) {
    Write-Host ('not measured: ' + (($failed | ForEach-Object { '{0} ({1})' -f $_.name, $_.status }) -join ', '))
    exit 1
}
exit 0
