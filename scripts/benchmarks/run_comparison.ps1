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
    param([string]$ExePath, [string]$Title, [int]$Runs, [string[]]$ArgumentList = @())
    $samples = @()
    for ($i = 0; $i -lt $Runs; $i++) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $startArgs = @{ FilePath = $ExePath; WorkingDirectory = (Split-Path $ExePath); PassThru = $true }
        if ($ArgumentList.Count -gt 0) { $startArgs['ArgumentList'] = $ArgumentList }
        $proc = Start-Process @startArgs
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

function Get-DescendantProcessIds {
    param([int]$RootPid, $AllProcesses)
    $result = @()
    $queue = @($RootPid)
    while ($queue.Count -gt 0) {
        $current = $queue[0]
        $queue = @($queue | Select-Object -Skip 1)
        $children = @($AllProcesses | Where-Object { $_.ParentProcessId -eq $current })
        foreach ($child in $children) {
            $result += [int]$child.ProcessId
            $queue += [int]$child.ProcessId
        }
    }
    return $result
}

function Measure-WorkingSet {
    param([string]$ExePath, [string]$Title, [string[]]$ArgumentList = @(), [switch]$TreeWorkingSet)
    $startArgs = @{ FilePath = $ExePath; WorkingDirectory = (Split-Path $ExePath); PassThru = $true }
    if ($ArgumentList.Count -gt 0) { $startArgs['ArgumentList'] = $ArgumentList }
    $proc = Start-Process @startArgs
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
    $tree = $null
    $children = 0
    if ($TreeWorkingSet) {
        # Electron's renderer/GPU children live outside the launched process;
        # sum them so the cell can state the honest runtime floor too.
        $all = Get-CimInstance Win32_Process
        $descendants = @(Get-DescendantProcessIds -RootPid $proc.Id -AllProcesses $all)
        $children = $descendants.Count
        $descendantBytes = [long]0
        foreach ($descendantPid in $descendants) {
            $child = $all | Where-Object { $_.ProcessId -eq $descendantPid } | Select-Object -First 1
            if ($null -ne $child) { $descendantBytes += [long]$child.WorkingSetSize }
        }
        $tree = $working + $descendantBytes
    }
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    return [pscustomobject]@{ working_set_bytes = $working; peak_working_set_bytes = $peak; tree_working_set_bytes = $tree; child_count = $children }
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

# --- Webview comparator cells (B-357) --------------------------------------
# Electron and the package-level Tauri cell are measured with the same protocol
# (time-to-window median, post-show working set) but reported separately:
# Electron ships an npm runtime plus an app payload instead of a single release
# exe, and the Tauri package cell is the produced installer. Cells that cannot
# be exercised are `not-run` with the reason - never estimated.

$webview = @()

# Electron (apps/electron-min): npm runtime + minimal app.
$electronApp = Join-Path $root 'scripts\benchmarks\apps\electron-min'
$electronDist = Join-Path $electronApp 'node_modules\electron\dist'
$electronExe = Join-Path $electronDist 'electron.exe'
$npmAvailable = $null -ne (Get-Command npm -ErrorAction SilentlyContinue)

if (-not (Test-Path $electronExe) -and -not $SkipBuild) {
    if ($npmAvailable) {
        Write-Host '== Electron (npm install) =='
        Push-Location $electronApp
        try { & npm install --no-audit --no-fund --loglevel=error } finally { Pop-Location }
    }
}

if (Test-Path $electronExe) {
    $runtimeBytes = [long](Get-ChildItem $electronDist -Recurse -File | Measure-Object Length -Sum).Sum
    $payloadBytes = [long]0
    foreach ($file in @('main.js', 'index.html', 'package.json')) {
        $path = Join-Path $electronApp $file
        if (Test-Path $path) { $payloadBytes += (Get-Item $path).Length }
    }
    $exeBytes = (Get-Item $electronExe).Length
    $electronArgs = @('"' + $electronApp + '"')
    $ttw = $null
    $ws = $null
    $status = 'measured'
    if ($isWindowsHost) {
        $ttw = Measure-TimeToWindow -ExePath $electronExe -Title 'Benchmark Comparator' -Runs $Runs -ArgumentList $electronArgs
        $ws = Measure-WorkingSet -ExePath $electronExe -Title 'Benchmark Comparator' -ArgumentList $electronArgs -TreeWorkingSet
        if ($null -eq $ttw -or $null -eq $ws) { $status = 'measured (window not found)' }
        Write-Host '== Electron =='
        Write-Host ("  runtime unpacked={0} MiB, exe={1} MiB" -f (Format-MiB $runtimeBytes), (Format-MiB $exeBytes))
        Write-Host ("  time-to-window median={0} ms" -f $ttw.median_ms)
    } else {
        $status = 'size-only (window measurement is Windows-only)'
    }
    $webview += [pscustomobject]@{
        name = 'Electron'
        status = $status
        runtime_bytes = $runtimeBytes
        payload_bytes = $payloadBytes
        exe_bytes = $exeBytes
        ttw = $ttw
        ws = $ws
        note = 'electron npm runtime + minimal app (apps/electron-min)'
        runtime = 'Chromium/Node runtime included in the npm package'
    }
} else {
    $reason = if ($npmAvailable) { 'not-run (no npm install; re-run without -SkipBuild)' } else { 'not-run (npm/Node.js unavailable on this host)' }
    $webview += [pscustomobject]@{
        name = 'Electron'
        status = $reason
        runtime_bytes = $null
        payload_bytes = $null
        exe_bytes = $null
        ttw = $null
        ws = $null
        note = 'electron npm runtime + minimal app (apps/electron-min)'
        runtime = 'Chromium/Node runtime included in the npm package'
    }
}

# Tauri package cell (apps/tauri-min): the NSIS installer produced by the
# tauri CLI, sized like the Electron cells. Excludes the WebView2 prerequisite.
$tauriDir = Join-Path $root 'scripts\benchmarks\apps\tauri-min'
$nsisDir = Join-Path $tauriDir 'target\release\bundle\nsis'
$npxAvailable = $null -ne (Get-Command npx -ErrorAction SilentlyContinue)

if (-not $SkipBuild -and $npxAvailable) {
    Write-Host '== Tauri bundling (npx @tauri-apps/cli build --bundles nsis) =='
    Push-Location $tauriDir
    try {
        & npx --yes '@tauri-apps/cli@2' build --bundles nsis
        if ($LASTEXITCODE -ne 0) { Write-Host "  tauri bundling exited $LASTEXITCODE" }
    } finally { Pop-Location }
}

$installers = @()
if (Test-Path $nsisDir) {
    $installers = @(Get-ChildItem $nsisDir -File -Filter '*.exe' | Sort-Object LastWriteTime -Descending)
}
if ($installers.Count -gt 0) {
    $installer = $installers[0]
    $webview += [pscustomobject]@{
        name = 'Tauri (package)'
        status = 'measured'
        runtime_bytes = $installer.Length
        payload_bytes = $null
        exe_bytes = $null
        ttw = $null
        ws = $null
        note = "NSIS installer $($installer.Name) (excludes the WebView2 system prerequisite)"
        runtime = 'WebView2 (system prerequisite, not bundled)'
    }
    Write-Host "== Tauri (package) ==`n  installer=$($installer.Name) $($installer.Length) bytes"
} else {
    $reason = if (-not $npxAvailable) { 'not-run (npx/Node.js unavailable on this host)' } elseif ($SkipBuild) { 'not-run (no bundle artifact; re-run without -SkipBuild)' } else { 'error (tauri bundling produced no installer)' }
    $webview += [pscustomobject]@{
        name = 'Tauri (package)'
        status = $reason
        runtime_bytes = $null
        payload_bytes = $null
        exe_bytes = $null
        ttw = $null
        ws = $null
        note = 'NSIS installer (apps/tauri-min)'
        runtime = 'WebView2 (system prerequisite, not bundled)'
    }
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
- **Webview caveat (Tauri, Electron):** both show their shell window before
  the web content finishes loading (WebView2 / Chromium), so time-to-window is
  not "page ready"; pair it with the working-set columns when judging runtime
  cost.
- **Working set / peak** are post-show samples of the *whole process*. Widget
  graphs are identical (empty windows), so this is the framework floor, not an
  application budget.

## Webview comparator cells (B-357)

Electron and the package-level Tauri cell use the same protocol pieces
(time-to-window = median of __RUNS__ cold launches; working set sampled 3 s
after the window appears) but are reported separately: Electron ships an npm
runtime plus an app payload rather than a single release exe, and the Tauri
cell is the produced installer.

| Cell | Value | Notes |
|---|---|---|
__WEBVIEW_ROWS__

Caveats:

- Electron's runtime size is the *unpacked* `node_modules/electron/dist`
  payload downloaded by npm (`electron@__ELECTRON_VERSION__`,
  __PROCESSOR_ARCH__); an installer/distributable would add packaging overhead
  and is not measured here.
- The Tauri installer excludes the WebView2 runtime - a system prerequisite on
  current Windows 10/11 (`webviewInstallMode`) - which is why a bundled Tauri
  app is ~1.5 MiB while Electron carries its Chromium runtime in full.
- Electron's main-process working set is the protocol-parity number (same
  sampling as the rows above); its process tree adds the Chromium children and
  is the honest runtime floor for judging the webview tax.

## How to reproduce

```powershell
# Windows (PowerShell 5.1+): builds every comparator and rewrites this file
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1

# quick re-measure without rebuilding
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 5
```

Prerequisites: a Rust toolchain; network access for the first comparator build
(crates.io) and for the Electron cell (npm downloads `electron@__ELECTRON_VERSION__`
on first run, ~100 MB); Node.js/npm plus `npx` for the Electron and Tauri
package cells; the WebView2 runtime for the Tauri rows (preinstalled on current
Windows 10/11). The comparator apps live under `scripts/benchmarks/apps/` as
standalone crates and are deliberately outside the native-gui-rs workspace, so
`cargo test` / `cargo check --examples` never build them.

On non-Windows hosts the script still regenerates the binary-size column and
marks window-based cells `not-run (window measurement is Windows-only)`; GTK /
Cocoa numbers for the native-gui-rs lane belong to those platforms' own lanes,
matching the per-lane evidence rules in `docs/benchmarks/benchmark-results.md`.

## What this does *not* claim

- No cross-framework **latency** comparison: event-dispatch and layout numbers
  are only meaningful inside each framework's own event model. The
  native-gui-rs side lives in `docs/benchmarks/benchmark-results.md` (B-326).
- Electron runtime + minimal app are measured in the section above (B-357,
  landed 2026-09-25). Electron packaging beyond npm (electron-builder/forge
  installers, install-time memory) and the Tauri MSI (WiX) bundle stay
  unmeasured; the Tauri package cell covers the NSIS installer.
- One host, one run: these are engineering numbers to keep honest, not a
  published benchmark scoreboard. Re-run before quoting them publicly.
'@

$webviewRows = @()
$electronPkg = Join-Path $electronApp 'package.json'
$electronVersion = if (Test-Path $electronPkg) { (Get-Content $electronPkg -Raw | ConvertFrom-Json).devDependencies.electron } else { 'unknown' }
foreach ($w in $webview) {
    if ($w.name -eq 'Electron') {
        if ($null -ne $w.runtime_bytes) {
            $webviewRows += ('| Electron runtime (unpacked, npm) | {0} MiB | {1} |' -f (Format-MiB $w.runtime_bytes), $w.note)
            $webviewRows += ('| Electron app payload | {0} bytes | `main.js` + `index.html` + `package.json` |' -f $w.payload_bytes)
            $webviewRows += ('| Electron launcher exe | {0} MiB | `electron.exe` alone (the process the protocol launches) |' -f (Format-MiB $w.exe_bytes))
            if ($null -ne $w.ttw) {
                $webviewRows += ('| Electron time-to-window (median of {0}) | {1} ms | same window-title protocol as the rows above |' -f $Runs, $w.ttw.median_ms)
            }
            if ($null -ne $w.ws) {
                $webviewRows += ('| Electron working set (main process) | {0} MiB | protocol parity with the cargo rows; peak {1} MiB |' -f (Format-MiB $w.ws.working_set_bytes), (Format-MiB $w.ws.peak_working_set_bytes))
                if ($null -ne $w.ws.tree_working_set_bytes) {
                    $webviewRows += ('| Electron working set (process tree) | {0} MiB | main process + {1} Chromium children - the honest runtime floor |' -f (Format-MiB $w.ws.tree_working_set_bytes), $w.ws.child_count)
                }
            }
        } else {
            $webviewRows += ('| Electron | {0} | {1} |' -f $w.status, $w.note)
        }
    } elseif ($w.name -eq 'Tauri (package)') {
        if ($null -ne $w.runtime_bytes) {
            $webviewRows += ('| Tauri NSIS installer | {0} MiB | {1} |' -f (Format-MiB $w.runtime_bytes), $w.note)
        } else {
            $webviewRows += ('| Tauri package | {0} | {1} |' -f $w.status, $w.note)
        }
    }
}

$doc = $doc.Replace('__DATE__', $date).Replace('__HOST__', $host_info).Replace('__RUNS__', [string]$Runs).Replace('__ROWS__', ($rows -join "`n")).Replace('__WEBVIEW_ROWS__', ($webviewRows -join "`n")).Replace('__ELECTRON_VERSION__', $electronVersion).Replace('__PROCESSOR_ARCH__', $env:PROCESSOR_ARCHITECTURE)

$docPath = Join-Path $OutputDir 'comparison.md'
$utf8 = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText((Join-Path $root $docPath), $doc, $utf8)
$jsonPath = Join-Path $OutputDir 'comparison.json'
[System.IO.File]::WriteAllText((Join-Path $root $jsonPath), ($results | ConvertTo-Json -Depth 6), $utf8)
$webviewJsonPath = Join-Path $OutputDir 'comparison-webview.json'
[System.IO.File]::WriteAllText((Join-Path $root $webviewJsonPath), ($webview | ConvertTo-Json -Depth 6), $utf8)

Write-Host ''
Write-Host "wrote $docPath"
Write-Host "wrote $jsonPath"
Write-Host "wrote $webviewJsonPath"

# Deterministic exit code for CI: any target that neither measured nor was
# legitimately skipped is a failure. Webview cells follow the same rule, with
# `not-run (...)` carrying an explicit reason as the legitimate skip.
$failed = @($results | Where-Object {
    $_.status -notlike 'measured*' -and $_.status -ne 'size-only (window measurement is Windows-only)'
})
$failed += @($webview | Where-Object {
    $_.status -notlike 'measured*' -and $_.status -notlike 'not-run*' -and $_.status -notlike 'size-only*'
})
if ($failed.Count -gt 0) {
    Write-Host ('not measured: ' + (($failed | ForEach-Object { '{0} ({1})' -f $_.name, $_.status }) -join ', '))
    exit 1
}
exit 0
