# B109 Held mouse button on focus loss: fixed

## Result

Fixed. A mouse button held when lumen's window loses focus is let go on the Host at once.

In the sway session used for the live check, a late release does reach lumen on main too, so the Host's button is not
stuck for ever there. A stuck button needs a desktop that does not deliver the release to lumen. That case was not
reproduced.

## Failing on main before the fix

Live, with focus-live.sh in this folder (headless sway, Test host at debug log): the left button is held on the
Stream, the sway workspace is switched, and the Host's mouse button packets are listed.

- Main's build (live-before.txt): only the press (action 8) arrives after the focus loss. The release (action 9)
  comes only when the button is let go.
- Fixed build (live-after.txt): the release arrives on the focus loss, and is not sent a second time when the
  button is let go.

Offline, the test crates/lumen-app/tests/focus_release.rs has 4 tests. The code was inside a private module, so main
itself cannot compile the test. To check the test, main's behaviour was first moved unchanged into HostMouse: all 4
failed. Then the tracking was added: all 4 passed.

## Fix

HostMouse in crates/lumen-app/src/shell/stream_focus.rs keeps the buttons the Host was told are down.
stream_focus::lost releases them. This also covers iOS going to the back, which uses the same path. A release for a
button the Host does not hold is not sent.

The Stream takes the input away: in the Phone layout, a button pressed on the picture and let go over the Keyboard
toolbar or the open Edge menu had its release swallowed by lumen. shell/window_events.rs now passes that release on.

## Check

- Offline: focus_release.rs, 4 tests, as above.
- Live: focus-live.sh, as above.

## Tried and failed

- The first live run had no virtual keyboard, so lumen never had keyboard focus and both builds behaved the same.
  The script now starts vkbd.
- scripts/app-user.sh start hung in an agent-runner session. Filed as T168.
- docker build hung for some minutes while another session's disk stress test ran. It worked once that ended.

## Not verified

- The Phone layout's release over the Keyboard toolbar or Edge menu was tested only through HostMouse::is_release,
  not live with a mouse on a phone or iPad.
- Windows and macOS were not run live. The code is shared.
