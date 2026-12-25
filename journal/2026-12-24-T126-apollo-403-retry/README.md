# T126 Apollo 403 retry

## What was done

T124 skipped the check for the 403 retry in `scripts/app-user.sh start apollo`. This task ran it.

`pair_apollo` runs the live check once more when the first one fails. This run checked that path.

Forcing the race: the Apollo test host already had 4 other Clients paired. So a new Client gets only view and list until `pin.sh` grants every permission.
A temporary `sleep 15` was put in `scripts/apollo-host/pin.sh` just before `grant_all`. So the live check's first launch came before the grant.
The `sleep 15` was removed before commit. It was never committed.

Ran `scripts/apollo-host/up.sh`, then `scripts/app-user.sh start apollo`.
- `apollo-pin.log`: PIN accepted for `lumen-app-user`, then it was given every permission.
- `pair.log`: paired, then launching "Desktop", then `live-check FAILED: launch: the Host refused the request: 403 Permission denied`.
- Then launching "Desktop" again, about 11 fps, then `live-check OK: 35 frames decoded by ffmpeg-software in 3.0 s`.
- `start` said lumen is open. A screenshot showed WIN-2Q436T1RIFC under "My computers", "Added by address".

`stop` printed "unpaired lumen-app-user". The Client list afterwards held only the 4 Clients from before.
`down.sh` stopped windows-vm.

No change to `scripts/app-user.sh` was needed.

## What failed along the way

Nothing failed.

## Not verified

- The race happening by itself without the delay. It is timing-dependent. The delay makes the same path happen every time.
- shellcheck. It is not installed on this machine.

## Left in place

- The Apollo test host is stopped.
- No `lumen-app-user` Client is paired.
- `scripts/apollo-host/pin.sh` is as on main.
- No PINs or passwords are recorded here.
