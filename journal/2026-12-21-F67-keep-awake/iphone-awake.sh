#!/usr/bin/env bash
# F67's iPhone check, by an agent that may use the phone: with Auto-Lock at 1 minute, a Stream untouched for 185 s
# stays on screen, and the Host list left untouched after it locks. (The rig phone's own Auto-Lock is Never, under
# which any Stream passes.) It puts Auto-Lock back to Never, and touches the phone and the Test host only while it
# holds the phone's lock. Build and sign first:
#   IPHONE_ME=F67 scripts/iphone-check.sh build; IPHONE_ME=F67 scripts/iphone-check.sh sign
#   TEST_HOST_BIND=<LAN address> journal/2026-12-21-F67-keep-awake/iphone-awake.sh     (about 7 minutes;
#   PAIRED=1 skips the install and pairing of an earlier run)
export IPHONE_ME="${IPHONE_ME:-F67}"
. "$(dirname "${BASH_SOURCE[0]}")/../../scripts/iphone-check.sh"
W=http://127.0.0.1:8100
mine() { [ "$(cat "${XDG_RUNTIME_DIR:-/tmp}/ifizbox-15-ui.lock/owner" 2>/dev/null)" = "$me" ]; }
need_lock() { mine || fail "this task does not hold the iPhone's lock any more"; }
element() { # the first element matching predicate $1
  wda -X POST "$W/session/$(wda_sid)/element" -H 'Content-Type: application/json' \
    -d "{\"using\":\"predicate string\",\"value\":\"$1\"}" |
    python3 -c 'import json,sys; print(json.load(sys.stdin)["value"].get("ELEMENT",""))'
}
click() { wda -X POST "$W/session/$(wda_sid)/element/$(element "$1")/click" -d '{}' >/dev/null; }
quit() {
  wda -X POST "$W/session/$(wda_sid)/wda/apps/terminate" -H 'Content-Type: application/json' \
    -d "{\"bundleId\":\"$1\"}" >/dev/null
}
autolock() { # sets Auto-Lock to $1 in Settings, and fails unless Settings then shows it
  local i
  need_lock
  u wake
  quit com.apple.Preferences
  u launch com.apple.Preferences; sleep 2
  for i in 1 2 3; do
    u source | grep -q 'Display &amp;' && break
    u swipe 589 1900 589 900 0.4; sleep 1
  done
  click "label BEGINSWITH 'Display &' AND visible == 1"; sleep 2
  click "name == 'AUTOLOCK'"; sleep 2
  click "label == '$1' AND visible == 1"; sleep 1
  click "type == 'XCUIElementTypeButton' AND (name == 'BackButton' OR label BEGINSWITH 'Display')"; sleep 2
  u source | grep -q "label=\"Auto-Lock, $1\"" || { echo "Auto-Lock is not \"$1\"" >&2; return 1; }
  say "Auto-Lock: $1"
}
locked() { wda "$W/wda/locked" | python3 -c 'import json,sys; print(json.load(sys.stdin)["value"])'; }
finish() {
  if mine; then
    [ -z "$changed" ] || autolock Never || echo "PUT AUTO-LOCK BACK TO NEVER BY HAND" >&2
    "$here/test-host/down.sh" >/dev/null 2>&1
  else
    echo "the lock is not ours any more: phone (Auto-Lock changed: ${changed:-no}) and Test host left alone" >&2
  fi
  on_exit # the device log, and the phone's lock
}
changed=""
"$ui" lock "$me" || exit 75
cleanup+=('"$ui" unlock "$me"')
trap finish EXIT
set -e
host
[ "${PAIRED:-0}" = 1 ] || phone # installs lumen, pairs and streams; PAIRED=1: an earlier run did
quit "$bundle"
changed=yes
autolock "1 minute"
device_log_start
launch_logged; sleep 4
xy="$(wait_word lumen-test-host)"; tap ${xy% *} ${xy#* }
sleep 5; need_lock; shot 20-awake-stream
say "Stream untouched from $(date +%T)"
sleep 185
need_lock; l="$(locked)"; say "$(date +%T) locked: $l"; shot 21-awake-after
[ "$l" = False ] || fail "the phone locked during the Stream"
u swipe 2 1200 500 1200 0.3; sleep 2; shot 22-awake-menu
xy="$(ocr "$shots/22-awake-menu.png" find End)"; [ -n "$xy" ] || fail "no End Stream in the edge menu"
tap ${xy% *} ${xy#* }; sleep 2; shot 23-awake-hosts
say "Host list untouched from $(date +%T)"
for _ in $(seq 1 12); do
  sleep 8; need_lock; l="$(locked)"; echo "   $(date +%T) locked: $l"
  [ "$l" = False ] || break
done
[ "$l" = True ] || fail "the phone did not lock on the Host list"
say "PASS"
