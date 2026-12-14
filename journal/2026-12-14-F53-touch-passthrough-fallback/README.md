# F53: Touch passthrough falls back to Direct touch on a Host without pen and touch

## Why

Touch passthrough sends the phone's touches to the Host as real touch and pen events. A Host whose RTSP caps lack pen and touch (`HostCapabilities::pen_touch` false, as on an older Sunshine) ignores those packets. The person then sees a Stream where touches do nothing, and lumen says nothing.

F53 makes lumen fall back to Direct touch on such a Host, so the touches still move the pointer and click.

## What changed

- `crates/lumen-app/src/session.rs`: `SessionEvent::Started` now carries `pen_touch`, taken from `setup.host.pen_touch()`.
- `crates/lumen-app/src/shell/touch.rs`: new `touch_choice_for_host(choice, pen_touch)`, which gives Direct touch for Touch passthrough when `pen_touch` is false and leaves every other choice alone. `TouchTrackpad::host_takes_touch(pen_touch)` swaps the recogniser to Direct touch, releases what the old recogniser still held, and returns those release packets.
- `crates/lumen-app/src/shell/mod.rs`: the shell calls `host_takes_touch` on `Started` and sends the release packets.
- `crates/lumen-app/src/live_check.rs`: ignores the new field.

## When it happens

The fallback runs when the Stream starts (`Started`). The Host's caps are only known after RTSP, so it cannot happen earlier. Touches before the first frame send nothing anyway, so no touch is lost.

Once the Stream has fallen back, later restarts of the same Stream keep Direct touch, because it is the same Host.

The Touch setting itself is not changed: the choice the person made stays as it is, and only the mode used on the Stream falls back.

## Tests

`crates/lumen-app/tests/touch_modes_fallback.rs` has 3 tests:

- a Touch passthrough choice with `pen_touch` false sends an absolute mouse position, then left button down and up, on a tap;
- with `pen_touch` true the choice stays Touch passthrough;
- every Touch mode x `pen_touch` combination maps to the expected mode.

All 3 pass. `crates/lumen-app/tests/touch_modes.rs` still passes.

## Decision

The fallback is decided at Stream start, not per touch, so the recogniser is swapped once and the release packets go out at that moment.

## Not verified

- A real phone against an older Sunshine without pen and touch caps. There is no such Host or phone setup here, so only the unit tests above cover the fallback.
