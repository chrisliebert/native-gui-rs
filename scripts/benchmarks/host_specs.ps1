# Host spec helpers shared by run_comparison.ps1 and run_grid_comparison.ps1
# (B-194, B-1650). Every value is read from the machine itself (CIM, the
# registry, powercfg, rustc); nothing is typed in. Dot-source this file.

function Get-HostSpecs {
    # Hardware and OS facts for the report's fine print. No serial numbers,
    # user names or machine names are collected.
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
    $dimms = @(Get-CimInstance Win32_PhysicalMemory)
    $ramBytes = [long](($dimms | Measure-Object Capacity -Sum).Sum)
    $ramSpeed = ($dimms | Select-Object -First 1).ConfiguredClockSpeed
    $ramTypeCode = ($dimms | Select-Object -First 1).SMBIOSMemoryType
    $ramType = switch ($ramTypeCode) { 26 { 'DDR4' } 34 { 'DDR5' } 35 { 'LPDDR5' } 30 { 'LPDDR4' } 24 { 'DDR3' } default { $null } }
    $gpus = @(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Basic|Remote|Virtual|Parsec|Meta|DisplayLink' } | ForEach-Object { $_.Name } | Select-Object -Unique)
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
    # Effective DPI of the primary monitor, asked per-monitor-aware so Windows
    # reports the real scale (AppliedDPI in the registry can lag behind a
    # scale change until the next sign-in).
    $dpi = $null
    try {
        if (-not ('HostDpiProbe' -as [type])) {
            Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class HostDpiProbe {
    [StructLayout(LayoutKind.Sequential)] struct PT { public int X; public int Y; }
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(PT p, uint flags);
    [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr m, int type, out uint x, out uint y);
    public static uint PrimaryDpi() {
        IntPtr old = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            uint x, y;
            IntPtr m = MonitorFromPoint(new PT(), 1);
            return GetDpiForMonitor(m, 0, out x, out y) == 0 ? x : 0;
        } finally { if (old != IntPtr.Zero) SetThreadDpiAwarenessContext(old); }
    }
}
'@
        }
        $probe = [HostDpiProbe]::PrimaryDpi()
        if ($probe -gt 0) { $dpi = [int]$probe }
    } catch { }
    if (-not $dpi) { $dpi = (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -ErrorAction SilentlyContinue).AppliedDPI }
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
    $textScale = (Get-ItemProperty 'HKCU:\Software\Microsoft\Accessibility' -ErrorAction SilentlyContinue).TextScaleFactor
    $textScale = if ($textScale) { [int]$textScale } else { 100 }
    $commit = $null
    try { $commit = (& git -C $PSScriptRoot rev-parse --short=8 HEAD 2>$null) } catch { }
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
        # Windows "Text size" (Accessibility). WebView2 applies it on top of
        # the display scale; Win32, iced, Slint and GPUI apps here do not.
        text_scale_percent = $textScale
        rustc = $rustc
        source_commit = $commit
        # Local date of the run (these machines are on Pacific time).
        run_date = (Get-Date).ToString('yyyy-MM-dd')
    }
}

function Format-HostFinePrint {
    param($HostSpecs)
    if ($null -eq $HostSpecs) { return '' }
    $parts = @()
    $parts += ('{0} ({1} cores / {2} threads)' -f $HostSpecs.cpu, $HostSpecs.cores, $HostSpecs.threads)
    $ram = '{0} GB' -f [Math]::Round($HostSpecs.ram_bytes / 1GB)
    if ($HostSpecs.ram_type -and $HostSpecs.ram_mts) {
        $ram += (' {0}-{1}' -f $HostSpecs.ram_type, $HostSpecs.ram_mts)
        # One reported module is usually soldered LPDDR, where a count says nothing.
        if ($HostSpecs.ram_modules -gt 1) { $ram += (' ({0} modules)' -f $HostSpecs.ram_modules) }
    }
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
        if ($HostSpecs.text_scale_percent -and $HostSpecs.text_scale_percent -ne 100) { $disp += (', Windows text size {0}%' -f $HostSpecs.text_scale_percent) }
        $parts += $disp
    }
    if ($HostSpecs.rustc -match '^rustc\s+(\S+)') { $parts += ('Rust {0}' -f $Matches[1]) }
    if ($HostSpecs.source_commit) { $parts += ('built from commit {0}' -f $HostSpecs.source_commit) }
    $parts += ('run {0}' -f $HostSpecs.run_date)
    return ($parts -join (' {0} ' -f [char]0x00B7))
}


function Invoke-CargoBuild {
    # Runs `cargo <BuildArgs>` in the current directory and returns its output
    # lines; $LASTEXITCODE is cargo's. -ClearWorkspaceRustflags drops the
    # Common Controls manifest that .cargo/config.toml adds to every Windows
    # binary in this repo, for apps that embed their own manifest (GPUI).
    # On Windows ARM64, ring (pulled in by GPUI's HTTP client) needs clang;
    # when none is on PATH, the clang from Visual Studio's LLVM component is
    # used if it is installed.
    param([string[]]$BuildArgs, [switch]$ClearWorkspaceRustflags)
    $saved = @{}
    foreach ($name in 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'PATH') {
        $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
    }
    try {
        if ($ClearWorkspaceRustflags) {
            # RUSTFLAGS replaces target.<triple>.rustflags from config files
            # (CARGO_TARGET_*_RUSTFLAGS would be appended to them instead).
            # An empty value would delete the variable in PowerShell, so the
            # override is a no-op linker flag (link.exe already gets /NOLOGO).
            $env:RUSTFLAGS = '-Clink-arg=/NOLOGO'
            $osArch = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment' -ErrorAction SilentlyContinue).PROCESSOR_ARCHITECTURE
            if ($osArch -eq 'ARM64' -and -not (Get-Command clang -ErrorAction SilentlyContinue)) {
                $vsClang = Get-ChildItem 'C:\Program Files\Microsoft Visual Studio' -Recurse -Filter clang.exe -ErrorAction SilentlyContinue |
                    Where-Object { $_.FullName -match '\\Llvm\\ARM64\\bin\\' } | Select-Object -First 1
                if ($vsClang) { $env:PATH = $vsClang.DirectoryName + ';' + $env:PATH }
            }
        }
        else {
            # A RUSTFLAGS left in the environment would replace the workspace
            # manifest flags; Tauri then loads comctl32 v5 and dies at start
            # with "TaskDialogIndirect ... entry point not found".
            Remove-Item Env:RUSTFLAGS, Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
        }
        # Cargo writes progress to stderr; under $ErrorActionPreference =
        # 'Stop' Windows PowerShell 5.1 would turn that into a terminating
        # error, so collect it as plain text here.
        $ErrorActionPreference = 'Continue'
        return @(& cargo @BuildArgs 2>&1 | ForEach-Object { "$_" })
    } finally {
        foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process') }
    }
}


function Test-ComctlManifest {
    # True when the exe embeds a manifest that asks for Common Controls v6.
    param([string]$ExePath)
    if (-not (Test-Path $ExePath)) { return $false }
    $ExePath = (Resolve-Path $ExePath).Path
    $text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($ExePath))
    return $text.Contains("name='Microsoft.Windows.Common-Controls'") -or $text.Contains('name="Microsoft.Windows.Common-Controls"')
}
