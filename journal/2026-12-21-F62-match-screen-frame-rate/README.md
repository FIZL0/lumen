# F62: Frame rate can match the screen

Frame rate offered only 30, 60 and 120. lumen never read the screen's refresh rate, so a 144 Hz monitor could not
be matched, though README goal 5 promises it.

## Change

- New module `crates/lumen-app/src/frame_rate.rs` with `FrameRateChoice`: `MatchScreen`, or `Fixed(n)`. It is saved
  as `fps = "match-screen"`, or as a number as before, so older `lumen.toml` files load. The default is still 60.
- Match this screen asks winit's `current_monitor` for the refresh rate, in thousandths of a hertz, rounded to the
  nearest whole rate: 143.856 Hz asks 144, 59.94 asks 60. When the platform does not say, it asks 60.
- Automatic bitrate uses the rate asked.
- The "setting up the Stream" log line now has `fps` and `screen_millihertz`.

## Decisions

- The rate is read when a Stream is set up: at start, or set up again after a resize. Moving the window to another
  screen during a Stream takes effect at the next set-up, as restarting a Stream just for a moved window would
  freeze the picture.
- Not offered on Android: winit 0.30.13 returns no refresh rate there, and the choice would silently mean 60.
- An older lumen cannot read a `lumen.toml` saved with `"match-screen"`.

## Checked

- Tests in `crates/lumen-app/tests/frame_rate.rs` (6 pass); `settings_more` and `app_state` pass; clippy is clean.
- Live, in a headless sway of its own with one Test host (port 62989): with the screen at 143.856 Hz, lumen logged
  `setting up the Stream width=1920 height=1080 fps=144 screen_millihertz=143856`, and the Test host logged
  `mode -- 1920x1080x144` and `maxFPS:144`. At 60 Hz lumen logged `fps=60`, and the Host logged
  `mode -- 1920x1080x60`. Both Streams started.
- This desktop's real 240 Hz monitor, read through winit by a throwaway program that opened no window: 240083 mHz on
  Wayland and 239991 mHz on X11 (Xwayland), and Match this screen asks 240 for both.
- `cargo check` of lumen-app for Android and iOS passes.

## Not verified

- A whole Stream on a physical fast monitor: the 144 Hz screen was sway's headless output, and opening a grabbed
  window on the person's desktop was avoided. Only the rate was read there (above).
- The refresh rate read on Windows, macOS and iOS (not run there).
- Whether the Host really delivers 144 frames a second: only the rate asked was checked.
