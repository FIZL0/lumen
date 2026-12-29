@echo off
rem dockurr/windows runs C:\OEM\install.bat once, at the VM's first logon. The work is in install.ps1.
powershell -NoProfile -ExecutionPolicy Bypass -File C:\OEM\install.ps1
