# R77 app use

## Tried

Desktop, App user (scripts/app-user.sh start, fresh), headless sway, Test host:
- first start, Add by address, Pairing with the PIN, Stream
- everyday task: wrote a shopping list to a file in the Host's terminal and read it back
- drag-selected a line
- window half, then full, mid-Stream
- Paste as typing
- Stats overlay, Cheat sheet
- Input grab with a Key combo and relative pointer moves
- Test host paused (docker pause) a few seconds mid-Stream, and a shorter pause
- Portrait mode on and off
- End Stream
- Settings > Stream page
- scripts/nested-host/window-check.sh

iPhone Simulator, iPhone 18 Pro, app built by scripts/build-ios-linux.sh --simulator, Test host of this worktree on port 28989:
- first start, Add by address with the Soft keyboard
- Pairing, Stream
- Soft keyboard up, typing ls
- turned sideways with the keyboard up, then with it hidden
- turned upright
- Edge menu
- End Stream with its confirm

## Seen

- Desktop: everything behaved. Half window letterboxed. Selection and pointer drawn right. Paste arrived exactly. window-check passed (179 bytes identical).
- Long pause (over 4 s): lumen showed "The Host stopped answering ... reconnecting...", started the Stream again, and typing afterwards worked. Text typed while reconnecting was dropped, which fits the message, so it was not filed.
- Short pause (about 2 s): text typed during it arrived once.
- The Test host's starting folder is not writable. This is a Test host matter, not lumen.
- Simulator: pairing and Stream worked. Upright, the picture moved up above the Keyboard toolbar with the Soft keyboard up.
- Sideways with the keyboard up, the picture slid with the pointer in view.
- After the turn the Dynamic Island covered Esc, and the clock was drawn over the picture. Known Simulator quirk (docs/iphone.md).
- The Add a computer sheet sat half off the screen for about 10 s until the Soft keyboard first appeared. Put down to the Simulator's slow first keyboard; not filed.
- Sideways with the keyboard hidden, the Keyboard toolbar covered the bottom of the Host's picture. Filed as B158. Picture: journal/2026-12-30-R77-app-use/iphone-sideways-toolbar.jpg
- First-start "None yet" card text is cramped. Filed as B159. Picture: journal/2026-12-30-R77-app-use/iphone-none-yet-card.jpg

## Filed

- B158 (normal): sideways iPhone, Keyboard toolbar over the bottom of the Host's picture. Fit the desktop above the toolbar and update docs/ux.md.
- B159 (low): first-start "None yet" text touches the top and bottom of its group card in hosts.rs.

## Tried and failed

- The first Simulator build was killed for low memory (peak 2361 MB). The rerun with CARGO_BUILD_JOBS=4 worked.

## Not verified

- Real iPhone: held by another project's lock. Checked earlier in T196 and T197.
- Android phone: none plugged in.
- macOS and Windows paths, including scripts/everyday-tasks-check.sh, the mac-check read-text.swift and ci.yml. Not run here.
- Apollo test host: not used.
- iPad.
- Sound: the App user has no audio device.
- scripts/nested-host/check.sh: window-check.sh covers the window path.
- Contrast: judged only by eye, on the dark desktop look and the light iPhone look. Not measured.
- Note: the task brief said this project has no [app_user] block. runner.toml does have one, so the App user was used.

## Left in place

Nothing. The Simulator device was deleted and its lock released, the Test hosts were removed, and the App user was stopped.

## Not tried

The task stopped at its token cap.

- Zoom (pinch) and dragging the pointer on the Simulator.
- Disconnect, Wake, Clipboard sync and the Apollo test host.
- A real iPhone, an Android phone, the MacBook Air, Windows and an iPad.
- The spec review of this report was started, but its result was not read.

Tokens: 429k of 400,000
