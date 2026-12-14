# T53: a decoder failure on the Android emulator, and the decoder-failure line (F39)

## Why

T49 ran 5 Streams on the Android emulator with the log level raised, and saw only the full-decoder lines. None of its Streams had a decoder fail, so the failure line of `lumen_app::decode_feed` was not seen. T53 makes a decoder fail and checks that the line shows.

## Setup

- APK from this branch: `ABIS=x86_64 scripts/build-android.sh`.
- AVD `hst34` (API 34, x86_64), headless, `-read-only -gpu swiftshader_indirect`.
- Virtual test host: `TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh`, address 10.0.2.2:57989. Paired through `scripts/test-host/pin.sh`; the emulator is read-only, so the pairing was fresh.
- `adb shell setprop debug.lumen.log debug`, then `adb root`.

## How the fault was made

After Connect (15:10:33) the Stream used the emulator's software decoder, `c2.goldfish.h264.decoder`, served by the process `android.hardware.media.c2@1.0-service-goldfish` (pid 365). At 15:10:51 `adb shell kill -9 365` killed it. This is a real decoder fault, with no code change.

logcat showed:

- `E/CCodec: Codec2 component "c2.goldfish.h264.decoder" died.`
- `E/MediaCodec: Codec reported err 0xffffffe0/DEAD_OBJECT`

Android restarted the service at once (new pid 2455).

## Result

The failure line appeared. First at 15:10:51.889:

`lumen_app::decode_feed: decode: decoder error: MediaCodec queue input: ErrorUnknown; resetting the decoder`

Then again and again:

`decode: decoder error: MediaCodec dequeue input: ErrorUnknown; resetting the decoder`

Each one was followed by `lumen_decode::mediacodec::imp: MediaCodec flush: ErrorUnknown`. So the check passes: at the raised log level, the failure line shows.

## Found: lumen does not recover (bug B20)

The reset is a flush of the same dead MediaCodec, and that flush fails too. The line repeated 578 times in 15 s and 2168 times in about 57 s, about 40 a second. The screen stayed exactly the same: the screenshots 15 s and 45 s after the kill are byte-identical. The picture stays frozen on the last frame until the person leaves the Stream. A new MediaCodec would probably have worked, since the codec service was back.

Filed as B20 in the plan (`agent-runner plan B20`).

## Picture

`before-after.jpg`: left, before the kill; middle, 15 s after; right, 45 s after (the same frozen picture). The picture is drawn rotated, as T49 saw (portrait emulator, rotation=Cw90).

## Logs

`kill-excerpt.txt` holds the lumen, CCodec, MediaCodec and goldfish lines of the logcat over the 15 s after the kill. The full logcats (1.6 MB) were left out.

## Cleanup

App force-stopped, `debug.lumen.log` cleared, emulator killed (`adb emu kill`), test host down (state kept).

## Not verified

- A real Android phone: none is attached.
- Other kinds of decoder failure, such as bad data from the Host. Only the dead-codec kind was made.
- Desktop (FFmpeg) and iOS (VideoToolbox) failures were not made. The same line in `decode_feed.rs` serves them, but this was not run there.
