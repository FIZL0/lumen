#!/usr/bin/env bash
# lumen.exe under Wine, streaming from a real Host: the keys, the frame rate and the clipboard of docs/checks.md's
# "Windows computer" group, as far as Wine can stand in for Windows (T162). Nothing opens on the person's screen:
# lumen runs in a headless sway of its own. It is never part of the test gate.
#
# Usage: scripts/windows-wine-check.sh keys LUMEN_EXE FFMPEG_BIN
#        scripts/windows-wine-check.sh clipboard LUMEN_EXE FFMPEG_BIN
#   LUMEN_EXE   a release build for x86_64-pc-windows-gnu with FFmpeg; FFMPEG_BIN the folder of its FFmpeg DLLs
#
#   keys        Streams from a Test host of its own. The Host must get A, Super, Super+T, Alt+Tab and Esc, and a held
#               key as one press after another. A second keyboard hook, older than lumen's, sees the keys before the
#               Stream and must see none during it: lumen's takes them before the system would. The screen runs at
#               75 Hz, not lumen's usual 60, and lumen must ask for that. The Stream is 4:4:4, and the Full stats
#               name the software decoder (picture keys-stats.png).
#   clipboard   Streams from the Apollo test host (take the shared tool and start scripts/apollo-host/up.sh first).
#               Text typed into a program there and copied with Ctrl+C must be in Wine's clipboard after lumen's
#               window has lost the focus.
#
# Exit status 0 when every step passed. Pictures and logs: target/windows-wine-check/.
# Limits: Wine is not Windows. Its Alt+Tab and Windows key do nothing by themselves, so whether Windows still acts on
# them is not shown; D3D11VA is refused, so no hardware decoder is.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/windows-wine-check"
export TEST_HOST_NAME=lumen-test-host-wine
export TEST_HOST_PORT="${TEST_HOST_PORT:-61989}"
export TEST_HOST_LOG_LEVEL=debug
# shellcheck source=scripts/desktop-check/session.sh
. "$here/desktop-check/session.sh"
mode="${1:-}"
case "$mode" in keys | clipboard) ;; *) fail "usage: windows-wine-check.sh keys|clipboard LUMEN_EXE FFMPEG_BIN" ;; esac
exe="$(readlink -f "${2:?LUMEN_EXE}")"
ffmpeg="$(readlink -f "${3:?FFMPEG_BIN}")"
need sway swaymsg grim uv docker wine x86_64-w64-mingw32-gcc

mkdir -p "$out"
run="$(mktemp -d -t lumen-wine-check.XXXXXX)"
sway_pid="" host_up="" paired=""
cleanup() {
  wineserver -k 2>/dev/null || true
  [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
  rm -rf -- "$run"
  [ -z "$host_up" ] || "$here/test-host/down.sh" >/dev/null 2>&1 || true
  [ -z "$paired" ] || "$here/apollo-host/unpair.sh" lumen-wine-check || true
}
trap cleanup EXIT
nested_env
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus" ALSA_CONFIG_PATH=/dev/null
export WINEPREFIX="$run/prefix" WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml,winemenubuilder.exe=" WINEPATH="$ffmpeg"

say "starting a headless sway and Wine"
start_sway "xwayland enable
exec sh -c 'echo \"\$DISPLAY\" >$run/x11-display'"
swaymsg -s "$(echo "$run"/sway-ipc.*.sock)" -- output HEADLESS-1 mode --custom 1920x1080@75Hz >/dev/null
for _ in $(seq 1 50); do [ -s "$run/x11-display" ] && break; sleep 0.2; done
DISPLAY="$(cat "$run/x11-display")"
export DISPLAY
start_device vpointer warp:960,540
start_device vkbd -
timeout 300 wineboot -i >/dev/null 2>&1
appdata="$(env -u DISPLAY wine cmd /c 'echo %APPDATA%' 2>/dev/null | tr -d '\r')"
config="$(winepath -u "$appdata")/lumen"
mkdir -p "$config"
# lumen.exe's settings are the folder pair_fresh pairs into, so its live check and its window share them.
ln -s "$cfg/lumen" "$config/config"
printf '#!/bin/sh\nexec wine "%s" "$@"\n' "$exe" >"$run/lumen"
chmod +x "$run/lumen"
lumen="$run/lumen"

bad=0
check() { if [ "$1" = 1 ]; then echo "ok      $2"; else echo "FAILED  $2"; bad=1; fi; }
has() { grep -qE -- "$2" "$1" && echo 1 || echo 0; }
plain() { sed 's/\x1b\[[0-9;]*m//g' "$1" >"$1.txt"; }
press() { local step; for step in "$@"; do feed vkbd "$step"; done; }
stream() { # stream HOST [before_connect]: opens it in lumen's window and waits for the picture
  if [ "${2:-}" = before_connect ]; then
    wine notepad >/dev/null 2>&1 &
    sleep 4
    press tap:125 tap:30
    sleep 1
    timeout 20 wine taskkill /f /im notepad.exe >/dev/null 2>&1 || true
  fi
  LUMEN_LOG=debug "$lumen" connect "$1" >"$out/$mode-lumen.log" 2>&1 &
  for _ in $(seq 1 100); do grep -q 'the Stream started' "$out/$mode-lumen.log" && break; sleep 0.3; done
  sleep 4
  feed vpointer "warp:960,540 wait:80 click:272"
  sleep 1
  grim "$out/$mode-stream.png"
}

keys_mode() {
  say "starting the Test host and pairing"
  start_host
  pair_fresh 'input_grab = "always"
fps = "match-screen"
audio = false
discover_lan = false
discover_tailscale = false'
  # Writes the virtual key code of each key it sees, and passes the key on.
  cat >"$run/watch.c" <<'C'
#include <windows.h>
#include <stdio.h>
static FILE *f;
static LRESULT CALLBACK hook(int code, WPARAM w, LPARAM l) {
  if (code == HC_ACTION) { fprintf(f, "%02lX\n", ((KBDLLHOOKSTRUCT *)l)->vkCode); fflush(f); }
  return CallNextHookEx(0, code, w, l);
}
int main(int argc, char **argv) {
  MSG m;
  f = fopen(argv[1], "w");
  if (!SetWindowsHookExW(WH_KEYBOARD_LL, hook, GetModuleHandleW(0), 0)) return 1;
  while (GetMessageW(&m, 0, 0, 0) > 0) DispatchMessageW(&m);
  return 0;
}
C
  x86_64-w64-mingw32-gcc -o "$run/watch.exe" "$run/watch.c"
  local since file="$out/keys-host.txt" seen="$out/keys-watched.txt" n before
  rm -f "$seen"
  wine "$run/watch.exe" "$seen" >/dev/null 2>&1 &
  sleep 2
  stream "$address" before_connect
  before="$(wc -l <"$seen")"
  check "$([ "$before" -gt 0 ] && echo 1 || echo 0)" "control: the other hook sees keys outside a Stream ($before)"
  since="$(date -u +%Y-%m-%dT%H:%M:%S.%NZ)"
  feed vkbd "tap:a"
  press down:125 tap:20 up:125
  press down:56 tap:15 up:56
  press down:125 tap:1 up:125
  sleep 1
  feed vkbd "down:30"
  sleep 2
  feed vkbd "up:30"
  sleep 1
  docker logs --since "$since" "$TEST_HOST_NAME" 2>&1 | grep -A4 -- '--begin keyboard packet--' |
    grep -E 'keyAction|keyCode|modifiers' | paste - - - >"$file" || true
  got() { has "$file" "keyAction \[00000003\].*keyCode \[$1\].*modifiers \[$2\]"; }
  check "$(got 8041 00)" "the Host got A"
  check "$(got 805B '[0-9A-F]*')" "the Host got Super"
  check "$(got 8054 08)" "the Host got T with Super held"
  check "$(got 8009 04)" "the Host got Tab with Alt held"
  check "$(got 801B '[0-9A-F]*')" "the Host got Esc"
  n="$(grep -c 'keyAction \[00000003\].*keyCode \[8041\]' "$file" || true)"
  [ "$n" -ge 10 ] && check 1 "a held key repeats ($n presses of A)" || check 0 "a held key repeats ($n presses of A)"
  n="$(tail -n "+$((before + 1))" "$seen" | wc -l)"
  check "$([ "$n" = 0 ] && echo 1 || echo 0)" "lumen's hook took every key: the other hook saw $n"
  press key:ctrl+alt+shift+s wait:500 key:ctrl+alt+shift+s wait:1200
  grim "$out/keys-stats.png"
  plain "$out/keys-lumen.log"
  check "$(has "$out/keys-lumen.log.txt" 'fps=75 screen_millihertz=7[45]')" "Match this screen asks for the screen's 75 Hz"
  check "$(has "$out/keys-lumen.log.txt" 'chroma="4:4:4"')" "the Stream is 4:4:4"
  check "$(has "$out/keys-lumen.log.txt" 'decoded by ffmpeg-software')" "the software decoder is named for it"
  grep -E 'setting up the Stream|decoded by|adapter|asking|grab' "$out/keys-lumen.log.txt" || true
}

clipboard_mode() {
  local pin client text
  # shellcheck disable=SC1091
  . "${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}/host.env"
  address="$APOLLO_HOST_ADDR:$APOLLO_HOST_PORT"
  text="wine copy $(shuf -i 1000-9999 -n 1)"
  printf '[settings]\ninput_grab = "always"\naudio = false\nvirtual_display = false\ndiscover_lan = false\ndiscover_tailscale = false\n' >"$cfg/lumen/lumen.toml"
  pin="$(shuf -i 1000-9999 -n 1)"
  say "pairing with the Apollo test host"
  LUMEN_PAIR_PIN="$pin" "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 3 --no-audio >"$out/pair.log" 2>&1 &
  client=$!
  paired=1
  "$here/apollo-host/pin.sh" "$pin" lumen-wine-check >"$out/pin.log" 2>&1 || fail "Apollo did not take the PIN"
  wait "$client" || "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 3 --no-audio >>"$out/pair.log" 2>&1 ||
    fail "pairing failed (log: $out/pair.log)"
  # Prints the clipboard's text, as any Windows program reads it.
  cat >"$run/clip.c" <<'C'
#include <windows.h>
#include <stdio.h>
int main(void) {
  HANDLE h; char s[4096] = "";
  if (!OpenClipboard(0)) return 1;
  if ((h = GetClipboardData(CF_UNICODETEXT)))
    WideCharToMultiByte(CP_UTF8, 0, GlobalLock(h), -1, s, sizeof s, 0, 0);
  CloseClipboard();
  printf("%s", s);
  return 0;
}
C
  x86_64-w64-mingw32-gcc -o "$run/clip.exe" "$run/clip.c"
  clip() { timeout 20 wine "$run/clip.exe" 2>/dev/null | tr -d '\r'; }
  stream "$address"
  check "$([ "$(clip)" != "$text" ] && echo 1 || echo 0)" "control: the text is not in the clipboard before"
  # Notepad on the Host, through the Stream's own keys.
  press down:125 tap:19 up:125
  sleep 5
  grim "$out/clipboard-run.png"
  feed vkbd "type:notepad"
  feed vkbd "key:enter"
  sleep 12
  feed vkbd "type:$text"
  sleep 1
  feed vkbd "key:ctrl+a"
  sleep 1
  grim "$out/clipboard-typed.png"
  feed vkbd "key:ctrl+c"
  sleep 2
  # Another window takes the focus, as when the person leaves lumen's.
  swaymsg -s "$(echo "$run"/sway-ipc.*.sock)" workspace 2 >/dev/null
  wine notepad >/dev/null 2>&1 &
  sleep 5
  grim "$out/clipboard-left.png"
  local got
  got="$(clip)"
  echo "        copied on the Host: '$text'; in the clipboard here: '$got'"
  [ "$got" = "$text" ] && check 1 "text copied in the Stream is in the clipboard here" ||
    check 0 "text copied in the Stream is in the clipboard here"
}

"${mode}_mode"
exit "$bad"
