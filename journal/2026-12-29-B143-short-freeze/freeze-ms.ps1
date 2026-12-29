# B143: freeze Apollo's process for some milliseconds, then let it go on (T58's freeze.ps1 takes whole seconds).
param([int]$Ms = 3000)
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Nt {
  [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr h);
  [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr h);
}
'@
$all = @(Get-Process sunshine)
$watch = [Diagnostics.Stopwatch]::StartNew()
foreach ($p in $all) { [void][Nt]::NtSuspendProcess($p.Handle) }
Start-Sleep -Milliseconds $Ms
foreach ($p in $all) { [void][Nt]::NtResumeProcess($p.Handle) }
"frozen for $($watch.ElapsedMilliseconds) ms, until $((Get-Date).ToUniversalTime().ToString('HH:mm:ss.fff'))"
