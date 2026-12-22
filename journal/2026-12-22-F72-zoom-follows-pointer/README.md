# F72: the zoom follows the Host's pointer in Trackpad mode

Date: 2026-12-22. On the phone Stream, when the picture is zoomed in and Touch mode is Trackpad mode, the zoom now follows the Host's pointer. Code in `crates/lumen-app/src/shell/touch.rs`, `stream_input.rs` and `idle_wait.rs`, on branch task/F72.

## What changed

- Once the Host's pointer goes past the edge of the shown part of the picture (within a 5% margin, `FOLLOW_MARGIN`), the zoom pans by as much as the pointer went past. It never pans more than that single move went that way, so the picture glides with the pointer and never jumps. This holds after a pinch has panned the pointer out of view.
- Direct touch and Touch passthrough are unchanged.

## How

- Lumen only sends relative moves in Trackpad mode, so `TouchTrackpad` keeps an estimate of where the Host pointer is (`cursor`, as fractions of the drawn picture).
- Each MouseMove adds to the estimate, scaled by the Stream's size in Host pixels (new `set_stream_size`, fed from the presenter's `frame_size` in `stream_input.rs` `set_picture`), turned for the picture's rotation, and clamped to the picture. The Host clamps its pointer to its screen the same way.
- The estimate starts in the middle of what is shown at the first move.
- `idle_wait.rs` now also redraws when a tick's result says zoomed, so moves held back at the left edge go out on a tick.

## Decisions

- The estimate only resyncs when the pointer reaches the picture's edge. Nothing else is read back from the Host.

## What failed on the way

- The first test asserted that the 2x shown part is 0.25..0.75. That is wrong for a landscape window, where the zoomed picture is wider than the window allows: the shown part is 0.195..0.805.
- A 60-step slide then reached the picture's right end, so the test could not see the follow. The test now reads the crop and slides 25 steps.

## Tests

- 4 unit tests in `shell::touch::tests` in `crates/lumen-app/src/shell/touch.rs`:
  - zoom 2x, slide right past the shown part's right edge, the crop moves and the pointer is inside;
  - the pan grows in small steps;
  - moves inside the shown part leave the zoom alone;
  - Direct touch does not follow.
- They pass.

## Not verified

- On a real phone against a real Host. The estimate drifts from the true Host pointer when:
  - the Host applies pointer acceleration (Windows "Enhance pointer precision");
  - the Host desktop size differs from the Stream size;
  - the pointer was moved by something else, such as the Host's own mouse.
  It only resyncs when the pointer reaches the picture's edge.
- The check needs a person with the phone and a Host. This machine has no phone session on a Host to look at, and the Apollo VM must not be started by agents.
