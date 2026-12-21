# The two app-use passes compared (R55b)

The by-hand pass (R53) against the app user's first pass (R54), both on lumen at 54f9637 and the Sunshine Test host.
The verdicts come from [app-use-verdicts.md](app-use-verdicts.md). The severity is judged here.

## Is the app user good enough? No

The bar: it found at least the serious problems the by-hand pass found, and at most 1 in 4 of its findings is false.

- **Serious problems: not met.** Of the by-hand pass's four high ones (H1, H2, H3, M5) it found none in full: it missed
  H1, H2 and M5, and saw only the second half of H3.
- **False findings: met.** 0 of 15 were false (its 10 numbered findings, with number 10 counted as six).

It is precise but shallow: what it reports can be trusted, but a pass with no serious finding from it does not mean
there is none.

## Cost

| | By hand (R53) | App user (R54) |
|---|---|---|
| Model | Opus 5.5 | Sonnet 5.5 |
| Minutes, whole session | 18 | 9 |
| Tokens, whole session (input, cache writes, output) | 346,000 | 264,000 |
| Cache reads, not in the line above | 8.8 million | 9.6 million |
| Minutes, as the report says (pass only) | 15 | 7 (10 with brief and report) |
| Tokens, as the report says (before the report) | 305,000 | 241,000 |
| Real findings | 18 | 15 |

The "whole session" lines are counted the same way for both, from the two session logs. The app user took half the time
and about three quarters of the tokens, on a cheaper model. It stopped at 241,000 of its 400,000 tokens.

## Every finding once

Severity: **high** = cannot connect, stuck, wrong input or unreadable picture; **medium** = hides or misstates what
happened, hard to read, or undoes something with no question; **low** = the rest.

The app user's A5 and A10 each hold several problems, so their ids show in more than one row: A5 in three (raw text,
colour, no close button), one problem each. Every problem is listed once.

"Cause right?" is for the cause each report named: H = by hand, A = app user. "None" means the report named no cause.

| Finding | By hand / app user ids | Found by | Severity | Cause right? |
|---|---|---|---|---|
| A tall or half-width window shows the desktop on its side | H1 / - | only by hand | high | H yes |
| Paste as typing runs hex codes as commands on a Linux Host | H2 / - | only by hand | high | H yes |
| A Host restart ends the Stream, and the list stays Offline | H3 / A7 | both (app user: only the list staying Offline) | high | H yes; A none |
| A Host that forgot lumen keeps a green dot and offers no Pair | M5 / - | only by hand | high | H yes |
| Errors show raw library text | M1 / A5 | both | medium | H yes; A none |
| Stats and notices wrap into a narrow column | M2 / A4 | both | medium | H yes (no width set); A half |
| Key combos give no sign with stats off (display, grab, paste) | M3 / A1, A9 | both | medium | H yes; A yes |
| "streaming to someone" after your own Stream | M4 / A8 | both | medium | H yes; A none |
| Forget unpairs on one click | L5 / A3 | both | medium | H none; A none (right line given) |
| A search that finds nothing says nothing | L1 / - | only by hand | low | H yes |
| "Paired with ..." is in the error colour | L2 / A5 | both | low | H yes; A none |
| Some Portrait key combo presses do nothing | L3 / - | only by hand | low | H yes |
| An address saved without pairing is under Found nearby | L4 / - | only by hand | low | H yes |
| Sheets are cut off and do not scroll in a short window | L6 / - | only by hand | low | H yes |
| Esc closes the screen along with its Choice list | L7 / A2 | both | low | H yes; A yes |
| Key combo prefix reads "As in input.toml" | L8 / A10e | both | low | H yes; A none |
| Grey text is faint | L9 / - | only by hand | low | H none |
| Square hover corners; address text at the top of its field | L10 / A10a, A10d | both | low | H yes; A none |
| The Host list message has no close button and stays | - / A5 | only the app user | low | A none |
| Add a computer keeps the old text, and typing appends to it | - / A6 | only the app user | low | A none |
| The Virtual display Choice list touches the card; "Added by address" three times | - / A10b | only the app user | low | A none |
| The bitrate slider has no label | - / A10c | only the app user | low | A none |
| Choice list entries are much smaller than the rest | - / A10f | only the app user | low | A none |

Totals: 23 findings. 10 found by both, 8 only by hand, 5 only by the app user.

Causes, counted per row of the table: by hand named a cause for 16, all right. The app user named one for three (M2 half
right, M3 and L7 right).

**Neither report has** the three problems the verdict run found: X1 (closing the window on Wayland crashes lumen), X2
(an ordinary Host restart ends the Stream with no reconnect) and X3 (a long Host freeze ends it with a 400). Neither
pass looked at lumen's exit status.

## Why the app user missed what only the by-hand pass found

| Missed | Why |
|---|---|
| H1 | It never made the window tall or half-width (its "did not try" list has window resize), and its commands have no step for that. It did see the picture sideways, through the Portrait key combo, and ruled it out as intended without asking how else a person could get there. |
| H2 | It tried Paste as typing only with an empty clipboard. Text in the clipboard is on its "did not try" list, and its commands have no step that fills the clipboard. |
| H3, the Stream half | It froze the Host (paused it) and never restarted it, so the connection was never refused. |
| M5 | It never made the Host forget lumen. Its commands have no step for that. |
| L1 | Its start gives an already paired Host with both searches off, so it saw neither a first start nor a search that finds nothing. |
| L3 | It tried Portrait on and off in the wide window only. |
| L4 | It did not try Save without pairing (on its "did not try" list). |
| L6 | It never made the window short, and has no step for that. |
| L9 | It judged colours by eye and measured no contrast. |

Three causes cover most of it:

1. **It stopped early.** 159,000 tokens were left while H2, L4 and window resize (H1) were on its own "did not try"
   list.
2. **It saw one state of the app and one kind of trouble:** one window size, one already paired Host, one way of the
   Host going away.
3. **lumen's commands for it cannot set those states up** (`scripts/app-user.sh`: no window size, clipboard, Host
   restart or unpair, or empty first start). The by-hand pass built what it needed.

## What was queued

In agent-runner (the app user's brief, for every project):

- F827: the brief keeps the pass going while its cap has room, and tries each thing it listed as not tried before the report.
- F828: the brief names the states and troubles to try: nothing set up, window wide, narrow, tall and short, real content checked at the far end, the other end restarted or refusing or forgetting lumen, and no ruling out before a person's way in is tried.

In lumen (the commands the app user is given): T95, the commands that set up a tall, half-width and short window, clipboard text, Test host restart, stop and start, a Test host that forgets lumen, and a start with no pairing and empty settings.

## Limits

- One pass each, on different models, so how much is the brief and how much the model is not known.
- Severity is one reader's judgement.
- The by-hand pass chose its own steps with the whole token allowance of a task; the app user had a cap of 400,000.
