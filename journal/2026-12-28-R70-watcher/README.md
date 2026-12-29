# R70: the watcher look (2026-12-28)

Looked at lumen as built against the README goals: the plan, docs/checks.md, the recent journals, docs/person-ledger.md, a read-only code search for desktop and phone remote-use gaps, and spot checks of the claims in the code and in the winit 0.30.13 source (MouseScrollDelta: positive x moves content right, which confirms task B138).

## Queued
- B138: horizontal scroll reaches the Host backwards; x is passed through without a sign flip, while vertical is right. Read from code, not seen live.
- F89: Input grab takes the mouse too, so the pointer is locked and relative; a Settings choice (Absolute by default) keeps the keyboard grab and the normal pointer, as docs/features.md section 13 said.
- F90: no way to leave a Stream and keep the app open on the Host; a Disconnect action (session stop without /cancel) on a free key, in the Edge menu and the Cheat sheet.
- B139: Android system Back does nothing in a Stream (it arrives with no physical key code); Back should open and close the Edge menu.
- B140: the macOS Tailscale CLI lookup misses the app-bundle binary when lumen.app starts from Finder; this is the part of B86 that needs no Mac. A note on B86 says so.

## Already queued, skipped
- B133, B134 (Wi-Fi roam freezes the picture), B86 (Host list finds no computers, the person's report), B132 (next display).

## Seen, not queued (smaller)
- Only stereo audio is requested; host audio can't be kept playing on the Host.
- No host rename or address editing.
- The auto codec never picks AV1.
- No pen pressure.
- An external mouse on Android and iPad is limited by winit (hover and scroll dropped).
- No macOS Cmd/Ctrl swap.

## Not verified
- Nothing was built, run or streamed. All five queued items come from reading code, and B138's sign was checked against the winit source only.
- The code-search findings in the "Seen, not queued" list were not all re-checked.
- F89 was flagged by `plan add` as too big for one session (size 11); it was filed whole as asked, and may need splitting before a run takes it.
