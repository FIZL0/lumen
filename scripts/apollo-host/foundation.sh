#!/usr/bin/env bash
# The Foundation test host: Foundation-Sunshine in a Windows VM with two or three displays (dockurr/windows in Docker, on
# the T490), the one kind of Host that lets a Client pick its display. For the next display Key combo (F25).
# Run it on the desktop; it drives the T490 over ssh and never touches this desktop's own windows-vm.
# See docs/test-host.md, "Foundation test host on the T490".
#
# Usage: scripts/apollo-host/foundation.sh COMMAND
#   up             start it. The first start installs Windows Server 2025 and Foundation-Sunshine unattended;
#                  later starts boot the same disk. Done once serverinfo answers.
#   pin PIN [NAME] enter a pairing PIN, as a person would in the web UI (retries for 60 s)
#   displays DIR   print the Host's /displays, asked with curl as the paired Client whose client-cert.pem and
#                  client-key.pem are in DIR
#   check          run lumen's window in a headless sway against it: pair, Stream, press the next display Key
#                  combo once for each display, and save each picture in target/foundation-check/
#   down [--purge] stop the VM and let the T490 sleep again. --purge also deletes the VM, its image, and the
#                  state here and on the T490.
#
# Settings (environment):
#   FOUNDATION_HOST_RUN    how to run a command on the T490 (default "agent-runner device ssh t490 --")
#   FOUNDATION_HOST_STATE  this desktop's state folder (default ~/.local/share/lumen-foundation-host): web UI
#                          login, the VM's ssh key, host.env. Mode 700, never committed or logged.
#   FOUNDATION_HOST_PORT   base port (default 27989): the T490's own Sunshine has the stock 47989
#   FOUNDATION_HOST_DISPLAYS  how many displays up gives the VM: 2 (the default) or 3
#   FOUNDATION_HOST_WAIT   seconds up waits for serverinfo (default 5400)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(dirname "$(dirname "$here")")"
read -ra tp <<<"${FOUNDATION_HOST_RUN:-agent-runner device ssh t490 --}"
state="${FOUNDATION_HOST_STATE:-$HOME/.local/share/lumen-foundation-host}"
port="${FOUNDATION_HOST_PORT:-27989}"
wait_s="${FOUNDATION_HOST_WAIT:-5400}"
count="${FOUNDATION_HOST_DISPLAYS:-2}"
name="lumen-foundation-host"
awake="lumen-foundation-awake" # the T490's unit that holds off sleep while the VM runs
rdir=".local/share/lumen-foundation-host" # on the T490, relative to its user's home
image="dockurr/windows@sha256:16fd7c39a3e48bb946d29c59dc6015942e5b900a1fa5d7e5552053bfc48ee2ea"
setup_url="https://github.com/AlkaidLab/foundation-sunshine/releases/download/v2026.1202.61647.%E6%9D%82%E9%B1%BC/Sunshine.v2026.1202.WindowsInstaller.exe"
setup_sha="fbbe7c2d6db755c95cc839fcf6b4c5ef2da2120c4a75a0c64327cd3458b0aef9"

say() { echo "foundation-host: $*"; }
die() { echo "foundation-host: $*" >&2; exit 1; }
# From the repo: agent-runner knows the project, and so its devices, by the folder.
on_tp() { (cd "$root" && "${tp[@]}" "$@"); }
usage() { sed -n '/^# Usage/,/^# Settings/p' "${BASH_SOURCE[0]}" | sed '$d; s/^# \{0,1\}//' >&2; exit 2; }

case "$port" in ''|*[!0-9]*) die "FOUNDATION_HOST_PORT must be a number" ;; esac
[ "$port" -ge 1030 ] && [ "$port" -le 65500 ] || die "FOUNDATION_HOST_PORT must be between 1030 and 65500"
case "$count" in 2|3) ;; *) die "FOUNDATION_HOST_DISPLAYS must be 2 or 3" ;; esac

up() {
  local addr running fresh p publish gpus had deadline next_note url body last
  on_tp true </dev/null || die "the T490 does not answer ssh"
  on_tp 'test -c /dev/kvm && sudo -n true' </dev/null || die "the T490 needs /dev/kvm and sudo without a password"
  # It suspended in the middle of an install once, on a low battery (T46).
  [ "$(on_tp 'cat /sys/class/power_supply/AC/online' </dev/null)" = 1 ] || die "the T490 is not on mains power: plug it in"

  # The port is set in the VM when it is installed.
  if [ -f "$state/host.env" ] && ! grep -qx "FOUNDATION_HOST_PORT=$port" "$state/host.env"; then
    die "the VM was installed with another port ($(grep PORT "$state/host.env")): use that, or down --purge first"
  fi
  mkdir -p "$state"
  chmod 700 "$state"
  if [ ! -f "$state/credentials.env" ]; then
    (
      umask 077
      {
        echo "WEB_USER=lumen"
        echo "WEB_PASS=$(head -c 32 /dev/urandom | base64 | tr -d '/+=\n' | head -c 24)"
        echo "WINDOWS_PASS=$(head -c 32 /dev/urandom | base64 | tr -d '/+=\n' | head -c 24)"
      } >"$state/credentials.env"
    )
  fi
  [ -f "$state/key" ] || ssh-keygen -q -t ed25519 -N '' -C lumen-foundation-host -f "$state/key"
  # shellcheck disable=SC1091
  . "$state/credentials.env"

  on_tp "systemctl is-active -q docker || sudo -n systemctl start docker" </dev/null
  on_tp "systemctl is-active -q $awake || sudo -n systemd-run --quiet --collect --unit=$awake \
    systemd-inhibit --what=sleep:idle:handle-lid-switch --who=lumen --why='Foundation test host' sleep infinity" </dev/null
  # Its LAN address: the T490's firewall (ufw-docker) lets LAN addresses reach a container, and no tailnet ones.
  addr="$(on_tp 'ip -4 route get 1.1.1.1' </dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p')"
  [ -n "$addr" ] || die "the T490 has no LAN address"

  running="$(on_tp "sudo -n docker inspect -f '{{.State.Running}}' $name 2>/dev/null || true" </dev/null)"
  if [ "$running" = true ]; then
    had="$(sed -n 's/^FOUNDATION_HOST_DISPLAYS=//p' "$state/host.env" 2>/dev/null || true)"
    [ "${had:-2}" = "$count" ] || die "the VM is running with ${had:-2} displays, not $count: down first"
    say "the VM is already running"
  else
    # down removes the container and keeps the VM's disk: each start publishes on the LAN address of the day.
    [ -z "$running" ] || on_tp "sudo -n docker rm $name >/dev/null" </dev/null
    fresh="$(on_tp "test -s $rdir/storage/data.img && echo no || echo yes" </dev/null)"
    on_tp "mkdir -p $rdir/oem $rdir/storage && chmod 700 $rdir" </dev/null
    if [ "$fresh" = yes ]; then
      say "fresh VM: putting Foundation-Sunshine's installer and the install script in its OEM folder"
      on_tp "cd $rdir/oem && { echo '$setup_sha  foundation-setup.exe' | sha256sum -c --status 2>/dev/null ||
        { curl -fsSL -o foundation-setup.exe '$setup_url' && echo '$setup_sha  foundation-setup.exe' | sha256sum -c --status; }; }" \
        </dev/null || die "could not download Foundation-Sunshine on the T490, or its sha256 did not match"
      for p in install.bat install.ps1 marks.ps1; do on_tp "cat >$rdir/oem/$p" <"$here/foundation/$p"; done
      on_tp "cat >$rdir/oem/key.pub" <"$state/key.pub"
      on_tp "cat >$rdir/oem/port.txt" <<<"$port"
      printf '%s\n%s\n' "$WEB_USER" "$WEB_PASS" | on_tp "umask 077; cat >$rdir/oem/creds.txt"
    fi
    printf 'USERNAME=runner\nPASSWORD=%s\n' "$WINDOWS_PASS" | on_tp "umask 077; cat >$rdir/vm.env"
    # The web UI (port+1) is not published: pin asks it from the T490 itself.
    publish="-p $addr:2222:22"
    for p in $((port - 5)) "$port" $((port + 21)); do publish+=" -p $addr:$p:$p/tcp"; done
    publish+=" -p $addr:$((port + 9))-$((port + 21)):$((port + 9))-$((port + 21))/udp"
    say "starting the VM (Windows Server 2025, $count displays)"
    # The other displays: a virtio GPU each, next to the image's own virtio-vga.
    gpus="-device virtio-gpu-pci,id=display2"
    [ "$count" = 2 ] || gpus+=" -device virtio-gpu-pci,id=display3"
    on_tp "sudo -n docker pull -q $image >/dev/null && sudo -n docker run -d --name $name \
      --device /dev/kvm --device /dev/net/tun --cap-add NET_ADMIN --stop-timeout 120 \
      --env-file \$HOME/$rdir/vm.env -e VERSION=2025 -e RAM_SIZE=6G -e CPU_CORES=4 -e DISK_SIZE=40G \
      -e ARGUMENTS='$gpus' \
      -v \$HOME/$rdir/storage:/storage -v \$HOME/$rdir/oem:/oem \
      -p 127.0.0.1:8006:8006 $publish $image >/dev/null" </dev/null
  fi
  printf 'FOUNDATION_HOST_ADDR=%s\nFOUNDATION_HOST_PORT=%s\nFOUNDATION_HOST_DISPLAYS=%s\n' "$addr" "$port" "$count" >"$state/host.env"

  url="http://$addr:$port/serverinfo"
  say "waiting up to $wait_s s for $url"
  deadline=$((SECONDS + wait_s))
  next_note=$SECONDS
  until body="$(curl -fsS -m 5 "$url" 2>/dev/null)" && grep -q '<root' <<<"$body"; do
    [ "$SECONDS" -lt "$deadline" ] || die "no serverinfo after $wait_s s; on the T490: sudo docker logs $name"
    if [ "$SECONDS" -ge "$next_note" ]; then
      last="$(on_tp "sudo -n docker logs --tail 1 $name 2>&1" </dev/null | tr -d '\r' | cut -c1-120 || true)"
      say "$((SECONDS / 60)) min: ${last:-waiting}"
      next_note=$((SECONDS + 120))
    fi
    sleep 10
  done
  # The login is in the VM now; drop the copies on the T490.
  on_tp "rm -f $rdir/oem/creds.txt $rdir/vm.env" </dev/null
  marks
  say "up: $url"
}

# Runs PowerShell from stdin in the VM.
in_vm() {
  ssh -q -i "$state/key" -p 2222 -o BatchMode=yes -o ConnectTimeout=10 -o StrictHostKeyChecking=accept-new \
    -o UserKnownHostsFile="$state/known_hosts" -o HostKeyAlias=lumen-foundation-host "runner@$addr" \
    'powershell -NoProfile -Command -'
}

# Puts this repo's marks.ps1 in a VM installed with another version of it, and starts it on the VM's desktop.
marks() {
  local new said
  new="$(base64 -w0 "$here/foundation/marks.ps1")"
  said="$(in_vm <<EOF
& {
\$ErrorActionPreference = 'Stop'
\$new = '$new'
\$old = [Convert]::ToBase64String([IO.File]::ReadAllBytes('C:\OEM\marks.ps1'))
if (\$new -ceq \$old) { 'marks.ps1 current'; exit 0 }
[IO.File]::WriteAllBytes('C:\OEM\marks.ps1', [Convert]::FromBase64String(\$new))
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { \$_.CommandLine -like '*-File C:\OEM\marks.ps1*' } | ForEach-Object { Stop-Process -Id \$_.ProcessId -Force }
\$run = New-ScheduledTaskAction -Execute powershell -Argument '-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\OEM\marks.ps1'
\$who = New-ScheduledTaskPrincipal -UserId runner -LogonType Interactive
Register-ScheduledTask -TaskName lumen-marks -Action \$run -Principal \$who -Force | Out-Null
Start-ScheduledTask -TaskName lumen-marks
'marks.ps1 updated'
}

EOF
  )" || true
  # One block, so an error ends it: its last line says that every step worked. The empty line after it runs it.
  grep -q '^marks.ps1 ' <<<"$said" || die "could not bring marks.ps1 up to date in the VM"
}

load_state() {
  [ -f "$state/host.env" ] || die "not set up: run foundation.sh up"
  # shellcheck disable=SC1091
  . "$state/credentials.env"
  # shellcheck disable=SC1091
  . "$state/host.env"
  count="${FOUNDATION_HOST_DISPLAYS:-2}" # what up gave the VM
}

pin() {
  local pin="${1:-}" device="${2:-lumen-live-check}" data config until
  case "$pin" in [0-9][0-9][0-9][0-9]) ;; *) die "the PIN must be 4 digits" ;; esac
  load_state
  # The PIN goes through jq's environment, and the login and PIN through curl's config on stdin, so no command this
  # runs shows them (the PIN is still on this script's own command line). tojson: the config wants the JSON body as
  # one quoted string. The web UI's certificate is self-signed.
  data="$(FOUNDATION_PIN="$pin" jq -n --arg name "$device" '{pin: env.FOUNDATION_PIN, name: $name} | tojson')"
  config="$(printf 'user = "%s:%s"\nheader = "Content-Type: application/json"\ndata = %s\n' \
    "$WEB_USER" "$WEB_PASS" "$data")"
  until=$((SECONDS + 60))
  while [ "$SECONDS" -lt "$until" ]; do
    if on_tp "curl -sS -k -m 10 -K - https://\$(sudo -n docker inspect -f '{{.NetworkSettings.Networks.bridge.IPAddress}}' $name):$((FOUNDATION_HOST_PORT + 1))/api/pin" \
      <<<"$config" 2>/dev/null | jq -e '.status == true or .status == "true"' >/dev/null 2>&1; then
      say "PIN accepted for $device"
      return 0
    fi
    sleep 1
  done
  die "the PIN was not taken within 60 s"
}

displays() {
  local dir="${1:-}"
  [ -f "$dir/client-cert.pem" ] && [ -f "$dir/client-key.pem" ] || die "no client-cert.pem and client-key.pem in '$dir'"
  load_state
  curl -fsS -k -m 10 --cert "$dir/client-cert.pem" --key "$dir/client-key.pem" \
    "https://$FOUNDATION_HOST_ADDR:$((FOUNDATION_HOST_PORT - 5))/displays?uniqueid=0123456789ABCDEF" | jq .
}

# Which display a screenshot shows, by marks.ps1's colour left of its text: 1 (blue), 2 (orange), 3 (green), or none of them
# with the colour, such as lumen's Host list after a Stream that ended.
shown() {
  magick "$1" -crop 40x40+400+300 +repage -resize 1x1! -format '%[fx:255*r] %[fx:255*g] %[fx:255*b]' info: |
    awk 'function near(r, g, b) { return ($1 - r) ^ 2 + ($2 - g) ^ 2 + ($3 - b) ^ 2 < 900 }
      { print near(65, 105, 225) ? 1 : near(255, 140, 0) ? 2 : near(46, 139, 87) ? 3 : "none (colour " $0 ")" }'
}

check() {
  local out run cfg address lumen pin client identity list want got i
  load_state
  out="$root/target/foundation-check"
  here="$root/scripts" # session.sh's own
  # shellcheck source=scripts/desktop-check/session.sh
  . "$here/desktop-check/session.sh"
  need sway grim xkbcli uv jq curl magick
  mkdir -p "$out"
  rm -f "$out"/*.log "$out"/*.png "$out"/displays*.json
  (cd "$root" && cargo build -q --release --locked -p lumen-app)
  lumen="$root/target/release/lumen"
  run="$(mktemp -d -t lumen-foundation.XXXXXX)"
  sway_pid="" lumen_pid="" device_pid=""
  # shellcheck disable=SC2064
  trap "kill \$lumen_pid \$device_pid \$sway_pid 2>/dev/null || true; rm -rf -- '$run'" EXIT
  nested_env
  start_sway
  start_device vkbd -
  address="$FOUNDATION_HOST_ADDR:$FOUNDATION_HOST_PORT"
  printf '[settings]\naudio = false\ndiscover_lan = false\ndiscover_tailscale = false\n' >"$cfg/lumen/lumen.toml"

  say "pairing a fresh Client identity"
  pin="$(shuf -i 1000-9999 -n 1)"
  LUMEN_PAIR_PIN="$pin" "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 5 --no-audio >"$out/pair.log" 2>&1 &
  client=$!
  pin "$pin" lumen-foundation-check
  wait "$client" || fail "pairing or the first Stream failed (log: $out/pair.log)"

  identity="$(dirname "$(find "$cfg" -name client-cert.pem | head -1)")"
  # Foundation leaves out a display that is being streamed, and gives one answer for 3 s: ask until the pairing's
  # Stream is gone.
  for _ in 1 2 3 4 5 6; do
    displays "$identity" >"$out/displays.json"
    list="$(jq '[.displays[] | select((.is_virtual // false) or (.friendly_name | test("zako"; "i")) | not)] | length' "$out/displays.json")"
    [ "$list" != "$count" ] || break
    sleep 4
  done
  jq -r '.displays[] | "   \(.display_name)  \(.friendly_name)  \(.device_id)  primary \(.is_primary)"' "$out/displays.json"
  # Foundation sends no is_virtual: that its virtual display driver is missing says both are the VM's own.
  [ "$(jq -r .vdd.state "$out/displays.json")" = driver_missing ] ||
    fail "the Host has a virtual display driver, so a listed display may be virtual ($out/displays.json)"
  [ "$list" = "$count" ] || fail "/displays lists $list displays that are not virtual, not $count ($out/displays.json)"
  # The round lumen must make: from the primary display through the Host's list, and back to it.
  want="$(jq -r '[.displays[] | {n: (.display_name | gsub("[^0-9]"; "")), p: .is_primary}] | (map(.p) | index(true)) as $i |
    (.[$i:] + .[:$i] + [.[$i]]) | map(.n) | join(" ")' "$out/displays.json")"

  say "a Stream in lumen's window, then the next display Key combo $count times"
  sleep 4 # past the 3 s Foundation repeats an answer: lumen's own request before the Stream gets a fresh one
  LUMEN_LOG=info NO_COLOR=1 "$lumen" connect "$address" >"$out/lumen.log" 2>&1 &
  lumen_pid=$!
  sleep 15
  grim "$out/start.png"
  got="$(shown "$out/start.png")"
  for ((i = 1; i <= count; i++)); do
    displays "$identity" >"$out/displays-during-stream-$i.json"
    say "/displays during the Stream lists: $(jq -r '[.displays[].display_name] | join(" ")' "$out/displays-during-stream-$i.json")"
    feed vkbd key:ctrl+alt+shift+n || fail "the Key combo was not typed"
    sleep 20
    grim "$out/press-$i.png"
    got+=" $(shown "$out/press-$i.png")"
  done
  say "display in each picture: $got; the Host's order: $want"
  grep "displays before the Stream" "$out/lumen.log" | grep -q "count=$count" ||
    fail "lumen did not get all $count displays before the Stream ($out/lumen.log)"
  [ "$got" = "$want" ] || fail "the Key combo did not go round the displays in the Host's order (see $out)"
  say "pass: the Key combo went round all $count displays and back to the first (pictures: $out)"
}

down() {
  case "${1:-}" in ""|--purge) ;; *) usage ;; esac
  on_tp true </dev/null || die "the T490 does not answer ssh"
  if on_tp "systemctl is-active -q docker && sudo -n docker inspect $name >/dev/null 2>&1" </dev/null; then
    on_tp "sudo -n docker stop -t 120 $name >/dev/null; sudo -n docker rm $name >/dev/null" </dev/null
    say "stopped the VM"
  fi
  on_tp "sudo -n systemctl stop $awake 2>/dev/null || true" </dev/null
  if [ "${1:-}" = --purge ]; then
    # The image needs Docker running to go: start it for that when it is stopped, and stop it again.
    on_tp "was=\$(systemctl is-active docker); sudo -n systemctl start docker
      if sudo -n docker image inspect $image >/dev/null 2>&1; then sudo -n docker rmi $image >/dev/null; fi; rc=\$?
      [ \"\$was\" = active ] || sudo -n systemctl stop docker.socket docker; exit \$rc" </dev/null ||
      die "could not delete the VM's image on the T490"
    # The container wrote the VM's files as root.
    on_tp "sudo -n rm -rf \$HOME/.local/share/lumen-foundation-host" </dev/null
    rm -f "$state/credentials.env" "$state/key" "$state/key.pub" "$state/known_hosts" "$state/host.env"
    rmdir "$state" 2>/dev/null || true
    say "deleted the VM and its state"
  fi
}

case "${1:-}" in
  up) up ;;
  pin) pin "${2:-}" "${3:-}" ;;
  displays) displays "${2:-}" ;;
  check) check ;;
  down) down "${2:-}" ;;
  *) usage ;;
esac; exit # on one line: an edit of this file while it runs changes nothing
