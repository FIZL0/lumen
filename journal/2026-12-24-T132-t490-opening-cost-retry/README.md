# T132: Third try at T48's opening-cost check on the T490

## What I did

On 2026-12-24 I tried `agent-runner device ssh t490 -- uname -a` again. It failed with "ssh: connect to host omarchy-tp port 22: Connection timed out" (exit 255). `tailscale status` shows omarchy-tp offline, last seen 6 days ago. So on 2026-12-24 there were still no numbers from the T490.

Ending this as not possible a third time would only spawn another retry, as T131 and then T132 did. So T132 was parked to wait for T127 (Measure the opening cost of video encryption on the ThinkPad T490) to land (`--after T127`). It reopens only once T127 has run on the T490, and no further retry is filed. docs/protocol.md is unchanged.

## 2026-12-28

T127 (Measure the opening cost of video encryption on the ThinkPad T490) landed, so this task reopened. I read T127's journal (journal/2026-12-28-T127-t490-opening-cost/README.md) and docs/protocol.md section 5.3. The three runs are recorded in both, and they agree: opening adds 0.80, 0.79 and 0.79 µs per packet. I did not run the measurement again, since it would repeat T127. I corrected the stale line in docs/checks.md.

## Not verified

- None for this check: T127 ran it on the T490. What T127 itself left unmeasured (sustained load, on battery, laptop hot) is in its journal, journal/2026-12-28-T127-t490-opening-cost/README.md.
