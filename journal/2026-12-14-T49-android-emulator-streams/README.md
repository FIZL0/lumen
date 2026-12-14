# T49: 5 Streams on the Android emulator with the log level raised (B16, F39)

## Why

The last group in `docs/checks.md` ("Agents can run these now") needs the Android emulator. F39 made the log level settable on Android, so an agent can now check:

- several Streams start, the picture shows within seconds, and logcat has no repeated 'Ignoring stale input buffer' flush lines (B16);
- lumen_app's decode debug lines show when the decoder is full or fails (F39).

## Setup

- APK from this branch (main at 19fb82a): `ABIS=x86_64 scripts/build-android.sh`.
- AVD `hst34` (API 34, x86_64, goldfish H.264 decoder), headless, `-read-only -gpu swiftshader_indirect`.
- Virtual test host: `TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh`, address 10.0.2.2:57989, paired through `scripts/test-host/pin.sh`.
- `adb shell setprop debug.lumen.log debug` before the runs.

Each run: `am force-stop app.lumen`, `logcat -c`, start lumen, wait 8 s, tap Connect, take screenshots at 3, 6, 10, 20, 40 and 60 s after Connect, then `logcat -d -v time`. The logs are in `run1-logcat.txt` to `run5-logcat.txt`.

- Runs 2 and 3 resumed the Stream the Host still had (the list said "streaming").
- Run 4 used a fresh Stream, on a test host restarted with `down.sh` and `up.sh` (pairing kept).
- Run 5 resumed with 4 busy loops on the emulator's CPUs (`adb shell`, 90 s), as R20 did.

## Results

| Run | Connect tapped | First MediaCodec output format | Stale lines | Decode lines: "still full" drops / resets |
| --- | --- | --- | --- | --- |
| 1 | 13:44:22 | 13:44:28.7 | 1 (at first output) | 5 / 4 |
| 2 | 13:45:47 | 13:45:53.9 | 1 (at first output) | 7 / 1 |
| 3 | 13:47:02 | 13:47:09.2 | 1 (at first output) | 2 / 0 |
| 4 | 13:50:49 | 13:50:55.9 | 2 (first output; 13:51:15) | 18 / 2 |
| 5 | 13:52:04 | 13:52:11.1 | 2 (first output; 13:52:20) | 12 / 1 |

## Picture

In every run the screenshot at 6 s still shows "Setting up 2400x1080…". At 10 s the Host's desktop (xterm and xclock) is shown. At 20, 40 and 60 s the clock hands have moved, so the picture is live. The picture shows about 7 s after Connect, and the first decoder output comes 6 to 7 s after the tap. See `run1.jpg` and `runs2-5.jpg` (rows are runs 2 to 5; columns are the 3, 6, 10, 20 and 60 s shots; the 40 s shots were looked at but left out of the pictures).

## B16: flush lines

No run had repeated flush lines. Each run had 1 or 2 'Ignoring stale input buffer' lines. The first came at the first output. In runs 4 and 5 a second one came 9 to 19 s later (flush index 373 and 368). R20 had 339 in 100 s, one every 15 frames (its journal). After each 'still full' drop the code waits for an IDR frame and asks for one (B16); lumen logs no line for that, so these logs do not show it. Resets are rare, 0 to 4 per minute.

## F39: decode lines

`lumen_app::decode_feed` debug lines appear in every run, for example:

- `decode: still full; frame 8 dropped`
- `decode: decoder is full: receive frames first; resetting the decoder`

F39's own check had seen none, because its Stream never hit a full decoder.

Only the full-decoder lines were seen: no run had a decoder failure (a `send` error other than full), so the failure line was not seen. The same global level filter passes it.

## Tried and failed

- The first tap at y=330 missed Connect. The Host list moved up once the "Paired with" line went away. Afterwards I tapped at y=280.
- Typing the address first went in before the field took focus, because a LAN Host row appeared and moved the field. Typing one character at a time, with 0.4 s gaps, after tapping the field worked, as F39 found.

## Seen, not this task's

- The picture is drawn rotated. The emulator is portrait, and the Stream was set up with rotation=Cw90.
- lumen also found a real Sunshine on the LAN (omarchy-desktop, 192.168.0.118). I left it alone and used only the test host.

## Cleanup

Property cleared, lumen stopped, emulator killed (`adb emu kill`), test host down (state kept).

## Not verified

- A real Android phone: none is attached. The emulator's decoder is software, so phones may behave differently.
- Whether the 4 busy loops in run 5 really loaded the CPUs was not measured. The `adb shell` that ran them was still waiting when the emulator was killed, so they probably ran.
- lumen_app's decode line for a failed decoder: no failure happened in the 5 runs, and making one needs a broken Stream or a fault injected into the decoder. The full-decoder lines show the log level reaches lumen_app::decode_feed.
- Only 5 runs. R20 saw the old flush loop in 1 of 5, so no repeats in 5 runs is good evidence, not proof. The unit tests in `crates/lumen-app/tests/decode_feed.rs` cover the logic.
