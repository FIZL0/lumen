# F66: a log line when Input grab runs under Xwayland (2026-12-21)

Done: lumen logs one warning when Input grab runs under Xwayland, because there the compositor may keep its own
shortcuts. Nothing changes on a real X server. Follows T88, which found the cause.

## What was done

- `crates/lumen-app/src/grab/x11.rs`: when lumen's window is on X11, it asks the X server whether it has the XWAYLAND
  extension (XQueryExtension). Xwayland 23.1 and later have it.
- If the extension is there, the first Input grab that succeeds logs one warning per window: "Input grab under
  Xwayland: system keys (Super, Alt+Tab) may stay local, as the compositor can keep its own shortcuts; a Wayland
  window avoids this (start lumen with WAYLAND_DISPLAY set)".
- `docs/checks.md`: the T88 bullet now says XGrabKeyboard still returns success, so lumen logs no failure, and that
  since F66 it logs one line at the first grab that system keys may stay local.

## Decisions

- Warning level, because lumen's default log level is warn and the line would otherwise go unseen.
- Said once, at the first successful grab, not at every focus change. Not at startup, as it only matters once Input
  grab is used.
- "may stay local", not "stay local". A compositor that offers Xwayland the keyboard-grab protocol does give the keys,
  and lumen, as an X11 client, cannot see which case it is in.
- The line does not contain the words "system-key grab", because `scripts/desktop-check.sh` reads those in the log as
  a grab failure.
- No on-screen message. The task asked for a log line.

## Checked

- The two unit tests in `grab/x11.rs` (extension present, extension absent) pass.
- `cargo test --locked --workspace` passes.
- `scripts/desktop-check.sh` (headless sway, its own Test host) ends with exit 0. The line is in the Xwayland
  Stream's log once, and in neither the two Wayland Streams' logs nor the one on Xvfb, a real X server.

## Not verified

- Xwayland older than 23.1 has no XWAYLAND extension, so lumen stays silent there. This is from knowledge of
  Xwayland, not tried.
- A compositor that offers the keyboard-grab protocol was not tried, so the case where the keys do reach the Host
  is not seen in a run.
