# R63 app use after 25 landed changes

The brief said runner.toml had no [app_user] block; it does (scripts/app-user.sh), so I ran the app.

## Tried
- start: lumen opens, Test host listed with green dot, "Found nearby" empty state reads fine.
- Opened the host row: the stream started straight away (Desktop app); shell showed in the picture.
- Typed `echo hello from lumen` + Enter: appeared and ran on the host.
- Ctrl+V in the stream sent a literal ^V to the host's xterm (xterm has no Ctrl+V paste; expected).
- Ctrl+Alt+Shift held: key-combo help overlay shows. Ctrl+Alt+Shift+V ("Type the clipboard") typed the clipboard text "pasted text" into the host. Works.
- Ctrl+Alt+Shift+Q ended the stream, back on the Host list.
- Host "..." menu: Found by, Address, Virtual display, App (Desktop (default)), Connect/Forget/Close. App picker lists the one app.

## Seen
Nothing broken. Cosmetic only: the App drop-down popup uses a much smaller font than the dialog.
Nothing filed (the small popup font is a taste call, not a defect).

## Not verified
- Host-to-client clipboard copy, multi-app lists (Test host has one app), Apollo-specific paths, audio, Android/iOS changes (build files): out of reach of the headless desktop app user.
