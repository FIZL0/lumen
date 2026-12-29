#!/usr/bin/env bash
# The everyday tasks in lumen's window on a real macOS, with nobody at it (T194): Pairing through Add a computer,
# typing in a Stream, resizing the window during it, and the Host switched off and on during a Stream and at the Host
# list. For the CI workflow's "Everyday tasks" job (gh workflow run ci.yml -f everyday_tasks_only=true).
#
# Usage: scripts/everyday-tasks-check.sh LUMEN HOST_TEST OUT_DIR
#   HOST_TEST   the built test crates/lumen-app/tests/everyday_tasks_host.rs, which plays the Host, studio-pc
#
# On a Mac of one's own (the MacBook Air, for its Retina screen), set EVERYDAY_TASKS_OK=1: it takes the screen, the mouse
# and the keyboard for about 3 minutes. The program that runs it needs the Accessibility and Screen Recording permissions.
#
# What passed is read at the Host (paired, keys, size, frames) or as text in the window's picture. Exit status 1 when a
# task failed; a later task still runs when it can. Pictures and logs go to OUT_DIR. lumen gets a throwaway HOME.
set -euo pipefail
[ -n "${CI:-}${EVERYDAY_TASKS_OK:-}" ] ||
  { echo "everyday-tasks-check: it takes the screen, the mouse and the keyboard; set EVERYDAY_TASKS_OK=1" >&2; exit 1; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
full() { echo "$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; }
lumen="$(full "$1")"
host_test="$(full "$2")"
mkdir -p "$3"
out="$(cd "$3" && pwd)"
home="$(mktemp -d)"
dir="$home/host" # the Fake Host's orders and state; its keys and PINs never go to OUT_DIR
config="$home/Library/Application Support/lumen"
mkdir -p "$dir" "$config"
printf '[settings]\naudio = false\ndiscover_lan = false\ndiscover_tailscale = false\n' >"$config/lumen.toml"

pid="" host="" bad=0
trap 'for p in $pid $host; do kill "$p" 2>/dev/null || true; done; rm -rf "$home"' EXIT

# The window, title bar included, in points. The title bar is 32 high on macOS 26.
x=60 y=40 w=900 h=640 title=32
at() { echo "$((x + $1)),$((y + title + $2))"; } # a place in lumen's own part of the window

# --- macOS: what a dry run on another system replaces, down to the next such line
swiftc -O -o "$home/keys" "$here/mac-check/keys.swift"
swiftc -O -o "$home/window-id" "$here/mac-check/window-id.swift"
swiftc -O -o "$home/read-text" "$here/mac-check/read-text.swift"
ax() { osascript -e "tell application \"System Events\" to tell (first process whose unix id is $pid)" -e "$1" -e "end tell"; }
keys() { "$home/keys" "$@"; }
open_lumen() {
  HOME="$home" LUMEN_LOG=info "$lumen" >"$out/lumen.log" 2>&1 &
  pid=$!
  for _ in $(seq 1 60); do ax 'return size of window 1' >/dev/null 2>&1 && break; sleep 0.5; done
  ax 'set frontmost to true'
}
resize() { # resize W H
  w="$1" h="$2"
  ax "set position of window 1 to {$x, $y}
set size of window 1 to {$w, $h}"
  echo "        window: $(ax 'return (position of window 1) & (size of window 1)')"
}
picture() { screencapture -x -o -l "$("$home/window-id" "$pid")" "$1"; }
scale() { # pixels in a point: 2 on a Retina screen
  picture "$home/scale.png"
  echo $(($(sips -g pixelWidth "$home/scale.png" | sed -n 's/.*pixelWidth: //p') / w))
}
words() { picture "$home/words.png" && "$home/read-text" "$home/words.png"; }
read_pin() { picture "$home/pin.png" && "$home/read-text" "$home/pin.png" pin "$w"; }
# --- end of macOS

pass() { echo "ok      $1"; }
failed() { echo "FAILED  $1"; bad=1; }
shot() { sleep 1; picture "$out/$1.png"; }
state() { sed -n "s/^$1=//p" "$dir/state"; }
order() { # order WORDS: gives the Host an order and waits until it is done
  echo "$*" >"$dir/order.part"
  mv "$dir/order.part" "$dir/do"
  for _ in $(seq 1 150); do [ -e "$dir/do" ] || { sleep 0.3; return 0; }; sleep 0.1; done
  echo "the Fake Host did not do: $1"; cat "$out/host.log"; exit 1
}
wait_for() { # wait_for SECONDS COMMAND...: until COMMAND succeeds
  local until=$((SECONDS + $1))
  shift
  while [ "$SECONDS" -lt "$until" ]; do "$@" && return 0; sleep 0.3; done
  return 1
}
is() { [ "$(state "$1")" = "$2" ]; }
says() { grep -qi -- "$1" <<<"$(words)"; }
# Look again, then whether studio-pc is shown Offline. The button does nothing during a search, so each try clicks it.
look_again() {
  keys "click:$(at $((w - 52)) $((h - title - 13)))"
  sleep 2
  words >"$home/words.txt"
  grep -qi studio-pc "$home/words.txt" # so that an empty reading is never taken for a Host that is on
}
shown_off() { look_again && grep -qi offline "$home/words.txt"; }
shown_on() { look_again && ! grep -qi offline "$home/words.txt"; }
streams() { # an app runs and its picture moves
  is running 1 || return 1
  local before
  before="$(state frames)"
  sleep 1
  [ "$(state frames)" -gt "$before" ]
}
# Types "lumen" by its keys' places (macOS virtual key codes), and checks that the Host got them, in order.
typing() { # typing WHEN
  local before
  before="$(state keys)"
  keys tap:37 tap:32 tap:46 tap:14 tap:45
  if wait_for 5 is keys "${before}LUMEN"; then pass "typing $1: the Host got LUMEN"
  else failed "typing $1: the Host has '$(state keys)', wanted '${before}LUMEN'"; fi
}
connect() { keys "doubleclick:$(at 100 82)"; } # the first Host in the Host list
end_stream() { keys down:59 down:58 down:56 tap:2 up:56 up:58 up:59; } # Ctrl+Option+Shift+D

LUMEN_CHECK_DIR="$dir" HOME="$home" "$host_test" --ignored --nocapture >"$out/host.log" 2>&1 &
host=$!
wait_for 20 test -s "$dir/state" || { cat "$out/host.log"; echo "the Fake Host did not start"; exit 1; }
address="$(cat "$dir/ready")"
open_lumen
resize 900 640
sleep 3
shot 01-first-start

echo "== Pairing"
start_pairing() {
  keys "click:$(at 25 22)" wait:800 "type:$address" wait:300
  shot 02-add-a-computer
  keys tap:36
  wait_for 10 is waiting 1
}
start_pairing || failed "Return in Add a computer asks the Host to pair"
sleep 1
for try in 1 2 3; do
  # No picture of the PIN is kept: it goes from the window to the Host only.
  if pin="$(read_pin)"; then
    order pin "$pin"
    wait_for 10 is paired 1 && break
    echo "        try $try: the Host did not take the PIN read from the window"
  else
    echo "        try $try: the PIN could not be read"
  fi
  # Close whatever is open, and ask again.
  keys tap:53 wait:800 tap:53 wait:800
  start_pairing || true
  sleep 1
done
if is paired 1; then pass "Pairing through Add a computer, with lumen's PIN typed at the Host"
else
  failed "Pairing with lumen's PIN"
  # The other tasks need a paired Host: Apollo's one-time PIN needs nothing read from the window.
  # The sheet with the PIN is closed before the picture, which is kept.
  keys tap:53 wait:800 tap:53 wait:800
  shot 03-pairing-failed
  order one-time lumen-check
  keys "click:$(at 25 22)" wait:800 "type:$address" wait:300
  keys "click:$(at 315 155)" wait:1000
  shot 03-one-time
  keys "click:$(at 530 149)" wait:300 "type:$(cat "$dir/one-time")" tap:48 "type:lumen-check" tap:36
  if wait_for 15 is paired 1; then pass "Pairing with Apollo's one-time PIN"
  else shot 03-one-time-failed; echo "FAILED  no Pairing, so no other task can run"; exit 1; fi
fi
sleep 2
shot 04-paired
if says studio-pc; then pass "studio-pc is on the Host list"; else failed "studio-pc is not on the Host list"; fi

echo "== A Stream"
connect
if wait_for 20 streams; then pass "a double click starts a Stream at $(state size)"; else failed "no Stream"; fi
sleep 1
shot 05-stream
typing "in the Stream"

echo "== Resizing"
before="$(state size)"
resize 760 540
s="$(scale)" # a Stream has the window's size in pixels
want="$((w * s / 2 * 2))x$(((h - title) * s / 2 * 2))"
if wait_for 20 is size "$want"; then pass "the Stream follows the window: $before, then $want"
else failed "resizing: the Stream is $(state size), wanted $want"; fi
if wait_for 20 streams; then pass "the picture moves after resizing"; else failed "no picture after resizing"; fi
sleep 1
shot 06-resized
typing "after resizing"

echo "== The Host off and on, during the Stream"
order off
sleep 6
shot 07-off-in-stream
if kill -0 "$pid" 2>/dev/null; then pass "lumen is still open"; else failed "lumen exited"; exit 1; fi
order on
if wait_for 60 streams; then pass "the Stream comes back by itself"
else
  failed "the Stream did not come back by itself"
  shot 08-not-back
fi
sleep 1
shot 08-on-again
if is running 1; then typing "after the Host came back"; fi

echo "== The Host off and on, at the Host list"
end_stream
if wait_for 15 says studio-pc; then pass "Disconnect returns to the Host list"; else failed "no Host list after Disconnect"; fi
order off
if wait_for 25 shown_off; then pass "the Host that is off is shown Offline"; else failed "the Host that is off is not shown Offline"; fi
shot 09-off-in-list
order on
if wait_for 25 shown_on; then pass "the Host that is on again is no longer Offline"; else failed "still Offline"; fi
shot 10-on-in-list
connect
if wait_for 20 streams; then pass "and it Streams again"; else failed "no Stream from the Host that is on again"; fi
sleep 1
shot 11-stream-again

if kill -0 "$pid" 2>/dev/null; then pass "lumen is still open"; kill "$pid"; else failed "lumen exited"; fi
wait "$pid" 2>/dev/null || true
pid=""
order stop
wait "$host" || failed "the Fake Host failed"
host=""
[ "$bad" = 0 ] || { echo "== the end of lumen.log"; tail -n 30 "$out/lumen.log"; exit 1; }
echo "all passed"
