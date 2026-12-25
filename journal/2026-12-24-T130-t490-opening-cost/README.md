# T130: Run T48's opening-cost check on the T490

## What I did

On 2026-12-24 I tried `agent-runner device ssh t490 -- uname -a`. It failed with "ssh: connect to host omarchy-tp port 22: Connection timed out". That is the same failure T125 saw when it triaged the by-hand list. So there are no numbers from the T490.

This is the same measurement as T127 (Measure the opening cost of video encryption on the ThinkPad T490). T127 is open and waits for the t490 tool. To avoid two tasks doing the same run, T130 ends as not possible and leaves the measurement to T127. docs/protocol.md is unchanged.

## Not verified

- The opening_cost run on the T490. The T490 does not answer ssh (connection timed out). T127 runs it once the T490 is online.
