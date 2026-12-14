# B20: a decoder whose codec service died is replaced by a new one

## The bug

T53 killed the Android emulator's codec service (`android.hardware.media.c2@1.0-service-goldfish`) during a
Stream. `decode_feed` then reset (flushed) the same dead MediaCodec on every frame: the flush failed, the next
frame failed, about 40 "decoder error ... resetting the decoder" lines a second, and the picture stayed frozen
until the person left the Stream.

## Why R20's check missed it

R20 was research on another fault: a slow but healthy decoder that answered `Full` and was flushed every ~15
frames. Its check was a journal note naming that cause, with no product change, and its Streams never had a
decoder die. The fix that followed (B16) changed only the `Full` path; the error path still reset the decoder
on every failure, and nothing tested a decoder that a reset cannot bring back.

## Reproduced (before the fix)

A unit test, `a_decoder_that_fails_again_after_its_reset_is_not_reset_for_ever` in
`crates/lumen-app/tests/decode_feed.rs`, feeds 40 IDR frames to a fake decoder whose every `send` fails with a
Backend error and whose `reset` changes nothing (what T53's dead MediaCodec did). On main's code it fails
(`before.txt`):

    a reset that did not help must not be tried again on every frame (40 resets)

That is one reset per frame, the loop T53 logged.

## Fix

- `DecodeFeed` remembers that it reset the decoder and that the decoder has taken no frame since. A Backend
  error in that state no longer resets: `Fed::reopen` is set, the frame is lost and an IDR frame is asked for.
- `DecodeFeed::feed_reopening` calls `feed` and, on `reopen`, makes a new decoder with the opener it is given
  and puts it in place of the dead one. When the opener fails, the dead decoder stays and the next failure (on
  the next IDR frame, since predicted frames are dropped meanwhile) tries the opener again.
- `session.rs` `decode_loop` passes `lumen_decode::open(config)` as the opener.
- A decoder that keeps answering `Full` after a flush is flushed again, not remade: only an error marks it
  dead, so the slow-decoder case of R20/B16 keeps its behaviour.
- Only a Backend error after a reset makes a new decoder (as the brief says); `Unsupported` and `Full` keep
  the old path.
- `mediacodec.rs` was not changed. The brief's other trigger, "a reset that fails", is covered through the
  same path: the trait's `reset` returns nothing (changing it would touch every backend), but a decoder whose
  reset failed fails on the next frame it is given, right after the reset, and that is the trigger above. On
  the emulator it came 53 ms after the failed flush.

## After the fix

All 8 tests in `crates/lumen-app/tests/decode_feed.rs` pass, among them the one above (1 reset for 40 frames)
and new ones: the dead decoder is replaced and the new one starts at an IDR frame; an opener that fails once is
tried again; a decoder that took a frame after its reset is reset again, not remade.

## Emulator check (after the fix)

Set up as in T53: APK from this branch (`ABIS=x86_64 scripts/build-android.sh`), AVD `hst34` headless and
read-only (`-gpu swiftshader_indirect`), test host from `TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh` at
10.0.2.2:57989, paired with `scripts/test-host/pin.sh`, `setprop debug.lumen.log debug`, `adb root`.

Connect at 15:20:50; the picture was live (the clock's second hand moving). At 15:21:17 `adb shell kill -9`
killed `android.hardware.media.c2@1.0-service-goldfish` (pid 360; Android restarted it as pid 2391).

logcat (`kill-excerpt.txt`):

- 15:21:17.440 `decode: decoder error: MediaCodec queue input: ErrorUnknown; resetting the decoder`
- 15:21:17.449 `E/CCodec: Codec2 component "c2.goldfish.h264.decoder" died.`, then `DEAD_OBJECT`
- 15:21:17.480 `MediaCodec flush: CodecErrorReclaimed` (the reset failed, as in T53)
- 15:21:17.533 `decode: decoder error: MediaCodec dequeue input: ErrorUnknown again after a reset; making a new decoder`
- 15:21:17.926 `MediaCodec decoder c2.goldfish.h264.decoder (hardware: false)`: the new decoder, 0.4 s later
  (its open waited for the codec service to come back).

After that, no more "decoder error" lines: 1 "making a new decoder" line and 4 "resetting the decoder" lines in
the whole log, against T53's ~40 a second. The other 3 resets are "decoder is full" flushes (at the start, right
after the new decoder, and one at 15:21:57), and "still full; frame N dropped" lines keep coming every few
seconds as before the kill: that is the emulator's slow decoder (R20/B16), not this bug. Screenshots 3, 6, 10,
20 and 40 s after the kill all differ, and the clock's second hand moves in each (`before-kill-3s-10s-40s.jpg`:
before the kill, then 3, 10 and 40 s after). So the picture moved again by the first screenshot, 3 s after the
kill; the log shows the new decoder 0.4 s after the error, but no screenshot was taken sooner than 3 s.
The picture is drawn rotated, as T49 and T53 saw.

The times: the kill command ran at 15:21:17.99 on this computer's clock, and the emulator's logcat clock reads
about 0.5 s earlier (the app's first error is 15:21:17.440, the codec "died" line 17.449). init's own lines in
`kill-excerpt.txt` (e.g. the SIGKILL of pid 360 at 17.785, the restart at 17.862) come from the kernel log on
yet another clock, so they appear out of order; nothing else killed the service.

Cleanup: app force-stopped, `debug.lumen.log` cleared, emulator killed, test host down (state kept).

## Not verified

- A real Android phone: none is attached. Its hardware decoder may die in other ways (e.g. reclaimed by another
  app), which go through the same error path, but that was not run.
- Desktop (FFmpeg) and iOS (VideoToolbox) decoders that fail again after a reset now also get a new decoder;
  no such failure was made there. The logic is shared and unit-tested.
- An opener that keeps failing (codec service gone for good): unit-tested only (the next failure tries again);
  on the emulator the service came back at once.
