# T58: a window on the Apollo test host's streamed display that shows what the Host really got: the text typed into
# it, touch or mouse, and the screens Windows has. It writes all of it to C:\lumen-t58\state.json twice a second.
# Runs in the console session (a scheduled task with /IT); apollo.sh starts and stops it.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @'
using System; using System.Runtime.InteropServices; using System.Windows.Forms;
public class Pad : Panel {
  [DllImport("user32.dll")] static extern bool GetPointerType(uint id, out int type);
  public int Touch, Mouse, Pen;
  protected override void WndProc(ref Message m) {
    if (m.Msg == 0x0246) { int t; if (GetPointerType((uint)(m.WParam.ToInt64() & 0xffff), out t)) { if (t == 2) Touch++; else if (t == 3) Pen++; } }
    if (m.Msg == 0x0201) Mouse++;
    base.WndProc(ref m);
  }
}
'@
$dir = 'C:\lumen-t58'
$form = New-Object Windows.Forms.Form
$form.Text = 'lumen T58 probe'
$form.TopMost = $true
$form.FormBorderStyle = 'None'
$form.StartPosition = 'Manual'
$form.Size = New-Object Drawing.Size(560, 460)
$label = New-Object Windows.Forms.Label
$label.SetBounds(0, 0, 560, 90)
$label.Font = New-Object Drawing.Font('Consolas', 40)
$box = New-Object Windows.Forms.TextBox
$box.Multiline = $true; $box.AcceptsReturn = $true; $box.AcceptsTab = $true; $box.MaxLength = 0
$box.SetBounds(0, 90, 560, 220)
$box.Font = New-Object Drawing.Font('Consolas', 14)
$pad = New-Object Pad
$pad.SetBounds(0, 310, 560, 150)
$pad.BackColor = [Drawing.Color]::SteelBlue
$form.Controls.AddRange(@($label, $box, $pad))
$n = 0
$timer = New-Object Windows.Forms.Timer
$timer.Interval = 250
$timer.Add_Tick({
  $script:n++
  $label.Text = (Get-Date).ToUniversalTime().ToString('HH:mm:ss')
  $screens = [Windows.Forms.Screen]::AllScreens
  # Apollo streams its Virtual display, which is not the primary one and is made anew for each Stream: stay on it.
  $screen = $screens | Where-Object { -not $_.Primary } | Select-Object -First 1
  if (-not $screen) { $screen = $screens[0] }
  $at = New-Object Drawing.Point(($screen.Bounds.X + 40), ($screen.Bounds.Y + 120))
  if ($form.Location -ne $at) { $form.Location = $at }
  if (Test-Path "$dir\clear") { $box.Text = ''; Remove-Item "$dir\clear" }
  if (Test-Path "$dir\setclip") {
    [Windows.Forms.Clipboard]::SetText([IO.File]::ReadAllText("$dir\setclip", [Text.Encoding]::UTF8)); Remove-Item "$dir\setclip"
  }
  if ($script:n % 2) { return }
  $clip = ''
  try { $clip = [Windows.Forms.Clipboard]::GetText() } catch { $clip = "error: $_" }
  $state = [ordered]@{
    utc = $label.Text; text = $box.Text; clipboard = $clip; touch = $pad.Touch; pen = $pad.Pen; mouse = $pad.Mouse
    screens = @($screens | ForEach-Object { "$($_.DeviceName) $($_.Bounds.Width)x$($_.Bounds.Height) primary=$($_.Primary)" })
  }
  [IO.File]::WriteAllText("$dir\state.tmp", ($state | ConvertTo-Json), (New-Object Text.UTF8Encoding $false))
  Move-Item -Force "$dir\state.tmp" "$dir\state.json"
})
$form.Add_Shown({ $form.Activate(); $box.Focus() })
$timer.Start()
[Windows.Forms.Application]::Run($form)
