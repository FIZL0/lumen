# T120 Apollo live checks wait for pin.sh's permission grant after a fresh Pairing

## What was done

- Cause (from B81): `audio_tone_live` and `clipboard_live` launch milliseconds after their own Pairing ends.
  `scripts/apollo-host/pin.sh`'s grant of every permission lands after that. Apollo gives a newly paired Client only
  view and list, so `/launch` answered 403 "Permission denied".
- In both examples, `pinned_client` now also returns whether it paired just now.
- A `launch` helper retries `/launch` on 403 (`HostError::Status` code 403, or HTTP 403) every 1 s for up to 10 s.
  It retries only after a fresh Pairing. Any other error, or a 403 with a saved Pairing, fails at once, as before.
- `clipboard_live` needed one more step. Its first call, a clipboard get before the Stream (expected 403 "no Stream"),
  answers 401 "no clipboard permission" until the grant lands. Apollo checks permission before the Stream
  (`ref/apollo/src/nvhttp.cpp`, `getClipboard`). So after a fresh Pairing, `wait_for_fresh_grant` repeats that
  clipboard get every 1 s, for up to 10 s, while it answers "no permission". Without this, the launch retry never
  helps `clipboard_live` on its pairing run, so it is in this task.
- In `clipboard_live` the grant wait and the launch retry share one 10 s budget from the end of the Pairing, and
  the grant wait prints a line when it gives up.
- `pin.sh`'s header comment still says the first launch can get 403. The spec review counted changing it as outside
  this task, so it is filed as a follow-up.

## Checked live

Apollo test host, `scripts/apollo-host/up.sh`. Each run used a fresh Pairing folder and a random PIN. `pin.sh` ran
while the example waited. `down.sh` ran afterwards.

- Normal `pin.sh`:
  - `clipboard_live` passed.
  - `audio_tone_live` launched "Desktop" (6104 Opus packets, 0 lost). The tone part failed as expected, since no tone
    plays in the VM.
  - The grant landed before the launch in both runs, so the retry did not fire.
- To force the race, a scratch copy of `pin.sh` with `sleep 4` before the grant was used. It was not committed.
  - `audio_tone_live` printed "launch: 403 right after pairing ... trying again" twice, then launched "Desktop".
  - `clipboard_live` printed "no permission yet, waiting for the grant" 4 times. Then it got the expected no-Stream
    refusal, launched, set and read back the clipboard, and ended with "clipboard_live: OK".

## What failed along the way

- One forced-race `clipboard_live` run got "the PIN was probably wrong". `pin.sh` printed "PIN accepted" before the
  example had sent its request. The PIN most likely went to a stale pending request from the run before.
- In the next forced-race run, `pin.sh` reported "could not give lumen-live-check every permission" after 20 s. The
  example gave up after its 10 s. Yet the Client list afterwards showed that Client with every permission.
  A later run with the same setup passed. This is not explained. It looks like `pin.sh`/Apollo timing on top of the
  4 s delay, not this change.
- The first normal `clipboard_live` run's `pin.sh` said "gave lumen-live-check every permission" with no suffix, but
  a new "(3)" Client was made. This is also unexplained. It is in `pin.sh`'s area (B81).

## Not verified

- The 10 s cap is not shown to be enough on a slower machine.
- No unit test. The examples need a live Apollo host.
- The review fixes in `clipboard_live` (one shared 10 s budget, the give-up line) were only built. They were not run
  against Apollo again, because the VM was already stopped and the retry logic is unchanged.

## Left in place

- The Clients "(3)" to "(8)" made by these runs were unpaired through `/api/clients/unpair`. Apollo again lists
  `lumen-t116-a`, `lumen-live-check` and `lumen-live-check (2)`, all with every permission.
- `scripts/apollo-host/down.sh` stopped the windows-vm.
- The scratch Pairing folders are in the session scratchpad only.
