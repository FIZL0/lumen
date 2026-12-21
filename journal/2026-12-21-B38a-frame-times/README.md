# B38a: where a Stream's time goes (2026-12-21)

Result: the lag was not reproduced on this desktop. From a frame's first packet to present takes 3 to 4 ms (p95 under 5 ms) at 60.0 fps. The biggest parts are software decode + upload, or with hardware decode the copy to CPU memory + upload (about 2.7 of 3.0 ms). Packet size makes no difference here. The iPhone was not measured.

Task: measure where a Stream's time goes, changing no behaviour. Successor B38b fixes the stages shown to be the lag.

## What was done

- New crates/lumen-app/src/frame_times.rs: seven Stages per frame (packets, queue, decode, copy, redraw, upload, present), the per-second medians, and a debug log line per shown frame (`frame times`, ms, with total) and per replaced frame.
- lumen-proto's VideoFrame now carries `received` (first packet and completing packet times), stamped when read from the socket. crates/lumen-proto/src/video.rs, decode_feed.rs and live_check.rs were outside the task's file list but needed: only the depacketizer knows the first packet.
- The Full stats overlay has one more line: each Stage's median over the last second, and frames replaced. `decode ms` on the existing line is unchanged and still includes the copy; the new line splits them.
- Pictures are matched to their frames by timestamp, since some decoders give a picture out a few frames late.
- Tests: tests/stats_overlay.rs (the new line, dashes when nothing was measured), unit tests in frame_times.rs, and one in lumen-proto/tests/stream_fec.rs for arrival times.

## Measurements

2026-12-21, this desktop (Radeon RX 9070 XT). Test host at this desktop's own tailnet address (TEST_HOST_BIND). Lumen window 1920x1080 in a headless sway. Random text scrolling in a terminal on the Host. First 60 frames left out. Median / p95, ms.

60 s, Test host default (H.264 4:4:4, software decoder; load average 2 to 3):

| stage   | 1024-byte   | 1392-byte   |
|---------|-------------|-------------|
| packets | 0.01 / 0.02 | 0.01 / 0.02 |
| queue   | 0.02 / 0.03 | 0.02 / 0.03 |
| decode  | 2.57 / 2.88 | 1.91 / 2.33 |
| copy    | 0 / 0       | 0 / 0       |
| redraw  | 0.02 / 0.02 | 0.02 / 0.02 |
| upload  | 1.24 / 1.35 | 1.24 / 1.35 |
| present | 0.29 / 0.41 | 0.16 / 0.28 |
| total   | 4.18 / 4.55 | 3.40 / 3.89 |

- Frames shown: 3719 at 60.0 fps, longest gap 20 ms (1024); 3635 at 60.0 fps, longest gap 21 ms (1392).
- Copy is 0 because nothing is copied in software decode.
- Replaced frames were not logged yet in these two runs. 60.0 fps and no gap over 30 ms say few or none.

20 s, `TEST_HOST_ENCODER=vaapi` (HEVC 4:2:0, hardware decode), 1024-byte:

| stage   | median / p95 |
|---------|--------------|
| packets | 0.01 / 0.02 |
| queue   | 0.01 / 0.02 |
| decode  | 0.07 / 0.10 |
| copy    | 2.08 / 2.22 |
| redraw  | 0.01 / 0.02 |
| upload  | 0.65 / 0.71 |
| present | 0.13 / 0.20 |
| total   | 2.97 / 3.22 |

- The first 1392 run of the same setup showed copy at 6.91 / 7.06.
- Repeated 15 s runs in the order 1392, 1024, 1392, 1024 gave copy medians of 2.15, 2.09, 2.08, 2.05 and totals of 3.04, 3.00, 2.97, 2.94. So the 7 ms was a one-off (cause not found; perhaps the GPU's clock state), not packet size.
- Replaced frames in those runs: 0, 0, 0, 1.

20 s, a throwaway build that presents in step with the screen (AutoVsync/Fifo, which the iPhone uses; this desktop uses Mailbox):

- present 0.13 / 8.14, max 15.45
- total 3.05 / 11.00, max 31.70
- two gaps over 30 ms
- With Fifo the redraw waits for the screen on the thread that also handles touches.

## Which stages could be the lag (for B38b)

None on this desktop is large enough to feel. Queue is about 0, so the decode queue does not build up here.

Candidates to look at on a phone:
- present under Fifo (8 ms p95 even here);
- copy + upload (most of the time with hardware decode, on a much faster machine than a phone).

Not claimed as the phone's cause.

## Failed on the way

- The first trial used software decoding (the Test host offers 4:4:4, which the GPU cannot decode), so copy read 0. The vaapi runs were added for that.
- The T490, a real second machine, did not answer ssh (timed out).
- The 1392 runs used a throwaway build with `remote` forced off, since B36 gives tailnet Hosts 1024. The Host's log confirmed packetSize 1024 and 1392. Neither throwaway edit is committed.

## Reproduced

No. No check failed here the way the person described it.

## How to repeat

`journal/2026-12-21-B38a-frame-times/measure.sh LUMEN_BINARY LABEL [SECONDS]`, with TEST_HOST_ENCODER=vaapi for hardware decode. Output goes to target/frame-times/LABEL.

Live check of the new line: a screenshot of a Stream with the Full overlay (stats Key combo twice) shows the line with numbers.

## Not verified

- iPhone numbers. The rig's WebDriverAgent does not launch (T69, needs re-signing). By hand: open a Stream on the iPhone, turn stats to Full, and read the packets to present line.
- A Stream across a real tailnet link. Host and Client were the same machine, so packets never crossed the tunnel. The packets Stage and any loss are not representative.
- Time before the first packet is read (Host, network, socket buffer) and after present is handed over (compositor, screen) is not in these numbers.
