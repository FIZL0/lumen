#!/usr/bin/env bash
# Clicks through the source list in lumen's window on a real macOS, with nobody at it (F78, T187), and pictures each
# step. For the CI workflow's "Source list" job (gh workflow run ci.yml -f source_list_only=true).
#
# Usage: scripts/source-list-check.sh LUMEN HOST_TEST OUT_DIR
#   HOST_TEST   the built test crates/lumen-app/tests/windows_check_host.rs, which plays the Host: it gives lumen two
#               paired Hosts, studio-pc (on) and sleeping-pc (never answers)
#
# Exit status 1 when a step changes nothing in the window, lumen exits, or the double click on studio-pc starts no
# Stream. Whether the right pane or sheet opened, and how it looks, is for a look at the pictures in OUT_DIR. lumen gets
# a throwaway HOME.
set -euo pipefail
[ -n "${CI:-}" ] || { echo "source-list-check: only for CI: it takes the screen, the mouse and the keyboard" >&2; exit 1; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
full() { echo "$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; }
lumen="$(full "$1")"
host_test="$(full "$2")"
mkdir -p "$3/host"
out="$(cd "$3" && pwd)"
home="$(mktemp -d)"
keys="$home/keys"
swiftc -O -o "$keys" "$here/mac-check/keys.swift"
# Prints the id of a process's largest window, for screencapture -l.
cat >"$home/window-id.swift" <<'SWIFT'
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
func area(_ w: [String: Any]) -> Double {
    let b = w[kCGWindowBounds as String] as? [String: Double] ?? [:]
    return (b["Width"] ?? 0) * (b["Height"] ?? 0)
}
let own = all.filter { $0[kCGWindowOwnerPID as String] as? Int == pid }
print(own.max { area($0) < area($1) }?[kCGWindowNumber as String] as? Int ?? 0)
SWIFT
swiftc -O -o "$home/window-id" "$home/window-id.swift"

pid="" host="" bad=0 last=""
trap 'for p in $pid $host; do kill "$p" 2>/dev/null || true; done' EXIT
ax() { osascript -e "tell application \"System Events\" to tell (first process whose unix id is $pid)" -e "$1" -e "end tell"; }

# The window, title bar included, in points. The title bar is 32 high on macOS 26.
x=60 y=40 w=900 h=640 title=32
at() { echo "$((x + $1)),$((y + title + $2))"; } # a place in lumen's own part of the window
shot() { # shot NAME: pictures the window, which must differ from the picture before
  sleep 1.5
  # Only lumen's window: macOS's question about finding devices on local networks lies over it on GitHub's macOS.
  screencapture -x -o -l "$window" "$out/$1.png"
  if [ -n "$last" ] && cmp -s "$out/$last.png" "$out/$1.png"; then echo "FAILED  $1: nothing changed"; bad=1
  else echo "ok      $1"; fi
  last="$1"
}
dark() { osascript -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $1"; }

HOME="$home" LUMEN_CHECK_DIR="$out/host" "$host_test" --ignored --nocapture >"$out/host.log" 2>&1 &
host=$!
for _ in $(seq 1 100); do [ -e "$out/host/ready" ] && break; sleep 0.2; done
[ -e "$out/host/ready" ] || { cat "$out/host.log"; echo "the Fake Host did not start"; exit 1; }

dark false
HOME="$home" LUMEN_LOG=info "$lumen" >"$out/lumen.log" 2>&1 &
pid=$!
for _ in $(seq 1 60); do ax 'return size of window 1' >/dev/null 2>&1 && break; sleep 0.5; done
ax "set frontmost to true
set position of window 1 to {$x, $y}
set size of window 1 to {$w, $h}"
sleep 6 # it has looked for its Hosts by then
echo "        window: $(ax 'return (position of window 1) & (size of window 1)')"
window="$("$home/window-id" "$pid")"
[ "$window" != 0 ] || { echo "lumen has no window on the screen"; exit 1; }

# Two Hosts are at 82 and 106; the settings follow at 230, 254, 278 and 302.
shot 01-list
"$keys" "click:$(at 100 106)"; shot 02-second-host
"$keys" tap:126; shot 03-arrow-up
"$keys" "click:$(at 100 230)"; shot 04-stream-settings
"$keys" "click:$(at 100 254)"; shot 05-keys
"$keys" "click:$(at 100 278)"; shot 06-clipboard
"$keys" "click:$(at 100 302)"; shot 07-finding-computers
"$keys" "click:$(at 25 22)"; shot 08-add-a-computer
"$keys" tap:53; shot 09-add-closed
"$keys" "click:$(at 100 82)"; shot 10-first-host
"$keys" "click:$(at 57 $((h - title - 13)))"; shot 11-forget
"$keys" tap:53; shot 12-forget-closed
dark true; shot 13-dark-host
"$keys" "click:$(at 100 230)"; shot 14-dark-stream-settings
dark false; shot 15-light-again
"$keys" "click:$(at $((w - 90)) 22)" type:studio; shot 16-search
"$keys" "doubleclick:$(at 100 82)"
sleep 6
shot 17-double-click

if kill -0 "$pid" 2>/dev/null; then echo "ok      lumen is still open"; kill "$pid"; else echo "FAILED  lumen exited"; bad=1; fi
wait "$pid" 2>/dev/null || true
pid=""
touch "$out/host/stop"
if wait "$host"; then echo "ok      the double click started a Stream"; else echo "FAILED  no Stream"; bad=1; fi
host=""
grep -a 'frames' "$out/host.log" || true
rm -r "$out/host" # the Fake Host's keys: never in the artifact
[ "$bad" = 0 ] || { cat "$out/lumen.log"; exit 1; }
echo "all passed"
