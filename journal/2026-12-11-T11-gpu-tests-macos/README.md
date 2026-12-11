# T11 GPU tests on macOS (Metal)

What happened:
- 2026-12-11: `ssh -o ConnectTimeout=10 mba` failed: "ssh: connect to host mbas-macbook-air port 22: Connection timed out".
- `tailscale status` shows mbas-macbook-air (100.119.59.59, macOS) as "offline, last seen 35m ago". The laptop is probably asleep or off the network.
- No code changed.

The command to run on the Mac once it is online (from the T7 journal):
`LUMEN_REQUIRE_GPU=1 cargo test --locked -p lumen-render --test convert -- --test-threads=1`

Outcome: blocked until a person wakes the MacBook Air and keeps it on Tailscale.

**Not verified**
- The Metal run itself: the MacBook Air was offline on Tailscale, so nothing ran on macOS.
