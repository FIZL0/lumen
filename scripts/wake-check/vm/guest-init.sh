#!/bin/bash
# The first process of the virtual computer: starts the Test host, then takes commands on the second serial port.
#   sleep   suspend to RAM; the computer goes on from here once something wakes it
mount -t proc proc /proc
mount -t sysfs sys /sys
mount -t devtmpfs dev /dev 2>/dev/null
mkdir -p /dev/pts /dev/shm
mount -t devpts devpts /dev/pts
mount -t tmpfs -o mode=1777 tmpfs /dev/shm
mount -t tmpfs -o mode=1777 tmpfs /tmp
mount -t tmpfs tmpfs /run
argument() { sed -n "s/.*\\b$1=\\([^ ]*\\).*/\\1/p" /proc/cmdline; }
hostname lumen-sleeper
ip link set lo up
card=""
for _ in $(seq 1 50); do
  for dev in /sys/class/net/*; do [ "${dev##*/}" = lo ] || card="${dev##*/}"; done
  [ -z "$card" ] || break
  sleep 0.2
done
ip address add "$(argument lumen_ip)" dev "$card"
ip link set "$card" up
TEST_HOST_PORT="$(argument lumen_port)" HOME=/state/home TEST_HOST_LOG_LEVEL=info \
  setpriv --reuid "$(stat -c %u /state/home)" --regid "$(stat -c %g /state/home)" --clear-groups \
  /usr/local/bin/lumen-test-host &
stty -F /dev/ttyS1 raw -echo
exec 3<>/dev/ttyS1
echo "guest: ready, card $card, sleep states $(cat /sys/power/mem_sleep)"
while read -r command <&3; do
  case "$command" in
    sleep)
      echo "guest: going to sleep"
      echo mem >/sys/power/state
      echo "guest: awake again (suspends so far: $(cat /sys/power/suspend_stats/success))"
      ;;
  esac
done
