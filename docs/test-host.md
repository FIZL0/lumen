# Virtual test host

lumen's virtual test host is a headless Sunshine running in a Docker container on this machine. Live checks
run against it, so they prove lumen against a real host protocol without touching a person's own hosts.
Agents must never point a live check at a person's host. Only the virtual test host is a valid target.

The scripts live in `scripts/test-host/`. This page covers how to run them.

## Requirements

- Linux with Docker, and BuildKit enabled (the Dockerfile uses heredocs).
- `curl`, `jq`, and `ss` (from iproute2).

## Start and stop

```
scripts/test-host/up.sh                    # build the image if needed, start the container, wait for serverinfo
curl http://127.0.0.1:57989/serverinfo     # serverinfo XML, hostname lumen-test-host
scripts/test-host/down.sh                  # remove the container
```

`up.sh` builds the image on first use, which takes a few minutes because it runs `apt install`. It starts the
container `lumen-test-host`, waits up to 60 s for serverinfo, and prints the URLs. If one of the
ports below is already in use on this machine, it prints which port it waits for, checks every 0.5 s, and waits
up to 15 s for all the ports together before it refuses to start. The port check needs `python3`.

`down.sh --purge` also deletes the state folder (see below).

To reach the Test host from another device, such as a phone, set `TEST_HOST_BIND=<address>`. `up.sh` then
publishes the client ports on that address too, besides `127.0.0.1`. The web UI stays on `127.0.0.1` only. Docker 29
needs the extra address published before `127.0.0.1` for a TCP port, and `up.sh` does that. The firewall needed for
a Tailscale address is in `docs/iphone.md`.

## The image

`scripts/test-host/Dockerfile` builds on LizardByte's `lizardbyte/sunshine:latest-ubuntu-24.04`, pinned by digest.
At the time of writing the pin is Sunshine 2026.1210 (nightly). To move to a newer Sunshine, pull the new base
image and update the digest in the Dockerfile.

The image adds:

- Xvfb on display `:99`, at `TEST_HOST_RES` (default `1920x1080`),
- openbox, an xterm and an xclock,
- a PulseAudio null sink, so there is something to capture.

The entrypoint has two fixes for state folders that are kept between starts:

- (a) The stale PulseAudio pid file in the kept state folder (`$HOME/.run/pulse`) is deleted before PulseAudio
  starts. Before this fix PulseAudio failed to start ("Daemon startup failed") on every start after the first with
  the same state folder, so the Stream had no audio at all.
- (b) `TEST_HOST_PORT` is now passed on Sunshine's command line. sunshine.conf is written only on first start, and a
  state folder made with another port kept that port.

Sunshine's config is generated on first start:

- capture is `x11`, encoder is `software` (libx264). Only H.264 is offered (unless `hevc_mode = 2`, see below); serverinfo shows no HEVC or AV1. The software encoder does offer H.264 High 4:4:4 (ServerCodecModeSupport 262145 = 0x40001, the 0x40000 bit being 4:4:4), so a 4:4:4 Stream can be checked here.
- the app list is only `Desktop`.

## HEVC and AV1: the GPU encoder

`TEST_HOST_ENCODER=vaapi scripts/test-host/up.sh` hands this machine's GPU render node (`/dev/dri/renderD128`, or
`TEST_HOST_RENDER_NODE`) to the container and runs Sunshine with `encoder=vaapi` for that start. The image has
Mesa's VA-API drivers. On this desktop's Radeon RX 9070 XT, serverinfo's `ServerCodecModeSupport` is then 197377:
H.264, HEVC Main and Main10, AV1 Main 8-bit and 10-bit. Use it for an AV1 or HEVC Stream check. It is opt-in: the
default stays the software encoder, which needs no GPU. Only the render node is passed, not a display.

`scripts/iphone-check.sh host` and `scripts/live-check.sh --test-host` pass `TEST_HOST_ENCODER` through, so
`TEST_HOST_ENCODER=vaapi scripts/iphone-check.sh host` starts the phone's Test host with AV1.

For a HEVC 4:4:4 Stream, this desktop's VA-API encoder offers no 4:4:4 (ServerCodecModeSupport 197377), so use the software
encoder. Start the Test host once with `scripts/test-host/up.sh`, add the line `hevc_mode = 2` to
`scripts/test-host/state/home/.config/sunshine/sunshine.conf` (git-ignored; it is kept between starts, so remove the line or
run `down.sh --purge` afterwards), and restart the container. ServerCodecModeSupport is then 786689 (0xC0101): H.264, HEVC
Main, H.264 4:4:4 and HEVC 4:4:4 (HEVC is encoded with libx265). Without that line, Sunshine offers H.264 only for the
software encoder. A lumen live check on Linux got HEVC 4:4:4 at 1920x1080, 60 fps from it (F83, 2026-12-26). Host time
was about 8-12 ms.

## Ports

The test host uses base port **57989**, not Sunshine's default 47989. This machine already runs the person's own
Sunshine on the default ports (47984, 47989, 47990, 48010), so the test host must not use them.
Change the base with `TEST_HOST_PORT` (between 1030 and 65500).

| Service           | Port (base 57989) | Protocol |
|-------------------|-------------------|----------|
| HTTPS             | 57984             | TCP      |
| HTTP (serverinfo) | 57989             | TCP      |
| Web UI            | 57990             | TCP      |
| RTSP              | 58010             | TCP      |
| Video, control, audio | 57998-58000   | UDP      |

All ports are published on `127.0.0.1` only, unless `TEST_HOST_BIND` is set (see Start and stop).

Use host `127.0.0.1` and port **57989** for the check. Sunshine advertises `HttpsPort` 57984 in serverinfo.
Do not use `http://127.0.0.1:47989/serverinfo` in a check: that is the person's real host.

## State

`scripts/test-host/state/` holds the test host's state. It is gitignored and its mode is 700. It contains:

- `credentials.env`: the web UI user (`lumen`) and a random password, generated on first start. The container
  reads it from the mount, not from the environment.
- `host.env`: `TEST_HOST_ADDR` and `TEST_HOST_PORT`, which `pin.sh` reads.
- `home/`: Sunshine's config, its certificate, and the paired clients.

State survives `down.sh`. `down.sh --purge` deletes it. Never commit or log the contents of the state folder.

Gotcha: two Test hosts started from one worktree share `state/host.env`, and the last one started wins. `pin.sh` and the other helpers then talk to that one, even after it has stopped. `scripts/windows-wine-check.sh` starts its own Test host, so run such a check first, or restart the first Test host after it.

## Pairing without a person

Pairing needs a PIN, which normally a person types into Sunshine's web UI. A live check does this itself:

1. The client starts its pairing request: `/pair?...phrase=getservercert...`. It blocks until the PIN arrives. The
   client chooses the PIN.
2. The check runs `scripts/test-host/pin.sh <PIN> [device-name]`.

`device-name` is the `devicename=` the client sent. Without it, the one waiting request is used. `pin.sh` waits up
to `TEST_HOST_PIN_WAIT` seconds (default 30) for the request to appear. It exits 0 when Sunshine accepts the PIN.

This Sunshine lists waiting requests at `GET /api/pin` and needs the chosen request's `pairing_id` with the PIN.
Hosts without that list (older Sunshine, Apollo) get the PIN alone.

Verified: a throwaway Python client was paired this way. The PIN was accepted, and an HTTPS serverinfo call with
the client certificate showed `PairStatus 1` and an applist with `Desktop`.

If a client gives up halfway through pairing, Sunshine keeps that session and answers the next request from the
same client with 409 "A pairing session with this uniqueid already exists". Restart the host to clear it
(`scripts/test-host/down.sh` then `scripts/test-host/up.sh`; paired clients and credentials are kept).

The client half of pairing is lumen's own pairing code: the test host only scripts the person's half (the PIN).

## Desktop live check (`scripts/live-check.sh --test-host`)

This is a Live check, run by a person or an agent by hand. It is not part of the test gate. It needs no Host and no
person. Run it against the Test host only.

1. Builds lumen (release).
2. Starts the Test host with `TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh`.
3. Runs a Pairing with a fresh lumen identity, kept in a temporary config dir that is deleted afterwards. The script
   picks a random PIN, gives it to lumen in the environment variable `LUMEN_PAIR_PIN`, and enters it with
   `scripts/test-host/pin.sh <PIN> lumen`. The PIN is never printed.
4. Runs `lumen live-check 127.0.0.1:57989 --send-input --save-frame target/live-check/test-host-frame.png --min-fps 30`.
   This streams the Desktop app at 1280x720, 60 fps, for 10 s.
5. Counts the Input packets in the Test host's log.
6. Removes the container with `scripts/test-host/down.sh`. The state is kept, so paired clients and credentials stay.
   This also happens when the check fails.

If a container named `lumen-test-host` already exists, `up.sh` refuses to start and the script stops without touching it.

What it prints:

- Per-second fps, latency, round trip, Host and decode time.
- Average decode time and latency.
- The input round trip.
- The saved frame's path, size and brightness spread.
- `lumen logged N lumen_audio warnings`.
- `the Test host decoded N input packets`.
- `live-check --test-host: OK`, or `FAILED`.

It exits 1 when:

- Pairing fails.
- No frame is decoded.
- The average decoded fps is below 30.
- The saved frame is blank: one flat colour, meaning a brightness spread (the standard deviation of luma, 0-255)
  below 2.0.
- The Host logged no Input packets.
- lumen logged 10 or more lumen_audio warnings (0-9 pass).

About the input round trip: the Test host has no `/dev/uinput` (on purpose), but input still changes its screen:
Sunshine falls back to XTest, which acts on the container's Xvfb only. live-check does not measure input-to-picture
time. Instead, lumen moves the pointer 8 px right and back every 100 ms, and reports the Control stream's round trip
while that input is sent. That is the time the Host takes to
acknowledge a packet on the path every Input packet takes. Delivery is checked separately, by counting the Host's
debug log lines `--begin <kind> packet--`.

Audio: the check plays the Test host's sound (silence) through this machine's audio output. It fails on 10 or more
lumen_audio warnings, which would mean the output is flooding the log again (tasks B4, B7). `--no-audio` is still a
live-check option for other runs. `scripts/test-host/audio-tone-live.sh` plays a tone, see below.

Options after `--test-host` go to the live check and override the defaults, for example `--seconds 20`,
`--size 1920x1080` or `--portrait`. `TEST_HOST_PORT` and `TEST_HOST_NAME` are honoured.

Result measured on this machine on 2026-12-11: 585 frames in 10.1 s, 57.7 fps average, decode 8.8 ms average
(ffmpeg-vaapi), latency about 17 ms, input round trip 2.9 ms, 99 Input packets decoded by the Host, and a frame of
1280x720 with brightness spread 93.7 (the xterm and xclock visible).

The new live-check options work against any Host: `--send-input`, `--save-frame FILE.png`, `--min-fps N`,
`--no-audio`, and the `LUMEN_PAIR_PIN` environment variable (4 digits, used only when the Host is not yet paired).

## Checking that decoded audio carries sound (`scripts/test-host/audio-tone-live.sh`)

This is a Live check, run by a person or an agent by hand. It is not part of the test gate. Run it against the Test
host only.

1. The script starts its own Test host: container `lumen-test-host-tone`, base port 59989. It does not touch a Test
   host another check uses.
2. It pairs a fresh Client identity, kept in a temporary folder that is deleted afterwards. The script picks the PIN
   and enters it with `pin.sh`. The PIN is never printed.
3. It runs the example `crates/lumen-proto/examples/audio_tone_live.rs`. Once Sunshine has made its Stream sink
   `sink-sunshine-stereo`, the script loads PulseAudio's `module-sine` into it. The tone is `TONE_HZ` (default 1000).
4. The example decodes the Opus audio with lumen-audio. It looks at 100 ms windows per channel.
   - It passes when 10 windows in a row (1 s) are louder than -40 dBFS on both channels, and at least 0.9 of each
     window's energy sits at the tone frequency (Goertzel).
   - It fails after 30 s without that, or with no audio within 20 s.
5. The container is removed at the end, whether the check passes or fails.

`PLAY_HZ=1500` plays another tone than the one listened for. The check must then fail. This is the negative control.

The analysis has unit tests: `cargo test -p lumen-proto --example audio_tone_live`.

Result measured on 2026-12-14: two passing runs, both the same. First audio 2.0 s after the control stream. The tone
was heard at once, left and right at -9.1 dBFS, with 0.975 of the energy at 1000 Hz. 200 Opus packets, 0 lost, 0
errors, encryption 0x5. Negative control (`PLAY_HZ=1500`, listening for 1000): 310 windows, all loud, none with the
tone. It failed after 30 s, as it should.

## Checking input packets

This is a Live check, run by a person or an agent by hand. It is not part of the test gate. Run it against the Test
host only.

1. Start the Test host with debug logging: `TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh`.
   This sets Sunshine's `min_log_level` to debug for that run. It is passed on Sunshine's command line, so the saved
   config is not changed. Debug logs every input packet Sunshine decodes.
2. Run the check: `scripts/test-host/input-live.sh <pairing-dir>`.
   It builds and runs the example `crates/lumen-proto/examples/input_live.rs`. The example sets up a Stream (launch,
   RTSP, ENet control stream) and sends 16 input packets, 150 ms apart so Sunshine does not batch two of a kind:
   - key down and up for A with Shift,
   - Right Ctrl (an extended key),
   - UTF-8 text "lumen héllo ✓",
   - absolute mouse,
   - relative mouse,
   - left button down and up,
   - vertical scroll 120 and -30,
   - horizontal scroll -120,
   - touch down and up,
   - pen down and up.
3. The script then reads `docker logs` since the start. It folds each `--begin <kind> packet--` block onto one line
   and compares the list with the expected one in the script. It fails on any difference, on "Failed to verify tag",
   on "malformed input packet", or on an "Ignoring touch/pen input" line. Exit 0 prints
   `input-live: OK, the Host decoded all 16 input packets as sent`.

An empty pairing dir makes the check pair first. The script enters the PIN itself with `pin.sh`. Keep the pairing dir
outside the repo, as in the Stream setup check.

## Checking a 4:4:4 Stream (`scripts/test-host/yuv444-live.sh`)

This is a Live check, run by a person or an agent by hand. It is not part of the test gate. It needs no Host and no
person. Test host only: the script starts its own Test host, container `lumen-test-host-444`, base port 60989, and
removes it at the end. It does not touch a Test host another check uses.

1. Builds lumen (release) and starts the Test host. Its software encoder offers H.264 High 4:4:4 (see Sunshine's
   config above).
2. Opens a white xterm with small red, green, blue, magenta, cyan and yellow text on the Host's screen. It saves the
   Host's own screen with `xwd` as the truth.
3. Streams 1920x1080, the Host's size, so nothing is scaled, twice with fresh lumen identities:
   - with Chroma Auto, which must ask for 4:4:4. This desktop's VA-API cannot decode 4:4:4, so ffmpeg-software decodes it;
   - with Chroma 4:2:0 as the control, decoded by ffmpeg-vaapi.
   Each run saves its last decoded frame. The script sets `LUMEN_LOG=info`, because lumen logs its chroma choice at
   that level, and the default is warn.
4. Crops the text window in each frame and compares it with the truth (RMSE, ImageMagick).
5. Removes the container with `scripts/test-host/down.sh`, whether the check passes or fails.

It passes when the Auto run asked for 4:4:4, the control asked for 4:2:0, and the 4:4:4 frame's error is below 0.6
of the 4:2:0 frame's. The frames, the truth and the crops stay in `target/live-check/yuv444/` to look at.

Result measured on 2026-12-17, two runs: RMSE 4:4:4 0.0148 and 4:2:0 0.0714, about 5 times lower. Both streamed at
30 fps, with latency about 6 to 9 ms. By eye, 4:4:4 matches the Host's screen, and 4:2:0 makes the red and green
text darker and smeared (`journal/2026-12-17-T74-test-hosts/yuv444-vs-420.png`: top the Host's screen, middle
4:4:4, bottom 4:2:0).

The check compares the decoded frame, converted on the CPU. It does not look at lumen's window, so the GPU path
of a 4:4:4 picture in a window is checked by the next section, `scripts/test-host/yuv444-window-live.sh`.

## Checking a 4:4:4 picture in lumen's window (`scripts/test-host/yuv444-window-live.sh`)

This is a Live check, run by a person or an agent by hand. It is not part of the test gate. It needs no Host and no
person. It runs a headless sway at 1920x1080 in a runtime folder of its own, so nothing opens on the person's screen.
Test host only: the script starts its own Test host, container `lumen-test-host-444w`, base port 58989, and removes
it at the end. It does not touch a Test host another check uses.

1. Builds lumen (release), starts the headless sway and the Test host. The Test host's software encoder offers
   H.264 High 4:4:4.
2. Opens a white xterm with small red, green, blue, magenta, cyan and yellow text on the Host's screen. It saves the
   Host's own screen with `xwd` as the truth.
3. Pairs two fresh lumen identities, and streams a fixed 1920x1080 Stream to each, so the window shows it 1:1:
   - with Chroma Auto, which must ask for 4:4:4. This desktop's VA-API cannot decode 4:4:4, so the Auto Stream is
     decoded in software;
   - with Chroma 4:2:0 as the control.
4. For each identity, runs `lumen connect` to open the window. After 8 s, `grim` takes a screenshot of sway's output.
   That screenshot is what the presenter drew.
5. Crops the text window in each screenshot and compares it with the truth (RMSE, ImageMagick).
6. Stops lumen and sway, and removes the container with `scripts/test-host/down.sh`, whether the check passes or fails.

It passes when the Auto window asked for 4:4:4, the control asked for 4:2:0, and the 4:4:4 screenshot's error is below
0.6 of the 4:2:0 one's. The outputs stay in `target/live-check/yuv444-window/`. `compare.png` there has three rows:
top the Host's screen, middle the 4:4:4 window, bottom the 4:2:0 window. The script needs sway, grim, ImageMagick
(`magick`), docker, curl and jq.

Result measured on 2026-12-17 (T80): RMSE 4:4:4 0.0147, 4:2:0 0.0842, so the 4:4:4 error is about 6 times lower. The
Auto window logged `ffmpeg-vaapi: the device cannot decode this 4:4:4 stream (yuvj444p); decoding in software`. The
software frames reach the presenter as full-size Yuv444 planes, so the window shows the GPU's YUV 4:4:4 to RGB
conversion. By eye, the 4:4:4 window matches the Host's screen, and 4:2:0 makes the red and green text darker and
smeared (`journal/2026-12-17-T80-yuv444-window/yuv444-window-compare.png`).

Limits: the sway is headless on this desktop's AMD GPU (radv), not the person's Hyprland. The Host's text cursor
appears in the streamed pictures but not in xwd's truth, in both runs alike.

## Looking at the virtual screen

```
docker exec -e DISPLAY=:99 lumen-test-host xwd -root -silent > desk.xwd
magick desk.xwd desk.png
```

Logs: `docker logs lumen-test-host`.

## Using the real app without a person (`scripts/app-user.sh`)

This is what runner.toml's `[app_user]` block calls, for agent-runner's app-use tasks. The commands:

- `scripts/app-user.sh start`: leaves lumen running in a headless sway, on its Host list, paired with a
  Test host of its own (container `lumen-test-host-app`, base port 62989) under a fresh Client identity.
- `scripts/app-user.sh input click:850,354 "type:hello" key:enter`: sends the steps in order.
- `scripts/app-user.sh shot /path/to/file.png`: writes a screenshot.
- `scripts/app-user.sh stop`: ends the session.
- `scripts/app-user.sh start fresh`: the same, but as on a first start: lumen has no settings, no Client identity and
  no Host. The Test host is at 127.0.0.1:62989; type a pairing's PIN into it with `scripts/test-host/pin.sh PIN`.
- `scripts/app-user.sh window tall|half|short|full`: resizes lumen's window (a floating sway window: tall 608x1080,
  half 960x1080, short 700x320); `full` goes back to the whole screen.
- `scripts/app-user.sh clipboard set TEXT` and `clipboard get`: put TEXT in the clipboard lumen pastes from, or print
  the clipboard's text. It is the headless sway's clipboard, never the person's.
- `scripts/app-user.sh host stop|start|restart|forget`: stop, start, restart, or make forget every paired device, the
  Test host container `lumen-test-host-app`, and nothing else. The Host list shows a stopped or started Test host
  only after Look again; a Test host that forgot lumen shows it only once lumen connects.

These commands exist because the app user missed problems it had no command for (see
`docs/research/app-use-comparison.md`).

All steps are listed by `scripts/app-user.sh help`.

Everything runs in one systemd user service, `lumen-app-user`, so `stop` ends all of it, and it ends by itself
after 3 hours. One session at a time on the machine.

lumen runs in a network namespace (pasta) with only loopback and the Test host's ports, so no search or typed
address reaches a real Host, even with the LAN and Tailscale searches turned on in Settings. It has no session
bus and no sound device.

Don't run it at the same time as `desktop-check.sh` in the same worktree: both use `scripts/test-host/state/`.

Limits of this path: a restart (stop, then start) begins with a fresh config, so settings that survive a restart
cannot be tried; no sound; no Apollo features (the Test host is Sunshine), except with `start apollo` below.

Shared code with `scripts/desktop-check.sh` is in `scripts/desktop-check/session.sh`, `vkbd.py`, `vpointer.py`.
`scripts/desktop-check/app-states.sh` holds app-user.sh's own state commands: `window`, `clipboard`, `host`.

### With the Apollo test host (`scripts/app-user.sh start apollo`)

For Apollo features (Clipboard sync, an App drop-down with more than one app), an app-use task that has the
Apollo test host (`--needs apollo`) runs:

```sh
scripts/apollo-host/up.sh             # start it first: start apollo refuses when its serverinfo does not answer
scripts/app-user.sh start apollo
scripts/app-user.sh shot              # and input, window, clipboard as above
scripts/app-user.sh stop              # unpairs the Client
scripts/apollo-host/down.sh
```

- It pairs a fresh Client identity with the Apollo test host as `lumen-app-user`: `lumen live-check` against
  `APOLLO_HOST_ADDR:APOLLO_HOST_PORT` from `host.env` (base port 27989), with `scripts/apollo-host/pin.sh` entering the PIN (and granting every
  permission). While the live check answers 403 (the grant has not landed yet), it runs the live check again,
  already paired, 1 s apart, for up to 20 s. Any other error fails at once. When the 403s run out, start fails and names
  `pair.log` and `apollo-pin.log` (in `target/app-user/`). Verified on 2026-12-24 (T126) with the grant held back 15 s: the first launch got 403, and the second live check decoded 35 frames.
  Verified on 2026-12-28 (T179): five starts in a row all opened lumen, and the first of them got a 403 and passed on the retry.
- No Test host is started, and `host stop|start|restart|forget` are refused.
- lumen runs in the desktop's own network, not in the pasta namespace: the Stream's video comes only through the
  container's bridge address (172.17.0.x), which the namespace cannot reach. lumen.toml holds only the Apollo test
  host, with sound and the LAN and Tailscale searches off, so lumen looks for no other Host. A typed address would
  reach other computers, so type none.
- `stop` (and the 3-hour end) unpairs every Client named `lumen-app-user` or `lumen-app-user (N)` with
  `scripts/apollo-host/unpair.sh`, and prints what it unpaired. With the Apollo test host already stopped, the
  Client stays paired: start it again and run `scripts/apollo-host/unpair.sh lumen-app-user`.
- On the Host list the Apollo test host shows under the VM's Windows computer name. On a phone or in the
  UI lab's Phone layout, its "..." menu's App drop-down lists Desktop (default), Steam Big Picture and Virtual Display; a computer's
  pane has no App row, so pick the app on a phone or in the UI lab's Phone layout.

Status: verified on 2026-12-24 (T124): `start apollo` paired and opened lumen, the Host list showed the Apollo test
host, its App drop-down listed the three apps, `host stop` was refused, and `stop` unpaired `lumen-app-user`.

### Sound from the app (`APP_USER_SOUND=1`)

`APP_USER_SOUND=1 scripts/app-user.sh start apollo` makes lumen play the Stream's sound (lumen.toml `audio = true`)
into a PipeWire null sink of its own, `lumen-app-user-sound`. PipeWire's ALSA plugin is pointed at that sink, so the
speakers never get the sound. `pw-record` records the sink's monitor to `target/app-user/sound.wav` (48 kHz, 16-bit,
stereo) until `stop`, and `stop` unloads the sink. It needs `pactl` and `pw-record`. Without `APP_USER_SOUND`,
nothing changes: no sound device, and `ALSA_CONFIG_PATH=/dev/null`. Then `scripts/tone-check.py FILE.wav HZ` (needs
numpy) checks the WAV for a tone: a 100 ms window holds the tone when each channel is louder than -40 dBFS, its
loudest frequency is within 1 % of HZ, and at least 0.9 of its energy is within 1 % of HZ plus the Hann window's
20 Hz main lobe. Ten windows in a row pass. The band is wider than `audio_tone_live`'s exact Goertzel bin because the
app's adaptive playback rate shifts pitch by up to 0.5 %; an exact-bin check lost up to half the tone's share on a
1000 Hz tone that came out at 1000 to 1005 Hz. The loudest-frequency rule keeps a 1020 Hz control failing. Verified
on 2026-12-25 (T133): see journal/2026-12-25-T133-app-sound-tone/README.md.

### lumen on X11 (`APP_USER_X11=1`)

`APP_USER_X11=1 scripts/app-user.sh start apollo` runs lumen on X11: sway starts Xwayland, and lumen runs without
`WAYLAND_DISPLAY`, so its window is an X11 window. It can be set for `start`, `start fresh` and `start apollo`, and needs
Xwayland. The X display's name is in `$XDG_RUNTIME_DIR/lumen-app-user/x11-display`. Read lumen's clipboard there with
`DISPLAY=<that> xclip -o -selection clipboard`; `clipboard get` reads sway's Wayland clipboard instead. With
`LUMEN_LOG=debug`, the clipboard requests go to `target/app-user/lumen.log`. Verified on 2026-12-25 (T137) with
`start` and `start apollo`, not with `start fresh`. See journal/2026-12-25-T137-host-copy-on-x11/README.md.

### Wake with a simulated sleeping computer (`scripts/wake-check.sh`)

`scripts/wake-check.sh` (T161, 2026-12-26) starts lumen with `scripts/app-user.sh` and gives its network namespace a
virtual LAN: a veth pair whose far end is a sleeping computer's network card, with the saved MAC and no IP address
(`scripts/wake-check/sleeping_nic.py`). The Test host starts only after that card got the magic packet, and after
`BOOT_SECONDS` (default 20). It checks a Wake from an offline row, a restart during a Stream, and a Wake after a lost
Stream: the row must turn online with nothing pressed. Output goes to `target/wake-check/`. Not covered: a real network
card, firmware and an operating system that sleep and wake. With T161's fix all three cases pass; on main before it, the Wake case failed (the row stayed Offline until Look again).

### Wake with a virtual computer that sleeps (`scripts/wake-vm-check.sh`)

`scripts/wake-vm-check.sh` (T167, 2026-12-28) starts lumen with `scripts/app-user.sh` and a virtual machine (QEMU/KVM in a container, `scripts/wake-check/vm/`) with Linux and the Test host's system. The machine really suspends to RAM and resumes, and its Host goes on from where it was. Its network card has the saved MAC; `scripts/wake-check/vm_card.py` takes the magic packet and tells QEMU to wake the machine. It checks a Wake from an offline row, and a Wake after a Stream was lost during a suspend: the row must turn online with nothing pressed, then a Stream must start. All 13 checks passed on the final run. Output goes to `target/wake-vm-check/`. The first run builds an image of about 2 GB (lumen-wake-vm). Not covered: a physical network card and firmware, Wake from Host details, and macOS, Windows, iOS and Android Clients.

### A network drop during a Stream (`scripts/network-drop-check.sh`)

`scripts/network-drop-check.sh` (T165, 2026-12-28) starts lumen with `scripts/app-user.sh`, and runs a second lumen
window in a network namespace that reaches the Test host only over a virtual cable to a router
(`scripts/network-drop-check/router.py`). It takes lumen's end of the cable down during the Stream, so the kernel
refuses the sends, and brings it back: 2 s (the same Stream goes on), 8 s with the address removed (the Reconnect
notice, then the Stream again), and 6 s back with another address (the Stream comes back). After each one the Host's
desktop colour must show in lumen's window. Output goes to `target/network-drop-check/`. Not covered: a real network
card and driver, other systems than Linux, and an outage longer than about 34 s. Exit status 2 means the
Test host crashed or hung, or did not answer the first connect, which voids the run: run it again. When no first Stream
starts, the script prints lumen's logged reason and keeps that run's logs and a screenshot in
`target/network-drop-check/no-stream-DATE-TIME/` (B117). Passed 2026-12-28 (T165), 8 runs in a row.

## Limits

- No `/dev/uinput` is passed into the container, on purpose. Uinput devices would appear on this machine's real
  desktop. Input from a stream reaches the Xvfb screen through Sunshine's XTest fallback (libXtst), because the
  container has no `/dev/uinput` or `/dev/uhid`. The log still says "linux-uhid-uinput backend", which is misleading.
  Checked on 2026-12-21: typed text appeared in an xterm, a right click opened the openbox menu, and Super+D hid and
  then showed all windows. Super reaches the Host only while lumen's Input grab is on (Key combo Ctrl+Alt+Shift+Z
  toggles it); with the grab off, Super+D sends only D. Scroll, touch and pen were not checked. To check again, run
  `scripts/app-user.sh`, then take a screenshot with `xwd` as in "Looking at the virtual screen".
- Audio is a null sink. Nothing is heard.
- Software encoding only.

## Apollo test host on this desktop

The Apollo test host is Apollo 0.4.6 in this desktop's `windows-vm` container: dockurr/windows, Windows Server 2025
evaluation, 4 GB RAM. The person lifted the ban on `windows-vm` for this (T116), because the T490 test bench was offline then. The host stays on this desktop.
`scripts/apollo-host/up.sh` sets it up. The installer is pinned by sha256 in that script.

Start and stop:

```
scripts/apollo-host/up.sh             # first run: publishes Apollo's ports, installs Apollo, a few minutes
scripts/apollo-host/down.sh           # stop windows-vm; keeps its disk and Apollo
scripts/apollo-host/down.sh --purge   # also uninstalls Apollo and deletes the desktop's state; windows-vm and its disk stay
```

Docker cannot add ports to a container, so the first `up.sh` recreates `windows-vm` once. The new container has the
same image, settings, bind mounts (the VM's disk and its `oem` folder), devices and stop timeout, and the same
bindings as before (ssh on 127.0.0.1:2222, the screen on 127.0.0.1:8006), plus Apollo's ports. The old container is
kept under the name `windows-vm-before-apollo` until the new one boots and answers ssh. `up.sh` refuses to recreate a
container with settings it does not copy (privileged, sysctls, other networks or another command). It copies the memory and CPU limits too (`--memory`, `--memory-swap`, `--cpus`).
Then `up.sh` starts the VM, waits for its ssh, installs Apollo if `C:\Program Files\Apollo\sunshine.exe` is missing, and waits for serverinfo on 127.0.0.1.
A later run only starts the VM: it took about 10 s in the test.

Ports: this desktop's own Sunshine (the person's) has 47984-48010, and the Test host has 57989. So Apollo uses base
port 27989 (`APOLLO_HOST_PORT`), below the ephemeral range (32768 and up):

- TCP 27984 (HTTPS), 27989 (HTTP serverinfo), 27990 (web UI), 28010 (RTSP),
- UDP 27998-28010 (video, control, audio).

The web UI (27990) is published on 127.0.0.1 only. The other ports are published on `APOLLO_HOST_BIND` (default
127.0.0.1). Add a tailnet or LAN address there, space separated, for a phone or the Mac. T129 (2026-12-25) tried a LAN
address (`APOLLO_HOST_BIND="127.0.0.1 192.168.0.x"`): serverinfo answered there from this desktop. A tailnet address is not
tried. B154 (2026-12-29) paired and streamed over a LAN address from the T490. A later `up.sh` without that address drops its ports again. It recreates the container (a few minutes), since it
removes the Apollo port bindings that `APOLLO_HOST_BIND` no longer lists.

Stream from the container's Docker bridge address (172.17.0.x), which `up.sh` writes to `host.env`. dockurr/windows
forwards every port there, TCP and UDP, to the VM. Through the published 127.0.0.1 ports a Stream pairs and launches,
but no video arrives (Docker's loopback UDP relay, T116), so 127.0.0.1 is only for serverinfo and the web UI. The
bridge address can change when the container restarts; `up.sh` writes it again each time.

The VM's screen is at http://127.0.0.1:8006. Its ssh is on 127.0.0.1 port 2222, with the key in
`~/.local/share/windows-vm/`:

```
ssh -i ~/.local/share/windows-vm/key -o UserKnownHostsFile=~/.local/share/windows-vm/known_hosts -p 2222 runner@127.0.0.1
```

`install.ps1`, copied into `C:\lumen-apollo`, runs Apollo's installer silently. It sets `port` in `sunshine.conf` and
the web UI login, adds the firewall rules `lumen-apollo-tcp` and `lumen-apollo-udp`, and sets `ApolloService` to start
automatically.

State: `~/.local/share/lumen-apollo-host` (`APOLLO_HOST_STATE`), mode 700. The installer is cached in
`~/.cache/lumen-apollo-host/`. The state holds:

- `credentials.env`: the web UI user `lumen` with a random password,
- `host.env`: `APOLLO_HOST_ADDR` (the container's bridge address) and `APOLLO_HOST_PORT`.

It sits outside the repo, so every worktree sees it. Never log or commit any of these.

Pairing without a person: start the Client's pairing, for example
`LUMEN_PAIR_PIN=<pin> target/release/lumen live-check <addr>:27989 --config <dir>` or
`cargo run -p lumen-crypto --example pair_live -- <addr>:27989 <pin> <name> <dir>` with `<addr>` from `host.env`,
then run `scripts/apollo-host/pin.sh <PIN> <name>`. It logs in to the web UI with `/api/login` and retries `/api/pin`
every second for up to `APOLLO_PIN_WAIT` (60 s). Apollo gives only its first paired Client every permission; later
ones get view and list, and their launch is refused (403). So once the Client shows up in `/api/clients/list`,
`pin.sh` gives it every permission through `/api/clients/update`. A second Pairing under the same name is renamed
`<name> (2)` by Apollo, so `pin.sh` grants the Client that was not in the list before the PIN went in. A Client that
launches the moment its Pairing ends (`audio_tone_live`, `clipboard_live`) can beat that grant; since T120 those
examples wait up to 10 s for the grant after a fresh Pairing and retry the launch. The other Apollo checks in this page
(`clipboard_live`, `audio_tone_live`) work against it with `APOLLO_HOST_ADDR` and port 27989.

One-time PIN, without a person: `scripts/apollo-host/otp.sh <passphrase> [device-name]` does what a person does in Apollo's
web UI under PIN, OTP Pairing. It logs in to the web UI and POSTs `/api/otp`, then prints only the 4-digit PIN (the default
device name is `lumen-live-check`). The PIN lasts 3 minutes, and a new one replaces it. Use a throwaway passphrase, since it
is on the command line. A Client paired this way does not get every permission, because `pin.sh`'s grant does not run. Its
Stream launch gets 403 until the permissions are set in Apollo's web UI. Unpair it afterwards with `scripts/apollo-host/unpair.sh <device-name>`.

Shared tool: `[run.tools.apollo]` in `runner.toml`. `scripts/apollo-host/tool.sh` exits 0 (free) when serverinfo
answers, and also when the test host is set up but `windows-vm` is stopped: its first line is then
`free (stopped: run scripts/apollo-host/up.sh)`. It exits 69 (missing), with the reason on its first line, when the
test host was never set up, the `windows-vm` container is gone or paused, or it runs but Apollo does not answer.
It exits 75 (busy), with who on its first line (a name only when they took the lock with `vm-lock.sh`), when another project uses `windows-vm`, running or stopped. See "Sharing windows-vm with other projects" below. lumen's own hold does not count as busy, because the runner keeps lumen's tasks apart.
It only reads and never starts the VM. A task takes it with `--needs apollo`, runs `up.sh` itself, and `down.sh`
when it is done.

Limits:

- Software H.264 only: the VM has no real GPU (a Red Hat VirtIO display), and serverinfo shows `MaxLumaPixelsHEVC 0`.
- The VM uses 4 GB of RAM and loads this desktop. Run `down.sh` after use.
- VB-CABLE is installed in the VM since T119 (2026-12-24), so step 2 of the clipboard section is already done. A new VM disk would need it again. The Windows Audio service runs.

Status: verified on 2026-12-24 (T116). `up.sh` recreated the container and installed Apollo, and serverinfo answered
with Apollo's XML. The web UI login answered 200 on 127.0.0.1:27990. `pair_live` against 127.0.0.1:27989 paired with
`pin.sh` (steps 1-4). `down.sh` then `tool.sh` gave 69, and a second `up.sh` took about 10 s and `tool.sh` gave 0.
`lumen live-check` with a fresh identity paired through `pin.sh`, got every permission, and decoded 77 frames of the
VM's desktop in 8 s (1280x720, 9.5 fps, software H.264, `--no-audio`) from the bridge address. The Stream's sound was
verified by T119 with `audio_tone_live` (see its section below). T129 (2026-12-25) tried `APOLLO_HOST_BIND` with a LAN
address: the Apollo ports were published there, and serverinfo answered from this desktop. T177 (2026-12-28) streamed from an iPhone 15 Pro over that LAN address: pairing and video worked. Not verified: sound over
that address, and a tailnet address. See journal/2026-12-25-T129-apollo-lan-bind/README.md.

Make the Virtual display driver not ready: this is how T93 got the Portrait notice (see journal/2026-12-21-T93-portrait-notice-apollo/README.md).
In the VM over ssh, in PowerShell, disable the "SudoMaker Virtual Display Adapter" device and restart ApolloService. This VM's device is `ROOT\DISPLAY\0000`:

```
Stop-Service ApolloService
Disable-PnpDevice -InstanceId 'ROOT\DISPLAY\0000' -Confirm:$false
Start-Service ApolloService
```

Check it with serverinfo over HTTPS (port 27984) as a paired Client, with the Client's certificate and key, and `?uniqueid=` set to any id. `VirtualDisplayDriverReady` should say false after about 12 s. The Client needs action permissions: without them Apollo always says true (read in its source, not tried). Put it back with `Enable-PnpDevice` in place of `Disable-PnpDevice`, restart ApolloService, and check that it says true again. Do this before `scripts/apollo-host/down.sh`: the VM's disk is kept, so the next task would find the driver still disabled.

### Sharing windows-vm with other projects

Other projects use the same VM too: OpenScrap's runner on another machine, over ssh to this desktop, and agent-runner's `tools/windows_vm.sh`. They are kept apart by a lock: flock on `~/.local/share/windows-vm/lock`, the file `tools/windows_vm.sh` already locks. So that tool needs no change.

- `up.sh` takes the lock as `lumen`. A small background process holds it until `down.sh`, which stops the VM and gives the lock back. `up.sh` and `down.sh` (also `--purge`) exit 75 and touch nothing when another holds it.
- `holder`, beside the lock, has the holder's pid, name and time. `status` prints the other holder on its first line.

`scripts/apollo-host/vm-lock.sh` has three commands, with these exit codes:

```
vm-lock.sh take NAME     # hold the VM as NAME, until `release NAME` or a reboot: 0 taken, 75 another holds it
vm-lock.sh release NAME  # give it back
vm-lock.sh status NAME   # 0 nobody else holds it, 75 another does; changes nothing
```

Another project does this over ssh to this desktop, before and after its VM use:

```
~/repos/lumen/scripts/apollo-host/vm-lock.sh take openscrap      # before `docker start windows-vm`
~/repos/lumen/scripts/apollo-host/vm-lock.sh release openscrap   # after `docker stop windows-vm`
```

A project that takes no lock is seen only through an open ssh connection to 127.0.0.1:2222 (the VM's ssh). Its connections have gaps between their commands, so it is not seen in those gaps. It is not seen at all while lumen holds the lock: ssh connections are then taken for lumen's own, and `down.sh` stops the VM. A forgotten hold lasts until its `release` or a reboot. If the holding process is ended, the lock is free. If `up.sh` fails with the VM stopped, it gives the lock back. With the VM running, it keeps the lock until `down.sh`.

## Foundation test host on the T490

The Foundation test host is Foundation-Sunshine v2026.1202 (AlkaidLab/foundation-sunshine, where GitHub redirects qiin2333/foundation-sunshine) in a Windows Server 2025 VM
with two or three displays, on the T490 test bench. It is the one kind of Host that lets a Client pick its display for each
Stream, so it is for the next display Key combo (F25, B132, B132a). dockurr/windows runs the VM in Docker on the T490: 6 GB
RAM, 4 CPUs and a 40 GB disk. Each display beyond the first is another virtio GPU (`-device virtio-gpu-pci`) beside the
image's own. Apollo is not in this VM; the Apollo test host above is another VM, on this desktop.

Two or three displays: set `FOUNDATION_HOST_DISPLAYS=3` (default `2`) at `up`. The count is kept in `host.env`, and
`check` reads it from there, so changing it needs `down` first. An installed VM's disk took the third display with no
reinstall. An `up` on an installed VM also brings marks.ps1 up to date over the VM's ssh (key auth, `known_hosts` in the
state folder) and restarts it through the scheduled task `lumen-marks` in the VM.

Start and stop. Run these on this desktop: they drive the T490 over ssh.

```
scripts/apollo-host/foundation.sh up             # first start: installs Windows and Foundation-Sunshine, ~13 min
scripts/apollo-host/foundation.sh pin PIN [NAME] # enter a pairing PIN, as a person would in the web UI
scripts/apollo-host/foundation.sh displays DIR   # print /displays, asked as the paired Client in DIR
scripts/apollo-host/foundation.sh check          # the live check, below
scripts/apollo-host/foundation.sh down           # stop the VM; the T490 may sleep again
scripts/apollo-host/foundation.sh down --purge   # also delete the VM, its image and the state
```

`up` refuses when the T490 is not on mains power, or lacks ssh, `/dev/kvm` or passwordless sudo. It starts Docker
if Docker is stopped (it is not enabled at boot), and `down` leaves Docker running. While the VM runs, it holds a
sleep inhibitor, the transient unit `lumen-foundation-awake`, until `down`. Each `up` makes the container anew and
keeps the VM's disk, so a later start takes a minute or two. `up` is done when serverinfo answers. The first start
took about 13 minutes, unattended, from a purged state (2026-12-28).

Ports: the T490's firewall (ufw-docker) lets LAN addresses reach a container but not tailnet ones, and it was not
changed. So the ports are published on the T490's LAN address of the day, and this desktop must be on the same LAN.
Base port 27989 (`FOUNDATION_HOST_PORT`):

- TCP 27984 (HTTPS), 27989 (HTTP serverinfo), 28010 (RTSP), and 2222 (the VM's ssh),
- UDP 27998-28010 (video, control, audio).

The web UI (27990) is not published. `pin` asks it from the T490 itself. The VM's own screen is at 127.0.0.1:8006
on the T490.

The check, `scripts/apollo-host/foundation.sh check`, runs lumen's window on this desktop in a headless sway. It builds
lumen, pairs a fresh Client identity with a PIN, and asks `/displays` until it lists every display of the VM (2 or 3),
none virtual. It waits 4 s before lumen connects, because Foundation repeats a `/displays` answer for 3 s. It also
requires that lumen got all the displays before the Stream. Then it streams into lumen's window and presses the next
display Key combo (Ctrl+Alt+Shift+N) once per display, N presses. The expected order comes from `/displays`, starting
at the primary display. The check passes only when the pictures go round in that order and back to the first.
The Host's order can differ from the number order: with three displays T189 got 1 -> 3 -> 2 -> 1.
The pictures go to `target/foundation-check/`: `start.png`, `press-1.png`, `press-2.png` and, with three displays,
`press-3.png`, with `displays.json`, `displays-during-stream-N.json`, `pair.log` and `lumen.log` beside them.
marks.ps1 fills display 1 (the primary one) blue, display 2 orange and display 3 green, so each picture says which
display it shows. The check passes only when it prints `pass: the Key combo went round all N displays and back to the
first`.

Lessons from the install (`scripts/apollo-host/foundation/`):

- With `/VERYSILENT`, the installer ignores a component list, and it installs a virtual display driver. Windows then
  waits for ever at an "install this device software?" prompt. `install.ps1` runs the installer's worker mode with
  `--components` instead, without the driver.
- Windows turns the second display on only after a restart. So `install.ps1` ends with one, and Foundation starts
  after it.
- `resolution_change` and `refresh_rate_change` are `no_operation`. The VM's displays refuse the modes Foundation
  asks for, and each failed try left them half painted.

Limits:

- No sound device in the VM. Software H.264 only.
- The Windows evaluation lasts 180 days.
- Not verified: a Host with two or three physical monitors and a GPU, and sound.

State: `~/.local/share/lumen-foundation-host` on this desktop (`FOUNDATION_HOST_STATE`), mode 700. It holds
`credentials.env` (the web UI login and the VM's Windows password), `key` and `key.pub` (the ssh key for the VM),
`known_hosts` (the VM's ssh host key) and `host.env` (the T490's LAN address, the port and the display count). On the T490, the folder of the same name holds the VM's disk
(`storage/`, about 11 GB) and its `oem/` folder. `up` removes its copies of the logins there once the VM answers.
Never log or commit any of these.

Status: verified on 2026-12-28 (T79). A purged `up` installed the VM unattended in about 13 minutes. `check` lists
`\\.\DISPLAY1` (primary) and `\\.\DISPLAY2`, neither virtual, so the display list passes. Since B132 was
fixed, `check` passes the Key combo step both ways, 1 -> 2 -> 1
(journal/2026-12-28-B132-next-display-foundation/README.md). B132a made it go round three or more displays too, unit
tested only (journal/2026-12-28-B132a-next-display-three/README.md). On 2026-12-29 (T189) the third display was run
live: `check` with `FOUNDATION_HOST_DISPLAYS=3` passed, and the pictures went 1 -> 3 -> 2 -> 1, the Host's order
(journal/2026-12-29-T189-three-displays/README.md). The VM is stopped and its disk is kept on the T490.

## Optional: Apollo in the `windows-vm` container (verified for pairing, clipboard and a decoded Stream only)

This is the same VM that now runs the Apollo test host. Set it up and use it with
[Apollo test host on this desktop](#apollo-test-host-on-this-desktop). Use it for Apollo-only features, such as the
virtual display and clipboard sync.

T17 and T21 paired with Apollo in this container. T24 set up a Stream (control stream only, no video or audio) and
used Apollo's clipboard. T26 ran the same clipboard check with the Stream's video and audio decoded (software H.264
and Opus; audio needs the VB-CABLE step below). The stock ports 47984-48010 that the steps below use are the desktop's
own Sunshine's, so do not follow them here: use `up.sh` (base port 27989).

## Apollo in the Windows VM (Live check, Windows only; the steps `up.sh` runs)

Agents do not follow these steps: `scripts/apollo-host/up.sh` does steps 1 to 3 and `pin.sh` does step 6, on base port
27989 (see [Apollo test host on this desktop](#apollo-test-host-on-this-desktop)). They are kept as T17's record of how
lumen-crypto paired with Apollo 0.4.6 on the stock ports, and for doing it by hand. The ports below
(47984-48010, 58984-58990) are the stock ones: on this desktop 47989 and 47990 are the person's own Sunshine, so use
27989 and 27990 (from `host.env`) there. Apollo is a Host that runs only on Windows, so it goes in the
`windows-vm` container above, not in the Test host. It is not part of the test gate. Facts are in
`journal/2026-12-11-T17-apollo-pairing/README.md`.

1. Start the VM with `scripts/apollo-host/up.sh` (never `docker start windows-vm`). Wait until ssh answers on 127.0.0.1:2222.
2. Install Apollo silently inside the VM, from `Apollo-0.4.6.exe` (github.com/ClassicOldSong/Apollo):
   `Apollo-0.4.6.exe /S`. It runs as `ApolloService`, with software H.264 when the VM has no GPU, and listens on
   47984, 47989, 47990 and 48010.
   Gotcha: if a previous cleanup left the registry key `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Apollo`,
   the silent installer hangs with nothing installed. Delete that key first. Run the installer in the foreground over
   ssh: `start /b` ends it when ssh closes. Use `ping -n N 127.0.0.1 >nul` to wait, because `timeout /t` fails over ssh.
3. Set the web UI login. In `C:\Program Files\Apollo` run
   `sunshine.exe config\sunshine.conf --creds <user> <pass>`, then restart the service. Generate the
   credentials locally and never commit or log them.
4. Optional: open a tunnel from this machine (TCP only, no stream ports). You can skip it and use the container's
   bridge address with the stock ports instead (see above), which also carries the stream ports:
   `ssh -N -L 58984:127.0.0.1:47984 -L 58989:127.0.0.1:47989 -L 58990:127.0.0.1:47990 -p 2222 runner@127.0.0.1`
   (with the key in `~/.local/share/windows-vm/`).
5. Run the client with a random 4-digit PIN:
   `cargo run -p lumen-crypto --example pair_live -- 127.0.0.1:58989 <pin> lumen-t17 <dir>`.
6. Enter the PIN on the Host. `scripts/test-host/pin.sh` does not work here: it uses basic auth, which Apollo
   does not have. Use the web API instead:
   - `POST https://127.0.0.1:58990/api/login` with JSON `{"username":…,"password":…}` sets an `auth` cookie
     (use `curl -k -c jar`).
   - `POST https://127.0.0.1:58990/api/pin` with JSON `{"pin":"<pin>","name":"lumen-t17"}` and that cookie
     (`-b jar`).
   - Retry the `/api/pin` call every second until the answer is `{"status":true}`. Posted too early, it answers
     `{"status":false}`, because the client's request has not reached Apollo yet. A single try after 3 s failed,
     and the client then waited at step 1 until its 60 s timeout.
7. Expect all four Pairing steps to pass and "paired" to print. A wrong PIN stops the client at step 3
   ("the Host's answer does not match: the PIN was probably wrong").
8. Check over HTTPS with the saved identity:
   `curl -k --cert <dir>/client-cert.pem --key <dir>/client-key.pem https://127.0.0.1:58984/serverinfo` returns
   200 with PairStatus 1. `/applist` lists Desktop, Steam Big Picture and Virtual Display. Without the client
   certificate the TLS handshake is refused.

Cleanup, to leave the shared VM as found:

- Uninstall Apollo: `Uninstall.exe /S` in `C:\Program Files\Apollo`.
- Remove the leftover SudoMaker Virtual Display Adapter device and its driver package with `pnputil`
  (`pnputil /enum-devices`, `pnputil /remove-device <id>`, `pnputil /enum-drivers`,
  `pnputil /delete-driver <oemN.inf> /uninstall`).
- Delete `C:\Program Files\Apollo` and the installer.
- Check that the registry key `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Apollo` is gone:
  `reg query "HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Apollo"`. If it is still there, delete it with `reg delete ... /f`.
- Close the ssh tunnel if you opened one, delete the `<dir>` identity and the cookie jar, and stop the VM with `scripts/apollo-host/down.sh`.

## Checking Apollo's clipboard (Live check, `clipboard_live`)

`crates/lumen-proto/examples/clipboard_live.rs` checks Apollo's clipboard during a Stream. Run it against the
Apollo test host (`APOLLO_HOST_ADDR` and port 27989 from `host.env`), never a person's own Host. It is a Live check,
not part of the test gate.

1. Start the host with `scripts/apollo-host/up.sh`; `<container-address>` is `APOLLO_HOST_ADDR` in
   `~/.local/share/lumen-apollo-host/host.env`. Pair, if there is no Pairing yet: `scripts/apollo-host/pin.sh <PIN> <name>`
   posts the PIN (web UI on 127.0.0.1:27990) and gives the Client every permission.
2. Give the VM a sound device. The VM has no sound device, so Apollo logs "Unable to initialize audio capture" and sends
   no audio, and the check fails at the audio wait. In the VM, download VB-CABLE
   (https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip) and unzip it. Add the signer certificate of
   `vbaudio_cable64_2003.cat` to the `TrustedPublisher` store: get it with `Get-AuthenticodeSignature`, save it with
   `Export-Certificate`, then `certutil -addstore TrustedPublisher <cer>`. Run `VBCABLE_Setup_x64.exe -i -h`, then
   restart `ApolloService`. Windows Audio was already running.
3. Run `cargo run -p lumen-proto --example clipboard_live -- <container-address> 27989 <pairing-dir> [<PIN>]`.
   A fresh Apollo gives its first paired Client all permissions. Later Clients lack clipboard permission, and the
   check stops with "no clipboard permission".
4. It checks six steps:
   - clipboard get with no Stream is refused (403);
   - `/launch`, RTSP and the control stream;
   - video and audio are received and decoded until 10 pictures (one from an IDR frame) and 100 Opus packets are decoded (30 s limit);
   - set a fresh text and get it back;
   - video and audio must still decode in the 2 s after (more pictures and more Opus packets);
   - `/cancel`, then get is refused (403) again.

   It prints a line of video and audio counts (pictures, IDR frames, errors, Opus packets, how many were not silent, lost).
   It needs FFmpeg's libraries, as the rest of the workspace build does.
5. It prints the text it set, with its nonce, so you can compare it with the Host's clipboard (for example
   `Get-Clipboard` in the VM's console session).

Cleanup, to leave the shared VM as found:

- Uninstall VB-CABLE: `VBCABLE_Setup_x64.exe -u -h`. Delete its `TrustedPublisher` certificate with
  `certutil -delstore TrustedPublisher <thumbprint>`.
- Remove the leftover "VB-Audio" audio endpoints with `pnputil /remove-device <id>` (find them with
  `Get-PnpDevice | Where-Object FriendlyName -match 'VB-Audio'`).
- Delete `C:\Program Files\VB`.
- Plus the Apollo cleanup above.

## Checking that Apollo's audio carries sound (Live check, `audio_tone_live`)

`crates/lumen-proto/examples/audio_tone_live.rs` (written for the Test host tone check, above) also works against
Apollo. It takes `<host> <http-port> <pairing-dir> <tone-hz> [<PIN>]`. Run it against the Apollo test host
(`host.env`). It is not part of the test gate. Never run it against a person's own Host.

1. Do the Apollo steps above and pair, as for the clipboard check. For a fresh identity, pass the PIN to `audio_tone_live`
   and run `scripts/apollo-host/pin.sh <PIN> lumen-live-check` (pin.sh needs that exact name to give every permission).
   The first run after pairing can get 403 on `/launch`, because the permission grant lands after the launch. Run it
   again without the PIN. If an older Pairing has the same name, Apollo adds " (2)" to the new one, and `pin.sh` does not
   grant it (B81).
2. VB-CABLE is already installed on the Apollo test host (T119), so there is nothing to do. On a new VM disk, do step 2
   of the clipboard check and restart `ApolloService`.
3. In the VM, play a steady 1000 Hz tone on the default playback device for at least a minute. One way in PowerShell:
   write a 60 s, 48 kHz, 16-bit stereo 1000 Hz sine WAV file and play it with
   `(New-Object System.Media.SoundPlayer '<file>').PlayLooping()`. Keep the PowerShell window open.
   A sound played from the ssh session (Windows session 0) does not reach the device Apollo captures, and on Windows
   Apollo sends no audio packets at all while that device is silent. Play it in the console session (the web viewer on port 8006 shows it) with a scheduled task
   that runs as the logged-in user `runner`:
   `schtasks /Create /TN <name> /SC ONCE /ST 23:59 /IT /RU runner /TR "powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File <script>"`,
   then `schtasks /Run /TN <name>`. The script plays the WAV with `PlaySync` in a loop (a 10 s file worked).
   Delete the task afterwards with `schtasks /Delete /F /TN <name>`.
4. Run `cargo run -p lumen-proto --example audio_tone_live -- <container-address> 27989 <pairing-dir> 1000`.
5. It passes when 1 s in a row holds the tone on both channels (louder than -40 dBFS, at least 0.9 of the energy at
   1000 Hz). It fails 30 s after the first audio packet otherwise. Negative control: run it again with `1500` as the
   tone while the VM still plays 1000 Hz. It must fail.

Cleanup: stop the tone, delete the scheduled task and the WAV, then the Apollo cleanup above. VB-CABLE stays installed
on the Apollo test host, so later Apollo checks have sound. To remove it, use the VB-CABLE cleanup in the clipboard section.

Status: verified on 2026-12-24 (T119). The 1000 Hz check passed: the first audio packet came 43 ms after the start, and
the tone was heard at -9.3 dBFS, with 0.975 of the energy at 1000 Hz on both channels (13 of 14 windows had the tone).
The negative control with 1500 Hz, while the VM played 1000 Hz, failed as it must. Fixed by B80 on 2026-12-24.
Apollo 0.4.6 shares one peer address between its video and audio sockets, so lumen now sends its first audio ping half
a ping interval (250 ms) after the first video ping. Before, 2 of 10 runs got both streams. After, 10 of 10 passed with
audio and video, the first audio packet about 300 ms after the start.
The Test host passed the same check (T28).

## Stream setup check (Live check, `stream_live`)

`crates/lumen-proto/examples/stream_live.rs` sets up a Stream with the Test host: `/launch`, the RTSP handshake and
the ENet control stream up to the first round trip, then `/cancel`. It is a Live check run by a person or an
agent by hand, not part of the test gate. Run it against the Test host only, never a person's own Host.

1. Start the Test host: `scripts/test-host/up.sh`.
2. First run, with no Pairing saved yet. Give a PIN, and enter it on the Host while the client waits:
   `cargo run -p lumen-proto --example stream_live -- 127.0.0.1 57989 <pairing-dir> <PIN> &` then
   `scripts/test-host/pin.sh <PIN> lumen-live-check`. The client pairs, saves the Host certificate as
   `host-cert.der` next to its identity in `<pairing-dir>` (keep this folder outside the repo), then streams.
3. Later runs reuse the saved Pairing and need no PIN:
   `cargo run -p lumen-proto --example stream_live -- 127.0.0.1 57989 <pairing-dir>`.
   If the Host was reset, delete `host-cert.der` (the check says so when PairStatus is not 1) and pair again.
4. It prints the agreed ports, encryption and the control stream's round-trip time, and exits 0 once the control
   stream has had an ENet round trip and `/cancel` was sent. It prints no PIN, key or certificate.

Expect `/cancel` to be slow: Sunshine answers it only after its Initial Ping Timeout of about 10 s, because the
check sends no video or audio UDP pings. The wait is normal, not a hang.
