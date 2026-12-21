# B41: a Stream's frame is drawn when it arrives on iPhone (2026-12-21)

Result: fixed on the iPhone 15 Pro. In a 60 s Stream with a busy terminal, the total from first packet to present fell from 28.46 to 17.25 ms at p95 (B38b had 28.24), and the median from 17.49 to 12.08 ms. The gain to the eye is smaller. Metal's presentedTime, which is when a picture reaches the screen, shows the median from first packet to screen fell from 47.78 to 40.78 ms, and the p95 from 58.65 to 49.86 ms. So the real gain is about 7 ms at the median and 9 ms at p95, less than the total suggests. Shown 3771 frames and replaced 36 (before: 3780 and 27).

Task: a Stream's frame still waited on the iPhone after B38b. B38b's numbers stopped at present, so they could not see the waits after it. On the iPhone, winit delivers RedrawRequested with the screen refresh, so each redraw waited for the next refresh before it drew. B38a's check missed this. It ran on the Linux desktop only, where winit redraws at once under Mailbox. B38a named the iPhone run as not run.

## What was done

- New crates/lumen-app/src/shell/pacing.rs: the rule, with no platform code. A frame is drawn on arrival, unless the refresh it would make is already taken. Then it is a Held frame: the next frame replaces it, or it is drawn in time for the refresh after. LEAD is 22 ms, the time from the start of drawing to the earliest refresh. It was measured: iOS takes a finished picture one refresh before it is seen, 17.1 ms from present, plus about 4 ms of drawing. SLACK is 3 ms.
- New crates/lumen-app/src/shell/screen_time.rs: on iPhone, a subclass of wgpu's CAMetalLayer, made at runtime. Its nextDrawable adds Metal's presented handler. It logs a new debug line, "frame on screen", with wait, all and told.
- crates/lumen-app/src/shell/frame_times.rs: the on_screen stage time.
- crates/lumen-app/src/shell/draw.rs: draw_now, which draws a frame at once.
- crates/lumen-app/src/shell/app_events.rs and gpu.rs: while frames flow, a redraw asked for by lumen's controls waits for the next frame.
- crates/lumen-app/Cargo.toml: objc2, block2, objc2-metal and objc2-quartz-core for iOS. All were already in Cargo.lock.
- New crates/lumen-app/tests/draw_pacing.rs: 8 tests.

Other platforms are unchanged.

## Reproduced

Yes, on main's draw path before the fix. The failing check was the 60 s phone run: total p95 28.46 ms, and redraw median 5.03 ms, p95 14.42 ms (B38b had 4.38 and 14.47). The before build was this branch with DRAW_ON_ARRIVAL set to false, which is main's redraw path, plus the presentedTime log line. So both builds have screen times.

One 60 s run each, median / p95 in ms:

| stage | before | after |
|---|---|---|
| packets | 1.74 / 3.31 | 1.70 / 2.92 |
| queue | 0.06 / 0.15 | 0.07 / 0.15 |
| decode | 6.17 / 7.29 | 6.22 / 6.62 |
| copy | 0.86 / 2.16 | 0.89 / 1.41 |
| redraw | 5.03 / 14.42 | 0.05 / 0.09 |
| upload | 2.68 / 3.44 | 2.08 / 2.55 |
| present | 1.00 / 1.32 | 0.79 / 5.89 |
| total | 17.49 / 28.46 (max 31.33) | 12.08 / 17.25 (max 24.10) |
| present to screen (wait) | 30.40 / 31.09 | 28.81 / 32.72 |
| first packet to screen | 47.78 / 58.65 (max 60.71) | 40.78 / 49.86 (max 64.35) |
| shown / replaced | 3780 / 27 | 3771 / 36 |

The present p95 rose from 1.32 to 5.89 ms. A frame sometimes waits for a free drawable. The max from first packet to screen is higher after (64.35 against 60.71). The runs are one each, so this may be noise.

While a finger moves, for 8 s: total 27.60 / 28.91 became 11.94 / 15.88, and first packet to screen 58.11 / 58.91 became 43.98 / 51.79. The before here is an earlier version of this fix, not main. Its total is close to B38b's finger run (27.99 / 29.17). Main was not measured with a finger to the screen.

## Failed on the way

Tried and not kept. These are 15 to 20 s runs, median first packet to screen:

- The old path, in one run: 69.5 ms. The drawable queue was full at times. The old path had a hidden queue.
- Draw on arrival with no limit: 61.1 ms. The queue filled and present blocked for 13.8 ms.
- One picture on its way at a time: 51.8 ms, but only 268 shown and 657 replaced.
- Two pictures at a time: 48.5 ms, with 390 of 1110 replaced.
- Without SLACK: total p95 28.14 ms. Over 5% of frames were held, because arrivals sat at the deadline.
- egui's redraw on each touch took the next frame's refresh. With a finger moving, every frame was held: 58.1 ms.

Other problems on the way:

- WebDriverAgent was down at first. `ios kill com.ryha.wda.xctrunner`, then `ui-15.sh ID up`, fixed it.
- A PIN read off a sheet still sliding in was wrong. phone-run.sh now asks for the same PIN twice.
- The Mac was offline. The phone build was made on Linux with B38b's ios-linux-build.sh.

## Checked after the fix

On the phone, with a still desktop: the Keyboard handle, the Edge menu, Stats, Home and back mid-Stream, and End Stream all redraw.

## How to repeat

- Build and install on the phone: `journal/2026-12-21-B41-draw-on-arrival/build.sh`. It builds with B38b's `ios-linux-build.sh`, signs the IPA and installs it over the one on the phone. The pairing stays.
- Run a measured Stream: `journal/2026-12-21-B41-draw-on-arrival/phone-run.sh`, with `install ADDRESS:PORT`, then `run LABEL [SECS]`, or `touch LABEL` for a finger moving for 8 s. It needs the phone locked (`ui-15.sh lock ID`, with IPHONE_ME=ID), a signed IPA, and a running Test host. The logs go to target/b41/LABEL.log.
- Stream settings: the Test host with TEST_HOST_ENCODER=vaapi on the LAN address, HEVC, 2556x1178 at 60 fps, over Wi-Fi.
- Read the numbers: `screen.py LOG` for the screen times (wait, all, told), `timeline.py LOG` for each frame in order, and `latch.py LOG` for how late a picture can be drawn for a refresh. The table's stage rows come from B38b's `stages.py`.

## Not verified

- Phones or iPads with a 120 Hz screen for the app. REFRESH is fixed at 60 Hz. An iPad Pro may give 120.
- Stream over Tailscale.
- The app as Xcode builds it.
- The before with a finger moving, to the screen, on main.
- The person's own feel of it.
