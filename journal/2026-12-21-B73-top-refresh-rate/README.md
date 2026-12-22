# B73: lumen's own screens at 120 Hz on a 120 Hz iPhone (2026-12-21)

Result: fixed on the iPhone 15 Pro. The Settings screen sliding in, its scrolling and the slide back now reach the screen 8.34 ms apart (median). Before they were 16.67 ms apart, which is 60 Hz. Nothing is drawn while idle, before or after. A 60 s Stream also reaches the screen sooner. First packet to screen, p95 fell from 48.90 to 32.01 ms, and the median from 43.57 to 26.69 ms.

Task: the person saw lumen's own screens run at 60 Hz on their 120 Hz iPhone (iphone192). There were three causes. ios/project.yml had no CADisableMinimumFrameDurationOnPhone key. Nothing asked for a higher rate. The Pacer's refresh was a fixed 60 Hz.

## Why B38b's check missed it

It measured one 60 s Stream only, from packet to present. A 60 fps Stream looks the same on a screen held to 60 Hz, and lumen's own screens (Settings sliding in, the Host list scrolling) were never measured. B38b tried the Info.plist key alone, in a Stream, saw no gain and left it out.

## What was done

- ios/project.yml: the CADisableMinimumFrameDurationOnPhone key. scripts/build-ios-linux.sh reads it. The built IPA's Info.plist has it, and the before IPA did not.
- New crates/lumen-app/src/shell/refresh_rate.rs: a CADisplayLink asks for a frame rate range of 2/3 of the top rate, the top rate, and the top rate (80, 120, 120 on this phone). It runs while a finger is down, while a screen moves (egui asks for an immediate repaint) or while a Stream shows. Otherwise it is paused. It draws nothing. Each tick gives the Pacer the real refresh time, targetTimestamp minus timestamp. That time is used only between 4.1 and 41.7 ms.
- crates/lumen-app/src/shell/pacing.rs: the lead is now one refresh plus 5.33 ms of drawing. That is 22 ms at 60 Hz, as before, and 13.67 ms at 120 Hz.
- crates/lumen-app/src/shell/screen_time.rs: a debug line, "picture on screen", with apart= (ms since the picture before) for pictures that have no Stream frame.
- Wiring in crates/lumen-app/src/shell/mod.rs, shell/app_events.rs and shell/draw.rs. crates/lumen-app/Cargo.toml adds the features CADisplayLink, CAFrameRateRange and NSRunLoop.
- crates/lumen-app/tests/draw_pacing.rs: 14 tests pass. New ones check a 120 fps Stream on a 120 Hz screen, the Pacer counting with the real refresh time (and ignoring 0 and 1 s), and the top rate being asked only while something moves.

## Reproduced

Yes, on main's code. The before build was main (20a5e21) plus only the "picture on screen" log line.

Settings screen slide, scroll and slide back, median / p95 / max of ms apart, and the share under 12.5 ms:

| run | before | after |
|---|---|---|
| Settings slide | 16.67 / 16.67 / 33.34, 0% | 8.34 / 16.67 / 29.17, 92% |
| scroll | 16.67 / 20.84 / 20.84, 0% | 8.34 / 8.34 / 16.67, 100% |
| slide back | 16.67 / 16.67 / 16.67, 0% | 8.34 / 8.34 / 16.67, 98% |
| idle 6 s | 0 pictures | 0 pictures |

Pictures per run (Settings slide, scroll, slide back): before 25, 182, 27. After 42, 373, 48.

## Stream numbers

A 60 s Stream, with the Test host on this desktop's LAN address, TEST_HOST_ENCODER=vaapi, a busy terminal, Wi-Fi and default settings. Median / p95 in ms. The columns are before, after (which asks for the top rate in a Stream), and after without asking. The last one is the LUMEN_DRAW=quiet experiment build only.

| stage | before | after | after, no request (experiment) |
|---|---|---|---|
| total (packet to present) | 13.15 / 16.42 | 12.86 / 14.59 | 24.72 / 29.60 |
| present | 0.74 / 4.04 | 0.70 / 0.87 | 12.18 / 14.18 |
| present to screen (wait) | 30.43 / 32.77 | 13.59 / 18.55 | 32.43 / 32.75 |
| first packet to screen | 43.57 / 48.90 (max 67.09) | 26.69 / 32.01 (max 44.82) | 57.10 / 62.03 (max 87.92) |
| shown / replaced | 3761 / 34 | 3806 / 2 | 3790 / 17 |

So a Stream keeps asking for the top rate, as the code is committed. Without the request, the screen stayed at 60 Hz while the Pacer had counted with the last 120 Hz tick. Present then waited 12 ms, which is worse than before. The experiment's switch was in the measuring build only, not in the commit.

Low Power Mode was off (battery icon green, charging).

## Failed on the way

The Host list was too short to scroll on the phone, with one paired Host. So the Settings screen was dragged instead.

## Left behind

The iPhone 15 Pro keeps the after build, with the LUMEN_DRAW experiment switch. It is paired with the Test host, which has since been removed.

## How to repeat

- journal/2026-12-21-B73-top-refresh-rate/phone-run.sh: `pair IPA ADDRESS:PORT`, `over IPA`, `screens LABEL`, `stream LABEL [SECS]`.
- `apart.py LOG [NAME FROM TO]...` reads the "picture on screen" gaps.
- It needs the phone locked (ui-15.sh lock) and a Test host: scripts/iphone-check.sh host, with TEST_HOST_BIND set to the LAN address and TEST_HOST_ENCODER=vaapi.
- The phone's builds were made on Linux with scripts/build-ios-linux.sh and signed with scripts/iphone-check.sh sign.
- B41's stages.py and screen.py read the Stream numbers.

## After the spec review

- When the display link pauses, the Pacer's refresh time goes back to 60 Hz. Before, it kept the last tick's time. That is wrong once iOS drops the app to 60 Hz. The LUMEN_DRAW=quiet run showed the cost: present waited 12 ms. Today a Stream keeps the link running, so this only guards later changes. Compiled for iOS. Not run on the phone, because it came after the phone runs.
- The 120 fps test now checks every frame after the extra frame, not only the last. At most MOST_EARLY (8) frames fall a refresh behind, then one catches up, as at 60 Hz. Over 83 phases: 0 behind in 24, 1 in 30, 8 in 29.
- The reviewer said the 120 Hz test bound had been loosened. It had not. The old bound was LEAD + TICK, with LEAD the 60 Hz lead (22 ms). That is the same as lead(FAST) + FAST.
- The Host list was not scrolled. It was too short with one paired Host. The measured scroll is the Settings screen's drag. The Settings slide's p95 is 16.67 ms. Its first pictures come while the screen is still going up from 60 Hz, because the link starts at the finger's touch. 92% are under 12.5 ms.
- A Stream keeps asking for the top rate the whole time. The task did not ask for that. It is kept because the numbers show a Stream without it is slower than before.

## Not verified

- The pause-to-60 Hz reset on the phone.
- The person's own iPhone (iphone192) and their feel of it.
- Stream over Tailscale.
- The app as Xcode builds it.
- Battery use of a Stream at 120 Hz. The screen now stays at 120 Hz while a Stream shows.
- One run each, so a few ms may be noise.
- Low Power Mode on. The tick's refresh time should give 60 Hz then, but it was not checked.
