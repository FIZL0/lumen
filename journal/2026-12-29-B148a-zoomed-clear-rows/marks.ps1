# B148a: strips over the top 96 px of every display of the Host, a labelled line every 16 px, for 40 minutes.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace B148a -Name User -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
[void][B148a.User]::SetProcessDPIAware()
$until = (Get-Date).AddMinutes(40)
$forms = @{}
while ((Get-Date) -lt $until) {
  # A Virtual display comes and goes with each Stream: look again every second.
  foreach ($screen in [System.Windows.Forms.Screen]::AllScreens) {
    $b = $screen.Bounds
    $key = "$($screen.DeviceName) $b"
    if ($forms[$key]) { continue }
    $form = New-Object System.Windows.Forms.Form
    $form.FormBorderStyle = 'None'; $form.StartPosition = 'Manual'; $form.TopMost = $true; $form.ShowInTaskbar = $false
    $form.BackColor = [System.Drawing.Color]::DarkRed
    $form.Bounds = New-Object System.Drawing.Rectangle $b.X, $b.Y, $b.Width, 96
    $form.Add_Paint({
      param($s, $e)
      $font = New-Object System.Drawing.Font 'Arial', 11, ([System.Drawing.FontStyle]::Regular), ([System.Drawing.GraphicsUnit]::Pixel)
      foreach ($i in 0..5) {
        $e.Graphics.FillRectangle([System.Drawing.Brushes]::Yellow, 0, $i * 16, $s.Width, 1)
        foreach ($x in 0..11) { $e.Graphics.DrawString("top + $($i * 16)", $font, [System.Drawing.Brushes]::White, $x * 90 + 4, $i * 16 + 2) }
      }
    })
    $form.Show()
    $forms[$key] = $form
  }
  foreach ($i in 1..20) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }
}
