# R68: why the first Stream sometimes never starts

Date: 2026-12-28. Branch `task/R68`. Looks into the first Stream that did not start in `scripts/network-drop-check.sh`,
before any drop. It happened 2 times in about 30 runs in T165.

Result: not reproduced. The likely cause is that the Host did not answer, but why it did not answer is not known.
No product code changed. The follow-up is B117.

![The Cannot Connect message in lumen's window when the Host did not answer](unlogged-timeout.jpg)

## What was run

- The start of the check only (up to the first Stream), in a scratch copy of the script, not committed, on this
  Linux desktop. 80 runs, and all of them started the Stream. Each attempt took about 11 to 45 s. The load average
  went up to about 32 from other work on the machine.
- A scratch router whose HTTPS port accepts the connection and never answers.

## What was seen

- lumen never logs a failed connect. It only shows the alert.
- With the silent router, lumen's log ended at "connected to 10.77.0.1:62984" (the first HTTPS serverinfo), and it had
  no timeout line even 70 s later. That is the same as T165's log.
- The window showed "Cannot Connect to lumen-test-host: the Host did not answer within 5s", with Cancel and Try Again.
- eu-stack showed the main thread idle in the window's event loop. lumen was not hung.

So the 5 s request timeout most likely did fire in T165. The request went unanswered, and lumen's connect does not
retry by itself. The code path is `hosts::connect` in `crates/lumen-app/src/hosts.rs`, then `on_connected` and
`connect_failed` in `crates/lumen-app/src/shell/host_list.rs`, which show the alert and log nothing.

## Possible reasons the Host did not answer

None of these is shown.

- The Test host's Sunshine under load. In T165 it crashed and hung, with PulseAudio errors.
- In T165's first failure the router still went through pasta, which lost new flows.

The logs of the second T165 failure were overwritten.

## Not verified

- Why the Host did not answer in either T165 run.
- Systems other than Linux.
- A real network card.

## Follow-up

B117: log the reason when a connect fails before the first picture, and make the check treat such a run as void
(exit 2), keeping its logs and a screenshot.
