# T148 iPad key row: checked in the Simulator

## Result

The keyboard half passed. Checked in an iPad Pro 13-inch (M5) Simulator, iPadOS 27.2, on this desktop. Smoothness on
a 120 Hz screen is not checked. A real iPad is not checked. No product code changed.

T138 passed the same check before B88 changed KeyboardBridge.swift. This run has B88's change.

The app was built from main at da7151f, with no extra logging:
`IOS_SDK=~/.local/share/hst-ios/iPhoneSimulator.sdk scripts/build-ios-linux.sh --simulator`.

The Simulator streamed from the Test host (port 55989, TEST_HOST_LOG_LEVEL=debug, H.264 software encoder).

## Purpose

Rerun B39's iPad check: the Keyboard toolbar row, with B88's change in place.

## Check

Upright, docked: `g` tapped gave 2 key packets. The Keyboard toolbar sat on top of the Soft keyboard.

Hardware keyboard connected while the Soft keyboard was up: the Soft keyboard left and the toolbar moved to the bottom.
`hello` gave 10 packets, and the letters showed in the Host's terminal.

Hardware keyboard disconnected: the docked keyboard came back, with the toolbar on top of it.

Pinched to floating: the toolbar was at the bottom. `h` tapped on the floating
keyboard gave 2 packets.

Sideways (landscapeLeft): hardware keyboard, then floating. In both, the toolbar was at the bottom of lumen's window.
After the turn iPadOS had put lumen in a window a little smaller than the screen, so the bottom is the bottom of the
window. No key was typed sideways.

The checks took three launches of lumen on one Test host, so its terminal keeps the earlier letters: `ghello` (first),
`h` (second), `b` (third, the hardware keyboard run under "Found, not fixed", turned sideways afterwards).

`upright.jpg`, left to right: hardware keyboard, floating. `sideways.jpg`, left to right: hardware keyboard, floating.

The Stream's picture moved between screenshots (the xclock hands advance). That says nothing about smoothness.

## Found, not fixed

With a hardware keyboard and the Soft keyboard never opened, keys do not reach the Host. In one run `hello` gave 0
packets. In two other runs one letter gave 0 packets. lumen had the same pid before and after each run. After one tap
on the Keyboard toolbar's keyboard button, `b` gave 2 packets.

Likely cause, from reading the code, not proven by a fix: winit 0.30.13's iOS view has no pressesBegan. So hardware
keys reach lumen only as text, through KeyboardBridge's hidden field, and that field has focus only after the keyboard
button is tapped. docs/mobile.md says winit forwards UIPress. The code does not show that.

In one other run a tap on the keyboard button right after connecting seemed lost: the toolbar did not change and
`hello` gave 0 packets. Not explained. lumen was very busy then.

Filed as B94.

## Tried and failed

- The desktop's load average was 40 to 70 on 16 CPUs. The first two boots did not reach Home in 300 s. The second got
  there after about 7 more minutes of `wait home`. The third boot, with load 8 at the start, took 5 min.
- The first launch of lumen hung: its main thread did not answer, at 0% CPU, while the Add a computer sheet slid in.
  A relaunch worked. Cause unknown.
- lumen was killed 4 times during Streams: three SIGABRT (at least two with "Connection to SimMetalHost ... was lost")
  and one SIGTRAP in the translator. Each time SpringBoard restarted or the device had to be rebooted. Results from
  after a crash were thrown away and the run was repeated.
- The Simulator lock showed free after 30 min without a `ui-sim.sh` call, because direct x86sim calls do not refresh
  it. It was taken again. No one else had used it.

## Not verified

- Smooth picture on a real iPad with a 120 Hz screen. No iPad is attached here or on the tailnet, and the Simulator
  runs translated code and has no 120 Hz screen.
- Keyboards on a real iPad.
- How fast the row moves on a real iPad.

## Left in place

Nothing. The Simulator device was deleted, the Test host and its state were removed, and the Simulator lock was given
back.
