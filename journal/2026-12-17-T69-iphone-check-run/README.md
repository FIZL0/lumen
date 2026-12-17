# T69: scripts/iphone-check.sh all on the iPhone 15 Pro rig

## Did

- `scripts/iphone-tool.sh` said the phone was free. `ssh mba` answered: the Mac was down for T56 and is up now.
- Ran `IPHONE_ME=T69 scripts/iphone-check.sh all`, a Live check on the iPhone rig.
  - Build (on the Mac), sign and host steps passed. The IPA was built and signed, the Test host came up,
    and the Mac reached it over Tailscale at port 57989.
  - The phone step stopped at once: "WebDriverAgent didn't answer".
- `wda.log` has `Failed running WDA ... LaunchAppWithStdIo: failed to launch app: launchApp: failed to get
  PID: pidFromResponse: could not get pid from response`. This is the same error as T56 and B22a.
- `ui-15.sh T69 reboot` restarted the phone. WebDriverAgent failed the same way.
- `ios launch com.ryha.lumen` started lumen (pid shown). `ios launch com.ryha.wda.xctrunner` timed out.
  A screenshot showed the Home Screen, unlocked, with no dialog.

## Cause

- The WebDriverAgent build in the rig (WDA.ipa) is signed with the Apple Development certificate in its
  profile "ifizbox test rig dev". The profile is valid to 2027-11-20.
- An OCSP check against Apple (ocsp.apple.com, WWDR G3) says that certificate is revoked: reason
  keyCompromise, revoked 2026-11-29.
- iOS will not launch an app signed with a revoked certificate, so WebDriverAgent never starts.
- The newer development certificate on this machine (2026-12-03, for iFizBox, in the signing folder's
  dev/ifizbox-links) is revoked too: keyCompromise, 2026-12-06.
- A read-only App Store Connect API list of the team's certificates shows newer "Created via API"
  development certificates (made 2026-12-16 twice, and 2026-12-17). No key or profile for them was found
  on this machine.
- Something keeps revoking the team's API-made development certificates. Which project or tool does it is
  not known.

## Left as it was

- `ui-15.sh unlock T69` released the phone's lock.
- The script stopped its own Test host on exit. A lumen-test-host container that was up afterwards
  started 52 s before, from another task, and was left alone.
- No change to `scripts/iphone-check.sh`. No step of the script failed; the phone step could not start.

## Not verified

- The whole phone step: Add by address, the PIN read from the digit boxes, the Address read at the text's
  middle, the Soft keyboard handle tap, Stream, Trackpad mode, and Soft keyboard typing. WebDriverAgent
  could not start, because its signing certificate is revoked.
- The build, sign and host steps did pass.

## What would unblock it

- A person decides how WebDriverAgent gets a working signature:
  - a new development certificate and profile for com.ryha.* (iPhone 15 Pro);
  - WDA re-signed or rebuilt on the Mac (iFizBox docs/iphone15.md, "Building and signing
    WebDriverAgent") and installed on the phone;
  - the thing that revokes the certificates found and stopped.
- This is the iFizBox rig, not lumen.
- Then T69 runs `scripts/iphone-check.sh all` again.
