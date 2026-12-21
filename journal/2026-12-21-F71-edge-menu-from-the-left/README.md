# F71: the Edge menu comes in from the left edge

Done: on a phone the Edge menu is a panel against the left edge, not an action sheet from the bottom. It is checked by pictures and offline tests; not yet on a phone.

## What was done

- `Enter::FromLeft` in `shell/ui/transition.rs`: the panel slides in from the left and out the same way (0.35 s, iOS ease). Under reduce motion it appears in place.
- `left_panel` in `shell/ui/look/ios5.rs`: the panel, its gloss and edge line down the right side. Its colours come from `panel_colours`, which `action_panel` shares.
- `shell/overlay/edge_menu.rs`: the rows, now one column in both orientations, with Cancel pinned at the bottom and the rows in a scroll area.
- `shell/phone_shots.rs`: `EdgeMenuRun` and `panel` for the tests.
- Tests: in `shell/overlay/edge_menu.rs`, `tests/transitions.rs` and `tests/phone_layout.rs`.

## Decisions

- The panel is 300 points wide and counts from the screen's edge. Sideways, the 59-point Dynamic Island strip is part of it, so the buttons are 209 wide.
- The dimmed Stream closes the menu up to the screen's edges, outside the safe area too (the spec review found those strips dead).
- One column in both orientations. Sideways the menu had two.
- Cancel is pinned to the bottom, near the thumb.
- The gloss is on the right side, so nothing needs clearing at the top. Sideways with the Soft keyboard up, more of a row shows.
- A Host command's question scrolls too, as a long name wraps in the narrower panel.
- `HostCommands::edge_menu` keeps its columns argument, now always 1, to stay out of that file.

## What failed on the way

- egui only measures the panel in its first frame, so the tests look at the second.
- `phone_layout`'s old check that nothing sits outside the safe area compared pixels sideways. It does not fit a panel edge that runs up and down, so the Edge menu has its own check: each column is one colour there.

## Pictures

![Edge menu panel, upright: light, dark with Host commands, light with the Soft keyboard, dark question](upright.jpg)

![Edge menu panel, sideways: light, dark with Host commands, light with the Soft keyboard, dark question](sideways.jpg)

Both are in the same order, left to right: light; dark with Host commands; light with the Soft keyboard; dark question. The sideways shot is in two rows.

## Not verified

- On a real iPhone or Android phone: the slide after a real swipe. The task's check is offline; the look on the iPhone 15 Pro is noted on F69a, which already opens the Edge menu there.
