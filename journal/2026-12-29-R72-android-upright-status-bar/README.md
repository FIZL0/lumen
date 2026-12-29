# R72: on Android held upright, the status bar covers the top of the Host's picture

Result: yes. With Portrait on, held upright, and the Virtual display 1080x2400 (as tall as the phone's screen), the
Android status bar covers the top 128 px of the Host's desktop, and the Keyboard toolbar with the navigation bar
covers its bottom 240 px. Filed as B147 (status bar) and B146 (toolbar and navigation bar). A Windows taskbar at the
foot of the desktop would be inside that strip. Checked on the Android 14 emulator only.

Date: 2026-12-29
Branch: task/R72 (main's code)

## Question

On Android, held upright with Portrait on, does the status bar cover the top of the Host's picture when the desktop
is as tall as the phone's screen?

## Setup

- Device: Android 14 emulator, AVD hst34 (1080x2400, 128 px status bar with a punch-hole cutout).
- Build: x86_64 build of the branch (main's code).
- Host: the Apollo test host (Apollo 0.4.6). Its Virtual display came up 1080x2400, as the decoder's log shows.
- Pairing: lumen paired with the Apollo test host, Portrait at its default (Follow device), held upright.
- The picture is drawn 1:1 over the whole window.

## Method

The wallpaper alone proves nothing, so a scheduled task in the VM's logged-on session ran a throwaway PowerShell
script that drew topmost strips with ruled, labelled lines:

- red over the desktop's top 192 px, a line every 32 px;
- yellow over the desktop's bottom 320 px, a line every 40 px.

The picture is upright-marks.jpg in this folder.

## Result

- Top: the first visible label is at y=128, so the top 128 px are hidden under the status bar.
- Bottom: only the 320 and 280 px labels show, so the bottom 240 px are hidden: 114 px under the docked Keyboard
  toolbar, and 126 px under the navigation bar. A Windows taskbar at the foot of the desktop would be inside this
  strip. That is inferred from the measurement: the marks themselves lie over the taskbar.

The bottom cover was not part of the question. It is filed as B146 for the record.

## Tried and failed

- Super+E and Super+Up through `adb shell input`: first the hardware key combination, then the toolbar's Super key.
  Nothing visibly opened on the Host, so no window was seen to check against.

## Filed

- B147: the status bar covers the top of the picture, held upright.
- B146: the Keyboard toolbar and the navigation bar cover the bottom of the picture.
- R75: check the same on an iPhone (low priority).

Note for B147: hiding the status bar on a phone with a camera cutout may letterbox the window below the cutout, or
leave the cutout over the picture. Not tried.

## Left as found

The emulator was run read-only and then stopped. The throwaway script and its scheduled task were deleted from the
VM. The pairing lumen-r72 was removed from the Apollo test host. windows-vm was stopped with
`scripts/apollo-host/down.sh`.

## Not verified

- A real Android phone: none was attached to adb.
- Android versions other than 14.
- A phone without a cutout.
- iPhone and iOS (R75).
