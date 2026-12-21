# B45: the Host list finds a lost Host again by itself

## What was reported

Findings H3 and A7 in docs/research/app-use-verdicts.md. A Stream is lost because the Host froze or restarted. Once the
Host is back, its row still says "Offline · can be woken" until Look again is pressed, and a click sends Wake.

"Still broken after B26" in the task line: B26 was a link change (Stream reconnect), another cause. Its check
(tests/link_change.rs) never looks at the Host list, so it could not see this. B45 does not follow up on B26.

## Why it happens

When a Stream ends, end_stream (shell/stream.rs) looks for Hosts once, while the Host is still off. Only iOS made more
looks: 6, 5 s apart, after launch, and only while no Host is found on the LAN. So nothing looked again on desktop.

## Reproduced before the fix

On main (2c3ccfd), in the real app window (scripts/app-user.sh, headless sway, Sunshine Test host). During a Stream the
Test host was killed (docker kill), left down for 60 s, and started again. 15 s after it answered serverinfo, the row
still said "Offline · can be woken" with a Wake button. The check FAILED on main. Picture: before-main.png.

## Fix

- shell/look_again.rs remembers each Host whose Stream ended with an error. The Host list looks for that Host every 5 s
  (iOS's LOOK_AGAIN_AFTER) until the Host answers.
- The message after Wake no longer says to tap Look again while lumen looks for that Host itself (part of A7).
- No cfg: it runs on every platform. session.rs needed no change.

## Choices

- The number of looks is not limited to iOS's 6. A computer can take minutes to start, and the person must never have
  to press Look again.
- Looks stop when the Host answers or is forgotten.
- They pause during Pairing or a Stream, and go on after.
- Pressing Look again meanwhile does not start a second series.
- A Stream the person ended starts no looks.
- Each look shows the normal searching state (spinner on the offline row, Look again dimmed), as on iOS.

## Offline check

crates/lumen-app/tests/host_look_again.rs: a mock Host on 127.0.0.1 that stops and starts again, with real looks and
no mDNS or Tailscale. With the remembering line taken out (main's behaviour) it FAILED: "lumen stopped looking for the
lost Host, left: Stop, right: Later". With the fix, the 2 tests pass. There are also 4 new unit tests in
look_again.rs. The test drives the look rules, not the window's event loop; the live check covers that.

## Live check after the fix

Same real app window and Test host, fixed release build. The Test host was killed during a Stream, left down 45 s
and started again, with no press of Look again. While it was down the row said "Offline · can be woken". 10 s after it
answered serverinfo the row was online with no Wake button (after.png), and a click on it opened the Stream.
`cargo test --locked --workspace` passed.

A second run pressed Wake while the lost Host was off: the message said "It shows as on here once it has started."

## Not verified

- A real computer that reboots or freezes (only a killed and restarted Test host).
- macOS, Windows, iOS and Android (same code, not run there).
