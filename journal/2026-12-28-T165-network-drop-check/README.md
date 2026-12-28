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

The final script ran 6 times in a row, 12 checks each. All passed.

- Down 2 s: the same Stream went on, with no reconnect.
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

The first router version opened its Host sockets inside lumen's namespace, through pasta. Of about 7 runs without
the code change, 2 went wrong with no drop involved: once the first HTTPS serverinfo got no answer and the Stream
never started (cause not traced further), and once the video ping never reached the Host ("Initial Ping Timeout").
A probe lost 1 of 1500 new UDP flows through router and pasta. Pasta alone lost 0 of 600. With the router's sockets
opened in the desktop's own network, 0 of 4500 were lost. So the router no longer uses pasta. Whether pasta or the
combination was at fault was not traced.

## Found, not fixed

- Seen once: the Test host's Sunshine crashed (exit 139, a PulseAudio assertion `find_next_time_event` in
  mainloop.c), 2 s after a Stream started and before any drop. The script now detects a crashed Test host and says
  the run is void.
- lumen asks for a Host that does not answer again for 30 s (BACK_WITHIN) after the 4 s silence. Read in the code,
  an outage longer than about 34 s was not run.

## Not verified

- A real network card and driver (Wi-Fi off on a laptop).
- Windows, macOS, iOS and Android in this check. T106 passed Wi-Fi off and on on the iPhone over Tailscale, before
  B104.
- An outage longer than about 34 s.
- `NetworkDown`, `HostUnreachable` and `AddrNotAvailable` from a real kernel. Only `NetworkUnreachable` came.
