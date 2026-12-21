# F64d: moves between screens and the connecting HUD (2026-12-21)

Done: moving between screens slides, and sheets, alerts and the Edge menu move in the iOS 5 way. A tap on a Host shows a dark connecting box over the Host list until the Stream's first picture, then it fades into the Stream. A failed connect is an alert with Cancel and Try Again.

![Moves on a phone, light: Settings pushed halfway, a sheet halfway up, the connecting HUD, and the failure alert](phone-light.jpg)

![Moves on a phone, dark: Settings pushed halfway, a sheet halfway up, the connecting HUD, and the failure alert](phone-dark.jpg)

![Moves on a 1280 x 800 screen, light: a push halfway, the connecting HUD, and the failure alert](desk-light.jpg)

![Moves on a 1280 x 800 screen, dark: a push halfway, the connecting HUD, and the failure alert](desk-dark.jpg)

![A real connect in a headless sway: the Host list fading into the Stream's first picture](live-fade.jpg)

## What was done

- Moves (`shell/ui/transition.rs`):
  - `Motion` can be turned round halfway without a jump.
  - The iOS ease is cubic-bezier(0.42, 0, 0.58, 1).
  - `pages`: a 0.35 s push and pop, used for the Settings screen and for the Choice lists in it, as F64c's journal asked.
  - `Enter::Slide`: sheets and the Edge menu, 0.35 s.
  - `Pop`: alerts, 0.4 s, fading out.
  - `Fade`: the HUD, 0.35 s.
  - `end_frame` paints what is closing on its way out. It takes no taps.
  - Nothing moves under the system's reduce-motion setting. Repaints are asked for only while a move runs.
- Connecting (`shell/ui/connecting.rs`, `Connect`):
  - From the tap on a Host to the first picture: a dark box with a large spinner, "Connecting to NAME", and Cancel, over the Host list.
  - After the first picture, the Host list and the box fade over it in 0.35 s.
  - A failure is an alert, "Cannot Connect to NAME", with Cancel and Try Again.
  - Cancel or Escape closes it and leaves no message on the Host list (R55 finding A5, asked for by the person during the run).
- Until the first picture, the input is the HUD's. Input grab and the phone's hidden home indicator start at the first picture, not at the start of setup.
- Cancel while the Stream is already being set up ends it on the Host like End Stream, but returns to the Host list at once. A new connect to the same Host waits until the old Stream has ended, so its end cannot close the new one.
- Decoded frames carry their Stream's generation, so a late frame of an earlier Stream cannot count as the first picture.
- Files changed outside the task's list, and why:
  - `ui/look.rs`, `ui/look/ios5.rs`: sheets, alerts and the action sheet are drawn there.
  - `ui/hosts.rs`, `ui/settings.rs`: the pushes.
  - `stream.rs`, `app_events.rs`, `frames.rs`, `home_indicator.rs`: the first picture and the input.
  - `phone_shots.rs`: the test harness.
  - `overlay/edge_menu.rs`: a test waits for the slide.

## What failed on the way

- `cargo fmt --all` reformatted 50 unrelated files. They were restored and the edits replayed, so format only your own files.
- The local Test host connects in about 50 ms, too fast to tap Cancel. A 250 ms delay with `tc netem` inside the Test host container's network gave a slow link.

- An alert that came back while the last one still faded jumped in size (found in the spec review). It now keeps its size and fades back in.

## Decisions

- Cancel during the setup ends the Host's app, as End Stream does, also when the connect was resuming one that already ran. Else a cancelled connect would leave Apollo's Virtual display on.
- During a push, taps count where things will be when it ends, so Back works mid-push.
- A sheet takes taps where it is painted.
- Alerts fade out rather than un-pop.
- The nav bar slides with its screen. Both bars are the same, so the bar looks still.

## How to make the pictures

`LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib transition_pictures -- --ignored`

## Checked

- `crates/lumen-app/tests/transitions.rs` (12 offline tests): positions at the start, middle and end, Back during a push, no repaint once a move ends, the HUD until a first picture, Cancel and Escape, the alert's buttons.
- `cargo test --locked --workspace`, and `scripts/check-targets.sh` (Linux, iOS, Android, Windows and macOS compile; run before the last fix, which only changed the alert's fade in `transition.rs`).
- `scripts/desktop-check.sh`: all 45 steps pass, Input grab included. Run beside a build and a second Test host, its Xvfb Stream stayed at "Connecting" once, with no answer from the Host; run alone it passed.
- Live in a headless sway against a Test host: screenshots about 14 ms apart show the Host list fading into the picture with no black frame. With the Host down, the alert shows, and its Cancel leaves a clean Host list.
- On the slow link: Cancel during the setup goes back at once, and a connect right after it waits for the first Stream's end, then streams.

![Slow link: the HUD, after Cancel, connecting again, and the Stream](live-slow-link.jpg)

## Not verified

- Cancel's way through the app itself has no offline test (it needs a window); it was checked live only.
- On a real iPhone, Android phone, Mac or Windows machine: how smooth the moves feel and the touches during them. The phones' own frame pacing cannot be judged here.
