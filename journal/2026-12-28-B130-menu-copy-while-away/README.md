# B130: Host text copied from a menu does not reach this Client while away

Result: fixed in `crates/lumen-app/src/clipboard.rs`, and checked live on headless sway with the Apollo 0.4.6 test
host. On Linux Wayland, text copied on the Host without a Key combo now reaches this computer's clipboard while
lumen's window has no focus, where the compositor has the data-control protocol. Before the fix, it arrived only
once you came back to the window (B127's limit).

Date: 2026-12-28
Branch: task/B130

## Bug

On Linux Wayland, text copied on an Apollo Host without a Key combo (for example from a menu) did not reach this
computer's clipboard while lumen's window had lost focus. It arrived only after you came back to the window. This
is the limit B127 left open, filed here as B130.

## Why B127's check did not cover it

It was B127's known limit, filed as this task; not a miss. B127's live check showed it in its 'left the window' line,
and passed on the lines after coming back.

## Cause

egui-winit sets the clipboard only through smithay-clipboard on Wayland, and smithay-clipboard drops a set made
without focus. So the Host's text was dropped while away, and B127's put-on-return was the only thing that placed
it.

## Reproduced before the fix, on main's code

Live: the Apollo 0.4.6 test host, headless sway, `LUMEN_LOG=debug scripts/app-user.sh start apollo`, T58's
`apollo.sh setup`, a Stream opened, then `journal/2026-12-28-B127-menu-copy-overwritten/live.sh`. Before the fix, on
main: FAILS at 'left the window'.

```
A sent: Host="A from here 32763" here="A from here 32763"
B copied on the Host: Host="B from the Host 28295" here="A from here 32763"
left the window: Host="B from the Host 28295" here="A from here 32763"
came back: Host="B from the Host 28295" here="B from the Host 28295"
left again: Host="B from the Host 28295" here="B from the Host 28295"
came back again: Host="B from the Host 28295" here="B from the Host 28295"
```

The new offline test uses the new trait method, so it
does not compile on main's code. The live check is the before/after proof.

## Fix

In `crates/lumen-app/src/clipboard.rs`:

- New method `Clipboard::set_text_unfocused`. Its default does the same as `set_text`.
- `ClipboardSync::fetched` calls it when the window has no focus.
- On Linux with `WAYLAND_DISPLAY` set, it sets the text through the compositor's data-control protocol (ext or wlr),
  with the crate wl-clipboard-rs, on a connection of its own. A thread serves the text until something else is
  copied.
- When that fails (no such protocol), it falls back to the old path, so B127's put-on-return still applies.
- X11, Windows, macOS, iOS and Android set the clipboard as before.
- A text copied here after focus left and before the Host's reply is kept, on every system, and goes to the Host on
  return. Not when the Host refuses texts from this Client: then the Host's text is put here, as before.

The spec review found the last point (the first version replaced such a text on Wayland, where the late set used to be
dropped), and that reading back right after the set could be too early. Now a set that data-control took counts as
landed, without reading back. The live checks were run again after both changes.

Decision: wl-clipboard-rs directly, not arboard as the task suggested. It is the crate that arboard's Wayland backend
is built on, and it was already in Cargo.lock; only lumen-app's dependency line is new. arboard silently falls back
to X11 when the protocol is missing, and lumen could not tell.

## After the fix

`live.sh`, on the final version:

```
A sent: Host="A from here 6689" here="A from here 6689"
B copied on the Host: Host="B from the Host 16995" here="A from here 6689"
left the window: Host="B from the Host 16995" here="B from the Host 16995"
came back: Host="B from the Host 16995" here="B from the Host 16995"
left again: Host="B from the Host 16995" here="B from the Host 16995"
came back again: Host="B from the Host 16995" here="B from the Host 16995"
```

It also passes with the two-line CRLF text
"line one Grüße\r\nline two".

`repeat.sh` (B127's script): 20 of 20 rounds right.

Offline: the new test `a_menu_copy_is_here_while_away_where_wayland_can_set_without_focus` in
`crates/lumen-app/tests/clipboard.rs`, and
`a_text_copied_here_before_the_late_reply_is_kept` and `a_host_text_still_lands_where_the_host_takes_none_from_here`:
37 passed in that file. `scripts/check-targets.sh` (Linux, iOS, Android,
Windows and macOS cross-checks) passed.

## Known limits

- Where the compositor has no data-control protocol, the text still arrives only on return.
- The text is served by lumen, so it leaves the clipboard when lumen quits, unless a clipboard manager keeps it.
  This follows from how Wayland clipboards work; not tested.

## Not verified

- KDE (KWin): filed already as T186, which waits for B130.
- A compositor without the data-control protocol, live: GNOME is not installed here, and no such compositor is on
  this machine. Only the offline tests cover that fallback.
- X11, Windows, macOS, iOS and Android, live: the set is unchanged there; keeping a text copied
  here before the late reply is covered offline only.

## Put back

lumen-app-user unpaired, Apollo's sunshine.conf restored and the probe removed (`apollo.sh` teardown), windows-vm
stopped.
