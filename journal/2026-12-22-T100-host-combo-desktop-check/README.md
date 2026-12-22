# T100 journal: Host key combos in the desktop check

Result: passed for the Wayland Stream of `scripts/desktop-check.sh`. The Host's debug log showed the Host key combo Super+D go down and up in order, with no stray key and nothing left held.

Goal: have the headless desktop check press a Host key combo (F69) from the Cheat sheet, so the window's key handling (shell/stream_input.rs) is checked without a person.

## What was done

- `scripts/desktop-check.sh`, first (Wayland) Stream: the check's lumen.toml gets a `[[settings.host_combos]]` with `keys = "Super+D"`. A virtual keyboard fed step by step (started and ready before the prefix goes down) holds the prefix Ctrl+Alt+Shift; 1.5 s later a screenshot (target/desktop-check/sheet.png) shows the Cheat sheet, and its text, read back with tesseract, must hold a row "0 Super+D" under "Host key combos". Then 0 is pressed with the prefix held.
- The script's `need` list now includes tesseract.
- Three full runs (the last with the review fixes): 51 pass lines each, exit 0.
- docs/checks.md: the desktop group has a new F69 line and a T100 run line.

## What was seen

- The Host's debug log showed Super down, D down, D up, Super up, once each and in that order.
- No 0 key reached the Host.
- Every key that went down came up, so nothing was left held.
- The prefix keys Ctrl, Alt and Shift reach the Host and are released before the combo, as for other Key combos.

## What failed

- A first draft of the digit check matched any lone 0 anywhere on the screen, so the date on the Host's terminal could match. It is tightened to the row "0 Super+D" within three lines under "Host key combos".
- The first draft started a one-shot `vkbd.py` in the background and took the screenshot 1.8 s later; the spec review pointed out that `uv run` start-up eats into that, so a slow start could miss the sheet. It now uses one keyboard started (and ready) first and fed steps through a pipe.

## Not verified

- Host key combos under Xwayland and Xvfb: the combo step was not added there, since the brief asked for the Wayland Stream's window handling.
- The person's own Hyprland: the check runs in headless sway.
