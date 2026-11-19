# BIZ-003 comparison runner (backlog B-194)
#
# Measures the same three numbers for Native GUI and the framework
# comparators, with one protocol:
#   1. release binary size (the exe that ships in target/release),
#   2. time-to-window: median (plus P10/P90 and every raw sample) of `-Runs`
#      launches after `-WarmupRuns` discarded ones. A Stopwatch starts right
#      before .NET Process.Start and stops when a visible top-level window
#      with a non-empty title is owned by the launched process id. Polling
#      runs in C# with a 1 ms timer period (timeBeginPeriod), so samples are
#      not rounded to the 15.6 ms scheduler tick. Frameworks are launched
#      round-robin so background drift hits every row alike. For Tauri the
#      same launch also records when the page finished loading (the comparator
#      renames its window then), because its first visible window is still a
#      blank WebView2 shell,
#   3. post-show working set: current + peak, sampled 3 s after the window
#      appears (same sampling delay as scripts/measure_memory.sh).
#
# Window measurement needs a desktop session, so it is Windows-only; other
# hosts can still regenerate the binary-size column. Every framework that
# cannot be exercised is reported as `not-run` with a reason - never estimated.
#
# Usage: powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1
#        [-Runs 31] [-WarmupRuns 3] [-SkipBuild] [-OutputDir docs/benchmarks]
#        [-Label arm64]
#
# -Label adds a suffix to the output files so a second host does not
# overwrite the first: `-Label arm64` writes comparison-arm64.md,
# comparison-arm64.json and comparison-webview-arm64.json. Without it the
# files are comparison.md / comparison.json / comparison-webview.json.

[CmdletBinding()]
param(
    [int]$Runs = 31,
    [int]$WarmupRuns = 3,
    [switch]$SkipBuild,
    [string]$OutputDir = 'docs\benchmarks',
    [string]$Label = ''
)
$fileSuffix = if ($Label) { '-' + $Label } else { '' }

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

function Get-PeMachine {
    # Machine type from the PE header, so a report can show that every
    # benchmarked exe is native for the host (x64 vs ARM64 vs emulated).
    param([string]$Path)
    if (-not (Test-Path $Path)) { return $null }
    $fs = [System.IO.File]::OpenRead($Path)
    try {
        $br = New-Object System.IO.BinaryReader($fs)
        $fs.Seek(0x3C, 'Begin') | Out-Null
        $peOffset = $br.ReadInt32()
        $fs.Seek($peOffset + 4, 'Begin') | Out-Null
        $machine = $br.ReadUInt16()
    } finally { $fs.Dispose() }
    switch ($machine) {
        0x8664 { return 'x64' }
        0xAA64 { return 'ARM64' }
        0x014C { return 'x86' }
        0xA641 { return 'ARM64EC' }
        default { return ('0x{0:X4}' -f $machine) }
    }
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

    public static bool HasWindowTitled(uint pid, string title) {
        bool hit = false;
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            uint windowPid;
            GetWindowThreadProcessId(hWnd, out windowPid);
            if (windowPid != pid) { return true; }
            if (!IsWindowVisible(hWnd)) { return true; }
            StringBuilder text = new StringBuilder(256);
            GetWindowTextW(hWnd, text, text.Capacity);
            if (text.ToString() == title) { hit = true; return false; }
            return true;
        }, IntPtr.Zero);
        return hit;
    }

    [DllImport("winmm.dll")] public static extern uint timeBeginPeriod(uint period);
    [DllImport("winmm.dll")] public static extern uint timeEndPeriod(uint period);

    // One timed launch. The Stopwatch starts immediately before Process.Start
    // (no PowerShell Start-Process overhead inside the measurement) and the
    // window poll sleeps 1 ms with a 1 ms timer period, instead of a 20 ms
    // Start-Sleep that Windows rounds up to two 15.625 ms ticks.
    // Returns { ms to first visible titled window, ms to loadedTitle or -1 }.
    public static double[] TimeLaunch(string exe, string arguments, string workDir, string title, string loadedTitle, int timeoutMs) {
        System.Diagnostics.ProcessStartInfo psi = new System.Diagnostics.ProcessStartInfo(exe, arguments ?? "");
        psi.WorkingDirectory = workDir;
        psi.UseShellExecute = false;
        double shown = -1, loaded = -1;
        timeBeginPeriod(1);
        System.Diagnostics.Process proc = null;
        try {
            System.Diagnostics.Stopwatch sw = new System.Diagnostics.Stopwatch();
            sw.Start();
            proc = System.Diagnostics.Process.Start(psi);
            uint pid = (uint)proc.Id;
            while (sw.ElapsedMilliseconds < timeoutMs) {
                if (shown < 0 && FindWindowForProcess(pid, title) != IntPtr.Zero) {
                    shown = sw.Elapsed.TotalMilliseconds;
                    if (string.IsNullOrEmpty(loadedTitle)) { break; }
                }
                if (shown >= 0 && !string.IsNullOrEmpty(loadedTitle) && HasWindowTitled(pid, loadedTitle)) {
                    loaded = sw.Elapsed.TotalMilliseconds;
                    break;
                }
                if (proc.HasExited) { break; }
                System.Threading.Thread.Sleep(1);
            }
        } finally {
            timeEndPeriod(1);
            if (proc != null) {
                try { if (!proc.HasExited) { proc.Kill(); } proc.WaitForExit(5000); } catch (Exception) { }
            }
        }
        return new double[] { shown, loaded };
    }
}
'@
}

function Get-Percentile {
    # Linear interpolation between closest ranks (numpy's default method).
    param([double[]]$Sorted, [double]$Fraction)
    if ($Sorted.Count -eq 1) { return $Sorted[0] }
    $rank = $Fraction * ($Sorted.Count - 1)
    $lo = [int][Math]::Floor($rank)
    $hi = [int][Math]::Ceiling($rank)
    return $Sorted[$lo] + ($Sorted[$hi] - $Sorted[$lo]) * ($rank - $lo)
}

function Get-Median {
    # Same rule as Python's statistics.median, which the publish validator uses.
    param([double[]]$Sorted)
    $n = $Sorted.Count
    if ($n % 2 -eq 1) { return $Sorted[[int](($n - 1) / 2)] }
    return ($Sorted[$n / 2 - 1] + $Sorted[$n / 2]) / 2
}

function New-TimingSummary {
    param([double[]]$Samples, [int]$Warmup)
    if ($null -eq $Samples -or $Samples.Count -eq 0) { return $null }
    $rounded = @($Samples | ForEach-Object { [Math]::Round($_, 2) })
    $sorted = [double[]]@($rounded | Sort-Object)
    return [pscustomobject]@{
        median_ms = (Get-Median $sorted)
        p10_ms = [Math]::Round((Get-Percentile $sorted 0.10), 2)
        p90_ms = [Math]::Round((Get-Percentile $sorted 0.90), 2)
        min_ms = $sorted[0]
        max_ms = $sorted[$sorted.Count - 1]
        runs = $rounded.Count
        warmup_runs = $Warmup
        samples_ms = $rounded
    }
}

function Invoke-TimedLaunch {
    param($Job)
    $argLine = ($Job.args -join ' ')
    $loadedTitle = if ($Job.loaded_title) { $Job.loaded_title } else { '' }
    return [NgrsBenchWin32]::TimeLaunch($Job.exe, $argLine, (Split-Path $Job.exe), $Job.title, $loadedTitle, 20000)
}

# Round-robin timing: every framework gets one launch per round, warm-up rounds
# are discarded, and the measured rounds are summarised per framework.
function Measure-TimeToWindowRoundRobin {
    param([object[]]$Jobs, [int]$Runs, [int]$Warmup)
    foreach ($job in $Jobs) {
        $job | Add-Member -NotePropertyName shown_samples -NotePropertyValue (New-Object System.Collections.Generic.List[double]) -Force
        $job | Add-Member -NotePropertyName loaded_samples -NotePropertyValue (New-Object System.Collections.Generic.List[double]) -Force
        $job | Add-Member -NotePropertyName misses -NotePropertyValue 0 -Force
    }
    for ($round = 0; $round -lt ($Warmup + $Runs); $round++) {
        foreach ($job in $Jobs) {
            $r = Invoke-TimedLaunch $job
            Start-Sleep -Milliseconds 500
            if ($round -lt $Warmup) { continue }
            if ($r[0] -lt 0) { $job.misses++; continue }
            $job.shown_samples.Add($r[0])
            if ($r[1] -ge 0) { $job.loaded_samples.Add($r[1]) }
        }
        Write-Host ("  round {0}/{1}{2}" -f ($round + 1), ($Warmup + $Runs), $(if ($round -lt $Warmup) { ' (warm-up, discarded)' } else { '' }))
    }
    foreach ($job in $Jobs) {
        $job | Add-Member -NotePropertyName ttw -NotePropertyValue (New-TimingSummary -Samples $job.shown_samples.ToArray() -Warmup $Warmup) -Force
        $loadedSummary = $null
        if ($job.loaded_title) { $loadedSummary = New-TimingSummary -Samples $job.loaded_samples.ToArray() -Warmup $Warmup }
        $job | Add-Member -NotePropertyName ttl -NotePropertyValue $loadedSummary -Force
    }
}

function Get-HostSpecs {
    # Hardware and OS facts for the report's fine print. No serial numbers,
    # user names or machine names are collected.
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
    $dimms = @(Get-CimInstance Win32_PhysicalMemory)
    $ramBytes = [long](($dimms | Measure-Object Capacity -Sum).Sum)
    $ramSpeed = ($dimms | Select-Object -First 1).ConfiguredClockSpeed
    $ramTypeCode = ($dimms | Select-Object -First 1).SMBIOSMemoryType
    $ramType = switch ($ramTypeCode) { 26 { 'DDR4' } 34 { 'DDR5' } 35 { 'LPDDR5' } 30 { 'LPDDR4' } 24 { 'DDR3' } default { $null } }
    $gpus = @(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Basic|Remote|Virtual|Parsec|Meta' } | ForEach-Object { $_.Name })
    $video = Get-CimInstance Win32_VideoController | Where-Object { $_.CurrentHorizontalResolution } | Select-Object -First 1
    $disk = $null
    try {
        $osLetter = $env:SystemDrive.TrimEnd(':')
        $d = Get-Partition -DriveLetter $osLetter | Get-Disk
        $pd = Get-PhysicalDisk | Where-Object { [string]$_.DeviceId -eq [string]$d.Number } | Select-Object -First 1
        $disk = [pscustomobject]@{
            model = $d.FriendlyName
            bus = [string]$d.BusType
            media = if ($pd) { [string]$pd.MediaType } else { $null }
            size_bytes = [long]$d.Size
        }
    } catch { }
    $os = Get-CimInstance Win32_OperatingSystem
    $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    $plan = $null
    $planLine = (& powercfg /getactivescheme) 2>$null
    if ($planLine -match '\(([^)]+)\)\s*$') { $plan = $Matches[1] }
    $dpi = (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -ErrorAction SilentlyContinue).AppliedDPI
    $rustc = (& rustc -V) 2>$null
    # The OS architecture comes from the machine-wide environment, because an
    # emulated (x64-on-ARM64) PowerShell reports AMD64 in its own environment.
    $osArch = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment' -ErrorAction SilentlyContinue).PROCESSOR_ARCHITECTURE
    if (-not $osArch) { $osArch = $env:PROCESSOR_ARCHITECTURE }
    $powerSource = $null
    $batteryPercent = $null
    $battery = Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($battery) {
        # BatteryStatus 2 = on AC (charging or full); 1 = discharging.
        $powerSource = if ([int]$battery.BatteryStatus -eq 1) { 'battery' } else { 'AC' }
        $batteryPercent = [int]$battery.EstimatedChargeRemaining
    }
    $powerMode = $null
    $schemes = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes' -ErrorAction SilentlyContinue
    if ($schemes) {
        $overlay = if ($powerSource -eq 'battery') { $schemes.ActiveOverlayDcPowerScheme } else { $schemes.ActiveOverlayAcPowerScheme }
        $powerMode = switch ([string]$overlay) {
            'ded574b5-45a0-4f42-8737-46345c09c238' { 'Best performance' }
            '3af9b8d9-7c97-431d-ad78-34a8bfea439f' { 'Better performance' }
            '961cc777-2547-4f9d-8174-7d86181b8a7a' { 'Best power efficiency' }
            '00000000-0000-0000-0000-000000000000' { 'Balanced' }
            default { $null }
        }
    }
    return [pscustomobject]@{
        cpu = $cpu.Name.Trim()
        cores = [int]$cpu.NumberOfCores
        threads = [int]$cpu.NumberOfLogicalProcessors
        ram_bytes = $ramBytes
        ram_modules = $dimms.Count
        ram_type = $ramType
        ram_mts = $ramSpeed
        gpu = ($gpus -join ', ')
        os_disk = $disk
        os = $os.Caption.Trim()
        os_display_version = $cv.DisplayVersion
        os_build = ('{0}.{1}' -f $cv.CurrentBuild, $cv.UBR)
        arch = $env:PROCESSOR_ARCHITECTURE
        os_arch = $osArch
        power_source = $powerSource
        battery_percent = $batteryPercent
        power_mode = $powerMode
        power_plan = $plan
        display = if ($video) { ('{0}x{1} @ {2} Hz' -f $video.CurrentHorizontalResolution, $video.CurrentVerticalResolution, $video.CurrentRefreshRate) } else { $null }
        display_scale_percent = if ($dpi) { [int][Math]::Round($dpi / 96.0 * 100) } else { $null }
        rustc = $rustc
        run_date = [DateTime]::UtcNow.ToString('yyyy-MM-dd')
    }
}

function Format-HostFinePrint {
    param($HostSpecs)
    if ($null -eq $HostSpecs) { return '' }
    $parts = @()
    $parts += ('{0} ({1} cores / {2} threads)' -f $HostSpecs.cpu, $HostSpecs.cores, $HostSpecs.threads)
    $ram = '{0} GB' -f [Math]::Round($HostSpecs.ram_bytes / 1GB)
    if ($HostSpecs.ram_type -and $HostSpecs.ram_mts) { $ram += (' {0}-{1} ({2} modules)' -f $HostSpecs.ram_type, $HostSpecs.ram_mts, $HostSpecs.ram_modules) }
    $parts += $ram
    if ($HostSpecs.gpu) { $parts += $HostSpecs.gpu }
    if ($HostSpecs.os_disk) {
        $kind = if ($HostSpecs.os_disk.bus -eq 'NVMe') { 'NVMe SSD' } elseif ($HostSpecs.os_disk.media) { $HostSpecs.os_disk.media } else { $HostSpecs.os_disk.bus }
        $model = $HostSpecs.os_disk.model -replace '^NVMe\s+', ''
        $parts += ('OS drive {0} ({1}, {2:N0} GB)' -f $model, $kind, ($HostSpecs.os_disk.size_bytes / 1e9))
    }
    $osPart = '{0} {1} (build {2})' -f $HostSpecs.os, $HostSpecs.os_display_version, $HostSpecs.os_build
    if ($HostSpecs.os_arch -and $HostSpecs.os_arch -ne 'AMD64') { $osPart = '{0} {1} {2} (build {3})' -f $HostSpecs.os, $HostSpecs.os_arch, $HostSpecs.os_display_version, $HostSpecs.os_build }
    $parts += $osPart
    if ($HostSpecs.power_plan) {
        $power = '{0} power plan' -f $HostSpecs.power_plan
        if ($HostSpecs.power_mode) { $power += (', {0} power mode' -f $HostSpecs.power_mode) }
        if ($HostSpecs.power_source -eq 'AC') { $power += ', on AC power' }
        elseif ($HostSpecs.power_source -eq 'battery') { $power += ', on battery' }
        $parts += $power
    }
    if ($HostSpecs.display) {
        $disp = $HostSpecs.display
        if ($HostSpecs.display_scale_percent) { $disp += (', {0}% scale' -f $HostSpecs.display_scale_percent) }
        $parts += $disp
    }
    if ($HostSpecs.rustc -match '^rustc\s+(\S+)') { $parts += ('Rust {0}' -f $Matches[1]) }
    $parts += ('run {0}' -f $HostSpecs.run_date)
    return ($parts -join (' {0} ' -f [char]0x00B7))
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
    $private = $proc.PrivateMemorySize64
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
    return [pscustomobject]@{ working_set_bytes = $working; peak_working_set_bytes = $peak; private_bytes = $private; tree_working_set_bytes = $tree; child_count = $children }
}

# --- Targets ----------------------------------------------------------------
# build_dir = directory to run cargo in; build_args = cargo arguments;
# exe = path relative to build_dir; title = the window title the app shows.
$targets = @(
    [pscustomobject]@{
        name = 'native-gui'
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
        loaded_title = 'Benchmark Comparator (page loaded)'
        runtime = 'WebView2 (system prerequisite)'
    }
)

# --- Run --------------------------------------------------------------------
$results = @()
$timingJobs = @()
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
    $ttw = $null
    $ws = $null
    if ($isWindowsHost) {
        $ws = Measure-WorkingSet -ExePath $exePath -Title $target.title
        $status = 'measured'
        $timingJobs += [pscustomobject]@{ name = $target.name; exe = $exePath; args = @(); title = $target.title; loaded_title = $target.loaded_title }
    } else {
        $status = 'size-only (window measurement is Windows-only)'
    }
    Write-Host ("  size={0} bytes" -f $size)
    if ($null -ne $ws) { Write-Host ("  working set={0} MiB, peak={1} MiB" -f (Format-MiB $ws.working_set_bytes), (Format-MiB $ws.peak_working_set_bytes)) }
    $peMachine = Get-PeMachine $exePath
    Write-Host ("  pe machine={0}" -f $peMachine)
    $results += [pscustomobject]@{ name = $target.name; status = $status; size = $size; ttw = $ttw; ws = $ws; note = $target.note; runtime = $target.runtime; pe_machine = $peMachine }
}

# Time-to-window for every measurable row, launched round-robin.
if ($timingJobs.Count -gt 0) {
    Write-Host ("== time-to-window: {0} warm-up + {1} measured rounds, round-robin ==" -f $WarmupRuns, $Runs)
    Measure-TimeToWindowRoundRobin -Jobs $timingJobs -Runs $Runs -Warmup $WarmupRuns
    foreach ($job in $timingJobs) {
        $r = $results | Where-Object { $_.name -eq $job.name } | Select-Object -First 1
        $r.ttw = $job.ttw
        if ($job.loaded_title) { $r | Add-Member -NotePropertyName ttl -NotePropertyValue $job.ttl -Force }
        if ($null -eq $r.ttw -or $null -eq $r.ws -or $job.misses -gt 0) { $r.status = 'measured (window not found)' }
        if ($null -ne $r.ttw) { Write-Host ("  {0}: median={1} ms p10={2} p90={3} (n={4})" -f $job.name, $r.ttw.median_ms, $r.ttw.p10_ms, $r.ttw.p90_ms, $r.ttw.runs) }
        if ($null -ne $job.ttl) { Write-Host ("  {0} page loaded: median={1} ms p10={2} p90={3} (n={4})" -f $job.name, $job.ttl.median_ms, $job.ttl.p10_ms, $job.ttl.p90_ms, $job.ttl.runs) }
    }
}

$hostSpecs = $null
if ($isWindowsHost) {
    $hostSpecs = Get-HostSpecs
    $hostSpecs | Add-Member -NotePropertyName fine_print -NotePropertyValue (Format-HostFinePrint $hostSpecs) -Force
}
foreach ($r in $results) { $r | Add-Member -NotePropertyName host -NotePropertyValue $hostSpecs -Force }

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
        $electronJob = [pscustomobject]@{ name = 'Electron'; exe = $electronExe; args = $electronArgs; title = 'Benchmark Comparator'; loaded_title = $null }
        Measure-TimeToWindowRoundRobin -Jobs @($electronJob) -Runs $Runs -Warmup $WarmupRuns
        $ttw = $electronJob.ttw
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
        pe_machine = (Get-PeMachine $electronExe)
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

foreach ($w in $webview) { $w | Add-Member -NotePropertyName host -NotePropertyValue $hostSpecs -Force }

# --- Report -----------------------------------------------------------------
if (-not (Test-Path $OutputDir)) { New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null }

$rows = @()
foreach ($r in $results) {
    $sizeCell = if ($null -ne $r.size) { Format-MiB $r.size } else { 'not-run' }
    $ttwCell = if ($null -ne $r.ttw) { '{0:N1} ms' -f $r.ttw.median_ms } else { 'not-run' }
    $spreadCell = if ($null -ne $r.ttw) { '{0:N1} / {1:N1} ms (n={2})' -f $r.ttw.p10_ms, $r.ttw.p90_ms, $r.ttw.runs } else { 'not-run' }
    $wsCell = if ($null -ne $r.ws) { Format-MiB $r.ws.working_set_bytes } else { 'not-run' }
    $peakCell = if ($null -ne $r.ws) { Format-MiB $r.ws.peak_working_set_bytes } else { 'not-run' }
    $rows += ('| {0} | {1} MiB | {2} | {3} | {4} MiB | {5} MiB | {6} |' -f $r.name, $sizeCell, $ttwCell, $spreadCell, $wsCell, $peakCell, $r.note)
}

$pageLoadedLine = ''
$tauriRow = $results | Where-Object { $_.name -eq 'Tauri' } | Select-Object -First 1
if ($null -ne $tauriRow -and $null -ne $tauriRow.ttl) {
    $pageLoadedLine = ('- **Tauri page loaded:** median {0:N1} ms (P10 {1:N1} / P90 {2:N1} ms, n={3}), timed in the same launches as the row above. The comparator renames its window when WebView2 reports the page finished loading, so this is the earliest point its content can be on screen.' -f $tauriRow.ttl.median_ms, $tauriRow.ttl.p10_ms, $tauriRow.ttl.p90_ms, $tauriRow.ttl.runs)
}

$host_info = ('{0}, {1} logical processors' -f $env:PROCESSOR_IDENTIFIER, $env:NUMBER_OF_PROCESSORS)
$finePrint = Format-HostFinePrint $hostSpecs
if ($finePrint) { $host_info = $finePrint }
$date = [DateTime]::UtcNow.ToString('yyyy-MM-dd HH:mm') + ' UTC'

$doc = @'
# Framework Comparison (BIZ-003)

Measured comparison evidence for `native-gui` against framework
comparators (backlog **B-194**). Every number was produced by
`scripts/benchmarks/run_comparison.ps1` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.

- **Date:** __DATE__
- **Host:** __HOST__
- **Protocol:** release builds; time-to-window = __RUNS__ measured launches
  per framework after __WARMUP__ discarded warm-up launches, run round-robin
  across frameworks. A Stopwatch starts immediately before .NET
  `Process.Start` and stops when the app's own visible, titled window
  appears; the window poll sleeps 1 ms with a 1 ms timer period. Working set
  sampled 3 s after the window is up (same delay as
  `scripts/measure_memory.sh`).
- **Scope:** bare windows only (no widgets beyond a default window) so the
  comparison isolates framework + runtime cost, not application work.

## Results

| Framework | Release exe | Time-to-window (median) | P10 / P90 | Working set | Peak working set | Comparator app |
|---|---|---|---|---|---|---|
__ROWS__

__PAGE_LOADED__
__PE_LINE__

<sub>Measured on: __HOST__</sub>

Interpreting the columns:

- **Release exe** is the single executable in `target/release`. It excludes
  runtime prerequisites such as WebView2 (Tauri) or GTK4 (the Linux
  native-gui lane), which are called out per row.
- **Time-to-window** measures process start to first visible window and
  includes runtime initialization (GL/wgpu surface setup for egui/iced). The
  binaries are warm in the OS file cache after the warm-up launches, so this
  is launch cost, not disk cost. Compare medians together with the P10/P90
  spread: a gap smaller than the spread is a tie on this host.
- **Webview caveat (Tauri, Electron):** both show their window before the web
  content has loaded, so for them time-to-window counts a blank shell. The
  native-gui window already has its real controls laid out and painted at that
  moment. The Tauri page-loaded line above shows how much later its content
  arrives.
- **Working set / peak** are post-show samples of the *whole process*. Widget
  graphs are identical (empty windows), so this is the framework floor, not an
  application budget.

## Webview comparator cells (B-357)

Electron and the package-level Tauri cell use the same protocol pieces
(time-to-window = median of __RUNS__ launches after __WARMUP__ warm-ups; working set sampled 3 s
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
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 31
```

Prerequisites: a Rust toolchain; network access for the first comparator build
(crates.io) and for the Electron cell (npm downloads `electron@__ELECTRON_VERSION__`
on first run, ~100 MB); Node.js/npm plus `npx` for the Electron and Tauri
package cells; the WebView2 runtime for the Tauri rows (preinstalled on current
Windows 10/11). The comparator apps live under `scripts/benchmarks/apps/` as
standalone crates and are deliberately outside the Native GUI workspace, so
`cargo test` / `cargo check --examples` never build them.

On non-Windows hosts the script still regenerates the binary-size column and
marks window-based cells `not-run (window measurement is Windows-only)`; GTK /
Cocoa numbers for the Native GUI lane belong to those platforms' own lanes,
matching the per-lane evidence rules in `docs/benchmarks/benchmark-results.md`.

## What this does *not* claim

- No cross-framework **latency** comparison: event-dispatch and layout numbers
  are only meaningful inside each framework's own event model. The Native GUI side lives in `docs/benchmarks/benchmark-results.md` (B-326).
- Electron runtime + minimal app are measured in the section above (B-357,
  landed 2026-09-25). Electron packaging beyond npm (electron-builder/forge
  installers, install-time memory) and the Tauri MSI (WiX) bundle stay
  unmeasured; the Tauri package cell covers the NSIS installer.
- One host, one run: these are engineering numbers for this machine, not a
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
                $webviewRows += ('| Electron time-to-window (median of {0}) | {1:N1} ms | P10 {2:N1} / P90 {3:N1} ms; same window-title protocol as the rows above |' -f $w.ttw.runs, $w.ttw.median_ms, $w.ttw.p10_ms, $w.ttw.p90_ms)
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

$electronArch = $env:PROCESSOR_ARCHITECTURE
$electronRow = $webview | Where-Object { $_.name -eq 'Electron' } | Select-Object -First 1
if ($null -ne $electronRow -and $electronRow.pe_machine -and $electronRow.pe_machine -ne 'x64') { $electronArch = $electronRow.pe_machine }
$peParts = @($results | Where-Object { $_.pe_machine } | ForEach-Object { '{0} {1}' -f $_.name, $_.pe_machine })
if ($null -ne $electronRow -and $electronRow.pe_machine) { $peParts += ('Electron {0}' -f $electronRow.pe_machine) }
$peLine = if ($peParts.Count -gt 0) { '- **Executable architecture (PE header):** ' + ($peParts -join ', ') + '.' } else { '' }
$doc = $doc.Replace('__PE_LINE__', $peLine).Replace('__PAGE_LOADED__', $pageLoadedLine).Replace('__WARMUP__', [string]$WarmupRuns)
$doc = $doc.Replace('__DATE__', $date).Replace('__HOST__', $host_info).Replace('__RUNS__', [string]$Runs).Replace('__ROWS__', ($rows -join "`n")).Replace('__WEBVIEW_ROWS__', ($webviewRows -join "`n")).Replace('__ELECTRON_VERSION__', $electronVersion).Replace('__PROCESSOR_ARCH__', $electronArch)

$docPath = Join-Path $OutputDir ('comparison{0}.md' -f $fileSuffix)
$utf8 = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText((Join-Path $root $docPath), $doc, $utf8)
$jsonPath = Join-Path $OutputDir ('comparison{0}.json' -f $fileSuffix)
[System.IO.File]::WriteAllText((Join-Path $root $jsonPath), ($results | ConvertTo-Json -Depth 6), $utf8)
$webviewJsonPath = Join-Path $OutputDir ('comparison-webview{0}.json' -f $fileSuffix)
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
