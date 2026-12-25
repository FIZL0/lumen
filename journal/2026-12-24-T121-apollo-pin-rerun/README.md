# T121 Rerun of B81's check: pin.sh grants a second Pairing under the same name

## What was done

- No code changed. This task only ran B81's check again on the Apollo test host (Apollo 0.4.6, 172.17.0.2:27989).
  It was already up when the task started.
- Built `audio_tone_live` (debug).
- Clients before the run: `lumen-t116-a`, `lumen-live-check`, `lumen-live-check (2)` to `(5)`, all with `119480064`.
- Run 2: fresh Pairing folder and a random PIN. `audio_tone_live` ran in the background. `scripts/apollo-host/pin.sh <PIN> lumen-live-check` ran in the foreground.
  - `pin.sh` printed "PIN accepted for lumen-live-check" and "gave lumen-live-check (7) every permission". `(7)` had `119480064`.
  - The first launch, in the same run as its Pairing, got "403 Permission denied". That is expected. It is the race filed as T120.
- Rerun with the same Pairing folder and no PIN: `launched "Desktop"`. The first audio packet came after 0.4 s.
  932 Opus packets decoded, 0 lost, 0 errors, 50 video events.
- So the check holds. A second Pairing under the same name gets every permission, and a rerun launches.
- The tone part failed: 46 windows, none with the tone. The control stream then disconnected. Cancel got 401 "certificate verification failed".

## What failed along the way

- Run 1: `pin.sh` got status false from `/api/pin` for 60 s. The run then said the PIN was probably wrong.
  Cause: T120, another task in another slot, was pairing Clients under the same name, `lumen-live-check`, on the same
  Apollo test host at the same time. Its PIN went to the waiting request. The list then showed `(6)` with Apollo's
  default `50331648`, and `(8)` with every permission. This task did not make either one.
  A probe of `/api/pin` with no request of its own answered status true. That also points to another waiting request.
- During the rerun, T120 unpaired Clients and ran `down.sh`. The VM exited (143) seconds after the rerun.
  That explains the 401 on cancel and the lost control stream.
- Two tasks used the shared Apollo test host tool at once. `pin.sh` does not work for two Pairings under the same name
  at the same time. By design, one task holds the tool.

## Not verified

- The tone was not checked. No tone was played in the VM. Only the launch was under test, as in B81.
- Whether `(7)` is still paired. T120 stopped the VM before it could be listed again. This task did not start the VM
  only to unpair, so it would not interfere with T120.

## Left in place

- The Apollo test host's VM is stopped (by T120's `down.sh`).
- Apollo's Client `lumen-live-check (7)` may still be paired.
- Scratch Pairing folders are in the session scratchpad only, outside the repo.
