# T4 iPhone 15 Pro live check

## 2026-12-11: first attempt

T4 needs an installable iOS build of lumen-app. The iOS build path was queued as F26, F27, F28, F30, F32 and F33. None had landed, so T4 was blocked until they did. No iOS build existed, and the phone was not touched.

## 2026-12-14: reopened after F26, F27, F28, F30, F32, F33 landed

Still blocked. The live check cannot run yet.

Why it is blocked again:

- The app has no Trackpad mode or Soft keyboard toolbar to drive yet. `lumen_input::touch::Trackpad` (F27) exists, but no winit Touch event is fed to it. `lumen_app::mobile_keys` (F33) is logic only: the Extra-keys row and the Soft keyboard button are not drawn. Drawing them is F37 (open, low priority).
- The trackpad wiring had no task, so this session filed F38, "Wire touch-as-trackpad into the phone Stream screen".
- The Mac `mba` (mbas-macbook-air) was offline on Tailscale. ssh timed out and `tailscale ping` got no reply, so no iOS device build could be made today.
- T4 is now blocked with `--after F37,F38`. If the Mac is still offline when it reopens, the reopened session asks the person to wake it.

Found for when it reopens, so the next session does not redo it:

- Signing: the `com.ryha.*` development profile in `~/sync/default/signing/dev/` (dev.mobileprovision) lists only the revoked development certificate, so it cannot sign. The sidedrop ad hoc profile `~/sync/default/signing/adhoc.mobileprovision` is `S8NFX3A2LT.com.ryha.*`, lists the iPhone 15 Pro and is valid to 2027-10-29. With the distribution cert (cert.p12 next to it) it can sign the app. The app does not need get-task-allow, since WebDriverAgent launches it and no debugger attaches, so ad hoc is enough. No new profile was made.
- Build plan: on `mba`, run `xcodegen generate` in `ios/`, then `xcodebuild` with `-sdk iphoneos -destination generic/platform=iOS CODE_SIGNING_ALLOWED=NO PRODUCT_BUNDLE_IDENTIFIER=com.ryha.lumen`. The `app.lumen` id in project.yml is not covered by any profile, hence the override. Use `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` and run under `nohup caffeinate`, because the Mac sleeps mid-build (see F32's journal). Zip `Payload/Lumen.app` into an IPA and copy it back. Sign it on Linux with the rig's zsign (`~/.local/share/ifizbox-rig/zsign`) using the ad hoc profile and distribution cert. Install with `ios install` (go-ios) from the rig folder.
- Phone rig: free and on USB (`tools/ui-15.sh state` in iFizBox printed "free"). The phone was not locked or touched.
- Tailscale on the phone: node iphone-15-pro-1 was offline for a day, so the phone's Tailscale VPN is probably off. The reopened session turns it on through WebDriverAgent before adding the Host.
- Test host reachability: the Test host publishes its ports on 127.0.0.1 only (`scripts/test-host/up.sh`), so the phone cannot reach it at this desktop's Tailscale address (100.90.204.78). The reopened session needs a bind address option for up.sh, for example `TEST_HOST_BIND`, using port base 57989.
- Driving the UI: egui draws the UI itself, so WebDriverAgent likely sees no accessibility elements. The script will drive by coordinates and screenshots, which depend on the phone layout of F35 (open).

## 2026-12-14: reopened after F37 and F38 landed: passed over the LAN

The Mac was online. The iOS build on `mba` worked first time (`scripts/iphone-check.sh build`), in about 2 minutes.
Signing with the ad hoc profile and `cert.p12` through zsign worked. go-ios installed the app.

Found and fixed: on iOS no lumen text field could be typed into. egui asks winit for the keyboard, and winit's iOS
view does become first responder. But no keyboard showed. As F32 noted, only the Swift bridge's hidden field brings
the Soft keyboard up, and only the Stream screen used that bridge.

- New `crates/lumen-app/src/shell/field_keys.rs` (`FieldKeyboard`). While an egui text field has focus outside a
  Stream, it shows the Swift host's Soft keyboard. It turns what is typed into egui events (text, Enter, Backspace).
  Wired in `shell/mod.rs` (draw and about_to_wait). 4 unit tests.
- Checked on the iPhone: the address typed through WebDriverAgent landed in the Address field.

Added `TEST_HOST_BIND` to `scripts/test-host/up.sh`. Docker 29 failed with "address already in use" when a TCP port
was published on 127.0.0.1 first and on a second address after. Publishing the second address first works.

Tailscale failed. Pairing said "the Host did not answer within 5s". This desktop's ufw with ufw-docker drops new
connections from 100.64.0.0/10 to containers, and the Mac could not reach the Test host either. There is no sudo
here. Sunshine's standard ports are open on tailscale0, but the person's own Sunshine holds them. The T490
(passwordless sudo) was offline. So the check ran over the LAN (192.168.0.118), which ufw-docker allows. Filed T4a
for the Tailscale run, once a person opens the ports.

Turned the phone's Tailscale VPN on. It was off ("VPN On Demand Enabled"). Turning it back off through
WebDriverAgent did not work: the switch stayed on, even when clicked as an element. So it is left on.

Result of `TEST_HOST_BIND=192.168.0.118 scripts/iphone-check.sh all`: exit 0.

- PIN read: 5123.
- Stream picture spread 95.9, and it changed between the two shots (the clock).
- The Host decoded 24 relative pointer moves, 2 mouse button packets, and the text "lumen-iphone-012901".
- The screenshots show the desktop (xterm, xclock) streamed, drawn a quarter turn on the upright phone. The
  Keyboard toolbar with the Extra-keys row and the Soft keyboard showed.

Problems on the way:

- OCR missed text inside the Address field box. Fixed with a one-line crop.
- The PIN was misread. Fixed with a scaled crop.
- Taps held 80 ms were lost by egui. Filed B10. The script uses 250 ms taps.
- A new Host row was offline until Refresh. Filed B9.
- Stale pairing requests piled up after cancelled tries.

## Not verified

Not verified, for the whole file:

- The Stream over Tailscale (firewall, T4a).
- The typed string shown on the Host's screen. The Test host has no uinput, so the proof is its decode log instead.
- Audio. The Test host's PulseAudio refused Sunshine ("Couldn't connect to pulseaudio: Access denied"), so the Stream
  had no audio.
- Turning the phone, and landscape.
- A real Apollo Host.
- The field_keys fix on Android. It is iOS only by design: Android's text fields use set_ime_allowed.
- The system hiding the Soft keyboard while a lumen text field keeps focus. The keyboard is not shown again until
  focus changes.
