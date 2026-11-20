<#
.SYNOPSIS
  Checks that an app depending on native-gui from OUTSIDE this repository
  gets Common Controls v6 (themed controls) without a manifest of its own
  (B-1578).

.DESCRIPTION
  Builds scripts/downstream_comctl6/main.rs as a standalone crate in a temp
  directory, so none of this repo's .cargo/config.toml rustflags or
  build-script manifests apply, then runs it. The app reports which comctl32
  each control's window class comes from and exits non-zero if any control
  is on the classic 5.82 DLL.

  -Target builds for another triple (for example aarch64-pc-windows-msvc or
  x86_64-pc-windows-gnu). Cross builds are compile/link checks only unless
  -Run is also given and the host can execute the binary.

.EXAMPLE
  pwsh scripts/check_downstream_comctl6.ps1
  pwsh scripts/check_downstream_comctl6.ps1 -Target x86_64-pc-windows-gnu -Run
  pwsh scripts/check_downstream_comctl6.ps1 -Target aarch64-pc-windows-msvc -NoRun
#>
param(
    [string]$Target = "",
    [string]$Toolchain = "",
    [switch]$Run,
    [switch]$NoRun,
    [int]$LingerMs = 600
)

$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$work = Join-Path ([IO.Path]::GetTempPath()) "native-gui-downstream-comctl6"
New-Item -ItemType Directory -Force (Join-Path $work "src") | Out-Null
Copy-Item (Join-Path $PSScriptRoot "downstream_comctl6/main.rs") (Join-Path $work "src/main.rs") -Force
$facade = (Join-Path $repo "crates/native-gui").Replace("\", "/")
@"
[package]
name = "native-gui-downstream-comctl6"
version = "0.0.0"
edition = "2021"
publish = false

# Its own workspace: this crate must not join (or inherit config from) the
# native-gui workspace.
[workspace]

[dependencies]
native-gui = { path = "$facade", features = ["windows-backend"] }
"@ | Set-Content (Join-Path $work "Cargo.toml")

$cargoArgs = @()
if ($Toolchain) { $cargoArgs += "+$Toolchain" }
$cargoArgs += @("build", "--release", "--manifest-path", (Join-Path $work "Cargo.toml"))
if ($Target) { $cargoArgs += @("--target", $Target) }

Push-Location $work
try {
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
}

$exeDir = if ($Target) { Join-Path $work "target/$Target/release" } else { Join-Path $work "target/release" }
$exe = Join-Path $exeDir "native-gui-downstream-comctl6.exe"
Write-Host "built $exe"

$shouldRun = -not $NoRun -and ($Run -or -not $Target)
if (-not $shouldRun) { exit 0 }

$env:NRG_DOWNSTREAM_AUTOCLOSE_MS = "$LingerMs"
& $exe
$code = $LASTEXITCODE
Remove-Item Env:\NRG_DOWNSTREAM_AUTOCLOSE_MS
if ($code -ne 0) { throw "downstream app is not on Common Controls v6 (exit $code)" }
