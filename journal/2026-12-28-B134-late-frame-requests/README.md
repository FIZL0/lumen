# B134: frame requests after a gap in the link

Date: 2026-12-28. Branch `task/B134`.

Result: partial. lumen's half of the delay, in ENet, is fixed: after a gap, frame requests go out promptly on a fresh
channel. The Wi-Fi half is not fixed. On a real roam the Wi-Fi holds packets lumen has already sent, and nothing
tried here in lumen can stop that, so a roam like the T490's can still leave the picture still for some seconds.

## Question

Task B134: after a short gap in the link (a Wi-Fi roam) the picture stands still for 1 to 5 s, although video
arrives again. The IDR requests reach the Host late and in bursts. Does ENet's resend backoff or the Wi-Fi driver
hold them?

## Answer

Both. On the T490 mostly the Wi-Fi. lumen's half (ENet) is fixed. The Wi-Fi half cannot be fixed in lumen by
anything tried here, so a roam like the T490's can still leave the picture still for some seconds.

## Offline test, before and after

New test: `crates/lumen-proto/tests/control_gap.rs`. A relay on loopback drops everything both ways for 1.0, 1.25 and
1.5 s. There is no Wi-Fi here, so ENet alone does it.

Before the fix, on main's `control.rs`, the test failed in 5 of 5 runs. The first request was at the Host up to 2.0 s
after the link was back, against a limit of 200 ms, for example (first request after each gap, then a new one):

```
late (first after the gap, next one): [(529.632535ms, 0ns), (279.790803ms, 0ns), (1.999585031s, 0ns)]
```

(The 0 ns are requests that came in the same burst; the test no longer counts those.) Two things in ENet cause it:

- Its resend wait doubles after each resend. After a gap it can stay silent about as long as the gap lasted.
- The Host's ENet delivers one channel's reliable packets in order. Later requests wait behind the lost one, and
  then all come at once (the burst).

After the fix, the same test passes, also with twice as many busy loops as the machine has cores (5 of 5 runs).
The spec review found the first version of the test too weak: it did not show that a new request gets through, and
closing one stream held up the timing of the others. The test above is the stronger one.

## The fix

New file `crates/lumen-proto/src/link_gap.rs`, used by `control.rs`.

- A Host silent for 300 ms or more has had a gap. The Host answers a ping every 100 ms.
- At its first answer after the gap, frame requests move to a fresh channel. The channels are 0x01, then 0x06 to
  0x0C in turn. The Host takes any message on any channel (`docs/protocol.md` 6.1).
- A request that may have been lost in the gap is sent again on that channel, once. Should that copy be lost too,
  lumen asks anew every 500 ms while no frame is whole (`IDR_ASK_AGAIN` in `video.rs`).
- A stretch where lumen itself did not run also counts as a gap. That costs at most one extra IDR frame.

## Real roams on the T490

Scripts in this folder:

- `roam-run.sh` runs one Stream with 12 roams, 15 s apart.
- `sniff.py` logs packets on the T490's Wi-Fi interface and at the Test host at the same time.
- `compare.py` matches the same datagram on both ends.

The run reuses `t490.sh` and `host-clock.sh` from `journal/2026-12-28-T181-t490-wifi-drop/`.

Outputs: `roams-before.txt` (main's code) and `roams-after.txt` (the fix).

Before the fix, requests that left the T490 0.2 to 2.1 s after video was back reached the Host up to 4.5 s later
(gap 6: trip 4.485 s), and none were lost. ENet sent copies in between, and the first copy still got there first.
So there the packets were held after lumen had sent them.

After the fix, the same holds are still there (gap 7: trips up to 3.47 s).

After the fix, gap 5 is a real case of ENet's half. 39 datagrams were lost. ENet sent the requests lost in it again
only at +3.476, +4.905 and +5.253 s. The fix's request on the fresh channel left at +3.206 s, as the link came back,
and was at the Host 1 ms later.

The two files were logged differently. `roams-before.txt` used the script's own clock. For `roams-after.txt`,
`sniff.py` used the kernel's timestamps. On a busy T490 the before times can be a little off. The two runs are
different roams, so they are not a paired comparison.

## Where the held packets wait

Not known exactly. It could be the Wi-Fi driver, the card, or the air to a far access point. The interface has no
queue of its own (`noqueue`).

## Tried, did not help

Priority marks. `probe.py` sent packets with no mark, CS5 and CS6 side by side, every 20 ms for 368 s, during 24
roams with a Stream. When the unmarked packets took over 0.2 s (1607 packets), CS5 took 0.854 s in the middle, and
1539 of the 1607 were also over 0.2 s. CS6 took 0.902 s, and 1537 were over 0.2 s. So no mark was added to lumen.

The same probes with no Stream running were slowest at 1.1 s, with 59 unmarked packets over 1 s. With the Stream,
the slowest was 5.2 s, and 827 were over 1 s. So the Stream's own load makes the hold longer. These were different
roams, so this is a hint, not proof.

## Why B18's check missed this

B18's check (`BUSY_TARGET=all scripts/audio-check.sh`) starves lumen of CPU until the Host drops it. It asks only
that lumen ends or reports the lost Stream. The link never has a gap there, and nothing measures when a frame
request reaches the Host.

## Follow-ups

B141 covers key presses and clicks, which still wait for ENet's resend. R71 covers whether a lower bitrate shortens the Wi-Fi hold.

## State at the end

The copied files were removed from the T490. Its Wi-Fi is connected. The Test host container and the probe
containers were removed.

## Not verified

- Other Wi-Fi cards, other systems and Apollo.
- How much shorter the still picture is for a person. The still time was not measured before and after.
- Where exactly the held packets wait.
- Keys and clicks lost in a gap. They still wait for ENet's resend. Not measured; same mechanism; filed.
