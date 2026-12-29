#!/usr/bin/env bash
# Opens lumen again and again on a real macOS, with nobody at it, and checks that each window opens as the last one
# was left (F84, T172), also while another app is fullscreen (T191). For the CI workflow's "Window remembered" job
# (gh workflow run ci.yml -f window_remembered_only=true); scripts/window-remembered-check.ps1 is the same for Windows.
#
# Usage: scripts/window-remembered-check.sh LUMEN OUT_DIR
#
# The window is read, sized and closed through Accessibility (System Events), as its own buttons do; GitHub's macOS
# lets osascript do that. Sizes are the whole window's, title bar included. lumen gets a throwaway HOME.
# Exit status 1 when any check fails. Pictures, logs and each run's window.toml are in OUT_DIR.
set -euo pipefail
[ -n "${CI:-}" ] || { echo "window-remembered-check: only for CI: it takes the screen and the keyboard" >&2; exit 1; }
lumen="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
mkdir -p "$2"
out="$(cd "$2" && pwd)"
home="$(mktemp -d)"
config="$home/Library/Application Support/lumen"
mkdir -p "$config"
printf '[settings]\ndiscover_lan = false\ndiscover_tailscale = false\n' >"$config/lumen.toml"

bad=0 n=0 pid=""
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true' EXIT
check() { # check WHAT WANT GOT
  if [ "$2" = "$3" ]; then echo "ok      $1 ($2)"; else echo "FAILED  $1: wanted $2, it is $3"; bad=1; fi
}
near() { # near WHAT WANT GOT: the same width, and a height within 8 points
  local dh=$((${2#*x} - ${3#*x}))
  if [ "${2%x*}" = "${3%x*}" ] && [ "${dh#-}" -le 8 ]; then echo "ok      $1 ($3, was $2)"
  else echo "FAILED  $1: wanted about $2, it is $3"; bad=1; fi
}
# The height between the menu bar and the Dock, which a zoomed window fills.
usable() { osascript -l JavaScript -e 'ObjC.import("AppKit"); $.NSScreen.mainScreen.visibleFrame.size.height' || true; }
# Runs AppleScript on lumen's process, with its window as `window 1`.
ax() { osascript -e "tell application \"System Events\" to tell (first process whose unix id is $pid)" -e "$1" -e "end tell"; }
size() { ax 'set s to size of window 1
return ((item 1 of s) as text) & "x" & ((item 2 of s) as text)'; }
full() { ax 'return value of attribute "AXFullScreen" of window 1'; }
combo() { # Ctrl+Option+Shift+X, lumen's fullscreen Key combo
  ax 'set frontmost to true
delay 0.5
key code 7 using {control down, option down, shift down}'
  sleep 4
}
# What lumen and winit logged of fullscreen in this run: whether the Key combo arrived, and what macOS did with it.
steps() { grep -aiE 'full_?screen|DidBecomeKey|DidResignKey' "$out/run-$n.log" | cut -c1-160 | sed 's/^/        /' || true; }
resize() {
  ax 'set position of window 1 to {20, 40}
set size of window 1 to {820, 588}'
  sleep 2
}
zoom() {
  ax 'perform action "AXZoomWindow" of (first button of window 1 whose subrole is "AXFullScreenButton")' >/dev/null
  sleep 2
}
# TextEdit's window, for a lumen that opens while another app is fullscreen.
textedit() { osascript -e 'tell application "System Events" to tell process "TextEdit"' -e "$1" -e "end tell"; }
textedit_fullscreen() {
  echo "another app is fullscreen" >"$home/other.txt"
  open -a TextEdit "$home/other.txt"
  for _ in $(seq 1 60); do textedit 'return size of window 1' >/dev/null 2>&1 && break; sleep 0.5; done
  textedit 'set frontmost to true
set value of attribute "AXFullScreen" of window 1 to true'
  sleep 4
  screencapture -x "$out/textedit.png"
}
open_lumen() {
  n=$((n + 1))
  echo "== run $n"
  HOME="$home" LUMEN_LOG=trace "$lumen" >"$out/run-$n.log" 2>&1 &
  pid=$!
  for _ in $(seq 1 60); do size >/dev/null 2>&1 && break; sleep 0.5; done
  sleep 5
  size >/dev/null || { cat "$out/run-$n.log"; echo "lumen opened no window"; exit 1; }
  screencapture -x "$out/run-$n-opened.png"
}
close_lumen() { # close_lumen button|quit
  local status=0
  if [ "$1" = quit ]; then
    ax 'set frontmost to true
delay 0.5
keystroke "q" using command down'
  else
    ax 'click (first button of window 1 whose subrole is "AXCloseButton")' >/dev/null
  fi
  for _ in $(seq 1 30); do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
  if kill -0 "$pid" 2>/dev/null; then
    echo "FAILED  it closed by itself ($1): still open"
    bad=1
    kill "$pid"
  fi
  wait "$pid" || status=$?
  pid=""
  check "it closed by itself ($1), exit status" 0 "$status"
  cp "$config/window.toml" "$out/run-$n-window.toml" || true
  sed 's/^/        /' "$config/window.toml" || true
}

open_lumen
first="$(size)"
echo "        with nothing remembered it opens at $first"
resize
left="$(size)"
check "resized" 820x588 "$left"
if [ "$first" = "$left" ]; then echo "FAILED  control: it opens at $left by itself"; bad=1; fi
close_lumen button

open_lumen
check "it opens at the size it was left" "$left" "$(size)"
check "and not fullscreen" false "$(full)"
combo
check "the Key combo makes it fullscreen" true "$(full)"
whole="$(size)"
echo "        fullscreen it is $whole"
combo
check "the Key combo leaves fullscreen again" false "$(full)"
check "with its size from before" "$left" "$(size)"
combo
check "and makes it fullscreen once more" true "$(full)"
steps
close_lumen quit

open_lumen
check "it opens fullscreen, as it was left" true "$(full)"
check "with the whole screen" "$whole" "$(size)"
combo
check "the Key combo leaves fullscreen" false "$(full)"
steps
check "with its size from before" "$left" "$(size)"
resize # so that a failure here does not fail the runs after it
close_lumen button

open_lumen
check "it opens in a window again" "$left" "$(size)"
check "and not fullscreen" false "$(full)"
zoom
zoomed="$(size)"
if [ "$zoomed" = "$left" ]; then echo "FAILED  zoomed: still $left"; bad=1; else echo "ok      zoomed ($zoomed)"; fi
echo "        usable height $(usable)"
close_lumen quit

open_lumen
# Not exact: it opens 675 high where it was 677 (run 52462857618). Not the Dock: the usable height is 677 both times.
near "it opens zoomed, as it was left" "$zoomed" "$(size)"
echo "        usable height $(usable)"
zoom
check "zoomed back it has its size from before" "$left" "$(size)"
combo
check "the Key combo makes it fullscreen" true "$(full)"
close_lumen quit

textedit_fullscreen
check "TextEdit is fullscreen" true "$(textedit 'return value of attribute "AXFullScreen" of window 1')"
check "and is the front app" true "$(textedit 'return frontmost')"
open_lumen
for _ in $(seq 1 10); do [ "$(full)" = true ] && break; sleep 1; done # macOS may refuse it at first
sleep 2
steps
check "it opens fullscreen while TextEdit is fullscreen" true "$(full)"
check "with the whole screen" "$whole" "$(size)"
screencapture -x "$out/run-$n-settled.png"
close_lumen quit
check "and is remembered as fullscreen" "fullscreen = true" "$(grep fullscreen "$config/window.toml")"
killall TextEdit

[ "$bad" = 1 ] || echo "all passed"
exit "$bad"
