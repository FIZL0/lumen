#!/usr/bin/env bash
# The lock on this desktop's windows-vm, shared by every project that uses the VM.
# See docs/test-host.md, "Sharing windows-vm with other projects".
#
# Usage: scripts/apollo-host/vm-lock.sh take NAME     hold the VM as NAME, until `release NAME` or a reboot
#        scripts/apollo-host/vm-lock.sh release NAME  give it back
#        scripts/apollo-host/vm-lock.sh status NAME   does anyone but NAME hold it? Changes nothing.
#
# Exit status: 0 done (status: nobody else holds it), 75 another holds it (line 1 says who), 1 or 2 an error.
#
# The lock is flock's, on windows-vm's `lock` file: a program that only runs `flock` on that file is kept out too,
# and keeps us out. `take` leaves a small background process that holds it, because the VM is used over many
# commands; that process writes its pid, NAME and the time to `holder` beside the lock.
# A project that takes no lock shows only by its open ssh connections to the VM (127.0.0.1:2222), so those count
# as another holder, unless NAME itself holds the lock.
#
# Settings: WINDOWS_VM_DIR (default ~/.local/share/windows-vm).
set -euo pipefail

vmdir="${WINDOWS_VM_DIR:-$HOME/.local/share/windows-vm}"
lock="$vmdir/lock"
holder="$vmdir/holder"
usage() { echo "usage: vm-lock.sh take|release|status NAME" >&2; exit 2; }
fail() { echo "vm-lock: $*" >&2; exit 1; }

[ $# -eq 2 ] || usage
cmd="$1"
me="$2"
case "$me" in ''|*[!A-Za-z0-9._-]*) echo "vm-lock: NAME is letters, digits, . _ and -" >&2; exit 2 ;; esac
[ -d "$vmdir" ] || fail "there is no $vmdir: no windows-vm on this desktop"
command -v flock >/dev/null || fail "needs flock"

# The holder's pid, name and time, when the file is true: that process still has the lock file open (its fd 9).
pid="" who="" since=""
read_holder() {
  pid="" who="" since=""
  [ -f "$holder" ] || return 0
  read -r pid who since <"$holder" || true
  case "$pid" in ''|*[!0-9]*) pid="" ;; esac
  if [ -z "$pid" ] || ! [ "/proc/$pid/fd/9" -ef "$lock" ]; then pid="" who="" since=""; fi
}
# A shared try, for a moment: two checks at once do not see each other as a holder.
locked() { [ -e "$lock" ] && ! flock -n -s "$lock" true; }
ssh_open() {
  command -v ss >/dev/null || return 1
  [ -n "$(ss -Htn state established '( dst 127.0.0.1 and dport = :2222 )' 2>/dev/null)" ]
}
# Exits 75 when another holds the VM. Returns 0 when NAME holds it (pid is set) or nobody does.
refuse_other() {
  read_holder
  if [ -n "$pid" ]; then
    [ "$who" != "$me" ] || return 0
    echo "$who holds windows-vm since $since"
    exit 75
  fi
  if locked; then
    echo "another program holds windows-vm's lock ($lock)"
    exit 75
  fi
  if ssh_open; then
    echo "someone is connected to windows-vm over ssh (127.0.0.1:2222) without taking its lock"
    exit 75
  fi
}

case "$cmd" in
  status) refuse_other ;;
  take)
    refuse_other
    [ -z "$pid" ] || exit 0
    # The background process: takes the lock, says so in `holder`, and sleeps until release ends it.
    # shellcheck disable=SC2016
    setsid bash -c '
      exec 9>>"$1" || exit 1
      flock -w 1 9 || exit 1
      printf "%s %s %s\n" "$$" "$3" "$(date "+%Y-%m-%d %H:%M")" >"$2.$$" && mv "$2.$$" "$2" || exit 1
      exec sleep infinity' windows-vm-lock "$lock" "$holder" "$me" </dev/null >/dev/null 2>&1 &
    child=$!
    # Until it holds the lock or has given up: one still waiting could take the lock after we said no.
    for _ in $(seq 50); do
      read_holder
      [ "$pid" != "$child" ] || exit 0
      kill -0 "$child" 2>/dev/null || break
      sleep 0.1
    done
    kill "$child" 2>/dev/null || true
    # Two takes at once: only one got the lock.
    refuse_other
    [ -n "$pid" ] || fail "could not take $lock"
    ;;
  release)
    read_holder
    [ -n "$pid" ] || exit 0
    if [ "$who" != "$me" ]; then
      echo "$who holds windows-vm since $since"
      exit 75
    fi
    rm -f "$holder"
    kill "$pid"
    ;;
  *) usage ;;
esac
