#!/usr/bin/env bash
# Three `scripts/iphone-check.sh all` in a row, then B87's back-check.sh, in one hold of the phone: without it another
# project's task can take the phone between two runs. Run from the repo root.
# Needs IPHONE_ME and TEST_HOST_BIND, as scripts/iphone-check.sh. Stops at the first run that fails.
# Usage: three-runs.sh [RUNS] (default 3; 0: the back check only)
set -u
cd "$(dirname "$0")/../.." || exit 1
real="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
owner="lumen-$IPHONE_ME"
wrap="$(mktemp -d)"
# The phone driver, but giving the lock back only closes the apps and turns the screen off.
cat >"$wrap/ui.sh" <<SH
#!/bin/sh
[ "\$1" = unlock ] && exec "$real" "\$2" tidy
exec "$real" "\$@"
SH
chmod +x "$wrap/ui.sh"
AGENT_SLOT='' "$real" lock "$owner" || { rm -r "$wrap"; exit 75; }
trap '"$real" unlock "$owner"; rm -r "$wrap"' EXIT
export IPHONE_UI="$wrap/ui.sh" KEEP_HOST=1
out=target/iphone-check
keep() { mkdir -p "$out/$1" && cp -r "$out/shots" "$out/device.log" "$out/lumen.log" "$out/$1/"; }
for n in $(seq 1 "${1:-3}"); do
  echo "#### run $n, $(date +%T)"
  scripts/iphone-check.sh all; r=$?
  keep "b87a-run$n"
  echo "#### run $n: exit $r, $(date +%T)"
  [ $r = 0 ] || exit $r
done
echo "#### back check, $(date +%T)"
bash journal/2026-12-25-B87-phone-lock-taken/back-check.sh; r=$?
keep b87a-back
echo "#### back check: exit $r, $(date +%T)"
exit $r
