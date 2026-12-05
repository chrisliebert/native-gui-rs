$ErrorActionPreference = 'Stop'

# Work from the repo root so the example binary path (and the examples' own
# relative asset paths) resolve the same way the documented invocation does
# (mirrors scripts/run_widget_examples.sh).
$RootDir = Split-Path -Parent $PSScriptRoot
Set-Location $RootDir

# Every example process this runner spawns is tracked and stopped on all exit
# paths - normal completion, a failed example, a terminating error, Ctrl+C -
# so an interrupted run cannot leave a resident example holding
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

# Honor an explicit cargo target dir the way the build does, so the launched
# path matches the binary cargo just wrote; a relative value resolves against
# the repo root (the .sh runners' contract).
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
if (-not [System.IO.Path]::IsPathRooted($TargetDir)) { $TargetDir = Join-Path $RootDir $TargetDir }

# Bound headless execution so unmonitored test runs never block indefinitely (RUNNER-004)
if ([string]::IsNullOrEmpty($env:NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS)) {
    $env:NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS = '3000'
}

$examples = @(
  'gui_widget_window'
  'gui_widget_container'
  'gui_widget_container_scroll'
  'gui_widget_label'
  'gui_widget_button'
  'gui_widget_radio_button'
  'gui_widget_slider'
  'gui_widget_spin_box'
  'gui_widget_separator'
  'gui_widget_group_box'
  'gui_widget_tabs'
  'gui_widget_image'
  'gui_widget_date_picker'
  'gui_widget_link_label'
  'gui_widget_list_view'
  'gui_widget_tree_view'
  'gui_widget_split_pane'
  'gui_widget_file_chooser_dialog'
  'gui_widget_alert_dialog'
  'gui_dialog_confirm'
  'gui_form_validation'
  'gui_multi_state_tabs'
  'gui_widget_color_dialog'
  'gui_widget_font_dialog'
  'gui_widget_text_input'
  'gui_widget_text_area'
  'gui_widget_vulkan_canvas'
  'gui_widget_checkbox'
  'gui_widget_combo_box'
  'gui_widget_multi_select'
  'gui_spin_control'
  'gui_widget_progress_bar'
  'gui_widget_rich_text'
  'gui_widget_canvas'
  'gui_widget_property_grid'
  'gui_widget_styled_text'
  'gui_widget_data_list'
  'gui_widget_data_grid'
  'gui_widget_background_colors'
  'gui_widget_theme'
  'gui_multi_select_dropdown'
  'gui_calculator'
  'gui_text_editor'
  'gui_controls_lab'
  'gui_preferences'
  'gui_wizard'
  'gui_calendar_planner'
  'gui_csv_editor'
  'gui_background_tasks'
  'gui_process_monitor'
  'gui_taborder'
  'gui_keyboard'
  'gui_access'
  'gui_artprov'
  'gui_photo_gallery'
  'gui_example_browser'
  'gui_drawing_board'
)

# The walkthrough runs inside a try/finally so every tracked example
# process is stopped on all exit paths; each example is launched as its own
# process (the binary is built first and started directly, instead of through
# `cargo run`) so teardown stops exactly the process this runner spawned.
try {
  foreach ($example in $examples) {
    Write-Host "Building: cargo build --features windows-backend --example $example"
    cargo build --features windows-backend --example $example
    if ($LASTEXITCODE -ne 0) {
      Write-Host "  [FAIL] Build failed for $example" -ForegroundColor Red
      continue
    }

    $exePath = Join-Path $TargetDir "debug\examples\$example.exe"
    if (-not (Test-Path $exePath)) {
      Write-Host "  [FAIL] Binary not found at $exePath" -ForegroundColor Red
      continue
    }

    Write-Host "Running: $exePath"
    $proc = $null
    try {
      $proc = Start-Process -FilePath $exePath -PassThru
    }
    catch {
      Write-Host "  [FAIL] Could not launch $exePath : $($_.Exception.Message)" -ForegroundColor Red
      continue
    }
    $script:LaunchedExamples.Add($proc)

    # Block until the example's window is closed. Wait-Process stays
    # interruptible by Ctrl+C (unlike a .NET WaitForExit), so the script-level
    # finally always gets a chance to stop a resident example.
    Wait-Process -Id $proc.Id -ErrorAction SilentlyContinue
    [void]$script:LaunchedExamples.Remove($proc)
  }

  Write-Host 'All Windows widget examples completed.'
}
finally {
  # Nothing this runner spawned may survive it.
  Stop-LaunchedExamples
}
