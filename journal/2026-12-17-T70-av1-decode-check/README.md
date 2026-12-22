# T70 AV1 decode check (F36)

T56 skipped this check because the Test host's software encoder has no AV1. T70 gave the Test host an AV1
encoder, ran the AV1 Stream on the Mac (M3), and then found the iPhone rig still down.

## What changed

- `scripts/test-host/Dockerfile`: installs `mesa-va-drivers` (Mesa 25.2.8 from noble-updates). With
  `TEST_HOST_ENCODER` set, the entrypoint runs Sunshine with `encoder=<it>` and `adapter_name=<render node>` on the
  command line, for that start only.
- `scripts/test-host/up.sh`: `TEST_HOST_ENCODER=vaapi` passes in `/dev/dri/renderD128` (or `TEST_HOST_RENDER_NODE`)
  and its group. It is opt-in, and the default is still the software encoder.
- Docs: `docs/test-host.md` has a new section, and `docs/iphone.md` and the header of `scripts/iphone-check.sh`
  name the setting. The AV1 line in `docs/checks.md` now says how to run the check and what T70 saw.

## What was run

- `vainfo` in the image, with the render node: the RX 9070 XT (radeonsi, gfx1201) lists `VAProfileAV1Profile0`
  `EncSlice`. The image's base Mesa had no VA driver at all.
- `TEST_HOST_ENCODER=vaapi scripts/test-host/up.sh`: Sunshine found `h264_vaapi`, `hevc_vaapi` and `av1_vaapi`.
  serverinfo's `ServerCodecModeSupport` was 197377, which is H.264, HEVC Main and Main10, and AV1 Main 8-bit and
  10-bit.
- iOS build and sign (`LUMEN_MAC_DIR=lumen-T70 scripts/iphone-check.sh build` and `sign`): passed.
- The phone step failed: WebDriverAgent would not launch ("could not get pid from response"). `ui-15.sh reboot`
  did not fix it, and a direct `ios launch` of WDA timed out, while lumen itself launched. T69 and B31 found the
  cause on the same day: Apple revoked WDA's development certificate (keyCompromise). T69 is blocked on a person
  re-signing it. The phone lock was released.
- In its place, the Mac (MacBook Air, M3, macOS 15.8.3, which has AV1 hardware decode):
  `lumen live-check 100.x:57989 --size 1920x1080 --fps 60 --no-audio --save-frame`, with a fresh config whose
  `[settings] codec = "av1"`. The Mac lumen was built with `--no-default-features`, because the Mac has no FFmpeg.
  The pairing used a random PIN through `pin.sh`. The result: "streaming 1920x1080 AV1, decoder videotoolbox",
  603 frames in 10 s (60.0 fps), 4 dropped in the first second and 0 after it, about 5.2 ms decode, about 11 ms
  latency. Sunshine's log showed `av1_vaapi` at level 4.1. In the saved frame, the xterm, the xclock and the title
  bars were right. The desktop background read (47, 53, 65) against the Host's `#2e3440` = (46, 52, 64), which is
  rounding.
- The Test host was stopped afterwards (`down.sh`).

## What failed along the way

- The first Mac build used the default features and failed on missing FFmpeg. `--no-default-features` fixed it,
  and that build decodes through VideoToolbox.

## 2026-12-22: on the iPhone (reopened after T69)

T69 fixed the rig: WebDriverAgent was re-signed. Another worktree's Test host held the default name and port 57989,
so T70 ran its own beside it: `TEST_HOST_NAME=lumen-test-host-t70`, `TEST_HOST_PORT=55989`, and `TEST_HOST_BIND` set
to this desktop's LAN address. The Tailscale firewall rules open only the default ports; the phone and the Mac are on
the same LAN.

`TEST_HOST_ENCODER=vaapi KEEP_HOST=1 LUMEN_MAC_DIR=lumen-T70 IPHONE_ME=T70 ... scripts/iphone-check.sh all` passed:
built on the Mac, signed, paired, Stream with HEVC under Codec Auto, trackpad and soft keyboard reached the Host.

Then, with the phone's lock held as T70 and the script sourced, Settings (gear) > Quality > Codec > AV1, Back, and a
tap on the Host's row. Results: lumen asked for AV1 4:2:0; `av1_vaapi` on the Host; VideoToolbox session av01 NV12;
about 60 fps over 20 s, from 1195 frame-times lines; mean decode 6.7 ms; picture and colours right; the clock moved.

Afterwards: device log stopped, phone lock released (`ui-15.sh unlock` closes the app), Test host removed with
`down.sh`. The app's Codec stayed on AV1 in that install; every check run installs lumen fresh, so it does not carry
over.

One thing went wrong: the first tap on the Host's row missed, because the "Paired with" message had gone and the row
moved up; the second tap, at its new place, connected.

## Not verified

- The 10-bit AV1 path (P010): lumen asks for 8-bit, and the Host offers Main10, but no 10-bit Stream was asked for.
