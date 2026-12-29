#!/usr/bin/env bash
# B128: freeze Apollo for some seconds during a Stream, then see which displays Windows lists and what lumen shows.
# First: scripts/apollo-host/up.sh, T58's `apollo.sh setup`, LUMEN_LOG=debug scripts/app-user.sh start apollo,
# and a Stream that runs (Connect).
#   freeze-check.sh NAME SECONDS    pictures and logs go to target/b128/NAME-*
set -uo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
apollo="$root/journal/2026-12-28-T58-apollo-checks/apollo.sh"
out="$root/target/b128"
log="$root/target/app-user/lumen.log"
cfg="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/lumen-app-user/cfg/lumen/identity"
. "$HOME/.local/share/lumen-apollo-host/host.env"
mkdir -p "$out"

info() { # what a paired Client sees in serverinfo
  curl -sk -m 5 --cert "$cfg/client-cert.pem" --key "$cfg/client-key.pem" \
    "https://$APOLLO_HOST_ADDR:$((APOLLO_HOST_PORT - 5))/serverinfo?uniqueid=0123456789ABCDEF" |
    grep -oE '<(VirtualDisplay[A-Za-z]*|currentgame|state)>[^<]*' | tr '\n' ' '
}
displays() { timeout 20 bash "$apollo" state | tr -d '\r' | grep -E 'utc|DISPLAY'; }

echo "== before the freeze"; info; echo; displays
"$root/scripts/app-user.sh" shot "$out/$1-before.png" >/dev/null
from=$(($(wc -l <"$log") + 1))
echo "== freeze $2 s"
timeout $(($2 + 30)) bash "$apollo" freeze "$2"
sleep 14
echo "== after the freeze"; info; echo; displays
"$root/scripts/app-user.sh" shot "$out/$1-after.png" >/dev/null
echo "== lumen's log"
tail -n "+$from" "$log" | grep -vE 'touch tick|frame time|hyper_util' | tee "$out/$1-lumen.log" | grep -E ' (INFO|WARN|ERROR) ' | cut -c1-230
echo "== Apollo's log"
timeout 20 bash "$apollo" log 400 | tr -d '\r' | tee "$out/$1-apollo.log" | grep -iE 'virtual display|SUDOVDA|Desktop resolution|Capture size|Virtual Desktop:|Offsets|launch|resume|cancel|display' | tail -25
