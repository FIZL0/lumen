# F11: Portrait mode end to end

Date: 2026-12-11. Branch `task/T3`.

This makes Portrait mode work from the desktop app. A tall desktop is streamed at a tall size, either by asking the Host for a turned resolution or by turning the picture locally. A Key combo flips it during a Stream.

## What changed

- `crates/lumen-app/src/portrait.rs` (new): the choice of how to stream a tall desktop.
  - `Orientation` works out the shape of a size and applies it to a size. `wanted` says whether the phone follows the window's shape, or uses the Portrait setting or the Key combo.
  - `Strategy` has two cases.
    - `HostDisplay`: ask the Host for the turned size. This is Apollo with the Virtual display setting on, and serverinfo not saying VirtualDisplayCapable or DriverReady false.
    - `RotateLocally`: everything else, including all Sunshine. Keep the wide size and turn the presented picture a quarter turn clockwise, using lumen-render's existing Rotation.
  - `plan()` picks the strategy. `unrotate()` maps an absolute mouse position on a turned picture back to the Stream's axes, the same way the shader does.
  - `OrientationWatch` tells the phone app when the window changes shape. It is named this way because the glossary lists "rotation" as a word to avoid for Portrait mode.
- `crates/lumen-app/src/shell/mod.rs`:
  - The TogglePortrait Key combo action works during a Stream.
  - When the Host size changes, the Stream is set up again through the same restart path a window resize uses. That path is now one helper, `restart_stream`. Apollo with a Virtual display is relaunched, and the others are resumed.
  - When only the turn of the picture changes (Sunshine), the picture is turned and the Stream is not restarted.
  - Absolute mouse input uses `unrotate`.
  - On phones, a turn with a fixed resolution restarts the Stream. With follow-window resolution, the existing resize tracker already does that.
- `crates/lumen-app/src/config.rs`: new setting `portrait`, default off. The Host list screen has a "Portrait" checkbox in its settings grid.
- `crates/lumen-app/src/live_check.rs` and `scripts/live-check.sh`: new `--portrait` flag.
- `crates/lumen-app/tests/portrait.rs` (new): 7 tests. They cover landscape choice, portrait on Apollo, portrait on Sunshine with a turned picture, phone rotation events, the Sunshine fallback choice, the strategy read from serverinfo XML, and mouse mapping on a turned picture. All pass. clippy is clean.

## Verification

- `cargo test -p lumen-app`: the 7 portrait tests pass.
- Live check against the Test host (Sunshine 2026.1210 in Docker, 127.0.0.1:57989). The config dir was fresh. The PIN was entered with `scripts/test-host/pin.sh`.
  - Command: `lumen live-check 127.0.0.1:57989 --portrait --seconds 6`.
  - It paired and printed "portrait: asking for 1280x720 (the Host cannot turn its display), picture turned Cw90".
  - It streamed 1280x720 H.264 with the ffmpeg-vaapi decoder at 60.0 fps on average. Latency was about 6 ms.
  - This confirms the Sunshine fallback choice on a live Host.

## Not verified

- Apollo path. Asking Apollo for 1080x1920 with its Virtual display, and what Apollo does with a turned mode on `/resume` versus a relaunch. This needs Apollo, which only runs in the windows-vm container. Agents must not start that container, so this is left for a person.
- The turned picture on screen, and mouse clicks landing in the right place. The window was not opened, because the live check is headless and nobody was there to look. The mapping is covered by a unit test against the shader's formula.
- Phones following device rotation. No iOS or Android device was run. The logic is covered by tests only.
- Whether Sunshine honours scaleFactor. Not looked at, and not needed for this change.
