# T48: opening cost of video encryption, on this desktop

## Earlier try (2026-12-14)

Blocked: the T490 laptop was offline, so the plan was to measure there.

- Built the release test binary: `cargo test --locked --release -p lumen-proto --test video_encryption --no-run`. It built in about 20 s.
- Tried to reach the laptop with `agent-runner device ssh t490 -- uname -a`. It failed with `ssh: connect to host omarchy-tp port 22: Connection timed out`.
- Checked `tailscale status`. It shows `omarchy-tp ... offline, last seen 2d ago`. The laptop is off or not on the network. This is how F24a's try failed too.
- Released the device. I did not change docs/protocol.md, because there were no T490 numbers to record yet.

## What I did (2026-12-24)

The T490 is gone, so the task was changed to measure on this desktop (AMD Ryzen 7 9800X3D, 8 cores, AES-NI).

- Ran `cargo test --release -p lumen-proto --test video_encryption -- --ignored --nocapture opening_cost`.
- Ran the release test binary twice more.

600 frames of 60 kB, 32,400 packets, 1360-byte packet size. The three runs:

```
32400 packets, 36 MB: plain 0.19 us/packet (5742 MB/s), encrypted 0.89 us/packet (1243 MB/s), opening adds 0.70 us/packet
32400 packets, 36 MB: plain 0.15 us/packet (7339 MB/s), encrypted 0.83 us/packet (1344 MB/s), opening adds 0.68 us/packet
32400 packets, 36 MB: plain 0.15 us/packet (7305 MB/s), encrypted 0.82 us/packet (1352 MB/s), opening adds 0.67 us/packet
```

These match F24a's desktop run (0.71 µs/packet). Recorded in docs/protocol.md section 5.3.

## Not verified

- The cost on a low-end CPU. The T490 is gone, and there is no other low-end machine here.
