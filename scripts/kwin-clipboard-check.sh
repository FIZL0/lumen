#!/usr/bin/env bash
# Live check of Clipboard sync on KDE's compositor (T186, F12): text copied on the Host without a Key combo (from a
# menu, say) is in both clipboards after the focus leaves lumen's window and comes back. B127 and B130 checked the
# same on sway. It is never part of the test gate.
#
# Usage: scripts/apollo-host/up.sh; scripts/kwin-clipboard-check.sh [ROUNDS]; scripts/apollo-host/down.sh
#   ROUNDS   how many quick rounds follow the slow one (default 10)
#
# What it does:
#   1. Starts a KWin of its own with only a virtual screen, so nothing opens on the person's screen and their
#      clipboard is not touched. bwrap gives it a read-only disk and no input devices or session bus of the person's.
#   2. Starts T58's probe window on the Apollo test host, pairs a fresh Client identity, opens a Stream in lumen's
#      window, and a terminal (foot) as the other window. A KWin script moves the focus between the two.
#   3. Copies text A here: it must reach the Host when the focus comes back. Puts text B in the Host's clipboard:
#      after the focus leaves, and after it comes back, both clipboards must hold B. Again with two lines (CRLF).
#   4. Repeats that quickly, ROUNDS times.
#
# Exit status 0 when every step passed, 1 otherwise. Logs go to target/kwin-clipboard-check/.
#
# Needs: kwin_wayland, bwrap, dbus-daemon, gdbus, foot, wl-clipboard, jq, curl, and the Apollo test host running.
# Limits: KWin alone, without Plasma's panel, so without its clipboard history (Klipper).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
out="$root/target/kwin-clipboard-check"
rounds="${1:-10}"
apollo="$root/journal/2026-12-28-T58-apollo-checks/apollo.sh"
state="${APOLLO_HOST_STATE:-$HOME/.local/share/lumen-apollo-host}"
client_name=lumen-kwin-check

# shellcheck source=scripts/desktop-check/session.sh
. "$here/desktop-check/session.sh"
need kwin_wayland bwrap dbus-daemon gdbus foot wl-copy wl-paste jq curl
[[ "$rounds" =~ ^[0-9]+$ ]] || fail "ROUNDS must be a number"
[ -f "$state/host.env" ] || fail "no Apollo test host here (start it with scripts/apollo-host/up.sh)"
# shellcheck disable=SC1091
. "$state/host.env"
address="$APOLLO_HOST_ADDR:$APOLLO_HOST_PORT"
curl -fsS -m 5 "http://$address/serverinfo" >/dev/null || fail "the Apollo test host does not answer"

mkdir -p "$out"
run="$(mktemp -d -p /tmp lkc.XXXXXX)"
pids=() probe="" paired=""
cleanup() {
  local i
  for ((i = ${#pids[@]} - 1; i >= 0; i--)); do
    kill "${pids[i]}" 2>/dev/null || true
    wait "${pids[i]}" 2>/dev/null || true
  done
  [ -z "$paired" ] || "$here/apollo-host/unpair.sh" "$client_name" || true
  [ -z "$probe" ] || bash "$apollo" teardown >"$out/teardown.log" 2>&1 || echo "teardown failed (log: $out/teardown.log)" >&2
  rm -rf -- "$run"
}
trap cleanup EXIT
nested_env
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/bus"

ok=1
check() { if [ "$1" = 1 ]; then echo "   pass: $2"; else echo "   FAIL: $2"; ok=0; fi; }

say "building lumen"
(cd "$root" && cargo build -q --release --locked -p lumen-app --bin lumen)
lumen="$root/target/release/lumen"

say "starting a private KWin with a virtual screen"
dbus-daemon --session --nofork --nopidfile --address="$DBUS_SESSION_BUS_ADDRESS" >"$out/dbus.log" 2>&1 &
pids+=($!)
for _ in $(seq 1 50); do [ -S "$run/bus" ] && break; sleep 0.1; done
render=()
for node in /dev/dri/renderD*; do render+=(--dev-bind "$node" "$node"); done
(
  unset WAYLAND_DISPLAY
  export QT_LOGGING_RULES="kwin_scripting.debug=true;js.debug=true" QT_FORCE_STDERR_LOGGING=1
  exec bwrap --die-with-parent --unshare-pid --ro-bind / / --dev /dev "${render[@]}" --proc /proc --tmpfs /run \
    --tmpfs /tmp --bind "$run" "$run" \
    kwin_wayland --virtual --width 1920 --height 1080 --socket wayland-1 --no-lockscreen --no-global-shortcuts
) >"$out/kwin.log" 2>&1 &
pids+=($!)
for _ in $(seq 1 50); do [ -S "$run/wayland-1" ] && break; sleep 0.2; done
[ -S "$run/wayland-1" ] || fail "KWin did not start (log: $out/kwin.log)"

# Gives the window of app id $1 the focus, and waits until KWin says that it has it.
n=0
focus() {
  local id js
  n=$((n + 1))
  js="$run/focus-$n.js"
  cat >"$js" <<JS
for (const w of workspace.windowList()) if (String(w.resourceClass) === "$1") workspace.activeWindow = w;
print("focus-$n " + (workspace.activeWindow ? workspace.activeWindow.resourceClass : "none"));
JS
  id="$(gdbus call --session --dest org.kde.KWin --object-path /Scripting \
    --method org.kde.kwin.Scripting.loadScript "$js" "focus-$n" | tr -dc '0-9-')"
  gdbus call --session --dest org.kde.KWin --object-path "/Scripting/Script$id" --method org.kde.kwin.Script.run >/dev/null
  for _ in $(seq 1 50); do grep -q "focus-$n $1\$" "$out/kwin.log" && return 0; sleep 0.1; done
  fail "KWin did not give $1 the focus: $(grep "focus-$n " "$out/kwin.log" || echo "no answer") (log: $out/kwin.log)"
}

host_text() { bash "$apollo" state | jq -j .clipboard; }
here_text() { timeout 10 wl-paste --no-newline 2>/dev/null || true; }
copy_here() { printf '%s' "$1" | timeout 10 wl-copy --type 'text/plain;charset=utf-8' >/dev/null 2>&1; }
# As one JSON string, so that line ends show.
quoted() { jq -Rsc .; }
# Puts $1 in the Host's clipboard and waits until the Host says that it holds it (the probe can be slow).
copy_on_host() {
  bash "$apollo" setclip "$1"
  for _ in $(seq 60); do
    [ "$(host_text | quoted)" != "$(printf '%s' "$1" | quoted)" ] || return 0
    sleep 0.5
  done
  fail "the Host never held: $1"
}
# Passes when both clipboards hold $2; $1 says when. The Host's must be the same to the byte; here a line may end in
# LF for the Host's CRLF.
both_hold() {
  local want want_lf host local_text
  want="$(printf '%s' "$2" | quoted)" want_lf="$(printf '%s' "$2" | tr -d '\r' | quoted)"
  host="$(host_text | quoted)" local_text="$(here_text | quoted)"
  [ "$host" = "$want" ] && { [ "$local_text" = "$want" ] || [ "$local_text" = "$want_lf" ]; } && hit=1 || hit=0
  check "$hit" "$1: Host=$host here=$local_text"
}

say "pairing with the Apollo test host, and its probe window"
probe=1
bash "$apollo" setup >"$out/probe.log" 2>&1 || fail "the probe did not start (log: $out/probe.log)"
printf '[settings]\naudio = false\ndiscover_lan = false\ndiscover_tailscale = false\n' >"$cfg/lumen/lumen.toml"
pin="$(shuf -i 1000-9999 -n 1)"
paired=1
LUMEN_PAIR_PIN="$pin" "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 3 --no-audio >"$out/pair.log" 2>&1 &
client=$!
"$here/apollo-host/pin.sh" "$pin" "$client_name" >"$out/pin.log" 2>&1 || { kill "$client"; fail "Apollo did not take the PIN (log: $out/pin.log)"; }
if ! wait "$client"; then
  # The first launch can beat pin.sh's grant (403): the Pairing is saved, so try again.
  for try in 1 2 3 4 5; do
    sleep 3
    "$lumen" live-check "$address" --config "$cfg/lumen" --seconds 3 --no-audio >>"$out/pair.log" 2>&1 && break
    [ "$try" != 5 ] || fail "pairing or the first Stream failed (log: $out/pair.log)"
  done
fi

say "a Stream in lumen's window, and a terminal beside it"
foot --app-id other-window sh -c 'exec sleep infinity' >"$out/foot.log" 2>&1 &
pids+=($!)
LUMEN_LOG=debug "$lumen" connect "$address" >"$out/lumen.log" 2>&1 &
lumen_pid=$!
pids+=("$lumen_pid")
sleep 8
copy_on_host "the probe answers $RANDOM"

for b in "B from the Host $RANDOM" $'line one Grüße\r\nline two '"$RANDOM"; do
  a="A from here $RANDOM"
  focus other-window
  sleep 2
  copy_here "$a"
  focus lumen
  sleep 3
  both_hold "text copied here, back in lumen's window" "$a"
  copy_on_host "$b"
  echo "   copied on the Host, still in lumen's window: here=$(here_text | quoted)"
  for when in "" " again"; do
    focus other-window
    sleep 3
    both_hold "left lumen's window$when" "$b"
    focus lumen
    sleep 3
    both_hold "came back$when" "$b"
  done
done

say "$rounds quick rounds"
good=0
for i in $(seq "$rounds"); do
  focus other-window
  sleep 1
  copy_here "A $i"
  focus lumen
  sleep 1
  copy_on_host "B $i"
  focus other-window
  sleep 1
  focus lumen
  sleep 2
  host="$(host_text)" local_text="$(here_text)"
  if [ "$host" = "B $i" ] && [ "$local_text" = "B $i" ]; then good=$((good + 1)); else echo "   round $i: Host=$host here=$local_text"; fi
done
[ "$good" = "$rounds" ] && hit=1 || hit=0
check "$hit" "both clipboards hold the Host's text in $good of $rounds rounds"

grep -q 'clipboard cannot be set without focus\|could not set the Wayland clipboard' "$out/lumen.log" && hit=0 || hit=1
check "$hit" "KWin let lumen set the clipboard without focus"
kill -0 "$lumen_pid" 2>/dev/null && hit=1 || hit=0
check "$hit" "lumen was still running at the end (log: $out/lumen.log)"

[ "$ok" = 1 ] || fail "some steps failed; logs in $out"
say "kwin-clipboard-check: OK"
