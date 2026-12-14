# F29: MediaCodec decoder, byte-buffer output (step 1)

Step (1) of the MediaCodec plan in `docs/mobile.md`: decode with `AMediaCodec` and copy the output into
`CpuFrame`s, so the existing wgpu uploader can show it. Zero copy (step 2, `AHardwareBuffer`) is not in this
change.

## What I did

- `crates/lumen-decode/src/mediacodec.rs` replaces the stub. The stub returned `Unsupported`.
- Pure part, built for tests on every platform. `lib.rs` now gates the module with
  `any(target_os = "android", test)`. It holds:
  - `mime_type` and `software_decoder_names`, `is_software_decoder_name`.
  - `OutputFormatKeys` and `OutputLayout::from_keys`: colour formats 19 gives I420; 21 and the Qualcomm
    0x7FA30C00 and 0x7FA30C04 give NV12; 54 gives P010; flexible gives what was asked (NV12). Stride and
    slice height with fallbacks, an inclusive crop rect, colour standard and colour range.
  - `OutputLayout::copy_frame`, which writes tight planes.
  - 10 unit tests, run by the gate.
- Android part:
  - `open` configures 1920x1080. `DecoderConfig` has no size, so the output format change gives the real
    size. It sets low-latency=1 and priority=0, plus four vendor low-latency keys learned from Artemis'
    `MediaCodecHelper`. If configure fails it retries without the vendor keys.
  - Software picks `c2.android.*` or `OMX.google.*` codecs by name. Hardware refuses a software-named codec.
  - `send` waits 5 ms for an input buffer; on timeout it returns `Full`. It also pulls one picture into a
    queue.
  - `receive`: the first call after a send waits up to 10 ms, other calls do not wait. After a flush (EOS) it
    waits up to 1 s per picture (`DRAIN_TIMEOUT`).
  - `reset` is `AMediaCodec_flush`.
- New: `crates/lumen-decode/tests/mediacodec_sample.rs` (Android only, 4 tests on the H.264 quadrant fixture)
  and `scripts/mediacodec-emulator-check.sh`.
- `docs/mobile.md`: the MediaCodec sentences now say it decodes H.264, HEVC and AV1 with byte-buffer output.

## Checks

- `cargo check` and `cargo clippy` for `aarch64-linux-android` and `x86_64-linux-android`: clean.
- Workspace `cargo check` for `aarch64-linux-android`: clean.
- Unit tests pass on Linux.
- On the `hst34` emulator (API 34, x86_64, read-only, headless), all 4 device tests pass. The default codec is
  `c2.goldfish.h264.decoder` and the software one is `c2.android.avc.decoder`. Both write NV12 at 64x64. The
  emulator was stopped afterwards.

## Tried and failed

- The first workspace Android check failed because android-activity needs `CXX_aarch64_linux_android`
  (clang++). With that set, the check passed.
- The first build had a borrow error in `send`. Fixed.
- After the spec review made a drain timeout an error (before, it returned `None`, which the `VideoDecoder`
  trait reads as "drained"), the emulator test `decoder_takes_a_new_stream_after_reset` failed once in three
  runs: the freshly reset emulator decoder took over 100 ms to give its picture after end of stream.
  `DRAIN_TIMEOUT` is now 1 s, since draining only happens at the end of a stream. After that, 5 of 5 runs of
  `scripts/mediacodec-emulator-check.sh` passed.
- The script's first version killed the emulator without waiting, so back-to-back runs found port 5584 busy
  and silently ran nothing. Its exit trap now waits for the emulator to exit.

## Decisions

- Open size 1920x1080, since the config carries no size; the format change gives the real one.
- Ask for NV12 and treat "flexible" as NV12. I420 is also supported, because some software decoders write it.
- A 10 ms wait on the first receive, so a picture normally comes out in the same round, as `session.rs`
  expects.

## Spec review

Fixed:

- An output buffer range outside the buffer was silently replaced by the whole buffer. It is now an error,
  and every error in the output path gives the buffer back first.
- A drain that times out is an error, not "drained".
- When the codec name cannot be read, hardware is guessed from the acceleration asked (software when opened
  by name), not always "hardware".

Kept as is, with reasons:

- I420 support: some software decoders write it, and it is small.
- All four vendor low-latency keys are set on every decoder, with a retry without them. Unknown vendor keys
  are normally ignored; the retry covers decoders that refuse them.
- The test file and the emulator script: they are how the task's "run on the emulator" check runs.
- pts passes through as a bit-cast u64 and round-trips. Its unit is the caller's, as in the other backends.

## Not verified

- Real phone hardware decoders: Qualcomm, Exynos and MediaTek padding, vendor keys, P010 from a 10-bit
  stream, HEVC and AV1. The emulator's codecs are software. This needs a person with an Android phone.
- A codec that answers colour format "flexible" for a 10-bit stream is read as 8-bit NV12, since the format
  keys carry no bit depth. A code comment notes this.
- A live stream from a host through `lumen-app` on Android was not run.
