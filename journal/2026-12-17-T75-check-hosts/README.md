# T75: hosts for the checks that waited on a person (2026-12-17)

Goal: let agents run three by-hand checks: T27 (the MacBook Air: use lumen, Host list, typing, a Stream, Super and
Cmd+Tab after the Accessibility prompt), F7 (a real Windows computer with a GPU: hardware decode, Win, Alt+Tab, held
keys) and F10 (this desktop at the keyboard: keyboard and mouse reach the Host, input grab keeps Super and Alt+Tab,
the stats Key combo cycles three steps, the first-Stream hint shows once).

## What was done

1. The MacBook Air (`ssh mba`, M3, macOS 15.8.3) is reachable over Tailscale. Probed it: its ssh server
   (sshd-keygen-wrapper) has the Accessibility and Full Disk Access permissions, and screencapture works over ssh, so
   an agent can post key presses and take screenshots. At 17:11 the screen was unlocked with the lid open. lumen built
   there with `--no-default-features` (VideoToolbox) in `~/lumen-mac-check` (target copied from T70's folder with
   `cp -c`).
2. New `scripts/mac-tool.sh` and `runner.toml` `[run.tools.mac]` (label "MacBook Air"): exit 0 when ssh answers, the
   lid is open, the console is logged in and unlocked, and the HID idle time is at least 5 min (`MAC_IDLE_MIN`), else
   69 with the reason. The idle rule is there because the check types and presses Cmd+Tab on what is the person's own
   laptop.
3. New `scripts/mac-check.sh` and `scripts/mac-check/keys.swift` (posts key presses at the HID event tap with
   CGEvent). The script builds on the Mac, starts its own Test host (container `lumen-test-host-mac`, port 62989,
   published on this machine's Tailscale address), pairs in a throwaway HOME on the Mac (`/tmp/lumen-mac-check-home`,
   so the Mac's own lumen settings are never touched) with Input grab Always, screenshots the Host list and the Stream,
   presses A, Cmd, Cmd+Tab and Ctrl+Esc, and checks the Host's debug log and that lumen stayed the front app. It quits
   lumen by the pid it kept.
4. No Windows computer with a GPU is reachable from this desktop. The ssh hosts are this desktop, omarchy-corsairai,
   the T490, the Steam Deck, the MacBook Air, a TrueNAS box and a work laptop (not used for testing). The windows-vm
   container has no GPU and must not be started. F7 stays by hand.
5. New `scripts/desktop-check.sh` and `scripts/desktop-check/vkbd.py` for the F10 group, in a headless sway
   (`WLR_BACKENDS=headless`) in a private runtime folder, so nothing shows on the person's Hyprland screen and no key
   reaches it. sway's config binds Super+T, Alt+Tab and Super+Esc to touch marker files. `vkbd.py` is one persistent
   `zwp_virtual_keyboard_v1` through pywayland (`uv run --with pywayland`) with the US keymap from xkbcli. The script's
   own Test host is `lumen-test-host-desk` on port 63989.
   Result of the full run: 11 passes, 2 failures (13 check lines).
   - Passed: hint marked shown in the first Stream and absent in the second; stats combo short line, Full overlay,
     then gone (compared by screenshot regions, and looked at by eye); sway's three shortcuts did not fire with Input
     grab on (lumen's inhibitor was active per `WAYLAND_DEBUG`); the Host got A, Tab with Alt (modifiers 04) and Esc.
   - Failed: no LeftSuper (0x5B) packet, and Super+T arrived as T with modifiers 00, although `WAYLAND_DEBUG` showed
     lumen's window got `wl_keyboard.key` 125. Filed B32.

## What failed first

- The Mac went to sleep between ssh calls, then its lid was closed and it ran on battery (HIDIdleTime under a minute,
  so the person was using it). The Mac check could not run; `mac-tool.sh` now reports this as missing.
- wtype as the key source: it uploads its own keymap and gives each character a key code of its own ("hello" reached
  the Host as 1, 2, 3), and each call makes a new virtual keyboard. With it, sway's shortcuts fired now and then
  although the inhibitor was active. Replaced by `vkbd.py` (one keyboard, the standard keymap).
- `vkbd.py`'s first version left out the unused modifiers request, which shifted destroy's opcode (requests are
  numbered by order). And the first key after the keyboard appears was folded into the compositor's
  `wl_keyboard.enter`; `vkbd.py` now waits 300 ms first.
- wlrctl's virtual pointer never reached lumen's window (no `wl_pointer` events, no mouse packets): mouse not covered
  (T81).

## Follow-ups filed

- T75a: run the Mac group on the mac tool once it is free; the first real run of `mac-check.sh`.
- B32: Super lost on Wayland.
- B33: the Stats overlay says ffmpeg-vaapi while a 4:4:4 Stream decodes in software.
- T81: mouse and X11 in `desktop-check`.

## Not verified

a. The whole Mac group, and `mac-check.sh` itself: it has never run end to end, and `keys.swift` was never compiled.
   The Mac's lid was closed from about 17:20 on. T75a runs it.
b. The Accessibility prompt on the Mac: a lumen started over ssh inherits the ssh server's permission, so the prompt
   cannot be seen by the check.
c. F7, the Windows computer group: no such computer is reachable.
d. The mouse in a Stream, X11's grab, and this desktop's own Hyprland (the check runs in sway): T81, and by hand for
   Hyprland.
