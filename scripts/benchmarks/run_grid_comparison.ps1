# Data-grid comparison runner (B-1650..B-1654)
#
# Five apps show the same dataset (scripts/benchmarks/apps/grid_dataset.rs) in
# a grid: native-gui (its DataGrid widget), Tauri 2 (a plain HTML table),
# iced 0.14 (its table widget), Slint 1.19 (ListView rows) and GPUI 0.2.2
# (uniform_list). Every number comes from outside the app, with one method
# for all five (scripts/benchmarks/GridBench.cs):
#
#   render time  - process start until the grid is on screen: the harness
#                  reads the composed desktop (GDI BitBlt) every ~1 ms and
#                  waits until two bands of the window (the first data rows
#                  and rows further down) both show text on a light
#                  background. Also records time to the first visible window.
#                  `-LaunchRuns` measured launches per app after `-Warmup`
#                  discarded ones, round-robin across apps.
#   memory       - working set 3 s after the grid is on screen: the app's own
#                  process and its whole process tree (WebView2 children).
#   click        - injected left click on a row; time until a 12 px strip
#                  across that row changes on screen.
#   edit (F2)    - click to select, then an injected F2; time until the strip
#                  changes (the editor appears). Escape closes it again.
#   scroll       - a wheel notch every 8 ms with the cursor over the grid;
#                  the harness records every time the grid region changes on
#                  screen until it stops changing (end of data) or 12 s pass.
#                  FPS = changed frames per second while scrolling; a jank
#                  frame is a gap of more than 1.5 display refreshes between
#                  two changes, i.e. at least one refresh showed no progress.
#
# Interaction runs happen in `-Sessions` fresh launches per app and row
# count (after `-WarmupSessions` discarded), each with `-Trials` clicks and
# `-Trials` F2 presses on different rows and one scroll run.
#
# Usage: powershell -NoProfile -File scripts/benchmarks/run_grid_comparison.ps1
#        [-Rows 500,5000] [-LaunchRuns 31] [-Warmup 3] [-Sessions 5]
#        [-WarmupSessions 1] [-Trials 7] [-SkipBuild] [-Label arm64]
#        [-Frameworks native-gui,Tauri,...]
# Output: docs/benchmarks/grid-comparison[-<label>].json and screenshots in
# docs/benchmarks/grid-screens/<label or x64>/. The markdown and charts are
# generated from the JSON by scripts/benchmarks/generate_grid_report.py.

[CmdletBinding()]
param(
    [string[]]$Rows = @('500', '5000'),
    [int]$LaunchRuns = 31,
    [int]$Warmup = 3,
    [int]$Sessions = 5,
    [int]$WarmupSessions = 1,
    [int]$Trials = 7,
    [switch]$SkipBuild,
    [switch]$SkipScreenshots,
    [string]$OutputDir = 'docs\benchmarks',
    [string]$Label = '',
    [string[]]$Frameworks = @()
)
$ErrorActionPreference = 'Stop'
# `powershell -File` passes "500,5000" as one string, so split lists here.
$RowCounts = [int[]]@($Rows | ForEach-Object { $_ -split ',' } | Where-Object { $_ } | ForEach-Object { [int]$_ })
$Frameworks = @($Frameworks | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
$fileSuffix = if ($Label) { '-' + $Label } else { '' }
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $root
. (Join-Path $PSScriptRoot 'host_specs.ps1')

Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'GridBench.cs'))) -ReferencedAssemblies System.Windows.Forms, System.Drawing
# Every app starts at the scheduling an interactive launch gets, whatever
# started this script (see LaunchPriority.cs).
Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'LaunchPriority.cs')))
$launchCondition = [NgrsLaunchPriority]::Normalize()
Write-Host "launch condition: $launchCondition"

$dpiMode = [GridBench]::MakeDpiAware()
$expectedDigest = @{ 500 = '63ed9964'; 5000 = 'b1ba2dec' }

$apps = @(
    [pscustomobject]@{ name = 'native-gui'; dir = 'native-gui-grid'; exe = 'native-gui-grid.exe'; own_manifest = $false
        note = 'native-gui DataGrid widget (owner-drawn Win32 grid), paints only visible rows' },
    [pscustomobject]@{ name = 'Tauri'; dir = 'tauri-grid'; exe = 'tauri-grid.exe'; own_manifest = $false
        note = 'Tauri 2 + WebView2, plain HTML <table> with every row in the DOM (no virtualization library)' },
    [pscustomobject]@{ name = 'iced'; dir = 'iced-grid'; exe = 'iced-grid.exe'; own_manifest = $false
        note = 'iced 0.14 table widget in a scrollable, a widget per cell (no virtualization)' },
    [pscustomobject]@{ name = 'Slint'; dir = 'slint-grid'; exe = 'slint-grid.exe'; own_manifest = $false
        note = 'Slint 1.19 ListView of row components (virtualized), default winit + FemtoVG renderer' },
    [pscustomobject]@{ name = 'GPUI'; dir = 'gpui-grid'; exe = 'gpui-grid.exe'; own_manifest = $true
        note = 'GPUI 0.2.2 uniform_list (virtualized), DirectX 11 renderer' }
)
if ($Frameworks.Count -gt 0) { $apps = @($apps | Where-Object { $Frameworks -contains $_.name }) }
if ($apps.Count -eq 0) { throw "no frameworks selected (got: $($Frameworks -join ', '))" }

function Get-Percentile { param([double[]]$Sorted, [double]$Fraction)
    if ($Sorted.Count -eq 1) { return $Sorted[0] }
    $rank = $Fraction * ($Sorted.Count - 1); $lo = [int][Math]::Floor($rank); $hi = [int][Math]::Ceiling($rank)
    return $Sorted[$lo] + ($Sorted[$hi] - $Sorted[$lo]) * ($rank - $lo)
}
function Get-Median { param([double[]]$Sorted)
    $n = $Sorted.Count
    if ($n % 2 -eq 1) { return $Sorted[[int](($n - 1) / 2)] }
    return ($Sorted[$n / 2 - 1] + $Sorted[$n / 2]) / 2
}
function New-Summary { param([double[]]$Samples, [int]$Digits = 2)
    if ($null -eq $Samples -or $Samples.Count -eq 0) { return $null }
    $r = @($Samples | ForEach-Object { [Math]::Round($_, $Digits) })
    $s = [double[]]@($r | Sort-Object)
    return [pscustomobject]@{
        median = (Get-Median $s); p10 = [Math]::Round((Get-Percentile $s 0.10), $Digits); p90 = [Math]::Round((Get-Percentile $s 0.90), $Digits)
        min = $s[0]; max = $s[$s.Count - 1]; n = $r.Count; samples = $r
    }
}
function Get-TreeWorkingSet { param([int]$RootPid)
    $all = @(Get-CimInstance Win32_Process)
    $ids = New-Object System.Collections.Generic.List[int]
    $queue = New-Object System.Collections.Generic.Queue[int]
    $queue.Enqueue($RootPid)
    while ($queue.Count -gt 0) {
        $cur = $queue.Dequeue()
        foreach ($c in $all) { if ($c.ParentProcessId -eq $cur -and $c.ProcessId -ne $cur -and $c.Name -ne 'conhost.exe') { $ids.Add([int]$c.ProcessId); $queue.Enqueue([int]$c.ProcessId) } }
    }
    $main = $all | Where-Object { $_.ProcessId -eq $RootPid } | Select-Object -First 1
    $tree = [long]$main.WorkingSetSize
    foreach ($id in $ids) { $p = $all | Where-Object { $_.ProcessId -eq $id } | Select-Object -First 1; if ($p) { $tree += [long]$p.WorkingSetSize } }
    $proc = Get-Process -Id $RootPid -ErrorAction SilentlyContinue
    return [pscustomobject]@{ main_bytes = [long]$main.WorkingSetSize; main_private_bytes = if ($proc) { [long]$proc.PrivateMemorySize64 } else { $null }; tree_bytes = $tree; child_processes = $ids.Count }
}
function Stop-Tree { param($Proc)
    if ($null -eq $Proc) { return }
    try { & taskkill.exe /PID $Proc.Id /T /F 2>$null | Out-Null } catch { }
    try { $Proc.WaitForExit(5000) | Out-Null } catch { }
}

# --- Build -------------------------------------------------------------------
$results = @()
foreach ($app in $apps) {
    $dir = Join-Path $root ('scripts\benchmarks\apps\' + $app.dir)
    $app | Add-Member -NotePropertyName exe_path -NotePropertyValue (Join-Path $dir ('target\release\' + $app.exe)) -Force
    $app | Add-Member -NotePropertyName status -NotePropertyValue 'measured' -Force
    $app | Add-Member -NotePropertyName build_error -NotePropertyValue $null -Force
    if (-not $SkipBuild) {
        Write-Host "== build $($app.name) =="
        Push-Location $dir
        try {
            $log = Invoke-CargoBuild -BuildArgs @('build', '--release') -ClearWorkspaceRustflags:([bool]$app.own_manifest)
            if ($LASTEXITCODE -ne 0) {
                $app.status = 'build-failed'
                $app.build_error = (@($log | Where-Object { $_ -match 'error' } | Select-Object -First 8) -join "`n")
                Write-Host $app.build_error
            }
        } finally { Pop-Location }
    }
    if ($app.status -eq 'measured' -and -not (Test-Path $app.exe_path)) { $app.status = 'not-run (missing exe)' }
    if ($app.status -eq 'measured' -and $app.name -eq 'Tauri' -and -not (Test-ComctlManifest $app.exe_path)) { $app.status = 'not-run (exe has no Common Controls v6 manifest)' }
}
$live = @($apps | Where-Object { $_.status -eq 'measured' })

$hostSpecs = Get-HostSpecs
$hostSpecs | Add-Member -NotePropertyName launch_priority -NotePropertyValue $launchCondition -Force
$refresh = [double]((Get-CimInstance Win32_VideoController | Where-Object { $_.CurrentRefreshRate } | Select-Object -First 1).CurrentRefreshRate)
if (-not $refresh) { $refresh = 60 }
$frameMs = 1000.0 / $refresh
$jankMs = 1.5 * $frameMs
$shotDir = Join-Path $root (Join-Path $OutputDir ('grid-screens\' + $(if ($Label) { $Label } else { 'x64' })))
if (-not $SkipScreenshots) { New-Item -ItemType Directory -Force -Path $shotDir | Out-Null }

$backdrop = [Backdrop]::Show()
$displayDpi = [int][GridBench]::WindowDpi($backdrop)
$hostSpecs | Add-Member -NotePropertyName display_scale_percent -NotePropertyValue ([int][Math]::Round($displayDpi * 100.0 / 96)) -Force
$hostSpecs | Add-Member -NotePropertyName harness_dpi_awareness -NotePropertyValue $dpiMode -Force
Write-Host ("display {0} dpi ({1}%), harness {2}" -f $displayDpi, $hostSpecs.display_scale_percent, $dpiMode)
Start-Sleep -Milliseconds 500
$cells = @{}
try {
    foreach ($n in $RowCounts) {
        $argLine = "--rows $n"
        # --- Phase A: render time, round-robin ------------------------------
        $ready = @{}; $window = @{}; $miss = @{}; $titles = @{}; $clients = @{}
        foreach ($app in $live) { $ready[$app.name] = New-Object System.Collections.Generic.List[double]; $window[$app.name] = New-Object System.Collections.Generic.List[double]; $miss[$app.name] = 0 }
        Write-Host ("== {0} rows: render time, {1} warm-up + {2} measured launches each, round-robin ==" -f $n, $Warmup, $LaunchRuns)
        for ($round = 0; $round -lt ($Warmup + $LaunchRuns); $round++) {
            foreach ($app in $live) {
                $r = [GridBench]::LaunchUntilReady($app.exe_path, $argLine, 'Grid Benchmark', 30000, $true)
                $titles[$app.name] = $r.Title
                if ($r.Client) { $clients[$app.name] = $r.Client }
                Stop-Tree $r.Proc
                Start-Sleep -Milliseconds 500
                if ($round -lt $Warmup) { continue }
                if ($r.ReadyMs -lt 0) { $miss[$app.name]++; continue }
                $ready[$app.name].Add($r.ReadyMs); $window[$app.name].Add($r.WindowMs)
            }
            Write-Host ("  round {0}/{1}" -f ($round + 1), ($Warmup + $LaunchRuns))
        }
        # --- Phase B: memory, click, edit, scroll ---------------------------
        $mem = @{}; $clicks = @{}; $edits = @{}; $scrolls = @{}
        foreach ($app in $live) { $mem[$app.name] = @(); $clicks[$app.name] = New-Object System.Collections.Generic.List[double]; $edits[$app.name] = New-Object System.Collections.Generic.List[double]; $scrolls[$app.name] = @() }
        Write-Host ("== {0} rows: interaction, {1} warm-up + {2} measured sessions each ==" -f $n, $WarmupSessions, $Sessions)
        for ($s = 0; $s -lt ($WarmupSessions + $Sessions); $s++) {
            foreach ($app in $live) {
                $r = [GridBench]::LaunchUntilReady($app.exe_path, $argLine, 'Grid Benchmark', 30000, $true)
                if ($r.ReadyMs -lt 0) { Stop-Tree $r.Proc; continue }
                $measured = $s -ge $WarmupSessions
                Start-Sleep -Seconds 3
                if ($measured) { $mem[$app.name] += (Get-TreeWorkingSet -RootPid $r.Proc.Id) }
                [GridBench]::BringToFront($r.Hwnd)
                Start-Sleep -Milliseconds 300
                $c = [GridBench]::Client($r.Hwnd)
                $firstShot = (-not $SkipScreenshots) -and $s -eq $WarmupSessions
                if ($firstShot) { [GridBench]::SaveClient($r.Hwnd, (Join-Path $shotDir ('{0}-{1}-populated.png' -f $app.dir, $n))) }
                # Rows to click: 7 heights between 120 px and 420 px into the
                # client area, all inside the data rows of every app.
                $ys = [int[]]@(0..($Trials - 1) | ForEach-Object { $c.Y + 126 + 46 * $_ })
                $clickX = $c.X + 190
                $stripW = [Math]::Min($c.W - 40, 940)
                $cl = [GridBench]::ClickLatencies($r.Hwnd, $clickX, $ys, $c.X + 10, $stripW, 150)
                if ($firstShot) { [GridBench]::SaveClient($r.Hwnd, (Join-Path $shotDir ('{0}-{1}-selected.png' -f $app.dir, $n))) }
                $ed = [GridBench]::EditLatencies($r.Hwnd, $clickX, $ys, $c.X + 10, $stripW, 150)
                if ($firstShot) {
                    [GridBench]::MoveTo($clickX, $ys[2]); Start-Sleep -Milliseconds 150
                    [GridBench]::ClickLatencies($r.Hwnd, $clickX, [int[]]@($ys[2]), $c.X + 10, $stripW, 150) | Out-Null
                    [GridBench]::Key(0x71); Start-Sleep -Milliseconds 400
                    [GridBench]::SaveClient($r.Hwnd, (Join-Path $shotDir ('{0}-{1}-editing.png' -f $app.dir, $n)))
                    [GridBench]::Key(0x1B); Start-Sleep -Milliseconds 300
                }
                $sc = [GridBench]::Scroll($c.X + [int]($c.W / 2), $c.Y + [int]($c.H / 2), $c.X + 10, $c.Y + 60, 240, $c.H - 100, 8, 12000, 1000)
                Stop-Tree $r.Proc
                Start-Sleep -Milliseconds 500
                if (-not $measured) { continue }
                foreach ($v in $cl) { if ($v -ge 0) { $clicks[$app.name].Add($v) } else { $miss[$app.name]++ } }
                foreach ($v in $ed) { if ($v -ge 0) { $edits[$app.name].Add($v) } else { $miss[$app.name]++ } }
                $ts = $sc.FrameTimestampsMs
                $gaps = @(); for ($i = 1; $i -lt $ts.Count; $i++) { $gaps += ($ts[$i] - $ts[$i - 1]) }
                $active = if ($ts.Count -gt 1) { $ts[$ts.Count - 1] - $ts[0] } else { 0 }
                $scrolls[$app.name] += [pscustomobject]@{
                    frames = $ts.Count; active_ms = [Math]::Round($active, 1)
                    fps = if ($active -gt 0) { [Math]::Round(($ts.Count - 1) * 1000.0 / $active, 1) } else { $null }
                    jank_frames = @($gaps | Where-Object { $_ -gt $jankMs }).Count
                    longest_gap_ms = if ($gaps.Count) { [Math]::Round(($gaps | Measure-Object -Maximum).Maximum, 1) } else { $null }
                    reached_end = $sc.ReachedEnd; notches = $sc.Notches
                    gaps_ms = @($gaps | ForEach-Object { [Math]::Round($_, 2) })
                }
            }
            Write-Host ("  session {0}/{1}" -f ($s + 1), ($WarmupSessions + $Sessions))
        }
        foreach ($app in $live) {
            $title = $titles[$app.name]
            $want = $expectedDigest[[int]$n]
            $digestOk = [bool]($want -and $title -and $title.Contains(" $n $want"))
            $sc = @($scrolls[$app.name])
            $allGaps = [double[]]@($sc | ForEach-Object { $_.gaps_ms } | ForEach-Object { $_ })
            $cells["$($app.name)|$n"] = [pscustomobject]@{
                framework = $app.name; rows = $n; note = $app.note; title = $title; dataset_digest_ok = $digestOk
                client = $clients[$app.name]
                misses = $miss[$app.name]
                window_ms = New-Summary $window[$app.name].ToArray()
                ready_ms = New-Summary $ready[$app.name].ToArray()
                click_ms = New-Summary $clicks[$app.name].ToArray()
                edit_ms = New-Summary $edits[$app.name].ToArray()
                memory = @($mem[$app.name])
                memory_main_mib = New-Summary ([double[]]@($mem[$app.name] | ForEach-Object { $_.main_bytes / 1MB }))
                memory_tree_mib = New-Summary ([double[]]@($mem[$app.name] | ForEach-Object { $_.tree_bytes / 1MB }))
                scroll_runs = $sc
                scroll_fps = New-Summary ([double[]]@($sc | Where-Object { $null -ne $_.fps } | ForEach-Object { $_.fps }))
                scroll_frame_ms = New-Summary $allGaps
                scroll_jank_frames = [int](($sc | Measure-Object -Property jank_frames -Sum).Sum)
                scroll_frames = [int](($sc | Measure-Object -Property frames -Sum).Sum)
                scroll_reached_end = @($sc | Where-Object { $_.reached_end }).Count
            }
            Write-Host ("  {0} {1} rows: ready median {2} ms, click {3} ms, F2 {4} ms, scroll {5} fps, tree {6} MiB, digest ok={7}" -f $app.name, $n,
                $cells["$($app.name)|$n"].ready_ms.median, $cells["$($app.name)|$n"].click_ms.median, $cells["$($app.name)|$n"].edit_ms.median,
                $cells["$($app.name)|$n"].scroll_fps.median, $cells["$($app.name)|$n"].memory_tree_mib.median, $digestOk)
        }
    }
} finally {
    [Backdrop]::Close()
}

$out = [pscustomobject]@{
    generated_utc = [DateTime]::UtcNow.ToString('yyyy-MM-dd HH:mm')
    host = $hostSpecs
    host_fine_print = (Format-HostFinePrint $hostSpecs)
    protocol = [pscustomobject]@{
        launch_runs = $LaunchRuns; warmup_runs = $Warmup; sessions = $Sessions; warmup_sessions = $WarmupSessions; trials_per_session = $Trials
        rows = $RowCounts; refresh_hz = $refresh; jank_threshold_ms = [Math]::Round($jankMs, 2); wheel_notch_interval_ms = 8; scroll_cap_ms = 12000
    }
    frameworks = @($apps | ForEach-Object {
        [pscustomobject]@{ name = $_.name; note = $_.note; status = $_.status; build_error = $_.build_error
            exe_bytes = if (Test-Path $_.exe_path) { (Get-Item $_.exe_path).Length } else { $null }
            pe_machine = $null }
    })
    cells = @($cells.Values | Sort-Object rows, framework)
}
$jsonPath = Join-Path $root (Join-Path $OutputDir ('grid-comparison{0}.json' -f $fileSuffix))
[IO.File]::WriteAllText($jsonPath, ($out | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding($false)))
Write-Host "wrote $jsonPath"
