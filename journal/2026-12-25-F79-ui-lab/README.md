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

- `cargo test -p lumen-app --test lab`: 6 tests, all pass. The lab tests now take the phone size, safe areas and desktop size from the lab's own constants rather than copies. In the Phone layout and in the desktop layout, each (except the sixth, below):
  - Fake Hosts are found: two under Found nearby, and a paired one that is off under My computers, offline.
  - The Host list shows them inside the safe area, under the right group.
  - A Sunshine Fake Host pairs by the PIN typed into the Lab window. A cancelled pairing stops the Fake Host's wait.
  - An Apollo Fake Host pairs with its one-time PIN.
  - Both connect and list Desktop. Both stream test-pattern frames through the real Stream code and decoder; the right-hand bar decodes blue.
  - A wrong one-time PIN fails as a wrong PIN.
  - A Host added paired connects straight away. It survives off and on at the same address, is kept in lab.toml with its slow link, and Remove takes it out of the app's saved Hosts too.
  - The test pattern survives packetizing.
- `in_the_phone_layout_the_mouse_is_a_finger_that_opens_the_edge_menu`: runs the Phone layout's own mouse-as-finger code (`shell::lab_window::Finger`). A press, drag and release become one finger's touch that starts, moves and ends. A move with the button up is nothing. The mouse leaving with the button down cancels the touch. That touch, dragged in from the left edge, opens the Edge menu through the real touch code (`TouchTrackpad`).
- `scripts/check-targets.sh` passed (iOS, Android, Windows and macOS cross-checks).
- The whole `cargo test -p lumen-app` passed.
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
  - Pairing with Apollo's one-time PIN in the Phone layout, over a slow link: Make one-time PIN in the Lab window, then Pair, "Nobody there? Use Apollo's one-time PIN", the PIN and passphrase typed into lumen's own fields (the sheet moves up for the keyboard), and "Paired with apollo-box" with the Host under My computers (phone-paired-one-time-pin.png).

## Bugs found by the live check, and fixed

- Pairings were saved only when the lab closed. Now they are saved at once.
- A slow link lost a packet of every frame, so no frame ever arrived. Now one frame in 4 is lost.
- Bursts of 160 packets overflowed the receive buffer, and a slow pattern draw in debug builds, so the app showed a false "connection is too slow" notice. Now the packets are paced in groups of 8, and the pattern is drawn one row kind at a time.
- The Phone layout squeezed everything sideways. Wayland applies the size request at once, and winit then sends no Resized event. This is now handled as one change.
- The window picture crashed on a surface format that is not 4 bytes a pixel. Now 8-bit, 10-bit and half-float formats are read, and any other format gives no picture.

## Tried that failed

- Headless sway with the pixman renderer gave wgpu no usable surface. The gles2 renderer works.
- wlrctl and `swaymsg seat cursor` clicks never reached the app. A new pointer device per call races winit. That is why the throwaway virtual-pointer tool exists.
- wtype drops the first character of each call, for the same reason. The first try at typing the one-time PIN into lumen's fields failed for that; it worked once each call began with a spare first character.

## Pictures

- desktop-host-list.png: the desktop layout's Host list.
- phone-paired-one-time-pin.png: apollo-box paired with its one-time PIN in the Phone layout.
- desktop-pairing.png: the pairing sheet, with the Lab window beside it.
- desktop-stream.png: the Stream of the test pattern.
- phone-host-list.png: the Phone layout's Host list.
- phone-edge-menu.png: the Edge menu, opened from the left edge.
- phone-settings.png: Settings in the Phone layout.

## Decisions

- The Fake Host is new code in `src/lab/host.rs`, not `tests/mock_host` reused as the task said. Code under `tests/` cannot be built into the `lumen` binary, and `--lab` needs it in the binary. It follows mock_host's shape (serverinfo, applist, pairing, launch) and adds what mock_host lacks: Apollo's one-time PIN, RTSP, ENet control and video. tests/mock_host was left alone, so other tasks' tests do not change.
- The desktop layout is lumen's normal desktop window (the layout concept K4 chose), opened at 1280x800. Nothing in it is lab-only.
- Kept beyond the task's words, as parts of what it asked:
  - Unpair all on each Fake Host, to pair the same Host again.
  - Frames sent, to see the Stream is live.
  - Bug, Feature and Tidy-up, because `agent-runner plan add` needs a kind.
  - The `LUMEN_LAB_REPO` and `LUMEN_LAB_AGENT_RUNNER` overrides, so checks file nothing real.
  - The window picture in `shell/gpu.rs`, the picture the prompt sends.
  - The `rusty_enet` dependency, for the Fake Host's control stream.
- Accepted as they are:
  - A Fake Host added while off keeps its port without holding it, so another program could take it. Then turning it on fails, and the Lab window shows the error.
  - Removing a Fake Host in use ends the Stream or pairing, as a real Host switched off would.

## Spec review

A fresh reviewer read the diff and the brief. It also said a half-float window picture would come out dark for want of a
linear-to-sRGB step; that is not so: lumen writes encoded sRGB values into every surface format it picks, a half-float one
too, and the headless sway surface here was half-float (the 8-byte rows that crashed the first picture), whose picture
matched the screen. Fixed from it:

- A test now runs the Phone layout's own code (see above).
- Settings and the Host key combos page now ask `phone_layout()` instead of the build. So in the lab's Phone layout they show "Fit this screen", no Input grab row, and the phone note for Host key combos.

## Not verified

- Real filing into this repo's plan. That would file a real task. The runner was /bin/echo. The argument building is unit-tested.
- Windows and macOS runs of `lumen --lab`. No such machine was used. The code compiles for them in scripts/check-targets.sh.
- Hyprland on the person's desktop floating the fixed-size phone window. Checked in sway only. A tiling manager may still tile it.
- Other spots that still ask the build, not the layout, whether it is a phone (keep awake, the first window's size, the More keys row's place, the key combo prefix hint): in the lab's Phone layout they act as on the desktop. Not looked at one by one.
- The Fake Host sends no sound. It answers no Apollo Host commands and no clipboard requests.
- The test pattern is always 512x288. In portrait it is letterboxed.
