#!/usr/bin/env bash
# T59: the busy-computer restart (F54a) in the app window, against the Apollo test host.
# Usage: busy-apollo.sh <repo> <shots-dir>
# Needs a running `scripts/app-user.sh start apollo` session with a Stream on screen. Starves lumen on one CPU for
# BUSY s (default 6), as T57's restart-window.sh does, and takes screenshots before, for about 15 s after, and at
# the end. Starts and stops nothing else.
set -euo pipefail
repo="$1"
shots="$2"
busy="${BUSY:-6}"
unit=lumen-app-user.service
scope="lumen-t59-busy-$$"
mkdir -p "$shots"
say() { echo "t59: $(date -u +%T.%N | cut -c1-12) $*"; }
shot() { "$repo/scripts/app-user.sh" shot "$shots/$1.png" >/dev/null; say "screenshot $1.png"; }

# lumen's pid: the process in the session's cgroup that runs this repo's binary.
lumen_pid=""
cgroup="/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value "$unit")"
while read -r p; do
  [ "$(readlink "/proc/$p/exe")" = "$repo/target/release/lumen" ] && lumen_pid="$p"
done < <(cat "$cgroup/cgroup.procs")
[ -n "$lumen_pid" ] || { echo "no lumen in $unit" >&2; exit 1; }

cpu=$(($(nproc) - 1))
pin_lumen() {
  local task
  for task in /proc/"$lumen_pid"/task/*; do taskset -cp "$1" "${task##*/}" >/dev/null 2>&1 || true; done
}
restore() {
  systemctl --user stop "$scope.scope" 2>/dev/null || true
  pin_lumen "0-$cpu"
  systemctl --user set-property --runtime "$unit" CPUWeight=100 || true
}
trap restore EXIT

shot 1-before
say "busy stretch: $busy s, lumen on CPU $cpu with CPU weight 1 beside 20 busy loops"
systemctl --user set-property --runtime "$unit" CPUWeight=1
pin_lumen "$cpu"
systemd-run --user --scope -q --unit="$scope" -p CPUWeight=10000 \
  taskset -c "$cpu" sh -c 'for i in $(seq 1 20); do (while :; do :; done) & done; wait' &
busy_pid=$!
sleep "$busy"
restore
wait "$busy_pid" 2>/dev/null || true
say "busy stretch over"
end=$((SECONDS + 15))
i=0
while [ "$SECONDS" -lt "$end" ]; do
  i=$((i + 1))
  shot "2-after-$(printf %03d "$i")"
done
sleep 5
shot 3-back
if kill -0 "$lumen_pid"; then say "lumen still runs"; fi
