# B116: on macOS, leaving fullscreen in a lumen that opened fullscreen lost the window's size

Outcome: the first fix landed on main (c6561dfc), but its check on GitHub's macOS FAILED with a new, worse problem: the Key combo does not leave fullscreen. A second fix is written; its check on GitHub's macOS is still to run. Until the second fix lands, main on macOS has this regression.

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

First fix (commit c6561dfc, now replaced): `open_as_left` in crates/lumen-app/src/shell/window_state.rs opened the
window in its ordinary size, zoomed when it was left so, then called `set_fullscreen` straight after `create_window`.

Second fix: on macOS the window opens in its ordinary size (zoomed if left so). `fullscreen_once_open` in
crates/lumen-app/src/shell/window_state.rs, called from `on_about_to_wait` (idle_wait.rs), makes it fullscreen once it
has the focus and has drawn: the same as a person pressing the Key combo in an open window. Until then
`WindowMemory::see` counts the window as fullscreen, so closing it early loses neither the size nor fullscreen.
Windows and Linux are unchanged. That this cures the Key combo is an expectation, not something seen.

scripts/window-remembered-check.sh: run 2 now also leaves fullscreen with the Key combo and enters it again (never
checked on a Mac before). lumen logs at trace, and `steps` prints lumen's and winit's fullscreen lines in runs 2 and 3,
so another failure shows its cause.

## Check of the first fix

Run https://github.com/FIZL0/lumen/actions/runs/52455834259 never ran the macOS job: GitHub had no free macOS machine
and gave up after 15 minutes (Windows passed). Run https://github.com/FIZL0/lumen/actions/runs/52457882886 on main
042c6734 did run it:

    ok      it opens fullscreen, as it was left (true)
    ok      with the whole screen (1024x768)
    FAILED  the Key combo leaves fullscreen: wanted false, it is true
    FAILED  with its size from before: wanted 820x588, it is 1024x768

Then the script stopped, as a fullscreen window has no close button to click. So zoomed runs 4 and 5 (the 8 points of
height from T172, and the usable height lines) have still not run on macOS.

Why the Key combo did nothing is not known: the log was at info. Either winit still thought it was in the change to
fullscreen, or the key did not reach lumen.

## Tried that failed

- The MacBook Air: ssh answered once, then scripts/mac-tool.sh said it does not answer; ssh timed out again since.
- `cargo fmt` rewrote 137 other files (the repo is not kept in its format); they were restored, by name.
- A push of the branch for a diagnostic run is refused by the runner's fence; only `done` pushes.
- Type-checking lumen-app for aarch64-apple-darwin here: ring's C code needs Apple's compiler.
- Checked here: the six window_state tests pass; Linux and x86_64-pc-windows-gnu type-check.

## Not verified

- The second fix on macOS at all, including that it compiles there.
- winit retries when macOS refuses fullscreen at the start (lumen started from another fullscreen app's Space), but
  only for a window opened with fullscreen in its attributes. The second fix does not do that, so such a lumen would
  stay in its ordinary window, and closing it then saves `fullscreen = false`. Read in winit's code, not seen: it needs
  a Mac with another app in fullscreen.
- Whether waiting for the focus is late enough: winit makes the window key as it opens it, so the change to fullscreen
  can come after a single draw, close to the first fix's moment. If run 3 of the check fails again, read its `steps`
  lines first.
- A lumen started without the focus goes fullscreen only when it first gets the focus, by design, not seen. The
  ordinary window shows briefly before fullscreen.
- More than one screen, or a scale other than 1: GitHub's macOS has one screen at scale 1.
