# F85: the fullscreen Key combo works on the Host list too

Result: the fullscreen Key combo now works outside a Stream as well (on the Host list, while pairing and while connecting), not only in a Stream. Ending a Stream no longer leaves fullscreen, so the next Stream opens fullscreen again if the window was left fullscreen, and so does the next run. Checked offline (4 tests) and on a private headless sway 1920x1080 under Wayland and X11 with the Test host. The Windows build was run under Wine; macOS was compiled only, not run.

## Task

The fullscreen Key combo worked only in a Stream. Since F84 lumen can open fullscreen, so on Windows the Host list could fill the screen with no key to leave it. Also decide whether the next Stream goes fullscreen again after one ended.

## What was done

- `is_fullscreen_combo` in `crates/lumen-app/src/shell/actions.rs` is a pure check of the person's bindings and the Key combo prefix setting against the held modifiers.
- `fullscreen_key` in `crates/lumen-app/src/shell/window_events.rs` uses it on every screen outside a Stream, before egui, so a text field does not get the key. Key repeat toggles once. It is not in the phone layout.
- Outside a Stream it does not touch Input grab; the first picture applies that from the window's state.
- `toggle_fullscreen` is shared with the Stream's action.
- A comment in `crates/lumen-app/src/shell/window_state.rs` that described the old behaviour was corrected.

## Decision

`end_stream` no longer leaves fullscreen. Fullscreen belongs to the window, and only the person changes it. So the next Stream is fullscreen again, and ending the Stream before closing lumen still opens fullscreen next time.

Reasons: there is now a key to get out on the Host list. The alternative (go windowed, and remember to go fullscreen at the next Stream) needs a second remembered state and makes the window jump twice.

Cost: after ending a fullscreen Stream the Host list fills the screen, where it used to go back to a window.

## Checks

- Offline test `crates/lumen-app/tests/host_list_fullscreen.rs`: 4 tests pass.
- Wayland, private headless sway through `scripts/app-user.sh` (1920x1080, Test host), reading sway's fullscreen_mode; the window was the left half, 960x1080:
  - On the Host list the combo gave 0 -> 1 -> 0. Held for 1.5 s it toggled once.
  - Plain X and Shift+X did nothing.
  - In a Stream it toggled both ways.
  - Ending a fullscreen Stream with its Key combo stayed at 1; then on the Host list it toggled 0 and 1.
  - With the Address field focused it toggled and typed nothing; typing xX afterwards worked.
  - A Stream made fullscreen, then ended, then lumen closed wrote `fullscreen = true` and size 960x1080 in `window.toml`.
- Seen: lumen ended with exit status 139 (segfault) when closed on Wayland. This is the known bug B67, not from this task.
- X11 (Xwayland): the same Host list check gave 0 -> 1 -> 0, and held for 1.5 s it toggled once. No Stream was run on X11.
- Windows build (`x86_64-pc-windows-gnu`, no FFmpeg) under Wine in a headless sway, Host list only: 0 -> 1 -> 0, held it
  toggled once; closed fullscreen it saved `fullscreen = true`, opened fullscreen again, and the combo left it (1280x800).
- `scripts/check-targets.sh`: passed; Linux, iOS, Android, Windows and macOS compile.

## Not verified

- macOS was compiled only: the MacBook Air did not answer ssh (`scripts/mac-tool.sh`: asleep, or off the network).
- Real Windows: Wine stood in for it, with no Stream there.
- The person's own Hyprland session.
- Pressing the combo while pairing or while connecting: it is the same code path as the Host list, but it was not pressed there.

## Spec review

Nothing was found wrong. It noted that the offline test covers only the match of keys to the Key combo, not the event
routing, the key-repeat filter or the window's toggle. Those need a real window (winit's key events cannot be made in a
test), so the headless sway checks above, run by hand, are what covers them. It also noted that the key works on the
pairing and connecting screens, which was not asked by name; kept, as a fullscreen window would be a trap there too.
