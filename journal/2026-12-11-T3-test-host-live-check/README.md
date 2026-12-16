# T3: Desktop live check against the virtual test host

Date: 2026-12-11. Branch `task/T3`.

One command, `scripts/live-check.sh --test-host`, now runs a Desktop Stream against the Test host from start to
finish: it starts the host, pairs a fresh lumen identity, streams for 10 s with input, saves a frame, checks the
numbers and removes the container. It needs no Host and no person.

## What changed

- `scripts/live-check.sh`: new `--test-host` flag. It builds lumen (release), starts the Test host, pairs, runs the
  live check, counts the Host's input packets in the log, and runs `down.sh` (state kept), also when the check fails.
- `crates/lumen-app/src/live_check.rs`:
  - New options: `--send-input`, `--save-frame FILE.png`, `--min-fps N`, `--no-audio`.
  - New environment variable `LUMEN_PAIR_PIN` (4 digits), used only when the Host is not yet paired. The PIN is
    never printed.
  - A `Summary` of the steady one-second windows, which skips the first second. It gives fps, decode time, latency
    and input round trip.
  - The streamed time now stops at the stop. It used to include the slow `/cancel` teardown: a 10 s Stream printed
    25.5 s before.
  - Unit tests for the new options and for `Summary`.
- `crates/lumen-app/src/snapshot.rs` (new): turns a decoded frame into RGB with the frame's colour matrix and range,
  measures the luma spread, and tests for a blank frame. It also writes PNG files with the `png` crate 0.18. That
  crate is already in Cargo.lock through egui's image support.
- `crates/lumen-app/src/lib.rs`, `crates/lumen-app/Cargo.toml`, `Cargo.lock`: the new module and the `png` dependency.
- `crates/lumen-app/tests/snapshot.rs` (new): 3 tests.
- `docs/test-host.md`: new section "Desktop live check (`scripts/live-check.sh --test-host`)" after "Pairing without
  a person".

## Decisions

- Input round trip: the Test host has no uinput, so input changes nothing on its screen and an input-to-picture time
  cannot be measured. The check reports the Control stream's round trip while input is sent instead. That is the time
  the Host takes to acknowledge a packet on the same path every Input packet takes.
- Delivery is proven by the Host's debug log: the check counts the `--begin <kind> packet--` lines.
- A fresh identity every run, so Pairing is tested every time. Side effect: the paired-client list in
  `scripts/test-host/state` grows by one per run. `down.sh --purge` clears it.
- The PIN goes to lumen in the environment and is never printed (secrets rule).
- `--no-audio` in the `--test-host` run. The first run printed 3,076,154 ALSA `POLLERR` warnings from lumen-audio,
  and decode fps fell to 46.6. B4 is already open for this; the note is there.

## Runs

- Run 1 (with audio): passed. 46.6 fps, input round trip 8.0 ms, 87 Input packets decoded by the Host. The ALSA
  warnings flooded the log.
- Run 2 (`--no-audio`): passed. 585 frames in 10.1 s, 57.7 fps average, decode 8.8 ms average (ffmpeg-vaapi), latency
  about 17 ms, input round trip 2.9 ms, 99 Input packets decoded by the Host. Frame 1280x720 with brightness spread 93.7.
- Run 3 (failure path, `--min-fps 1000 --seconds 3`): failed as it should, exit 1, "live-check FAILED: 60.0 fps average, below the 1000 fps asked for", and the container was still removed afterwards. The Host decoded 29 of the 31 pointer moves sent (Sunshine may merge relative moves).

I looked at the saved PNG. It shows the Test host's desktop: an xterm saying "lumen test host" with the date, an
xclock and the pointer. The colours are right.

## Re-check, 2026-12-15

T3's code landed on main in commit a7d64a9 on 2026-12-11. Later, T35 made `--test-host` play sound and fail on 10 or more lumen_audio warnings. So `--no-audio` is gone.

The runner saved a leftover branch, `leftover/T3`, with one uncommitted change. It is a hand edit to `plan/TODO.md`, a note on B4. It was not brought over. Plan files are never hand-edited, and B4 has since been worked by B4/B7.

Re-ran `scripts/live-check.sh --test-host` on current main. Exit 0.

- 509 frames decoded in 10.0 s, 48.7 fps average. Decode 0.5 ms average. Latency about 4 ms.
- Input round trip 1.0 ms. 84 pointer moves sent, and the Test host decoded 83 Input packets.
- 0 lumen_audio warnings.
- Frame 1280x720 with brightness spread 93.7.
- The container was removed afterwards.

I looked at the PNG. It shows the xterm "lumen test host", the date, the xclock and the pointer.

Seen in this run, not a failure: the ffmpeg decoder logged "hardware pixel format not offered; decoding in software". The 2026-12-11 run used VAAPI. One second showed 0 fps, and two seconds showed about 27 dropped frames. So the average fell to 48.7 from about 58. It is still above the 30 fps the check asks for.

## Not verified

- Input reaching the screen. The Test host has no uinput by design, so only delivery to Sunshine is checked.
- Apollo. Not run: agents never start the `windows-vm` container.
- The check on another machine. A machine without VAAPI would decode in software. Not run.
