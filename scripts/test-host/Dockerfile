# syntax=docker/dockerfile:1
#
# lumen's virtual test host: a headless Sunshine on an Xvfb display with a small desktop
# (openbox, a terminal and a clock), for live checks that must not touch a person's real hosts.
# Built and run by scripts/test-host/up.sh; see docs/test-host.md.
#
# The base is LizardByte's own Sunshine image, pinned by digest so a check sees the same host
# every time. To move to a newer Sunshine, pull lizardbyte/sunshine:latest-ubuntu-24.04 and put its
# digest here.
FROM lizardbyte/sunshine:latest-ubuntu-24.04@sha256:26ac25ce5fbe46181d79f501c841245012bd4f0855d0334a36369cc7d0ec9ded

USER root
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      xvfb x11-utils x11-xserver-utils openbox xterm x11-apps \
      pulseaudio dbus-x11 curl ca-certificates fonts-dejavu-core \
      mesa-va-drivers \
 && rm -rf /var/lib/apt/lists/*

# The start script: X display, desktop, audio sink, then Sunshine in the foreground.
# Runs as whatever user `docker run --user` gives (up.sh passes the person's own uid so the
# state folder it mounts stays theirs); HOME is that mounted state folder.
COPY --chmod=755 <<'EOF' /usr/local/bin/lumen-test-host
#!/bin/sh
set -eu
: "${HOME:?HOME must be set}"
: "${TEST_HOST_PORT:=57989}"
: "${TEST_HOST_RES:=1920x1080}"
export DISPLAY=:99
export XDG_RUNTIME_DIR="$HOME/.run"
mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.config/sunshine"
chmod 700 "$XDG_RUNTIME_DIR"
rm -f /tmp/.X99-lock

Xvfb :99 -screen 0 "${TEST_HOST_RES}x24" -nolisten tcp &
i=0
until xdpyinfo >/dev/null 2>&1; do
  i=$((i + 1)); [ "$i" -lt 100 ] || { echo "Xvfb did not start" >&2; exit 1; }
  sleep 0.1
done

openbox &
sleep 0.5
xsetroot -solid '#2e3440'
xclock -geometry 200x200-20+20 -update 1 &
xterm -geometry 100x30+40+40 -fa 'DejaVu Sans Mono' -fs 12 \
      -e sh -c 'echo "lumen test host"; date; exec sh' &

# Audio: a null sink, so Sunshine has something to capture. The runtime folder sits in the kept
# state folder, so the last container's pid file is still there; PulseAudio refuses to start when
# that pid is taken in this container, and the Stream then has no audio at all.
rm -rf "$XDG_RUNTIME_DIR/pulse"
pulseaudio --daemonize=yes --exit-idle-time=-1 --disallow-exit \
           --load=module-null-sink --log-target=stderr || echo "pulseaudio did not start" >&2

conf="$HOME/.config/sunshine/sunshine.conf"
if [ ! -f "$conf" ]; then
  cat >"$conf" <<CONF
sunshine_name = lumen-test-host
port = $TEST_HOST_PORT
capture = x11
encoder = software
origin_web_ui_allowed = lan
upnp = disabled
CONF
fi

# Only the desktop: lumen is a remote-desktop client, so the default game entries are left out.
apps="$HOME/.config/sunshine/apps.json"
if [ ! -f "$apps" ]; then
  cat >"$apps" <<APPS
{"env": {}, "apps": [{"name": "Desktop", "image-path": "desktop.png"}]}
APPS
fi

# Web UI credentials come from the mounted state folder (not the environment, which
# `docker inspect` would show).
if [ -f /state/credentials.env ]; then
  # shellcheck disable=SC1091
  . /state/credentials.env
  sunshine "$conf" --creds "$TEST_HOST_USER" "$TEST_HOST_PASS"
fi
# TEST_HOST_LOG_LEVEL (verbose, debug, info, ...) overrides min_log_level for this run only, on
# Sunshine's command line; input_live's check needs debug, which logs every input packet.
# The port goes on the command line too: the config is written only on first start, so a state
# folder made with another TEST_HOST_PORT would otherwise keep that port.
set -- "port=$TEST_HOST_PORT"
if [ -n "${TEST_HOST_LOG_LEVEL:-}" ]; then
  set -- "$@" "min_log_level=$TEST_HOST_LOG_LEVEL"
fi
# TEST_HOST_ENCODER=vaapi (up.sh passes the GPU's render node in) swaps the software encoder for
# the GPU's, which also offers HEVC and AV1 when the GPU encodes them. This run only, like the rest.
if [ -n "${TEST_HOST_ENCODER:-}" ]; then
  set -- "$@" "encoder=$TEST_HOST_ENCODER"
  if [ -n "${TEST_HOST_RENDER_NODE:-}" ]; then
    set -- "$@" "adapter_name=$TEST_HOST_RENDER_NODE"
  fi
fi
exec sunshine "$conf" "$@"
EOF

ENTRYPOINT ["/usr/local/bin/lumen-test-host"]
