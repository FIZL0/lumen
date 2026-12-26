#!/usr/bin/env bash
# Start lumen's virtual test host: a headless Sunshine in a Docker container on this machine.
# See docs/test-host.md. Usage: scripts/test-host/up.sh
#
# Settings (environment):
#   TEST_HOST_PORT   Sunshine's base HTTP port (default 57989). The other ports follow it as in
#                    Sunshine: HTTPS = port-5, web UI = port+1, RTSP = port+21, video/control/audio
#                    = port+9..+11. Not 47989, so it never clashes with a real Sunshine on this machine.
#   TEST_HOST_RES    Virtual display size (default 1920x1080).
#   TEST_HOST_NAME   Container name (default lumen-test-host).
#   TEST_HOST_LOG_LEVEL  Sunshine's min_log_level for this run (default: the config's, info).
#                    input-live.sh needs debug, which logs every input packet the Host decodes.
#   TEST_HOST_BIND   One more address to publish the client ports on, besides 127.0.0.1 (default:
#                    none). scripts/iphone-check.sh sets it to this machine's Tailscale address so a
#                    phone can reach the Host. The web UI stays on 127.0.0.1 only.
#   TEST_HOST_ENCODER  Sunshine's encoder for this run: unset (the config's, software = H.264 only)
#                    or `vaapi`; other values are refused. `vaapi` hands this machine's GPU render node to the container, so the
#                    Host also offers HEVC and AV1 when the GPU encodes them (an AV1 Stream check).
#   TEST_HOST_RENDER_NODE  The render node for vaapi (default /dev/dri/renderD128).
#
# Generated web UI credentials and Sunshine's state (its certificate, paired clients) live in
# scripts/test-host/state/, which git ignores. down.sh --purge deletes it.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
state="$here/state"
name="${TEST_HOST_NAME:-lumen-test-host}"
image="lumen-test-host:latest"
port="${TEST_HOST_PORT:-57989}"
res="${TEST_HOST_RES:-1920x1080}"

if [ "$port" -lt 1030 ] || [ "$port" -gt 65500 ]; then
  echo "TEST_HOST_PORT must be between 1030 and 65500" >&2
  exit 2
fi

if docker container inspect "$name" >/dev/null 2>&1; then
  echo "A container named $name already exists; run scripts/test-host/down.sh first." >&2
  exit 1
fi

# Before the port check, so no port can be taken while the image builds.
echo "Building $image ..."
docker build -q -t "$image" "$here" >/dev/null

bind="${TEST_HOST_BIND:-}"
tcp_ports=($((port - 5)) "$port" $((port + 1)) $((port + 21)))
udp_ports=($((port + 9)) $((port + 10)) $((port + 11)))
# The default ports lie in Linux's usual range for outgoing sockets (32768-60999), so any program can
# hold one for a moment: wait up to 15 s, for all ports together, before giving up. A trial bind, as
# Docker does it: ss -l misses outgoing connections, which block Docker too, and plain ss also shows
# the last Test host's just-closed connections, which do not.
port_deadline=$((SECONDS + 15))
port_state() { # port_state TCP|UDP PORT: prints "busy" when Docker could not publish it
  local addrs=(127.0.0.1)
  # The web UI (port+1) is published on 127.0.0.1 only.
  [ -z "$bind" ] || [ "$2" = $((port + 1)) ] || addrs+=("$bind")
  python3 - "$1" "$2" "${addrs[@]}" <<'PY'
import errno, socket, sys
proto, port, *addrs = sys.argv[1:]
for addr in addrs:
    addr = addr.strip("[]")
    family = socket.AF_INET6 if ":" in addr else socket.AF_INET
    with socket.socket(family, socket.SOCK_STREAM if proto == "TCP" else socket.SOCK_DGRAM) as s:
        if proto == "TCP":
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            s.bind((addr, int(port)))
        except OSError as e:
            if e.errno != errno.EADDRINUSE:
                raise
            print("busy")
            break
PY
}
wait_port_free() { # wait_port_free TCP|UDP PORT
  local said="" now
  while true; do
    now="$(port_state "$1" "$2")" # not in a condition: set -e stops up.sh when the trial itself fails
    [ "$now" = busy ] || break
    if [ "$SECONDS" -ge "$port_deadline" ]; then
      echo "$1 port $2 is already in use on this machine; pick another TEST_HOST_PORT." >&2
      exit 1
    fi
    [ -n "$said" ] || echo "$1 port $2 is in use; waiting for it to come free ..."
    said=1
    sleep 0.5
  done
}
for p in "${tcp_ports[@]}"; do wait_port_free TCP "$p"; done
for p in "${udp_ports[@]}"; do wait_port_free UDP "$p"; done

mkdir -p "$state/home"
chmod 700 "$state"
creds="$state/credentials.env"
if [ ! -f "$creds" ]; then
  (
    umask 077
    {
      echo "TEST_HOST_USER=lumen"
      echo "TEST_HOST_PASS=$(head -c 18 /dev/urandom | base64 | tr -d '/+=')"
    } >"$creds"
  )
fi
# shellcheck disable=SC1090
. "$creds"
{
  echo "TEST_HOST_PORT=$port"
  echo "TEST_HOST_ADDR=127.0.0.1"
} >"$state/host.env"

publish=()
if [ -n "$bind" ]; then
  # Every client port but the web UI (port+1), which keeps its credentials to this machine. These go
  # before the 127.0.0.1 ones: Docker 29 fails with "address already in use" on a TCP port published
  # on 127.0.0.1 first and on a second address after.
  for p in "${tcp_ports[@]}"; do
    [ "$p" = $((port + 1)) ] || publish+=(-p "$bind:$p:$p/tcp")
  done
  for p in "${udp_ports[@]}"; do publish+=(-p "$bind:$p:$p/udp"); done
fi
for p in "${tcp_ports[@]}"; do publish+=(-p "127.0.0.1:$p:$p/tcp"); done
for p in "${udp_ports[@]}"; do publish+=(-p "127.0.0.1:$p:$p/udp"); done

gpu=()
encoder="${TEST_HOST_ENCODER:-}"
render_node=""
if [ "$encoder" = "vaapi" ]; then
  render_node="${TEST_HOST_RENDER_NODE:-/dev/dri/renderD128}"
  if [ ! -c "$render_node" ]; then
    echo "TEST_HOST_ENCODER=vaapi needs a GPU render node; $render_node is not one." >&2
    exit 1
  fi
  # Only the render node (encode, no display), and its group so the person's uid may open it.
  gpu=(--device "$render_node" --group-add "$(stat -c %g "$render_node")")
elif [ -n "$encoder" ]; then
  echo "TEST_HOST_ENCODER must be unset or vaapi, not $encoder." >&2
  exit 2
fi

# No --device /dev/uinput: input from a stream would then reach this machine's own desktop.
docker run -d --name "$name" \
  --user "$(id -u):$(id -g)" \
  "${gpu[@]}" \
  -e TEST_HOST_ENCODER="$encoder" \
  -e TEST_HOST_RENDER_NODE="$render_node" \
  -e HOME=/state/home \
  -e TEST_HOST_PORT="$port" \
  -e TEST_HOST_RES="$res" \
  -e TEST_HOST_LOG_LEVEL="${TEST_HOST_LOG_LEVEL:-}" \
  -v "$state:/state" \
  --shm-size 256m \
  "${publish[@]}" \
  "$image" >/dev/null

echo "Waiting for Sunshine on 127.0.0.1:$port ..."
for _ in $(seq 1 60); do
  if curl -fsS -m 2 "http://127.0.0.1:$port/serverinfo" >/dev/null 2>&1; then
    echo "Test host is up."
    echo "  serverinfo: http://127.0.0.1:$port/serverinfo"
    echo "  web UI:     https://127.0.0.1:$((port + 1))  (credentials in $creds)"
    echo "  pair:       scripts/test-host/pin.sh <PIN>  while the client waits for its PIN"
    exit 0
  fi
  if [ "$(docker container inspect -f '{{.State.Running}}' "$name")" != "true" ]; then
    echo "The container stopped. Its log:" >&2
    docker logs "$name" 2>&1 | tail -40 >&2
    exit 1
  fi
  sleep 1
done
echo "Sunshine did not answer within 60 s. Last log lines:" >&2
docker logs "$name" 2>&1 | tail -40 >&2
exit 1
