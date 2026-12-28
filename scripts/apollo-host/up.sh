#!/usr/bin/env bash
# Start the Apollo test host: Apollo 0.4.6 in this desktop's `windows-vm` (Docker, dockurr/windows, Windows
# Server 2025), its ports published on 127.0.0.1. The person lifted the windows-vm ban for this (T116).
# See docs/test-host.md, "Apollo test host on this desktop".
#
# Usage: scripts/apollo-host/up.sh
# It holds windows-vm's lock as lumen until down.sh (vm-lock.sh), and refuses (75) while another project uses the VM.
# What it does, each step only when needed:
#   1. publishes Apollo's ports on windows-vm: Docker cannot add ports to a container, so it recreates it with
#      the same image, settings and disk (the old one is kept, renamed, until the new one runs)
#   2. starts windows-vm and waits for its ssh
#   3. installs Apollo in it (pinned installer, base port, web UI login, firewall)
#   4. waits for Apollo's serverinfo on 127.0.0.1, and writes host.env with the address to stream from (the
#      container's bridge address: see step 5)
# The first run takes a few minutes; later runs only start the VM (10 s or so). Exit 0 once serverinfo
# answers.
#
# Settings (environment):
#   APOLLO_HOST_STATE  this desktop's state folder (default ~/.local/share/lumen-apollo-host): web UI login and
#                      host.env. Mode 700, never committed or logged.
#   APOLLO_HOST_PORT   Apollo's base port (default 27989): this desktop's own Sunshine has the stock 47989 and
#                      the Test host 57989. Below 32768, so no outgoing connection holds it.
#   APOLLO_HOST_BIND   addresses to publish the stream ports on (default 127.0.0.1; add the tailnet or LAN
#                      address, space separated, for a phone or the Mac). The web UI stays on 127.0.0.1.
#                      A run without an address it had before drops that address's ports (a recreate).
#   APOLLO_HOST_WAIT   seconds to wait for ssh and for serverinfo (default 600)
#   WINDOWS_VM_DIR     windows-vm's folder (default ~/.local/share/windows-vm): its ssh key and known_hosts
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
port="${APOLLO_HOST_PORT:-27989}"
bind="${APOLLO_HOST_BIND:-127.0.0.1}"
wait_s="${APOLLO_HOST_WAIT:-600}"
vmdir="${WINDOWS_VM_DIR:-$HOME/.local/share/windows-vm}"
name="windows-vm"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/lumen-apollo-host"
apollo_url="https://github.com/ClassicOldSong/Apollo/releases/download/v0.4.6/Apollo-0.4.6.exe"
apollo_sha="42b2aefaacb3474511517a56b96ee9f0517f30ac38b5dd2fda9fd5b478f5021a"

die() { echo "apollo-host: $*" >&2; exit 1; }
say() { echo "apollo-host: $*"; }
on_vm() {
  ssh -i "$vmdir/key" -o UserKnownHostsFile="$vmdir/known_hosts" -o BatchMode=yes -o ConnectTimeout=5 \
    -o LogLevel=ERROR -p 2222 runner@127.0.0.1 "$@"
}

case "$port" in ''|*[!0-9]*) die "APOLLO_HOST_PORT must be a number" ;; esac
[ "$port" -ge 1030 ] && [ "$port" -le 65500 ] || die "APOLLO_HOST_PORT must be between 1030 and 65500"
for t in curl jq docker ssh scp sha256sum; do command -v "$t" >/dev/null || die "needs $t"; done
docker inspect "$name" >/dev/null 2>&1 || die "there is no $name container on this desktop"
[ -f "$vmdir/key" ] || die "no ssh key for $name at $vmdir/key"
rc=0
other="$("$here/vm-lock.sh" take lumen 2>&1)" || rc=$?
[ "$rc" -ne 75 ] || { echo "apollo-host: $name is in use, not touching it: $other" >&2; exit 75; }
[ "$rc" -eq 0 ] || die "$other"
# A run that fails with the VM stopped gives it back; with the VM running, down.sh does.
give_back() {
  [ "$1" -eq 0 ] || [ "$(docker inspect -f '{{.State.Running}}' "$name" 2>/dev/null)" = "true" ] ||
    "$here/vm-lock.sh" release lumen || true
}
trap 'give_back $?' EXIT
tcp_ports="$((port - 5)) $port $((port + 1)) $((port + 21))"
udp_first=$((port + 9))
udp_last=$((port + 21))

# 1. This desktop's state: the web UI login, generated once and kept.
mkdir -p "$state"
chmod 700 "$state"
if [ ! -f "$state/credentials.env" ]; then
  (
    umask 077
    {
      echo "APOLLO_USER=lumen"
      echo "APOLLO_PASS=$(head -c 18 /dev/urandom | base64 | tr -d '/+=' | head -c 24)"
    } >"$state/credentials.env"
  )
fi
# shellcheck disable=SC1091
. "$state/credentials.env"

# 2. Apollo's ports on windows-vm. The web UI (port+1) only on 127.0.0.1; the rest on every APOLLO_HOST_BIND.
want() { # the "ip:port/proto" bindings windows-vm should have for Apollo
  local a p
  echo "127.0.0.1:$((port + 1))/tcp"
  for a in $bind; do
    for p in $((port - 5)) $port $((port + 21)); do echo "$a:$p/tcp"; done
    for p in $(seq "$udp_first" "$udp_last"); do echo "$a:$p/udp"; done
  done
}
have="$(docker inspect "$name" | jq -r '.[0].HostConfig.PortBindings // {} | to_entries[] |
  .key as $k | .value[] | "\(.HostIp):\(.HostPort)/\($k | split("/")[1])"')"
missing_ports="$(comm -23 <(want | sort -u) <(sort -u <<<"$have"))"
# Apollo's port range is port-5 .. port+21; a binding there that is not wanted any more (an address dropped
# from APOLLO_HOST_BIND) is stale, and recreating drops it, so the ports go back to what want() lists. That
# includes a binding in the range added by hand; one from another APOLLO_HOST_PORT is outside it and kept.
apollo_range() { # reads "ip:port/proto" lines, prints those in Apollo's port range
  local l p
  while IFS= read -r l; do
    [ -n "$l" ] || continue
    p="${l##*:}"; p="${p%/*}"
    case "$p" in ''|*[!0-9]*) continue ;; esac
    [ "$p" -ge $((port - 5)) ] && [ "$p" -le $((port + 21)) ] && echo "$l"
  done
  return 0
}
stale_ports="$(comm -13 <(want | sort -u) <(apollo_range <<<"$have" | sort -u))"
if [ -n "$missing_ports" ] || [ -n "$stale_ports" ]; then
  [ -z "$stale_ports" ] || say "dropping Apollo ports no longer in APOLLO_HOST_BIND: $(tr '\n' ' ' <<<"$stale_ports")"
  # Refuse ports this desktop already uses, except those windows-vm itself publishes already (a new
  # APOLLO_HOST_BIND address next to 127.0.0.1 reuses the same port numbers).
  used="$(ss -Hltnu | awk '{print $5}' | sed 's/.*://' | sort -un)"
  own="$(sed 's/.*:\([0-9]*\)\/.*/\1/' <<<"$have" | sort -un)"
  for p in $(sed 's/.*:\([0-9]*\)\/.*/\1/' <<<"$missing_ports" | sort -un); do
    grep -qx "$p" <<<"$own" && continue
    grep -qx "$p" <<<"$used" && die "port $p is already in use on this desktop: pick another APOLLO_HOST_PORT"
  done
  info="$(docker inspect "$name")"
  # Only these settings are copied below; refuse a container that has others, instead of losing them.
  extra="$(jq -r '.[0] | [
      (if .HostConfig.Privileged then "privileged" else empty end),
      (if (.HostConfig.Sysctls // {}) != {} then "sysctls" else empty end),
      (if .HostConfig.NetworkMode != "bridge" and .HostConfig.NetworkMode != "default" then "network \(.HostConfig.NetworkMode)" else empty end),
      (if ((.NetworkSettings.Networks // {}) | keys) != ["bridge"] then "other networks" else empty end),
      (if (.HostConfig.Mounts // []) != [] then "mounts" else empty end)
    ] | join(", ")' <<<"$info")"
  [ -z "$extra" ] || die "$name has settings up.sh would not copy ($extra): publish Apollo's ports by hand"
  img_cfg="$(docker image inspect "$(jq -r '.[0].Image' <<<"$info")" | jq -c '.[0].Config | [.Entrypoint, .Cmd]')"
  [ "$(jq -c '.[0].Config | [.Entrypoint, .Cmd]' <<<"$info")" = "$img_cfg" ] ||
    die "$name runs another command than its image's: publish Apollo's ports by hand"
  old="$name-before-apollo"
  docker inspect "$old" >/dev/null 2>&1 &&
    die "$old exists from an earlier run: check that $name works, then remove $old (docker rm $old)"
  say "recreating $name to change Apollo's published ports (same image, settings and disk)"
  stop_t="$(jq -r '.[0].Config.StopTimeout // 120' <<<"$info")"
  restart="$(jq -r '.[0].HostConfig.RestartPolicy.Name // "no" | if . == "" then "no" else . end' <<<"$info")"
  # Every binding it had (ssh on 2222, the screen on 8006), exactly as it was, but the stale ones; then Apollo's.
  keep="$(jq -r '.[0].HostConfig.PortBindings // {} | to_entries[] | .key as $k | .value[] |
    "\(.HostIp):\(.HostPort):\($k)"' <<<"$info" | while IFS= read -r k; do
      proto="${k##*/}"; rest="${k%:*}"; hp="${rest##*:}"; ip="${rest%:*}" # ip may hold colons (IPv6)
      grep -qxF "$ip:$hp/$proto" <<<"$stale_ports" || echo "$k"
    done)"
  args=(--name "$name")
  while IFS= read -r e; do args+=(-e "$e"); done < <(jq -r '.[0].Config.Env[] | select(startswith("PATH=") | not)' <<<"$info")
  while IFS= read -r b; do args+=(-v "$b"); done < <(jq -r '.[0].HostConfig.Binds // [] | .[]' <<<"$info")
  while IFS= read -r d; do args+=(--device "$d"); done < <(jq -r '.[0].HostConfig.Devices // [] | .[] | .PathOnHost' <<<"$info")
  while IFS= read -r c; do args+=(--cap-add "${c#CAP_}"); done < <(jq -r '.[0].HostConfig.CapAdd // [] | .[]' <<<"$info")
  args+=(--stop-timeout "$stop_t" --restart "$restart")
  # Its memory and CPU limits (someone may have set them with `docker update`), in bytes and in CPUs.
  while IFS= read -r l; do args+=("$l"); done < <(jq -r '.[0].HostConfig |
    (if (.Memory // 0) != 0 then "--memory=\(.Memory)", "--memory-swap=\(.MemorySwap)" else empty end),
    (if (.NanoCpus // 0) != 0 then "--cpus=\(.NanoCpus / 1000000000)" else empty end)' <<<"$info")
  while IFS= read -r k; do [ -n "$k" ] && args+=(-p "$k"); done <<<"$keep"
  while IFS= read -r w; do
    ip="${w%%:*}"; rest="${w#*:}"; p="${rest%/*}"; proto="${rest#*/}"
    grep -qx "$ip:$p:$p/$proto" <<<"$keep" || args+=(-p "$ip:$p:$p/$proto")
  done < <(want)
  image="$(jq -r '.[0].Image' <<<"$info")"
  if [ "$(docker inspect -f '{{.State.Running}}' "$name")" = "true" ]; then
    say "stopping $name first (Windows shuts down cleanly, up to $stop_t s)"
    docker stop -t "$stop_t" "$name" >/dev/null
  fi
  docker rename "$name" "$old"
  if ! docker create "${args[@]}" "$image" >/dev/null; then
    docker rename "$old" "$name"
    die "could not recreate $name; the old container has its name back (stopped: docker start $name)"
  fi
fi

# 3. Start windows-vm and wait for its ssh.
if [ "$(docker inspect -f '{{.State.Running}}' "$name")" != "true" ]; then
  say "starting $name"
  docker start "$name" >/dev/null
fi
deadline=$((SECONDS + wait_s))
until on_vm ver >/dev/null 2>&1; do
  [ "$SECONDS" -lt "$deadline" ] || die "no ssh into $name after $wait_s s; its screen: http://127.0.0.1:8006"
  sleep 5
done
# The recreated container boots and answers ssh: only now drop the old one.
if docker inspect "$name-before-apollo" >/dev/null 2>&1; then
  docker rm "$name-before-apollo" >/dev/null
  say "removed the old container $name-before-apollo"
fi

# 4. Apollo in the VM, once.
if ! on_vm 'if exist "C:\Program Files\Apollo\sunshine.exe" (exit 0) else (exit 1)' >/dev/null 2>&1; then
  mkdir -p "$cache"
  if ! echo "$apollo_sha  $cache/Apollo-setup.exe" | sha256sum -c --status 2>/dev/null; then
    say "downloading Apollo 0.4.6"
    curl -fsSL -o "$cache/Apollo-setup.exe" "$apollo_url"
    echo "$apollo_sha  $cache/Apollo-setup.exe" | sha256sum -c --status || die "Apollo's installer has the wrong sha256"
  fi
  say "installing Apollo 0.4.6 in $name (base port $port)"
  on_vm 'if not exist C:\lumen-apollo mkdir C:\lumen-apollo' >/dev/null
  scp -q -i "$vmdir/key" -o UserKnownHostsFile="$vmdir/known_hosts" -o BatchMode=yes -o LogLevel=ERROR -P 2222 \
    "$cache/Apollo-setup.exe" "$here/install.ps1" runner@127.0.0.1:C:/lumen-apollo/
  printf '%s\n%s\n' "$APOLLO_USER" "$APOLLO_PASS" |
    on_vm "powershell -NoProfile -ExecutionPolicy Bypass -File C:\\lumen-apollo\\install.ps1 -Port $port" ||
    die "Apollo's install failed; its log: C:\\lumen-apollo\\install.log in $name"
  on_vm 'del /q C:\lumen-apollo\Apollo-setup.exe' >/dev/null 2>&1 || true
fi
# The address Clients use: the container's Docker bridge address. dockurr/windows forwards every port there,
# TCP and UDP, to the VM. A Stream through the 127.0.0.1 ports pairs and launches but gets no video (T116:
# Docker's loopback UDP relay), so 127.0.0.1 is only for serverinfo and the web UI. The bridge address can
# change when the container restarts; up.sh writes it again each time.
addr="$(docker inspect -f '{{with index .NetworkSettings.Networks "bridge"}}{{.IPAddress}}{{end}}' "$name")"
[ -n "$addr" ] || die "$name has no address on Docker's bridge network"
printf 'APOLLO_HOST_ADDR=%s\nAPOLLO_HOST_PORT=%s\n' "$addr" "$port" >"$state/host.env"

# 5. Wait for Apollo's serverinfo.
url="http://127.0.0.1:$port/serverinfo"
say "waiting up to $wait_s s for $url"
deadline=$((SECONDS + wait_s))
until body="$(curl -fsS -m 5 "$url" 2>/dev/null)" && grep -q '<root' <<<"$body"; do
  [ "$SECONDS" -lt "$deadline" ] || die "no serverinfo after $wait_s s; the VM's screen: http://127.0.0.1:8006"
  sleep 5
done
say "Apollo is up: $url"
say "stream from $addr:$port (host.env); pair: scripts/apollo-host/pin.sh <PIN> <device-name> while the client waits"
