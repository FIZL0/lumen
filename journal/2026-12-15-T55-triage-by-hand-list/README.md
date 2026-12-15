# T55: triage the Try these by hand list (89 checks down to 10)

## What I did

- Read the runner's list (`.runner/outcome/by-hand.json` in the main checkout, untracked runner state): 89 checks from
  75 tasks. A copy of it as it was is `by-hand-before.json` here, so nothing is lost.
- Compared it with docs/checks.md (T44's triage of the first 77). The new ones since T44 (F35, F39 to F54a, T49, T53,
  B20) went into the doc's groups; two new groups (Wake-on-LAN Host, 4:4:4 Host). F35's Simulator retry and F39's
  debug lines were already covered (T34, T49). B4 and B7 stay one line.
- Neither shared tool could run anything now: `agent-runner status` says the T490 cannot be reached (1379 min) and
  the iPhone 15 Pro is not on USB (1315 min). So instead of running them, I filed:
  - T56: run the iPhone group of docs/checks.md with the iPhone rig.
  - T58: run the Apollo group against T46's Apollo Host on the T490 (after T46).
  - T57: F54a's busy-computer restart against the virtual test host (no person needed).
  - T48 (already queued) keeps F24a's T490 opening cost; T52 keeps the Apollo one-time PIN.
- Rewrote the runner's list to ten checks that need a person with a device: three Android phone (no phone here),
  MacBook Air, a Windows computer, this desktop at the keyboard, this desktop's speakers, Wake-on-LAN, a two-display
  Host, a 4:4:4 Host. Each stands for several lines of docs/checks.md; the doc lists them under "On the runner's list".
- Check: `agent-runner needs` shows "10 checks to try by hand: 3 on Android phone, 7 anywhere".

## Decisions

- iPhone and Apollo checks are off the person's list: agents can run them once the rig is plugged in or T46 lands.
- Each kept check is keyed to one real task id that it covers (F31, B17, B14, T27, F7, F10, B7, F50, F25, F47).
- I wrote the journal and docs/checks.md myself, not through the docs subagent: the triage is the deliverable, as in
  T44.

- Spec review: each list item in the doc now names the group it stands for. The third Android item now covers the
  rest of the Android group (back key, quick taps, decoder recovery, clipboard and the rest), so none of it is
  left on no list. The phone-to-Apollo typing line says it needs the iPhone rig as well. I kept T56 to T58, which
  carry out "run what a shared tool here can run". F54a was filed as T57, not run here: it needs the virtual test
  host and a full Stream run, which is a task of its own and not a shared tool. F53's wording ("falls back to
  Direct touch") is F53's own title.

## Not verified

- No check on the list was run: the iPhone and the T490 were both offline, and the rest need a person or a device
  this machine lacks (Android phone, Mac at the screen, Windows PC, ears, a LAN Host with Wake-on-LAN, a two-display
  or 4:4:4 Host).
- The list file is runner state outside git; if the runner rewrites it before this task lands, the cut may need
  doing again (the backup here helps).
