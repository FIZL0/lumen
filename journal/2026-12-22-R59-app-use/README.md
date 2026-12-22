# R59 app use after 312 landed changes

Used the app through scripts/app-user.sh (headless sway, Test host).

## Tried and seen
- `start`: built and opened lumen. Host list showed "lumen-test-host" (online dot, "Added by address"), Found nearby empty message, Look again, Add by address. Fine.
- Everyday task: opened the Test host, a terminal Stream came up in about 6 s with a hint "Hold Ctrl+Alt+Shift to see the Key combos". Typed `echo hello from lumen` + Enter: the Host ran it and the output came back in the picture.
- Held Ctrl+Alt+Shift: the Key combos cheat sheet listed Z, X, Q, N, S, V, Delete, R, F with readable text, inside the window.
- Ctrl+Alt+Shift+Q ended the Stream and returned to the Host list. Settings opened (Display, Quality, Input incl. Key combo prefix and Host key combos, Sound and clipboard, Finding computers): laid out cleanly, no clipped text.
- Nothing wrong found, so nothing filed.

## Not verified
- The Edge menu, its Option icons (edge_menu.rs, icons.rs) and the phone keyboard (mobile_keys.rs, phone_keyboard.rs): they are touch/phone-only and the desktop rig has no touch input. Covered by T110 on the iPhone.
- scripts/install-linux.sh, android-reopen-check.sh, README package lists: need an install target / Android phone; T111 covered the README lists.
