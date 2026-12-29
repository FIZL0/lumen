# R74: the Wi-Fi priority mark makes the T490 hold its packets after a roam

Date: 2026-12-29. Branch `task/R74`.

Result: it is not decoding, drawing or CPU/GPU. It is the Wi-Fi priority mark on the downlink packets. lumen, on a local network, asks the Host to mark video and audio. Plain UDP marked like the video (0xa0), with no lumen at all, gives a similar hold (median 4.2 s, a Stream 5.5 s). Unmarked, the Stream holds about as plain UDP does. Filed B152 to stop asking for the mark on a local network. Why the marked traffic holds is not known.

## Question

Task R74: on the T490, a roam to the farther access point (AP) holds the packets it sends about 5 s under a Stream, but about 1 s with no Stream (R71). Does plain downlink UDP with no lumen do the same? If only a Stream does, which part of lumen does it?

## Method

- B134's `probe.py`: a 60-byte packet every 20 ms per TOS from the T490 to the desktop. Only the unmarked (TOS 0) packets are counted.
- `wpa_cli` roams the T490 far, then near, 15 s apart, 4 pairs per run.
- 4 rounds of 7 loads, in rotating order, about 80 minutes.
- Real T490 (Intel UHD 620). Desktop wired. Sunshine Test host on the desktop: H.264 in software, 1920x1080, 4:2:0, hardware decode on the T490, 20 Mbps asked. The screen is full of random text (R71's `host-noise.sh`). Audio is off in the Client, but the Host still sends audio packets.
- Plain UDP: `load.py`, 1400-byte packets, 60 bursts a second.

## Results

"Hold" is, for each far roam that left the AP, the time from a send until it, or anything sent after it, got through. Lost packets are counted. Each load had 16 far roams; those where the T490 was still on the same AP 2 s after the command are left out (0 to 3 per load). `analyze.py` also prints all far roams, the roams back and the longest waits.

| load | roams | received, median | hold, median | 90th pct | worst | over 2 s | lost, median |
|---|---|---|---|---|---|---|---|
| none | 13 | 0.0 Mbps | 1.05 s | 1.09 s | 1.10 s | 0 | 3 |
| plain UDP 3 Mbps | 15 | 3.0 Mbps | 1.26 s | 3.37 s | 4.15 s | 5 | 2 |
| plain UDP 15 Mbps | 14 | 14.8 Mbps | 1.20 s | 3.40 s | 4.12 s | 5 | 2 |
| UDP 15 Mbps marked 0xa0 | 16 | 14.7 Mbps | 4.23 s | 5.88 s | 6.17 s | 16 | 6 |
| Stream as lumen is, windowless (lumen live-check: received and decoded, nothing drawn) | 16 | 9.5 Mbps | 4.54 s | 7.31 s | 7.69 s | 12 | 58 |
| Stream as lumen is (lumen connect) | 14 | 10.4 Mbps | 5.45 s | 6.21 s | 6.63 s | 14 | 152 |
| Stream unmarked (lumen connect, throwaway build) | 16 | 16.4 Mbps | 1.31 s | 4.17 s | 17.35 s | 5 | 4 |

CPU busy was 2-8 % in every load.

- Plain UDP is not quite the same as no load. About a third of its far roams also held over 2 s (worst about 4 s), but the median stays about 1.2 s. It does not hold as consistently as marked traffic (over 2 s: marked UDP 16 of 16, Stream 14 of 14, windowless Stream 12 of 16).
- A Stream lost many more packets than marked UDP (median 152 against 6). Why was not looked into.
- The unmarked Stream looks like plain UDP (5 of 16 over 2 s).
- 9 of the 224 roams (both directions, over loads none, udp3, udp15, udp15m and unmarked) were long dropouts of 11-18 s, where the T490 received next to nothing for most of it. Most are roams back, or far roams that did not leave the AP, so the table above has only the unmarked Stream's 17.35 s; all are in `roams.csv`. The cause was not looked into.
- In one smoke run, during a Stream, the far AP asked the T490 to move back (wpa_supplicant "WNM: Preferred List Available"). Not followed up.

## Which part of lumen

The request for the mark in the Stream setup, in `crates/lumen-proto/src/rtsp.rs` about line 370: `x-nv-vqos[0].qosTrafficType=5` and `x-nv-aqos.qosTrafficType=4` on a local network, `0` and `0` when remote. Sunshine then sends video with TOS 0xa0 (CS5, Wi-Fi video queue) and audio with 0xc0 (CS6, voice queue), as seen on the wire with `tos.py`. Not its sends, decoding or drawing.

## Caveats

- Why a marked downlink makes the T490 hold the packets it sends (the AP's video queue, or iwlwifi) is not known.
- The roams are not independent trials, and the radio changes over the hour, so a 1 s difference between medians is a hint, not a proof.

## Files

- `load.py`: plain UDP load, 1400-byte packets in 60 bursts a second.
- `t490-r74.sh`: on the T490, copied to `~/lumen-r74`. `pair` saves the pairing with a 3 s live check. `run` starts the load, the Stream or none, and the roams, and logs each roam with the AP before and after.
- `run.sh`: on the desktop, one run: `run.sh OUT_DIR NAME LOAD PAIRS`. LOAD is none, udp3, udp15, udp15m (marked 0xa0), stream, check or unmarked. It starts the probe receiver and, for a udp load, `load.py`, then `t490-r74.sh run` on the T490.
- `all.sh`: on the desktop, the rounds of `run.sh`.
- `analyze.py`: reads a folder of runs and prints the tables above; with a second argument it writes one CSV line per roam.
- `tos.py`: captures the TOS of the packets on the wire. Run in the Test host container's network with `--cap-add NET_RAW`.
- `roams.csv`: one line per roam.

Raw logs were not kept in the repo; `roams.csv` is.

## How to run again

1. Build lumen. Build `lumen-unmarked` by making `rtsp.rs` line ~370 send `("0", "0")` in both arms, temporarily. Copy `lumen`, `lumen-unmarked`, `t490-r74.sh`, `load.py` and B134's `probe.py` to `~/lumen-r74` on the T490.
2. On the desktop, start a Test host on port 61989 with `TEST_HOST_PORT=61989` and `TEST_HOST_BIND` set to the desktop's LAN address. Run R71's `host-noise.sh` in its container.
3. Pair: `t490-r74.sh pair HOST:61989 PIN` on the T490, with `scripts/test-host/pin.sh`.
4. Run `all.sh OUT "<loads of round 1>" ...` with `HOST_ADDR`, `FAR` and `NEAR` set.
5. Analyze: `analyze.py OUT roams.csv`.

## Tried and failed

Nothing of note.

## State at the end

Files removed from the T490. Its Wi-Fi is on the near AP. The Test host container and its state were removed. The T490 was released. `rtsp.rs` was restored; no product change.

## Not verified

- Other Wi-Fi cards, other systems, other networks and Apollo.
- The audio mark alone (CS6), and marked traffic at 3 Mbps.
- Whether the mark helps picture delay on a busy Wi-Fi (the reason it is there): not measured.
- Where the packets wait and why.
- The still time of the picture as a person sees it.

## Fix task

B152 (`agent-runner plan add B`): ask for no mark (qosTrafficType 0 for video and audio) on a local network, as for a remote Host.
