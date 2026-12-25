# T129: Apollo test host bound to a LAN address (2026-12-25)

## Goal

Try `APOLLO_HOST_BIND` with a LAN address on the Apollo test host, for the first time. Until now its ports were published on 127.0.0.1 only, so a phone or the Mac could not reach them. Also make sure that a later run without the address takes the LAN ports away again.

## What was done

- `scripts/apollo-host/up.sh` now drops stale Apollo ports. A binding in Apollo's port range (base port -5 to +21, so 27984 to 28010) that `APOLLO_HOST_BIND` no longer lists is stale. `up.sh` then recreates the container without it and prints "dropping Apollo ports no longer in APOLLO_HOST_BIND: ...". ssh (2222) and the screen (8006) are outside the range and are kept. Before this task `up.sh` only added missing bindings, so it never removed any. Commit 1bafbcb.
- `APOLLO_HOST_BIND="127.0.0.1 192.168.0.x" scripts/apollo-host/up.sh` recreated windows-vm (stop, recreate, boot, about 3 to 4 minutes). Exit 0.
- `scripts/apollo-host/up.sh` without `APOLLO_HOST_BIND` recreated it again, dropping the LAN ports. Exit 0.
- `scripts/apollo-host/down.sh` stopped windows-vm.

## Results

- With the LAN address: `docker port windows-vm` showed 16 bindings on the LAN address next to the 127.0.0.1 ones. TCP 27984, 27989 and 28010, and UDP 27998 to 28010. The web UI (27990) was on 127.0.0.1 only. A connection to the LAN address on 27990 was refused.
- `curl http://192.168.0.x:27989/serverinfo` from this desktop returned Apollo's serverinfo XML (status 200, SUNSHINE_SERVER_FREE).
- Without `APOLLO_HOST_BIND`: `docker port windows-vm` showed 19 bindings, all on 127.0.0.1, as before the task. curl to the LAN address on 27989 was refused. 127.0.0.1:27989 serverinfo answered.
- A third `up.sh` with nothing changed did not recreate the container (0.6 s).
- After `down.sh`, `docker inspect windows-vm` (its HostConfig.PortBindings; `docker port` lists nothing for a stopped container) showed all 19 bindings still on 127.0.0.1.
- Spec review fixes after the runs: the stale-port match is literal (`grep -F`), the binding parse allows IPv6 addresses, and a non-numeric port is skipped. These fixes were checked offline against `docker inspect`'s binding list, not by another recreate.

## Tried that failed

- Checking the LAN bind from another machine. The T490 was tried with `agent-runner device ssh t490 -- curl ...`, but its ssh timed out. The T490 was offline.
- Running `up.sh` as it was before this task. Reading it before the run showed it would not have dropped the LAN ports: it only added missing bindings. So the change in 1bafbcb was needed before the run could go back to loopback only.

## Not verified

- A Stream over the LAN address: pairing, video and sound. Only serverinfo was fetched.
- A client on another machine on the LAN. The T490 ssh timed out, so there was no client to test from.
- A tailnet (Tailscale) address. It was not tried.
- This desktop's firewall towards other LAN machines. The curl ran on this desktop itself.
