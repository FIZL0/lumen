# T127: opening cost of video encryption, on the T490

## What I did (2026-12-28)

Measured on the ThinkPad T490 (Intel Core i7-8565U, 1.80 GHz base, AES-NI), on mains power, `performance` governor, idle (load average 0.08).

- Built the release test binary on the desktop: `cargo test --locked --release -p lumen-proto --test video_encryption --no-run`. It built in about 40 s.
- Copied it to the laptop with `agent-runner device copy`.
- Ran `opening_cost` three times back to back with `--ignored --nocapture`. All three passed, about 0.4 s each.
- Removed the copied binary from the T490 and released the device. Nothing failed along the way.

Same workload as the desktop run (2026-12-24): 600 frames of 60 kB, 32,400 packets, 1360-byte packet size. The three runs:

```
32400 packets, 36 MB: plain 0.26 us/packet (4263 MB/s), encrypted 1.06 us/packet (1044 MB/s), opening adds 0.80 us/packet
32400 packets, 36 MB: plain 0.26 us/packet (4259 MB/s), encrypted 1.05 us/packet (1057 MB/s), opening adds 0.79 us/packet
32400 packets, 36 MB: plain 0.27 us/packet (4172 MB/s), encrypted 1.05 us/packet (1055 MB/s), opening adds 0.79 us/packet
```

At a 100 Mbps Stream (about 9,200 packets/s) this is about 7.4 ms of CPU per second, under 1% of one core (0.74%). That is about 13-19% more than the desktop (0.67-0.70 µs). Recorded in docs/protocol.md section 5.3.

## Not verified

- The cost under sustained load. Each run lasts only about 0.4 s, so the CPU may have been at boost clock (not measured). The task asked only for the short test.
- The cost when the laptop is hot, or on battery.
