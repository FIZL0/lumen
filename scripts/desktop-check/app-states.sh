# shellcheck shell=bash
# The commands of scripts/app-user.sh that set up a state of the running session: the size of lumen's window, the
# clipboard, and the Test host going away, coming back or forgetting lumen. Sourced by it, not run; it has the usage.
# Uses its here, run, sway_msg, windows, running and lumen_open, and TEST_HOST_NAME.

window() {
  lumen_open
  local size x y id got
  case "${1:-}" in
    tall) size="608 1080" x=656 y=0 ;;
    half) size="960 1080" x=0 y=0 ;;
    short) size="700 320" x=610 y=380 ;;
    full) size="" ;;
    *) fail "window needs a size: tall, half, short or full" ;;
  esac
  id="$(windows | jq -r '.[0].id')"
  if [ -z "$size" ]; then
    sway_msg "[con_id=$id] fullscreen disable, floating disable" >/dev/null
  else
    sway_msg "[con_id=$id] fullscreen disable, floating enable, resize set $size, move absolute position $x $y" >/dev/null
  fi
  sleep 1 # lumen draws at the new size
  got="$(windows | jq -r '.[0] | "\(.rect.width) \(.rect.height)"')"
  [ "$got" = "${size:-1920 1080}" ] || fail "lumen's window is ${got/ /x}, not ${size:-1920 1080}"
  say "lumen's window is ${got/ /x}"
}

# Runs a clipboard tool on the session's sway, never on the person's clipboard.
in_sway() { XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1 timeout 10 "$@"; }

clipboard() {
  running
  need wl-copy wl-paste
  case "${1:-}" in
    set)
      [ $# -eq 2 ] && [ -n "$2" ] || fail 'clipboard set needs one text: clipboard set "some text"'
      # wl-copy stays behind to serve the text until something else is copied or sway ends.
      printf '%s' "$2" | in_sway wl-copy --type 'text/plain;charset=utf-8' >/dev/null 2>&1 \
        || fail "the text was not put in the clipboard"
      ;;
    get) in_sway wl-paste --no-newline || fail "no text in the clipboard" ;;
    *) fail "clipboard needs set TEXT or get" ;;
  esac
}

# Waits until the Test host answers.
host_answers() {
  for _ in $(seq 1 120); do
    curl -fsS -m 2 "http://127.0.0.1:$TEST_HOST_PORT/serverinfo" >/dev/null 2>&1 && return 0
    sleep 0.5
  done
  fail "the Test host did not answer within a minute (docker logs $TEST_HOST_NAME)"
}

host() {
  running
  # The port start used, whatever TEST_HOST_PORT is now.
  # shellcheck disable=SC1091
  . "$here/test-host/state/host.env"
  case "${1:-}" in
    stop)
      docker stop "$TEST_HOST_NAME" >/dev/null
      say "the Test host is stopped"
      ;;
    start)
      docker start "$TEST_HOST_NAME" >/dev/null
      host_answers
      say "the Test host is up"
      ;;
    restart)
      docker restart "$TEST_HOST_NAME" >/dev/null
      host_answers
      say "the Test host restarted"
      ;;
    forget)
      # shellcheck disable=SC1091
      . "$here/test-host/state/credentials.env"
      # The password goes in on stdin, so that it is in no process list.
      printf 'user = "%s:%s"\n' "$TEST_HOST_USER" "$TEST_HOST_PASS" \
        | curl -fsS -k -m 10 -K - -H 'Content-Type: application/json' -d '{}' \
          "https://127.0.0.1:$((TEST_HOST_PORT + 1))/api/clients/unpair-all" \
        | jq -e '.status == true or .status == "true"' >/dev/null \
        || fail "the Test host did not forget lumen (is it stopped?)"
      say "the Test host has forgotten every paired device"
      ;;
    *) fail "host needs stop, start, restart or forget" ;;
  esac
}
