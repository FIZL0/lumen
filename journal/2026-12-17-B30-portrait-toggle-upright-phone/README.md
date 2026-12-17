# B30: Portrait does nothing visible on an upright phone with a Sunshine Host

Portrait (⋯ panel, Edge menu, Key combo) on an upright phone with Portrait set to Follow device and a Host
that cannot make a tall display (Sunshine): `PortraitChoice::toggled` looked at `orientation(window)`, which
says Portrait for a tall window, and so went to Off. Since B25, Follow device there keeps the wide desktop
upright, the same plan as Off, so the button looked dead.

## Reproduced (before the fix, on main's code)

Added `portrait_on_an_upright_phone_with_a_wide_host_changes_the_picture` to
`crates/lumen-app/tests/portrait.rs` with main's `toggled(setting, window)` signature: the plan after the
toggle must differ from the plan before it. On main it failed:

```
test portrait_on_an_upright_phone_with_a_wide_host_changes_the_picture ... FAILED
assertion `left != right` failed
  left: StreamPlan { size: (1920, 1080), rotation: None }
 right: StreamPlan { size: (1920, 1080), rotation: None }
```

## Fix

- `PortraitChoice::shown_orientation(window, phone, strategy)`: the orientation the picture is shown in (the
  B25 rule, moved out of `plan`, which now uses it).
- `toggled` takes `phone` and `strategy` and goes by `shown_orientation`: on that phone and Host, Follow
  device shows landscape, so Portrait goes to Always (the picture turned a quarter); pressing it again goes
  back to Follow device. With a Host that makes a tall display it still goes to Off.
- The shell passes the Host's strategy and `follows_device()`, and the "Turning to portrait/landscape…" status
  uses `shown_orientation` too (it said "portrait" when going to the upright wide desktop).

After: the same test (with the new signature, plus a check that it turns `Cw90` and goes back) passes, and
`the_key_combo_turns_portrait_on_and_off` covers both Host kinds on a phone.

## Not verified

- On the iPhone 15 Pro with a Sunshine Host: no Sunshine Host is reachable from agents (and the Apollo VM must
  not be started), so pressing Portrait on the device and seeing the picture turn is left for a person.
