# B85: the Ending HUD for End Stream's Key combo

Ending the Stream with End Stream's desktop Key combo showed nothing while the Host closed the app: B84's
Ending HUD followed only the End confirm's `ending()` (the Edge menu's End), and the status line that also says
"Ending the Stream…" shows only with stats on.

## Reproduced (before the fix)

Added `end_stream_key_combo_shows_the_ending_state_on_the_next_frame` in `overlay/end_confirm.rs`: a frame drawn as
`draw.rs` draws it, stats off, with the End confirm untouched (what the Key combo leaves: `run_action(Quit)` only sets
`asked_to_end`). On main's `show_over_stream(ctx, &s.end_confirm)` it failed:

```
the next frame does not say the Stream is ending: []
test result: FAILED. 7 passed; 1 failed
```

## Fix

`show_over_stream` takes the Stream's `asked_to_end` too and shows the Ending HUD when either is set; `draw.rs`
passes `s.asked_to_end`. `asked_to_end` is set only when a session was there to stop, so End with no session shows
no HUD (as B84's `after_end` does for the Edge menu). The same test now passes (8 passed, 1 ignored GPU picture test).

Every End Stream that sets `asked_to_end` (Key combo, extra-keys bar, Touch gesture) now shows the HUD, as the brief
asks ("while asked_to_end is set").

## Not verified

- The test sets `asked_to_end` itself rather than running `run_action(Quit)`: a `LumenApp` with a live session is
  not built offline. That `Quit` sets it is plain in `actions.rs` (`Action::Quit`).

- The HUD over a live desktop Stream ending by its Key combo against a real Host: this check was not run, as the
  frame test covers what is drawn and the Ending HUD's look was checked in B84's pictures.
