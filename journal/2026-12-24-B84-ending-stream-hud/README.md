# B84: an 'Ending the Stream…' HUD from End until the Stream screen closes

## The bug

After End in the End confirm (End Stream in the phone Edge menu), nothing on screen changed while the Host closed
the app (`/cancel`, a few seconds). `run_action(Action::Quit)` did set the Stream's status to "Ending the Stream…",
but that status is drawn only by the stats overlay, and the stats overlay shows nothing once the Stream has started
and stats are Off (the default). So the person saw the popup close and the Stream go on, as if End did nothing.

## Reproduced on main (before the fix)

A test in `crates/lumen-app/src/shell/overlay/end_confirm.rs` (`before_answering_end_shows_ending_on_the_next_frame`, kept only for this
check) drew the frame after the tap on End the way `draw.rs` on main draws it: the stats overlay (Off, started) with the
status "Ending the Stream…", and the popup only while it is open. It failed on main's code:

```
test shell::overlay::end_confirm::tests::before_answering_end_shows_ending_on_the_next_frame ... FAILED
panicked at crates/lumen-app/src/shell/overlay/end_confirm.rs:194:9:
nothing says the Stream is ending: []
test result: FAILED. 0 passed; 1 failed
```

The next frame painted no text at all.

## The fix

- `EndConfirm` now remembers End was answered (`ending()`), and `end_confirm::show_ending` draws the Ending HUD:
  iOS 5's dark HUD with the large spinner and "Ending the Stream…" in the middle of the safe area.
- `draw.rs` calls `end_confirm::show_over_stream`, which draws the HUD while `end_confirm.ending()` is set. The test
  calls the same function. The Stream screen closes (`end_stream`) when the session ends, and that takes the HUD with
  it.
- `end_confirm_answer` (actions.rs) clears `ending` when End ended nothing (no session, so `asked_to_end` stayed
  false). Without that, the HUD would wait for a Stream screen that never closes.
- Spec review: my first version also showed the HUD for End Stream's desktop Key combo (`asked_to_end`). The task did
  not ask for that, so I took it out of this branch and filed it as a follow-up.

## Tried and dropped

- An `egui::Area` for the HUD. The new test (`answering_end_shows_the_ending_state_on_the_next_frame`) still failed
  with `[]`: egui hides a new Area on its first frame (its sizing pass), so the HUD would only show from the second
  frame after End. `show_ending` now measures the text and draws the HUD in a plain `Ui` at its rect.
- With that, the HUD's rim was cut off on the right in the pictures (the Ui clipped to its own rect). It now clips
  to the safe area.
- Note: `cargo fmt -p lumen-app` rewrote some 30 files this task did not touch (this toolchain's rustfmt formats the
  repo differently). I put those files back from HEAD; only my own lines are in the diff.

## After the fix

```
test shell::overlay::end_confirm::tests::answering_end_shows_the_ending_state_on_the_next_frame ... ok
test shell::overlay::end_confirm::tests::cancel_shows_no_ending_state ... ok
test result: ok. 7 passed; 0 failed (with --include-ignored, the GPU pictures too)
```

The new test taps End through egui, answers it, and checks that the very next frame paints "Ending the Stream…". I
looked at the pictures from `end_confirm_pictures` (it now draws the Ending HUD too), upright over white and sideways
over black: `ending-stream-upright-white.png` and `ending-stream-sideways-black.png` in this folder. The HUD is
centred, nothing is cut off, and it reads well on both.

## Not verified

- On a real phone (iPhone or Android) with a live Host: I did not take the `iphone15`/`android` tools. The check is
  the same drawing code, run through egui offline. The person can try it: End Stream in the Edge menu, End, and the
  HUD should show until the Host list comes back.
- A session that is already gone when End is answered (`session` None, only for a moment during a restart): `Quit`
  still does nothing then, as before, and now no HUD shows either. `after_end` has a unit test, but the
  `end_confirm_answer` call site has no test, because the shell has no test harness for `LumenApp`.
