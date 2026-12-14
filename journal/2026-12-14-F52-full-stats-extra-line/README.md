# F52 Full stats overlay: received fps, IDR asked, audio lost

## What I did

- `crates/lumen-app/src/stats.rs`: `StreamStats::recovery_line()` gives
  `61 fps received · 2 IDR asked · 3 audio lost`; `overlay_lines` adds it in the Full step after the
  codec/bitrate/Host ms line and before the status. It shows only once a stats window exists.
- `crates/lumen-app/tests/stats_overlay.rs`: new test `full_adds_received_fps_idr_asked_and_audio_lost`
  (also checks One line leaves it out); the two Full tests that check the whole list now expect the extra line.

## Decisions

- Its own line, not appended to the codec line, so the Full step's lines stay short enough on a phone.
- Counts are per window (one second), like drops on the one line.

## Not verified

- How the line looks drawn over a real Stream: needs a Host (the windows-vm is off limits to agents); the
  text is checked by the tests.
