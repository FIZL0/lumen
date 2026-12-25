# T124 App user with the Apollo test host

## What was done

`scripts/app-user.sh start apollo` is new. It starts lumen as the app user against the Apollo test host.

It refuses to run unless the Apollo test host's serverinfo answers on 127.0.0.1. Start the host with `scripts/apollo-host/up.sh`.
It does not start the Test host.
It pairs a fresh Client identity named `lumen-app-user`. It runs `lumen live-check <APOLLO_HOST_ADDR>:27989`, then `scripts/apollo-host/pin.sh PIN lumen-app-user`.
If the live check fails, it runs the live check once more, now paired. The first launch can beat the permission grant in pin.sh, which gives a 403.
It runs lumen without the pasta network namespace. The Docker bridge address (172.17.0.x) is not reachable from inside it.
Its lumen.toml turns off the audio, LAN and Tailscale searches. It holds only the Apollo Host.
In this mode, `host stop`, `host start`, `host restart` and `host forget` are refused.

New `scripts/apollo-host/unpair.sh <name>`. It logs in to Apollo's web UI. It unpairs every Client named `<name>` or `<name> (N)` through `/api/clients/unpair`.
The service's ExecStopPost runs it in apollo mode. So `stop` and the 3-hour end both unpair the Client. `stop` prints the lines from it.

`docs/test-host.md` has a new subsection, "With the Apollo test host".

Check run on 2026-12-24:
- `up.sh` ran.
- `start apollo` ran. The pair log showed the PIN accepted, every permission granted, and the live check OK at 11 fps.
- A screenshot showed WIN-2Q436T1RIFC under "Added by address" on the Host list.
- The App drop-down in the "..." menu listed Desktop (default), Steam Big Picture and Virtual Display.
- `host stop` was refused.
- `stop` printed "unpaired lumen-app-user".
- `unpair.sh` ran again. It said none was paired.
- Regression: a plain `start` (Test host) ran. The Host list showed lumen-test-host. `stop` removed its container.
- `down.sh` stopped windows-vm.

## What failed along the way

Nothing failed. The retry of the live check was not needed in this run, because the first launch succeeded.

## Not verified

- The 403 retry path. It did not happen in this run.
- The 3-hour automatic end, and its unpairing. It was not waited for.
- `stop` while Apollo is already down. The Client stays paired in that case. The docs say so.
- shellcheck. It is not installed on this machine. Only `bash -n` was run.
- A Stream started from the app window in apollo mode. T123 did this with a scratch copy. This task only checked the Host list and the App drop-down, as asked.

## Left in place

- The Apollo test host is stopped.
- No `lumen-app-user` Client is paired.
- No PINs, keys or passwords are recorded here.
- Screenshots are only in the session scratchpad.
