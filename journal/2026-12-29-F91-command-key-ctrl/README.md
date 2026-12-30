# F91 Command key sends

## Result

Done: a setting, Command key sends, is Super (the default) or Ctrl. With Ctrl, Cmd+C and Cmd+V copy and paste on a
Linux or Windows Host. Checked in the iPad Pro 13 Simulator (iPadOS 27.2) by key packets and a terminal; not on a real
Mac, iPad or iPhone.

## What changed

- Setting `command_key = "super" | "ctrl"` in lumen.toml; type `CommandChoice` in `crates/lumen-app/src/more_settings.rs`.
  It is shown only on macOS and iOS/iPadOS.
- Mac: the mapping is in lumen-input's ComboEngine, `set_super_sends_ctrl` and `sent_as` in
  `crates/lumen-input/src/combos.rs`. That file is not on the task's list, because only the engine knows which keys the
  Host holds.
  - Ctrl: Command reaches the Host as the Ctrl of its side, with Input grab on or off. It takes effect at the next Stream.
  - Super (default): as before. Command is Super with Input grab on, and stays local without it.
  - The prefix sees the real keys: Cmd+Alt+Shift is not the Ctrl+Alt+Shift prefix, and the Ctrl+Super prefix still works
    with Command. Host key combos keep their own Super. Ctrl and Command held together are one Ctrl on the Host until
    both are up.
- iPad and iPhone:
  - Super (default): as before. Command shortcuts stay with iOS, the Host gets no key of them, and Cmd+V types the
    iPad's own clipboard text.
  - Ctrl: `HardwareKeys::set_command_sends_ctrl` takes Command and its chords. Letting go of Command also releases keys
    pressed with it, in case iOS never reports their release. `lumen_takes_command` makes the hidden text field's
    `canPerformAction` (`ios/Sources/KeyboardBridge.swift`) refuse iOS's own Paste and the like while Ctrl is chosen in a
    Stream.
- Docs: `docs/ux.md`, `docs/mobile.md`, `docs/checks.md` (a by-hand item for the Mac), and GLOSSARY.md (Command key sends).

## Decision

The task said the default "stays Super+C", also from a phone's hardware key. But on iOS Command was never sent to the
Host (F82 kept it with iOS). The task also said "default, as now", so the iOS default was left as it was. The setting's
note says so.

With Input grab off on a Mac, lumen's own menu (winit's default one) should keep Cmd+Q, Cmd+H and the like, also with
Ctrl chosen: Cmd+Q quits lumen, and is not Ctrl+Q on the Host. With Input grab on they should go to the Host. This was
left so, and the setting's note says it. It is read from the code, not tried on a Mac.

## Tests

`crates/lumen-app/tests/command_key.rs`: 8 pass.

## Simulator check

iPad Pro 13, iPadOS 27.2, Test host on port 54989, read from its debug log, as key packets.

- Default (Super): Ctrl+C 4 packets, Cmd+C 0, Cmd+V typed the iPad's clipboard ("LOCALCLIP").
- Ctrl chosen by tapping the row: Cmd+C, Cmd+V, Cmd+X, Cmd+A and Cmd+Z each sent Ctrl down, the letter down, the letter
  up, Ctrl up, with the modifier byte Ctrl. Cmd+V no longer typed the clipboard. Cmd+Shift+Z and Cmd+Left were also right.
- Cmd+Tab: Ctrl down and up only, and iOS kept Tab. The h typed afterwards had no modifier.
- Home with Command held: the Host got Ctrl's release.
- The real Ctrl+Alt+Shift+S still toggled Stats.

Pictures in this folder:

- `settings-mac.png`: the desktop look, drawn offscreen on Linux.
- `settings-phone-layout.png`: the small-window layout, drawn offscreen.
- `settings-ipad-simulator.png`: live in the Simulator, with Ctrl chosen.

## Not verified

- A real Mac. `scripts/mac-tool.sh` found that the Mac did not answer ssh (asleep, or off the network).
- A real iPad or iPhone keyboard.
- A graphical copy and paste between Host apps. Only the key packets and a terminal were checked.

## Left in place

Nothing: the Simulator device was deleted, the lock was given back, and the Test host was removed.
