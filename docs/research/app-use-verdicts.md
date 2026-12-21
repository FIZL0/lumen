# App-use verdicts (R55)

Checks of the R53 by-hand report and the R54 app-user first pass, run against lumen at 54f9637.

**For the fix tasks (R55a):** every finding is marked real, so each needs a fix task. X1-X3 are
real too, though neither report has them.
Several findings share one root cause (list below), so one fix can close more than one. main has changed since
54f9637 (the Host list look, a spinner in the stats overlay, more), so a fix task must first check main. On main
at bf3365f, `clipboard.rs` still sends all text as Unicode packets, and `portrait.rs` still exempts phones only
(read, not run).

## Shared root causes

- Lost Stream leaves the Host list wrong: H3 = A7 (X2 and X3 close by).
- Raw library errors in messages: M1 = A5 (its raw text).
- "Paired with ..." in the warning colour: L2 = A5 (its colour). Another cause than M1.
- Stats overlay too narrow: M2 = A4.
- Feedback hidden with stats off, or never shown: M3 = A1 = A9.
- "streaming to someone" after a Stream you ended: M4 = A8.
- Esc closes the screen with a choice list open: L7 = A2.
- Forget acts at once: L5 = A3.
- Square hover highlight: L10 (first half) = A10a.
- Address text at the top of its field: L10 (second half) = A10d. Another cause than the highlight.
- Prefix label: L8 = A10e.

Alone: H1, H2, M5, L1, L3, L4, L6, L9 (by hand only); A6, A10b, A10c, A10f, and A5's missing close button
(app user only).

## Verdict words

- **real**: seen again in this run, and the claim holds. A narrower part is said in its row.
- **false alarm**: the claim is wrong.
- **not reproduced**: tried, not seen.
- **not verified**: not tried (see the end).

The reports call the Settings list a "dropdown"; the glossary's name is **Choice list**.

## How it was tried

- Built release from 54f9637; crates unchanged. `scripts/app-user.sh` and `scripts/desktop-check/` taken from fc331c7.
- Headless sway, 1920x1080, tiling.
- Sunshine Test host: Sunshine 2026.1210.45446 (commit 3c65730), software H.264, XTest input (no /dev/uinput).
- lumen in a network namespace that reaches only the Test host's ports.
- foot beside lumen for half-width windows; wl-copy for the clipboard.
- Each finding tried once unless its row says more.

## Summary

- 28 numbered findings (18 by hand, 10 app user; A10 split into a-f in the rows): **28 real**. No false alarm, none not reproduced.
- 3 new findings, X1-X3: **real**.
- 2 false alarms from the reports ruled out.
- 11 shared root causes (above).

## Findings

| ID | Verdict | How tried | What was seen | Named cause right? |
|---|---|---|---|---|
| H1 | real | foot beside lumen, a half-width (960x1080) window; then a fresh connect in that window | Picture turned 90 deg; text runs top to bottom; same on the fresh connect ([picture](../../journal/2026-12-21-R55-app-use-verdicts/half-window-sideways.png)) | Yes: `portrait.rs` `shown_orientation` exempts only `phone` |
| H2 | real | `echo pasted` through Paste as typing into a shell on the Test host | Typed as hex codes (65, 63, 68, ...), each run as a command: "sh: 1: 65: not found". Seen once ([picture](../../journal/2026-12-21-R55-app-use-verdicts/paste-hex-codes.png)) | Yes. Sunshine's libvirtualhid (`uhid_backend.cpp`) types each character as Ctrl+Shift+U, the hex digits, then Enter. Read at its current default branch, not the pinned version. GTK apps that know Ctrl+Shift+U were not tried |
| H3 | real | Test host killed, left down about 6 s, then started; list looked at 9 s after that. Another run looked 15 s after the Host answered | List after about 4 s of silence, with "launch: could not reach the Host ... Connection reset by peer (os error 104)". At both looks the row still said "Offline · can be woken". A click sent Wake. Look again fixes it ([picture](../../journal/2026-12-21-R55-app-use-verdicts/host-back-still-offline.png)) | Yes: `session.rs` `after`: Ended(Err) ends the Stream; only Dropped restarts it. The repeated look is iOS only |
| M1 | real | Add a computer: a name that does not exist; a wrong port | Raw DNS error, and "tcp connect error: Connection refused (os error 111)". Address not named; sheet closed | Yes: the transport error is passed through (`lumen-proto` `http.rs`) and shown as is |
| M2 | real | Stats on, cycled to one line, more, off; reconnect notice after a freeze | "One line" takes 6 lines, about 175 px wide. Reconnect notice breaks as "reconnectin / g..." ([picture](../../journal/2026-12-21-R55-app-use-verdicts/stats-narrow.png)) | Yes that no width is set (`stats.rs`). Why: egui's Area lays out at last frame's size, so text wraps at the first short text's width. From egui 0.38 `area.rs`; not proven by a fix |
| M3 | real | Input grab on and off; Next Host display; paste with an empty clipboard. Screenshots 0.4-0.7 s later. With stats on, "This Host cannot switch displays" shows and stays | Nothing on screen. The paste reason is only in the log | Yes: messages are drawn only with stats on (`stats.rs` `overlay_lines`); the paste reason goes to the log only; Input grab sets no message |
| M4 | real | Closed the window during a Stream and restarted lumen; also after a lost Stream | "streaming to someone" with nobody streaming. Connecting still works | Yes: closing leaves the Host's app running on purpose; every busy Host gets the label (`hosts.rs`, `http.rs`) |
| M5 | real | The Test host forgot lumen (all Clients unpaired); Host details opened | "the Host refused the request: 401 The client is not authorized. Certificate verification failed." The row keeps its green dot. Details offer Connect, Forget, Close ([picture](../../journal/2026-12-21-R55-app-use-verdicts/host-forgot-lumen.png)) | Yes: the row goes by the saved `paired` flag, which a 401 does not clear. Nothing in lumen-app acts on the 401 |
| L1 | real | Look again with Local network search on and Tailscale search off (so no real Host was asked) | "Looking on the local network and Tailscale…", then only "Look again"; no word that nothing was found | Yes: `hosts.rs`, Found nearby group |
| L2 | real | Right PIN; Pairing done | "Paired with ..." in the orange of errors | Yes: one warning style in `look.rs` |
| L3 | real | Portrait key combo: Off in a tall window made wide; Always in a wide window made tall | Some presses do nothing | Yes: `toggled` returns to the setting without comparing what is shown (`portrait.rs`) |
| L4 | real | Saved an unpaired, offline address (Save without pairing) | Listed under Found nearby | Yes: the list is split by `paired` |
| L5 | real | Forget, one click (once) | Unpaired at once; no question, no undo (also A3) | None named by the report. Code: Forget acts at once, with no confirm step (`hosts.rs`) |
| L6 | real | Add a computer and Host details at 700x320; wheel | Title and last button cut off; wheel does not scroll ([picture](../../journal/2026-12-21-R55-app-use-verdicts/short-window-sheet.png)). The shorter sheet of an unpaired, offline Host just fits | Yes: no scroll area, on purpose per a comment (`look.rs`) |
| L7 | real | Esc with a choice list open, in Settings and in Host details | One Esc closes the choice list and the screen with it (also A2) | Yes: `back_pressed` reads Escape without asking whether a popup is open (`look.rs`) |
| L8 | real | Settings, Key combo prefix row | Reads "As in input.toml". The prefix is not shown; Input grab has no explanation there (also A10e) | Yes: the text in `settings.rs` |
| L9 | real | Pixel sampling of grey text on rows and section titles | About 2.5:1 on rows, 2.8:1 on section titles (4.5:1 is the usual minimum) | No cause named; numbers only |
| L10 | real | Hover on list rows; the address field | Square highlight corners over rounded rows; address text at the top of its field (also A10a, A10d) | Yes: highlight fill has radius 0 (`look.rs`); address field has min_size and no vertical centring (`hosts.rs`) |
| A1 | real (= M3, display part) | Ctrl+Alt+Shift+N on a Host that cannot switch displays, stats off, then on | Nothing with stats off. With stats on, "This Host cannot switch displays" stays | Yes. From code: "System keys stay local" and "Could not get the Host's displays" are hidden too. "Turning to portrait..." only applies to a Host that can turn its display, so Sunshine never shows it |
| A2 | real (= L7) | Esc with the Virtual display choice list open in Host details; Esc with Resolution open in Settings | One Esc closed the list and the screen | Yes: the report's "likely cause" is right |
| A3 | real (= L5) | Forget in Host details, one click | Unpaired at once; no question | None named; the report gives the right line (`hosts.rs:402`) |
| A4 | real (= M2) | Stats cycled to full | Up to 11 short lines over the top-left of the picture; phrases break ("0 audio / lost") ([picture](../../journal/2026-12-21-R55-app-use-verdicts/stats-narrow.png)) | Half: no fixed width is right, but the width is last frame's, not the default |
| A5 | real (= M1 + L2, plus) | Bad addresses; a Host that does not answer | Raw errors ("invalid IPv4 address" also seen; "did not answer within 20s", shown as "resume:"). No close button. The message stayed 15 s, through Settings, until the next action | None named by the report. Code: raw errors as M1, colour as L2; `look::banner` draws only text, and the message is cleared only by the next list action (`shell/mod.rs` `hosts_action`) |
| A6 | real | Add a computer: Esc with text, then a new name typed | Old text kept after Esc and after a failed Pair. Typing appended, making a bad address. No Cancel or Close button | No cause named by the report. Code: `address` is cleared only by Save without pairing |
| A7 | real (= H3, second half) | Host back after a 33 s freeze (12 s watched); after a restart (15 s watched) | Still Offline until Look again. The Wake message says "Tap Look again" on a desktop | None named by the report. Code: the list looks for Hosts again by itself on iOS only (`look_again`, `shell/mod.rs:356`) |
| A8 | real (= M4) | Look again after the outage above | "streaming to someone" | None named by the report. Code: as M4 |
| A9 | real (= M3, Input grab part) | Ctrl+Alt+Shift+Z; screenshot 0.4 s later | No sign of grab on or off | Yes: `set_grab` sets no message |
| A10a | real (= L10) | Hover on a list row | Square corners over the rounded card | None named by the report. Code: as L10 |
| A10b | real | Virtual display choice list in Host details | Touches the card's bottom edge; "Added by address" shown three times | No cause named |
| A10c | real | Settings: Automatic bitrate switched off | Slider has no label | No cause named |
| A10d | real (= L10) | The address field | Text at the top of the box | None named by the report. Code: as L10 |
| A10e | real (= L8) | Settings, Key combo prefix | "As in input.toml" | None named by the report. Code: as L8 |
| A10f | real | Choice list entries | Entries much smaller than the rest of the UI | No cause named |

## Seen here, in neither report

| ID | Verdict | How tried and seen | Cause |
|---|---|---|---|
| X1 | real (new) | Closed the window on Wayland, headless sway: during a Stream (twice) and from the Host list (once). 3 of 3. lumen crashes each time (SIGSEGV, exit 139). The window closes as normal; a crash report is left. Core dump: smithay-clipboard 0.7.3's worker thread destroys a Wayland object (`wl_proxy_destroy`) while LumenApp drops its clipboard after `run_app` returns. Same crate version on main | Likely, not proven: the Wayland connection is already gone when the clipboard drops (read from the stack; no fix tried). Neither report checked the exit status. Only seen in headless sway |
| X2 | real (new) | Host stopped the ordinary way (SIGTERM, as a service restart does) during a Stream. Seen once. Ends at once with "the Host ended the Stream: Graceful"; no reconnect, so H3 also hits a 1 s ordinary restart. By hand, step 23 came back by itself after a 1 s restart, but how that one was stopped is not in the report | Not traced |
| X3 | real (new) | Host frozen longer than about 9 s, then back. Seen once, after a 27 s freeze. Stream ends with "launch: the Host refused the request: 400 An app is already running on this host" | From code (`session.rs`, around lines 353-372): the fresh serverinfo times out after 5 s; lumen falls back to the serverinfo from connect time, which says nothing runs, so it sends launch instead of resume |

## False alarms the reports ruled out

- **Send Ctrl+Alt+Del "Not built yet"** (a comment in `shell/mod.rs`): ruled out. The Host got Ctrl, Alt and Delete (key codes A2, A4, 2E in its debug log). This agrees with the app user.
- **"Portrait showed the picture sideways: intended"** (app user): right for the Portrait key combo on a Sunshine Host, which cannot turn its display. But the same turning happens unasked in a tall window; that is H1, real.

## Not verified

- Apollo Hosts (Virtual display, Host commands, clipboard sync, One-time PIN).
- A real (uinput) Host desktop, for H2.
- X1 on other compositors, on X11, and on main.
- A powered-off Host (H3 was a port that refused at once).
- Phones.
- Severity: not judged here; R55b does it.
