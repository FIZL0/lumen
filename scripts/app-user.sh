#!/usr/bin/env bash
# lumen for agent-runner's app user (runner.toml, [app_user]): the real app in a headless sway of its own, with
# the Test host as the only computer it can reach. Nothing opens on the person's desktop. docs/test-host.md has a
# section on it. The sway, virtual input and pairing are desktop-check.sh's (scripts/desktop-check/).
#
# Usage: scripts/app-user.sh COMMAND
#   start            build lumen, start sway and the Test host, pair a fresh Client identity and open lumen's window
#   start fresh      the same, but as on a first start: lumen has no settings, no Client identity and no Host. The
#                    Test host is at 127.0.0.1:62989; type a pairing's PIN into it: scripts/test-host/pin.sh PIN
#   start apollo     the same as start, but with the Apollo test host (start it first: scripts/apollo-host/up.sh)
#                    in place of the Test host: for Apollo features (Clipboard sync, the App drop-down's apps).
#                    It pairs a fresh Client named lumen-app-user, and stop unpairs it. No pasta namespace here,
#                    see below; host stop|start|restart|forget are refused.
#   input STEP...    send keys and mouse steps, in order:
#       click:X,Y  rightclick:X,Y  doubleclick:X,Y  hover:X,Y     the screenshot's pixels (1920x1080)
#       drag:X1,Y1,X2,Y2       press at the first point, let go at the second
#       scroll:N               N wheel notches down (negative: up), where the pointer is
#       move:DX,DY             relative motion: for a Stream with Input grab on, where the pointer is locked
#       type:TEXT              quote it: "type:hello there" (printable ASCII)
#       key:COMBO              key:enter  key:esc  key:ctrl+alt+shift+s  (names: KEYS in desktop-check/vkbd.py)
#       down:KEY  up:KEY       hold a key and let it go (a name, not a digit)
#       wait:MS                wait
#   window SIZE      resize lumen's window: tall (608x1080), half (960x1080, the left half of the screen),
#                    short (700x320), or full (the whole screen, as after start)
#   clipboard set TEXT     put TEXT in the clipboard that lumen pastes from
#   clipboard get          print the clipboard's text, such as what lumen copied
#   host stop | start      stop the Test host as a shutdown does; start it again (the Host list shows it after Look again)
#   host restart           both, one right after the other
#   host forget            make the Test host forget every paired device, so lumen has to pair again (see start fresh)
#   shot [FILE.png]  screenshot of the whole screen (default target/app-user/shot.png); prints the path
#   stop             quit lumen and sway, remove the Test host and delete the identity; also right when none runs
#
# start leaves everything running in one systemd user service, lumen-app-user, so stop (or 3 hours) ends every
# process of it. One at a time on this machine. Logs: target/app-user/. What the Host got:
# docker logs lumen-test-host-app.
#
# Only the Test host: lumen runs in a network namespace (pasta) in which nothing but the Test host's ports on
# 127.0.0.1 exists, so no search or typed address reaches a real Host. It has no sound device either.
# start apollo is the exception: the Apollo test host streams from windows-vm's Docker bridge address (its video
# does not come through 127.0.0.1), which the namespace cannot reach, so lumen runs in the desktop's own network.
# Its config holds only the Apollo test host, with the LAN and Tailscale searches off; but an address typed in
# Add by address would reach other computers, so type none.
#
# Needs: what desktop-check.sh needs for Wayland (sway, grim, xkbcli, uv, docker), jq, pasta, a systemd user
# session, wl-clipboard (for clipboard).
#
# Settings (environment, for start): TEST_HOST_PORT   the Test host's base port (default 62989)
#                                    APP_USER_SOUND=1 lumen plays the Stream's sound (audio = true) into a
#   PipeWire null sink of its own, lumen-app-user-sound, never the speakers, and pw-record records that sink to
#   target/app-user/sound.wav until stop, which unloads the sink. Check it: scripts/tone-check.py FILE HZ.
#   Needs pactl and pw-record.
#                                    APP_USER_X11=1   lumen opens its window on X11, through sway's Xwayland, not on
#   Wayland. The X display's name is in $XDG_RUNTIME_DIR/lumen-app-user/x11-display. Needs Xwayland.
#                                    LUMEN_LOG        lumen's log level (default info), for target/app-user/lumen.log
set -euo pipefail

self="$(readlink -f "${BASH_SOURCE[0]}")"
here="$(dirname "$self")"
root="$(dirname "$here")"
out="$root/target/app-user"
unit=lumen-app-user
run="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/$unit" # systemd makes it for the service and deletes it after
lumen="$root/target/release/lumen"
export TEST_HOST_NAME=lumen-test-host-app
export TEST_HOST_PORT="${TEST_HOST_PORT:-62989}"
export TEST_HOST_LOG_LEVEL=debug
apollo_state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
apollo_client=lumen-app-user # the name the Apollo test host gives start apollo's Client
# shellcheck source=scripts/desktop-check/session.sh
. "$here/desktop-check/session.sh"
# shellcheck source=scripts/desktop-check/app-states.sh
. "$here/desktop-check/app-states.sh"

active() { [ -n "$(systemctl --user list-units --no-legend --state=active,activating,deactivating "$unit.service")" ]; }
# The session belongs to the worktree that started it: another task's is not this one's to use or stop.
ours() { [ "$(systemctl --user show -p WorkingDirectory --value "$unit.service")" = "$root" ]; }
running() {
  active || fail "lumen is not started (scripts/app-user.sh start)"
  ours || fail "the running session belongs to another worktree"
  [ -e "$run/ready" ] || fail "lumen is still starting"
}
# As running, and lumen has not ended by itself.
lumen_open() {
  running
  [ ! -e "$run/ended" ] || fail "$(cat "$run/ended")"
}
sway_msg() { swaymsg -s "$(echo "$run"/sway-ipc.*.sock)" "$@"; }
# sway's windows, as a JSON list: lumen's is the only one.
windows() { sway_msg -t get_tree | jq '[.. | objects | select(.pid? != null)]'; }
window_open() { windows | jq -e 'length > 0' >/dev/null; }

start() {
  case "$*" in "" | fresh | apollo) ;; *) fail "start takes nothing, fresh or apollo" ;; esac
  need sway swaymsg grim xkbcli uv docker jq pasta systemd-run
  [ "${APP_USER_SOUND:-}" != 1 ] || need pactl pw-record
  [ "${APP_USER_X11:-}" != 1 ] || need Xwayland
  ! active || fail "a session is already running; stop it first (scripts/app-user.sh stop)"
  local mode="${1:-test}"
  if [ "$mode" = apollo ]; then
    need curl
    [ -f "$apollo_state/host.env" ] || fail "no Apollo test host here (start it with scripts/apollo-host/up.sh)"
    # shellcheck disable=SC1091
    . "$apollo_state/host.env"
    curl -fsS -m 5 "http://127.0.0.1:$APOLLO_HOST_PORT/serverinfo" >/dev/null 2>&1 ||
      fail "the Apollo test host does not answer: start it with scripts/apollo-host/up.sh"
  fi
  mkdir -p "$out"
  say "building lumen"
  (cd "$root" && cargo build -q --release --locked -p lumen-app)
  if [ "$mode" = apollo ]; then say "starting sway and lumen, pairing with the Apollo test host"
  else say "starting sway, the Test host and lumen"; fi
  rm -f "$out"/*.log "$out/sound.wav" "$out/sound.module"
  # In an agent-runner slot, PATH's first docker is the runner's, which limits containers. Without its settings it
  # calls itself for ever.
  local runner_env=() name
  for name in ${!AGENT_RUNNER_CONTAINER_@}; do runner_env+=(--setenv="$name"); done
  systemd-run --user --quiet --collect --unit="$unit" --working-directory="$root" \
    -p RuntimeDirectory="$unit" -p RuntimeDirectoryMode=0700 -p RuntimeMaxSec=3h -p TimeoutStopSec=15 \
    -p StandardOutput="file:$out/service.log" -p StandardError="file:$out/service.log" \
    -p ExecStopPost="\"$self\" _cleanup $mode" \
    --setenv=PATH="$PATH" --setenv=TEST_HOST_PORT="$TEST_HOST_PORT" --setenv=APOLLO_HOST_STATE="$apollo_state" \
    --setenv=APP_USER_SOUND="${APP_USER_SOUND:-}" --setenv=APP_USER_X11="${APP_USER_X11:-}" \
    "${runner_env[@]}" --setenv=LUMEN_LOG="${LUMEN_LOG:-info}" "$self" _serve "$@"
  for _ in $(seq 1 600); do
    if [ -e "$run/ready" ]; then
      say "lumen is open; look with: scripts/app-user.sh shot"
      return 0
    fi
    active || break
    sleep 0.5
  done
  cat "$out/service.log" >&2
  systemctl --user stop "$unit.service" 2>/dev/null || true
  fail "lumen did not start (logs: $out)"
}

# The service itself: runs until stopped.
_serve() {
  nested_env
  # No way out to the person's session: no session bus, no sound device (with APP_USER_SOUND=1, only the null
  # sink start_sound makes).
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
  local audio=false
  if [ "${APP_USER_SOUND:-}" = 1 ]; then
    start_sound
    audio=true
  else
    export ALSA_CONFIG_PATH=/dev/null
  fi
  # How lumen is run: as it is, or with only an X display to open its window on.
  local on_display=(env)
  if [ "${APP_USER_X11:-}" = 1 ]; then
    start_sway "xwayland enable
exec sh -c 'echo \"\$DISPLAY\" >$run/x11-display'"
    for _ in $(seq 1 50); do [ -s "$run/x11-display" ] && break; sleep 0.2; done
    [ -n "$(cat "$run/x11-display" 2>/dev/null)" ] || fail "sway started no Xwayland (log: $out/sway.log)"
    on_display=(env -u WAYLAND_DISPLAY DISPLAY="$(cat "$run/x11-display")")
  else
    start_sway
  fi
  start_device vpointer warp:960,540
  start_device vkbd -
  local settings="audio = $audio
discover_lan = false
discover_tailscale = false"
  local p="$TEST_HOST_PORT" code=0 app
  if [ "${1:-}" = apollo ]; then
    touch "$run/apollo"
    pair_apollo "$settings"
    # The desktop's own network: the bridge address is not in a pasta namespace (see the top of this file).
    LUMEN_LOG="${LUMEN_LOG:-info}" "${on_display[@]}" "$lumen" >"$out/lumen.log" 2>&1 &
  else
    start_host
    # fresh: not even a lumen.toml, so every setting is lumen's own default.
    [ "${1:-}" = fresh ] || pair_fresh "$settings"
    LUMEN_LOG="${LUMEN_LOG:-info}" "${on_display[@]}" pasta -q --splice-only -t none -u none \
      -T "$((p - 5)),$p,$((p + 21))" -U "$((p + 9))-$((p + 11))" -- "$lumen" >"$out/lumen.log" 2>&1 &
  fi
  app=$!
  for _ in $(seq 1 100); do window_open && break; kill -0 "$app" 2>/dev/null || break; sleep 0.2; done
  window_open || fail "lumen opened no window (log: $out/lumen.log)"
  sleep 1 # its first frames
  touch "$run/ready"
  wait "$app" || code=$?
  echo "lumen ended with exit status $code (log: $out/lumen.log)" >"$run/ended"
  sleep infinity
}

# As pair_fresh, with the Apollo test host: lumen.toml with the [settings] lines $1, then a fresh Client identity
# paired as $apollo_client. pin.sh then gives it every permission, but the live check's first launch can beat
# that grant, and Apollo can go on refusing for a moment after pin.sh has ended (T179). So while the answer is 403,
# the live check runs again, for up to $grant_wait seconds; the Pairing is saved by then, so it needs no PIN.
grant_wait=20
pair_apollo() {
  local pin client
  # shellcheck disable=SC1091
  . "$apollo_state/host.env"
  address="$APOLLO_HOST_ADDR:$APOLLO_HOST_PORT"
  printf '[settings]\n%s\n' "$1" >"$cfg/lumen/lumen.toml"
  pin="$(shuf -i 1000-9999 -n 1)"
  LUMEN_PAIR_PIN="$pin" "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 3 --no-audio \
    >"$out/pair.log" 2>&1 &
  client=$!
  if ! "$here/apollo-host/pin.sh" "$pin" "$apollo_client" >"$out/apollo-pin.log" 2>&1; then
    kill "$client" 2>/dev/null || true
    fail "the Apollo test host did not take the PIN (log: $out/apollo-pin.log)"
  fi
  wait "$client" && return 0
  local until=$((SECONDS + grant_wait))
  while refused_403; do
    [ "$SECONDS" -lt "$until" ] ||
      fail "the Apollo test host still refuses a Stream (403) $grant_wait s after the Pairing (logs: $out/pair.log, $out/apollo-pin.log)"
    sleep 1
    echo "app-user: 403, the permissions may not be in yet; trying again" >>"$out/pair.log"
    "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 3 --no-audio >>"$out/pair.log" 2>&1 && return 0
  done
  fail "pairing or the first Stream failed (log: $out/pair.log)"
}
# The live check that just ended failed on a 403: its last line in pair.log says so.
refused_403() { tail -n 1 "$out/pair.log" | grep -Eq '^live-check FAILED: .*\b403\b'; }

# APP_USER_SOUND=1: a null sink for lumen's ALSA output (PipeWire's ALSA plugin takes its target from
# PIPEWIRE_ALSA), and pw-record on that sink's monitor. The service's stop ends pw-record, which closes the WAV.
sound_sink=lumen-app-user-sound
start_sound() {
  # nested_env points XDG_RUNTIME_DIR at $run; PipeWire's sockets are in the user's own runtime folder.
  local user_run
  user_run="$(dirname "$run")"
  export PIPEWIRE_RUNTIME_DIR="$user_run" PULSE_SERVER="unix:$user_run/pulse/native"
  # A sink an earlier session left behind (its cleanup did not run) would share the name: unload it first.
  local id
  for id in $(pactl list short modules | awk -v s="sink_name=$sound_sink" '$2 == "module-null-sink" && index($0, s) {print $1}'); do
    pactl unload-module "$id" || true
  done
  pactl load-module module-null-sink sink_name="$sound_sink" sink_properties=device.description="$sound_sink" \
    >"$out/sound.module" || fail "could not make the null sink $sound_sink"
  pw-record -P stream.capture.sink=true --target "$sound_sink" --rate 48000 --channels 2 --format s16 \
    "$out/sound.wav" >>"$out/sound.log" 2>&1 &
  local rec=$!
  sleep 0.5
  kill -0 "$rec" 2>/dev/null || fail "pw-record did not start (log: $out/sound.log)"
  export PIPEWIRE_ALSA="{ target.object=\"$sound_sink\" }"
}

# After the service: remove the Test host, or unpair start apollo's Client (its lines go to cleanup.log for stop).
_cleanup() {
  if [ -s "$out/sound.module" ]; then
    pactl unload-module "$(cat "$out/sound.module")" || true
    rm -f "$out/sound.module"
  fi
  if [ "${1:-}" = apollo ]; then
    "$here/apollo-host/unpair.sh" "$apollo_client" 2>&1 | tee "$out/cleanup.log"
  else
    rm -f "$out/cleanup.log"
    "$here/test-host/down.sh"
  fi
}

input() {
  lumen_open
  [ $# -gt 0 ] || fail "input needs a step (see the top of scripts/app-user.sh)"
  local step at n='-?[0-9]{1,5}' u='[0-9]{1,4}'
  for step in "$@"; do
    at="${step#*:}"
    if [[ "$step" =~ ^(click|rightclick|doubleclick|hover):$u,$u$ ]]; then
      case "$step" in
        click:*) feed vpointer "warp:$at wait:80 click:272" ;;
        rightclick:*) feed vpointer "warp:$at wait:80 click:273" ;;
        doubleclick:*) feed vpointer "warp:$at wait:80 click:272 click:272" ;;
        hover:*) feed vpointer "warp:$at" ;;
      esac
    elif [[ "$step" =~ ^drag:($u),($u),($u),($u)$ ]]; then
      local x1="${BASH_REMATCH[1]}" y1="${BASH_REMATCH[2]}" x2="${BASH_REMATCH[3]}" y2="${BASH_REMATCH[4]}"
      feed vpointer "warp:$x1,$y1 wait:80 down:272 warp:$(((x1 + x2) / 2)),$(((y1 + y2) / 2)) warp:$x2,$y2 wait:80 up:272"
    elif [[ "$step" =~ ^(scroll:$n|move:$n,$n)$ ]]; then
      feed vpointer "$step"
    elif [[ "$step" =~ ^wait:[0-9]{1,5}$ ]]; then
      sleep "$(printf '%d.%03d' $((10#$at / 1000)) $((10#$at % 1000)))"
    elif [[ "$step" == type:?* && "$step" != *$'\n'* ]]; then
      # In pieces, so that a long text is not taken for a keyboard that does not answer.
      while [ -n "$at" ]; do
        feed vkbd "type:${at:0:100}" || break
        at="${at:100}"
      done
      [ -z "$at" ]
    elif [[ "$step" =~ ^(key:.+|(down|up):.*[^0-9].*)$ && "$step" != *$'\n'* ]]; then
      feed vkbd "$step"
    else
      fail "bad step: $step (see the top of scripts/app-user.sh)"
    fi || fail "step not done: $step"
  done
}

shot() {
  running
  local file="${1:-$out/shot.png}"
  XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1 grim "$file"
  echo "$file"
  [ ! -e "$run/ended" ] || cat "$run/ended" >&2
}

stop() {
  if active; then
    ours || fail "the running session belongs to another worktree"
    rm -f "$out/cleanup.log"
    systemctl --user stop "$unit.service"
    [ ! -s "$out/cleanup.log" ] || cat "$out/cleanup.log"
  fi
  ! active || fail "the service $unit is still running"
  say "stopped"
}

case "${1:-}" in
  host)
    running
    [ ! -e "$run/apollo" ] || fail "host acts on the Test host; this session streams from the Apollo test host"
    "$@"
    ;;
  start | input | window | clipboard | shot | stop | _serve | _cleanup) "$@" ;;
  *)
    sed -n '/^# Usage/,/^# start leaves/p' "$self" | sed '$d; s/^# \{0,1\}//'
    [ "${1:-}" = help ] || exit 2
    ;;
esac
