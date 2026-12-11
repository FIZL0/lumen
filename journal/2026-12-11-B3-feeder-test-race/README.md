# B3 feeder test race

Task B3: the lumen-audio test `feeder_decodes_pushed_packets_into_the_ring_in_order` (`crates/lumen-audio/tests/ring.rs`) failed under load, passed when run alone, and broke the workspace gate.

## Cause

A pusher thread pushed the 400 Opus packets with 300 µs sleeps while the feeder thread was already running. The test drained the ring with 1 ms sleeps. Under load the pusher fell behind, the jitter buffer (target depth 2) ran dry, the stream concealed and went silent, and the tone-period check saw a gap: period 106 or 113 samples instead of about 109.

## Reproduced

On the main branch's code, I ran 48 copies of the test binary at once on the 16-core desktop. 11 of 48 failed with "period 106: gap or reorder in the tone" (`ring.rs:153`).

## Fix

Test only, no product change:

- Push every packet into the AudioStream before starting the Feeder. `max_depth` is 1000, which is more than the 400 packets, so the jitter buffer cannot run dry mid-tone whatever the scheduling.
- Drain the ring on the test thread without pacing; it sleeps 1 ms only when the ring is empty (a spin-yield there kept a core busy during the gate, as the spec review noted).

The feeder still decodes on its own thread while the test drains concurrently. The order and continuity check (zero-crossing period) is unchanged, so a real loss or reorder between feeder and ring still fails the test.

## After

Same 48-parallel load, 3 rounds: 144 of 144 passed.

## Gate under load

`cargo test --locked --workspace` ran while a second `cargo build --locked --workspace --tests` (separate target dir, 57 s) ran beside it: every test result ok, 0 failed.

## What was tried that failed

Nothing.

## Not verified

Nothing beyond the above. The race was only reproduced on this desktop (16 cores). The slow T490 was not needed and was not used.
