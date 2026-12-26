# F79: UI lab, `lumen --lab` (2026-12-25)

## Goal

Run lumen's own app window without a real Host, so its screens can be tried and pictured on this desktop: the desktop layout, and the Phone layout at iPhone size. The lab is in desktop builds only.

## What was built

- `crates/lumen-app/src/lab.rs`: the lab state, in its own folder `~/.config/lumen-lab` on Linux. `lab.toml` holds the Fake Hosts. `app/` is the app's config dir. `hosts/<uniqueid>/` holds each Fake Host's certificate. It never touches the person's lumen.toml. Discovery in the lab probes only the saved and Fake Host addresses. It uses no mDNS and no Tailscale.
- `crates/lumen-app/src/lab/host.rs`: the Fake Host. It answers HTTP and pinned HTTPS serverinfo. It runs the four pairing steps and waits for the PIN to be typed in the Lab window. It takes Apollo's one-time PIN. It lists apps and handles launch, resume and cancel. It speaks plain RTSP and ENet control, and sends the test pattern as video. A slow link means 400 ms replies, at most 15 fps, and a lost frame in 4.
- `crates/lumen-app/src/lab/pattern.rs`: the test pattern, coded as H.264 IDR frames of raw I_PCM macroblocks, 512x288. It has colour bars, a white bar that sweeps across, and a binary frame counter. No encoder is needed.
- `crates/lumen-app/src/lab/panel.rs`: the Lab window. It has the layout switch, the Fake Host list with On, Slow link, Unpair all and Remove, the PIN box with "Type lumen's PIN", and Make one-time PIN. It has Add fake Host, with a name, Sunshine or Apollo, On, Paired already and Slow link. It has File a task, with Bug, Feature or Tidy-up.
- `crates/lumen-app/src/lab/prompt.rs`: File a task. It runs `agent-runner plan add <B|F|C> "<text> (filed from the UI lab: layout, screen, window size; picture: path)"` in the repo the binary was built from, or in `LUMEN_LAB_REPO`. The runner is `LUMEN_LAB_AGENT_RUNNER`, or `agent-runner` on PATH. The picture is a PNG of the app window, kept under the lab dir's `pictures/`.
- `crates/lumen-app/src/shell/lab_window.rs`: the second window. The Phone layout is a fixed-size 393x852-point window, with the iPhone safe areas (59 top, 34 bottom). The mouse acts as one finger. `shell::phone_layout()` turns on the phone-only parts: touch as trackpad, the keyboard toolbar and the Edge menu.
- `crates/lumen-app/src/shell/gpu.rs`: gained a picture of the next frame, for the prompt.
- Small hooks in shell/mod.rs, app_events.rs, draw.rs, host_list.rs, window_open.rs, user_events.rs, window_events.rs, stream_input.rs and input_grab.rs. `main.rs` takes `--lab`.

## Checks run

- `cargo test -p lumen-app --test lab`: 5 tests, all pass. In the Phone layout and in the desktop layout, each:
  - Fake Hosts are found: two under Found nearby, and a paired one that is off under My computers, offline.
  - The Host list shows them inside the safe area, under the right group.
  - A Sunshine Fake Host pairs by the PIN typed into the Lab window. A cancelled pairing stops the Fake Host's wait.
  - An Apollo Fake Host pairs with its one-time PIN.
  - Both connect and list Desktop. Both stream test-pattern frames through the real Stream code and decoder; the right-hand bar decodes blue.
  - A wrong one-time PIN fails as a wrong PIN.
  - A Host added paired connects straight away. It survives off and on at the same address, is kept in lab.toml with its slow link, and Remove takes it out of the app's saved Hosts too.
  - The test pattern survives packetizing.
- Live check: `lumen --lab` ran inside a headless sway (`WLR_BACKENDS=headless`, gles2 renderer), with its own `XDG_RUNTIME_DIR` and a temporary `XDG_CONFIG_HOME`. So nothing opened on the person's screen and nothing in their config changed. A throwaway wlr virtual-pointer tool and wtype drove it, and grim took the pictures. Seen working:
  - The desktop layout's Host list (desktop-host-list.png).
  - The pairing sheet, with the Lab window's "Pairing waits" and Type lumen's PIN (desktop-pairing.png).
  - The paired Host moving to My computers. Connect, and the Stream of the test pattern at about 60 fps (desktop-stream.png).
  - Switching to the Phone layout during the Stream.
  - The phone Host list, with the status bar and home indicator kept clear (phone-host-list.png).
  - The Edge menu, opened by a mouse drag in from the left edge (phone-edge-menu.png).
  - End Stream with its confirm popup, which quits the app on the Fake Host.
  - Settings in the Phone layout (phone-settings.png).
  - File a task, saving a picture of the phone window and running the runner. The runner was set to /bin/echo for this check, so nothing was filed.

## Bugs found by the live check, and fixed

- Pairings were saved only when the lab closed. Now they are saved at once.
- A slow link lost a packet of every frame, so no frame ever arrived. Now one frame in 4 is lost.
- Bursts of 160 packets overflowed the receive buffer, and a slow pattern draw in debug builds, so the app showed a false "connection is too slow" notice. Now the packets are paced in groups of 8, and the pattern is drawn one row kind at a time.
- The Phone layout squeezed everything sideways. Wayland applies the size request at once, and winit then sends no Resized event. This is now handled as one change.
- The window picture crashed on a surface format that is not 4 bytes a pixel. Now 8-bit, 10-bit and half-float formats are read, and any other format gives no picture.

## Tried that failed

- Headless sway with the pixman renderer gave wgpu no usable surface. The gles2 renderer works.
- wlrctl and `swaymsg seat cursor` clicks never reached the app. A new pointer device per call races winit. That is why the throwaway virtual-pointer tool exists.
- wtype drops the first character of each call, for the same reason. So typing the one-time PIN into the app's own fields in the live check failed. The one-time PIN path is covered by the offline test.

## Pictures

- desktop-host-list.png: the desktop layout's Host list.
- desktop-pairing.png: the pairing sheet, with the Lab window beside it.
- desktop-stream.png: the Stream of the test pattern.
- phone-host-list.png: the Phone layout's Host list.
- phone-edge-menu.png: the Edge menu, opened from the left edge.
- phone-settings.png: Settings in the Phone layout.

## Not verified

- Real filing into this repo's plan. That would file a real task. The runner was /bin/echo. The argument building is unit-tested.
- Windows and macOS runs of `lumen --lab`. No such machine was used. The code compiles for them in scripts/check-targets.sh.
- Hyprland on the person's desktop floating the fixed-size phone window. Checked in sway only. A tiling manager may still tile it.
- Phone-only text that depends on the build, not the layout, stays desktop in the lab's Phone layout: Settings shows "Fit the window", the Host combos note, and light and dark following the phone.
- The Fake Host sends no sound. It answers no Apollo Host commands and no clipboard requests.
- The test pattern is always 512x288. In portrait it is letterboxed.
