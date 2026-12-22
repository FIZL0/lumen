# F73: ending the Stream from the Edge menu asks first

## What was done

- New overlay `crates/lumen-app/src/shell/overlay/end_confirm.rs`: an iOS 5 alert, "End the Stream?", with the
  line "The Host closes the app you are using." (End Stream sends the Host's `/cancel`), and two buttons side by
  side: End (red) and Cancel as the last button. Cancel, a tap beside it on the dimmed screen, Escape or Back
  answer Cancel. `EndConfirm` holds whether it is open: `edge_menu_action(Quit)` opens it and runs nothing, other
  actions pass through, `answer(End)` gives `Action::Quit`, `answer(Cancel)` gives nothing; both close it.
- `ios5.rs`: a red alert button (`AlertButton::Red`, the red glossy button's colours) and `alert_or_beside`, which
  is `alert` and also says whether the tap was beside it. `alert` calls it and still ignores taps beside it.
- Wiring: `phone_keys.rs` (`edge_menu_tap`) opens the popup for End Stream and leaves `edge_menu` true. That way,
  touches still go to lumen and not the Host, with no change to the touch routing, the same way the Host commands'
  question already works. `draw.rs` shows the popup instead of the menu while it is open. `actions.rs`
  (`end_confirm_answer`) closes both and runs Quit on End. `Action::Quit` from a desktop Key combo still goes
  straight to `run_action` and is unchanged.
- I touched `draw.rs`, `phone_keys.rs`, `stream.rs` (one line) and `ios5.rs` beyond the brief's file list. The
  Edge menu's tap handling and drawing live there.

## Checks

- Unit tests in `end_confirm.rs`: End Stream from the Edge menu opens the popup and returns no action (the Stream
  is not ended). The other menu actions run at once. End gives Quit, and Cancel gives nothing. Both close it. A
  tap on End or Cancel, a tap beside, and Escape or Back each give the right answer. A tap on the title does
  nothing.
- Phone screen pictures from the ignored `end_confirm_pictures` test (wgpu, iPhone 15 Pro size and safe area):
  `end-confirm-upright-white.png` and `end-confirm-sideways-black.png` in this folder. I looked at both: the alert
  is centred, End is red, Cancel is dark and on the right, and the text is not cut off.
- Gate: `cargo test --locked --workspace`.

## Not verified

- The popup on a real phone while streaming. Taking that picture needs a Stream on the iPhone or Android phone to
  the Test host, and the Edge menu driven by touch. The pictures above come from lumen's own renderer at phone size,
  not from a device screen capture.
