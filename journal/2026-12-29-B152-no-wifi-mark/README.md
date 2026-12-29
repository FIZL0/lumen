# B152: no Wi-Fi priority mark for a Host on a local network

Date: 2026-12-29. Branch `task/B152`. Result: fixed.

Found in R74. After a Wi-Fi roam, the packets the Client sends were held about 5 s during a Stream. lumen asked a Host on a local network to mark video and audio for Wi-Fi priority. Now lumen asks for no mark (`qosTrafficType` 0 for video and audio) for every Host, as it already did for a remote one.

## Change

- `announce_attributes` in `crates/lumen-proto/src/rtsp.rs`: no mark for a local Host.
- Unit test `no_wifi_priority_mark_is_asked_for`: reads the SDP text with remote false and true.
- `docs/protocol.md`, the row on `qosTrafficType`: says what lumen sends now. This file was not in the task's list; the row described the old value.

## Reproduced (before the fix)

The check FAILED on main's code before the fix:

- Unit test on main's `rtsp.rs`: FAILED, left `a=x-nv-vqos[0].qosTrafficType:5`, right `...:0`, remote: false.
- Live, on the T490: median hold 5.00 s with main's code.

## After the fix

- The unit test passes. All lumen-proto tests pass.
- Same live check: 1.21 s.

## Live measure

R74's scripts are unchanged (`run.sh`, `all.sh`, `analyze.py`, `t490-r74.sh`). Loads: "stream" is a release build of main's code (before); "unmarked" is a release build with this fix (after). They were copied to the T490 as `lumen` and `lumen-unmarked`.

Setup: Test host container on the desktop, 1920x1080 H.264, 20 Mbps asked, R71's `host-noise.sh` on screen. T490 with hardware decode. 4 rounds of both builds, order alternated, 4 roam pairs each: 16 far roams and 16 roams back per build.

| far roams | hold, median | 90th pct | worst | over 2 s | lost packets, median | received, median |
|---|---|---|---|---|---|---|
| before | 5.00 s | 7.01 s | 7.80 s | 15 of 16 | 87 | 11.7 Mbps |
| after | 1.21 s | 3.97 s | 17.09 s | 3 of 16 | 2 | 16.5 Mbps |

| roams back | hold, median | 90th pct | worst | over 2 s | lost packets, median | received, median |
|---|---|---|---|---|---|---|
| before | 1.86 s | 3.86 s | 4.89 s | 8 of 16 | 2 | 16.6 Mbps |
| after | 1.06 s | 1.32 s | 2.53 s | 1 of 16 | 1 | 16.8 Mbps |

- lumen logged "the Stream is lost" (Host silent for 4 s) 10 times over the 32 roams before, 1 time after.
- After, one far roam is 17 s: a long dropout, the T490 received almost nothing (0.1 Mbps). R74 also saw this with several loads, including none. Cause unknown; not from this change as far as known.
- Counted as in R74: a far roam where the T490 was between access points 2 s after the command ("moved" is empty in `roams.csv`) counts as having left. None was left out here. Without those, the medians are 5.01 s before (13 roams) and 1.19 s after (14 roams).
- The roams back count every command, also those where the T490 was on the same access point before and after (5 before, 3 after): it had gone back by itself, or did not leave. Only the roams back that changed access point: median about 2.2 s before and 1.0 s after.

## Marks on the wire

Captured with R74's `tos.py`, 20 s each:

- Before: video 0xa0, audio 0xc0.
- After: video and audio both 0x00.
- Control packets from the Host are 0xb9 in both. This setting does not change them.

## Caveats

- Whether the mark lowered picture delay on a busy Wi-Fi is the trade-off; not measured.
- The roams are not independent trials, and the radio changes over the hour.

## Files

- `roams.csv`: one line per roam. Raw logs not kept.

## State at the end

Files removed from the T490. T490 on its near access point and released. Test host container and its state removed.

## Tried and failed

Nothing.

## Not verified

- Whether the mark lowered picture delay on a busy Wi-Fi: the task left it as a known trade-off, and no busy Wi-Fi was set up here.
- Apollo; other Wi-Fi cards, phones, systems and networks.
- Why marked packets are held.
- The still time of the picture as a person sees it.
