# B116: on macOS, leaving fullscreen in a lumen that opened fullscreen lost the window's size

Outcome: fix written; its check on GitHub's macOS is still to run.

## Reproduced (before the fix)

Main at 40ecb95d on GitHub's macOS, run https://github.com/FIZL0/lumen/actions/runs/52454314029, with
scripts/window-remembered-check.sh, run 3 of 5 (a lumen left at 820x588, then closed in fullscreen):

    ok      it opens fullscreen, as it was left (true)
    ok      with the whole screen (1024x768)
    ok      the Key combo leaves fullscreen (false)
    FAILED  with its size from before: wanted 820x588, it is 1004x657

Run 52236821779 gave the same 1004x657.

## Cause and fix

winit 0.30.13, `platform_impl/macos/window_delegate.rs`, `new_window`: with fullscreen in the window's attributes it
takes the screen's frame and ignores `inner_size`, so macOS has no other size to go back to.

`open_as_left` in crates/lumen-app/src/shell/window_state.rs now opens the window. On macOS it opens it in its
ordinary size, zoomed when it was left so, and then calls `set_fullscreen`. Windows and Linux still open with
fullscreen in the attributes.

## Tried that failed

- The MacBook Air: ssh answered once, then scripts/mac-tool.sh said it does not answer.
- `cargo fmt` rewrote 137 other files (the repo is not kept in its format); they were restored, by name.

## Not verified

- winit retries when macOS refuses fullscreen at the start (lumen started from another fullscreen app's Space), but
  only for a window opened with fullscreen in its attributes. Now such a lumen would stay in its ordinary window. Read in
  winit's code, not seen: it needs a Mac with another app in fullscreen.
- More than one screen, or a scale other than 1: GitHub's macOS has one screen at scale 1.
