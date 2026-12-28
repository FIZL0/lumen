# Opens lumen again and again on a real Windows, with nobody at it, and checks that each window opens as the last one
# was left (F84, T172). For the CI workflow's "Window remembered" job
# (gh workflow run ci.yml -f window_remembered_only=true); scripts/window-remembered-check.sh is the same for macOS.
#
# Usage: pwsh scripts/window-remembered-check.ps1 LUMEN_EXE OUT_DIR
#
# Each run is closed as the window's X closes it. Exit status 1 when any check fails. Pictures and each run's
# window.toml are in OUT_DIR. It replaces lumen's settings, so only CI may run it.
param([string]$Lumen, [string]$Out)
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "window-remembered-check: only for CI: it uses lumen's own settings folder" }
$Lumen = (Resolve-Path $Lumen).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$config = "$env:APPDATA\lumen\config"

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Win {
    delegate bool EnumProc(IntPtr hwnd, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint how);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint how, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    struct Rect { public int L, T, R, B; }

    // A process's window with a title: winit also has a small helper window without one.
    public static IntPtr Titled(int pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            var t = new StringBuilder(256); GetWindowText(h, t, 256);
            if (p != pid || !IsWindowVisible(h) || t.Length == 0) return true;
            found = h; return false;
        }, IntPtr.Zero);
        return found;
    }
    // The size inside the frame, as lumen counts it.
    public static string Size(IntPtr h) { Rect r; GetClientRect(h, out r); return r.R + "x" + r.B; }
    public static void Resize(IntPtr h, int w, int hh) {
        Rect i, o; GetClientRect(h, out i); GetWindowRect(h, out o);
        SetWindowPos(h, IntPtr.Zero, 20, 20, w + (o.R - o.L) - i.R, hh + (o.B - o.T) - i.B, 0x14);
    }
    // Presses Ctrl+Alt+Shift+X, lumen's fullscreen Key combo; false when the window did not get the focus.
    public static bool Combo(IntPtr h) {
        SetForegroundWindow(h); Thread.Sleep(500);
        if (GetForegroundWindow() != h) return false;
        byte[] keys = { 0x11, 0x12, 0x10, 0x58 }, scans = { 0x1D, 0x38, 0x2A, 0x2D };
        for (int i = 0; i < 4; i++) { keybd_event(keys[i], scans[i], 0, UIntPtr.Zero); Thread.Sleep(50); }
        for (int i = 3; i >= 0; i--) { keybd_event(keys[i], scans[i], 2, UIntPtr.Zero); Thread.Sleep(50); }
        return true;
    }
}
'@
[Win]::SetProcessDPIAware() | Out-Null
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$screen = "$($bounds.Width)x$($bounds.Height)"
Write-Host "the screen is $screen"

$script:bad = 0
$script:n = 0
function Check([string]$what, [bool]$ok, $why = "") {
  if ($ok) { Write-Host "ok      $what" } else { Write-Host "FAILED  $what  $why"; $script:bad++ }
}
function Now { "$([Win]::Size($script:hwnd))$(if ([Win]::IsZoomed($script:hwnd)) { ' maximized' })" }
# Checks what the window is, once it has had time to settle.
function Is([string]$what, [string]$want) {
  Start-Sleep -Seconds 2
  $now = Now
  Check "$what ($want)" ($now -eq $want) "it is $now"
}
function Open-Lumen {
  $script:n++
  Write-Host "== run $script:n"
  $script:p = Start-Process $Lumen -PassThru
  $null = $script:p.Handle # keep the handle, so ExitCode is readable after it exits
  $script:hwnd = [IntPtr]::Zero
  foreach ($i in 1..300) {
    $script:hwnd = [Win]::Titled($script:p.Id)
    if ($script:hwnd -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 50
  }
  if ($script:hwnd -eq [IntPtr]::Zero) { throw "lumen opened no window" }
  Start-Sleep -Seconds 4
  $bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $bmp.Save("$Out\run-$script:n-opened.png")
  $g.Dispose(); $bmp.Dispose()
}
function Close-Lumen {
  [Win]::PostMessage($script:hwnd, 0x112, [IntPtr]0xF060, [IntPtr]::Zero) | Out-Null # WM_SYSCOMMAND, SC_CLOSE: the X
  $gone = $script:p.WaitForExit(15000)
  Check "it closed by itself" ($gone -and $script:p.ExitCode -eq 0) "exit code $(if ($gone) { $script:p.ExitCode } else { 'none: still open' })"
  if (-not $gone) { $script:p.Kill(); $script:p.WaitForExit() }
  Copy-Item "$config\window.toml" "$Out\run-$script:n-window.toml" -ErrorAction SilentlyContinue
  Get-Content "$config\window.toml" -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "        $_" }
}

New-Item -ItemType Directory -Force $config | Out-Null
Remove-Item "$config\window.toml" -ErrorAction SilentlyContinue
Set-Content "$config\lumen.toml" "[settings]`ndiscover_lan = false`ndiscover_tailscale = false"

Open-Lumen
Write-Host "        with nothing remembered it opens at $(Now)"
Check "control: it does not open at 820x560 by itself" ((Now) -ne "820x560")
[Win]::Resize($hwnd, 820, 560)
Is "resized" "820x560"
Close-Lumen

Open-Lumen
Is "it opens at the size it was left" "820x560"
Check "the fullscreen Key combo was pressed" ([Win]::Combo($hwnd))
Is "it is fullscreen" $screen
Close-Lumen

Open-Lumen
Is "it opens fullscreen, as it was left" $screen
Check "the fullscreen Key combo was pressed" ([Win]::Combo($hwnd))
Is "out of fullscreen it has its size from before" "820x560"
Close-Lumen

Open-Lumen
Is "it opens in a window again" "820x560"
[Win]::ShowWindow($hwnd, 3) | Out-Null # SW_MAXIMIZE
Start-Sleep -Seconds 2
$max = Now
Check "it is maximized" ($max -match "maximized") "it is $max"
Close-Lumen

Open-Lumen
Is "it opens maximized, as it was left" $max
[Win]::ShowWindow($hwnd, 9) | Out-Null # SW_RESTORE
Is "restored it has its size from before" "820x560"
Close-Lumen

if ($script:bad) { Write-Host "$script:bad failed"; exit 1 }
Write-Host "all passed"
