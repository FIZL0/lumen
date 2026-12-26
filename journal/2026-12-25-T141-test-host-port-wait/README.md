# T141: Test host waits for a held port

## What was done
`up.sh` once failed with "UDP port 57999 is already in use", though the port was free moments later. The default ports lie in Linux's usual outgoing-socket range (32768-60999), so any program can hold one briefly. Now the image is built before the port check, so a port cannot be taken while it builds. Then `up.sh` waits up to 15 s, one limit shared by all ports, trying every 0.5 s, and says once which port it waits for. If the port is still busy, it fails with the same message as before. "Busy" is decided by a trial bind (python3, SO_REUSEADDR for TCP) on 127.0.0.1 and TEST_HOST_BIND, instead of `ss -l`. `ss -l` lists only listeners: during the check an outgoing connection held TCP 57984, `up.sh` went on, and `docker run` failed with "address already in use". `docs/test-host.md` says so in one sentence.

## Check
After these runs the review found two faults, now fixed: a trial bind that itself fails (no python3, a TEST_HOST_BIND address this machine lacks) stops `up.sh` instead of counting the port as free, and the web UI port is no longer tried on TEST_HOST_BIND. Run again on the final version: UDP 57999 held 10 s (up) and 60 s (exit 1, named), TCP 57984 outgoing (exit 1, named), TEST_HOST_BIND=127.0.0.2 with its web UI port held (up), and TEST_HOST_BIND=192.0.2.1 (exit 1, "Cannot assign requested address"). The TCP 58010 run was not repeated.

Run on this desktop on 2026-12-25, the version before the review, with a small Python socket holding the port on 127.0.0.1:
- UDP 57999 held 7 s: waited, Test host up, exit 0. (5 s was planned; the build now runs first and takes about that long, so 7 s was used to see the wait.)
- UDP 57999 held 60 s: exit 1, names UDP port 57999. An earlier version was timed and gave up after 15.1 s.
- TCP 58010 listening, held 7 s: waited, up.
- TCP 57984 held by an outgoing connection 60 s: exit 1, names the port, no container left.
- TEST_HOST_BIND=127.0.0.2, UDP 57999 held 7 s: waited, up.
- `up.sh` straight after `down.sh`, several times: starts.

The Test host was removed after each run.

## Tried that failed
- `ss -l` alone: misses outgoing connections (see What was done).
- `ss -a`, including TIME-WAIT: it also counted the last Test host's own just-closed connections on 57989, so `up.sh` straight after `down.sh` failed. Docker is not blocked by those, but is blocked by another program's just-closed outgoing connection. `ss` cannot tell them apart; a trial bind can.

## Known limits
- A just-closed outgoing connection blocks its port for 60 s, longer than the 15 s wait, so `up.sh` can still fail then, naming the port.
- A port taken between the port check and `docker run` still makes `docker run` fail.
- Reserving the ports with the sysctl `net.ipv4.ip_local_reserved_ports` would end both. Not done: it changes the system.

## Not verified
None.
