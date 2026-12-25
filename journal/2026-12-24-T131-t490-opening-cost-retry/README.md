# T131: Next try at T48's opening-cost check on the T490

## What I did

On 2026-12-24 I tried `agent-runner device ssh t490 -- uname -a` again. It failed with "ssh: connect to host omarchy-tp port 22: Connection timed out". `tailscale status` shows omarchy-tp offline, last seen 6 days ago. So there are still no numbers from the T490.

T127 (Measure the opening cost of video encryption on the ThinkPad T490) is still open and waits for the t490 tool. It runs the measurement once the T490 is back online. T131 ends as not possible, like T130. docs/protocol.md is unchanged. No new follow-up is filed, so the retries do not pile up: T127 already covers it.

## Not verified

- The opening_cost run on the T490, because the T490 is offline (ssh timed out, Tailscale last seen 6 days ago). T127 runs it once the T490 is online. A person needs to switch the ThinkPad on and connect it to Tailscale.
