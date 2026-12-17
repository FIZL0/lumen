#!/usr/bin/env bash
# The MacBook Air's shared-tool check, for agent-runner ([run.tools.mac] in runner.toml).
# See docs/checks.md, "Mac", and scripts/mac-check.sh, which runs the Mac checks on it.
#
# Exit status, and the first output line:
#   0   free: ssh reaches the Mac, its lid is open, its screen is unlocked, and nobody has touched its
#       keyboard or trackpad for MAC_IDLE_MIN minutes
#   69  missing: line 1 is why
# The runner keeps the lock itself (one task at a time), so this script never answers busy (75).
# It only reads: it takes no lock and changes nothing on the Mac.
#
# Settings (environment):
#   LUMEN_MAC     ssh name of the Mac (default mba)
#   MAC_IDLE_MIN  minutes the Mac must have been left alone (default 5): the check types and presses
#                 Cmd+Tab on it, which must never land in what a person is doing
set -uo pipefail

mac="${LUMEN_MAC:-mba}"
idle_min="${MAC_IDLE_MIN:-5}"
missing() { echo "$1"; exit 69; }

# The runner gives this check 10 s, so a Mac that does not answer within 8 s counts as missing (asleep or
# off the network). A Mac with its lid open, as the check needs, answers at once.
state="$(timeout 9 ssh -o BatchMode=yes -o ConnectTimeout=8 "$mac" '
  echo "clamshell=$(ioreg -r -k AppleClamshellState -d1 | sed -n "s/.*\"AppleClamshellState\" = //p" | head -1)"
  echo "locked=$(ioreg -n Root -d1 | sed -n "s/.*\"IOConsoleLocked\" *= *\([A-Za-z]*\).*/\1/p" | head -1)"
  echo "console=$(stat -f %Su /dev/console)"
  echo "idle_ns=$(ioreg -c IOHIDSystem | sed -n "s/.*\"HIDIdleTime\" = //p" | head -1)"
  echo "power=$(pmset -g batt | head -1)"' 2>/dev/null)" ||
  missing "the Mac ($mac) does not answer ssh (asleep, or off the network): open its lid and plug it in"

get() { printf '%s\n' "$state" | sed -n "s/^$1=//p"; }
[ "$(get clamshell)" = "No" ] || missing "the Mac's lid is closed: open it and leave it plugged in"
[ "$(get console)" != "root" ] || missing "nobody is logged in on the Mac: log in at its screen"
[ "$(get locked)" = "No" ] || missing "the Mac's screen is locked (or its lock state is unknown): unlock it"
idle_ns="$(get idle_ns)"
idle_s=$(( ${idle_ns:-0} / 1000000000 ))
if [ "$idle_s" -lt $(( idle_min * 60 )) ]; then
  missing "someone used the Mac ${idle_s} s ago: it is free once left alone for ${idle_min} min"
fi
case "$(get power)" in
  *"AC Power"*) echo "free (lid open, unlocked, idle ${idle_s} s, on power)" ;;
  *) echo "free (lid open, unlocked, idle ${idle_s} s, on battery)" ;;
esac
exit 0
