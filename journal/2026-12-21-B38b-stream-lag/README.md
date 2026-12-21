# B38b: the Stream's lag on the iPhone (2026-12-21)

Result: fixed on the iPhone 15 Pro. In a 60 s Stream with a busy terminal, the median from packet to present fell from 49.0 to 16.7 ms (p95 59.8 to 28.2), and frames replaced fell from 1781 to 23. The cause was the iPhone's Fifo surface with two drawables: each redraw waited about 29 ms for a screen refresh, on the thread that handles touches, so a 60 fps Stream showed 30 fps. On the Linux desktop (Mailbox, unchanged) the total is no slower. Not verified on a Tailscale link or on macOS and Android (compile only).

Task: fix the stages that are the Stream's lag. Repeats the person's report B38 (the Stream feels laggy; they use iPhones). B38a's check missed it: it ran only on the Linux desktop, where the window uses Mailbox, and the iPhone was not measured.

## What was done

- crates/lumen-app/src/shell/gpu.rs: `frame_latency` is 2 with Fifo and 1 with Mailbox. Before, it was 1 always, which on Metal is two drawables under Fifo. This also applies to macOS (Fifo there too), and to Android or Windows only where Mailbox is missing.
- New crates/lumen-app/src/catch_up.rs: the decode queue with a count of frames waiting. A picture that already has a newer frame waiting is decoded but not copied or shown, at most 3 in a row. Such frames are counted as replaced in the stats.
- crates/lumen-app/src/shell/app_events.rs was outside the task's file list, but the redraw per touch was asked for there: a touch that goes only to the Host no longer asks for a redraw. The toolbar, the Edge menu and anything egui takes still redraw.
- Test crates/lumen-app/tests/frame_latency.rs: with catch-up switched off (main's behaviour), `a_decoder_that_fell_behind_is_soon_back_to_at_most_one_waiting_frame` FAILED with "3 frames still wait"; it passes with the fix. The decode queue was not a cause on this phone (queue 0.1 ms); it matters for bursts and slow moments.

## Reproduced

Yes, on main before the fix (main's code, e7f3c34). Setup: iPhone 15 Pro (iOS 27.0.1), built on Linux with `ios-linux-build.sh` (signed with `scripts/iphone-check.sh sign`, installed over USB), Wi-Fi, Test host on this desktop's LAN address, `TEST_HOST_ENCODER=vaapi` (HEVC), 1920x1080 at 60 fps, busy random-text terminal on the Host. 60 s without touch, then a finger moving (before: 24 s, after: 8 s).

One 60 s run each, median / p95 in ms, from `stages.py`:

| stage   | before                  | after                   |
|---------|-------------------------|-------------------------|
| packets | 1.77 / 3.11             | 1.70 / 3.18             |
| queue   | 0.11 / 0.18             | 0.07 / 0.16             |
| decode  | 6.95 / 7.39             | 6.16 / 6.80             |
| copy    | 0.97 / 1.56             | 0.89 / 1.82             |
| redraw  | 6.74 / 17.74            | 4.38 / 14.47            |
| upload  | 3.32 / 3.75             | 2.60 / 3.24             |
| present | 28.99 / 29.56           | 1.00 / 1.32             |
| total   | 49.02 / 59.82 (max 72.48) | 16.66 / 28.24 (max 32.57) |
| shown / replaced | 1758 / 1781    | 3516 / 23               |

Shorter 20 s runs with the fix, agreed: total p95 28.57 and 28.72.

While a finger moves:

- before: total 54.56 / 60.21, 793 shown, 829 replaced (24 s);
- after: total 27.99 / 29.17, 433 shown, 21 replaced (8 s).
- Drawable fix only, 8 s: total 13.45 / 14.90, but 377 shown and 74 replaced.
- Touch-redraw fix only, the touch part of a 20 s run (8 s): total 23.39 / 24.92, 448 shown, 4 replaced.

So, honestly: the touch fix shows more frames, but its median time to present is higher than with drawables alone. Those extra redraws also drew some frames sooner than the screen refresh; the redraw wait depends on the phase between Host frames and the screen. Both fixes together are the ones kept.

## Failed on the way

- Tried and not kept: CADisableMinimumFrameDurationOnPhone (120 Hz) in Info.plist. 20 s: total 23.20 / 25.04, against 18.07 / 28.57 without. Median worse, p95 slightly better, no clear gain.
- Copy and upload are about 3.5 of the 16.7 ms, not a main part, so F34 (zero-copy import) was not raised.
- WebDriverAgent did not answer at first. A stale runner from the morning was the cause: `ios kill com.ryha.wda.xctrunner`, then `ui-15.sh up` fixed it.
- The Mac and the T490 were offline, so the phone's build was made on Linux with `ios-linux-build.sh`, and the Test host ran on this desktop.
- `cargo fmt` on this repo reformats about 50 files; undone, and not committed.

## Checked after the fix

On the phone, with a still desktop: the Keyboard handle, toolbar row scroll, Edge menu opening and End Stream all redraw.

Left: the iPhone rig's lumen is this build, paired with the removed Test host.

## How to repeat

- Build the IPA on Linux: `journal/2026-12-21-B38b-stream-lag/ios-linux-build.sh OLD_IPA OUT_IPA [WORK_DIR]`. It reuses the Info.plist of an IPA built before; it is not how lumen ships (ios/project.yml and Xcode do that).
- Read the numbers from a run's log: `python3 journal/2026-12-21-B38b-stream-lag/stages.py LOG [LABEL]`. It reads lumen's `frame times` debug lines, leaves out the first 60 frames, and prints median, p95 and max per Stage, plus shown and replaced counts. A label with "touch" in it keeps all frames.
- Desktop check: B38a's `journal/2026-12-21-B38a-frame-times/measure.sh`, with `TEST_HOST_ENCODER=vaapi`.

## Not verified

- Stream over Tailscale from the phone (its Tailscale is off).
- macOS and Android: compile only.
- Time from present to the screen's light. A third drawable could hold a frame up to one refresh longer; not measurable here, although the phone now shows about twice the frames.
- The app as Xcode builds it.
- The person's own feel of it.

## After the spec review

- A touch gesture's action (Stats, for one) now asks for a redraw itself: it had relied on the redraw for every touch. Compiled for iOS and covered by reading only; the phone run above was before this change.
- Only a hardware picture that still needs its copy is left out (iPhone, Mac, VA-API). Software decoders and Android's MediaCodec have copied it by then, so there leaving it out saves the decoder nothing: they catch up by decoding speed alone. The offline test models a decoder with a copy to save.
- The numbers end when present is handed over, not at the screen's light. A longer Fifo queue can lower them more than what the eye sees; B41 measures that with Metal's presentedTime.
- Drawing still shares the thread with touches. Its wait for the screen is now 1 ms, not 29.
