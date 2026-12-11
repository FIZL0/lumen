# T23: a live check of input packets against the virtual test host

Date: 2026-12-11. Branch `task/T23`.

T23 runs F5's skipped check: are lumen's input packet bytes accepted by a live host.
It runs against the virtual test host in `docs/test-host.md` (Sunshine 2026.1210 nightly in Docker, AppVersion 7.1.431.-1).

## What changed

- `crates/lumen-proto/examples/input_live.rs` (new):
  - Copies the pairing and launch helpers from `stream_live`.
  - Sets up a Stream, then sends the 16 input packets with `ControlStream::send_input`.
  - Fails if the Host ends the Stream.
- `scripts/test-host/input-live.sh` (new): the verdict. It compares Sunshine's debug log with the expected packets.
- `scripts/test-host/Dockerfile` (start script) and `scripts/test-host/up.sh`: both take `TEST_HOST_LOG_LEVEL`, which sets Sunshine's `min_log_level` for one run.
- `input.rs` and its tests were not changed. The live check found nothing to fix.

## Result

Three runs were made on the same day:

1. By hand, with a fresh Pairing.
2. With `input-live.sh`, using the saved Pairing.
3. With `input-live.sh` and an empty pairing dir, so the script paired itself.

Each time all 16 packets were decoded with exactly the expected fields:

- Key A with Shift: keyCode [8041], modifiers [01].
- Right Ctrl: keyCode [80A3], modifiers [10]. Its own Ctrl bit is stripped and the extended bit is set.
- Text: "lumen héllo ✓" came through intact, including é and ✓.
- Absolute mouse: width [1279], height [719].
- Relative mouse: deltaX [10], deltaY [-5].
- Scroll: [120] and [-30]. Horizontal scroll: [-120].
- Touch and pen: floats exact (0.25, 0.5, 0.75), rotation 65535, tilt 255.

There was no "Failed to verify tag" and no malformed packet warning.
The control stream stayed up, with rtt 1 ms and loss 0.

This also confirms the F5 decision. On an encrypted control stream (encryption 0x5), input goes inside the sealed 0x0206 message with no second encryption layer. Sunshine decoded it.

Sunshine's libvirtualhid backend logged the relative motion, the button press and release, and both scrolls as applied. This happened even without `/dev/uinput` in the container.

The Host's feature_flags was 0x2, which has no pen or touch feature bit. Sunshine still decoded and logged the touch and pen packets. It did not log "Ignoring touch/pen input".

## Problems

- The first `/cancel` times out. This is known from T22: Sunshine waits for its 10 s initial ping timeout.
  The example retries, as `stream_live` does.

## Not verified

- Apollo. That needs the Windows VM with UDP ports published, which is not set up.
- A host over Tailscale.
- Whether the input visibly changed the virtual screen (pointer position, typed text). Only Sunshine's decode log was checked.
- Keyboard injection on the host side. Sunshine logged no backend line for keys.

shellcheck (run with `uvx --from shellcheck-py shellcheck`) is clean on `input-live.sh` and `up.sh`, and clippy is clean on the example.
