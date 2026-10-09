#Requires -Version 5.1
<#
.SYNOPSIS
    Reports (and optionally stops) processes that hold executables under this
    checkout's target/ directory - the B-481 "stale example blocks the relink"
    class.

.DESCRIPTION
    A link step fails with

        LNK1104: cannot open file 'target\debug\examples\<name>.exe'

    while a previously spawned example window, capture run, or editor-spawned
    server process still holds that file. The unit/integration/doc suites and
    `cargo check --examples` pass without a link, so this failure mode looks
    like "tests are broken" when the fix is operational.

    This script:

      1. resolves the repository root (default: the parent of this scripts/
         folder);
      2. enumerates running processes whose executable lives under
         <root>/target;
      3. classifies them (example binary, native-gui-mcp editor server, other target
         binary) and prints the manual recovery commands;
      4. exits 1 while any blocker remains, 0 when the target tree is clear, so
         lane wrappers and CI steps can gate on it.

    Nothing is stopped unless -Kill is passed, and -Kill deliberately spares
    editor-server processes (an editor session's MCP connection runs through
    `native-gui-mcp`) unless -IncludeEditorServers is also given.

.PARAMETER RepoRoot
    Repository root whose target/ directory should be checked. Defaults to the
    parent of the folder containing this script.

.PARAMETER Kill
    Stop every reported process except spared editor servers.

.PARAMETER IncludeEditorServers
    Allow -Kill to stop editor-server processes (native-gui-mcp) as well.

.PARAMETER Json
    Emit a JSON report instead of the text table (the exit code is unchanged).

.EXAMPLE
    powershell -NoProfile -File scripts\check_stale_target_processes.ps1

.EXAMPLE
    powershell -NoProfile -File scripts\check_stale_target_processes.ps1 -Kill

.NOTES
    B-481 (TOOL-002). Windows-only by nature (the LNK1104 lock class); lanes on
    WSL/Linux hit the same hazard as "Text file busy" and use
    `pkill -f 'target/debug/examples'` or `fuser -k` instead.
#>
[CmdletBinding()]
param(
    [string] $RepoRoot,
    [switch] $Kill,
    [switch] $IncludeEditorServers,
    [switch] $Json
)

$ErrorActionPreference = 'Stop'

if (-not $RepoRoot) {
    $RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
} else {
    $RepoRoot = (Resolve-Path -LiteralPath $RepoRoot).Path
}

$targetRoot = Join-Path $RepoRoot 'target'
if (-not (Test-Path -LiteralPath $targetRoot)) {
    if ($Json) {
        Write-Output '{"checked": false, "reason": "target/ does not exist", "blockers": []}'
    } else {
        Write-Output "No target/ directory under $RepoRoot - nothing to check."
    }
    exit 0
}

function Get-ProcessPath {
    param([System.Diagnostics.Process] $Process)
    try {
        return $Process.Path
    } catch {
        return $null
    }
}

function Get-ProcessStartText {
    param([System.Diagnostics.Process] $Process)
    try {
        return $Process.StartTime.ToString('yyyy-MM-dd HH:mm:ss')
    } catch {
        return 'unknown'
    }
}

$blockers = New-Object System.Collections.Generic.List[object]
foreach ($process in (Get-Process -ErrorAction SilentlyContinue)) {
    $path = Get-ProcessPath -Process $process
    if (-not $path) { continue }
    if (-not $path.StartsWith($targetRoot, [System.StringComparison]::OrdinalIgnoreCase)) { continue }
    if ($process.Id -eq $PID) { continue }

    if ($path -match '[\\/]examples[\\/]') {
        $class = 'example'
    } elseif ($process.ProcessName -like 'native-gui-mcp*') {
        $class = 'editor-server'
    } else {
        $class = 'target-binary'
    }
    $blockers.Add([pscustomobject]@{
        pid     = $process.Id
        name    = $process.ProcessName
        class   = $class
        path    = $path
        started = Get-ProcessStartText -Process $process
    })
}

$killable = @($blockers | Where-Object {
    $_.class -ne 'editor-server' -or $IncludeEditorServers
})

if ($Kill) {
    foreach ($blocker in $killable) {
        try {
            Stop-Process -Id $blocker.pid -Force -ErrorAction Stop
            $blocker | Add-Member -NotePropertyName stopped -NotePropertyValue $true
        } catch {
            $blocker | Add-Member -NotePropertyName stopped -NotePropertyValue $false
        }
    }
}

$remaining = @($blockers | Where-Object {
    $stopped = $_.PSObject.Properties['stopped']
    return ($null -eq $stopped) -or (-not $stopped.Value)
})

if ($Json) {
    $rows = @()
    foreach ($blocker in $blockers) {
        $stoppedProperty = $blocker.PSObject.Properties['stopped']
        $stoppedValue = $false
        if ($stoppedProperty -and $stoppedProperty.Value) {
            $stoppedValue = $true
        }
        $rows += [pscustomobject]@{
            pid     = [int]$blocker.pid
            name    = [string]$blocker.name
            class   = [string]$blocker.class
            path    = [string]$blocker.path
            started = [string]$blocker.started
            stopped = $stoppedValue
        }
    }
    $report = [pscustomobject]@{
        checked   = $true
        repo      = [string]$RepoRoot
        kill      = [bool]$Kill
        blockers  = $rows
        remaining = [int]$remaining.Count
    }
    Write-Output ($report | ConvertTo-Json -Depth 4)
    if ($remaining.Count -gt 0) { exit 1 } else { exit 0 }
}

if ($blockers.Count -eq 0) {
    Write-Output "OK: no process holds an executable under $targetRoot"
    exit 0
}

Write-Output "Processes holding executables under $targetRoot (B-481 / LNK1104 class):"
foreach ($blocker in $blockers) {
    $stopped = $blocker.PSObject.Properties['stopped']
    $state = if ($stopped -and $stopped.Value) { 'stopped' } elseif ($stopped) { 'stop-failed' } else { 'running' }
    Write-Output ("  [{0}] pid {1,-6} {2,-14} started {3}  {4}" -f $state, $blocker.pid, $blocker.class, $blocker.started, $blocker.path)
}

if ($remaining.Count -gt 0) {
    $remainingExamples = @($remaining | Where-Object { $_.class -ne 'editor-server' })
    $remainingServers = @($remaining | Where-Object { $_.class -eq 'editor-server' })
    Write-Output ''
    Write-Output 'Recovery:'
    foreach ($blocker in $remainingExamples) {
        Write-Output ("  Stop-Process -Id {0} -Force   # {1}" -f $blocker.pid, $blocker.name)
    }
    foreach ($blocker in $remainingServers) {
        Write-Output ("  editor session since {0} holds pid {1} ({2}); close the session, or check with -IncludeEditorServers -Kill" -f $blocker.started, $blocker.pid, $blocker.name)
    }
    Write-Output ''
    Write-Output 'Then re-run the blocked link step (`cargo test`, `cargo run --example ...`).'
    exit 1
}

Write-Output 'All blockers stopped; re-run the blocked link step.'
exit 0
