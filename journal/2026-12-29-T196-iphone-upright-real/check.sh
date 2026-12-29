#!/usr/bin/env bash
# T196 on the iPhone 15 Pro: held upright, is an Apollo Host's Virtual display clear of the status bar and the
# Keyboard toolbar? Run one step at a time and look at the pictures (target/iphone-check/shots/).
# Usage: IPHONE_ME=T196 bash check.sh lock|install|pair|marks|tap X Y|shot NAME|turn PORTRAIT|turn LANDSCAPE|unmark|uninstall|unlock
# To connect, tap the Host's row (400 660 with one saved Host).
# Needs scripts/iphone-check.sh build and sign, and the Apollo test host started with
# APOLLO_HOST_BIND="127.0.0.1 <LAN address>" scripts/apollo-host/up.sh; APOLLO_LAN is that LAN address.
set -u
cd "$(dirname "$0")/../.." || exit 1
step="${1:?a step}"
shift
# shellcheck disable=SC1091
. scripts/iphone-check.sh
device_name=lumen-t196
vm() {
  ssh -i ~/.local/share/windows-vm/key -o UserKnownHostsFile=~/.local/share/windows-vm/known_hosts -o LogLevel=ERROR \
    -p 2222 runner@127.0.0.1 "$@"
}

if [ "$step" = lock ]; then
  phone_lock
  exit
fi
[ "$("$ui" state 2>/dev/null | head -n 1)" = "$me" ] || { echo "the phone's lock is not ours"; exit 75; }

case "$step" in
  install)
    u wake
    (cd "$rig" && timeout 60 ios --udid="$udid" uninstall "$bundle" >/dev/null 2>&1) || true
    u install "$out/Lumen-signed.ipa" --as-is
    launch_logged
    sleep 5
    local_network_accept
    sleep 3
    shot t196-hosts
    ;;
  pair)
    at="${APOLLO_LAN:?the LAN address}:27989"
    xy="$(wait_word Add)" || exit 1
    tap ${xy% *} ${xy#* }
    sleep 3
    u type "$at"
    sleep 1
    shot t196-typed
    xy="$(wait_word Pair)" || exit 1
    tap ${xy% *} ${xy#* }
    pin=
    for _ in $(seq 1 10); do
      sleep 2
      local_network_accept
      shot _pin >/dev/null
      pin="$(ocr "$shots/_pin.png" pin)"
      [ -n "$pin" ] && break
    done
    [ -n "$pin" ] || { echo "no PIN on the phone"; exit 1; }
    scripts/apollo-host/pin.sh "$pin" "$device_name"
    rm -f "$shots/_pin.png"
    sleep 3
    shot t196-paired
    ;;
  marks)
    # B148a's strips: a labelled line every 16 px over the top 96 px of each display, in the logged-in session.
    vm 'mkdir C:\lumen-t196 2>nul & ver'
    scp -i ~/.local/share/windows-vm/key -o UserKnownHostsFile=~/.local/share/windows-vm/known_hosts -o LogLevel=ERROR \
      -P 2222 journal/2026-12-29-B148a-zoomed-clear-rows/marks.ps1 runner@127.0.0.1:C:/lumen-t196/marks.ps1
    vm 'schtasks /create /f /tn lumen-t196 /sc once /st 00:00 /it /tr "powershell -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\lumen-t196\marks.ps1" & schtasks /run /tn lumen-t196'
    ;;
  unmark)
    vm 'schtasks /end /tn lumen-t196 & schtasks /delete /f /tn lumen-t196 & rmdir /s /q C:\lumen-t196'
    ;;
  shot) shot "t196-$1" ;;
  tap) tap "$1" "$2" ;;
  turn)
    # A WebDriverAgent that was started again has no session, and /orientation needs one.
    [ -n "$(wda_sid)" ] || wda -X POST -H 'Content-Type: application/json' -d '{"capabilities":{}}' \
      http://127.0.0.1:8100/session >/dev/null
    wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)/orientation" \
      -d "{\"orientation\":\"$1\"}"
    ;;
  uninstall) (cd "$rig" && timeout 60 ios --udid="$udid" uninstall "$bundle") ;;
  unlock) "$ui" unlock "$me" ;;
  *) echo "no step $step"; exit 2 ;;
esac
