# B25: iPhone held upright shows the desktop sideways

Reported 2026-12-16 with a screenshot (.runner/uploads/20261216-054526-IMG_3176.png): on an iPhone held
upright, with Portrait at Follow device and a Host that cannot make a tall display (Sunshine, or Apollo
without its virtual display), the wide desktop was shown a quarter turn on screen.

## Cause

`LumenApp::launch_stream` and `follow_stream` planned the Stream with
`portrait::plan(base, s.portrait.orientation(window), strategy)`. Follow device on a tall window means
`Orientation::Portrait`, and with `Strategy::RotateLocally` that plan turns the picture (`Rotation::Cw90`).
That turn only makes sense for a turned computer monitor, not for a phone held upright.

## Reproduced on main (before the fix)

Added `follow_device_on_a_phone_shows_a_wide_host_upright` to `crates/lumen-app/tests/portrait.rs`, written
the way the shell planned it on main (iPhone 15 Pro window 1179x2556, Stream size 1920x1080, Sunshine):
`portrait::plan(base, PortraitChoice::FollowDevice.orientation(window), Strategy::RotateLocally)`.
`cargo test -p lumen-app --test portrait` on main's code:

```
test follow_device_on_a_phone_shows_a_wide_host_upright ... FAILED
  left: Cw90
 right: None
test result: FAILED. 7 passed; 1 failed
```

The existing `phones_follow_the_device_rotation` even asserted the sideways turn (`Rotation::Cw90` for a phone
held up on Sunshine): it wrote the bug down as the wanted behaviour.

## Fix

- `PortraitChoice::plan(base, window, phone, strategy)` in `crates/lumen-app/src/portrait.rs`: Follow device +
  phone + `RotateLocally` plans a wide, upright Stream (`Rotation::None`); the presenter fits it in the tall
  window with the bars of the Scaling setting. Always still turns; Apollo with a virtual display still gets a
  tall size; a computer's tall window on Follow device (a turned monitor) still turns.
- The shell's two plan calls use it, with `portrait::follows_device()` as `phone`.

## After the fix

The same test, now calling the shell's path (`PortraitChoice::FollowDevice.plan(..)`), passes, plus its
added checks (Always still `Cw90`, HostDisplay tall, computer tall window still `Cw90`). All 8 tests in
`tests/portrait.rs` and 8 in `tests/settings_portrait.rs` pass; clippy on lumen-app is clean.

## Why F10's check missed it

F10's check was host-list persistence and resolution negotiation in `tests/app_state.rs`, plus a 10 s
`scripts/live-check.sh` run from a computer. Neither covers a phone: the resolution tests never combine the
device's orientation with a Host strategy, and live-check plans with `follows_device = false`. The later
portrait test (F11/F44) did cover the phone + Sunshine case but asserted the turn as correct.

## Left as is

- The Portrait Key combo on a phone held upright on Sunshine flips Follow device to Off, which now looks the
  same (wide and upright), and pressing it again goes back to Follow device: there the combo shows no change.
  Only matters with a hardware keyboard on a phone; Always in the settings still turns the picture.

## Not verified

- On the iPhone itself: the iOS build and a Stream from a Sunshine Host need the phone and a Host; the
  `windows-vm` Apollo/Sunshine container must not be started by agents. Left for a person to try.
