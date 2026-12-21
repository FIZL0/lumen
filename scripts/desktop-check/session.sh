# shellcheck shell=bash
# The headless sway, virtual pointer, Test host and pairing that scripts/desktop-check.sh and scripts/app-user.sh
# share. Sourced, not run. The caller sets first:
#   here   scripts/            root   the repo
#   out    logs                run    a private folder for this run: sway's runtime folder and lumen's config
# and exports TEST_HOST_NAME and TEST_HOST_PORT.

say() { echo "== $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }

need() {
  local tool
  for tool in "$@"; do command -v "$tool" >/dev/null || fail "$tool is not installed"; done
}

# From here on every program talks to the nested sway only: its own runtime folder, never the person's.
nested_env() {
  cfg="$run/cfg"
  mkdir -p "$cfg/lumen"
  export XDG_RUNTIME_DIR="$run"
  export WAYLAND_DISPLAY=wayland-1
  export VKBD_NESTED_OK=1
  export XDG_CONFIG_HOME="$cfg"
  unset DISPLAY SWAYSOCK HYPRLAND_INSTANCE_SIGNATURE
}

# A headless 1920x1080 sway; $1 is more of its config. Sets sway_pid.
start_sway() {
  cat >"$out/sway.conf" <<CONF
output HEADLESS-1 resolution 1920x1080
default_border none
seat * shortcuts_inhibitor enable
${1:-}
CONF
  WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$out/sway.conf" >"$out/sway.log" 2>&1 &
  sway_pid=$!
  for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
  [ -S "$run/wayland-1" ] || fail "sway did not start (log: $out/sway.log)"
}

# Starts virtual device $1 (vpointer or vkbd) for the whole run, with the arguments after it. It takes its steps
# from the pipe $run/$1 (see feed), which this shell keeps open: the device ends with this shell. Sets device_pid.
start_device() {
  local name="$1" keep
  shift
  mkfifo "$run/$name"
  exec {keep}<>"$run/$name"
  uv run -q --no-project --with pywayland python -I "$here/desktop-check/$name.py" "$@" \
    <"$run/$name" {keep}>&- >"$out/$name.log" 2>&1 &
  device_pid=$!
  for _ in $(seq 1 100); do grep -q ready "$out/$name.log" && break; sleep 0.2; done
  grep -q ready "$out/$name.log" || fail "the virtual device $name did not start (log: $out/$name.log)"
}

# Sends line $2 to virtual device $1 and returns once it has run it: 0 for "done", 1 for "error" or no answer.
feed() {
  local log="$out/$1.log" before n
  before="$(grep -c -E '^(done|error)' "$log" || true)"
  printf '%s\n' "$2" 1<>"$run/$1"
  for _ in $(seq 1 300); do
    n="$(grep -c -E '^(done|error)' "$log" || true)"
    if [ "$n" -gt "$before" ]; then
      tail -n1 "$log" | grep '^error' >&2 && return 1
      return 0
    fi
    sleep 0.1
  done
  echo "   (the virtual device $1 did not answer; log: $log)" >&2
  return 1
}

# Starts the Test host, in place of one a cut-off run left under the same name. Sets host_up and address.
start_host() {
  if docker container inspect "$TEST_HOST_NAME" >/dev/null 2>&1; then
    "$here/test-host/down.sh" >/dev/null
  fi
  host_up=1
  "$here/test-host/up.sh" >/dev/null
  address="127.0.0.1:$TEST_HOST_PORT"
}

# Writes lumen.toml with the [settings] lines $1 and pairs a fresh Client identity with the Test host.
pair_fresh() {
  local pin client
  printf '[settings]\n%s\n' "$1" >"$cfg/lumen/lumen.toml"
  pin="$(shuf -i 1000-9999 -n 1)"
  LUMEN_PAIR_PIN="$pin" "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 3 --no-audio \
    >"$out/pair.log" 2>&1 &
  client=$!
  "$here/test-host/pin.sh" "$pin" >/dev/null || fail "the Test host did not take the PIN"
  wait "$client" || fail "pairing or the first Stream failed (log: $out/pair.log)"
}
