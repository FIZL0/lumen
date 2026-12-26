# T155: triage the Try these by hand list (12 checks down to 7)

The list is `.runner/outcome/by-hand.json` in the main checkout, not in git. No runner command edits one item, so it
was edited with a small script. It had 11 checks when filed, 12 when the work started (B98 had landed), and B97's
check was added during the work.

## Ran, passed, dropped

- F79 "press File task in the UI lab and see a real task": passed. `debug lumen --lab` in a headless sway, with a clean
  environment, `LUMEN_LAB_REPO` at a throwaway `agent-runner demo` project, and the real agent-runner. The UI lab
  window said "Filed. added B2", and B2, with the picture's path, was in that project's plan/TODO.md. lumen's own plan
  got nothing. Picture: lab-file-task.png. The demo project was removed.
- B98 (the pointer stays in view on a Host whose screen has another shape): passed, in the iPhone 18 Pro Simulator.
  main at 1a13112, built with `IOS_SDK=~/.local/share/hst-ios/iPhoneSimulator.sdk`, iOS 27.2. Test host with a
  1920x1080 desktop, Trackpad mode, Resolution at Follow window.
  - Upright: the Stream is 2622x1476, the desktop's shape, so there are no bars. Swipes to the bottom right corner put
    the Host's pointer at exactly 1920,1080. Moved back a little, to 1287,993, at 2x, the Soft keyboard slid the
    picture so the pointer is above the Keyboard toolbar (b98-upright-2x.jpg). Turned sideways with the keyboard up,
    the pointer was still above the toolbar.
  - Sideways: the Stream is 2622x1206 (F81a1's measurement), with black bars left and right. The pointer stopped at
    the desktop's own edge, x=1920 y=0, not in the bar. The view was zoomed in further than 2x (the pinch size was not
    measured), so the pointer was off screen. Showing the keyboard brought it into view beside the black bar; hiding
    it put the view back (b98-sideways-black-bar.jpg: top hidden, bottom keyboard up).
  - Mouse packets: 216 before and after, none sent. Host log: 72 absolute and 0 relative packets at the first count.
  - This also covers F81a1's turn check, in the Simulator only.
  - The runner filed T156 for this same check. It is on main but not in this branch's plan, so it could not be dropped
    from here. It is still open and can be dropped: this run is its answer.
- B87a "see that the bug is gone": stale, dropped. Its bug never reproduced. Its journal has three passing live runs
  and the back check.

## Merged

- F81b's and F81a1's feel into T56 (own iPhone).
- B94 and B97 into F82, now one real iPad line.
- B90 with the older Windows line into one Windows computer line.

## Brought back

agent-runner moves a check into a setup task when it names a missing "... host" (outcome_limits.py, resource_of). It
reads "the Host" and "a Host" as such a machine. Once a group exists, every later check with those words goes in too.
Its tasks here (T74, T75) are long done, so nobody saw them. Found there:

- the Windows computer line,
- the real iPad floating keyboard line,
- Hyprland's Super and Alt+Tab on this desktop.

All three are on the list again, worded "computer" and not "Host".

The other old lines there were covered or known limits, and were removed:

- 4:4:4 by T74;
- X11 mouse by T81 and T83;
- FFmpeg on Windows and macOS by CI;
- Tailscale from another network by T106's line;
- the Host moving its own pointer (a known limit).

Android (T74a), two displays (T79) and Mac (T75a) lines were left there, as open tasks hold them.

## Left for a person, 7

- B7: speakers by ear.
- F50: wake a sleeping computer.
- T56: own iPhone by feel.
- T106: own iPhone over Tailscale and mobile data.
- B90: real Windows computer.
- F82: real iPad.
- T75: Super and Alt+Tab on this desktop's Hyprland.

Each line says why no machine here can do it. B90 is not run in the windows-vm: AGENTS.md allows that only as the
Apollo test host. Seven lines are fewer sittings, not fewer actions: some hold several checks for one device.

## Filed

- B99: `scripts/iphone-check.sh` counts only relative mouse packets. Trackpad mode has sent absolute ones since B98, so
  its Trackpad step will fail. Read from the script, not run.
- T157: iPhone 15 Pro. F81a1 and B98 with a two-finger pinch; B94 and F82 with WebDriverAgent's HID key call; T56's
  swipe up from the bottom edge.

## Tried, failed

- iPhone 15 Pro was held by another project's tasks at 04:07, 04:09, and from 04:22. After `wait-for` said it was
  free, that project took it seconds before our lock, and a minute of retries failed. Hence T157.
- The first sideways keyboard tap was too low and became a click.
- lumen crashed once at the end, in the Simulator: SIGSEGV at pc 0x1c0093800. This is the same address B97's journal
  names as the known Simulator crash.

## Not verified

- The 7 list items (they are left for a person).
- Anything on the real iPhone 15 Pro (T157).
- That WebDriverAgent can pinch, send hardware keys or make the system swipe. This was only read from its calls.
- Sideways at exactly 2x.
- The bottom right corner sideways with the keyboard up: lumen had crashed. The Host's pointer did reach 1920,1080
  before that.
- The run page's card (hidden until T155 lands).

## Left in place

Nothing. The Simulator device was deleted and the lock given back. The Test host was removed. The scratch worktree
was removed.
