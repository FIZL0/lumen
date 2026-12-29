#!/usr/bin/env bash
# T193 on the iPhone 15 Pro: hold the phone's lock across steps, and drive one step at a time.
# Usage: bash phone.sh setup|look NAME|tap X Y|swipe X1 Y1 X2 Y2 SECONDS|type TEXT|open|unlock
#   setup   takes the lock and runs `scripts/iphone-check.sh phone` (fresh install, Pairing, a Stream), keeping the lock
#   look    a screenshot in target/iphone-check/t193/NAME.png and the words read on it
# Needs target/iphone-check/Lumen-signed.ipa (iphone-check.sh sign) and a Test host (its host step), with IPHONE_ME,
# TEST_HOST_NAME, TEST_HOST_PORT and TEST_HOST_BIND set as for scripts/iphone-check.sh. Coordinates are pixels.
set -u
cd "$(dirname "$0")/../.." || exit 1
real="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
owner="lumen-$IPHONE_ME"
pics="$PWD/target/iphone-check/t193"
step="$1"
shift
mkdir -p "$pics"
if [ "$step" = unlock ]; then exec "$real" unlock "$owner"; fi
if [ "$step" = setup ]; then
  # The phone driver, but giving the lock back only closes the apps and turns the screen off.
  printf '#!/bin/sh\n[ "$1" = unlock ] && exec "%s" "$2" tidy\nexec "%s" "$@"\n' "$real" "$real" >"$pics/ui.sh"
  chmod +x "$pics/ui.sh"
  AGENT_SLOT='' "$real" lock "$owner" || exit 75
  IPHONE_UI="$pics/ui.sh" scripts/iphone-check.sh phone
  exit
fi
args=("$@")
set --
# shellcheck disable=SC1091
. scripts/iphone-check.sh
[ "$("$real" state | head -n 1)" = "$owner" ] || { echo "the phone's lock is not ours"; exit 75; }
case "$step" in
  look) shot _look >/dev/null; cp "$shots/_look.png" "$pics/${args[0]}.png"; echo "$pics/${args[0]}.png" ;;
  tap) tap "${args[@]}" ;;
  swipe) u swipe "${args[@]}" ;;
  type) u type "${args[0]}" ;;
  open) u wake; launch_logged; sleep 5 ;;
  *) echo "unknown step $step" >&2; exit 2 ;;
esac
