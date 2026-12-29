# Runs once inside the Foundation test host's Windows VM, at its first logon (dockurr/windows starts
# C:\OEM\install.bat, which runs this). scripts/apollo-host/foundation.sh puts it, with the files it reads, in
# the VM's OEM folder on the T490. See docs/test-host.md, "Foundation test host on the T490".
#
# Reads from C:\OEM: foundation-setup.exe (the pinned installer), port.txt (the base port), creds.txt (web UI
# user and password, one per line; deleted here once used), key.pub (the desktop's ssh key for this VM) and
# marks.ps1. Writes C:\OEM\install.log and, at the end, C:\OEM\ready.txt.
$ProgressPreference = 'SilentlyContinue'; $ErrorActionPreference = 'Continue'
Start-Transcript C:\OEM\install.log

# ssh first, so a failed install can be looked at. Windows Server 2025 brings OpenSSH; key only.
Set-Service sshd -StartupType Automatic; Start-Service sshd   # the first start writes sshd_config
$k = 'C:\ProgramData\ssh\administrators_authorized_keys'
Copy-Item C:\OEM\key.pub $k -Force
icacls $k /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F'
$cfg = 'C:\ProgramData\ssh\sshd_config'
(Get-Content $cfg) -replace '^#?PasswordAuthentication.*', 'PasswordAuthentication no' | Set-Content $cfg -Encoding ascii
Restart-Service sshd
New-NetFirewallRule -Name lumen-ssh -DisplayName lumen-ssh -Direction Inbound -Protocol TCP -LocalPort 22 -Action Allow -Profile Any

# The displays stay on, and both show a picture of their own.
powercfg /change monitor-timeout-ac 0
powercfg /change standby-timeout-ac 0
Set-ItemProperty HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run -Name lumen-marks `
  -Value 'powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\OEM\marks.ps1'

# Foundation-Sunshine without its virtual display driver: its signer is not trusted, so Windows asks a person about
# it and the install waits for ever, and only the VM's own displays count here. /VERYSILENT ignores a component
# list; the installer's own worker mode, which its window uses, takes one and shows nothing.
$dir = 'C:\Program Files\Sunshine'
Start-Process C:\OEM\foundation-setup.exe -Wait -ArgumentList `
  '--worker --run-id lumen --components application,assets,gui,firewall,autostart --tasks none'
Stop-Service SunshineService -ErrorAction SilentlyContinue

$port = (Get-Content C:\OEM\port.txt -TotalCount 1).Trim()
$conf = "$dir\config\sunshine.conf"
$lines = @()
if (Test-Path $conf) { $lines = @(Get-Content $conf | Where-Object { $_ -notmatch '^\s*port\s*=' }) }
$lines += "port = $port"
# The VM's displays take none of the modes Foundation asks for, and each failed try leaves them half painted.
$lines += 'resolution_change = no_operation', 'refresh_rate_change = no_operation'
Set-Content $conf $lines -Encoding ascii

# Web UI login, so foundation.sh can enter a pairing PIN without a person.
$creds = Get-Content C:\OEM\creds.txt -TotalCount 2
Push-Location $dir
& "$dir\sunshine.exe" 'config\sunshine.conf' --creds $creds[0] $creds[1] | Out-Null
Pop-Location
Remove-Item C:\OEM\creds.txt -Force
$creds = $null

# Windows turns the second display on only after a restart. Foundation starts with it, not before: foundation.sh
# takes its first answer as "ready".
Set-Service SunshineService -StartupType Automatic
'done' | Set-Content C:\OEM\ready.txt
Stop-Transcript
shutdown /r /t 5
