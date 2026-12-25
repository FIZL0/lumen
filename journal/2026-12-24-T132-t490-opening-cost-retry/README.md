# T132: Third try at T48's opening-cost check on the T490

## What I did

On 2026-12-24 I tried `agent-runner device ssh t490 -- uname -a` again. It failed with "ssh: connect to host omarchy-tp port 22: Connection timed out" (exit 255). `tailscale status` shows omarchy-tp offline, last seen 6 days ago. So there are still no numbers from the T490.

Ending this as not possible a third time would only spawn another retry, as T131 and then T132 did. So T132 is parked to wait for T127 (Measure the opening cost of video encryption on the ThinkPad T490) to land (`--after T127`). It reopens only once T127 has run on the T490, and no further retry is filed. docs/protocol.md is unchanged.

## Not verified

- The opening_cost run on the T490, because the T490 is offline (ssh timed out, Tailscale last seen 6 days ago). T127 holds the measurement and runs it once the T490 is online. A person needs to switch the ThinkPad on and connect it to Tailscale.
