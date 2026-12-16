# T62: Triage the Try these by hand list

The list (`.runner/outcome/by-hand.json` in the main checkout, git-ignored runner state) held 12 checks,
11 of them from landed tasks, over `[run] by_hand_max` (10). It now holds 9.

## What I did

- Merged the three Android phone checks (F31 install and first Stream, B17 Home and Force stop, B14 the
  rest of the checks page) into one check under F31: all three need the same phone and one sitting.
- Dropped T3's "input reaching the Test host's screen": the test host has no uinput by design, so nobody
  can see it there. Whether keyboard and mouse reach a real Host is already in F10's check on this desktop.
  T3 is still open, so this check was not shown yet.
- Kept the other 8 as they were: each needs a person or hardware this machine lacks (MacBook Air, a Windows
  computer with a GPU, hearing the speakers, a sleeping LAN Host, a two-display Host, a 4:4:4 Host, the
  desktop keyboard during a Stream, Apollo on windows-vm, which agents must never start).
- Nothing could go to a shared tool: the iPhone 15 Pro and the T490 are the only tools, and no check is
  about either (T490 runs no Host, so it cannot be woken by F50's button or stream to the desktop).

A copy of the list before the edit is in the session scratchpad (not kept).

## Not verified

none: the list was counted after the edit (9 checks).
