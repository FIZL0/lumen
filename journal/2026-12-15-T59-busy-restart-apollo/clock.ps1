# T59: a big ticking clock on the Apollo test host's screen, so a live picture can be told from a frozen one.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$form = New-Object Windows.Forms.Form
$form.Text = 'lumen T59 clock'
$form.Size = New-Object Drawing.Size(700, 260)
$form.StartPosition = 'CenterScreen'
$form.TopMost = $true
$label = New-Object Windows.Forms.Label
$label.Dock = 'Fill'
$label.TextAlign = 'MiddleCenter'
$label.Font = New-Object Drawing.Font('Consolas', 72)
$form.Controls.Add($label)
$timer = New-Object Windows.Forms.Timer
$timer.Interval = 100
# Apollo streams its Virtual display, which is not the primary one and is made anew for each Stream: stay on it.
$timer.Add_Tick({
  $label.Text = (Get-Date).ToUniversalTime().ToString('HH:mm:ss')
  $screens = [Windows.Forms.Screen]::AllScreens
  $screen = $screens | Where-Object { -not $_.Primary } | Select-Object -First 1
  if (-not $screen) { $screen = $screens[0] }
  $at = New-Object Drawing.Point(($screen.Bounds.X + 300), ($screen.Bounds.Y + 300))
  if ($form.Location -ne $at) { $form.Location = $at }
})
$timer.Start()
[Windows.Forms.Application]::Run($form)
