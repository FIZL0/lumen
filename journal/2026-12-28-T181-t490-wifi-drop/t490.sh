#!/usr/bin/env bash
# T181, runs on the T490 (copied to ~/lumen-t181/ beside the lumen binary). README.md here says how it was used.
#   t490.sh pair HOST:PORT PIN    pair a fresh Client identity
#   t490.sh serve HOST:PORT       a headless sway with lumen streaming in it, until stopped
#   t490.sh drop NAME SECONDS     Wi-Fi off for SECONDS and on again, with a screenshot about every 0.5 s
#   t490.sh roam NAME BSSID...    move between access points of the same network, 15 s apart
# serve, drop and roam run as systemd user services, so they outlive the ssh connection that the drop cuts.
set -euo pipefail

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
run="$XDG_RUNTIME_DIR/lumen-t181"
stamp() { date +%H:%M:%S.%3N; }

case "$1" in
pair)
  mkdir -p "$dir/cfg/lumen"
  printf '[settings]\naudio = false\ndiscover_lan = false\ndiscover_tailscale = false\n' >"$dir/cfg/lumen/lumen.toml"
  LUMEN_PAIR_PIN="$3" "$dir/lumen" live-check "$2" --config "$dir/cfg/lumen" --seconds 3 --no-audio
  ;;
serve)
  mkdir -p "$run"
  chmod 700 "$run"
  export XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1 XDG_CONFIG_HOME="$dir/cfg" ALSA_CONFIG_PATH=/dev/null
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
  unset DISPLAY SWAYSOCK HYPRLAND_INSTANCE_SIGNATURE
  printf 'output HEADLESS-1 resolution 1920x1080\ndefault_border none\n' >"$dir/sway.conf"
  WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$dir/sway.conf" >"$dir/sway.log" 2>&1 &
  for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
  LUMEN_LOG=debug "$dir/lumen" connect "$2" >"$dir/lumen.log" 2>&1
  ;;
drop)
  out="$dir/$2"
  mkdir -p "$out"
  on() { sudo -n nmcli radio wifi on; }
  trap on EXIT
  # A second way back, should this script die: root's own timer turns Wi-Fi on again.
  sudo -n systemd-run --quiet --collect --on-active=90 --timer-property=AccuracySec=1s nmcli radio wifi on
  log() { echo "$(stamp) $*" >>"$out/drop.log"; }
  shots() {
    while :; do
      XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1 timeout 5 grim -t jpeg -s 0.5 "$out/$(stamp).jpg" || true
      sleep 0.4
    done
  }
  link() {
    local last="" now
    while :; do
      now="$(cat /sys/class/net/wlp0s20f3/operstate) $(ip -4 -o addr show wlp0s20f3 | awk '{print $4}')"
      [ "$now" = "$last" ] || log "link: $now"
      last="$now"
      sleep 0.1
    done
  }
  shots &
  shots_pid=$!
  link &
  link_pid=$!
  sleep 3
  log "wifi off"
  sudo -n nmcli radio wifi off
  sleep "$3"
  log "wifi on"
  on
  sleep 40
  log "end: radio $(nmcli radio wifi), $(nmcli -t -f DEVICE,STATE dev | grep '^wlp')"
  kill "$shots_pid" "$link_pid"
  ;;
roam)
  # t490.sh roam NAME BSSID...: move to each access point of the same network in turn, 15 s apart. A line every
  # 0.5 s holds the bytes received so far, so that a still picture can be told from video that does not arrive.
  out="$dir/$2"
  mkdir -p "$out"
  shift 2
  log() { echo "$(stamp) $*" >>"$out/roam.log"; }
  look() {
    while :; do
      log "rx $(cat /sys/class/net/wlp0s20f3/statistics/rx_bytes) tx $(cat /sys/class/net/wlp0s20f3/statistics/tx_bytes)"
      XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1 timeout 5 grim -t jpeg -s 0.5 "$out/$(stamp).jpg" || true
      sleep 0.4
    done
  }
  look &
  look_pid=$!
  sleep 3
  for bssid in "$@"; do
    log "roam to $bssid: $(sudo -n wpa_cli -i wlp0s20f3 roam "$bssid")"
    sleep 15
    log "now on $(iw dev wlp0s20f3 link | awk '/Connected/ {print $3}')"
  done
  kill "$look_pid"
  ;;
esac
