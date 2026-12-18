#!/usr/bin/env bash
# Start the Apollo test host: a Windows 11 VM (dockurr/windows) in Docker on the T490 test bench, with
# Apollo installed unattended and its ports published on the T490's tailnet address. Run it on the desktop;
# it drives the T490 over ssh. Never on this desktop: the desktop's own `windows-vm` is off limits.
# See docs/test-host.md, "Apollo test host on the T490".
#
# Usage: scripts/apollo-host/up.sh
# The first start downloads Windows and installs it with Apollo: about 30-60 min on the T490. Later starts
# reuse the VM's disk and answer in a few minutes. Exit 0 once Apollo's serverinfo answers on the tailnet.
#
# Settings (environment):
#   APOLLO_HOST_SSH    ssh name of the T490 (default tp)
#   APOLLO_HOST_STATE  this desktop's state folder (default ~/.local/share/lumen-apollo-host): web UI
#                      login, the VM's ssh key, host.env. Mode 700, never committed or logged.
#   APOLLO_HOST_PORT   Apollo's base port (default 57989): the T490's own Sunshine has the stock 47989
#   APOLLO_HOST_WAIT   seconds to wait for serverinfo (default 5400)
#   APOLLO_HOST_RAM, APOLLO_HOST_CPUS, APOLLO_HOST_DISK  the VM's size (default 6G, 4, 64G)
#   APOLLO_HOST_WINDOWS  dockurr/windows VERSION (default 11)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tp="${APOLLO_HOST_SSH:-tp}"
state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
port="${APOLLO_HOST_PORT:-57989}"
wait_s="${APOLLO_HOST_WAIT:-5400}"
ram="${APOLLO_HOST_RAM:-6G}"
cpus="${APOLLO_HOST_CPUS:-4}"
disk="${APOLLO_HOST_DISK:-64G}"
windows="${APOLLO_HOST_WINDOWS:-11}"
name="lumen-apollo-host"
# The folder on the T490, relative to its user's home.
rdir=".local/share/lumen-apollo-host"
image="dockurr/windows@sha256:16fd7c39a3e48bb946d29c59dc6015942e5b900a1fa5d7e5552053bfc48ee2ea"
apollo_url="https://github.com/ClassicOldSong/Apollo/releases/download/v0.4.6/Apollo-0.4.6.exe"
apollo_sha="42b2aefaacb3474511517a56b96ee9f0517f30ac38b5dd2fda9fd5b478f5021a"
ssh_url="https://github.com/PowerShell/Win32-OpenSSH/releases/download/10.0.0.0p2-Preview/OpenSSH-Win64-v10.0.0.0.msi"
ssh_sha="ddec9c53864280759cf9f74791cefd387100e3946aa849a1c138a4ed1b96b7d9"

die() { echo "apollo-host: $*" >&2; exit 1; }
say() { echo "apollo-host: $*"; }
on_tp() { ssh -o BatchMode=yes -o ConnectTimeout=15 "$tp" "$@"; }

case "$port" in ''|*[!0-9]*) die "APOLLO_HOST_PORT must be a number" ;; esac
[ "$port" -ge 1030 ] && [ "$port" -le 65500 ] || die "APOLLO_HOST_PORT must be between 1030 and 65500"
command -v curl >/dev/null || die "needs curl"
on_tp true 2>/dev/null || die "the T490 ($tp) does not answer ssh: is it on and on the tailnet?"

# 1. This desktop's state: web UI login, the VM's ssh key. Generated once, kept between starts.
mkdir -p "$state"
chmod 700 "$state"
if [ ! -f "$state/credentials.env" ]; then
  umask 077
  {
    echo "APOLLO_USER=lumen"
    echo "APOLLO_PASS=$(head -c 18 /dev/urandom | base64 | tr -d '/+=' | head -c 24)"
    echo "WINDOWS_PASS=$(head -c 18 /dev/urandom | base64 | tr -d '/+=' | head -c 24)"
  } >"$state/credentials.env"
fi
[ -f "$state/key" ] || ssh-keygen -q -t ed25519 -N '' -C lumen-apollo-host -f "$state/key"
# shellcheck disable=SC1091
. "$state/credentials.env"

# 2. The T490: KVM, Docker, its tailnet address, and no clash with its own Sunshine.
on_tp 'test -c /dev/kvm' || die "the T490 has no /dev/kvm"
on_tp 'sudo -n true' || die "the T490's sudo asks for a password"
if ! on_tp 'systemctl is-active -q docker'; then
  say "starting Docker on the T490 (not enabled at boot)"
  on_tp 'sudo -n systemctl start docker'
fi
addr="$(on_tp 'tailscale ip -4' | head -1)"
[ -n "$addr" ] || die "the T490 has no tailnet address"
tcp_ports="$((port - 5)) $port $((port + 1)) $((port + 21))"
udp_first=$((port + 9))
udp_last=$((port + 21))

running="$(on_tp "sudo -n docker inspect -f '{{.State.Running}}' $name 2>/dev/null" || true)"
if [ "$running" != "true" ]; then
  # Refuse ports the T490 already uses (its own Sunshine has 47984-48010).
  used="$(on_tp 'sudo -n ss -Hltnu' | awk '{print $5}' | sed 's/.*://' | sort -un)"
  for p in $tcp_ports $(seq "$udp_first" "$udp_last") 8006 2222; do
    if grep -qx "$p" <<<"$used"; then
      die "port $p is already in use on the T490: pick another APOLLO_HOST_PORT"
    fi
  done
fi

# 3. The VM's OEM folder: what install.ps1 needs at the first logon. Only for a fresh disk.
fresh="$(on_tp "test -n \"\$(ls -A $rdir/storage 2>/dev/null)\" && echo no || echo yes")"
on_tp "mkdir -p $rdir/oem $rdir/storage && chmod 700 $rdir"
if [ "$fresh" = "yes" ]; then
  say "fresh VM: putting Apollo 0.4.6, OpenSSH and the install script in its OEM folder"
  fetch() { # file url sha256: download on the T490 unless the right file is already there
    on_tp "cd $rdir/oem && { echo '$3  $1' | sha256sum -c --status 2>/dev/null ||
      { curl -fsSL -o '$1' '$2' && echo '$3  $1' | sha256sum -c --status; }; }" ||
      die "could not download $1 on the T490, or its sha256 did not match"
  }
  fetch Apollo-setup.exe "$apollo_url" "$apollo_sha"
  fetch openssh.msi "$ssh_url" "$ssh_sha"
  on_tp "cat > $rdir/oem/install.bat" <"$here/oem/install.bat"
  on_tp "cat > $rdir/oem/install.ps1" <"$here/oem/install.ps1"
  on_tp "cat > $rdir/oem/key.pub" <"$state/key.pub"
  echo "$port" | on_tp "cat > $rdir/oem/apollo-port.txt"
  printf '%s\n%s\n' "$APOLLO_USER" "$APOLLO_PASS" | on_tp "umask 077; cat > $rdir/oem/apollo-creds.txt"
fi
printf 'USERNAME=runner\nPASSWORD=%s\n' "$WINDOWS_PASS" | on_tp "umask 077; cat > $rdir/vm.env"

# 4. The container. Kept between starts with its disk, so later starts skip the install.
if [ "$running" = "true" ]; then
  say "the VM is already running"
elif on_tp "sudo -n docker inspect $name >/dev/null 2>&1"; then
  say "starting the stopped VM"
  on_tp "sudo -n docker start $name >/dev/null"
else
  publish=""
  for p in $tcp_ports; do publish+=" -p $addr:$p:$p/tcp"; done
  publish+=" -p $addr:$udp_first-$udp_last:$udp_first-$udp_last/udp"
  say "creating the VM (Windows $windows, $ram RAM, $cpus CPUs, $disk disk)"
  on_tp "sudo -n docker pull -q $image >/dev/null"
  on_tp "sudo -n docker run -d --name $name --device /dev/kvm --device /dev/net/tun --cap-add NET_ADMIN \
    --stop-timeout 120 --env-file \$HOME/$rdir/vm.env -e VERSION=$windows -e RAM_SIZE=$ram -e CPU_CORES=$cpus \
    -e DISK_SIZE=$disk -v \$HOME/$rdir/storage:/storage -v \$HOME/$rdir/oem:/oem \
    -p 127.0.0.1:8006:8006 -p 127.0.0.1:2222:22 $publish $image >/dev/null"
fi
printf 'APOLLO_HOST_ADDR=%s\nAPOLLO_HOST_PORT=%s\nAPOLLO_HOST_SSH=%s\n' "$addr" "$port" "$tp" >"$state/host.env"

# 5. Wait for Apollo's serverinfo on the tailnet.
url="http://$addr:$port/serverinfo"
say "waiting up to $wait_s s for $url (the screen: ssh -L 8006:127.0.0.1:8006 $tp, then http://127.0.0.1:8006)"
deadline=$((SECONDS + wait_s))
next_note=$SECONDS
while :; do
  if body="$(curl -fsS -m 5 "$url" 2>/dev/null)" && grep -q '<root' <<<"$body"; then
    break
  fi
  [ "$SECONDS" -lt "$deadline" ] || die "no serverinfo after $wait_s s; see the VM: sudo docker logs $name on the T490"
  if [ "$SECONDS" -ge "$next_note" ]; then
    last="$(on_tp "sudo -n docker logs --tail 1 $name 2>&1" | tr -d '\r' | cut -c1-120 || true)"
    say "$((SECONDS / 60)) min: ${last:-waiting}"
    next_note=$((SECONDS + 120))
  fi
  sleep 10
done
# The web UI login is in the VM now; drop the copy on the T490.
on_tp "rm -f $rdir/oem/apollo-creds.txt"

say "Apollo is up: $url"
say "pair: scripts/apollo-host/pin.sh <PIN> <device-name> while the client waits"
say "ssh into the VM: ssh -i $state/key -o UserKnownHostsFile=$state/known_hosts -J $tp -p 2222 runner@127.0.0.1"
