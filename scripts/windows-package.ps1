# Puts lumen.exe in a folder with the DLLs it needs that Windows itself lacks: FFmpeg's, and the Visual C++ runtime's.
# Then starts it there with only Windows on PATH, so a missing FFmpeg DLL fails here and not on someone's computer.
# (GitHub's Windows has the Visual C++ runtime itself, so this start cannot show that one missing.)
#
# Usage: pwsh scripts/windows-package.ps1 LUMEN_EXE FFMPEG_DIR OUT_DIR
#   FFMPEG_DIR   a shared FFmpeg build, with its DLLs in bin and its LICENSE.txt
param([string]$Lumen, [string]$Ffmpeg, [string]$Out)
$ErrorActionPreference = "Stop"

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
Copy-Item $Lumen "$Out\lumen.exe"

$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
$crt = Get-ChildItem "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" -Directory | Sort-Object FullName | Select-Object -Last 1
if (-not $crt) { throw "no Visual C++ runtime under $vs" }
$dlls = Get-ChildItem "$Ffmpeg\bin\*.dll", "$($crt.FullName)\*.dll"

# A program names the DLLs it loads in plain ASCII. Take the ones the exe names, then the ones those name.
$todo = [System.Collections.Generic.Queue[string]]::new()
$todo.Enqueue("$Out\lumen.exe")
while ($todo.Count) {
  $text = [System.Text.Encoding]::Latin1.GetString([System.IO.File]::ReadAllBytes($todo.Dequeue()))
  foreach ($dll in $dlls) {
    if (-not (Test-Path "$Out\$($dll.Name)") -and $text.Contains("$($dll.Name)`0", "OrdinalIgnoreCase")) {
      Copy-Item $dll.FullName $Out
      $todo.Enqueue($dll.FullName)
    }
  }
}
Copy-Item "$Ffmpeg\LICENSE.txt" "$Out\FFmpeg-LICENSE.txt"
Get-ChildItem $Out | ForEach-Object { Write-Host "$($_.Length)  $($_.Name)" }
if (-not (Test-Path "$Out\avcodec-*.dll")) { throw "lumen.exe names no FFmpeg DLL" }

$path = $env:PATH
$env:PATH = "$env:WINDIR\System32;$env:WINDIR"
try { $p = Start-Process "$Out\lumen.exe" -ArgumentList "--help" -PassThru } finally { $env:PATH = $path }
$null = $p.Handle # keep the handle, so ExitCode is readable after it exits
if (-not $p.WaitForExit(30000)) { $p.Kill(); throw "lumen.exe --help did not end: a DLL may be missing" }
if ($p.ExitCode -ne 0) { throw "lumen.exe --help ended with $($p.ExitCode): a DLL may be missing" }
Write-Host "lumen.exe starts from $Out with only Windows on PATH"
