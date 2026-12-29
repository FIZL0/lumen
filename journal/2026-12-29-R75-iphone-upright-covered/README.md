# R75: on iOS held upright, the status bar and the Keyboard toolbar cover the Host's picture

Result: yes. iOS has the same fault as Android. With Portrait on, held upright, and the Virtual display 1206x2622
(as tall as the iPhone's screen), the status bar and Dynamic Island lie over the top of the Host's desktop, and the
docked Keyboard toolbar covers a 132 px band near its bottom. The Android fix (B146, B147) does not handle iOS, because
crates/lumen-app/src/shell/draw.rs sets presenter.clear only on Android. Filed as B153. Checked on the iOS 27.2
Simulator only.

Date: 2026-12-29
Branch: task/R75 (main's code). No product change.

## Question

On iOS, held upright with Portrait on, does the status bar cover the top of the Host's picture when the desktop is
as tall as the phone's screen? Does the Keyboard toolbar cover the bottom?

## Setup

- Device: iOS 27.2 Simulator on this desktop (simbox/x86sim), own device lumen-r75, iPhone 18 Pro preset
  (1206x2622, with a Dynamic Island). The Simulator lock was taken with iFizBox's `tools/ui-sim.sh lock lumen-R75`;
  the device was driven with `simbox` and `x86sim` directly, as docs/iphone.md describes for a device of one's own.
- Build: `IOS_SDK=~/.local/share/hst-ios/iPhoneSimulator.sdk scripts/build-ios-linux.sh --simulator` on the branch
  (main's code).
- Host: the Apollo test host (Apollo 0.4.6), added by address and paired with `scripts/apollo-host/pin.sh`.
  Portrait at its default, held upright.
- The Virtual display came up 1206x2622, read from Windows' screen list. The picture is drawn 1:1 over the whole
  screen.

## Method

The wallpaper alone proves nothing, so a scheduled task in the VM's logged-on session ran a throwaway PowerShell form
with ruled, labelled strips:

- red over the desktop's top 300 px, a line every 30 px;
- yellow over the desktop's bottom 450 px, labels counted from the bottom.

The picture is upright-marks.jpg in this folder. upright-desktop.jpg is the plain desktop, without the marks.

## Result

- Top: the iOS status bar and the Dynamic Island lie over the picture. The safe area top is 186 px (62 pt). The island
  hides rows about 42 to 152 in the middle, and the clock, Wi-Fi and battery are drawn over about rows 75 to 115.
- Bottom: the docked Keyboard toolbar covers rows 2388 to 2519 (132 px, 44 pt), measured on the screenshot. The 102
  rows below it (2520 to 2621, the home indicator area) stay visible, including the Windows taskbar.

This differs from Android, where the taskbar was hidden too. On iOS what is hidden is the part just above the
taskbar, such as the foot of a maximized window. That is an inference, not tried.

## Tried and failed

- The first marks script ran with -WindowStyle Hidden, which also hid its form. After removing it the form still did
  not show, because it used PrimaryScreen (the VM's 1280x800 monitor) and not the Virtual display (DISPLAY2). Picking
  the tallest screen worked.
- `x86sim type` found no focused text field, so the Apollo address was typed with `key` HID presses.

## Filed

- B153: on iOS held upright, the status bar and Dynamic Island cover the top of the picture, and the Keyboard toolbar
  covers a 132 px band near its bottom.

Note for B153: on iOS, window.inner_size() is the safe area (winit), so status_bar::clear_rows must get the surface
size (win.gpu.size()) instead. Not built, not tried.

## Left as found

The scheduled task and the throwaway script were deleted from the VM. The pairing lumen-r75 was removed from the
Apollo test host. windows-vm was stopped with `scripts/apollo-host/down.sh`. The Simulator device was deleted and its
lock released.

## Not verified

- A real iPhone: the Simulator only.
- iPhones with other shapes, such as a notch or no Dynamic Island.
- iPad.
- Sideways: the question was upright only.
- The Soft keyboard up.
- That the proposed fix works: nothing was built.
