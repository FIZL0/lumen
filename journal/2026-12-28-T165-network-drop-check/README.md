# T165: a network drop during a Stream: lumen goes on or reconnects

Date: 2026-12-28. Branch `task/T165`. Runs the check that B104 skipped: "A real network drop during a Stream: lumen
goes on or reconnects".

Result: passed on Linux. No product code changed.

![The Reconnect notice in lumen's window during a drop](reconnect-notice.jpg)

## How it was run

The T490 laptop did not answer (ssh timed out), so the drop was made on this desktop with the new script
`scripts/network-drop-check.sh`. lumen's window runs in a network namespace and reaches the Test host only over a
virtual Ethernet cable to a router (`scripts/network-drop-check/router.py`). During the Stream, lumen's end of the
cable is taken down, as the OS does when Wi-Fi goes. The kernel itself refused the sends: "Network is unreachable
(os error 101)" on the Control stream and on the video and audio sockets.

## Results

The final script ran 8 times in a row, 12 checks each. All passed. Earlier runs that went wrong are under "Tried and
failed".

- Down 2 s: the same Stream went on, with no reconnect in the 6 s after either.
- Down 8 s, with the address removed too: the Reconnect notice showed about 4 s in, and the Stream came back by
  itself after the link returned.
- Down 6 s, back with another address (10.77.0.2 to 10.77.0.3): the same, the Stream came back.

After each drop the Host's desktop got a new colour, and it showed in lumen's window.

## Control run

With `is_link_error` put back to its pre-B104 form for one run (reverted, not committed), the log said "control
stream socket failed error=Network is unreachable" at once in each drop. The 2 s drop then needed a reconnect
instead of going on. lumen still came back in all three cases, because the host_stop path (it waits for a stopped
Host) picks up such an end. So on Linux today, B104's gain is that a short drop no longer interrupts the Stream.

## Tried and failed

- The first router version opened its Host sockets through pasta. In one run the video ping never reached the Host
  ("Initial Ping Timeout"), and a probe lost 1 of 1500 new UDP flows through router and pasta. Pasta alone lost 0 of
  600; with the router's sockets opened in the desktop's own network, 0 of 4500. So the router no longer uses pasta.
  Whether pasta or the combination was at fault was not traced.
- The first timing used whole seconds, so the "2 s" drop could last 1 s, and the check that the same Stream went on
  came too early. The spec review found both. Now the drop lasts its full time (refused sends over 1.9 s in the log),
  and the check waits 6 s more, past the 4 s silence limit.

## Found, not fixed

- The Test host itself fails now and then, on this desktop under load (load average about 18). Its Sunshine crashed
  once (exit 139, a PulseAudio assertion `find_next_time_event`) before any drop. In another run it hung after a drop:
  "Hang detected! Session failed to terminate in 10 seconds", then "Couldn't set default-sink: Timeout", so `/resume`
  got no answer in lumen's 20 s and the Stream did not come back. The script now calls such a run void (exit status
  2). The crash path was tried by killing the Test host during a run; the hang path was not seen again.
- Twice (once with the pasta router, once without) the first Stream never started, before any drop. In the first, the
  first HTTPS serverinfo got no answer in the log. The logs of the second were overwritten, and it did not come again
  in the last 9 full runs, so the cause is not known: the Test host's hang or lumen.
- lumen asks for a Host that does not answer again for 30 s (BACK_WITHIN) after the 4 s silence. Read in the code,
  an outage longer than about 34 s was not run.

## Not verified

- A real network card and driver (Wi-Fi off on a laptop).
- Windows, macOS, iOS and Android in this check. T106 passed Wi-Fi off and on on the iPhone over Tailscale, before
  B104.
- Why the first Stream did not start in two runs (see above).
- An outage longer than about 34 s.
- `NetworkDown`, `HostUnreachable` and `AddrNotAvailable` from a real kernel. Only `NetworkUnreachable` came.
