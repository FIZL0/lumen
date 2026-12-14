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

Still not written: `scripts/iphone-check.sh` and `docs/iphone.md`, because the UI they drive does not exist yet.

## Not verified

- Everything in the live check: install, WebDriverAgent drive, Pairing with the Host, a 10 s Stream, typing and screenshots.
- No iOS build exists yet.
- The signing and build plan above are untested.
