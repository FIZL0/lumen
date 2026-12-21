# B38a: where a Stream's time goes (2026-12-21)

Result: the lag was not reproduced on this desktop. From a frame's first packet to present takes 3 to 4 ms (p95 under 5 ms) at 60 fps, with no frame replaced. The biggest parts are software decode + upload, or with hardware decode the copy to CPU memory + upload (about 2.7 of 3.0 ms). 1024-byte packets are no quicker or slower to arrive than 1392 here. The iPhone was not measured.

Task: measure where a Stream's time goes, changing no behaviour. Successor B38b fixes the stages shown to be the lag.

## What was done

- New crates/lumen-app/src/frame_times.rs: seven Stages per frame (packets, queue, decode, copy, redraw, upload, present), the per-second medians, and a debug log line per shown frame (`frame times`, ms, with total) and per replaced frame.
- lumen-proto's VideoFrame now carries `received` (first packet and completing packet times), stamped when read from the socket. crates/lumen-proto/src/video.rs, decode_feed.rs and live_check.rs were outside the task's file list but needed: only the depacketizer knows the first packet.
- The Full stats overlay has one more line: each Stage's median over the last second, and frames replaced. `decode ms` on the existing line is unchanged and still includes the copy; the new line splits them.
- Pictures are matched to their frames by timestamp, since some decoders give a picture out a few frames late.
- Tests: tests/stats_overlay.rs (the new line, dashes when nothing was measured), unit tests in frame_times.rs, and one in lumen-proto/tests/stream_fec.rs for arrival times.

## Measurements

2026-12-21, this desktop (Radeon RX 9070 XT). Test host at this desktop's own tailnet address (TEST_HOST_BIND). lumen window 1920x1080 in a headless sway. Random text scrolling in a terminal on the Host. First 60 frames left out. 60 s at 60 fps each, load average 2 to 4. Median / p95, ms.

| stage   | software, 1024 | software, 1392 | hardware, 1024 | hardware, 1392 |
|---------|----------------|----------------|----------------|----------------|
| packets | 0.02 / 0.03 | 0.01 / 0.02 | 0.01 / 0.02 | 0.01 / 0.02 |
| queue   | 0.03 / 0.04 | 0.02 / 0.03 | 0.01 / 0.02 | 0.01 / 0.02 |
| decode  | 2.37 / 2.87 | 1.88 / 2.43 | 0.07 / 0.10 | 0.08 / 0.14 |
| copy    | 0.00 / 0.00 | 0.00 / 0.00 | 2.08 / 2.21 | 2.10 / 2.27 |
| redraw  | 0.03 / 0.04 | 0.02 / 0.03 | 0.01 / 0.02 | 0.01 / 0.02 |
| upload  | 1.30 / 1.43 | 1.24 / 1.34 | 0.64 / 0.72 | 0.67 / 0.75 |
| present | 0.27 / 0.41 | 0.21 / 0.32 | 0.16 / 0.25 | 0.20 / 0.32 |
| total   | 4.05 / 4.68 | 3.41 / 4.05 | 2.99 / 3.30 | 3.05 / 3.49 |
| shown / replaced | 3717 / 0 | 3715 / 0 | 3717 / 0 | 3718 / 0 |

- Software: the Test host's default, H.264 4:4:4. Hardware: `TEST_HOST_ENCODER=vaapi`, HEVC 4:2:0. The longest total was 12 ms.
- A software decoder copies the picture out of its own memory before handing it over: that copy is inside decode, and the copy stage reads 0. With hardware decode, copy includes any wait for the GPU to finish decoding, so it is not all copying; these numbers cannot split the two.
- Packet size: no difference with hardware decode. With software decode the 1024-byte runs decoded about 0.5 ms slower in all three pairs (both orders); the cause was not looked for.
- In 2 of the 8 hardware runs at 1392, and none of the 8 at 1024, copy took 6.9 ms for the whole run. Not explained (perhaps the GPU's clock state): the other 1392 runs, in between and after, gave 2.1 ms.

20 s, a throwaway build that presents in step with the screen (AutoVsync/Fifo, which the iPhone uses; this desktop uses Mailbox):

- present 0.13 / 8.14, max 15.45
- total 3.05 / 11.00, max 31.70
- two gaps over 30 ms
- Its log went to the disk, so the longest times may include log writes.
- With Fifo the redraw waits for the screen on the thread that also handles touches.

## Which stages could be the lag (for B38b)

None on this desktop is large enough to feel. Queue is about 0, so the decode queue does not build up here.

Candidates to look at on a phone:
- present under Fifo (8 ms p95 even here);
- copy + upload (most of the time with hardware decode, on a much faster machine than a phone).

Not claimed as the phone's cause.

## Failed on the way

- One earlier set of 60 s runs, with other work on the machine (load average 5 to 8), froze for 0.35 to 1.5 s once per run, and replaced 4 to 13 frames. The window and the decode thread stopped together, right at a log line. With lumen's log kept in memory (/tmp) the freezes were gone (the load was lower too). So they were most likely slow disk writes of the debug log, not the Stream; measure.sh now logs to /tmp. When reading `LUMEN_LOG=debug` output, remember that a slow log write stops the window.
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
