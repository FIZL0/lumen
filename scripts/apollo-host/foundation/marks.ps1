# Fills each display of the Foundation test host's VM with a colour and its name, so a Stream's picture says which
# display it shows: 1 blue, 2 orange, 3 green. Runs at every logon (install.ps1 registers it), and foundation.sh up
# starts it again when it brought a new version.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$colours = @{ '1' = 'RoyalBlue'; '2' = 'DarkOrange'; '3' = 'SeaGreen' }
# One display for each of the VM's GPUs.
$wanted = @(Get-CimInstance Win32_VideoController).Count
$forms = @{}
$script:ticks = 0
function Update-Marks {
  $screens = [System.Windows.Forms.Screen]::AllScreens
  # Windows can start with only some displays on: ask for all, every 10 s until they are.
  if ($screens.Count -lt $wanted -and $script:ticks % 10 -eq 0) { DisplaySwitch.exe /extend }
  $script:ticks++
  foreach ($s in $screens) {
    $name = $s.DeviceName
    $number = $name -replace '\D', ''
    if (-not $forms[$name]) {
      $f = New-Object System.Windows.Forms.Form
      $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.ShowInTaskbar = $false
      $l = New-Object System.Windows.Forms.Label
      $l.Dock = 'Fill'; $l.TextAlign = 'MiddleCenter'; $l.ForeColor = 'White'
      $l.Font = New-Object System.Drawing.Font('Segoe UI', 60)
      $l.Text = 'DISPLAY ' + $number
      $f.Controls.Add($l)
      $forms[$name] = $f
      $f.Show()
    }
    $f = $forms[$name]
    $f.BackColor = if ($colours[$number]) { $colours[$number] } else { 'Gray' }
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
