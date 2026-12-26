# T145 split and floating Soft keyboard: checked in the Simulator

## Result

Passed on both. Checked in an iPad mini (A20 Pro) and an iPad Pro 13-inch (M5) Simulator, iPadOS 27.2, on this
desktop. No product code changed. A real iPad is not checked.

The app was built from this branch at d8aa8dd, with no code changes and no extra logging:
`IOS_SDK=~/.local/share/hst-ios/iPhoneSimulator.sdk scripts/build-ios-linux.sh --simulator`.

The Simulator streamed from the Test host of this worktree (port 55989, TEST_HOST_LOG_LEVEL=debug).

## Purpose

Rerun B88's floating Soft keyboard check in the iPad Simulator with main's code as it is, since B88's runs had extra
logging. Also try the iPad mini's Split keyboard, which nobody had tried.

## Check

After every tap, `x86sim app-state` said lumen was running. The pid was the same through each device's run. Each
letter gave exactly 2 key packets, press and release (g is code 8047, h is 8048). The letters show in the Host's
terminal.

iPad mini, in order:

- `g` docked: 2 packets.
- Split chosen in the hide key's menu.
- `h` on the right half: 2 packets.
- `g` on the left half: 2 packets.
- The hide key hid the split keyboard. One tap on the Keyboard toolbar's keyboard button brought it back, still split.
- `h`: 2 packets.
- Floating chosen in the menu.
- `h` on the floating keyboard: 2 packets.

iPad Pro 13-inch:

- `g` docked: 2 packets.
- Pinch floats it. `h`: 2 packets.
- Pinch docks it. `g`: 2 packets.
- The hide key hid it. One tap on the Keyboard toolbar's keyboard button brought it back.
- `g`: 2 packets.

The key packets in the Test host's debug log (times in UTC, 2026-12-26; action 3 is press, 4 is release). There were
no others in the 3 s after each tap:

| Tap | keyCode | Action 3 | Action 4 |
| --- | --- | --- | --- |
| mini, `g` docked | 8047 | 03:50:29.276 | 03:50:29.278 |
| mini, `h` split, right half | 8048 | 03:50:58.839 | 03:50:58.839 |
| mini, `g` split, left half | 8047 | 03:51:02.408 | 03:51:02.408 |
| mini, `h` split, after hide and back | 8048 | 03:51:17.937 | 03:51:17.937 |
| mini, `h` floating | 8048 | 03:51:46.736 | 03:51:46.736 |
| Pro 13, `g` docked | 8047 | 03:54:20.274 | 03:54:20.274 |
| Pro 13, `h` floating | 8048 | 03:54:35.407 | 03:54:35.407 |
| Pro 13, `g` docked again | 8047 | 03:54:45.755 | 03:54:45.755 |
| Pro 13, `g` after hide and back | 8047 | 03:54:56.889 | 03:54:56.889 |

`ipad-mini.jpg`, left to right: `g` docked, `h` and `g` on the split keyboard, the split keyboard back after hiding,
`h` floating.

`ipad-pro-13.jpg`, left to right: `g` docked, `h` floating, `g` docked again, hidden, `g` after it came back.

## Found, not fixed

On the iPad mini, the split keyboard comes up near the bottom of the screen. It covers most of the Keyboard toolbar,
which sits at the bottom of the window. Only one or two arrow buttons show between the halves (seen in `ipad-mini.jpg`).
Esc, Tab, Ctrl and the keyboard button are out of reach until the keyboard is moved or hidden. This is out of scope
for T145. It is filed as B93. Whether dragging the split keyboard up uncovers the toolbar was not tried.

## Tried and failed

- The first session found the Simulator locked by another project's task, and waited for it.
- The iPad mini's first boot stalled at the Apple logo while the desktop's load average was over 90 (16 CPUs). Shutdown
  and boot again worked at once, when the load had dropped.
- `x86sim`, called as `app/0.18.0/cli/x86sim`, says "no device". `~/.local/share/x86sim/x86sim.AppImage --phone NAME`
  works.

## Not verified

- A real iPad.
- The undocked but unsplit keyboard. B88 ran it, with logging. It was not rerun here.
- The Split keyboard sideways.
- Dragging the split keyboard.

## Left in place

Nothing. Both devices were deleted, the Test host and its state were removed, and the Simulator lock was given back.
iFizBox's own device `ifizbox` was running before the run. It was found off during the run (cause unknown), and was
booted again.
