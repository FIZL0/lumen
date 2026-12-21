# F67: the Client's screen stays awake during a Stream

## What

lumen keeps the Client's screen awake from a Stream's first picture until the Stream is left: End Stream, a lost
Stream, or quitting lumen. A Stream that lumen starts again by itself keeps the hold.

Code: crates/lumen-app/src/shell/keep_awake.rs. KeepAwake is the state. Each platform has one `hold` function, and
the value it returns gives the hold back when it is dropped. on_first_picture and end_stream (shell/stream.rs) and
the exit path (shell/app_events.rs) call it.

## Platforms

- Wayland: zwp_idle_inhibit_manager_v1 on the window's surface.
- X11: XScreenSaverSuspend through x11rb, on the app's own connection. Also org.freedesktop.ScreenSaver Inhibit on
  the session bus (zbus, a new dependency). X11 desktops lock on their own idle timer and ignore the X server's
  saver, so the bus call is needed. On a Wayland compositor with no idle-inhibit protocol, the bus call is made too.
- Windows: SetThreadExecutionState.
- macOS: an IOKit assertion, PreventUserIdleDisplaySleep.
- iOS: idleTimerDisabled.
- Android: FLAG_KEEP_SCREEN_ON.

## Choice: a minimized or covered window gives the hold back

On a desktop, a minimized or covered window gives the hold back. macOS and Windows do this when the window is
minimized or covered. X11 does it only when the window is covered. Wayland compositors do it themselves. So a Stream that was
forgotten in a minimized window does not keep a laptop on.

## Android: no MainActivity.java change

The flag goes through GameActivity's C API, in shell/game_activity.rs. MainActivity.java did not need a change.

Tried and failed: android-activity 0.6.1's AndroidApp::set_window_flags does nothing with GameActivity when a flag
is added. It passes (add, remove) to a C function that takes (values, mask). The code compiled and looked right. Only
the emulator run showed it: the flag was never set, and the screen slept during the Stream. lumen now calls
GameActivity_setWindowFlags itself.

## Tried and failed: Xwayland for the X11 check

Xwayland has no MIT-SCREEN-SAVER extension, so sway idled there. Only the bus call was made in that run. The X11
check uses Xvfb instead.

## Tried and failed: the first iPhone run

The first 3 min iPhone run passed: the screen was still on at 190 s. But the rig phone's Auto-Lock was Never, so the
run proved nothing. The Host list did not lock in 195 s either.

With Auto-Lock at 30 s, the phone locked before the first picture. WebDriverAgent's taps do not count as touches.

A run at 1 minute was then void. The script had released the phone's lock and ran on without it. F69a took the phone
in the middle. Cleanup then stopped F69a's Test host at 14:18:44. F69a has since started another one.

iphone-awake.sh in this folder is the corrected script. It takes the lock, stops when it loses the lock, and cleans
up only while it holds the lock. The phone's Tailscale was off, so the Test host was bound to this desktop's LAN
address (docs/iphone.md).

## Checks that passed

- crates/lumen-app/tests/keep_awake.rs: 5 offline tests.
- scripts/check-targets.sh.
- The gate.
- scripts/keep-awake-check.sh (new, about 1 minute). Headless sway with swayidle at 3 s: the screen stays on during a
  Stream, and idles with no lumen running. Xvfb with a 3 s X screensaver and a stand-in org.freedesktop.ScreenSaver:
  the screen idles with no lumen, does not idle in 9 s of a Stream, and idles again after End Stream with lumen still
  open.
- Android emulator hst34 (API 34) with the screen timeout at 10 s: the flag is set and the screen stays awake after
  22 s of a Stream. After End Stream the flag is gone, and the screen sleeps 17 s later. See android-emulator.png in
  this folder.

## Spec review

The review found one problem, and it is fixed: a resize undid a covered window's release. The module doc was made
exact.

## iPhone 15 Pro

Passed on 2026-12-21 with iphone-awake.sh and Auto-Lock at 1 minute. lumen logged "the screen stays on" at the first
picture. After 185 s untouched the phone was not locked and the Stream still showed (iphone-stream.png: before, after,
and the Host list after End Stream). lumen logged "the screen may sleep again" at End Stream, and the phone locked 18 s
later on the Host list. That is less than a minute because the rig's taps do not count as touches. Auto-Lock was put
back to Never; the rig phone keeps this build of lumen, as after every iphone-check.sh run.

Two earlier tries of the script did not get that far: relaunching lumen went back to its running Stream, so the script
now quits lumen first.

## Not verified

- A real Android phone. None is attached; the emulator only.
- macOS at run time. The Mac did not answer ssh. The arm compiles in scripts/check-targets.sh. To check: `pmset -g assertions`
  during a Stream should show PreventUserIdleDisplaySleep held by lumen.
- Windows at run time. No Windows computer is free for an agent. It compiles only. Microsoft documents that
  SetThreadExecutionState does not stop a screensaver, so a Windows screensaver (rare today) may still start.
- Real X11 desktops' idle locks. A stand-in answered on the bus.
- The person's own Hyprland and hypridle.
