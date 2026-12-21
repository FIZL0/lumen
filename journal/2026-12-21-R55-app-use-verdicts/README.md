# R55: app-use verdicts

Checked the two first-pass reports (R53 by hand, R54 app user) against lumen at 54f9637. The verdicts are in
`docs/research/app-use-verdicts.md`.

## What was done

- Built lumen release from 54f9637 (crates unchanged). `scripts/app-user.sh` and `scripts/desktop-check/` taken from fc331c7.
- Setup as in the verdicts doc. Each finding tried once unless its row says more.
- Result: all 28 numbered findings real; 3 new findings (X1-X3) real; 2 false alarms ruled out; 11 shared root causes.

## The split

- R55a: files the fix tasks, one per root cause (X1-X3 too).
- R55b: compares the two reports and judges severity.
- R55c: the page.

## What went wrong

- The first outage of the Test host used `docker stop`, a graceful end, not a cut. That gave X2 instead of the H3 path. The cut was repeated with `docker kill`.
- The first long freeze (27 s) gave the 400 of X3. The repeat at 33 s gave the A7 case instead; X3 was not seen again, so it stays seen once.
- One click on the bitrate switch missed; repeated.

## Pictures

- `half-window-sideways.png`: a half-width lumen window with the desktop turned on its side (H1).
- `paste-hex-codes.png`: a shell on the Test host after Paste as typing; the hex codes run as commands (H2).
- `host-back-still-offline.png`: the Host list with the connect error, and the Host still Offline after it was back (H3, A7).
- `host-forgot-lumen.png`: the 401 message, and the row keeps its green dot after the Host forgot lumen (M5).
- `stats-narrow.png`: the full stats wrapped into a narrow column over the picture (M2, A4).
- `short-window-sheet.png`: the Add a computer sheet at 700x320, title and last button cut off (L6).

## Side effect

All the paired-Client state was in a scratch worktree's own Test host state; it was removed after the run.

## Not verified

- Apollo Hosts (Virtual display, Host commands, clipboard sync, One-time PIN).
- A real (uinput) Host desktop, for H2.
- X1 on other compositors, on X11, and on main.
- A powered-off Host (H3 was a port that refused at once).
- Phones.
- Severity: not judged here; R55b does it.
