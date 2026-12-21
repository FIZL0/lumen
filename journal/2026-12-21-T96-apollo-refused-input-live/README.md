# T96: the Apollo test host refusing input, checked live: not run, blocked on T46

Result: not run. The live check waits for the Apollo test host on the T490, which is offline, and T46 has to bring it back first.

The task was to stream from a real Apollo Host that refuses input, and see that lumen says so: the notice "The Host does not let this device use: ..." (Host permissions, F61).

## What was done

- Nothing changed for T96. No code, no scripts.

## Problem

- On 2026-12-21 the Apollo test host was not reachable:
  - `scripts/apollo-host/tool.sh` says Apollo does not answer.
  - `agent-runner device ssh t490 -- uptime` and `ssh tp uptime` both time out.
  - tailscale shows the T490 offline, last seen 3 days ago. Ping gets no reply.
- So `scripts/apollo-host/up.sh` cannot run.
- `docs/test-host.md` also says `up.sh` has not been verified end to end yet. That is T46, which waits by itself for the T490.
- The desktop's windows-vm was not started: agents are not allowed to start it.

## When it goes on

1. Take the Apollo test host and run `scripts/apollo-host/up.sh`.
2. Pair a fresh Client in a throwaway config with `pin.sh`. Pairing is the one-time PIN step.
3. A newly paired Client by default only has view and list (`docs/protocol.md` 9.2), so input and clipboard should be refused without changing anything. This is from the protocol notes, not tried. The first paired Client may get everything, so check the Permission field in serverinfo first.
   To change it, log in as `pin.sh` does and `POST /api/clients/update` with the Client's `uuid`, `name` and a `perm`
   number (read in Apollo's `confighttp.cpp updateClient`, not tried); `/api/clients/list` gives the `uuid`.
4. Open lumen in the headless sway of `scripts/desktop-check/session.sh`. Take a screenshot of the notice "The Host does not let this device use: ...", and of the Key combo cheat sheet.
5. Check that keys do not reach the Host.
6. Run `down.sh`.

## Checked

- Nothing for T96. The reachability checks above are the only ones run.

## Not verified

- The live check itself, all of it. The reason is above: the Apollo test host is offline and T46 is not done.
