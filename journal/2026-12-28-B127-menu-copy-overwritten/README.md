# B127: Host text copied from a menu is overwritten on return

Result: fixed in `crates/lumen-app/src/clipboard.rs`, and checked live on headless sway. After lumen's window loses
focus and gets it back, both clipboards hold the Host's text. Before the fix, this computer's older text overwrote
it. Still open: text copied on the Host from a menu does not reach this computer while you are away from lumen's
window. It arrives once you come back (B82's limit).

Date: 2026-12-28
Branch: task/B127

## Bug

On Linux Wayland, text copied on an Apollo Host without a Key combo (for example from a menu) was overwritten by
this computer's older text. This happened when lumen's window lost focus and got it back. It was found in T58, check
2 of journal/2026-12-28-T58-apollo-checks/README.md.

## Why B82's check missed it

B82's check copied with Ctrl+C in Notepad. Ctrl+C fetches the Host clipboard while the window still has focus. The
check stopped once wl-paste showed the text. It never copied without a Key combo, and it never came back to the
window to look at the Host clipboard. B44's check (Paste as typing) is unrelated and does not cover this.

## Reproduced before the fix, on main's code

Offline: `cargo test --locked -p lumen-app --test clipboard`, with the new tests and main's `clipboard.rs`: 30
passed, 3 FAILED:

- a_host_text_wayland_dropped_is_put_here_on_return_not_overwritten (left "A", right "B")
- a_menu_copy_after_a_key_combo_copy_is_kept_on_wayland (left "one\ntwo", right "B")
- a_host_text_with_crlf_is_not_sent_back (left "A", right "one\r\ntwo")

Live: the Apollo 0.4.6 test host, headless sway, `LUMEN_LOG=debug scripts/app-user.sh start apollo`, then
`live.sh`. Before the fix, on main: FAILS

```
A sent: Host="A from here 11940" here="A from here 11940"
B copied on the Host: Host="B from the Host 6592" here="A from here 11940"
left the window: Host="B from the Host 6592" here="A from here 11940"
came back: Host="A from here 11940" here="A from here 11940"
```

The log shows set=false on leaving, and set=true 1 to 3 s later on coming back.

## Cause

`fetched()` called `set_text` after focus had left. smithay-clipboard drops that set. But `last_synced` was still
set to B. On focus gain, the local A differed from `last_synced` B, so A was sent to the Host and overwrote B.

## Fix

In `crates/lumen-app/src/clipboard.rs`, `ClipboardSync` now tracks three things:

- `focused`
- `last_local`, the local text as last known
- `unplaced`, a Host text set while the window had no focus, and that did not read back as the local text

On focus gain, when the local text is still `last_local` and there is an `unplaced` text, lumen puts that text here
and sends nothing. When the person copied something else here meanwhile, that is sent as before.

Comparisons ignore CRLF and LF (`same_text`). A Windows Host's text has CRLF, and smithay-clipboard reads it back
with LF. Without this, a multi-line text counts as new and goes back to the Host.

## What failed on the way

The first fix passed the offline tests and FAILED the live check. It took "the local clipboard can be read" to mean
"the text landed". Temporary logging (lengths only, removed again) showed that the clipboard reads fine without
focus (local=Some(16), focused=false), while the set is still dropped. egui-winit 0.38 falls back to arboard for
reading, not for setting. So the second
version went by focus only. The fake clipboard in the tests runs both ways:
readable and not readable without focus.

The spec review then found a regression in that second version. On X11, Windows and macOS a set without focus does
land. If the person then copied the same old text here again, coming back replaced it with the Host's text. Now lumen
reads the clipboard back after setting it without focus: when the Host's text is there, it landed, and nothing is
put again. New test: the_old_text_copied_here_again_wins_where_the_host_text_landed. The live check was run again on
this final version (below).

## After the fix

`live.sh`, on the second version:

```
A sent: Host="A from here 25475" here="A from here 25475"
B copied on the Host: Host="B from the Host 8509" here="A from here 25475"
left the window: Host="B from the Host 8509" here="A from here 25475"
came back: Host="B from the Host 8509" here="B from the Host 8509"
```

While away, this computer still holds A, as expected. Left again and came back again: the same, B on both sides.
It also passes with the two-line CRLF text "line one Grüße\r\nline two".

`repeat.sh`: 25 of 25 rounds right. It was run to look for a race between lumen and smithay-clipboard learning of
the focus. Each round also sends a new local text A, so copying here still reaches the Host.

Final version (with the read back), first run: one row of `live.sh` was wrong and `repeat.sh` gave 19 of 20. lumen's
log had no send beyond the one for each text copied here, so it overwrote nothing. The scripts used fixed waits, and
the probe window on the Host starts late after the VM boots, so the Host did not hold B yet when lumen fetched. This
is the likely cause, not proven for the one wrong round. The scripts now wait until the Host holds B. Run again on
the final version: `live.sh` right with one line and with the two-line CRLF text, and `repeat.sh` 40 of 40.

Offline, final version: 34 passed in `clipboard.rs`, 8 in `permissions.rs`.

## Known limits

- Text copied on the Host from a menu still does not reach this computer while you are away from lumen's window. It
  arrives once you come back (B82's limit). Filed as B130.
- If the person copies the very same old text here again while away, on Wayland, it counts as unchanged, and the Host's text wins.
- If the local clipboard is empty or holds no text (an image) when you come back, the Host's text is not put here, so
  a copied image is not replaced. Nothing is sent to the Host either, so its text is not lost.
- If the Host refuses this Client setting its clipboard, coming back still does
  nothing: the Host's text is not put here, and not overwritten.

## Not verified

- A real desktop session on GNOME or KDE. Only headless sway was used. The case where the clipboard is not readable
  without focus is covered by the offline test only.
  KWin is installed on this desktop, so an agent can run it nested: filed as T186. GNOME is not
  installed here.
- X11, Windows, macOS, iOS and Android, live. There, a set without focus lands, and the offline tests cover that path.

## Scripts in this folder

- `live.sh`: the live check, run with a Stream open (see "After the fix").
- `repeat.sh`: `live.sh`'s round, N times (default 20).

## Put back

lumen-app-user unpaired, Apollo's sunshine.conf restored and the probe removed (`apollo.sh` teardown), windows-vm
stopped.
