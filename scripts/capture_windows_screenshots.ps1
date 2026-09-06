$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

$examples = @(
  'gui_widget_window',
  'gui_widget_container',
  'gui_widget_container_scroll',
  'gui_widget_label',
  'gui_widget_button',
  'gui_widget_radio_button',
  'gui_widget_slider',
  'gui_widget_spin_box',
  'gui_widget_separator',
  'gui_widget_group_box',
  'gui_widget_tabs',
  'gui_widget_image',
  'gui_widget_date_picker',
  'gui_widget_link_label',
  'gui_widget_list_view',
  'gui_widget_tree_view',
  'gui_widget_split_pane',
  'gui_widget_text_input',
  'gui_widget_text_area',
  'gui_widget_checkbox',
  'gui_widget_combo_box',
  'gui_spin_control',
  'gui_widget_progress_bar',
  'gui_widget_data_list',
  'gui_widget_data_grid',
  'gui_multi_widget'
)

$OutDir = "docs\screenshots\windows"
if (!(Test-Path $OutDir)) { New-Item -ItemType Directory -Force -Path $OutDir | Out-Null }

foreach ($example in $examples) {
    Write-Host "Building $example..."
    $process = Start-Process -FilePath "cargo" -ArgumentList "build --features windows-backend --example $example" -Wait -NoNewWindow -PassThru
    if ($process.ExitCode -ne 0) { Write-Host "Failed to build $example"; continue }

    Write-Host "Running $example..."
    $exe = "target\debug\examples\$example.exe"
    $p = Start-Process $exe -PassThru
    Start-Sleep -Seconds 2

    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $bounds.width, $bounds.height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.size)
    $filepath = Join-Path (Get-Location).Path $OutDir "$example.png"
    $bmp.Save($filepath, [System.Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose()
    $bmp.Dispose()

    Write-Host "Saved $example.png"
    Stop-Process -Id $p.Id -Force
}
Write-Host "Done capturing screenshots!"

