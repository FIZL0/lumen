# T33: Portrait window live check

Date: 2026-12-14. Branch `task/T33`.

This runs the check F11 skipped: the turned picture and mouse clicks in the desktop window. No code changed. Only this journal.

## What was done

- Started a Test host with `scripts/test-host/up.sh`, as container `lumen-test-host-t33` on port 58989. It runs Sunshine 2026.1210 in Docker with `TEST_HOST_LOG_LEVEL=debug`, so Sunshine logs every Input packet.
- Paired a fresh config dir with `lumen live-check 127.0.0.1:58989 --portrait`, using `scripts/test-host/pin.sh` for the PIN. It printed "portrait: asking for 1280x720 (the Host cannot turn its display), picture turned Cw90" and streamed at 60 fps.
- Set `portrait = true`, `resolution = "1280x720"` and audio off in that config. Ran `lumen connect lumen-test-host` in a headless nested sway (output 720x1280, on its own Wayland socket, so the desktop was not touched). Log: "setting up the Stream width=1280 height=720 rotation=Cw90". Screenshots taken with grim.
- Sent input with two throwaway tools in the scratchpad, not in the repo: a virtual pointer (wlr-virtual-pointer) and a virtual keyboard (zwp-virtual-keyboard, with a US keymap from `xkbcli compile-keymap --layout us`).
- Stopped everything afterwards: lumen, the nested sway, and the Test host. `down.sh` kept the container state (gitignored).

## Result

- Turned picture (Sunshine fallback, picture turned clockwise): the Host's top-left, the xterm title bar, shows at the window's top-right. The picture fills the 720x1280 window. See [turned.png](turned.png).
- Clicks on the turned picture, window 720x1280, checked against Sunshine's logged absolute mouse packets (reference 1280x720):
  - window (700,40) gives Host (40,20)
  - window (100,1200) gives Host (1200,620)
  - window (360,640) gives Host (640,360)

  All as expected: stream x = window y, stream y = 720 minus window x. A left click sent a press and a release, logged by Sunshine. Sunshine moved its pointer to 60,30 on its 1920x1080 display, the spot clicked on screen.
- Key combo Ctrl+Alt+Shift+R during a Stream turned the picture back to wide, letterboxed in the tall window. The Stream was not restarted: on Sunshine only the picture's turn changes. See [combo-off.png](combo-off.png). Clicks there: window (20,460) gives Host (20,23), with reference 719x404 and the 437.5 letterbox offset. Pressing the combo again turned the picture back.
- Turned picture with bars, window resized to 1000x1000: window (760,20) gives Host (20,21), with reference 999x562. Centre (500,500) gives (500,281). Correct.

## What failed along the way

- sway's `seat cursor` commands did nothing, because a headless sway has no pointer device. The virtual pointer tool replaced them.
- wtype used its own keymap, so lumen saw Escape/1/2/3 instead of Ctrl/Alt/Shift/R, and the Key combo did not fire. The virtual keyboard tool with the US keymap fixed this. The keys that reached the Host's xterm did no harm.

## Not verified

- The Apollo path with a Virtual display. It needs Apollo in the windows-vm container, which agents must not start.
- A real desktop session with a physical mouse. Input was synthetic Wayland input in a headless sway. X11 and Windows or macOS windows were not tried.
- The Host's pointer on its screen. The Test host has no /dev/uinput, by design. Only Sunshine's log of the decoded packets and its libvirtualhid motion lines were checked.
- Phones following device rotation. No device was run.
