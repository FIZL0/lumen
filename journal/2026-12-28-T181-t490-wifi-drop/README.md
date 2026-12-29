# T181: Wi-Fi off and on on a real laptop during a Stream

Date: 2026-12-28. Branch `task/T181`. T165 checked a network drop with a virtual cable. This check turns the
real Wi-Fi of the ThinkPad T490 off and on during a Stream. A second part moves the T490 between access points
of its own network (a roam).

Result: drops passed, 4 of 4. Each drop lasted 2 s or 8 s, and each was run twice. All four were reconnects.
The last one (round 2, 8 s) began with a picture that already stood still after a roam, so it shows less.
Found on the way: a roam leaves the picture still for seconds and lowers the bitrate for good. Filed as B133
(the bitrate stays low) and B134 (the IDR requests come late). No product code changed.

## Setup

- lumen 0.5.2 release build from this branch, built on the desktop and copied to the T490.
- Test host (H.264, software encoder) on the desktop, in its own container with base port 61989.
  TEST_HOST_BIND is the desktop's LAN address.
- The T490 was on Wi-Fi only (NetworkManager, Intel card, wlp0s20f3, no cable), on the same LAN.
  ssh to it went over that Wi-Fi. The network has more than one access point.
- lumen paired from the T490 and ran `lumen connect` in a headless sway there. The laptop's own
  session was locked with the screen off. lumen ran as a systemd user service.
- The drop ran as another detached service: `nmcli radio wifi off`, a sleep, then `nmcli radio wifi on`.
  An exit trap and a root systemd timer at 90 s were the second and third ways back.
- Screenshots about every 0.7 s, with some gaps up to about 2 s.
- The Stream was 1920x1080 H.264 4:4:4, decoded in software, since the T490's VA-API cannot decode that.
  So this is not a check of the hardware decoder.

## Scripts

- `t490.sh`: run on the laptop. `pair` makes a Client identity, `serve` runs lumen in a headless sway
  until stopped, `drop` turns Wi-Fi off for a set time and on again, with screenshots, and `roam` moves the
  T490 to each access point of the same network in turn (`wpa_cli roam`), 15 s apart, with screenshots.
- `host-clock.sh`: run in the Test host's container. It shows a big clock and a new desktop colour each
  second, so a screenshot shows when its picture was made.

## Pictures

Each picture is a contact sheet of some of the screenshots taken on the T490. The label under each shot is the T490's
time. The clock in the picture is the Test host's, in UTC, which is 5 hours ahead of the T490's time.

![Round 1, 2 s drop: contact sheet of screenshots taken on the T490](drop-2s.jpg)

![Round 1, 8 s drop: contact sheet of screenshots taken on the T490](drop-8s.jpg)

![Round 2, 2 s drop: contact sheet of screenshots taken on the T490](drop-2s-round-2.jpg)

![Roam at 20:32:28.8 (round 2, before its 8 s drop): the picture stands still from 20:32:28.9 to 20:32:48.7, while the clock in the picture stays at 01:32:28.5](still-after-roam.jpg)

## Results

Times are the T490's clock.

| Round | Drop | Wi-Fi off    | Wi-Fi on     | Address back | Stream started again |
|-------|------|--------------|--------------|--------------|----------------------|
| 1     | 2 s  | 20:29:50.555 | 20:29:52.671 | 20:29:56.641 | 20:29:56.884         |
| 1     | 8 s  | 20:30:36.268 | 20:30:44.372 | 20:30:48.331 | 20:30:48.444         |
| 2     | 2 s  | 20:31:50.584 | 20:31:52.832 | 20:31:56.804 | 20:31:57.236         |
| 2     | 8 s  | 20:32:36.381 | 20:32:44.497 | 20:32:48.562 | 20:32:48.713         |

Wi-Fi takes about 4 s to rejoin after it is turned on. The address came back 3.96 to 4.07 s after
"on" in each drop. A 2 s switch-off is therefore an outage of about 6 s, which is past lumen's 4 s of
silence. So all four were reconnects. The log shows "the Host stopped answering ... silent_seconds=4.0",
then "starting the Stream again", then /resume, then "the Stream started" 0.1 to 0.4 s after the address
was back.

The kernel refused the sends with "Network is unreachable (os error 101)", as in T165. While the link was
down, the picture froze and the Reconnect notice showed. Afterwards the clock and the colour kept changing.
The Reconnect notice stays for some seconds after the picture is back. That is meant: `NOTICE_FOR` in
crates/lumen-app/src/stats.rs is 6 s.

lumen's log (UTC), cut to the lines about each drop:

```
01:29:54.524 WARN the Host stopped answering (...): the Stream is lost silent_seconds=4.0
01:29:56.883 INFO the Stream started
01:30:40.287 WARN the Host stopped answering (...): the Stream is lost silent_seconds=4.0
01:30:48.443 INFO the Stream started
01:31:54.643 WARN the Host stopped answering (...)
01:31:57.236 INFO the Stream started
01:32:40.335 WARN the Host stopped answering (...)
01:32:48.713 INFO the Stream started
```

The last line of each drop's own log, 40 s after Wi-Fi was turned on (T490's clock):

```
20:30:33.034 end: radio enabled, wlp0s20f3:connected
20:31:24.672 end: radio enabled, wlp0s20f3:connected
20:32:33.187 end: radio enabled, wlp0s20f3:connected
20:33:24.800 end: radio enabled, wlp0s20f3:connected
```

## Roam at 20:32:28.8 (round 2)

At 20:32:28.8 the link's operstate read "down" for one 0.1 s sample, with no command from the script and the
address kept. The T490's system log explains it: wpa_supplicant moved the T490 by itself to another access
point of the same network. The move took 0.2 s from start to finished, and the address stayed the same.

From about 20:32:28.9 (the T490's clock) the picture stood still, with no Reconnect notice, for about 8 s.
The round 2 8 s drop began at 20:32:36.4 and the picture stayed still through it. Only that drop's reconnect
(Stream started again at 20:32:48.7) brought it back. So the 8 s drop started from a still picture.

The lumen.log of that run was deleted in cleanup before this was seen. So why the picture stood still for 8 s
without a slow-link restart is not known.

## Roam runs

To see whether roams do this on their own, `t490.sh` got a `roam` case, and the same Stream ran again.

- First run: 4 roams, 2 of them really moved the T490. The detector (3 or more equal screenshots of the
  clock in a row) found no still picture.
- Second run: 24 roams, 15 s apart, alternating between a farther access point and the near one. All 12
  roams to the farther one left the picture still, for about 1.3 to 5.4 s by screenshots. None of the 12
  roams back to the near one did. In 9 of the 12 to the farther one the T490 was back on the near access point 15 s later,
  by itself.

What lumen did: 4 times it logged "the picture stands still: the link loses every IDR frame; starting the
Stream again at a lower bitrate", within about 2.5 minutes. The steps were 20000 to 10000, 10000 to 5000,
5000 to 2500 and 2500 to 2000 kbps. The bitrate never goes up again while the Stream lasts. In
crates/lumen-app/src/slow_link.rs most_kbps only falls. So a few roams leave a good link at 2 Mbps (B133).
Once, lumen also lost the Control stream (4 s of silence) and reconnected.

## Host side: late IDR requests

The Host got the IDR requests late and in bursts. Times are as logged in the roam runs.

- Roam at 20:40:10: no bytes either way for about 2 s. Video bytes were arriving again by 20:40:12.65, but the
  first IDR requests came at 20:40:14.141, four in the same millisecond.
- Roam at 20:38:39.7: video arriving by 20:38:40.9, the first IDR requests at 20:38:41.52, three at once.

Suspected, not proven: ENet's resend timer on the Control stream backs off during the gap and holds the
requests. They are reliable and ordered, so they wait behind the lost packets. The T490's sent bytes were also
very low in part of those gaps, so its Wi-Fi driver may hold packets too. Filed as B134.

## Tried and failed

- Cleaning up the T490 before every picture sheet had been looked at cost lumen's log of round 2. That log
  might have shown why the picture stood still for 8 s. Keep the T490's files until every sheet is read.

## State at the end

After the roam runs everything was removed from the T490 again: the copied files, the services and the test
Client identity. The Test host container was removed too. Wi-Fi on the T490 is on and connected.

## Not verified

- The same Stream going on through a real Wi-Fi outage under 4 s. This card's rejoin alone takes about
  4 s, so a radio off and on cannot be that short. T165 covers that case with the virtual cable.
- Why the round 2 still picture lasted 8 s without a restart.
- Whether the late IDR requests come from ENet's resend backoff or from the Wi-Fi driver.
- Hardware decoding across a drop.
- Sound. Audio was off in lumen.
- Another network.
- Roaming with other Wi-Fi cards and other systems.
- Drops with other Wi-Fi cards and other systems.
