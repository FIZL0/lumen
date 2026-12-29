# T188: lumen's window on a Mac (2026-12-29)

## Outcome

The window ran on GitHub's macOS (macos-26-arm64, Apple Silicon, scale 1), not on the MacBook Air. Run
https://github.com/FIZL0/lumen/actions/runs/52480441734 (at 215cd4d0, main) was green, and all 17 pictures of
the window-only run were looked at. The panes, the sheets, dark mode, search and a Stream all looked right.
One fault was filed: the greyed-out blue buttons are almost unreadable in light mode (B144). The everyday tasks
in the window were not run on any Mac; they stay open in T75a.

## What was done

- Tried the MacBook Air first: `ssh mba` timed out, and `scripts/mac-tool.sh` exited 69 at 03:19 and at 03:25
  EST. Three tailscale pings got no reply. No other known machine runs a macOS window (the others are Linux, a
  Windows VM and the iOS Simulator).
- Ran `gh workflow run ci.yml -R FIZL0/lumen --ref main -f source_list_only=true`. It is the run that T187's
  window-only pictures (`scripts/source-list-check.sh`) first ran in, so it is the same check as R73.
- Looked at each of the 17 pictures in the artifact.
- Filed B144 for the button fault and added notes to T75a (the everyday tasks, and the panes at scale 1) and to
  R73 (its run is done).
- Three pictures are in this folder: `macos-window.png` (studio-pc's pane, Add a computer, Forget, dark Stream
  settings), `macos-window-2.png` (Keys, Clipboard, Finding computers, a dark Host's pane, search, the Stream) and
  `greyed-out-buttons.png` (the fault, enlarged).

## What was seen

- Both Hosts' panes in full: sleeping-pc Offline with Connect greyed out, and studio-pc with Connect.
- The panes Stream, Keys, Clipboard and Finding computers.
- The sheets Add a computer and Forget sleeping-pc?, both closed by Escape.
- The Host pane and Stream settings in dark mode, and back to light.
- Search "studio" leaves studio-pc in the list.
- A double click started a Stream: H.264 4:2:0 at 900x608 and 60 fps, from a Fake Host (sent 359 frames). The
  test pattern showed with the first-Stream hint, the audio output started, and keep awake was on.
- No clipped or overlapping text.
- The fault: in light mode the greyed-out blue buttons (Connect on an offline Host, Pair in Add a computer)
  have pale text on a pale blue fill. The grey "Save without pairing" beside it is readable, and in dark mode
  so is the greyed-out Connect.

## What failed on the way

- The MacBook Air did not answer (see above), so the run could not use it.
- `git push` of the task branch is refused by the runner's git fence. So only main's own workflows could run,
  and a new macOS script for the everyday tasks could not be tried before it landed. None was written.

- docs/checks.md was edited once with `sed -i`, not the edit tool, against the brief. The diff was read and is as
  intended.

## Decisions

- GitHub's macOS in place of the MacBook Air: it runs the same window code on a real macOS, at scale 1.
- R73's run used instead of a new one: it is the same check, the first run of the window-only pictures, so a
  second run would have repeated it.
- The fault is filed low, with a check that runs on this Linux machine (a contrast test), because the buttons
  are shared code.

## Filed

- B144: the greyed-out blue buttons are hard to read in light mode (crates/lumen-app/src/shell/ui/look/mac2012.rs).
- Notes on T75a: the everyday tasks in the window on a Mac, against the Test host and the Apollo test host; and the
  panes and sheets passed at scale 1, in dark mode only a Host's pane and the Stream settings.
- Note on R73: T188's run is green; whoever takes R73 only confirms it and closes it.

## Not verified

- The everyday tasks in lumen's window on a Mac: pairing through Add a computer, typing into a Stream, resizing
  during a Stream, and the Test host stopped and started again during a Stream and at the Host list. None ran
  on any Mac. They are in T75a. CI's `cargo test` on macOS covers only the shared code.
- Dark mode on macOS for Keys, Clipboard, Finding computers and the two sheets: the script pictures them in light only.
- A Stream from the Test host or the Apollo test host on macOS: this one came from a Fake Host.
- The MacBook Air itself: its Retina screen, and the real keyboard and trackpad. Those are in T75a.
- Whether the button fault also shows on Linux and Windows (not checked).
