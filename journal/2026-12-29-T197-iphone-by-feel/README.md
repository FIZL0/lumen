# T197: how lumen feels on the person's own iPhone

Result: on the iPhone 15 Pro, every timed step of both runs had a median gap of 16.67 ms (60 frames a second), and the screen dropped no frame. In a 60 fps Stream the panels and the picture get 60 pictures a second at most, not 120.
Not verified: how smooth it looks and feels, and the same steps at 120 fps. A person is asked for these (a CONFIRM).

## 2026-12-29, before the phone was free

- What T56's by-hand line still asks is a judgment by eye and hand on the person's own iPhone. The parts a rig can
  do had passed on the iPhone 15 Pro: Settings at 120 Hz (B73), pinch, turn and pointer in view (T157), the first
  swipe up (B118), single hardware keys (T157).
- Not yet measured on a real phone: whether the More keys panel's slide (F75's journal says "PHONE CHECK: not run"),
  the zoomed view following the pointer, and the Picture slide with the Soft keyboard reach the screen at 120 Hz.
  `smooth.sh` measures those from lumen's "picture on screen" log lines, so the person is asked only for the feel.
- Built and signed this branch's IPA (main at 2b3dbf75, version 0.6.3), on Linux, since the Mac does not answer.
- The iPhone 15 Pro was held by another project (owl-R5b). Waited with `agent-runner wait-for iphone15`.

## 2026-12-29, on the iPhone 15 Pro

- Build: this branch (main at 2b3dbf75, version 0.6.3), built on Linux, signed, fresh install. `scripts/iphone-check.sh phone` passed whole: 68 pointer moves, 2 button events, typed text right.
- Test host at 1280x1024 on the LAN address, software encoder. lumen's log: Stream fps=60 (the default Frame rate), screen_millihertz=120000.
- `smooth.sh` (in this folder) opened and closed the More keys panel twice, pinched to 2x (Picture zoom), dragged the pointer left, right and down past the edges, opened the Soft keyboard, moved the pointer above it, and turned the phone sideways and back. `gaps.py` reads when each picture reached the screen, from lumen's "frame on screen" lines. Two full runs: `run-b.txt` and `run-c.txt`. Pictures: `upright.jpg` (More keys panel open; pinched; pointer low; Soft keyboard up) and `sideways.jpg` (turned, keyboard up).
- The turn, and anything held sideways, was only looked at on screenshots, not timed. The steps below are the timed ones, all upright.
- Result: in every timed step of both runs the median gap was 16.67 ms (60 a second), p95 20.84 to 29.17 ms, and no frame was dropped by the screen. The longest gap was 33.34 ms, except while the Soft keyboard came up: 58.34 ms in run b (4 frames replaced) and 41.67 ms in run c (3 frames replaced).
- The gaps are not even: up to 29 in a step (run b's pinch, of 146; run c's second opening of the More keys panel had 28 of 125) were over 25 ms, so a picture stayed up one or two refreshes too long. Whether that shows is for the eye.
- Limit: this is how often the screen got a new picture while things moved, the still time after each movement included. It does not prove that each picture moved the panel; the screenshots show only where the movements ended.
- So in a 60 fps Stream the panels and the picture can move at 60 a second at most, not 120. That is by design: `Pacer::redraw` in `crates/lumen-app/src/shell/pacing.rs` holds redraws to the Stream's frames. Settings > Frame rate > "Match this screen" asks for a 120 fps Stream (F62); the slides were NOT measured at that setting. Settings screen scrolling at 120 Hz was measured by B73 on 2026-12-21, not again here.
- Failed along the way: a first run (a) used B73's `apart.py`, which reads only "picture on screen" lines. During a Stream nearly every picture carries a Stream frame, so it saw nothing. `gaps.py` reads the "frame on screen" lines instead. The More keys button is past the right end of the upright Keyboard toolbar, so `smooth.sh` scrolls the row first; the button is then at 980,2388 px.

## How to repeat

- `export IPHONE_ME=<task id> TEST_HOST_BIND=<LAN address>`
- `scripts/iphone-check.sh build`, then `scripts/iphone-check.sh sign`, then host with `TEST_HOST_RES=1280x1024`.
- `journal/2026-12-28-T157-iphone-rig-calls/phone.sh setup`, then connect.
- `bash smooth.sh LABEL 980 2388` (run it in this folder).
- `phone.sh connect` again before each further run.
- `phone.sh unlock` at the end, then `scripts/test-host/down.sh`.

## Left in place

- The Test host is removed, and the phone's lock is given back.
- The phone keeps this 0.6.3 build, paired with the removed Test host.

## Not verified

These need the person's own iPhone, eyes and hands. The task is blocked with a CONFIRM asking the person for them.

- How smooth the panels, the zoomed picture and the pointer look and feel.
- How Settings feels when scrolled (B73 timed it; not run again here).
- Not run on the rig here: dragging past the top edge, dragging after a pinch-pan away from the pointer, and opening the Soft keyboard while already sideways (it was opened upright, then the phone was turned). All are in the ask.
- Turning the phone by hand (the rig turned it with WebDriverAgent's orientation call).
- The dimmed line at the bottom edge during a Stream (screenshots do not show it).
- Ctrl+C on a hardware keyboard (the rig cannot hold a key).
- The same slides in a 120 fps Stream (Match this screen).
