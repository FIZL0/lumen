# shellcheck shell=bash
# A standalone X server for a check. Sourced, not run. The caller sets xvfb (the Xvfb program) and out (logs).

# Starts Xvfb on a free display number from 64 up. Sets xvfb_pid and xvfb_display (":64"), or leaves both empty and
# returns 1 when none came up (log: $out/xvfb.log).
# Never with -displayfd: that walks up from :0, and on a display the desktop already serves it replaces the
# desktop's socket file and removes it on exit, so every later X11 program there fails to connect.
start_xvfb() {
  local n lock sock
  xvfb_pid=""
  xvfb_display=""
  for n in $(seq 64 263); do
    lock="/tmp/.X$n-lock"
    sock="/tmp/.X11-unix/X$n"
    if [ -e "$lock" ] || [ -e "$sock" ]; then continue; fi
    "$xvfb" ":$n" -screen 0 1920x1080x24 -nolisten tcp >"$out/xvfb.log" 2>&1 &
    xvfb_pid=$!
    for _ in $(seq 1 100); do
      # The lock names its owner: another server that took this number at the same moment is not ours.
      if [ -S "$sock" ] && [ "$(tr -d ' \n' <"$lock" 2>/dev/null)" -eq "$xvfb_pid" ] 2>/dev/null; then
        xvfb_display=":$n"
        return 0
      fi
      kill -0 "$xvfb_pid" 2>/dev/null || break
      sleep 0.2
    done
    if kill "$xvfb_pid" 2>/dev/null; then
      # Running but not ready after 20 s: another number would not help.
      wait "$xvfb_pid" 2>/dev/null || true
      xvfb_pid=""
      return 1
    fi
    wait "$xvfb_pid" 2>/dev/null || true
    xvfb_pid=""
    # Ended by itself. Try the next number only if this one was taken meanwhile; else Xvfb itself is broken.
    if [ ! -e "$lock" ] && [ ! -e "$sock" ]; then return 1; fi
  done
  return 1
}
