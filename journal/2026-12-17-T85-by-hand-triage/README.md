# T85: triage the "Try these by hand" list to at most 10 (2026-12-17)

Task: the runner's "Try these by hand" list held 13 checks on landed tasks, above `[run] by_hand_max = 10`. Cut it to
at most 10.

## What was done

- The list is in the runner's state file `/home/ryha/repos/lumen/.runner/outcome/by-hand.json` (git-ignored runner
  state, main checkout). There is no runner command to edit single checks, so the file was edited directly. A copy of
  the old file is in this folder as `by-hand.before.json`. The `"triage": "T85"` key was kept, so the runner shows the list
  again once T85 lands.
- Removed 6 checks, each because another place already covers it:
  - T75 "Mac group with scripts/mac-check.sh": duplicate of open task T75a (waits for the MacBook Air).
  - F58 "Run the CI workflow with Only build the macOS .dmg": duplicate of T84 (blocked after T37, GitHub billing).
  - F58 "Open the .dmg on a Mac, drag to Applications, right-click Open": the mac shared tool can run it once the
    artifact exists. Added as a plan note on T84.
  - T82 "full scripts/iphone-check.sh all run reading touch debug lines from lumen.log": the iphone15 rig can run it.
    Added as a plan note on T69 (the full iphone-check.sh run, blocked on re-signing WebDriverAgent).
  - B22a "iPhone discovery under Found nearby": duplicate of T73 (already under Needs you).
  - T83 "X11 in a real X session with a window manager": duplicate of the rolled-up check "Move the mouse during a
    Stream with Input grab on in a real X11 session" (rolled into T75's group).
- Kept 7 checks for a person. No shared tool here can run them:
  - B7 desktop speakers by ear
  - F50 Wake a sleeping Host on the LAN
  - F56 pinch and pan feel with two real fingers
  - B26 phone moving between Wi-Fi and mobile data
  - T56 hear iPhone sound for 30 s
  - T56 home-indicator swipe by a finger
  - B33 4:4:4 software-decoder name on Windows or macOS
- No shared tool was run. iphone15's WebDriverAgent is revoked (T69 waits on a person), the mac is waited on by T75a,
  the android has no phone plugged in (T74a waits), and none of the 7 kept checks fit the t490.
- Count: the list now holds 7 checks, counted from the JSON (6 entries; T56 has two checks).

## Not verified

- That the run page shows the 7-check list after T85 lands. The runner hides the list until the triage task lands,
  and the runner itself checks it after merge.
