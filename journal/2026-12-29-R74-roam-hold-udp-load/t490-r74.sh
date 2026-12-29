#!/usr/bin/env bash
# R74, runs on the T490 (copied to ~/lumen-r74/ beside lumen, load.py and B134's probe.py).
#   t490-r74.sh pair HOST:PORT PIN
#   t490-r74.sh run NAME LOAD HOST PROBE_PORT LOAD_PORT PAIRS FAR NEAR
# LOAD: none; udp (load.py's sink, the desktop sends); stream (lumen connect in a headless sway, 20 Mbps);
# unmarked (the same with lumen-unmarked);
# check (lumen live-check: the same Stream received and decoded, no window); HOST is the address without a port.
# One run: the load, probe.py sending beside it, and PAIRS times a roam to FAR and one back to NEAR, 15 s apart.
# Run it as a systemd user service: ssh goes over that Wi-Fi.
set -euo pipefail

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
run="$XDG_RUNTIME_DIR/lumen-r74"
config() {
  mkdir -p "$dir/cfg/lumen"
  # 4:2:0, so the T490 decodes in hardware and its CPU is not the limit.
  printf '[settings]\naudio = false\ndiscover_lan = false\ndiscover_tailscale = false\nchroma = "yuv420"\nbitrate_kbps = 20000\n' >"$dir/cfg/lumen/lumen.toml"
}

case "$1" in
pair)
  config
  LUMEN_PAIR_PIN="$3" "$dir/lumen" live-check "$2" --config "$dir/cfg/lumen" --seconds 3 --no-audio
  ;;
run)
  name="$2" load="$3" host="$4" probe_port="$5" load_port="$6" pairs="$7" far="$8" near="$9"
  out="$dir/$name"
  seconds=$((pairs * 30 + 30))
  mkdir -p "$out" "$run"
  chmod 700 "$run"
  now() { date +%s.%3N; }
  log() { echo "$(now) $*" >>"$out/roam.log"; }
  rx() { cat /sys/class/net/wlp0s20f3/statistics/rx_bytes; }
  ap() { iw dev wlp0s20f3 link | awk '/Connected/ {print $3}'; }
  busy() { awk '/^cpu / {print $2+$3+$4+$7+$8, $2+$3+$4+$5+$6+$7+$8}' /proc/stat; }
  export XDG_CONFIG_HOME="$dir/cfg" ALSA_CONFIG_PATH=/dev/null
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
  unset DISPLAY SWAYSOCK HYPRLAND_INSTANCE_SIGNATURE
  case "$load" in
  udp) python3 "$dir/load.py" sink "$host" "$load_port" "$seconds" >"$out/load.log" 2>&1 & ;;
  stream | unmarked)
    bin="$dir/lumen"
    # unmarked: a throwaway build that asks the Host not to mark video and audio (README.md).
    [ "$load" = unmarked ] && bin="$dir/lumen-unmarked"
    export XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=wayland-1
    rm -f "$run/wayland-1" "$run/wayland-1.lock"
    printf 'output HEADLESS-1 resolution 1920x1080\ndefault_border none\n' >"$dir/sway.conf"
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$dir/sway.conf" >"$out/sway.log" 2>&1 &
    for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
    LUMEN_LOG=debug "$bin" connect "$host:61989" >"$out/lumen.log" 2>&1 &
    ;;
  check)
    LUMEN_LOG=debug "$dir/lumen" live-check "$host:61989" --config "$dir/cfg/lumen" --seconds "$seconds" \
      --no-audio >"$out/lumen.log" 2>&1 &
    ;;
  esac
  sleep 10
  log "start rx $(rx) ap $(ap) cpu $(busy)"
  python3 "$dir/probe.py" send "$host" "$probe_port" $((pairs * 30 + 10)) &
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
      log "after $to on $(ap) rx $(rx) cpu $(busy)"
    done
  done
  wait "$probe_pid"
  # Ending the service ends the load, lumen and sway with it.
  if [ "$load" = udp ]; then wait; fi
  ;;
esac
