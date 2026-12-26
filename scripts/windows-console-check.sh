#!/usr/bin/env bash
# Checks that a release lumen.exe opens no console window, and that its commands still print in a terminal (B90).
# Cross-builds lumen.exe without FFmpeg, reads its PE subsystem, then runs it under Wine from cmd.exe in a terminal.
#
# Usage: scripts/windows-console-check.sh [LUMEN_EXE]      (LUMEN_EXE: check this one instead of building)
# Needs the x86_64-pc-windows-gnu rustup target, MinGW-w64, Wine and script(1). Uses a throwaway Wine prefix.
set -euo pipefail
cd "$(dirname "$0")/.."

exe="${1:-}"
if [ -z "$exe" ]; then
  cargo build --locked --release -p lumen-app --bin lumen --no-default-features --target x86_64-pc-windows-gnu
  exe="${CARGO_TARGET_DIR:-target}/x86_64-pc-windows-gnu/release/lumen.exe"
fi

work="$(mktemp -d)"
export WINEPREFIX="$work/prefix" WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="
unset DISPLAY WAYLAND_DISPLAY
trap 'wineserver -k 2>/dev/null || true; rm -rf "${work:?}"' EXIT
cp "$exe" "$work/lumen.exe"
cd "$work"

bad=0
check() { # check WHAT WANTED FILE
  if grep -aqF -- "$2" "$3"; then
    echo "ok      $1"
  else
    echo "FAILED  $1: no \"$2\" in:"
    cat -v "$3"
    bad=1
  fi
}
# cmd.exe in a terminal of its own; what the terminal shows goes to the file.
terminal() { timeout 120 script -qec "wine cmd /c \"$1\"" "$2" </dev/null >/dev/null || true; }

x86_64-w64-mingw32-objdump -p lumen.exe | grep '^Subsystem' >subsystem.txt
check "windowed program" "(Windows GUI)" subsystem.txt

timeout 300 wineboot -i >/dev/null 2>&1
terminal "lumen.exe --help" help.txt
check "--help prints in the terminal" "usage: lumen" help.txt
terminal "lumen.exe live-check" live-check.txt
check "live-check prints its errors in the terminal" "live-check <host" live-check.txt
terminal "lumen.exe --version > version.txt" redirect.txt
touch version.txt
check "output sent to a file goes there" "lumen " version.txt
exit "$bad"
