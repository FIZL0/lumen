# Checks a release lumen.exe on a real Windows, with nobody at it: the part of docs/checks.md's "Windows computer"
# group that needs no graphics card and no real keyboard (T162). For the CI workflow's "Windows check" job
# (gh workflow run ci.yml -f windows_check_only=true).
#
# Usage: pwsh scripts/windows-check.ps1 LUMEN_EXE HOST_TEST_EXE OUT_DIR
#   HOST_TEST_EXE   the built test crates/lumen-app/tests/windows_check_host.rs, which plays the Host
#
#   1. Opens lumen.exe as a double-click does (ShellExecute), and watches every window that shows for 12 s: all must
#      be lumen's. A stand-in tailscale.exe, a console program, is on PATH, so lumen's search for Hosts starts one.
#      Control: a console program opened the same way must be seen by the watcher.
#   2. The icons of lumen.exe and of its window look like assets/icon/lumen-256.png.
#   3. While lumen looks for a Host that does not answer, its window moves (the spinner); with Animation effects off
#      nothing in it does.
#   4. A Stream from the Fake Host: asks for the screen's own rate, and while it shows, Windows lists lumen.exe as
#      keeping the display on (powercfg /requests), and no longer once its window is minimized. No screen timeout is
#      waited for.
#   5. lumen.exe --help prints in a cmd window and in a PowerShell window, read back from the console itself.
#
# Exit status 1 when any fails. Pictures and logs are in OUT_DIR. It replaces lumen's settings, so only CI may run it.
param([string]$Lumen, [string]$HostTest, [string]$Out)
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "windows-check: only for CI: it uses lumen's own settings folder" }
$Lumen = (Resolve-Path $Lumen).Path
$HostTest = (Resolve-Path $HostTest).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Win {
    delegate bool EnumProc(IntPtr hwnd, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW", SetLastError = true)]
    public static extern bool SetParameter(uint action, uint p, IntPtr value, uint how);
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")]
    public static extern bool GetParameter(uint action, uint p, out int value, uint how);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
    public struct Rect { public int L, T, R, B; }

    public class Seen { public IntPtr Hwnd; public uint Pid; public string Class, Title; }
    static List<Seen> Visible() {
        var all = new List<Seen>();
        EnumWindows((h, l) => {
            if (!IsWindowVisible(h)) return true;
            uint pid; GetWindowThreadProcessId(h, out pid);
            var c = new StringBuilder(256); GetClassName(h, c, 256);
            var t = new StringBuilder(256); GetWindowText(h, t, 256);
            all.Add(new Seen { Hwnd = h, Pid = pid, Class = c.ToString(), Title = t.ToString() });
            return true;
        }, IntPtr.Zero);
        return all;
    }

    // A process's window with a title: winit also has a small helper window without one, which .NET's MainWindowHandle
    // may give instead.
    public static IntPtr Titled(int pid) {
        foreach (var w in Visible()) if (w.Pid == pid && w.Title != "") return w.Hwnd;
        return IntPtr.Zero;
    }

    // The windows that show between Watch and Watched, however short.
    static Thread watcher; static volatile bool stop; static Dictionary<IntPtr, Seen> fresh;
    public static void Watch() {
        var before = new HashSet<IntPtr>();
        foreach (var w in Visible()) before.Add(w.Hwnd);
        fresh = new Dictionary<IntPtr, Seen>(); stop = false;
        watcher = new Thread(() => {
            while (!stop) {
                foreach (var w in Visible()) if (!before.Contains(w.Hwnd)) fresh[w.Hwnd] = w;
                Thread.Sleep(5);
            }
        });
        watcher.Start();
    }
    public static Seen[] Watched() {
        stop = true; watcher.Join();
        var a = new Seen[fresh.Count]; fresh.Values.CopyTo(a, 0); return a;
    }

    // The console of another process: type a line into it, and read its whole screen.
    [DllImport("kernel32.dll")] static extern bool FreeConsole();
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool AttachConsole(uint pid);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateFileW(string n, uint access, uint share, IntPtr sec, uint how, uint flags, IntPtr t);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [StructLayout(LayoutKind.Sequential)] struct Info { public short W, H, X, Y; public ushort A; public short L, T, R, B, MW, MH; }
    [DllImport("kernel32.dll")] static extern bool GetConsoleScreenBufferInfo(IntPtr h, out Info i);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    static extern bool ReadConsoleOutputCharacterW(IntPtr h, StringBuilder s, uint n, int at, out uint read);
    [StructLayout(LayoutKind.Explicit, CharSet = CharSet.Unicode)] struct Key {
        [FieldOffset(0)] public ushort Type; [FieldOffset(4)] public int Down; [FieldOffset(8)] public ushort Repeat;
        [FieldOffset(10)] public ushort Code; [FieldOffset(12)] public ushort Scan; [FieldOffset(14)] public char Char;
        [FieldOffset(16)] public uint State;
    }
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool WriteConsoleInputW(IntPtr h, Key[] k, uint n, out uint done);
    static IntPtr Open(string name) { return CreateFileW(name, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero); }
    static void In(uint pid, Action f) {
        FreeConsole();
        if (!AttachConsole(pid)) throw new Exception("AttachConsole: " + Marshal.GetLastWin32Error());
        try { f(); } finally { FreeConsole(); }
    }
    public static void Type(uint pid, string line) {
        In(pid, () => {
            var keys = new List<Key>();
            foreach (var c in line + "\r")
                foreach (var down in new[] { 1, 0 })
                    keys.Add(new Key { Type = 1, Down = down, Repeat = 1, Code = (ushort)(c == '\r' ? 13 : 0), Char = c });
            var h = Open("CONIN$"); uint n;
            bool ok = WriteConsoleInputW(h, keys.ToArray(), (uint)keys.Count, out n); CloseHandle(h);
            if (!ok) throw new Exception("WriteConsoleInput failed");
        });
    }
    public static string Read(uint pid) {
        var all = new StringBuilder();
        In(pid, () => {
            var h = Open("CONOUT$"); Info i; GetConsoleScreenBufferInfo(h, out i);
            for (int y = 0; y <= i.Y; y++) {
                var s = new StringBuilder(i.W + 1); uint n;
                ReadConsoleOutputCharacterW(h, s, (uint)i.W, y << 16, out n);
                all.AppendLine(s.ToString().TrimEnd());
            }
            CloseHandle(h);
        });
        return all.ToString();
    }

    // The main screen's refresh rate (DEVMODEW: size at byte 68, rate at byte 184).
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d, int m, byte[] mode);
    public static int ScreenRate() {
        var m = new byte[220]; m[68] = 220;
        return EnumDisplaySettingsW(null, -1, m) ? BitConverter.ToInt32(m, 184) : 0;
    }
}
'@
[Win]::SetProcessDPIAware() | Out-Null

$script:bad = 0
function Check([string]$what, [bool]$ok, $why = "") {
  if ($ok) { Write-Host "ok      $what" } else { Write-Host "FAILED  $what  $why"; $script:bad++ }
}
function Picture([IntPtr]$hwnd, [string]$file) {
  $r = New-Object Win+Rect
  [Win]::GetWindowRect($hwnd, [ref]$r) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
  $g.Dispose()
  if ($file) { $bmp.Save($file) }
  $bmp
}
# How many of every 2nd pixel differ between two pictures.
function Differ($a, $b) {
  $n = 0
  for ($y = 0; $y -lt $a.Height; $y += 2) { for ($x = 0; $x -lt $a.Width; $x += 2) {
    if ($a.GetPixel($x, $y).ToArgb() -ne $b.GetPixel($x, $y).ToArgb()) { $n++ }
  } }
  $n
}
# How far a picture is from lumen's icon at its size, both on white: the mean difference of a colour, 0 to 255.
function From-Icon($bmp) {
  $w = $bmp.Width; $h = $bmp.Height
  $flat = foreach ($source in $bmp, [System.Drawing.Image]::FromFile("$PSScriptRoot\..\assets\icon\lumen-256.png")) {
    $f = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($f)
    $g.Clear([System.Drawing.Color]::White)
    $g.InterpolationMode = "HighQualityBicubic"
    $g.DrawImage($source, 0, 0, $w, $h)
    $g.Dispose()
    $f
  }
  $sum = 0
  for ($y = 0; $y -lt $h; $y++) { for ($x = 0; $x -lt $w; $x++) {
    $a = $flat[0].GetPixel($x, $y); $b = $flat[1].GetPixel($x, $y)
    $sum += [Math]::Abs($a.R - $b.R) + [Math]::Abs($a.G - $b.G) + [Math]::Abs($a.B - $b.B)
  } }
  $sum / ($w * $h * 3)
}
function Check-Icon([string]$what, $bmp, [string]$file) {
  $bmp.Save($file)
  $far = From-Icon $bmp
  Check "$what is lumen's icon" ($far -lt 20) "mean difference $far"
}
function Wait-Window($p) {
  foreach ($i in 1..300) { $h = [Win]::Titled($p.Id); if ($h -ne [IntPtr]::Zero) { return $h }; Start-Sleep -Milliseconds 50 }
  throw "lumen opened no window"
}
function End-Lumen($p) { if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() } }

# The Host, and lumen's settings with it as a paired Host.
$env:LUMEN_CHECK_DIR = "$Out\host"
New-Item -ItemType Directory -Force $env:LUMEN_CHECK_DIR | Out-Null
$fake = Start-Process $HostTest -ArgumentList "--ignored", "--nocapture" -PassThru -NoNewWindow `
  -RedirectStandardOutput "$Out\host.log" -RedirectStandardError "$Out\host-err.log"
$null = $fake.Handle
foreach ($i in 1..100) { if ((Test-Path "$Out\host\ready") -or $fake.HasExited) { break }; Start-Sleep -Milliseconds 200 }
if (-not (Test-Path "$Out\host\ready")) { Get-Content "$Out\host*.log"; throw "the Fake Host did not start" }

# The stand-in tailscale.exe takes 2.5 s and says when it ran.
New-Item -ItemType Directory -Force "$Out\bin" | Out-Null
Set-Content "$Out\bin\tailscale.cs" @'
class P { static void Main() {
    System.IO.File.AppendAllText(System.IO.Path.Combine(System.AppContext.BaseDirectory, "ran.txt"), "ran\n");
    System.Console.WriteLine("{\"Peer\": {}}"); System.Threading.Thread.Sleep(2500); } }
'@
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo "/out:$Out\bin\tailscale.exe" "$Out\bin\tailscale.cs"
if ($LASTEXITCODE -ne 0) { throw "csc could not build the stand-in tailscale.exe" }
$env:PATH = "$Out\bin;$env:PATH"

Write-Host "== 1. a double-click opens only lumen's window"
[Win]::Watch()
$c = Start-Process "$Out\bin\tailscale.exe" -PassThru
$c.WaitForExit()
$seen = [Win]::Watched()
$seen | ForEach-Object { Write-Host "        control: $($_.Class) '$($_.Title)'" }
Check "control: the watcher sees a console program's window" ($seen.Count -gt 0)
Remove-Item "$Out\bin\ran.txt"
[Win]::Watch()
$p = Start-Process $Lumen -PassThru
$hwnd = Wait-Window $p
Start-Sleep -Seconds 12
$seen = [Win]::Watched()
$seen | ForEach-Object { Write-Host "        seen: $($_.Class) '$($_.Title)' of $((Get-Process -Id $_.Pid -ErrorAction SilentlyContinue).Name)" }
Check "lumen's window opened" (@($seen | Where-Object Pid -eq $p.Id).Count -ge 1)
Check "no other window showed" (@($seen | Where-Object Pid -ne $p.Id).Count -eq 0)
Check "lumen ran tailscale meanwhile" (Test-Path "$Out\bin\ran.txt")

Write-Host "== 2. lumen's icon"
foreach ($size in 0, 1) {
  $icon = [Win]::SendMessage($hwnd, 0x7F, [IntPtr]$size, [IntPtr]::Zero) # WM_GETICON: small, big
  Check "the window has its $(@('small', 'big')[$size]) icon" ($icon -ne [IntPtr]::Zero)
  if ($icon -ne [IntPtr]::Zero) {
    Check-Icon "it" ([System.Drawing.Icon]::FromHandle($icon).ToBitmap()) "$Out\icon-window-$size.png"
  }
}
Check-Icon "the exe's icon" ([System.Drawing.Icon]::ExtractAssociatedIcon($Lumen).ToBitmap()) "$Out\icon-exe.png"
(Picture $hwnd "$Out\window.png").Dispose()
End-Lumen $p

Write-Host "== 3. the spinner"
# Windows' Animation effects switch is SPI_SETCLIENTAREAANIMATION, with the value in the pointer.
function Spinner([bool]$effects, [string]$name) {
  if (-not [Win]::SetParameter(0x1043, 0, [IntPtr][int]$effects, 3)) { throw "SPI_SETCLIENTAREAANIMATION failed" }
  $now = 0
  [Win]::GetParameter(0x1042, 0, [ref]$now, 0) | Out-Null
  if ([bool]$now -ne $effects) { throw "Animation effects did not change" }
  $p = Start-Process $Lumen -PassThru
  $hwnd = Wait-Window $p
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  Start-Sleep -Milliseconds 1200
  $a = Picture $hwnd "$Out\$name-1.png"
  Start-Sleep -Milliseconds 370
  $b = Picture $hwnd "$Out\$name-2.png"
  # lumen looks for 4.5 s: 2.5 for the stand-in tailscale.exe, then 2 for the Host that does not answer.
  if ($clock.ElapsedMilliseconds -gt 3500) { throw "too slow: lumen may have stopped looking before the second picture" }
  End-Lumen $p
  $n = Differ $a $b
  Write-Host "        Animation effects ${effects}: $n pixels changed in 0.4 s"
  $n
}
$on = Spinner $true "spinner-on"
$off = Spinner $false "spinner-off"
[Win]::SetParameter(0x1043, 0, [IntPtr]1, 3) | Out-Null
Check "the window moves while lumen looks, with Animation effects on" ($on -gt 0)
Check "the spinner and all else stand still with Animation effects off" ($off -eq 0)

Write-Host "== 4. a Stream"
$env:LUMEN_LOG = "info"
$p = Start-Process $Lumen -ArgumentList "connect", "studio-pc" -PassThru -RedirectStandardError "$Out\stream.log" -RedirectStandardOutput "$Out\stream-out.log"
$hwnd = Wait-Window $p
Start-Sleep -Seconds 15
(Picture $hwnd "$Out\stream.png").Dispose()
$during = (powercfg /requests | Out-String)
$during | Out-File "$Out\requests-stream.txt"
[Win]::ShowWindow($hwnd, 6) | Out-Null # SW_MINIMIZE
Start-Sleep -Seconds 3
$running = -not $p.HasExited
$after = (powercfg /requests | Out-String)
$after | Out-File "$Out\requests-after.txt"
End-Lumen $p
$log = (Get-Content "$Out\stream.log" -Raw) -replace "\x1b\[[0-9;]*m", ""
Write-Host $log
$rate = [Win]::ScreenRate()
Check "the Stream started" ($log -match "the Stream started")
$asked = if ($log -match "\bfps=(\d+)") { [int]$Matches[1] } else { 0 }
Write-Host "        the screen runs at $rate Hz; lumen asked for $asked"
# 0 and 1 mean the display's default rate: Windows does not say it, and lumen then asks for 60.
$want = if ($rate -gt 1) { $rate } else { 60 }
Check "Match this screen asks for the screen's rate" ([Math]::Abs($asked - $want) -le 1)
$display = { param($t) ($t -split "SYSTEM:")[0] -match "lumen\.exe" }
Write-Host $during
Check "Windows keeps the display on for lumen.exe during the Stream" (& $display $during)
Check "and no longer once it is minimized, still running" ($running -and -not (& $display $after))

New-Item -ItemType File "$Out\host\stop" | Out-Null
$fake.WaitForExit(20000) | Out-Null
Check "the Fake Host sent pictures" ($fake.HasExited -and $fake.ExitCode -eq 0) (Get-Content "$Out\host*.log" -Raw)

Write-Host "== 5. --help in a terminal"
foreach ($shell in "cmd.exe", "powershell.exe") {
  $t = Start-Process $shell -WorkingDirectory (Split-Path $Lumen) -PassThru
  Start-Sleep -Seconds 5
  [Win]::Type($t.Id, ".\lumen.exe --help")
  Start-Sleep -Seconds 4
  $text = [Win]::Read($t.Id)
  $text | Out-File "$Out\help-$shell.txt"
  Check "--help prints in $shell" ($text -match "usage: lumen") $text
  Stop-Process -Id $t.Id -Force
}

if ($script:bad) { Write-Host "$script:bad failed"; exit 1 }
Write-Host "all passed"
