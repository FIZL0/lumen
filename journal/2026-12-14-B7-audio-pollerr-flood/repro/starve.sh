#!/usr/bin/env bash
# usage: starve.sh <repro binary> <log file>
# Plays 12 s pinned to CPU 3; from 2 s to 8 s, 20 busy loops share CPU 3, so the audio thread misses deadlines.
bin="$1"
log="$2"
chrt -i 0 taskset -c 3 "$bin" 12 2> "$log" &
pid=$!
sleep 2
hogs=()
for i in $(seq 1 20); do
  timeout 6 taskset -c 3 yes > /dev/null &
  hogs+=($!)
done
for h in "${hogs[@]}"; do wait "$h"; done
timeout 30 tail --pid="$pid" -f /dev/null
wait "$pid"
echo "exit $?"
echo "warnings: $(grep -c WARN "$log")"
echo "POLLERR warnings: $(grep -c POLLERR "$log")"
grep -m1 REPRO "$log"
grep -v POLLERR "$log" | grep -m8 "WARN\|INFO"
grep -m2 POLLERR "$log"
