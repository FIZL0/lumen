#!/usr/bin/env bash
# usage: run.sh <label> <loaded:0|1> <n>
cd /home/ryha/runs/lumen/s2
out=/home/ryha/.cache/claude-tmp/claude-1000/s/735478649880/scratchpad/out
mkdir -p "$out"
export TEST_HOST_NAME=lumen-test-host-r26 TEST_HOST_PORT=58989
for i in $(seq 1 "$3"); do
  load_pid=""
  if [ "$2" = 1 ]; then
    CARGO_TARGET_DIR=/home/ryha/.cache/claude-tmp/claude-1000/s/735478649880/scratchpad/tgt cargo test --workspace >"$out/$1-$i.cargo.log" 2>&1 &
    load_pid=$!
    sleep 5
  fi
  echo "load1=$(cut -d' ' -f1 /proc/loadavg)" >"$out/$1-$i.log"
  scripts/live-check.sh --test-host >>"$out/$1-$i.log" 2>&1
  echo "exit=$?" >>"$out/$1-$i.log"
  if [ -n "$load_pid" ]; then kill "$load_pid" 2>/dev/null; wait "$load_pid" 2>/dev/null; fi
done
