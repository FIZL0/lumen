# B81 pin.sh grants the Client Apollo just paired

## What was done

- Cause: `scripts/apollo-host/pin.sh`'s `grant_all` looked for the last Client named exactly the device name. A second
  Pairing under the same name is renamed by Apollo to `<name> (2)`, `(3)` and so on. `grant_all` found the older Client,
  which already had every permission, and returned. The new Client kept Apollo's default permission `50331648`, and its
  `/launch` got 403.
- Fix: after logging in to the web UI and before posting the PIN, `pin.sh` records the uuids of the Clients already in
  `/api/clients/list` (`known_uuids`). `grant_all` then picks the last entry whose name is the device name or starts
  with `<name> (`, and whose uuid is not in `known_uuids`. Apollo appends new Clients to the list
  (`ref/apollo/src/nvhttp.cpp`), so that entry is the one just paired. `grant_all` gives it permission `119480064`
  through `/api/clients/update`.
- The race is noted in `pin.sh`'s header comment (see below).

## Reproduced

- Apollo test host (`scripts/apollo-host/up.sh`). Clients before: `lumen-t116-a`, `lumen-live-check`,
  `lumen-live-check (2)`, all with `119480064`. Each run: `audio_tone_live` with a fresh Pairing folder and a random PIN,
  then `pin.sh <PIN> lumen-live-check`, then list the Clients.
  - Before (main's `pin.sh`): `pin.sh` printed "PIN accepted" and nothing about permissions. The new
    `lumen-live-check (3)` had permission `50331648`. A later `audio_tone_live` run with that Pairing folder: "launch:
    the Host refused the request: 403 Permission denied".
  - After (this branch), run twice: `pin.sh` printed "gave lumen-live-check every permission". `lumen-live-check (4)` and
    `(5)` both had `119480064`. A later `audio_tone_live` run with the `(5)` folder launched: 6130 Opus packets decoded,
    0 lost, 285 video events. No tone was played in the VM, so the tone part failed as expected. Only the launch was
    under test.
  - After the spec review's fixes (no PIN goes in until the list of known Clients is read; the message names the
    Client that got the grant), with (3) to (5) unpaired first: `pin.sh` printed "gave lumen-live-check (3) every
    permission", `(3)` had `119480064`, and a later `audio_tone_live` run with its folder printed `launched "Desktop"`
    (6126 Opus packets, 289 video events). `(3)` was unpaired again afterwards.

## What failed along the way

- The first launch inside each pairing run still got 403, before and after the fix. `audio_tone_live` launches
  milliseconds after its Pairing ends, and `pin.sh`'s grant (it polls the list every 0.2 s) lands after that launch.
  Apollo updates the permission in place (`update_device_info`), so the next run with the same Pairing folder launches.
  `pin.sh` alone cannot win that race. It is noted in `pin.sh`'s header comment and filed as T120
  (retry `/launch` on 403 in those examples).

## Not verified

- "`audio_tone_live` launches without 403" holds only for a run after the pairing run, not for the pairing run itself,
  because of the race above.
- No unit test. `pin.sh` is a script that needs the Apollo test host.

## Left in place

- The test Clients `(3)`, `(4)` and `(5)` were unpaired through `/api/clients/unpair`. Apollo again has `lumen-t116-a`,
  `lumen-live-check` and `lumen-live-check (2)`, all with every permission.
- `scripts/apollo-host/down.sh` stopped the VM.
- The scratch Pairing folders were deleted.
