# T164: Input grab under Hyprland, checked with the person's own shortcuts

Passed: on 2026-12-27, three full runs of `scripts/hyprland-check.sh`, 18 pass lines each, exit 0. With no Stream, Super+T, Alt+Tab, Super+Tab, Super+Esc and the release-of-Super shortcut fire. With Input grab Always, none fires and the Host gets A, Super, T with Super, Tab with Alt, Tab with Super and Esc with Super. After Ctrl+Alt+Shift+Z turns grab off, all of them fire again. No lumen code changed.

## Task

T75 could check Input grab only under sway, not under the person's own Hyprland. Run the Hyprland part of the desktop group: in a Stream with Input grab on, Super and Alt+Tab reach the Host and Hyprland does not act on them.

## What was done

- `scripts/hyprland-check.sh` runs a private copy of the installed Hyprland 0.57.2. It runs inside a bwrap box (read-only disk, no input devices, no session bus, no runtime folder of the person's), inside a KWin with only a virtual screen. Nothing opens on the person's screen and no key reaches their session.
- It loads the person's real Hyprland config through `scripts/desktop-check/hyprland.lua`. Every shortcut keeps its flags but only writes down that it fired.
- The script first checks that the shortcuts fire with no Stream, so their silence later means something. Then it builds lumen, starts a Test host of its own, pairs a fresh Client identity, and opens a Stream with Input grab Always. The keys are sent by a virtual keyboard, and the Host's debug log must show each key.
- Last, it turns Input grab off with its Key combo and checks that the shortcuts fire again.
- Logs and a screenshot go to `target/hyprland-check/`.

## What failed first

- Hyprland nested in headless sway 1.12 failed: sway offers xdg_wm_base version 5, and Hyprland's aquamarine 0.16 asks for 6.
- Hyprland with no parent compositor and no seat failed with "no allocator available".
- A long runtime folder path failed: Hyprland's socket path must fit in 108 bytes.
- One later run was cut off by a 180 s limit before the Stream: Docker's image build for the Test host stalled about two minutes while other work used Docker. It left its run folder behind, so the script now waits for its programs to end before it deletes the folder.

The KWin virtual-screen setup is what worked.

## Not verified

- The running session itself with a real keyboard. That would type into the person's live desktop. The private copy runs the same program and config, and the keys came from a virtual keyboard.
- Hyprland's own Xwayland window.
- Shortcuts with dont_inhibit. The person's config has one on Right Super, which acts only when Moonlight's window has focus and by design fires despite any grab. It was not pressed.
