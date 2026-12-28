# B108 Local cursor hidden over the Host's picture: fixed

## Result

Fixed. Over the Host's picture in a live Stream, only the Host's own pointer shows.

The Local cursor shows over the Black bars, over lumen's overlays (the hint, the stats, the Cheat sheet), when the
Stream is not live, and after it ends. It is right after Input grab is
turned off too: hidden over the picture, shown elsewhere.

## Failing on main before the fix

Live, with cursor-live.sh in this folder: headless sway, a Test host, desktop 1280x1024.

- Main's build (live-before.txt) fails 7 spots in each of two runs. Over the picture, the Local cursor shows beside
  the Host's own pointer.
- The script confirms first-hand that the Host draws its own pointer into the video.
- before-after.png has two rows: main on top, the fix below. The tiles are: over the picture, over a Black bar, over
  the Cheat sheet, over the Host's terminal (main shows the Host's text pointer and the arrow), over the stats, and
  after the Stream ended.

Offline, the test crates/lumen-app/tests/local_cursor.rs calls code that main does not have. So main's rule (hide the
cursor only while Input grab is on) was first moved into LocalCursor. The 6 tests written then all failed. With the
fix, all pass. Two more tests (the Host's Black bars, and Black bars on a turned picture) were added later, with the
code for them. Those two were not run against main's rule. A ninth, for
Black bars that come during the Stream, was added after the spec review. 9 tests pass now.

## Fix

crates/lumen-app/src/shell/local_cursor.rs is now the only place that sets cursor visibility. The rule runs at the end
of each event loop round (idle_wait.rs). So an overlay that appears or goes away counts, even when the pointer does
not move. The set_cursor_visible calls in input_grab.rs are gone.

egui-winit does set the cursor visible, but only when egui's cursor icon changes, not on every frame. LocalCursor
watches the icon and hides the cursor again.

The Host's Black bars are inside the Stream's picture. The protocol does not say where they are. So they are read
from the picture with the existing BlackBars, at most 10 times a second, to keep frames fast.

## Check

- Live: cursor-live.sh run twice. Once with a Stream of 1280x1024, where the window is black beside the picture. Once
  with Follow window, where the Host has Black bars. All 20 lines pass in both runs (live-after.txt).
  Two of them (15b and 15c: the Host stops answering, then is back) were added after main's run, so live-before.txt
  has no such lines.
- scripts/desktop-check.sh passed in full (Wayland, Xwayland, Xvfb) with the fix, the Host's Black bars
  included. Only how soon wider Black bars are believed changed after that run.
- scripts/check-targets.sh passed on the final code: Linux, iOS, Android, Windows and macOS all compile.

## Tried and failed

- Comparing grim screenshots with and without -c, to see the cursor. The headless sway's hardware cursor was lost in
  the screenshots. With software cursors it shows in both. So the script reads lumen's Wayland cursor requests
  (through WAYLAND_DEBUG) instead, and keeps the screenshots as evidence.
- The first version of the fix missed that Black bars in the glossary means the Host's own bars inside the Stream.

## Decisions

- While Input grab is on, the cursor stays hidden everywhere, as before. The pointer is locked.
- While the Host list still fades over the first picture, the cursor shows.
- In the UI lab's Phone layout the cursor always shows, because the mouse acts as the finger there.
- If the Host's desktop is black on two opposite edges, the Local cursor shows there until something light appears in
  it. That is at most about 0.1 s after the Host's pointer does.
- When the Host's desktop changes shape during a Stream, the wider Black bars are believed after 20 looks, 2 to 4 s
  (the spec review found the first version took 12 s or more).
- Right after the Stream starts, or after Input grab goes off, the Host's pointer stays where the Host has it until the
  mouse moves. So for that moment no pointer shows under the hand.
- A Host program may hide its pointer while typing. xterm does this. Then no pointer shows, as on the Host itself.

## Not verified

- Windows and macOS were compiled, not run live.
- X11 cursor visibility was not checked live. desktop-check covers only input there.
- The person's own Hyprland was not used. Only a headless sway was.
- The turned picture (Portrait mode) was not checked live.
- Which cursor shows while a Stream is set up again at another size was not checked live; the lost connection was.
- A picture that comes within 0.1 s of the last look is not looked at for Black bars. If a Host then sent no more
  pictures, the old bars would stay. The Test host keeps sending about 60 a second, also with a still desktop.
