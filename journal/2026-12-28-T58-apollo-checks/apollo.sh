#!/usr/bin/env bash
# T58: the Apollo test host's side of the checks. Start it first (scripts/apollo-host/up.sh).
#   setup              copy the scripts to C:\lumen-t58, keep a copy of sunshine.conf, start the probe window
#   conf 'KEY = VAL'.. sunshine.conf as it was plus these lines, then restart Apollo
#   state | clear      what the probe saw | empty its text box
#   setclip TEXT       put TEXT in the Host's clipboard
#   freeze SECONDS | restart
#   vm COMMAND         run a command in the VM
#   log [N]            the last N lines of Apollo's log
#   teardown           put sunshine.conf back, stop the probe, delete C:\lumen-t58, restart Apollo
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
vmdir="${WINDOWS_VM_DIR:-$HOME/.local/share/windows-vm}"
opts=(-i "$vmdir/key" -o UserKnownHostsFile="$vmdir/known_hosts" -o BatchMode=yes -o ConnectTimeout=5 -o LogLevel=ERROR)
vm() { ssh "${opts[@]}" -p 2222 runner@127.0.0.1 "$@"; }
put() { scp -q "${opts[@]}" -P 2222 "$1" "runner@127.0.0.1:$2"; }
conf='C:\Program Files\Apollo\config\sunshine.conf'
restart() { vm 'powershell -NoProfile -Command "Restart-Service -Force ApolloService; (Get-Date).ToUniversalTime().ToString(\"HH:mm:ss.fff\") + \" ApolloService restarted\""'; }
tmp="$(mktemp -d)"; trap 'rm -r "$tmp"' EXIT
case "$1" in
  setup)
    vm 'if not exist C:\lumen-t58 mkdir C:\lumen-t58' >/dev/null
    put "$here/probe.ps1" C:/lumen-t58/; put "$here/freeze.ps1" C:/lumen-t58/
    vm "if not exist C:\\lumen-t58\\sunshine.conf copy \"$conf\" C:\\lumen-t58\\sunshine.conf" >/dev/null
    vm 'schtasks /Create /F /TN lumen-t58 /SC ONCE /ST 23:59 /IT /RU runner /TR "powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\lumen-t58\probe.ps1"' >/dev/null
    vm 'schtasks /Run /TN lumen-t58' ;;
  conf)
    shift
    vm 'type C:\lumen-t58\sunshine.conf' | tr -d '\r' >"$tmp/sunshine.conf"
    printf '\n' >>"$tmp/sunshine.conf"
    for l in "$@"; do # in place of the line with the same key
      grep -v "^${l%% *} = " "$tmp/sunshine.conf" >"$tmp/kept" || true
      { cat "$tmp/kept"; printf '%s\n' "$l"; } >"$tmp/sunshine.conf"
    done
    put "$tmp/sunshine.conf" C:/lumen-t58/new.conf
    vm "copy /y C:\\lumen-t58\\new.conf \"$conf\"" >/dev/null
    restart ;;
  state) vm 'type C:\lumen-t58\state.json' ;;
  clear) vm 'type nul > C:\lumen-t58\clear' ;;
  setclip) printf '%s' "$2" >"$tmp/clip"; put "$tmp/clip" C:/lumen-t58/setclip ;;
  freeze) vm "powershell -NoProfile -ExecutionPolicy Bypass -File C:\\lumen-t58\\freeze.ps1 -Seconds $2" ;;
  restart) restart ;;
  vm) shift; vm "$@" ;;
  log) vm "powershell -NoProfile -Command \"Get-Content -Tail ${2:-40} 'C:\\Program Files\\Apollo\\config\\sunshine.log'\"" ;;
  teardown)
    vm 'schtasks /End /TN lumen-t58 & schtasks /Delete /F /TN lumen-t58' || true
    vm "copy /y C:\\lumen-t58\\sunshine.conf \"$conf\""
    vm 'rmdir /s /q C:\lumen-t58'
    restart ;;
esac
