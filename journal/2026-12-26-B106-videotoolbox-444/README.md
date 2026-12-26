# B106 VideoToolbox keeps 4:4:4 HEVC as 4:4:4: fixed

The decoder asked for the wrong format. `create_session` in crates/lumen-decode/src/videotoolbox.rs always asked VideoToolbox for a 4:2:0 pixel format (NV12, or P010 for Main 10), whatever the stream held. VideoToolbox converts to the format it is asked for, without an error, so every 4:4:4 HEVC picture lost half its colour detail. This is not special to GitHub's virtual Mac: any Apple device does it. ffmpeg.rs was not at fault and is unchanged.

## Who it touched

No person today. session.rs `DECODER_TAKES_444` is false on macOS and iOS, so lumen never asks a Host for 4:4:4 there. It would have blurred coloured text as soon as that is turned on.

## Reproduced before the fix

New test crates/lumen-decode/tests/videotoolbox_444.rs, built for aarch64-apple-ios-sim and run in the iOS 27.2 Simulator on this desktop with `x86sim spawn` (same videotoolbox.rs, Apple's VideoToolbox). With main's videotoolbox.rs both tests (8 bit and 10 bit) failed with `left: Yuv420, right: Yuv444`, the same as CI run 51935891567 at decode_sample.rs:87. The same two tests pass after the fix (2 passed).

## Fix

- crates/lumen-decode/src/hevc_sps.rs (new) reads chroma_format_idc and the bit depth from the SPS. The session asks VideoToolbox for the matching 4:2:0 or 4:4:4 format, 8 or 10 bit.
- crates/lumen-decode/src/semi_planar.rs (new) splits VideoToolbox's 4:4:4 output (Y, then full-size CbCr pairs) into three planes on download (I444 / I444P10), which the renderer already draws.
- 10 bit 4:4:4 also used to come out as 8 bit, since only the Main 10 profile was recognised. Fixed too.
- New fixture quadrants-444-10.hevc (made by make.sh).
- av1c.rs's BitReader is now pub(crate), so the new code reuses it.

## Checks

- Probed in the Simulator with a throwaway test: H.264 4:2:0 and HEVC 4:2:0 still come out as NV12 with the right values.
- H.264 4:4:4 is refused with an error (OSStatus -8969), so nothing is lost silently. It was left alone.
- `cargo test -p lumen-decode` passes on Linux.
- `scripts/check-targets.sh` passes (iOS, Android, Windows and macOS compile).

## How to run it again

Link the test with clang and ld64.lld for the Simulator SDK at ~/.local/share/hst-ios/iPhoneSimulator.sdk (`--no-default-features`, target aarch64-apple-ios-sim). Take the Simulator lock with iFizBox's tools/ui-sim.sh and boot a device of your own. Then run `x86sim.AppImage --phone <device> spawn <binary>`.

## Tried and failed

- scripts/mac-tool.sh: the MacBook Air does not answer ssh.
- The iPhone 15 Pro was locked by another task (owl-F15a).

## State put back

The Simulator device made for this was deleted and the lock released.

## Follow-ups

- T160: run CI on main once B106 is merged, and check the macos-latest test job (hevc_444_decodes_with_the_best_decoder and both tests in videotoolbox_444.rs pass, not SKIP).
- F83: ask the Host for 4:4:4 HEVC on macOS and iOS (turn DECODER_TAKES_444 on for HEVC only), with a live check on the iPhone 15 Pro.

## Not verified

- The test job on macos-latest with the fix. CI needs the branch on GitHub, and sessions may not push. Follow-up T160.
- A real Mac's or iPhone's hardware decoder. The Mac is unreachable and the phone is busy. Follow-up F83 covers it.
