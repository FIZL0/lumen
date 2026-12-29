#!/usr/bin/env bash
# R71, runs on the T490 (copied to ~/lumen-r71/ beside the lumen binary and B134's probe.py).
#   t490-r71.sh pair HOST:PORT PIN
#   t490-r71.sh run NAME KBPS HOST:PORT PROBE_PORT PAIRS FAR NEAR
# One run: lumen streaming at KBPS in a headless sway (KBPS 0: no Stream), probe.py sending beside it, and PAIRS
# times a roam to FAR and one back to NEAR, 15 s apart. Run it as a systemd user service: ssh goes over that Wi-Fi.
set -euo pipefail

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
run="$XDG_RUNTIME_DIR/lumen-r71"
config() {
  mkdir -p "$dir/cfg/lumen"
  # 4:2:0, so the T490 decodes in hardware and its CPU is not the limit.
  printf '[settings]\naudio = false\ndiscover_lan = false\ndiscover_tailscale = false\nchroma = "yuv420"\nbitrate_kbps = %s\n' "$1" >"$dir/cfg/lumen/lumen.toml"
}

case "$1" in
pair)
  config 0
  LUMEN_PAIR_PIN="$3" "$dir/lumen" live-check "$2" --config "$dir/cfg/lumen" --seconds 3 --no-audio
  ;;
run)
  name="$2" kbps="$3" host="$4" probe_port="$5" pairs="$6" far="$7" near="$8"
  out="$dir/$name"
  mkdir -p "$out" "$run"
  chmod 700 "$run"
  now() { date +%s.%3N; }
  log() { echo "$(now) $*" >>"$out/roam.log"; }
  rx() { cat /sys/class/net/wlp0s20f3/statistics/rx_bytes; }
  ap() { iw dev wlp0s20f3 link | awk '/Connected/ {print $3}'; }
  if [ "$kbps" != 0 ]; then
    # Only this line: pairing saved the Host in the same file.
    sed -i "s/^bitrate_kbps = .*/bitrate_kbps = $kbps/" "$dir/cfg/lumen/lumen.toml"
    export XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1 XDG_CONFIG_HOME="$dir/cfg" ALSA_CONFIG_PATH=/dev/null
    export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
    unset DISPLAY SWAYSOCK HYPRLAND_INSTANCE_SIGNATURE
    rm -f "$run/wayland-1" "$run/wayland-1.lock"
    printf 'output HEADLESS-1 resolution 1920x1080\ndefault_border none\n' >"$dir/sway.conf"
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$dir/sway.conf" >"$out/sway.log" 2>&1 &
    for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
    LUMEN_LOG=debug "$dir/lumen" connect "$host" >"$out/lumen.log" 2>&1 &
    sleep 10
  fi
  log "start rx $(rx) ap $(ap)"
  python3 "$dir/probe.py" send "${host%:*}" "$probe_port" $((pairs * 30 + 10)) &
  probe_pid=$!
  sleep 3
  for _ in $(seq 1 "$pairs"); do
    for to in far near; do
      bssid="$near"
      [ "$to" = far ] && bssid="$far"
      from="$(ap)"
      log "roam $to from $from"
      sudo -n wpa_cli -i wlp0s20f3 roam "$bssid" >/dev/null
      sleep 2
      log "moved $to to $(ap)"
      sleep 13
      log "after $to on $(ap) rx $(rx)"
    done
  done
  wait "$probe_pid"
  if [ "$kbps" != 0 ] && [ "$name" = shot ]; then grim -s 0.5 "$out/shot.png"; fi
  # Ending the service ends lumen and sway with it.
  ;;
esac
