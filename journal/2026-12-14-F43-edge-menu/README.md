# F43 edge menu

Task F43 built the edge menu of option A in docs/ux.md: a swipe in from the left edge of the phone Stream screen opens a panel with lumen's actions.

## What changed

- `crates/lumen-app/src/shell/touch.rs` has `EdgeSwipe`, the recogniser. A first finger that comes down within 20 points of the left edge is held back from the trackpad. Moving 40 points right, with at least twice as much sideways as up and down, opens the menu, and nothing of that finger reaches the Host.
- Lifting that finger (a tap), moving more than 24 points up, down or left, a second finger, or 300 ms passing hands the held updates to the trackpad, so taps and drags that start at the edge still reach the Host.
- `crates/lumen-app/src/shell/overlay/edge_menu.rs` draws the panel on the left with End Stream, Next display, Stats, Paste as typing and Portrait. A tap on a row runs that action and closes the menu. A tap beside the panel, on the dimmed Stream, closes it.
- `crates/lumen-app/src/shell/mod.rs` wires it in. While the menu is open, touches go to the menu only.
- docs/ux.md (option A files and the built and still-to-build lists), docs/mobile.md (one line on the edge swipe) and GLOSSARY.md (Edge menu) describe it.

## Decisions

- Ctrl+Alt+Del is left out, because the shell cannot send it yet. Input grab and Fullscreen are left out too, as on the ⋯ panel.
- Every action is listed whether or not the person's bindings give it a Key combo.
- The held-back-and-replay design means an edge tap still clicks on the Host. Holding the finger back until it moves 40 points right keeps the trackpad from moving the pointer on a plain swipe-in.
- The menu is modal while open. A tap beside the panel closes it.
- If the menu closes while the swiped finger is still down, the trackpad forgets that finger, so its later movement is not replayed as a drag.

## What failed along the way

None of note.

## Checks run

- `cargo test` for the gate. Tests in `crates/lumen-app/tests/edge_menu.rs` cover the recogniser and the trackpad hand-off. Unit tests in `shell/overlay/edge_menu.rs` cover the list, a tap on a row, and a tap beside the panel.
- Cross-check for iOS and Android with `scripts/check-targets.sh`. It passed.

## Not verified

These need a phone build and a person, so they are left for the by-hand check:

- The edge swipe on a real phone, on iOS or Android.
- iOS's own left-edge back gesture and Android's gesture-navigation back swipe may take the edge first on some setups. Android's system gesture exclusion is not set.
- How the panel looks on a device. It has not been screenshotted there.
