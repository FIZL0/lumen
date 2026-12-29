# Fills each display of the Foundation test host's VM with a colour and its name, so a Stream's picture says which
# display it shows: the primary one blue, the other orange. Runs at every logon (install.ps1 registers it).
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$forms = @{}
$script:ticks = 0
function Update-Marks {
  $screens = [System.Windows.Forms.Screen]::AllScreens
  # Windows can start with only one display on: ask for both, every 10 s until they are.
  if ($screens.Count -lt 2 -and $script:ticks % 10 -eq 0) { DisplaySwitch.exe /extend }
  $script:ticks++
  foreach ($s in $screens) {
    $name = $s.DeviceName
    if (-not $forms[$name]) {
      $f = New-Object System.Windows.Forms.Form
      $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.ShowInTaskbar = $false
      $l = New-Object System.Windows.Forms.Label
      $l.Dock = 'Fill'; $l.TextAlign = 'MiddleCenter'; $l.ForeColor = 'White'
      $l.Font = New-Object System.Drawing.Font('Segoe UI', 60)
      $l.Text = 'DISPLAY ' + ($name -replace '\D', '')
      $f.Controls.Add($l)
      $forms[$name] = $f
      $f.Show()
    }
    $f = $forms[$name]
    $f.BackColor = if ($s.Primary) { 'RoyalBlue' } else { 'DarkOrange' }
    # A Stream can change a display's size or place: follow it.
    if ($f.Bounds -ne $s.Bounds) { $f.Bounds = $s.Bounds }
    $f.Refresh()
  }
}
Update-Marks
$t = New-Object System.Windows.Forms.Timer
$t.Interval = 1000
$t.Add_Tick({ Update-Marks })
$t.Start()
[System.Windows.Forms.Application]::Run()
