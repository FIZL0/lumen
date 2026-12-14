#!/usr/bin/env bash
# The iPhone 15 Pro rig's shared-tool check, for agent-runner ([run.tools.iphone15] in runner.toml).
# See docs/iphone.md, "The phone as a shared tool".
#
# Exit status, and the first output line:
#   0   free: go-ios sees the phone on USB, and WebDriverAgent answers (or is installed, and starts on first use)
#   75  busy: line 1 is who holds the phone's lock
#   69  missing: line 1 is why
#
# The lock is iFizBox's (tools/ui-15.sh): scripts/iphone-check.sh takes the same one, so lumen's and iFizBox's
# tasks never drive the phone at once. This script only reads; it takes no lock and changes nothing.
#
# Settings (environment), the same as scripts/iphone-check.sh:
#   IPHONE_UI        iFizBox's tools/ui-15.sh (default ~/repos/iFizBox/tools/ui-15.sh)
#   IFIZBOX_15_RIG   the rig folder, with go-ios's pairing identity (default ~/.local/share/ifizbox-rig)
#   IFIZBOX_15_UDID  the phone's UDID (default: the iPhone 15 Pro on this desktop)
#   IPHONE_WDA       WebDriverAgent's address, forwarded by ui-15.sh (default http://127.0.0.1:8100)
set -uo pipefail

ui="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
rig="${IFIZBOX_15_RIG:-$HOME/.local/share/ifizbox-rig}"
udid="${IFIZBOX_15_UDID:-00008130-0018450C3661001C}"
wda=${IPHONE_WDA:-http://127.0.0.1:8100}
wda_bundle=com.ryha.wda.xctrunner

missing() { echo "$1"; exit 69; }

[ -x "$ui" ] || missing "no phone driver at $ui (iFizBox's tools/ui-15.sh)"
command -v ios >/dev/null 2>&1 || missing "go-ios (ios) is not on PATH"
[ -d "$rig" ] || missing "no rig folder at $rig"

# Busy (75) or not on USB (69): ui-15.sh's own state (go-ios's `ios list` must name the phone's UDID), so the lock and its 30-minute stale rule stay in one place.
out="$("$ui" state 2>&1)"
r=$?
case $r in
  0) ;;
  75|69) printf '%s\n' "$out"; exit "$r" ;;
  *) missing "$ui state failed ($r): $(printf '%s' "$out" | head -n 1)" ;;
esac

# WebDriverAgent: answering now (someone brought it up), or installed, so ui-15.sh starts it on first use.
if curl -sf -m 3 "$wda/status" >/dev/null 2>&1; then
  echo "free (WebDriverAgent answers)"
  exit 0
fi
# go-ios keeps its pairing identity in the current folder: run it from the rig.
apps="$(cd "$rig" && timeout 10 ios apps --udid="$udid" 2>/dev/null)" ||
  missing "go-ios could not list the phone's apps (locked with a passcode, or not trusted?)"
printf '%s' "$apps" | grep -q "$wda_bundle" ||
  missing "WebDriverAgent ($wda_bundle) is not installed on the phone (iFizBox docs/iphone15.md)"
echo "free (WebDriverAgent installed, starts on first use)"
exit 0
