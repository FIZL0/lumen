# B72: a Stream showed one picture and then stood still (2026-12-21)

Result: a freeze that looks like the reported one was reproduced, and is fixed. It comes from a link too slow for the Stream. That this is what the person had is likely, not proven. On the iPhone 15 Pro over Tailscale, with the link held to 18 Mbps, main's code froze for 30.4 of 32.3 s. With both fixes it froze for 4.2 of 40.0 s, and the longest freeze was 3.39 s. On a clean link the picture moved for 75 s and the bitrate did not change. The person's own iPhone and network are not tested.

## Reproduced

The report, 2026-12-21: "the stream i joined showed the first image but wouldn't update". The same message said the Edge menu flew up from the bottom. That menu exists only in a Stream. Sunshine's log shows the app being ended, as End Stream does. So lumen's own controls were probably still drawing. This is an inference. Every draw takes the newest decoded frame, so the stop had to happen before the draw.

Reproduced on main's code, before the fix. The Client was the iPhone 15 Pro, over Tailscale. The Stream was HEVC, 2622x1206 at 60 fps, with the log at debug. The Test host's link was held to 18 Mbps (netem rate 18mbit, limit 60, delay 15 ms, in the Test host's own container). The Stream asked for 30.5 Mbps.

- Main: FAILED. 72 frames came. Then the picture stood still for 13.3 s, from 1.9 s on. In all, it stood still for 30.4 of 32.3 s. Near the end the Host stopped answering, and lumen reconnected. 74 MB left the Host. Screenshots 5 s apart were the same, while a terminal scrolled.
- B41 off (DRAW_ON_ARRIVAL false, both fixes switched off), same link: it froze too. 81 frames came in 2.0 s, then nothing for 28 s. After about 25 s the Control stream was lost, and the Stream ended. So B41 is not the cause.

## Cause

Two parts.

1. VideoDepacketizer asked for an IDR frame once. It asked again only after 120 whole frames were dropped. On a bad link few frames arrive whole, so it asked about every 4 s (Sunshine's log). With no whole frame, it never asked again.
2. The Host keeps sending at the bitrate the Stream asked for. On a link slower than that, every IDR frame is lost too.

## Fix

Fix 1: crates/lumen-proto/src/video.rs, IDR_ASK_AGAIN. While it waits, it asks again every 500 ms. Test: crates/lumen-proto/tests/idr_again.rs. On main's logic it FAILED with "asked only at [16.667ms]" over 3 s of lossy frames. It passes now.

Fix 2: new crates/lumen-app/src/slow_link.rs. If three one-second windows in a row have IDR requests because of lost packets (not because the decoder failed; found by the spec review) and fewer than 10 decoded fps, the bitrate is halved, to at least 2 Mbps. The Stream then starts again through /resume, with a Slow link notice. The Host cannot change the bitrate of a running Stream, so lumen starts it again. Wired in shell/stream.rs, lower_bitrate. Test: crates/lumen-app/tests/slow_link.rs. It also logs a warn line that says which stage stopped. A phone's default log level shows it.

Freeze time, from gaps.py:

| run | main | fix 1 only | both fixes |
|---|---|---|---|
| slow link, 18 Mbps | 30.4 of 32.3 s | 29.2 of 32.3 s | 4.2 of 40.0 s (longest 3.39 s, then 15.2 Mbps and moving) |

Burst loss (netem loss gemodel 1% 15% 100% 0%): main froze for 10.9 of 23.5 s, in freezes of about 2.2 s. Fix 1 only: 2.3 of 23.8 s, longest 0.58 s. The main burst run was at 2556x1178 against the older Sunshine. The fixed run was at 2622x1206 against the newer one.

Checked after the fix, on a clean link over Tailscale, for 75 s: 4441 frames, no stand-still over 0.07 s, and the bitrate never lowered. Screenshots 5 s apart differed, at the start and after 60 s.

The final code, after the spec review, at the phone's own size (2556x1178, 29.0 Mbps): on the 18 Mbps link the picture stood still for 3.9 of 40.1 s (longest 2.60 s), then moved at 14.5 Mbps. On a clean link for 25 s it did not stand still.

Timing against B41's 60 s run (the 75 s run, before the spec review's change, which is not in the drawing path):

- Total, median / p95: 12.82 / 15.50 ms (B41: 12.32 / 15.29).
- First packet to screen, median / p95: 43.67 / 47.79 ms (B41: 39.19 / 47.73). The median moves with the phase between the Host's frames and the screen, so p95 is the number to compare.
- Frames a refresh late: 3% (B41: 4%).
- The short runs of about 25 s spread more: first packet to screen p95 was 44.75 to 46.81 ms before the fix and 50.07 and 50.25 ms after it. The fix changes nothing in drawing, and the long run agrees with B41, so this is taken as the phase between Host and screen. It was not proven with more runs.

Not changed: get_current_texture failures are still logged at debug, as nothing pointed at them. Filed: B76, a decoder error that comes out with the picture asks for no IDR frame (found by reading, not seen).

## Why B41's check missed it

B41 ran over the LAN. The LAN carries far more than the Stream's bitrate, so a slow link never happened there. B41's journal also listed "Stream over Tailscale" as not verified. The bug is not from B41. It is older. B41 also measured frames that arrived, not frames that never came.

## Ruled out

On the phone, with main's code, the picture kept moving in each of these:

- Tailscale with a clean link: first with a still desktop, then with a moving one.
- 3% random loss. The picture went on. Short freezes were not measured in detail.
- Turning the phone 0.3 s and 2 s after the tap.
- The size 2622x1206.
- The person's exact Host versions (Sunshine 2026.914.233613, Mesa 26.3.1), in a private container.

## Mistakes on the way

- A first run had WebDriverAgent down. It read as "0% changed", but it was no result. freeze-run.sh now refuses to run without it.
- The burst-loss run was first called fine, because screenshots 5 s apart miss 2 s freezes. gaps.py showed the freezes.
- gaps.py first missed a freeze that never ends. Fixed.
- The Arch-based Host has a black desktop, because its wallpaper step failed. Black is its true still picture.

## How to repeat

- Pair and install with B41's phone-run.sh first.
- Run a measured Stream: freeze-run.sh LABEL [SECS]. TURN=N turns the phone.
- Read the freeze times: gaps.py LOG...
- The 2622x1206 size needed a throwaway build with a LUMEN_SIZE variable. It was not committed. The script still passes it, but the app ignores it.
- Netem: a small alpine image with tc, run with --network container:lumen-test-host --cap-add NET_ADMIN.

## Not verified

- The person's own iPhone and network. That their link was too slow at 13:47 is not proven. It is the one cause found that gives the same picture.
- A Stream through the person's own Sunshine (wlroots capture).
- Apollo.
- How the lower bitrate feels to the person.
- A link that gets fast again. The bitrate does not rise again within that Stream.
