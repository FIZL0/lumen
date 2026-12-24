# Installs Apollo in this desktop's windows-vm, run over ssh by scripts/apollo-host/up.sh (only when Apollo
# is not installed yet). See docs/test-host.md, "Apollo test host on this desktop".
#
# Usage (up.sh does this): powershell -File C:\lumen-apollo\install.ps1 -Port <base port>
#   stdin: the web UI user and password, one per line (never on a command line or in a file)
# Reads C:\lumen-apollo\Apollo-setup.exe (the pinned installer, checked by up.sh). Writes
# C:\lumen-apollo\install.log. Exit 0 once ApolloService runs.
param([Parameter(Mandatory = $true)][int]$Port)
$ProgressPreference = 'SilentlyContinue'; $ErrorActionPreference = 'Continue'
$user = [Console]::In.ReadLine()
$pass = [Console]::In.ReadLine()
Start-Transcript C:\lumen-apollo\install.log | Out-Null

# A leftover uninstall key makes the silent installer hang with nothing installed (T17).
$dir = 'C:\Program Files\Apollo'
$uninst = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Apollo'
if ((Test-Path $uninst) -and -not (Test-Path "$dir\sunshine.exe")) { Remove-Item $uninst -Recurse -Force }
# A folder left by an earlier uninstall keeps an old sunshine_state.json, and Apollo crash-looped on it (T116).
if ((Test-Path $dir) -and -not (Test-Path "$dir\sunshine.exe")) { Remove-Item -Recurse -Force $dir }
Start-Process C:\lumen-apollo\Apollo-setup.exe -ArgumentList '/S' -Wait
if (-not (Test-Path "$dir\sunshine.exe")) { Write-Output 'apollo-host: the installer left no sunshine.exe'; Stop-Transcript | Out-Null; exit 1 }
Stop-Service ApolloService -ErrorAction SilentlyContinue

# Base port: this desktop's own Sunshine has the stock 47989, so Apollo moves all of its ports.
$conf = "$dir\config\sunshine.conf"
$lines = @()
if (Test-Path $conf) { $lines = @(Get-Content $conf | Where-Object { $_ -notmatch '^\s*port\s*=' }) }
$lines += "port = $Port"
Set-Content $conf $lines -Encoding ascii

# Web UI login, so pin.sh can enter a pairing PIN without a person. Not in the transcript.
Stop-Transcript | Out-Null
Push-Location $dir
& "$dir\sunshine.exe" 'config\sunshine.conf' --creds $user $pass | Out-Null
Pop-Location
$user = $null; $pass = $null
Start-Transcript C:\lumen-apollo\install.log -Append | Out-Null

$tcp = @(($Port - 5), $Port, ($Port + 1), ($Port + 21))
$udp = "$($Port + 9)-$($Port + 21)"
Remove-NetFirewallRule -Name lumen-apollo-tcp, lumen-apollo-udp -ErrorAction SilentlyContinue
New-NetFirewallRule -Name lumen-apollo-tcp -DisplayName lumen-apollo-tcp -Direction Inbound -Protocol TCP -LocalPort $tcp -Action Allow -Profile Any | Out-Null
New-NetFirewallRule -Name lumen-apollo-udp -DisplayName lumen-apollo-udp -Direction Inbound -Protocol UDP -LocalPort $udp -Action Allow -Profile Any | Out-Null

Set-Service ApolloService -StartupType Automatic
Start-Service ApolloService
Start-Sleep 3
$s = (Get-Service ApolloService).Status
Write-Output "apollo-host: ApolloService $s"
Stop-Transcript | Out-Null
if ($s -ne 'Running') { exit 1 }
exit 0
