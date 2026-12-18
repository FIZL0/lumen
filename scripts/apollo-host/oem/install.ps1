# Runs once inside the Apollo test host's Windows VM, at its first logon (dockurr/windows starts
# C:\OEM\install.bat, which runs this). scripts/apollo-host/up.sh puts it, with the files it reads, in the
# VM's OEM folder on the T490. See docs/test-host.md, "Apollo test host on the T490".
#
# Reads from C:\OEM: Apollo-setup.exe and openssh.msi (pinned installers), apollo-port.txt (Apollo's base port),
# apollo-creds.txt (web UI user and password, one per line; deleted here once used) and key.pub (the
# desktop's ssh key for this VM). Writes C:\OEM\install.log and, at the end, C:\OEM\ready.txt.
$ProgressPreference = 'SilentlyContinue'; $ErrorActionPreference = 'Continue'
Start-Transcript C:\OEM\install.log
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'

# Apollo first: it is what the VM is for. A leftover uninstall key makes the silent installer hang with nothing installed (T17).
$dir = 'C:\Program Files\Apollo'
$uninst = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Apollo'
if ((Test-Path $uninst) -and -not (Test-Path "$dir\sunshine.exe")) { Remove-Item $uninst -Recurse -Force }
Start-Process C:\OEM\Apollo-setup.exe -ArgumentList '/S' -Wait
Stop-Service ApolloService -ErrorAction SilentlyContinue

# Base port: the T490 runs its own Sunshine on the stock ports, so Apollo moves all of its ports.
$port = (Get-Content C:\OEM\apollo-port.txt -TotalCount 1).Trim()
$conf = "$dir\config\sunshine.conf"
$lines = @()
if (Test-Path $conf) { $lines = @(Get-Content $conf | Where-Object { $_ -notmatch '^\s*port\s*=' }) }
$lines += "port = $port"
Set-Content $conf $lines -Encoding ascii

# Web UI login, so pin.sh can enter a pairing PIN without a person.
$creds = Get-Content C:\OEM\apollo-creds.txt -TotalCount 2
Push-Location $dir
& "$dir\sunshine.exe" 'config\sunshine.conf' --creds $creds[0] $creds[1] | Out-Null
Pop-Location
Remove-Item C:\OEM\apollo-creds.txt -Force
$creds = $null

$p = [int]$port
$tcp = @($p - 5, $p, $p + 1, $p + 21) -join ','
$udp = "$($p + 9)-$($p + 21)"
New-NetFirewallRule -Name lumen-apollo-tcp -DisplayName lumen-apollo-tcp -Direction Inbound -Protocol TCP -LocalPort $tcp.Split(',') -Action Allow -Profile Any
New-NetFirewallRule -Name lumen-apollo-udp -DisplayName lumen-apollo-udp -Direction Inbound -Protocol UDP -LocalPort $udp -Action Allow -Profile Any

Set-Service ApolloService -StartupType Automatic
Start-Service ApolloService

# OpenSSH, key only: so a check can read the VM's clipboard or logs from the desktop. From the pinned MSI
# (C:\OEM\openssh.msi): Add-WindowsCapability goes through Windows Update and hung for over 20 min here.
Start-Process msiexec.exe -ArgumentList '/i C:\OEM\openssh.msi /qn' -Wait
Set-Service sshd -StartupType Automatic; Start-Service sshd   # the first start writes sshd_config
$k = 'C:\ProgramData\ssh\administrators_authorized_keys'
Copy-Item C:\OEM\key.pub $k -Force
icacls $k /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F'
$cfg = 'C:\ProgramData\ssh\sshd_config'
(Get-Content $cfg) -replace '^#?PasswordAuthentication.*', 'PasswordAuthentication no' | Set-Content $cfg -Encoding ascii
Restart-Service sshd
New-NetFirewallRule -Name lumen-ssh -DisplayName lumen-ssh -Direction Inbound -Protocol TCP -LocalPort 22 -Action Allow -Profile Any
'done' | Set-Content C:\OEM\ready.txt
Stop-Transcript
