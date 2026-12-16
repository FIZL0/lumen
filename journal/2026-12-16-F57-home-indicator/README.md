# F57: hide the iPhone home indicator during a Stream

## What I did
- New `crates/lumen-app/src/shell/home_indicator.rs`: `hidden_on(&Screen)` (true only for the Stream, via a
  field-free `Shown` kind so the mapping is testable without building a Stream), and `HomeIndicator::follow`,
  which tells iOS only when the wanted state changes.
- On iOS `follow` calls winit's `WindowExtIOS::set_prefers_home_indicator_hidden(hidden)` and
  `set_preferred_screen_edges_deferring_system_gestures(BOTTOM | NONE)`; on every other platform it is a no-op.
- `shell/mod.rs`: `Window_` keeps a `HomeIndicator`; `draw()` calls `follow` each frame (every screen change asks
  for a redraw, so this catches begin/restart/end of a Stream without touching each `self.screen =` site).

## Decisions
- Deferred the bottom edge too (the brief's "optional" part). The Edge menu opens from the left edge, not the
  bottom, so the gain is different from the brief's wording: with the bottom deferred, a trackpad drag that
  starts near the bottom does not throw the person out of lumen; a second swipe up still goes home. Without
  deferring, a hidden indicator alone still lets the first swipe go home.

## Checks run
- `cargo test -p lumen-app home_indicator`: 4 tests pass (Stream hides; Hosts, Pairing, Connecting don't; asks only
  on change).
- `scripts/check-targets.sh` (host, `aarch64-apple-ios`, `aarch64-linux-android`): passes.
- `cargo clippy -p lumen-app --all-targets`: no warnings.

## Not verified
- On a real iPhone: that the indicator fades during a Stream, comes back on the Host list, and that the first swipe
  up from the bottom is deferred. Needs the iPhone and a live Host; winit's UIKit view controller is expected to
  forward `prefersHomeIndicatorAutoHidden` as voidlink's does, but this was not watched on the device.
