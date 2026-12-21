# Desktop feature inventory (VoidLink, Artemis, moonlight-qt)

Written for task R2. Source: a read of `ref/voidlink` (iOS, Integration branch), `ref/artemis` (Android) and
`ref/moonlight-qt` (upstream desktop client). Run `scripts/fetch-refs.sh` to get them. Nothing here was run
against a live host: it is read from code. Paths are relative to the ref repo; Artemis paths are under
`app/src/main/java/com/limelight/`, VoidLink paths under `VoidLink/`, moonlight-qt paths under `app/`.
Line numbers were re-checked one by one on 2026-12-11 (task T14) against voidlink e916dac, artemis c5cf27f and
moonlight-qt c8b3e89, and will drift as those repos move.

Verdicts: **adopt** (build as the ref does), **adapt** (build, but differently), **drop** (gaming-only or not
useful on desktop).

## Index

| # | Feature | Verdict |
|---|---|---|
| 1 | Client resolution, portrait and rotation | adapt |
| 2 | Virtual display | adopt |
| 3 | Clipboard sync | adapt |
| 4 | Touch modes | adapt |
| 5 | Multitouch gestures | adapt |
| 6 | Custom swipes, toolbox, keyboard toolbar | adapt |
| 7 | Special keys, key combos, input grab | adapt (moonlight-qt's actions, lumen's own prefix) |
| 8 | Frame pacing | adapt |
| 9 | Stats overlay | adopt |
| 10 | Host discovery and adding hosts | adapt |
| 11 | Wake-on-LAN | adopt |
| 12 | Apollo permissions, server commands, OTP pairing | adopt (OTP, permissions), adapt (commands) |
| 13 | Mouse: relative, absolute, pointer lock | adopt |
| 14 | Pen and Apple Pencil | adapt |
| 15 | Video formats: HEVC, AV1, 4:4:4, HDR | adopt (4:4:4 and codecs), drop (HDR modes) |
| 16 | Audio, microphone | adopt (stereo, 5.1/7.1), adapt (microphone) |
| 17 | File transfer | adapt (later) |
| 18 | Zoom and pan | adopt |
| 19 | External display and window handling | adapt |
| 20 | Remote-input app (no video) | drop |
| 21 | Gaming-only features | drop |

## 1. Client resolution, portrait and rotation

- **Where.** Artemis: `nvstream/http/NvHTTP.java:849-893` (`launchApp`), `Game.java:420-431` (swap in portrait),
  `Game.java:1146-1186` (orientation lock), `Game.java:4021` (`rotateScreen`). VoidLink:
  `AppDelegate.m:54-66`, `Utility/PublicUtils.swift:665,716` (`nativeResolution`), `SettingsSwiftUI.swift:4680`
  (`writeFullscreenResolution`), `Network/HttpManager.m:331`.
- **How it works.** Neither client sends an orientation or rotation field. Both send only
  `mode=<width>x<height>x<fps>` in the launch query. Portrait is a client trick: when the device is in portrait,
  Artemis swaps width and height (pref `checkbox_auto_invert_video_resolution`, default on), and VoidLink
  writes the window's own pixel size, swapped for orientation, as the stream size. The host then makes a
  stream of that shape, and the host display (a virtual display, see 2) takes that mode. Artemis also sends
  `scaleFactor` (percent, default 100) as an Apollo extension. Mouse position uses the stream view's own size
  as the reference size, so rotation needs no extra field. Re-negotiation after a rotation means a new launch
  (the client quits and resumes with a new `mode`).
- **Verdict: adapt.** This is lumen's *Portrait mode*: ask for a rotated `mode` (and `scaleFactor`) at launch,
  and add a "match window size" resolution choice that follows the window rather than a fixed preset. Add
  live resize later by relaunching with the new size. Rotation locking is mobile-only.

## 2. Virtual display

- **Where.** Artemis: `NvHTTP.java:549-565` (reads `VirtualDisplayCapable`, `VirtualDisplayDriverReady` from
  `serverinfo`), `NvHTTP.java:887` (`virtualDisplay=1`), `AppView.java:82-83,453-545` (menu entries
  "start with virtual display" and "quit virtual display"). VoidLink: `Network/FoundationSunUtils.swift:5-60`
  (`customScreenMode`, `useVdd`, `display_name`, `GET /displays`), `Database/DataManager.swift:16-60,282-330`
  (per-host target display and strategy), `HostSettingsSwiftUI.swift:742-1540`.
- **How it works.** Apollo creates a virtual display sized to the requested `mode` when the launch carries
  `virtualDisplay=1`. The host says whether it can in `serverinfo`. VoidLink uses Foundation-Sunshine's
  different params (`useVdd=1`, `display_name=<id>`, a strategy such as primary or only) and lists host displays
  with `GET /displays`.
- **Verdict: adopt** the Apollo form (`virtualDisplay`, capability flags in `serverinfo`), per host setting
  "use a virtual display". It is what makes portrait and any window size work. Treat VoidLink's Foundation
  variant as out of scope unless a host needs it. Show a clear message when the driver is not ready.

## 3. Clipboard sync

- **Where.** Artemis: `NvHTTP.java:922-937` (`actions/clipboard?type=text`, GET and POST), `Game.java:271,2248-2405`
  (echo guard `ArtemisStreaming`, sync on focus change), `GameMenu.java:295-299`. Control packet `0x3001`
  (Set Clipboard, Apollo extension) is defined but carries no clipboard: in Artemis's moonlight-common-c fork
  (commit `c999436`) it sits only in the Gen7 encrypted table (`src/ControlStream.c:235`, index 13 at `:142`)
  and in `needsAsyncCallback` (`:1027`), but the client never sends it, and a received one has no handler and
  falls to `LC_ASSERT(false)` (`:1090-1094`). Apollo (`adc5c5a`) maps it (`src/stream.cpp:1036-1043`) only to
  log it and check the `clipboard_set` permission; it sets nothing. Clipboard sync therefore goes over HTTPS
  only. VoidLink: `Network/ClipboardHelper.swift` (`FoundationClipboardSession`),
  `FoundationClipboardProtocol.swift`, `FoundationClipboardHTTP.swift`, endpoints `/api/v1/clipboard/blob`.
  moonlight-qt: no sync; only Ctrl+Alt+Shift+V pastes local text as keystrokes (`streaming/input/keyboard.cpp:107-140`).
- **How it works.** Apollo: plain text over HTTPS, `GET`/`POST actions/clipboard?type=text` (needs the clipboard
  permissions, see 12). Artemis syncs smartly: send the client clipboard when the stream window gains focus,
  fetch the host clipboard when it loses focus, and tag its own writes to avoid loops. VoidLink's Foundation
  protocol also carries PNG images and has per-host policy, a rate limit and a throttled client pinned to the
  host certificate.
- **Verdict: adapt.** Build text sync first with Apollo's endpoints, on focus change plus an explicit "send" and
  "fetch" command, with an echo guard and a per-host off switch. Never log clipboard contents. Images later.
  Keep the "paste as keystrokes" fallback from moonlight-qt for hosts without clipboard support (Sunshine
  answers HTTP 200 with a body carrying status 404, which Artemis counts as unsupported).

## 4. Touch modes

- **Where.** Artemis: `Game.java:4106-4168` (`selectMouseMode`, `applyMouseMode`), `binding/input/touch/`
  (`AbsoluteTouchContext`, `RelativeTouchContext`, `TrackpadContext`). VoidLink: `Input/RelativeTouchHandler.m`,
  `AbsoluteTouchHandler.m`, `NativeTouchHandler.m`, `TrackpadTouchHandler.swift`, `DataManager.swift:72`
  (`TouchMode`). moonlight-qt: `streaming/input/reltouch.cpp`, `abstouch.cpp`.
- **How it works.** Modes: (a) *trackpad*: the screen is a touchpad that moves the host pointer relatively.
  Artemis's `TrackpadContext` is the most desktop-like: tap is left click, two-finger tap middle click, lift a
  second finger without moving is right click, tap-then-drag is drag, two-finger move scrolls (high
  resolution), flick momentum (friction 0.93), pointer acceleration `cbrt(magnitude/8)`, per-axis sensitivity.
  Constants: tap 230 ms and 30 px. (b) *direct touch* ("absolute"): the pointer jumps to the finger; long
  press (650 ms within 30 px) is right click, double tap 250 ms and 60 px, a second finger scrolls.
  (c) *multitouch passthrough*: touch and pen events go to the host as real touch (`LiSendTouchEvent`,
  `LiSendPenEvent`), which suits Windows touch apps. VoidLink's `TrackpadTouchHandler` sends real trackpad
  gestures (pinch, rotate) instead. (d) disabled. Artemis's "gaming" trackpad (`RelativeTouchContext`) is a
  weaker copy of (a).
- **Verdict: adapt.** Ship trackpad (Artemis `TrackpadContext` behaviour), direct touch, and touch passthrough as
  three selectable modes, with the timings as named constants. Drop the gaming variant and swapped-button mode.

## 5. Multitouch gestures

- **Where.** Artemis: `Game.java:3101-3115,3303-3350` (`enableMultiTouchGestures`, `handleMultiTouchGesture`), `utils/PanZoomHandler.java`. VoidLink:
  `Input/RelativeTouchGestureHandler.swift`, `TrackpadGestureMode` in `DataManager.swift:80`;
  `StreamView.m:175,297` with `CustomTapGestureRecognizer`.
- **How it works.** Artemis: 3-finger tap opens the soft keyboard, 4-finger tap the full keyboard, 5-finger tap
  the menu (300 ms window). Two-finger scroll in trackpad and direct modes. Pinch zooms the local view (see 18).
  VoidLink: N-finger tap (N is a setting) toggles the keyboard; two-finger scroll with inertia; pinch can be
  zoom of the viewport, a native trackpad pinch, or Ctrl+scroll sent to the host.
- **Verdict: adapt.** Two-finger scroll, pinch, and a configurable N-finger tap for the keyboard. Make the
  mapping of finger counts to lumen actions configurable instead of fixed.

## 6. Custom swipes, toolbox and keyboard toolbar

- **Where.** VoidLink: `ViewControllers/CustomEdgeSlideGestureRecognizer.{h,m}`, `StreamFrameViewController.m:368-390`
  (two edge swipes), `ToolboxViewController.swift`, `Input/InputAccessoryBar.swift`,
  `FloatingKeyboardButton.swift`, `IMEHelper.swift`, `KeyboardInputField.m`, `Input/CommandManager.swift`;
  `VoidLinkPreview/VirtualKeyboardView.swift`, `RadialMenuOverlayView.swift`. Artemis:
  `binding/input/virtual_controller/keyboard/KeyBoardController` (full on-screen keyboard with sticky modifiers),
  `ui/StreamView.java:131`, `Game.java:4306-4347` (IME commit text).
- **How it works.** VoidLink has two edge swipes: one opens the settings/back menu and the other the Toolbox
  (a panel of host commands), each with configurable edge, distance and sensitivity. There is no
  user-defined swipe-to-action map in the code; the swipes are fixed in purpose. The *accessory bar* sits above
  the iOS keyboard: a scrollable row of buttons that each send a key combo, and the person can add, reorder,
  delete and drag out custom buttons (persisted as `InputAccessoryBarButtonRecord`). Artemis has a full
  on-screen keyboard with sticky modifiers, snapping and editable layouts, and sends IME-committed text in
  chunks with a 15 ms delay.
- **Verdict: adapt.** A keyboard toolbar of modifier toggles (Ctrl, Alt, Shift, Super, Esc, Tab, arrows, F-keys)
  that stick until the next key, plus user-defined combo buttons, is the highest-value touch feature for desktop
  work. Add one edge swipe for a lumen menu. Skip radial menus and gaming widgets.

## 7. Special keys, key combos and input grab

- **Where.** moonlight-qt: `streaming/input/input.cpp:64-134,300-321`, `keyboard.cpp:29-470`. VoidLink:
  `Input/KeyboardSupport.m`, `StreamView.m:1590-1633`, `Input/CommandManager.swift:216,499-523,742-805`.
  Artemis: `Game.java:2225-2245` (`sendKeys`), `GameMenu.java:159-242`, `utils/KeyConfigHelper`,
  `utils/KeyMapper`, `binding/input/KeyboardTranslator.java`, `KeyboardAccessibilityService.java`.
- **How it works.** moonlight-qt reserves Ctrl+Alt+Shift plus a letter for client actions: Q quit stream, Z ungrab,
  X fullscreen, S stats, M mouse mode, C hide cursor, D minimize, V paste as keystrokes, L pointer-region lock,
  E quit app, K keyboard grab. Some work only in a desktop environment. System-key grab is
  `SDL_SetWindowKeyboardGrab`, with modes off, fullscreen-only or always, and the Super key is forwarded as
  Meta only while the grab is on. VoidLink uses the same prefix with D exit, O stats, S settings, M mouse, C
  pointer, Q quit. Artemis and VoidLink send host-side combos (Alt+F4, Win+D, Ctrl+Shift+Esc, Ctrl+Alt+Del
  style) from a menu: press keys in order with accumulating modifiers, then release in reverse after a delay
  (needed on slow links). Combos are user-editable lists of `VK_*` names or hex codes. Scancodes go to the host
  as Win32 VK codes, with Command mapped to Meta. Lumen has them now too (F69), as the person's Host key combos.
- **Verdict: adapt.** This is lumen's *Key combo* engine and *Input grab*: a configurable prefix plus action
  table (adopt moonlight-qt's actions), a host-combo list with auto-release, and grab modes off, fullscreen,
  always. Keep Alt+Tab, Super and Alt+F4 on the host while grabbed, with an always-reachable ungrab combo.

## 8. Frame pacing

- **Where.** Artemis: `preferences/PreferenceConfiguration.java:646-668`, `Game.java:757-776,3836`,
  `binding/video/MediaCodecDecoderRenderer.java:1135-1431` (Choreographer). VoidLink: `Stream/Connection.m:1105-1130`,
  `Utility/FrameQueue.m`, `Metal/MetalViewController.m:90-186`, `Stream/FrameInterpolator.swift`.
  moonlight-qt: `streaming/video/ffmpeg-renderers/pacer/pacer.cpp`, `session.cpp:2225-2250`.
- **How it works.** moonlight-qt's pacer keeps a short queue (max 3 frames), driven by a vsync source, and
  drops frames above a target depth of 1. When the stream rate is at or above the display rate, the target relaxes to 3 if the queue fell back to 1 or less within the last 500 ms (`pacer.cpp:239-274`). Vsync is forced off
  when display Hz + 5 is below the stream fps. Artemis offers latency (render at once), balanced
  (Choreographer-based, adaptive drop on jitter and pressure), cap-fps and smoothness. VoidLink: pull renderer or
  a frame queue, a `CADisplayLink` that pins the refresh range to the stream fps, and optional interpolation.
- **Verdict: adapt.** Desktop work values low latency but not at the price of tearing. Build a small pacer:
  present the newest frame on vsync, a queue limit of 2 to 3, and a latency mode (present at once, may tear)
  as the alternative. Drop frame interpolation and the many Artemis modes.

## 9. Stats overlay

- **Where.** moonlight-qt: `streaming/video/overlaymanager.{h,cpp}`, `ffmpeg.cpp:805-930`. Artemis:
  `Game.java:3946-3953`, `MediaCodecDecoderRenderer.java:~1790-1850`, `utils/PerformanceDataTracker`.
  VoidLink: `Stream/StreamManager.m:262-360`, `StreamFrameViewController.m:1493-1540`, `Utility/BandwidthTracker.m`.
- **How it works.** Toggled by a key combo (Ctrl+Alt+Shift+S or O), a menu entry or a pref. Two levels: lite
  (bandwidth, RTT, decode ms, loss %, fps) and big (resolution, fps, codec, bitrate, incoming and rendered fps,
  host processing latency min, max and average, network drops, RTT and variance, decode time).
- **Verdict: adopt.** Two levels with the same fields, drawn by the renderer. Needs counters from the video
  and control paths.

## 10. Host discovery and adding hosts

- **Artemis.** `nvstream/mdns/NsdManagerDiscoveryAgent.java:22` (Android NSD) and `JmDNSDiscoveryAgent.java:23`
  (fallback), both for `_nvstream._tcp`. `computers/ComputerManagerService.java:49,394,701` queries every 1 s,
  and polls the local, remote, manual and IPv6 addresses in parallel, matching the stored UUID. Three failed
  polls mean offline. Manual add (`preferences/AddComputerManually.java:104-215`) takes `host`, `host:port`,
  `[v6]` and `[v6]:port`, default port 47989, then polls `serverinfo`. Hosts live in SQLite
  `computers4.db` (UUID, name, addresses, MAC, server cert).
- **Why Artemis shows none of a Tailscale person's hosts.** Discovery is multicast mDNS only, and Tailscale
  does not carry multicast, so nothing is discovered. A host must be added by hand with its Tailscale IP or
  MagicDNS name. After that, any VPN transport counts as remote streaming (smaller packets, 1024).
  VoidLink has the same shape (NSNetServiceBrowser, `Network/MDNSManager.m`, a 2 s poll in `DiscoveryWorker.m:26`,
  manual IP in `MainFrameViewController.m:1046`) and adds EasyTier mesh hosts (`Integrations/EasyTier`),
  but no Tailscale code.
- **moonlight-qt.** `backend/computermanager.cpp:380-392` uses the bundled qmdnsengine for
  `_nvstream._tcp.local.` and can turn mDNS off. `addNewHostManually` (`:738`) takes host, host:port or an IPv6
  literal. One polling thread per host (`:405-421`), the app list refreshed every 10 polls. Hosts persist in
  `QSettings` (`SER_HOSTS`, with a backup key). `gui/PcView.qml:197` has a connection-test dialog.
- **Verdict: adapt.** Do all of: mDNS (for LAN), manual add by name or IP and port (with IPv6), Tailscale peer
  listing (query the local Tailscale status, probe each peer on 47989, no multicast), and a persisted
  host list keeping every known address of a host, matched by UUID. Poll each host, with offline after
  three failures. Add a connection-test result that says why a host is unreachable. Hosts that are reached by
  Tailscale must not depend on mDNS at all.

## 11. Wake-on-LAN

- **Where.** Artemis: `nvstream/wol/WakeOnLanSender.java`, `PcView.java:629,750`. VoidLink:
  `Network/WakeOnLanManager.m:44-225`. moonlight-qt: `backend/nvcomputer.cpp:225-290`, `gui/PcView.qml:190`.
- **How it works.** The MAC comes from `serverinfo`. A magic packet goes to UDP ports 9 and 47009 plus the GFE
  ports (47998, 47999, 48000, 48002, 48010), to every interface's broadcast address.
- **Verdict: adopt.** Store the MAC, show "Wake" for an offline host. It only reaches a LAN, not Tailscale:
  say so.

## 12. Apollo permissions, server commands and OTP pairing

- **Where.** Artemis: `nvstream/http/ComputerDetails.java:173-222` (permission bits), `GameMenu.java:274-313`
  (server commands, `LiSendExecServerCmd`, control packet `0x3000`), `nvstream/http/PairingManager.java:212-223`
  (`otpauth`), `PcView.java:138,259-266,584`.
- **How it works.** `serverinfo` carries a permission bitmask: input (controller, touch, pen, mouse, keyboard),
  operations (clipboard set and read, file upload and download, server command), actions (list, view, launch).
  New clients get view and list only. OTP pairing: a passphrase and a 4-digit PIN, and the client adds
  `otpauth=` plus uppercase hex of SHA-256 over the string `pin + saltHex + passphrase` (in that order, checked in `PairingManager.java:212-223`) to the `getservercert` request, so no one has to type the
  PIN on the host.
- **Verdict.** Adopt OTP pairing (it works over a VPN where nobody sits at the host) and show the permission
  state, greying out features the host denies (clipboard, touch). Adapt server commands: list them from
  `serverinfo` and run on demand, behind a confirmation.
- **Built (F61).** What the Host refuses is named in a notice as the Stream starts and in a line in the phone's
  Edge menu and the desktop's Key combo cheat sheet. Paste as typing is grey when the keyboard is refused
  (`crates/lumen-app/src/permissions.rs`).

## 13. Mouse: relative, absolute and pointer lock

- **Where.** moonlight-qt: `streaming/input/input.cpp:330-402`, `mouse.cpp`. VoidLink: `StreamView.m:240-257`,
  `StreamFrameViewController.m:2545`, `CursorInertia.swift`. Artemis: `Game.java:2794-3081,2845`,
  `binding/input/capture/`.
- **How it works.** Relative mouse needs pointer capture (SDL relative mode, falling back to a hidden cursor).
  Absolute mode syncs the client and host cursors on capture and can be toggled live. Also: swap buttons,
  reverse scroll, high-resolution scroll, back and forward buttons, pointer-region lock.
- **Verdict: adopt.** Absolute mode as the desktop default (no capture needed), relative mode for hosts where
  the cursor is hidden, a live toggle, high-resolution scroll. Drop cursor coasting.

## 14. Pen and Apple Pencil

- **Where.** VoidLink: `Input/PencilHandler.swift`, `PressureCurve.swift`. Artemis: `Game.java:2651-2765`.
- **How it works.** `LiSendPenEvent` with pressure, tilt, azimuth, barrel roll and hover; VoidLink adds a
  pressure curve, side button, double tap and squeeze mapping, and tip offset calibration.
- **Verdict: adapt.** Send pen events with pressure and tilt, with a plain mapping. Skip the squeeze and
  calibration at first. Needs the host's pen permission.

## 15. Video formats

- **Where.** Artemis: `Game.java:600-733`, `preferences/PreferenceConfiguration.java`. VoidLink:
  `MainFrameViewController.m:1259-1312`, `Stream/VideoDecoderRenderer.m:423-434`. moonlight-qt:
  `session.cpp:738-940`, prefs `videoCodecConfig`, `enableYUV444`, `enableHdr`.
- **How it works.** H.264, HEVC and AV1 are negotiated at launch. 4:4:4 (HEVC REXT, AV1 High) is in VoidLink and
  moonlight-qt but not requested by Artemis. Above 4096 px needs HEVC or AV1.
- **Verdict.** Adopt codec choice with auto and 4:4:4: it makes text crisp, which matters for desktop. Drop HDR
  game modes (send neutral defaults).

## 16. Audio and microphone

- **Where.** Artemis: `res/values/arrays.xml:51-55`, `Game` (`localAudioPlayMode`, `surroundAudioInfo`).
  VoidLink: `Input/MicHandler.swift`. moonlight-qt: prefs `playAudioOnHost`, `muteOnFocusLoss`.
- **How it works.** Stereo, 5.1 or 7.1 at launch, and a "play audio on host" flag. VoidLink sends microphone
  audio to the host.
- **Verdict.** Adopt stereo, a 5.1 and 7.1 option, play-on-host and mute on focus loss. Adapt the microphone
  (useful for calls on the remote desktop; check Apollo or Sunshine support first).

## 17. File transfer

- **Where.** VoidLink: `ClipboardHelper.swift:639-1330` (`/api/v1/file-transfer/...`). Artemis: permission bits
  and control packet `0x3002` only.
- **How it works.** An offer, pull and chunk protocol with a document picker and progress. It is a Foundation
  extension, not stock Apollo.
- **Verdict: adapt, late.** Wait until Apollo's file endpoints are confirmed against the host source.

## 18. Zoom and pan

- **Where.** Artemis: `utils/PanZoomHandler.java`, `Game.java:4007`. VoidLink: viewport zoom in
  `RelativeTouchGestureHandler.swift`.
- **How it works.** Scale up to 10x with a clamped pan, a toggle, and the zoom can persist.
- **Verdict: adopt.** It is vital on a phone showing a desktop. Do the zoom in the presenter, not the host.

## 19. External display and window handling

- **Where.** VoidLink: `SceneDelegate.m:184-400`, `PublicUtils.swift:665-716`. Artemis: `Game.java:401-415`.
  moonlight-qt: `session.cpp:888-916,1433-1900`, `streamingpreferences.cpp:112-187`.
- **How it works.** moonlight-qt has exclusive fullscreen, borderless fullscreen and windowed modes, a resizable
  high-DPI window, and Wayland forced to borderless. Mobile clients use the external display's mode.
- **Verdict: adapt.** Windowed and borderless fullscreen on desktop, resizable, high-DPI; no exclusive
  fullscreen. External display on mobile later.

## 20. Remote-input app

- **Where.** Artemis: `nvstream/http/NvApp.java:6`, `Game.java:820-825`.
- **How it works.** A special app UUID (`8CB5C136-DA67-4F99-B4A1-F9CD35005CF4`) means input only, trackpad, no
  video. It is a way to use the phone as a remote trackpad.
- **Verdict: drop.** Not desktop-streaming. Revisit only if asked.

## 21. Gaming-only features (all dropped)

Gamepad and controller handling (Artemis `binding/input/ControllerHandler.java`, VoidLink `Input/ControllerSupport.m`,
`VoidController`, GameSir, Kishi), rumble and trigger rumble, motion and gyro (VoidLink `Input/MotionHandler.swift`),
battery and LED, on-screen gamepad and its editor (VoidLink `Input/OnScreenControls.m`, `GamingWidget.swift`,
Artemis `binding/input/virtual_controller/`), frame interpolation (VoidLink `Stream/FrameInterpolator.swift`),
stereo 3D, HDR modes, USB Xbox drivers, PiP and TV channels, VoidLink's in-app purchase manager and TV app.
Where the protocol needs fields (`remoteControllersBitmap`, `gcmap`, HDR caps), send neutral values.

## Ranked build list

1. **Host list and discovery**: manual add, mDNS, Tailscale peers, polling, persistence (10). Without this the
   person sees no hosts.
2. **Key combo engine and input grab** (7). The base of desktop use.
3. **Resolution, virtual display and Portrait mode** (1, 2). The reason lumen exists.
4. **Stats overlay** (9) and **frame pacing** (8): the first things needed to judge latency.
5. **Mouse modes** (13): absolute default, relative, high-resolution scroll.
6. **Touch: trackpad, direct touch, two-finger scroll, zoom and pan** (4, 5, 18).
7. **Keyboard toolbar with sticky modifiers and custom combos** (6).
8. **Clipboard sync, text** (3), with OTP pairing and permissions display (12).
9. **4:4:4 and codec choice** (15), **audio options** (16).
10. **Wake-on-LAN** (11).
11. Touch passthrough and pen (4, 14), edge swipe menu (6), window handling polish (19).
12. Later: file transfer (17), microphone (16), server commands (12), clipboard images (3).

Unresolved questions, for a live check with the test host (T2): what Apollo does on a rotated `mode` after
resume, whether `scaleFactor` is honoured by Sunshine, and which permission bits a fresh pairing gets.
