#!/usr/bin/env bash
# The oldest macOS a lumen.app can run on: the highest minimum version (minos) among its Mach-O files. Each
# bundled Homebrew library needs at least the macOS it was built for, whatever lumen's own binary says.
# scripts/macos-dmg.sh writes it to Info.plist as LSMinimumSystemVersion, so an older macOS says why it will
# not open the app. Runs on macOS (otool) and on Linux (llvm-objdump, on a .dmg unpacked with 7z).
#
# Usage: scripts/macos-min-version.sh needed <lumen.app>   print that version, such as 15.0
#        scripts/macos-min-version.sh check <lumen.app>    list each file's version; fail when Info.plist has
#                                                          no LSMinimumSystemVersion or a file needs a newer one
set -euo pipefail

[ "$#" -eq 2 ] || { echo "usage: $0 needed|check <lumen.app>" >&2; exit 2; }
mode="$1"
app="$2"
case "$mode" in needed | check) ;; *) echo "usage: $0 needed|check <lumen.app>" >&2; exit 2 ;; esac
[ -f "$app/Contents/MacOS/lumen" ] || { echo "no lumen.app at $app" >&2; exit 1; }

load_commands() {
  if command -v otool > /dev/null; then otool -l "$1"; else llvm-objdump --macho --private-headers "$1"; fi
}

highest() { sort -t. -k1,1n -k2,2n -k3,3n | tail -1; }

# LC_BUILD_VERSION has "minos 15.0"; the older LC_VERSION_MIN_MACOSX has "version 10.15".
minos_of() {
  load_commands "$1" | awk '
    $1 == "cmd" { cmd = $2 }
    cmd == "LC_BUILD_VERSION" && $1 == "minos" { print $2 }
    cmd == "LC_VERSION_MIN_MACOSX" && $1 == "version" { print $2 }' | highest
}

list=""
for f in "$app/Contents/MacOS/lumen" "$app/Contents/Frameworks"/*; do
  [ -f "$f" ] || continue
  v="$(minos_of "$f")"
  [ -n "$v" ] || { echo "no minimum macOS version in $f" >&2; exit 1; }
  list="$list$v $(basename "$f")"$'\n'
done
needed="$(printf '%s' "$list" | awk '{print $1}' | highest)"

if [ "$mode" = needed ]; then
  echo "$needed"
  exit 0
fi

printf '%s' "$list"
said="$(sed -n 's:.*<key>LSMinimumSystemVersion</key><string>\(.*\)</string>.*:\1:p' "$app/Contents/Info.plist")"
echo "the files need macOS $needed; Info.plist says ${said:-nothing}"
[ -n "$said" ] || { echo "Info.plist has no LSMinimumSystemVersion" >&2; exit 1; }
if [ "$(printf '%s\n%s\n' "$needed" "$said" | highest)" != "$said" ]; then
  echo "a file needs a newer macOS than Info.plist's LSMinimumSystemVersion" >&2
  exit 1
fi
