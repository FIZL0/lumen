#!/usr/bin/env bash
# Live check of lumen on the iPhone 15 Pro, end to end over Tailscale (or the LAN, with TEST_HOST_BIND).
# See docs/iphone.md.
# A person runs it (or an agent that holds the phone); it is never part of the test gate.
#
# Usage: scripts/iphone-check.sh [build|sign|host|phone|all]   (default: all)
#   build  copy the source to the Mac (ssh mba), build the iOS app there, bring Lumen.ipa back; when the Mac
#          does not answer, build it on this machine with scripts/build-ios-linux.sh
#   sign   sign it for the phone with the team's ad hoc profile (zsign), as com.ryha.lumen
#   host   start the virtual test host, reachable at this machine's Tailscale address
#   phone  install, launch, add the Host, pair, stream, tap and type, take screenshots
#   all    the four in order, then stop the test host
#
# Exit status 0 when every step passed: the Stream showed a changing desktop for 10 s and the Host
# decoded the string typed on the phone's soft keyboard. Screenshots go to target/iphone-check/shots/.
#
# Settings (environment):
#   LUMEN_MAC        ssh name of the Mac with Xcode (default mba)
#   LUMEN_MAC_DIR    build folder on the Mac, kept between runs for a faster build (default lumen-iphone-check)
#   IPHONE_UI        the phone driver, iFizBox's tools/ui-15.sh (default ~/repos/iFizBox/tools/ui-15.sh);
#                    it holds the phone's lock, starts go-ios and WebDriverAgent, taps, types and shoots
#   IPHONE_ME        the task the phone's lock is held for (default iphone-check); the lock says lumen-<it>
#   SIGNING_DIR      folder with adhoc.mobileprovision, cert.p12, p12-password.txt (default ~/sync/default/signing)
#   ZSIGN            the zsign binary (default ~/.local/share/ifizbox-rig/zsign)
#   TEST_HOST_BIND   the address the phone reaches the Host at (default: this machine's Tailscale IPv4)
#   TEST_HOST_NAME   the test host's container (default lumen-test-host). One of that name started from another
#                    worktree is never touched: the host step refuses, and says how to start one beside it
#   TEST_HOST_PORT   the test host's base port (default 57989; up.sh reads it), for one beside another
#   KEEP_HOST=1      leave the test host running after `all`
#   LUMEN_LOG        lumen's log level on the phone (default debug); its lines go to target/iphone-check/lumen.log
#   TEST_HOST_ENCODER=vaapi  the test host encodes on this machine's GPU, which also offers HEVC and AV1
#                    (docs/test-host.md); up.sh reads it
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/iphone-check"
shots="$out/shots"
mac="${LUMEN_MAC:-mba}"
mac_dir="${LUMEN_MAC_DIR:-lumen-iphone-check}"
ui="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
# Task ids repeat between projects, and a session gives back the locks under its own id: name the project too.
me="lumen-${IPHONE_ME:-iphone-check}"
signing="${SIGNING_DIR:-$HOME/sync/default/signing}"
zsign="${ZSIGN:-$HOME/.local/share/ifizbox-rig/zsign}"
bundle=com.ryha.lumen
team=S8NFX3A2LT
host_name="${TEST_HOST_NAME:-lumen-test-host}"
# The string typed on the phone; Sunshine's debug log must show it as one unicode text packet each.
typed="lumen-iphone-$(date +%H%M%S)"

say() { echo "== $*"; }
fail() {
  echo "FAIL: $*" >&2
  lock_note
  exit 1
}
lock_note() {
  # Its lock given back under it, the phone was driven by someone else: Home, lumen closed, the screen off (B87).
  if [ -n "$phone_locked" ] && [ "$("$ui" state 2>/dev/null | head -n 1)" != "$me" ]; then
    echo "  $me no longer holds the phone's lock: another session took the phone during the run" >&2
  fi
}
phone_locked=
# phone_lock: take the phone's lock, with no runner slot on it. iFizBox's runner gives back every lock marked with the
# slot number of a session that ended, and lumen's slots have the same numbers: it closed lumen in mid-Stream (B87).
phone_lock() { AGENT_SLOT='' "$ui" lock "$me" && phone_locked=1; }
mkdir -p "$out" "$shots"

# mac_answers: the Mac takes an ssh login within 10 s (it is off or away for days at a time).
mac_answers() { ssh -o BatchMode=yes -o ConnectTimeout=10 "$mac" true 2>/dev/null; }

build() {
  if ! mac_answers; then
    say "$mac does not answer: building the iOS app here, on Linux"
    IOS_BUNDLE_ID="$bundle" "$here/build-ios-linux.sh" "$out/Lumen.ipa" >"$out/build-linux.log" 2>&1 ||
      { tail -n 20 "$out/build-linux.log" >&2; fail "the iOS build on Linux failed ($out/build-linux.log)"; }
    say "built $out/Lumen.ipa"
    return 0
  fi
  say "copying the source to $mac:$mac_dir"
  ssh "$mac" "mkdir -p '$mac_dir'"
  rsync -a --delete --exclude /target --exclude /ref --exclude /.git --exclude /.runner \
    --exclude /scripts/test-host/state --exclude /ios/Lumen.xcodeproj --exclude /ios/Sources/Info.plist \
    --exclude /ios/build "$root/" "$mac:$mac_dir/"
  say "building the iOS app on $mac (a few minutes)"
  # caffeinate: the Mac sleeps in the middle of a long build otherwise (F32's journal).
  ssh "$mac" "cd '$mac_dir/ios' && export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer &&
    ~/xcodegen/xcodegen/bin/xcodegen generate --quiet &&
    caffeinate -i xcodebuild -quiet -project Lumen.xcodeproj -scheme Lumen -configuration Release \
      -sdk iphoneos -destination generic/platform=iOS -derivedDataPath build/dd \
      CODE_SIGNING_ALLOWED=NO PRODUCT_BUNDLE_IDENTIFIER=$bundle build &&
    rm -rf build/ipa && mkdir -p build/ipa/Payload &&
    cp -R build/dd/Build/Products/Release-iphoneos/Lumen.app build/ipa/Payload/ &&
    cd build/ipa && rm -f ../Lumen.ipa && zip -qr ../Lumen.ipa Payload" ||
    fail "the iOS build on $mac failed"
  scp -q "$mac:$mac_dir/ios/build/Lumen.ipa" "$out/Lumen.ipa"
  say "built $out/Lumen.ipa"
}

sign() {
  [ -f "$out/Lumen.ipa" ] || fail "no $out/Lumen.ipa: run the build step first"
  local profile="$signing/adhoc.mobileprovision" tmp
  [ -f "$profile" ] || fail "no ad hoc profile at $profile"
  tmp="$(mktemp -d)"
  # The key never leaves this folder, which only this user can read, and is deleted at once.
  chmod 700 "$tmp"
  openssl pkcs12 -in "$signing/cert.p12" -passin "file:$signing/p12-password.txt" -nodes -out "$tmp/id.pem" \
    2>/dev/null || { rm -rf "$tmp"; fail "could not read $signing/cert.p12"; }
  # The profile's App ID is com.ryha.*: the app's own entitlements name com.ryha.lumen.
  openssl smime -inform der -verify -noverify -in "$profile" 2>/dev/null | python3 -c '
import plistlib, sys
p = plistlib.loads(sys.stdin.buffer.read())
team, app = sys.argv[1], sys.argv[2]
e = {"application-identifier": team + "." + app, "com.apple.developer.team-identifier": team,
     "keychain-access-groups": [team + "." + app], "get-task-allow": False}
assert p["Entitlements"]["application-identifier"] in (team + ".*", team + ".com.ryha.*")
sys.stdout.buffer.write(plistlib.dumps(e))' "$team" "$bundle" >"$tmp/ent.plist" ||
    { rm -rf "$tmp"; fail "the profile does not cover $bundle"; }
  "$zsign" -q -z 1 -k "$tmp/id.pem" -c "$tmp/id.pem" -m "$profile" -e "$tmp/ent.plist" -b "$bundle" \
    -o "$out/Lumen-signed.ipa" "$out/Lumen.ipa" >/dev/null || { rm -rf "$tmp"; fail "zsign failed"; }
  rm -rf "$tmp"
  say "signed $out/Lumen-signed.ipa"
}

# host_state: the folder the running test host keeps its state in, which names the worktree that started it.
host_state() {
  docker container inspect -f '{{range .Mounts}}{{if eq .Destination "/state"}}{{.Source}}{{end}}{{end}}' "$host_name"
}
host_is_ours() {
  local state
  state="$(host_state 2>/dev/null)" && [ -n "$state" ] &&
    [ "$(realpath -m "$state")" = "$(realpath -m "$here/test-host/state")" ]
}
# host_down: remove the test host, but only one this worktree started: another task may have its own by now.
host_down() {
  if host_is_ours; then TEST_HOST_NAME="$host_name" "$here/test-host/down.sh" >/dev/null; fi
}
# host_log SINCE: the test host's log from SINCE (seconds since the epoch) on.
host_log() { docker logs --since "$1" "$host_name" 2>&1; }
# host_input SINCE: the pointer, button and key packets in it. Sunshine's debug log has "--begin <kind> packet--",
# the fields one per line, "--end <kind> packet--".
host_input() {
  host_log "$1" |
    sed -n '/--begin \(relative mouse move\|absolute mouse move\|mouse button\|unicode\|keyboard\) packet--/,/--end .* packet--/p'
}
# pointer_moves: how many pointer moves are in the host_input lines on stdin. Trackpad mode sends absolute positions
# (B98), and relative moves only before the Stream's size is known.
pointer_moves() { grep -c -- '--begin \(relative\|absolute\) mouse move packet--' || true; }

host() {
  local bind="${TEST_HOST_BIND:-$(tailscale ip -4 | head -1)}"
  [ -n "$bind" ] || fail "no Tailscale address on this machine"
  if docker container inspect "$host_name" >/dev/null 2>&1; then
    if ! host_is_ours; then
      echo "The container $host_name was not started from this worktree (its state: $(host_state))." >&2
      echo "  Another task may be using it, so it is left alone. Wait until it is gone, or start one beside it:" >&2
      echo "  set TEST_HOST_NAME and TEST_HOST_PORT to a free name and base port, for every step (docs/iphone.md)." >&2
      fail "$host_name belongs to another worktree"
    fi
    say "the test host is already running; restarting it to publish on $bind"
    host_down
  fi
  TEST_HOST_BIND="$bind" TEST_HOST_LOG_LEVEL=debug "$here/test-host/up.sh"
  echo "$bind" >"$out/host-address"
  # This machine reaches its own addresses past the firewall: ask another one (the Mac) instead.
  local port
  port="$(sed -n 's/^TEST_HOST_PORT=//p' "$here/test-host/state/host.env")"
  if ! mac_answers; then
    say "$mac does not answer: not checked that another machine reaches the test host at $bind:$port"
    return 0
  fi
  if ssh -o ConnectTimeout=10 "$mac" "curl -fs -m 8 -o /dev/null http://$bind:$port/serverinfo"; then
    say "$mac reaches the test host at $bind:$port"
  else
    echo "$mac cannot reach the test host at $bind:$port, so the phone likely cannot either." >&2
    echo "  A firewall on this machine may drop it: ufw with ufw-docker drops new connections to" >&2
    echo "  containers from anything but private LAN ranges, Tailscale's 100.64.0.0/10 included." >&2
    echo "  docs/iphone.md says how to open the test host's ports to Tailscale." >&2
    fail "the test host is not reachable at $bind:$port"
  fi
}

# ---- the phone: coordinates are screenshot pixels, 1179x2556 upright (ui-15.sh divides by 3) ----
rig="${IFIZBOX_15_RIG:-$HOME/.local/share/ifizbox-rig}"
udid="${IFIZBOX_15_UDID:-00008130-0018450C3661001C}"
u() {
  "$ui" "$me" "$@" && return 0
  local r=$?
  lock_note
  return "$r"
}
# Screenshots straight into lumen's folder (ui-15.sh's own `shot` writes into iFizBox's tree). go-ios reads
# its pairing identity from the folder it runs in, hence the cd.
shot() {
  (cd "$rig" && timeout 30 ios --udid="$udid" screenshot --output="$shots/$1.png" >/dev/null 2>&1) ||
    fail "screenshot $1 failed"
  echo "   shot $shots/$1.png"
}

# egui draws lumen's UI itself, so WebDriverAgent sees no elements in it: words are found on screenshots.
# ocr PNG find WORD [N]: the centre "x y" (screenshot pixels) of the Nth (default 1st, top to bottom) match.
# ocr PNG line Y [X]: the one line of text at height Y, right of X when given (a text field's contents).
# ocr PNG pin: the four-digit pairing PIN, the tallest run of digits on the screen.
ocr() {
  python3 - "$@" <<'PY'
import csv, io, re, subprocess, sys
from PIL import Image, ImageOps
png, mode = sys.argv[1], sys.argv[2]
img = ImageOps.invert(Image.open(png).convert("L"))  # lumen's UI is light text on dark
if mode == "pin":
    # The PIN's digits (about 34 points high, in their boxes since F55) are taller than any other text:
    # take the tallest band of rows with light pixels and read it as one line of digits.
    g = Image.open(png).convert("L")
    w, h = g.size
    px = g.load()
    # A row lit across more than half the screen is one of the kit's light grey buttons, which are taller than
    # the digits (F64a).
    light = [sum(px[x, y] > 160 for x in range(0, w, 3)) for y in range(h)]
    lit = [0 < n < w / 3 / 2 for n in light]
    best, start = (0, 0), None
    for y, on in enumerate(lit + [False]):
        if on and start is None:
            start = y
        elif not on and start is not None:
            best = max(best, (y - start, start))
            start = None
    height, top = best
    if height < 80:
        sys.exit(0)
    # Black on white, scaled to 100 px high (the digits are about 102 px on screen): tesseract misreads digits drawn this big (7469 as 7409).
    # (with a margin of 60 px: a tight crop loses digits, 20 px read 0499 as 499)
    band = g.crop((0, top - 60, w, top + height + 60)).point(lambda v: 0 if v > 128 else 255)
    k = 100 / band.height
    band = band.resize((round(band.width * k), 100))
    buf = io.BytesIO(); band.save(buf, "PNG")
    text = subprocess.run(["tesseract", "stdin", "stdout", "--psm", "8", "-c", "tessedit_char_whitelist=0123456789"],
                          input=buf.getvalue(), capture_output=True, check=True).stdout.decode()
    m = re.search(r"\d{4}", text.replace(" ", ""))
    if m:
        print(m.group(0))
    sys.exit(0)
if mode == "line":
    # one line of text (a text field: the whole-screen pass skips text inside a box), 70 px high
    y, x = int(sys.argv[3]), int(sys.argv[4]) if len(sys.argv) > 4 else 0
    buf = io.BytesIO(); img.crop((x, y - 35, img.width, y + 35)).save(buf, "PNG")
    print(subprocess.run(["tesseract", "stdin", "stdout", "--psm", "7"], input=buf.getvalue(),
                         capture_output=True, check=True).stdout.decode().strip())
    sys.exit(0)
def words_in(picture):
    buf = io.BytesIO(); picture.save(buf, "PNG")
    tsv = subprocess.run(["tesseract", "stdin", "stdout", "--psm", "11", "tsv"], input=buf.getvalue(),
                         capture_output=True, check=True).stdout.decode()
    return [r for r in csv.DictReader(io.StringIO(tsv), delimiter="\t", quoting=csv.QUOTE_NONE)
            if r.get("text", "").strip() and float(r.get("conf", -1)) > 30]
words = words_in(img)
# tesseract misses the white words on the kit's glossy buttons (F64a): a second pass sees only what is near white,
# and adds the words the first did not have at that place.
def near(a, b):
    return all(abs(int(a[k]) - int(b[k])) < 20 for k in ("left", "top"))
words += [r for r in words_in(img.point(lambda v: 0 if v < 40 else 255)) if not any(near(r, w) for w in words)]
words.sort(key=lambda r: (int(r["top"]), int(r["left"])))
if mode == "find":
    want, n = sys.argv[3], int(sys.argv[4]) if len(sys.argv) > 4 else 1
    hits = [r for r in words if r["text"].strip(".,:;…") == want]
    if len(hits) >= n:
        r = hits[n - 1]
        print(int(r["left"]) + int(r["width"]) // 2, int(r["top"]) + int(r["height"]) // 2)
PY
}
# wait_word WORD [N]: wait up to 20 s for WORD on the screen; prints "x y"
wait_word() {
  local at i
  for i in $(seq 1 10); do
    shot _find >/dev/null
    at="$(ocr "$shots/_find.png" find "$@")"
    [ -n "$at" ] && { echo "$at"; return 0; }
    sleep 2
  done
  fail "\"$1\" never showed on the phone (last screen: $shots/_find.png)"
}
# WebDriverAgent's own endpoints (ui-15.sh started it): accept a system alert, if one is up.
wda() { curl -s -m 30 "$@"; }
wda_sid() {
  wda http://127.0.0.1:8100/status | python3 -c 'import json,sys; print(json.load(sys.stdin).get("sessionId") or "")'
}
# wda_session: the session's id, for every call under /session/<id>. A WebDriverAgent that was started again in mid-run
# answers with no session (T196), so open one then; that launches nothing. Fails, and says so, when there is none.
wda_session() {
  local sid
  sid="$(wda_sid 2>/dev/null)" || { u up >&2 && sid="$(wda_sid 2>/dev/null)"; } || sid=
  [ -n "$sid" ] || sid="$(wda -X POST -H 'Content-Type: application/json' -d '{"capabilities":{}}' \
    http://127.0.0.1:8100/session |
    python3 -c 'import json,sys; print(json.load(sys.stdin).get("sessionId") or "")' 2>/dev/null)" || sid=
  [ -n "$sid" ] || { echo "   WebDriverAgent gave no session" >&2; return 1; }
  echo "$sid"
}
alert_accept() {
  local sid
  sid="$(wda_session)" || return 0
  wda -X POST -H 'Content-Type: application/json' -d '{"name":"Allow"}' \
    "http://127.0.0.1:8100/session/$sid/alert/accept" >/dev/null || true
}
# local_network_accept: accept iOS's Local Network prompt if it is up; fails when it is not. It comes seconds after
# the launch, or only later (T182). Any other alert is left up, for the screenshots to show.
local_network_accept() {
  local sid
  sid="$(wda_session)" || return 1
  wda "http://127.0.0.1:8100/session/$sid/alert/text" | grep -qi 'local network' || return 1
  say "accepting the Local Network prompt"
  alert_accept
  sleep 1  # it fades out
}
# launch_logged: start lumen with LUMEN_LOG (default debug) in its environment, which a tap on its icon
# cannot give, through WebDriverAgent's app launch; ui-15.sh's own launch only brings the app forward.
launch_logged() {
  local sid level="${LUMEN_LOG:-debug}" res
  sid="$(wda_session)" || sid=
  res=
  [ -z "$sid" ] || res="$(wda -X POST -H 'Content-Type: application/json' \
    "http://127.0.0.1:8100/session/$sid/wda/apps/launch" \
    -d "{\"bundleId\":\"$bundle\",\"environment\":{\"LUMEN_LOG\":\"$level\"}}")" || res=
  if [[ "$res" == *'"error"'* || -z "$res" ]]; then
    echo "   WebDriverAgent could not launch lumen with LUMEN_LOG=$level; launching it plainly (log at warn)" >&2
    log_note=" (at warn only: WebDriverAgent could not set LUMEN_LOG)"
    u launch "$bundle"
  fi
}
log_note=
# The device log, streamed over USB while the phone step runs, into $out/device.log; lumen's own lines
# (syslog(3) from the Lumen process, shell/mobile.rs) go to $out/lumen.log when the step ends.
device_log_start() {
  (cd "$rig" && exec ios --udid="$udid" syslog --nojson >"$out/device.log" 2>/dev/null) &
  device_log_pid=$!
  cleanup+=('device_log_stop')
}
device_log_stop() {
  [ -n "${device_log_pid:-}" ] || return 0
  kill "$device_log_pid" 2>/dev/null || true
  wait "$device_log_pid" 2>/dev/null || true
  device_log_pid=
  grep -a -E ' Lumen(\([^)]*\))?\[[0-9]+\]' "$out/device.log" >"$out/lumen.log" || true
  say "lumen's log: $(wc -l <"$out/lumen.log") lines in $out/lumen.log (the whole device log: $out/device.log)"
}
# tap X Y: a finger held 250 ms (ui-15.sh's tap holds 80 ms). egui misses a tap whose press and release
# land in one frame: winit's touch end also takes the pointer away, so the release has no widget under it.
tap() {
  local sid
  sid="$(wda_session)" || return 1
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$sid/actions" -d "{\"actions\":[
    {\"type\":\"pointer\",\"id\":\"f\",\"parameters\":{\"pointerType\":\"touch\"},\"actions\":[
    {\"type\":\"pointerMove\",\"duration\":0,\"x\":$(($1 / 3)),\"y\":$(($2 / 3))},{\"type\":\"pointerDown\"},
    {\"type\":\"pause\",\"duration\":250},{\"type\":\"pointerUp\"}]}]}" >/dev/null
}

phone() {
  [ -f "$out/Lumen-signed.ipa" ] || fail "no signed IPA: run the build and sign steps first"
  [ -f "$out/host-address" ] || fail "no test host: run the host step first"
  local addr port
  addr="$(cat "$out/host-address")"
  # shellcheck disable=SC1091
  . "$here/test-host/state/host.env"
  port="$TEST_HOST_PORT"
  phone_lock || fail "the iPhone is in use by another task"
  cleanup+=('"$ui" unlock "$me"')
  u wake
  say "installing lumen (a fresh install: no saved Hosts, no pairing)"
  (cd "$rig" && timeout 60 ios --udid="$udid" uninstall "$bundle" >/dev/null 2>&1) || true
  u install "$out/Lumen-signed.ipa" --as-is
  device_log_start
  launch_logged
  sleep 3
  alert_accept  # "Allow lumen to find devices on local networks?"
  sleep 4       # Host discovery settles, and the Hosts screen with it
  shot 01-hosts

  say "adding the Host at $addr:$port"
  local xy x y i
  # "Add by address" at the end of the Host list opens the Add a computer sheet, its field already
  # holding the keyboard; while it does, the sheet sits at the top of the screen.
  xy="$(wait_word Add)"
  tap ${xy% *} ${xy#* }
  sleep 2                # the first soft keyboard of a launch takes a moment
  xy="$(wait_word Address)"; x="${xy% *}"; y="${xy#* }"
  for i in 1 2 3; do
    # The Address field, in one row with its label and right of it. Taken already on the first try.
    [ $i = 1 ] || { tap 588 "$y"; sleep 1; }
    # Backspaces first: what an earlier try left in the field.
    [ $i = 1 ] || u type "$(printf '\b%.0s' $(seq 1 60))"
    u type "$addr:$port"
    sleep 1
    shot _typed
    # Read past the label, which ends 34 points right of its middle.
    [ "$(ocr "$shots/_typed.png" line "$y" $((x + 123)) | tr -d ' |')" = "$addr:$port" ] && break
    [ $i -lt 3 ] || fail "the Address field did not take the typed address ($shots/_typed.png)"
  done
  shot 02-address-typed

  say "pairing"
  local since pin=
  since="$(date +%s)"
  # The sheet's Pair button, under the field. (A tap beside the sheet would close it.) A row's dimmed Pair
  # behind the sheet, if the Host was found nearby, is lower on the screen: the first Pair is the button.
  xy="$(wait_word Pair)"
  for i in $(seq 1 12); do
    # (again) when the Hosts screen is still up after 6 s
    if [ $((i % 4)) = 1 ] && { [ $i = 1 ] || [ -n "$(ocr "$shots/03-pin.png" find Address)" ]; }; then
      tap ${xy% *} ${xy#* }
    fi
    sleep 1.5
    shot 03-pin
    pin="$(ocr "$shots/03-pin.png" pin)"
    [ -n "$pin" ] && break
  done
  [ -n "$pin" ] || fail "no pairing PIN on the phone ($shots/03-pin.png)"
  echo "   PIN on the phone: $pin"
  "$here/test-host/pin.sh" "$pin" >/dev/null || fail "the test host refused the PIN"
  wait_word Paired >/dev/null  # "Paired with lumen-test-host"
  # The new Host's row is online right after Pairing, under My computers: a tap on its name connects.
  # The second "lumen-test-host": the first is in the "Paired with lumen-test-host" message above the list.
  # A late Local Network prompt covers the list and would take the tap: after each look, accept it if it is up and
  # look again, so the tap comes only right after a look with no prompt.
  for i in $(seq 1 10); do
    shot 04-paired
    xy="$(ocr "$shots/04-paired.png" find lumen-test-host 2)"
    if local_network_accept; then xy=; continue; fi
    [ -z "$xy" ] || break
    sleep 2
  done
  [ -n "$xy" ] || fail "the new Host's row never showed under My computers ($shots/04-paired.png)"

  say "streaming the desktop for 10 s"
  tap ${xy% *} ${xy#* }
  sleep 4
  shot _find
  [ -z "$(ocr "$shots/_find.png" find computers)" ] || fail "Connect did not start a Stream ($shots/_find.png)"
  shot 05-stream-start
  sleep 10
  shot 06-stream-10s
  python3 - "$shots/05-stream-start.png" "$shots/06-stream-10s.png" <<'PY' || fail "the Stream did not show a live desktop"
import sys
from PIL import Image, ImageChops, ImageStat
a, b = (Image.open(p).convert("L") for p in sys.argv[1:3])
spread = ImageStat.Stat(b).stddev[0]
changed = ImageChops.difference(a, b).getbbox()
print(f"   picture spread {spread:.1f}, changed area {changed}")
# a desktop (not a black or flat screen) whose clock moved in those 10 s
sys.exit(0 if spread > 10 and changed else 1)
PY

  say "trackpad: drag the pointer, tap to click"
  # Moves count from here: lumen also sends one position by itself when the Stream shows (B98).
  local dragged
  dragged="$(date +%s)"
  u swipe 400 1500 800 1300 0.6
  # A short tap on purpose: the Trackpad mode recogniser takes it (not egui), and a long hold would be a drag.
  u tap 589 1300
  sleep 1

  say "keyboard toolbar: show the soft keyboard and type \"$typed\""
  # The keyboard button (F74): the right end of the Keyboard toolbar, docked above the home indicator
  # (34 points), upright: 22 points in from the right edge and up from the row's bottom.
  tap 1113 2388
  sleep 2
  shot 07-keyboard
  u type "$typed"
  sleep 2
  shot 08-typed

  say "what the Host decoded"
  host_input "$since" >"$out/host-input.log" || true
  local moves clicks text
  moves="$(host_input "$dragged" | pointer_moves || true)"
  clicks="$(grep -c -- "--begin mouse button packet--" "$out/host-input.log" || true)"
  # The soft keyboard sends ASCII as US-layout key presses (B11) and only other characters as unicode
  # packets; join both back up in order. A key press is keyAction 3; its keyCode's low byte is the Windows
  # virtual key, shifted by the Shift modifier (0x01) or a held Shift key.
  text="$(awk '
    BEGIN {
      lo = "abcdefghijklmnopqrstuvwxyz"; up = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
      dig = "0123456789"; sdig = ")!@#$%^&*("; hex = "0123456789ABCDEF"
      split("BA BB BC BD BE BF C0 DB DC DD DE", vk, " ")
      split("; = , - . / ` [ \\ ] \047", pl, " ")
      split(": + < _ > ? ~ { | } \"", sh, " ")
      for (i in vk) { plain[vk[i]] = pl[i]; shifted[vk[i]] = sh[i] }
    }
    /--begin keyboard packet--/ { kb = 1; act = ""; code = ""; mods = 0; next }
    kb && /^keyAction \[/ { act = substr($2, 2, 8) + 0 }
    kb && /^keyCode \[/ { code = toupper(substr($2, length($2) - 2, 2)) }
    kb && /^modifiers \[/ { mods = toupper(substr($2, 2, 2)) }
    kb && /--end keyboard packet--/ {
      kb = 0
      if (code == "10" || code == "A0" || code == "A1") { held = (act == 3); next }
      if (act != 3) next
      s = (held || mods ~ /[13579BDF]$/)
      if (code ~ /^(4[1-9A-F]|5[0-9A])$/) {
        n = (index(hex, substr(code, 1, 1)) - 1) * 16 + index(hex, substr(code, 2, 1)) - 1 - 64
        printf "%s", substr(s ? up : lo, n, 1)
      } else if (code ~ /^3[0-9]$/) {
        n = substr(code, 2, 1) + 1
        printf "%s", substr(s ? sdig : dig, n, 1)
      } else if (code == "20") printf " "
      else if (code in plain) printf "%s", (s ? shifted[code] : plain[code])
      next
    }
    /^text \[.*\]$/ { t = $0; sub(/^text \[/, "", t); sub(/\]$/, "", t); printf "%s", t }
  ' "$out/host-input.log")"
  echo "   pointer moves $moves, button events $clicks, text \"$text\""
  [ "$moves" -gt 0 ] || fail "the Host saw no pointer move from the trackpad"
  [ "$clicks" -gt 0 ] || fail "the Host saw no click from the trackpad"
  [[ "$text" == *"$typed"* ]] || fail "the Host did not get \"$typed\" from the soft keyboard (got \"$text\")"
  rm -f "$shots/_find.png" "$shots/_typed.png"
  device_log_stop
  say "PASS: screenshots in $shots, the Host's input log in $out/host-input.log, lumen's in $out/lumen.log$log_note"
}

# What to undo on exit, last first: the phone's lock, the test host.
cleanup=()
on_exit() {
  local i
  for ((i = ${#cleanup[@]} - 1; i >= 0; i--)); do eval "${cleanup[i]}" || true; done
}
trap on_exit EXIT

# Sourced (`. scripts/iphone-check.sh`): only the helpers above (phone_lock, tap, shot, ocr, wait_word, u, host_log), for a
# session that drives the phone by hand while it holds the lock itself.
if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then trap - EXIT; set +euo pipefail; return 0; fi

case "${1:-all}" in
  build) build ;;
  sign) sign ;;
  host) host ;;
  phone) phone ;;
  all)
    build
    sign
    host
    [ "${KEEP_HOST:-0}" = 1 ] || cleanup+=('host_down')
    phone
    ;;
  *) echo "usage: $0 [build|sign|host|phone|all]" >&2; exit 2 ;;
esac
