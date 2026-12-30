# iPhone live check

`scripts/iphone-check.sh` is a Live check of lumen on an iPhone 15 Pro. It builds the iOS app on the Mac (or on this
machine, when the Mac is off), signs it, starts the Test host, and drives the phone. Its header lists the steps and settings. The Test host is described in
`docs/test-host.md`.

## What it proves

The check proves that lumen's iOS build:

- installs on the iPhone 15 Pro,
- adds the Test host by its address, and pairs with it,
- streams the desktop for 10 s,
- moves the pointer and clicks, in Trackpad mode,
- opens the Soft keyboard from the Keyboard toolbar, and types a string that the Host decodes.

Exit 0 means every step passed.

Screenshots go to `target/iphone-check/shots/`, in this order: `01-hosts`, `02-address-typed`, `03-pin`,
`04-paired`, `05-stream-start`, `06-stream-10s`, `07-keyboard` and `08-typed`. The Host's decoded input goes to
`target/iphone-check/host-input.log`. lumen's own log goes to `target/iphone-check/lumen.log`, and the whole device
log of the phone step goes to `target/iphone-check/device.log`.

## Who runs it

A person runs it, or an agent that may use the phone. It is a Live check, so it is never part of the test gate.

## The phone as a shared tool

The agent runner also treats the iPhone 15 Pro as a shared tool. `runner.toml` has `[run.tools.iphone15]` (label
"iPhone 15 Pro"), and its check is `scripts/iphone-tool.sh`. A task takes the phone with `--needs iphone15`. A task
that finds the phone busy or missing runs `agent-runner wait-for iphone15`.

The check exits 0 when the phone is free. go-ios sees the phone on USB, and WebDriverAgent either answers at
127.0.0.1:8100, or is installed on the phone (`com.ryha.wda.xctrunner`). In the second case `ui-15.sh` starts
WebDriverAgent on first use.

The check exits 75 when the phone is busy. Its first line names who holds the lock. It exits 69 when the phone is
missing. Its first line says why: no `ui-15.sh`, no go-ios, no rig folder, the phone is not on USB or not trusted,
or WebDriverAgent is not installed.

The lock is iFizBox's. The check reads it with `tools/ui-15.sh state`, which has the same lock and the same
30-minute stale rule. `scripts/iphone-check.sh` takes that lock too. So lumen's and iFizBox's tasks never drive the
phone at once. iFizBox's runner lists the same phone as its own `iphone15` tool. The check only reads. It takes no
lock.

An agent that holds the phone runs `scripts/iphone-check.sh` with `IPHONE_ME=<its task id>`. Then the busy line
names the task, as `lumen-<its task id>`. The iPhone checks to run are listed in `docs/checks.md`.

Settings: `IPHONE_UI`, `IFIZBOX_15_RIG` and `IFIZBOX_15_UDID` as for `iphone-check.sh`. `IPHONE_WDA` is the
WebDriverAgent address that this check alone probes (default `http://127.0.0.1:8100`; `iphone-check.sh` always
uses that one).

## Steps

Run `scripts/iphone-check.sh [build|sign|host|phone|all]`. The default is `all`.

- `build`: copies the source to the Mac (`ssh mba`, folder `~/lumen-iphone-check`, kept between runs), runs xcodegen and
  xcodebuild (Release, iphoneos, `CODE_SIGNING_ALLOWED=NO`) under caffeinate, and zips `Payload/Lumen.app` into
  `target/iphone-check/Lumen.ipa`. The bundle id is overridden to `com.ryha.lumen`, because no profile covers
  `app.lumen`. A build in a new folder took about 2 minutes on the Mac, and so did one after a small change.
  When `mba` does not take an ssh login within 10 s, the step builds on this machine instead, with
  `scripts/build-ios-linux.sh`, into the same `target/iphone-check/Lumen.ipa`. The log goes to
  `target/iphone-check/build-linux.log`. That took about 1 minute here, with earlier iOS builds in `target/`. The Info.plist and
  the frameworks come from `ios/project.yml`, and the app links as the SDK's own version (27.1), which works since B40's
  scene lifecycle. An IPA built this way is for Live checks; lumen ships from Xcode. A failed build on a Mac that does
  answer still fails, and does not fall back.
- `sign`: signs the IPA with zsign, using the team's ad hoc profile `~/sync/default/signing/adhoc.mobileprovision`
  (App ID `S8NFX3A2LT.com.ryha.*`, lists the iPhone 15 Pro, valid to 2027-10-29) and the distribution certificate
  `cert.p12` next to it. The development profile in `signing/dev/` cannot be used: it lists only a revoked
  certificate. The rig's own `sign/` certificate does not match that profile either. The entitlements are written
  for `com.ryha.lumen` (application-identifier, team id, keychain group, `get-task-allow` false). The key is
  extracted to a private temp folder, and deleted at once.
- `host`: starts the Test host with debug logging, bound to `TEST_HOST_BIND` (default: this desktop's Tailscale
  IPv4). Its client ports are published on that address too, and the web UI stays on 127.0.0.1. Then the Mac fetches
  serverinfo at that address, and the step warns if it cannot. When the Mac does not answer, the step says so and
  skips that check. If a container named `TEST_HOST_NAME` (default `lumen-test-host`) already runs, the step restarts it
  only when this worktree started it, which it tells from the folder mounted at `/state` (`scripts/test-host/state` of
  this worktree). A Test host another worktree started is left running, and the step fails, naming that folder. It
  used to remove any such Test host: on 2026-12-21 it removed the one another task was using.
- `phone`: takes the phone's lock through iFizBox's `tools/ui-15.sh` (read only; it starts go-ios's tunnel, the disk
  image and WebDriverAgent). It uninstalls and installs lumen fresh, and accepts the Local Network prompt, and again before the tap that connects if it came late. Before it launches lumen, it starts
  streaming the phone's device log over USB (`ios syslog`, go-ios). It launches lumen through WebDriverAgent's app
  launch, with `LUMEN_LOG` in lumen's environment (default `debug`). A tap on the icon cannot give that. If
  WebDriverAgent refuses, it launches lumen plainly, and lumen logs at warn. When the step ends, pass or fail, it keeps
  the lines of the Lumen process in `lumen.log`. This is how the touch debug lines (tracing target `touch`, added by
  T77) are read from a rig run. It finds
  words on screenshots with tesseract, because egui draws its own UI and WebDriverAgent sees no elements. It taps
  Add by address, types the address into the field that already has focus (since B63 the retries tap that field beside
  the "Address" label, in the same row), taps the sheet's Pair, reads the PIN off the screen, and enters it with
  `scripts/test-host/pin.sh`. It then taps the Host's name in My computers (the second "lumen-test-host" on screen; the
  first is the "Paired with lumen-test-host" message), and compares two Stream screenshots 10 s apart (the xclock
  moves). The Stream has started when the "computers" heading (My computers) is gone. It drags and taps for Trackpad
  mode, taps the Keyboard toolbar's keyboard button (the right end of the docked row, at the bottom), and types. Then it reads
  the Host's debug log. On exit it releases the phone's lock (`ui-15.sh unlock` closes apps and locks the screen).
- `all`: runs the four steps in order, then stops the Test host, but only one this worktree started. `KEEP_HOST=1`
  keeps it running.

To drive the phone by hand with the same helpers (`tap`, `shot`, `ocr`, `wait_word`, `u` for `ui-15.sh`, and
`host_log SINCE`, the Test host's log since that time in seconds since the epoch),
set `IPHONE_ME` to your task id, source the script in bash (`. scripts/iphone-check.sh`), and take the lock with
`phone_lock`. Give it back with `"$ui" unlock "$me"`. Sourced, it runs no step and leaves the lock alone. Do not take the lock with `ui-15.sh lock` from a
runner session: that marks it with the slot number (see Gotchas). T56 ran the iPhone group of
`docs/checks.md` this way. A two-finger pinch works too, through WebDriverAgent with two W3C pointers: see `pinch` in
`journal/2026-12-26-T156-pointer-in-view-phone/pointer-check.sh`.

## WebDriverAgent calls that work

T157 (2026-12-28) checked these on the iPhone 15 Pro against the Test host at 1280x1024, on the LAN address. Each
call goes to WebDriverAgent at `127.0.0.1:8100` in its session. `journal/2026-12-28-T157-iphone-rig-calls/phone.sh`
has each one, and its header lists the steps.

- Pinch: POST `/actions` with two touch pointers side by side. Two fingers from the fit pinched the Stream to 2x.
- Turn: POST `/orientation` with `{"orientation":"LANDSCAPE"}`. The picture follows. The Host's pointer stays, or moves by 1 px.
- Hardware keys: POST `/wda/performIoHidEvent` with `{"page":7,"usage":N,"duration":0.05}`. It works right after the
  Stream starts, with no tap first. Each of a (4), Tab (43), Esc (41), Right (79), Left (80), Down (81), Up (82) and left
  Ctrl (224) gave one key down and one key up on the Host.
- Chords do not work this way: performIoHidEvent and `/actions` cannot hold a key. A held Ctrl cannot be sent:
  `/actions` with a `key` type refuses it, and `/wda/keyboardInput` without an element is unknown. Two overlapping
  calls run one after the other, so Ctrl+C reaches the Host as Ctrl down, Ctrl up, C down, C up. A chord that holds
  its modifier does work: POST `/wda/element/0/keyboardInput` in the session, with
  `{"keys":[{"key":"c","modifierFlags":16}]}` (element 0 is the app in front; flags 4 Ctrl and 16 Command worked; 2 Shift
  and 8 Option are untried). On a real iPhone 15 Pro, Ctrl+C and Cmd+C (with Command key sends on Ctrl) reached the Host
  as Ctrl down, C down, C up, Ctrl up (T204, 2026-12-30). `chords.sh` in journal/2026-12-30-T204-command-key-on-iphone
  runs them.
- Home swipe: POST `/wda/dragfromtoforduration` with `{"fromX":196,"fromY":851,"toX":196,"toY":450,"duration":0.1}`.
  It makes iOS's swipe up. During a Stream the first swipe stays in lumen, and two right after each other open the
  app switcher (B118), so send two to leave a Stream.
- The keyboard button on the Keyboard toolbar, sideways, is at 2313,1052 in the sideways screenshot's pixels.
- Terminate lumen before you launch it for a fresh Stream. A launch without that goes on with the old zoomed Stream.
- To interrupt lumen's sound as Siri or a call does, let a 45 s Clock timer ring during a Stream. `journal/2026-12-29-B156-sound-after-siri/interruption-check.sh` does it. Siri is off on this phone, so `/wda/siri/activate` only opens its "Turn On Siri" page (B156).

## Settings

Set these in the environment:

- `LUMEN_MAC`: the ssh name of the Mac with Xcode (default `mba`). Set it to a name that does not exist to force
  the Linux build.
- `LUMEN_MAC_DIR`: the build folder on the Mac (default `lumen-iphone-check`).
- `SWIFT_TOOLCHAIN`: the swift.org toolchain for Linux that `build-ios-linux.sh` uses (default: the newest under
  `~/.local/share/swift`).
- `IOS_SDK`: the iPhoneOS SDK folder that `build-ios-linux.sh` uses (default: the newest under `~/.local/share/ios-sdk`). With `--simulator` it is an iPhoneSimulator SDK folder (default: the newest under `~/.local/share/ios-sim-sdk`).
- `IOS_BUNDLE_ID`: the bundle id that `build-ios-linux.sh` uses (default `com.ryha.lumen`).
- `LUMEN_LOG`: lumen's log level on the phone (`error`, `warn`, `info`, `debug`, `trace`; default `debug`).
- `IPHONE_UI`: the phone driver, iFizBox's `tools/ui-15.sh` (default `~/repos/iFizBox/tools/ui-15.sh`).
- `IPHONE_ME`: the task the phone's lock is held for (default `iphone-check`). The lock's owner is `lumen-` and this,
  because another project may have a task with the same id.
- `SIGNING_DIR`: the folder with `adhoc.mobileprovision`, `cert.p12` and `p12-password.txt` (default `~/sync/default/signing`).
- `ZSIGN`: the zsign binary (default `~/.local/share/ifizbox-rig/zsign`).
- `TEST_HOST_BIND`: the address the phone reaches the Host at (default: this machine's Tailscale IPv4).
- `TEST_HOST_NAME`: the Test host's container name (default `lumen-test-host`).
- `TEST_HOST_PORT`: the Test host's base port (default 57989). To run beside another worktree's Test host, set both
  for every step, e.g. `TEST_HOST_NAME=lumen-test-host-b75 TEST_HOST_PORT=55989 scripts/iphone-check.sh all`. The
  Tailscale firewall rules (below) open only the default ports, so with another port use the LAN form
  (`TEST_HOST_BIND=<LAN address>`), or open those ports too.
- `KEEP_HOST=1`: leave the Test host running after `all`.
- `TEST_HOST_ENCODER=vaapi`: start the Test host on this desktop's GPU encoder, which also offers HEVC and AV1
  (`docs/test-host.md`). Pick AV1 under Settings > Quality > Codec on the phone for an AV1 Stream.
- `IFIZBOX_15_RIG`: the iFizBox rig folder (default `~/.local/share/ifizbox-rig`).
- `IFIZBOX_15_UDID`: the phone's UDID (default is the iPhone 15 Pro on this desktop).

## Needs

- The Mac reachable as `mba`, with Xcode at `/Applications/Xcode.app` and xcodegen at `~/xcodegen`. The Mac is
  optional: without it, `build` runs `build-ios-linux.sh`, which needs:
  - a swift.org toolchain for Linux, unpacked in `~/.local/share/swift` (6.4.2 used),
  - an iPhoneOS SDK in `~/.local/share/ios-sdk` (iPhoneOS27.1.sdk used),
  - clang, llvm-ar, ld64.lld, zip, PyYAML, and the Rust target `aarch64-apple-ios`.
- go-ios (`ios`), and the rig in `~/.local/share/ifizbox-rig` (zsign, and the go-ios pairing identity).
- tesseract, and Python with Pillow.
- Docker.
- The phone on this desktop's USB, unlocked-able (no passcode), with Developer Mode on.
- The phone's Tailscale VPN on, for the Tailscale address.

## Over Tailscale: the firewall

On this desktop, ufw with ufw-docker drops new connections to Docker containers from anything but 10/8, 172.16/12
and 192.168/16. So Tailscale's 100.64.0.0/10 cannot reach the Test host, and the Mac's check fails.

Sunshine's standard ports (47984, 47989, 48010, and UDP 47998-48000) are open on `tailscale0`. They belong to the
person's own Sunshine, which the Test host must never stand in for. A person opens the Test host's ports once:

```
sudo ufw route allow in on tailscale0 proto tcp to any port 57984,57989,58010
sudo ufw route allow in on tailscale0 proto udp to any port 57998:58000
```

The LAN form is an alternative, for when those rules are missing. The phone and the desktop must be on the same Wi-Fi or LAN:

```
TEST_HOST_BIND=<this desktop's LAN address> scripts/iphone-check.sh
```

The check passed over Tailscale on 2026-12-14 (T4a).

## What the Host shows

The Test host has no `/dev/uinput`, on purpose. Input from the phone would otherwise reach this desktop. Typed
text may still show in the Host's xterm (it did in T145), but the proof is Sunshine's debug log. Since B11, the Soft keyboard sends
ASCII characters as US-layout key presses (keyboard packets), and only characters with no key as unicode packets.
The check decodes both, in order: key-down packets go through the US layout, Shift included, and unicode packets
are taken as they are. Together they give back the typed string.

## iPad and iPhone Simulator on this desktop

Build a Simulator app with `IOS_SDK=<an iPhoneSimulator SDK folder> scripts/build-ios-linux.sh --simulator`. It needs
the Rust target `aarch64-apple-ios-sim` (`rustup target add aarch64-apple-ios-sim`). This desktop has an iPhoneSimulator SDK at `~/.local/share/hst-ios/iPhoneSimulator.sdk` (T155; B98 missed it).

The Simulator belongs to iFizBox (its `docs/simulator.md`). Take its lock with `tools/ui-sim.sh lock lumen-<task id>`,
with `AGENT_SLOT` unset. Use a device of your own: `simbox native create lumen-ipad --preset ipad-pro-13`, picked with
`IFIZBOX_SIM_DEVICE`. Delete it when done.

The Host is a Test host at `127.0.0.1:<port>`. Do not pair with the person's own computers listed under Found nearby.

Commands for `x86sim`:

- Call it as `~/.local/share/x86sim/x86sim.AppImage --phone <device> …`. The `cli/x86sim` beside it finds no devices.
- `keyboard hardware connect|disconnect`: a hardware keyboard.
- `pinch 1032 2350 700 120 700` on the docked keyboard floats it.
- `long-press X Y --ms 250` taps, in points.
- Sideways, on the iPhone 18 Pro, the Keyboard toolbar's keyboard button is at `long-press 852,345 --ms 250` (keyboard hidden or not shown yet).
- `key` types. `x86sim type` finds no focused text field in lumen.
- `pinch 1032 2130 100 600 700` on the floating keyboard docks it again (iPad Pro 13, pixels).
- The keyboard remembers floating or docked between launches. Take a screenshot first.
- Only the iPad mini preset (`ipad-mini`) of the two tried shows Undock, Split and Floating in a menu when its hide key
  is held: `drag 703,1103 623,933 --hold 1500 --ms 600` (points) undocks it, and
  `drag 703,1103 623,983 --hold 1500 --ms 600` picks Split. The split keyboard's hide key is at 712,1090.
  Its menu has Merge, Dock and Merge, and Floating: `drag 712,1090 632,1021 --hold 1500 --ms 600` picks Floating.
  (Points, upright.) The iPad Pro 13 showed no such menu.
- Drag an undocked or split keyboard by its hide key: `swipe 1424 2180 1424 1700 800` (pixels; 800 ms or 900 ms: with
  1500 ms it did not move). Dragging it to the bottom edge docks it. It keeps its place between launches.
- After a drag, the keyboard notifications still give the old frame. The root view's `keyboardLayoutGuide` with
  `followsUndockedKeyboard` gives the new one (B93).
- If the Soft keyboard stops coming up after lumen crashes, `shutdown` and `boot` the device.
- If the Soft keyboard does not show at all, run `keyboard hardware disconnect`. If the screen stays black and its clock stands still, `shutdown` and `boot` the device (B153).
- Right after `install`, lumen can take 20 s or more to answer. Look at a screenshot before tapping.
- lumen can crash in the Simulator during a Stream, in Apple's Simulator Metal driver. After a check, run
  `app-state com.ryha.lumen` and confirm it says running before believing a missing key packet.
- A crash in the Simulator opens lumen's window at half height next time, and the Test host may have stopped. Look at a screenshot and restart the Test host before each run (B111a).
- `x86sim log show --match TEXT --last 5m` reads the NSLog lines from Swift.
- On the iPad mini, digits sent with `key` right after `key 'shift+;'` came out shifted. Type a port on the Soft
  keyboard's number page.
- A boot that stalls at the Apple logo under heavy load: `shutdown`, then `boot` again once the load has dropped.
- A key count: count `begin keyboard packet` in the Test host's `docker logs` after each tap; 2 per letter. It needs
  the debug log (`docs/test-host.md`, "Checking input packets").
- Run a `tools/ui-sim.sh lock lumen-<task id>` call at least every 30 min. Direct x86sim calls do not refresh the lock.
- A hardware keyboard works from the start of the Stream, with no tap first (since B94). Since F82, Tab, arrows, Esc
  and Ctrl chords reach the Host too. To hold a key, run `key 224 --down`, then `key 224 --up`. Use HID usage numbers:
  224 Ctrl, 225 Shift, 62 F5. The names shift, ctrl and f5 alone are unknown. Chords go as `key ctrl+c`.
- Turn the device with `simbox native orientation <device> landscapeLeft` (or `portrait`). Screenshots stay upright, so
  rotate them -90.
- `drag` and `long-press` take sideways points. `swipe` of the hide key worked with sideways pixels.
- On the iPad mini, the undocked keyboard's hide key is at about 704,1032 (points, upright). Its Esc in the toolbar is at about 24,728.
- On the iPhone 18 Pro, a turned device keeps the upright safe area, so the Dynamic Island covers Esc. This is not lumen's bug.
- `pinch CX CY R1 R2 MS` takes pixels, e.g. `pinch 603 1310 200 400 800`, and zooms the Stream's picture to 2x, upright and sideways.
- After a turn, iOS gives no true frame for an undocked or split keyboard, and keeps the guide's old width, until the keyboard is touched or `reloadInputViews()` is called (B97). Which frame is a turn's last differs from turn to turn under load, so check several turns, not one (B111).
- From the undocked keyboard, `drag 704,1032 624,925 --hold 1500 --ms 600` (points, upright) picks Split. `drag 703,1103 623,933 --hold 1500 --ms 600` on a split keyboard at the bottom edge gave a docked one.
- If a Host's row says Offline, check that the Test host still runs (`docker ps -a`): Sunshine can crash when lumen is killed in mid-Stream.
- On the iPhone 18 Pro, `swipe` and `pinch` take upright pixels even when the device is turned (T156). Keep pinch fingers off the Keyboard toolbar or the pinch is lost.
- On the iPad mini, a drag at the hide key's place when no keyboard is up grabs lumen's window corner and resizes the
  window. Take a screenshot first.
- To make lumen's window full screen again, tap the window controls (three dots, top left of the window), then the green
  one. Use `tap X Y`, in upright pixels.
- Since B112 lumen's window really resizes: its size is the window's, not the screen's.
- `tap X Y` in upright pixels works on the window controls and on the app at any window size. `long-press X Y` in points
  missed them when the app's window was sideways-shaped (B112).
- `key 'shift+;'` leaves Shift stuck for later digits until lumen is restarted. Type the colon and the port on the Soft
  keyboard's number page.
- Under heavy load, wait for the Host list before tapping. Check the state 10 s or more after a turn.
- `launch --console --terminate-running-process --env LUMEN_LOG=info com.ryha.lumen` starts lumen with its log on
  stdout. Send it to a file, and filter out `winit`.
- A colon typed as `key 225 --down`, `key 51`, `key 225 --up` leaves later digits right (B120).
- VideoToolbox in the Simulator refuses H.264 4:4:4 (OSStatus -8969). The real iPhone 15 Pro decodes it (B120).

## Gotchas

Found on the phone:

- On a real iPhone, stderr goes nowhere unless Xcode is attached. So lumen on iOS also writes each log line to the
  device log through syslog(3), at the Notice level (the lowest the device's syslog stream carries without a logging
  profile). Each line's text names its own level.
- A tap on an egui button held only 80 ms (the tap in `ui-15.sh`) is sometimes lost. The button lights up but is not
  pressed. The script sends its own 250 ms taps through WebDriverAgent. Filed as B10.
- A newly paired Host's row said offline until Refresh (B9). It is online right after Pairing now.
- A button tapped while the Soft keyboard is up may not be pressed. The script used to tap empty space first to end
  editing; since F55 a tap beside the Add a computer sheet closes it, so the script taps the sheet's Pair directly,
  and the pairing step taps Pair again when the PIN has not shown.
- Stale pairing requests pile up on the Test host after cancelled tries. Then `pin.sh` refuses: "More than one
  pairing request is waiting". The host step starts a fresh Test host, which clears them.
- Sunshine streams a wide desktop. On an upright phone, lumen shows the wide picture unturned across the phone's
  width, with black above and below (B25 changed this; T183's log shows rotation=None).
- The first Soft keyboard of a launch takes a moment to show. The script waits 2 s, and retries typing up to 3 times,
  clearing the field first.
- The PIN is read with tesseract from a black-on-white crop of the tallest text band, scaled to about 100 px high.
  Full-size digits were misread (7469 as 7409).
- "WebDriverAgent didn't answer" from `ui-15.sh`: the session that started WebDriverAgent may have ended and left its
  app stuck on the phone. `ui-15.sh up` sees it in the process list and starts no new one. With the phone's lock held,
  run `ios --udid=<UDID> kill com.ryha.wda.xctrunner` in the rig folder, then `ui-15.sh lumen-<task id> up` (seen in B63a).
- lumen went to the background in mid-Stream, the app switcher showed, and later screenshots were all black (B87):
  that was iFizBox's cleanup, not lumen. Its runner gives back every phone lock marked with the slot number of a
  session that ended (`tools/ui-release.sh`), and lumen's slots have the same numbers. The cleanup goes Home, swipes
  every app away and turns the screen off. `phone_lock` takes the lock with no slot number, so this cannot happen. The
  device log tells: `Received request to open "com.apple.springboard" from testmanagerd`, then `killed from app
  switcher`. When a run fails and its lock is gone, it says so.
- `target/iphone-check/` is shared by later tasks in the same slot. After `wait-for`, check the IPA (sha256 or version)
  or sign it again before installing (T204 found a B156 build there).
