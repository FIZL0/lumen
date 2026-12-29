#!/usr/bin/env bash
# B133: link-run.sh old|new hold|slow OUT_DIR: one Stream from the Test host to the T490 with ~/lumen-t181/lumen-old or
# lumen-new, with a fault made in the Test host's network:
#   hold  6 times, 15 s apart: no video for 0.3 s, and nothing the Client sends on the Control stream arrives for 3.7 s
#         (what a roam did in B134's packet logs: video is back, the frame requests are not at the Host yet)
#   slow  after 8 s the Host's link carries 10 Mbps for the next 50 s (B72's netem line)
# Prints the lines that say what lumen did.
set -euo pipefail
which="$1" fault="$2" out="$3"
runner="$HOME/.local/bin/agent-runner"
on() { "$runner" device ssh t490 -- "$1"; }
mkdir -p "$out"
case "$fault" in
hold) do='for i in 1 2 3 4 5 6; do
  iptables -A INPUT -p udp --dport 61999 -j DROP; iptables -A OUTPUT -p udp --sport 61998 -j DROP
  sleep 0.3; iptables -D OUTPUT -p udp --sport 61998 -j DROP
  sleep 3.4; iptables -D INPUT -p udp --dport 61999 -j DROP; sleep 11.3; done' ;;
slow) do='tc qdisc add dev eth0 root netem rate 10mbit limit 60 delay 15ms; sleep 50; tc qdisc del dev eth0 root' ;;
esac
on "cd ~/lumen-t181 && rm -f lumen && cp lumen-$which lumen && systemd-run --user --collect --unit=b133-serve ./t490.sh serve $HOST_ADDR:61989"
# A desktop that scrolls all the time (B72's), so that the Stream fills its bitrate.
docker exec -d -e DISPLAY=:99 lumen-test-host-b133 xterm -geometry 200x60+0+0 -fs 10 -e \
  sh -c 'while :; do head -c 3000 /dev/urandom | base64; sleep 0.016; done'
docker run --rm --network container:lumen-test-host-b133 --cap-add NET_ADMIN alpine \
  sh -c "apk add -q iptables iproute2-tc; sleep 8; date -u +%T; $do"
on "systemctl --user stop b133-serve" || true
docker exec lumen-test-host-b133 pkill -f "[u]random" || true
"$runner" device copy "t490:lumen-t181/lumen.log" "$out/$fault-$which.log"
echo "== $fault $which"
sed 's/\x1b\[[0-9;]*m//g' "$out/$fault-$which.log" | grep -E "lower bitrate|stopped answering|back after a gap|Stream started" || true
