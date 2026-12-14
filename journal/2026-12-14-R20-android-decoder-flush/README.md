# R20: why a new Stream on the Android emulator can show nothing, with the decoder flushed every ~15 frames

Research only; no product change.

## What I did

- Built nothing: used the APK already built at `android/app/build/outputs/apk/debug/app-debug.apk` (03:46 today, lumen's code at this commit's parent for the decoder and session).
- AVD hst34 (API 34 x86_64, goldfish decoder), headless, `-gpu swiftshader_indirect`. Virtual test host from `scripts/test-host/up.sh` (debug log). Paired with the PIN script, then Connect.
- Run 1 (first Stream after the emulator booted, right after pairing): full logcat and the Host log kept.
- Runs 2 to 5: Connect again to resume; Connect on a freshly restarted test host; Connect with 4 busy loops on the emulator's 4 CPUs. Screenshot every 3 to 5 s.

## Found

- **The slow start is intermittent, not on every Stream.** Run 1 had it. Runs 2 and 3 (resume, and a fresh Stream on a fresh Host) showed the picture 6 s after Connect. Run 4 (CPU load) did too, in about 10 s. Run 5 (a second fresh start under load) also had no flushes (1 "stale" line, no restart). So the 80 s in T31 is not "the emulator's decoder is always like this".
- **Run 1 logcat: the decoder was flushed for real.** Connect at 03:52:17. Decoder `c2.goldfish.h264.decoder` created 03:52:23, first output format (2400x1080) 03:52:24. For the next 38 s the decoder took 60 fps in without a flush (frame index 2310 at 03:53:02). Then at 03:53:02.580 CCodec logged `Ignoring stale input buffer done callback: last flush index = 2314, frameIndex = 2310`, `start: cannot allocate memory for all slots, only 3 buffers allocated` and `Discard frames from previous generation`: an `AMediaCodec_flush`. From then on the same `Ignoring stale input buffer done callback: last flush index = N, frameIndex = N` line came every 15 frames (N = 2329, 2344, 2419, 2569, ... 6394), each followed by `Codec2Client: query -- param skipped` (the restart after a flush). 339 such lines in 100 s, still going when the log ended (03:54:15), and the picture was on screen at 03:54 while it went on.
- **The Host log has only two IDR requests (`IDX_REQUEST_IDR_FRAME`) in the 100 s**, both at 08:52:24 UTC (03:52:24 local), right after the Stream began (frames 12 and 14). It did not log one per flush, because Sunshine at debug level logs the request only at the start of this log; I could not tell more from it. (T31 saw repeated asks; this run does not confirm that part.)
- lumen's own debug lines (`decode: ...`) never reached logcat: it logs at warn unless `LUMEN_LOG` is set, and an app's environment cannot be set on this emulator (`setprop wrap.app.lumen` is refused without root).

## Cause, from the code (not directly observed)

The only place lumen flushes the codec is `MediaCodecDecoder::reset` (`crates/lumen-decode/src/mediacodec.rs`), called from `decode_loop` in `crates/lumen-app/src/session.rs` when `send` still fails after the `Full` retry:

1. `send` waits only `INPUT_TIMEOUT` = 5 ms for an input buffer and answers `Full`.
2. `decode_loop` drains with `receive()` (which waits at most `OUTPUT_TIMEOUT` = 10 ms for the first picture) and sends again. If that fails too, it logs at debug and calls `decoder.reset()`: a codec flush.
3. After a flush the goldfish decoder had 3 input buffers (logcat: `only 3 buffers allocated`) and wants several access units before it gives a picture. A slow moment makes steps 1 and 2 fail again, so it is flushed again about every 15 frames: a loop.
4. `reset` does not tell the session to wait for an IDR frame. P frames go in against an empty decoder, and the picture stays grey or broken until an IDR frame arrives. Those come from the other path: `decode_tx.try_send` finds the 4-frame queue (`DECODE_QUEUE`) full and the session asks the Host for an IDR frame (`control.request_idr`). That matches "keeps asking for IDR frames".
5. Not a format change and not a decode error: there was one output-format change, at the start, and no `Backend` errors can be seen.

Why only sometimes: the trigger is the decoder being slower than 5 ms plus 10 ms for one access unit at least twice in a row. On the emulator that depends on the load of the emulator host at that moment (run 1 was the first Stream after the emulator's boot). I could not make it happen again, including with 4 busy loops.

## A real phone

Not checked (no phone attached). Hardware decoders take frames in well under 5 ms, and the code comment says the low-latency keys make them answer inside `OUTPUT_TIMEOUT`, so the loop is unlikely, but a slow or busy phone would take the same path: the flush-without-IDR design is not emulator-specific.

## Also seen

- A native crash on launch once: `Fatal signal 11 (SIGSEGV), fault addr 0x30 in tid (android_main)` right after `am force-stop` then `am start` (03:59:05). The next launch was fine. Filed as a follow-up.

## Filed

- A bug: after `decoder.reset()` the session must wait for an IDR frame (and ask for it), and a `Full` that repeats must not flush at once.
- A bug: the launch crash.

## Not verified

- lumen's own `decode:` debug lines: could not turn them on (`LUMEN_LOG` cannot be set on Android without root; `setprop wrap.app.lumen` refused). The cause is the code reading plus the logcat pattern, not a logged `Full`.
- A real Android phone: none attached.
- The 80 s duration itself: not reproduced in 5 tries; run 1 showed the flush loop for more than 70 s but I did not time when the first picture appeared.
