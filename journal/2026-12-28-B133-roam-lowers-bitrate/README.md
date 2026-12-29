# B133: a gap in the link lowered the bitrate for good

Date: 2026-12-28. Branch `task/B133`.

Result: fixed. After a short gap in a good link, the bitrate is no longer lowered. A link that is really too slow
is still lowered.

## Question

T181: roams took a good link from 20 to 2 Mbps.

## Cause

`slow_link.rs` lowers the bitrate after 3 one-second windows with IDR requests for loss and under 10 decoded fps.
For some seconds after a gap, video arrives but the frame requests do not reach the Host (B134). That looks exactly
the same, so the bitrate was lowered on a link that was fine.

## Reproduced before the fix

Offline: a test with 4 cycles. Each cycle is a good second, a second with nothing, then 5 s with IDR requests and
no picture. On main's code it failed: "lowered 3 s after the gap" (first cycle).

On main's build, T490 streaming from the Test host, `link-run.sh old hold`: 6 holds, 15 s apart. Each hold had no
video for 0.3 s, and what the Client sent on the Control stream was dropped for 3.7 s (modelled on B134's packet
logs). Main failed in 3 of 3 runs: 20000 to 10000 to 5000 to 2500 to 2000 kbps. These are the same steps as T181.

Real roams on current main no longer show it. Four runs of `roam-run.sh`, alternating old and new build (the first
version of the fix), 12 roams each: 0 lowerings in all four. B134, which landed after T181, shortened the holds. So those runs prove nothing about
this fix. That is why `link-run.sh` exists.

## The fix

New file `crates/lumen-proto/src/ack_watch.rs`. The Client pings the Host every 100 ms on a reliable channel, and
the Host acknowledges each ping. No acknowledgement for 1 s or more counts as a gap.

rusty_enet does not say when an acknowledgement came, so `AckSocket` looks at incoming datagrams itself.
`LinkStats.last_gap` and `StreamStats.link_gap` carry the gap to `SlowLink`. After a gap, `SlowLink` waits 8
windows (`SLOW_WINDOWS_AFTER_GAP`) instead of 3.

The wait does not start again with each gap. A link that is too slow as well is still lowered. Without a gap,
nothing changed.

Limit: if the picture stands still for 8 s after a gap, the bitrate is still halved for the rest of the Stream. The
longest hold B134 measured was 5.2 s.

## After the fix

Same hold run: 0 lowerings, one Stream throughout, 2 of 2 runs.

Slow link (netem 10 Mbps, scrolling desktop): old and new builds both lowered 20000 to 10000 once, after about the
same wait, 2 of 2 runs each. The log says "starting the Stream again at a lower bitrate". Output is in
`link-runs.txt`.

Offline tests:

- `crates/lumen-app/tests/slow_link.rs`: gaps, slow after a gap, slow link unchanged.
- `crates/lumen-proto/tests/ack_gap.rs`: a relay drops only what lumen sends while the Host keeps talking.
- Unit tests in `ack_watch.rs`.

## Tried and failed

- The first version measured the Host's silence (bytes received). Its unit tests passed. But `link-run.sh new hold`
  still fell to 2000 kbps, because the Host's own packets still arrive during a one-way hold.
- The first slow runs showed nothing in either build. The desktop hardly changed, and the Stream was far under
  10 Mbps. A scrolling xterm fixed that.

## Why B72's check missed it

B72's check tested a link that is slow all the time, and a clean link. It never tested a gap in a good link. Its
journal lists "a link that gets fast again: the bitrate does not rise again within that Stream" as not verified.

## Decided

The bitrate still does not rise again within a Stream once a link really was too slow. Raising it means starting
the Stream again. On a slow link that would freeze the picture again each time.

## Scripts

- `roam-run.sh`: real roams.
- `link-run.sh`: the modelled hold, with `old` or `new` build and `hold` or slow link mode.

Both use `t490.sh` from `journal/2026-12-28-T181-t490-wifi-drop/`.

## State at the end

The copied files were removed from the T490. Its Wi-Fi is connected. The Test host container was removed.

## Not verified

- The final fix during a real roam. The new build in the roam runs above was the first version (see Tried and failed),
  and no roam there held packets long enough to lower the bitrate, with the old build either. The hold was simulated
  instead.
- Other Wi-Fi cards, phones and systems. Apollo.
- The Slow link notice's look. Its code did not change; only the log line was read.
