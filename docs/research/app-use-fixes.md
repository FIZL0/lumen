# App-use fixes (R55a)

One fix task per root cause, filed from the verdicts in [app-use-verdicts.md](app-use-verdicts.md), with the finding ids each one closes.
Priority rule: high = cannot connect, stuck, wrong input or unreadable; later = parked for a person (`--pri later`).

| Finding | Task | Priority | In short |
|---|---|---|---|
| H1 | B43 | high | Desktop window that is tall or half-width shows the picture turned 90 degrees |
| H2 | B44 | high | Paste as typing sends hex codes to a Linux Sunshine Host; send key presses for US-layout characters |
| H3 | B45 | high | Host list stays Offline after a lost Stream on desktop; it looks again by itself |
| A7 | B45 | high | Same as H3, second half: Wake text says Tap Look again on a desktop |
| M1 | B49 | later | Raw connection errors; say it in plain words and name the address |
| A5 (raw text) | B49 | later | Same as M1 for the Host list message |
| M2 | B52 | later | Stats overlay wraps words narrow; give it a fixed width |
| A4 | B52 | later | Same as M2 |
| M3 | B53 | later | Feedback hidden with stats off; show messages for display, grab and paste |
| A1 | B53 | later | Display switch message hidden with stats off (part of M3) |
| A9 | B53 | later | Input grab on and off sets no message (part of M3) |
| M4 | B54 | later | "streaming to someone" after a Stream you ended |
| A8 | B54 | later | Same as M4 |
| M5 | B48 | high | Host that forgot lumen keeps a green dot; say so and offer Pair |
| L1 | F64b | already fixed | "No computers found nearby" text added on main (commit 2d774b7) |
| L2 | B50 | later | "Paired with ..." shown in the error colour; give it success colour |
| A5 (colour) | B50 | later | Same as L2 |
| A5 (close button) | B51 | later | Host list message has no close button; after F64d |
| L3 | B59 | later | Portrait key combo press does nothing when the shown picture already matches; after B43 |
| L4 | B60 | later | Address saved without pairing listed under Found nearby |
| L5 | B56 | later | Forget unpairs on one click; add a confirm |
| A3 | B56 | later | Same as L5 |
| L6 | B61 | later | Add a computer and Host details cut off and unscrollable in a short window |
| L7 | B55 | later | Esc closes the choice list and the sheet together in Host details |
| A2 | B55 | later | Same as L7 |
| L8 | B58 | later | Key combo prefix row reads "As in input.toml"; show the prefix and explain Input grab |
| A10e | B58 | later | Same as L8 |
| L9 | B62 | later | Grey text below 4.5:1 contrast on rows and section titles |
| L10 (highlight) | F64a | already fixed | Square hover corners; fixed on main by the iOS 5 kit (kit commit 25cef8b) |
| A10a | F64a | already fixed | Same as L10 highlight |
| L10 (address) | B57 | later | Address text sits at the top of its field; centre it |
| A10d | B57 | later | Same as L10 address |
| A6 | B63 | later | Add a computer keeps old address after Esc or a failed Pair; no Cancel button |
| A10b | B64 | later | Virtual display choice list touches the card edge; Added by address shown three times |
| A10c | B65 | later | Bitrate slider has no label when Automatic bitrate is off |
| A10f | B66 | later | Host details choice list entries much smaller than the rest of the UI |
| X1 | B67 | later | Closing the window on Wayland crashes lumen (SIGSEGV); drop the clipboard before exit |
| X2 | B46 | high | Ordinary Host restart during a Stream ends it with no reconnect; trace first |
| X3 | B47 | high | Host freeze over about 9 s ends the Stream with 400 on launch; resume instead |

Note: L1 and the hover highlight (A10a) were already fixed on main, so they have no new task. No finding was a false alarm or not reproduced.
