# T58: freeze Apollo's process for some seconds, then let it go on.  freeze.ps1 -Seconds 25
param([int]$Seconds = 25)
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Nt {
  [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr h);
  [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr h);
}
'@
$all = @(Get-Process sunshine)
foreach ($p in $all) { "$((Get-Date).ToUniversalTime().ToString('HH:mm:ss.fff')) freeze $($p.Id): $([Nt]::NtSuspendProcess($p.Handle))" }
Start-Sleep -Seconds $Seconds
foreach ($p in $all) { "$((Get-Date).ToUniversalTime().ToString('HH:mm:ss.fff')) go on $($p.Id): $([Nt]::NtResumeProcess($p.Handle))" }
