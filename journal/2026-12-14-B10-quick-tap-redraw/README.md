# B10 A quick tap on an iPhone button seemed lost

## The report

T4's iPhone live check found that taps held 80 ms on lumen's buttons (Pair, Connect, Cancel) were sometimes lost. The button only lit up. Taps held 250 ms worked. The brief guessed that egui loses a tap whose press and release come in one frame, because egui-winit sends PointerGone at touch end.

## The guessed cause was wrong

- New headless test `crates/lumen-app/tests/touch_click.rs` feeds egui the events egui-winit 0.38 makes for a tap: Touch, PointerMoved, PointerButton pressed, then Touch, PointerButton released, PointerGone. It runs them in one frame and split over two frames (16, 80 and 250 ms apart).
- egui clicks the button every time, also on main's code.
- egui keeps `interact_pos` through a PointerGone in the same frame. So there is nothing there to fix. The test stays as a guard.

## Reproduced on the iPhone 15 Pro (before the fix, main's code)

- Built main's code plus a temporary on-screen log of touch events per frame, egui clicks and Hosts-screen actions. The log was not committed. Built on the Mac with `scripts/iphone-check.sh build` and signed. Installed and driven with iFizBox's `ui-15.sh`, whose tap holds 80 ms.
- Every 80 ms tap reached egui in two frames: the press frame, then the release frame about 80 ms later. egui clicked every time.
- Failing check on main: typed 192.0.2.1 in the Address field, then tapped Pair (80 ms). 2 s later the screen still showed the Hosts screen, with Pair outlined (lit), and no Pairing screen. See [before-pair-tap-stale.png](before-pair-tap-stale.png).
- The log, shown after the next touch, proved the click and the action ran at once (CLICK and ACTION at 58.566 s). Pairing then failed after 5 s. See [before-log-action-ran.png](before-log-action-ran.png). So the tap was not lost. The screen was not redrawn.
- Also seen: the Address field's soft keyboard did not come up on the first tap after launch. It has the same cause: the redraw that shows it was dropped. That is why T4's script taps the field up to 3 times.

## The cause

winit 0.30.13 on iOS (`src/platform_impl/ios/app_state.rs`): a `request_redraw` made while winit delivers `RedrawRequested` or `AboutToWait` goes into a queue. That queue is thrown away at the end of that phase (`queue_gl_or_metal_redraw`). Only a debug assertion, "redraw queued while processing redraws", notices.

lumen's shell asks for redraws in that phase. Two cases:

- egui's repaint request after a frame.
- The action of a tapped button (start pairing, connect, cancel), which runs inside the frame.

With `ControlFlow::Wait`, nothing wakes the app afterwards. So the screen keeps the old frame until the next event. The 250 ms taps likely worked only by timing luck. This is not proven.

## The fix

- New `crates/lumen-app/src/shell/redraw.rs`: `RedrawLater` notes a redraw asked for during a frame or `about_to_wait`.
- `crates/lumen-app/src/shell/mod.rs`: `redraw()` and draw's egui repaint go through `RedrawLater`. After the frame and after `about_to_wait`, the shell sends itself `UserEvent::Redraw` through the event loop proxy. Its handler asks for the redraw in winit's event phase, where iOS keeps it.
- The same code runs on every platform, with no cfg. On desktop it only adds one event hop.
- Tests: `crates/lumen-app/tests/redraw_later.rs`. It has a model loop that drops redraws asked for in the redraw phase, as winit on iOS does. Without `RedrawLater` the next screen is never drawn. With it, one frame follows. It also checks the flag rules.

## After the fix (same iPhone, same steps)

- The keyboard came up on the first tap of the Address field.
- Typed 192.0.2.1, then tapped Pair (80 ms). 1.5 s later the Pairing screen showed its PIN. See [after-pair-tap.png](after-pair-tap.png).
- Tapped Pair again, then Cancel (80 ms). 1 s later the app was back on the Hosts screen, with no "Pairing failed" message. So Cancel worked. See [after-cancel-tap.png](after-cancel-tap.png).

## Not verified

- Connect with a real Host on the iPhone. No Test host was started this time. Connect goes through the same path as Pair: a Hosts-screen action that changes the screen inside the frame.
- Android. winit's Android backend was not checked for the same dropped redraw. The fix runs there too and only adds an event hop.
- Desktop by hand. Not run. The change only routes in-frame redraws through one proxy event. The test gate covers the logic.
- `scripts/iphone-check.sh` still taps for 250 ms. Left as is, since it is not this task's file.
