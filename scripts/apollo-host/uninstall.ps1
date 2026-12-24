# Uninstalls Apollo from this desktop's windows-vm, run over ssh by scripts/apollo-host/down.sh --purge.
# See docs/test-host.md, "Apollo test host on this desktop". Exit 0 once Apollo is gone.
$ProgressPreference = 'SilentlyContinue'; $ErrorActionPreference = 'Continue'
$dir = 'C:\Program Files\Apollo'
Stop-Service ApolloService -ErrorAction SilentlyContinue
if (Test-Path "$dir\Uninstall.exe") { Start-Process "$dir\Uninstall.exe" -ArgumentList '/S' -Wait }
# The NSIS uninstaller copies itself and returns at once: wait for it to finish.
for ($i = 0; $i -lt 90 -and (Test-Path "$dir\sunshine.exe"); $i++) { Start-Sleep 2 }
Remove-NetFirewallRule -Name lumen-apollo-tcp, lumen-apollo-udp -ErrorAction SilentlyContinue
if (Test-Path "$dir\sunshine.exe") { Write-Output 'apollo-host: Apollo is still installed'; exit 1 }
# The uninstaller keeps config\ (paired Clients, web UI login). A new install with the old
# sunshine_state.json crash-looped (T116), and --purge means Clients pair again: delete it all.
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
Write-Output 'apollo-host: Apollo uninstalled'
exit 0
