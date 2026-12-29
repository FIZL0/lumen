# T96: the Apollo test host refusing input, checked live

Result: passed, on 2026-12-28. A Client that Apollo's owner has refused keyboard, mouse, touch or clipboard gets lumen's notice "The Host does not let this device use: ..." (Host permissions, F61). Refused keys, clicks and clipboard text did not reach the Host; refused touch was not tried (see Not verified). No product code changed.

History: on 2026-12-21 this check could not run. The Apollo test host was then on the T490, which was offline, so `scripts/apollo-host/up.sh` could not start it. T116 moved the Apollo test host to this desktop's Windows VM, and the check ran there on 2026-12-28.

## What was run

- Host: the Apollo 0.4.6 test host, started with `scripts/apollo-host/up.sh`. The Windows side was read by the probe window of journal/2026-12-28-T58-apollo-checks/apollo.sh (setup, state, setclip, teardown).
- Client: a release build of this branch, started with `LUMEN_LOG=debug scripts/app-user.sh start apollo` in a headless sway (Wayland, 1920x1080).
- `perm.sh NAME MASK` sets a Client's permission bitmask through Apollo's web API (`/api/clients/update`).
- `round.sh NAME MASK` runs one Stream with that bitmask. It types, clicks, copies both ways and does Paste as typing, then prints what Windows got.

## Rounds

| Permissions (mask) | Line lumen said | Keys reached Windows | Clicks reached Windows | Clipboard to Host | Clipboard from Host | Paste as typing |
|---|---|---|---|---|---|---|
| all, 0x71f1f00 (control) | none | yes | yes | yes | yes | typed |
| none but list, view, launch, 0x7000000 | "The Host does not let this device use: keyboard, mouse, touch, clipboard" | no | no | no | no | not typed: "Cannot type the clipboard: the Host does not let this device use the keyboard" |
| no keyboard, 0x71f0f00 | "...: keyboard" | no | yes | yes | yes | not typed |
| no mouse, 0x71f1700 | "...: mouse" | yes | no | yes | yes | typed |
| no clipboard set, 0x71e1f00 | "...: clipboard (to the Host)" | yes | yes | no | yes | typed |
| no clipboard read, 0x71d1f00 | "...: clipboard (from the Host)" | yes | yes | yes | no | typed |

The control round had no line. Its two clicks counted as one, since they were quick enough to be a double click. `round.sh` now waits between clicks.

A new Client gets list and view only (0x3000000). It starts no Stream. Lumen shows "Cannot Connect to ...: The computer has not allowed this device to start a Stream", and says to turn on Launch Apps for it in Apollo's PIN page. The older journal guessed that such a Client could stream with input refused. That was wrong: launch is refused, so the Stream gets 403.

In the refused directions lumen's log showed no clipboard request at all.

## Pictures

- `notice.jpg`: the notice on the nothing-allowed Stream. It was on screen from connecting until about 5 to 6 s later (seen in 7 screenshots about 0.9 s apart; the first two came before the picture). The first screenshots, 7 s after connecting, were too late for it, so a burst was taken. `round.sh` now takes its picture after 4 s; it was not run again with that. The text in the Windows box is left over from the round before: this Stream typed nothing.
- `cheat-sheet.jpg`: with Ctrl+Alt+Shift held in the nothing-allowed round, Type the clipboard and Send Ctrl+Alt+Del are greyed, the notice line shows, and no Host commands are listed. The control round lists one Host command, "Bubbles".
- `paste-as-typing.jpg`: the refused Paste as typing.
- `default-permissions.jpg`: the dialog for a new Client with list and view only.

For the other rounds the notice line was read in lumen's log. It was also read in each round's cheat sheet picture (not kept here).

## Put back

The Client was unpaired. The probe and its scheduled task were removed. `sunshine.conf` was put back. The Windows VM was stopped.

## Not verified

- Refused touch. The headless session has no touch device. The line names touch, but touch input being dropped was not seen.
- The Edge menu and More keys on a phone against a refusing Host.
- Clicking the permissions in Apollo's web page. They were set through its API.
- A permission changed during a Stream. Lumen reads it at connect only.
- The Send Ctrl+Alt+Del key combo with the keyboard refused. It was not pressed.
