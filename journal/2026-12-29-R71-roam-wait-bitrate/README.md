# R71: a lower bitrate shortens the Wi-Fi hold after a roam only a little

Date: 2026-12-29. Branch `task/R71`.

Result: only a little. For roams that took the T490 off its access point toward the far one, with lost packets counted, the median hold was 5.10 s at 20 Mbps, 4.31 s at 5, 3.99 s at 2, and 1.09 s with no Stream. The worst hardly changes (6.4, 7.0, 7.3 s). So a lower bitrate takes about 1 s off some holds and comes nowhere near having no Stream. That is not worth a worse picture and a restart of the Stream, so no bitrate change was filed. Why a Stream makes the hold so long is not known; filed R74 (low).

## Question

Task R71: after a roam (B134), packets lumen has sent wait up to 5 s in the T490's Wi-Fi. Without a Stream the longest was 1.1 s. Does a lower bitrate shorten the wait?

## Method

- B134's `probe.py`: a small packet every 20 ms from the T490 to the desktop, one per mark. Only the unmarked (TOS 0) packets are counted.
- During the Stream, `wpa_cli` roams the T490 alternately to a far and a near access point, 15 s apart, 4 pairs per run.
- 5 rounds, each with 20, 5 and 2 Mbps and no Stream, in another order each round, so a slow change in the air falls on every bitrate alike.
- Real T490 (Intel UHD 620). lumen release build from this branch. Sunshine Test host on the desktop: H.264 in software, 1920x1080, 4:2:0, hardware decode on the T490.
- The screen is full of new random text each frame, so the encoder fills the asked bitrate.

## Results

"Longest wait" is for packets that arrived. Many far roams under a Stream also lost 150 or more packets (3 s of them), so the first table counts those too: how long from a send until it, or anything sent after it, got through. It takes the far roams where the T490 was not on the same access point 2 s after the command (on the far one, or between the two).

| Asked bitrate | Received, median | Roams | Hold: median | 90th pct | Worst | Over 2 s |
|---|---|---|---|---|---|---|
| 20 Mbps | 11.1 Mbps | 19 | 5.10 s | 6.06 s | 6.38 s | 19 |
| 5 Mbps | 4.0 Mbps | 20 | 4.31 s | 5.99 s | 6.98 s | 20 |
| 2 Mbps | 2.8 Mbps | 19 | 3.99 s | 5.92 s | 7.32 s | 16 |
| no Stream | 0.0 Mbps | 16 | 1.09 s | 1.13 s | 1.13 s | 0 |

The tables below are the longest wait of arrived packets.

All roams
| Asked bitrate | Roams | Received, median | Longest wait: median | 90th pct | Worst | Roams over 1 s | Over 2 s |
|---|---|---|---|---|---|---|---|
| 20 Mbps | 40 | 15.5 Mbps | 1.08 s | 5.60 s | 6.38 s | 28 | 15 |
| 5 Mbps | 40 | 5.3 Mbps | 1.05 s | 5.33 s | 6.98 s | 30 | 10 |
| 2 Mbps | 40 | 3.4 Mbps | 1.05 s | 5.01 s | 7.43 s | 25 | 9 |
| no Stream | 40 | 0.0 Mbps | 1.00 s | 1.07 s | 1.09 s | 20 | 0 |

Roams that had taken the T490 to the far access point 2 s later
| Asked bitrate | Roams | Received, median | Longest wait: median | 90th pct | Worst | Over 1 s | Over 2 s |
|---|---|---|---|---|---|---|---|
| 20 Mbps | 10 | 8.5 Mbps | 5.55 s | 6.22 s | 6.38 s | 10 | 10 |
| 5 Mbps | 9 | 3.4 Mbps | 5.33 s | 5.99 s | 6.98 s | 9 | 9 |
| 2 Mbps | 12 | 2.8 Mbps | 4.65 s | 5.92 s | 7.43 s | 12 | 9 |
| no Stream | 16 | 0.0 Mbps | 1.05 s | 1.07 s | 1.09 s | 12 | 0 |

Roams back to the near access point
| Asked bitrate | Roams | Longest wait: median | Worst | Over 2 s |
|---|---|---|---|---|
| 20 Mbps | 20 | 1.00 s | 3.26 s | 5 |
| 5 Mbps | 20 | 1.04 s | 2.09 s | 1 |
| 2 Mbps | 20 | 1.03 s | 1.59 s | 0 |
| no Stream | 20 | 0.73 s | 1.08 s | 0 |

Of the 34 waits over 2 s in all Stream runs, 28 came from roams that had taken the T490 to the far access point. The other 6 were roams back to the near access point: 5 at 20 Mbps and 1 at 5.

## Caveats

- "2 Mbps" was really about 3.4 Mbps on the wire. The noise is so hard to encode that the encoder hits its quality floor, and the Host adds repair packets. The range measured is about 15.5 down to 3.4 Mbps.
- lumen never lowered the bitrate by itself in any run, so each run stayed at its asked bitrate. It did lose and restart the Stream (4 s of silence from the Host) 1 to 4 times in each of the 15 Stream runs, 34 losses in all. In every one, no frame had been decoded for 3.9 s or more before, so lumen was not dropping a picture that was still moving.
- Under a Stream, 2 s after a far roam command the T490 was often between access points (27 of 60 roams), which never happened without one.
- The roams are not independent trials and the radio changes over the hour, so a 1 s difference between medians is a hint, not a proof.
- `from` or `moved` is empty in `roams.csv` when `iw` showed no connection at that moment (between two access points).

## Files

- `run.sh`: on the desktop, one run. Starts a probe receiver in a `python:3-alpine` container on port 61996, starts `t490-r71.sh run` on the T490 as a systemd user service, waits, then copies the logs back as NAME.probe, NAME.roam and NAME.lumen (no lumen log for no Stream).
- `all.sh`: on the desktop, the five rounds of `run.sh` (20, 5, 2 Mbps and no Stream, 4 pairs each). About an hour.
- `t490-r71.sh`: on the T490, copied to `~/lumen-r71`. `pair` saves the pairing with a 3 s live check. `run` sets the bitrate in `lumen.toml`, starts a headless sway and `lumen connect`, runs `probe.py send`, and logs each roam (far, then near) with the access point before and after.
- `host-noise.sh`: in the Test host's container, an xterm that prints new random base64 text every 16 ms.
- `analyze.py`: reads a folder of runs. For each roam it takes the longest wait of the TOS 0 packets in the 14.5 s after the roam command, prints the tables above, lists runs where lumen lowered its bitrate or lost the Stream, and with a second argument writes one CSV line per roam.
- `roams.csv`: one line per roam: run, kbps, held (lost packets counted), to, from, moved, longest, over_200ms, lost, received_mbps.

Raw logs (about 16 MB) were not kept in the repo; `roams.csv` is.

## How to run again

1. Build lumen. Copy `lumen`, `t490-r71.sh` and B134's `probe.py` to `~/lumen-r71` on the T490.
2. On the desktop, start a Test host on port 61989 with `TEST_HOST_BIND` set to the LAN address. Run `host-noise.sh` in its container.
3. Pair: `t490-r71.sh pair HOST:PORT PIN` on the T490, with `scripts/test-host/pin.sh`.
4. Run `all.sh OUT` with `HOST_ADDR`, `FAR` and `NEAR` set (the access points' BSSIDs).
5. Analyze: `analyze.py OUT roams.csv`.

## Tried and failed

- Chroma "420" is not a config value. The value is `yuv420`.
- The first script rewrote `lumen.toml` before each run and lost the saved pairing, so lumen streamed nothing.

## State at the end

Files removed from the T490. Its Wi-Fi is on, on the near access point. The Test host container was removed. The T490 was released.

## Not verified

- Other Wi-Fi cards, other systems, other networks and Apollo.
- Bitrates below about 3.4 Mbps on the wire.
- Where exactly the packets wait.
- The still time of the picture as a person sees it. Only the probe's waits were measured.
- A Stream that plays sound (the runs used `audio = false`).
