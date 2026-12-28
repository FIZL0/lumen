# By-hand checks

The checks that tasks could not run themselves, sorted by what each one needs. Triaged in T44 on 2026-12-14 from
the runner's by-hand list (77 checks from 61 tasks), against main at a89db93.

Each check is on one line, with the ids of the tasks that skipped it. Merged duplicates name every id. A check
that asked for several systems at once (for example "discovery on Windows, macOS, iOS and Android") is split into
one line per group, so each group holds everything one device needs; each of those lines is a different check. Checks that
later tasks already covered are listed at the end under **Already covered**, with the task that covered them, so
every one of the 77 is accounted for.

T55 (2026-12-15) added the checks that landed since (F35 and F39 to F54a, T49, T53, B20) to these groups. The
runner's own Try these by hand list now holds the checks under **On the runner's list** at the end (the newest
count is the T155 paragraph there); everything else is here, and a task that unlocks a group (an iPhone rig, an Apollo Host) runs the group from this file.

Three queued tasks will let agents run whole groups without a person:

- T45 registers the iPhone 15 Pro rig, so agents can run the **iPhone** checks with `scripts/iphone-check.sh`.
- The Apollo test host (T116, in this desktop's windows-vm, base port 27989) lets agents run the **Apollo** checks: take the shared tool with `--needs apollo`, start it with `scripts/apollo-host/up.sh` and stop it with `scripts/apollo-host/down.sh` (docs/test-host.md, "Apollo test host on this desktop"). The T490 plan (T46) is gone. Sound from it was heard in T119 (VB-CABLE is installed in the VM; about half the runs got no audio, which is B80). B80 is fixed, and T128 (2026-12-25) checked it with the app: five `scripts/app-user.sh start apollo` runs in a row each had picture and sound. T133 (2026-12-25) tone-checked the app's own sound in five more runs. T129 (2026-12-25) bound it to a LAN address: serverinfo answered there from this desktop, and `up.sh` without `APOLLO_HOST_BIND` went back to 127.0.0.1 only. Still not tried: a tailnet address and a client on another device.
- T47 records lumen's sound and checks it with a script, so the **Ears** checks need no listener.

## iPhone (the iPhone 15 Pro rig, docs/iphone.md)

T56 (2026-12-16) ran this group on the rig against the Test host. The lines that passed are under **Already
covered**. Each line left here says why the rig could not finish it, or names the bug it found.

- Needs a person: hear the Host's sound on the iPhone for 30 s of a Stream. T56 saw in iOS's log that lumen's audio session played for the whole 30 s. Nobody listened, and the Test host's sound is silent (B12). Part of this: after 2 min on the Home screen and back, the Stream's sound still plays (B71; T102).
- Passed on the phone (T70, 2026-12-22): an AV1 Stream decoded through VideoToolbox on the iPhone 15 Pro (A17 Pro), with the picture and colours right. The Test host encodes AV1 on this desktop's GPU; the run was `TEST_HOST_ENCODER=vaapi KEEP_HOST=1 scripts/iphone-check.sh all`, then AV1 was picked under Settings > Quality > Codec and the Host connected again. lumen asked for AV1 4:2:0, Sunshine made `av1_vaapi` on the RX 9070 XT, and the phone made a VideoToolbox session for codec av01 (NV12): about 60 frames a second over 20 s, mean decode 6.7 ms. The saved picture had the xterm, xclock and title bars drawn, and the desktop background (47, 53, 65) against the Host's #2e3440 = (46, 52, 64) is rounding; the clock moved over 10 s. Not checked: 10-bit AV1 (P010), since lumen asks for 8-bit. The Mac (M3) decoded the same AV1 Stream on 2026-12-17; the iPhone runs the same decoder code (F36). T99 (2026-12-22) ran it again and read the Stats overlay: at Full it names `2556x1438 AV1 (videotoolbox)`, 35.5 Mbps, 60 fps received and shown, 0 dropped, 7.6 ms decode on the first line (the decode stage alone 6.6 ms); the screenshot's picture and colours were right (background (47, 53, 65), xterm white, the clock moved over 8 s). The phone reached the Test host only on the desktop's LAN address (`TEST_HOST_BIND`), not over Tailscale.
- Needs a person: discovery over Tailscale on the iPhone. With Tailscale on and Wi-Fi off (mobile data), open Hosts; a saved Host shows up over Tailscale. The rig's phone has no mobile service (the status bar shows SOS) (F22).
- Needs a person with a Linux Host that has working input: type "lumen typed" with the Soft keyboard into a terminal and see the words, not hex. T4a and T56 showed the Host gets the right key presses, but the Test host has no input device to show them with (B11).
- Needs a person: the home indicator during a Stream. It fades while the Stream is up, comes back on the Host list, and the first swipe up from the bottom edge is deferred; held sideways, the picture stays edge to edge. Screenshots do not show the indicator, and the rig's synthetic swipe up went straight to the app switcher, so it cannot tell whether a real finger's first swipe is deferred (F57, R31, R28).
- Needs a person: the real move from Wi-Fi to mobile data during a Stream with a Host reached over Tailscale, on a phone with mobile service. Does the Stream go on without picking the Host again? The rig's phone has no mobile service (T67). T106 passed the Wi-Fi off and on part (see **Already covered**).
- Needs a person: pinch to zoom, pan and Fit picture during a Stream. How it feels, whether the 30-point pinch threshold is right, and that two-finger scrolling does not feel late. The rig can make a two-finger pinch since T156, but how it feels still needs a person (F56; on the runner's list).
- Passed on the phone (T78, 2026-12-22), bug B30: Portrait while streaming from the ⋯ panel turned the Sunshine Host's desktop a quarter and filled the tall screen on the first tap, and the second tap brought it upright and fitted again, with black bars above and below. The journal is journal/2026-12-22-T78-iphone-by-hand-checks (README.md, b30-portrait.jpg).
- Passed on the phone (T78, 2026-12-22): a Host restart during a Stream (B29) showed "The Host stopped answering (it restarted, or the network changed): reconnecting…" for about 7 s, and the Stream came back by itself, with no "This computer was too busy" message. The journal is journal/2026-12-22-T78-iphone-by-hand-checks (README.md, b29-host-restart.jpg).
- Passed on the phone (T78, 2026-12-22): Ctrl+Alt+Del from the Edge menu (B37) closed the menu and the Test host's log showed the six key packets (LCtrl, LAlt, Delete down, then up in reverse, Delete with the extended flag in modifiers 0x16). The journal is journal/2026-12-22-T78-iphone-by-hand-checks (README.md, b37-edge-menu.jpg, b37-host-keys.log).
- Passed on the phone (T107, 2026-12-22): B72's slow link over Tailscale. On a clean link the picture kept moving for 70 s, with no Slow link notice and no bitrate drop. On an 18 Mbps netem link it froze for 4.4 of 52.3 s, then the Slow link notice showed, the Stream started again at a lower bitrate, and the picture moved. The journal is journal/2026-12-22-T107-slow-link-iphone (README.md, slow-a.jpg, slow-c.jpg, clean-c.jpg, clean-d.jpg). The person's own iPhone on the network where it froze is still not checked.
- Passed on the phone (T110, 2026-12-22): the End confirm popup (F73). During a Stream from the Test host, End Stream in the Edge menu showed "End the Stream?" with the line "The Host closes the app you are using.", a red End on the left and Cancel on the right, over the dimmed picture. The Stream kept running behind it. Cancel closed it and the Stream went on, and End ended the Stream and showed the Host list. The layout matches lumen's renderer pictures in journal/2026-12-22-F73-end-confirm. The journal is journal/2026-12-22-T110-iphone-end-confirm-edge-menu (README.md, f73-end-confirm-iphone.jpg, f73-cancel-then-end-iphone.jpg).
- Passed on the phone (T110, 2026-12-22): the Edge menu's Option icons (F76). Each Option has its icon at the left of its words, as in lumen's renderer pictures in journal/2026-12-22-F76-edge-menu-icons: End Stream a power button, Next display a monitor, Stats a chart, Paste as typing a clipboard, Ctrl+Alt+Del a lock, Portrait a phone in a turning arrow, and Fit picture a frame's corners. With a Host key combo (Super+D) added, its row had a keyboard icon. No words were covered. The journal is journal/2026-12-22-T110-iphone-end-confirm-edge-menu (README.md, f76-edge-menu-iphone.jpg, f76-edge-menu-host-key-combo-iphone.jpg).
- Passed on the phone (T115, 2026-12-22): the Edge menu and the End confirm popup held sideways (F73, F76). During a Stream from the Test host, the phone was turned with WebDriverAgent's orientation call. The Edge menu showed End Stream, Next display, Stats, Paste as typing, Ctrl+Alt+Del and Cancel, each icon at the left of its words, inside the Safe area, the same set and layout as journal/2026-12-22-F76-edge-menu-icons/edge-menu-icons-sideways-light.png (on the phone, Cancel lies over the top of the Keyboard toolbar, which stays under the menu; the renderer's picture has no toolbar). End Stream showed "End the Stream?" with End on the left and Cancel on the right, centred over the dimmed picture, as in journal/2026-12-22-F73-end-confirm/end-confirm-sideways-black.png. Cancel kept the Stream going, and End showed the Host list. The journal is journal/2026-12-22-T115-iphone-sideways-and-app-row (README.md, f76-edge-menu-sideways-iphone.jpg, f73-end-confirm-sideways-iphone.jpg, f73-cancel-then-end-sideways-iphone.jpg).
- Passed on the phone (T115, 2026-12-22): Host details' App row (F77). With a second app, Big Clock, on the Test host, the paired Host's details showed the App row under Virtual display, reading `Desktop (default)`. Its drop-down listed `Desktop (default)` and `Big Clock`, with no second Desktop. After Big Clock was picked the row read `Big Clock`, and Connect streamed it: the Test host's log showed the launch with Big Clock's app id and xclock starting. Against an Apollo Host it is still on T59. The journal is journal/2026-12-22-T115-iphone-sideways-and-app-row (README.md, f77-app-row-iphone.jpg, f77-app-choice-list-iphone.jpg, f77-app-big-clock-chosen-iphone.jpg, f77-stream-big-clock-iphone.jpg).
- Not seen on a fresh install (T78, 2026-12-22): F64c's PIN skeleton ("Making a PIN…") on a first Pairing. The client certificate was made in under about 0.5 s, and the sheet's slide-in hid it from the screenshots, which were taken about every 0.37 s. A screen recording or a slower device would be needed. The journal is journal/2026-12-22-T78-iphone-by-hand-checks (README.md, f64c-first-pairing.jpg).
- Needs a person, after R32: in Trackpad mode, a long press then a drag in one gesture got no button press under the rig's synthetic touch, while a still long press did. R32 finds out whether lumen or the rig is at fault; a real finger settles it (F49).
- iPhone lines moved to the Apollo group, because only Apollo has them: clipboard sync (F12), Touch passthrough's touch packets (F49), and one-time PIN pairing (F46).
- Other bugs T56 found here: B27 (a paired Host also listed under Found nearby), B28 (the pairing sheet names web page port 47990 for a Host on another port), and B29 (a Host restart is reported as "This computer was too busy"; fixed, and passed on the phone in T78).
- Passed on the phone (T104, 2026-12-22): a throwaway build, never committed, scrambled the bytes of each NAL unit after its header just before VideoToolbox, only when lumen was launched with a LUMEN_DAMAGE setting: one frame 8 s after the first frame, then every frame from 20 s to 24 s, IDR frames included. The H.264 came from the Test host (software encoder) over the LAN. VideoToolbox does not hide damaged frames: every damaged frame (202) came out as the error "VideoToolbox decode failed: OSStatus -12909" (kVTVideoDecoderBadDataErr) in place of a picture. The single damaged predicted frame: lumen asked for one IDR frame and did not reset the decoder; the picture went on (B76). During the burst the Host answered each IDR request with an IDR frame within about 30 ms, and each damaged IDR frame failed: lumen reset the decoder, then on the next one made a new decoder, alternating, 100 resets and 100 new decoders in the 4 s; the Host's log shows 202 IDR requests (B77). The screenshots stood still during the burst (21.7 s and 23.0 s after Connect, which was about 0.04 s before the first frame) and moved again from 24.3 s, about 0.3 s after the burst; the clock moved over the next 20 s. The journal is journal/2026-12-22-T104-videotoolbox-real-failure (README.md, before-burst.jpg, during-burst.jpg, after-burst.jpg, after-burst-2.jpg, lumen-log-excerpt.txt). Not checked: HEVC and AV1 with damage (only H.264 ran).
- Passed on the phone (B87a, 2026-12-25): Home and back during a Stream, away 1 s and 10 s, the picture moving again by 3.7 s; `scripts/iphone-check.sh all` three times in a row. To rerun: `IPHONE_ME=<task id> TEST_HOST_BIND=<LAN address> bash journal/2026-12-25-B87a-live-iphone-checks/three-runs.sh` (argument 0 = back check only, which needs lumen already installed and paired and the Test host running). The journal is journal/2026-12-25-B87a-live-iphone-checks (README.md, back-1-*.jpg, back-10-*.jpg).
- Passed on the phone (T152, 2026-12-26): B95's check on the iPhone 15 Pro, from this branch (with B95's fix), against the Test host over Tailscale. After a Stream was ended, the Host's row turned online by itself with no tap on Look again: in the restart case about 7 s after the Test host answered again, and in the frozen case about 2 s after. The journal is journal/2026-12-26-T152-iphone-row-online-after-end (README.md, restart-offline-then-online.jpg, hang-offline-then-online.jpg), and the run is end-check.sh in that folder.
- Passed on the phone (T156, 2026-12-26), bug B98: Trackpad mode with the desktop's shape different from the Stream's (black bars). On the iPhone 15 Pro, against the Test host at 1280x1024 on the LAN address, the Host's pointer at the bottom right corner (1279,1023) stayed in view at 2x with the Soft keyboard up, above the Keyboard toolbar, with no mouse packet from the keyboard; a pull back moved it to 1238,1004, in view. The Simulator passed upright and sideways for 1280x1024. To rerun: `IPHONE_ME=<task id> TEST_HOST_NAME=... TEST_HOST_PORT=... TEST_HOST_BIND=<LAN address> bash journal/2026-12-26-T156-pointer-in-view-phone/pointer-check.sh`, with a signed IPA, a Test host started with TEST_HOST_RES=1280x1024 and TEST_HOST_LOG_LEVEL=debug, and xdotool installed in the container; it prints the Host's pointer and saves pictures in target/iphone-check/t156/, which someone must look at (exit 0 alone proves only the setup). The journal is journal/2026-12-26-T156-pointer-in-view-phone (README.md, iphone.jpg, upright.jpg, sideways.jpg, wide-desktop.jpg).

## iPad (a real one; none is attached to any machine here)

- Needs a person: T163's combined real iPad check: the hardware keyboard, the floating Soft keyboard, and on an iPad mini Split and Undock with turns. Use 0.4.1 or later. Keep lumen full screen until B111 is fixed: with the Soft keyboard undocked and lumen's window smaller than the screen, the Keyboard toolbar stays behind the keyboard. The Simulator passed 2026-12-27 except B111; Undock was looked at 12 s after each turn, so its 2 s is not measured. This line also covers the B88/T142 typing line and most of the B93/T153/T154 line. Steps in journal/2026-12-27-T163-real-ipad-keyboards (README.md).
- Needs a person: typing on the floating Soft keyboard of a real iPad in a Stream, every letter reaching the Host (B88, T142). Use a version after 0.2.4, since 0.2.4 lacks B88's fix. It needs a person's hands because no iPad is attached to any machine here and an iPhone has no floating keyboard; the iPad Simulator passed (B88). Steps in journal/2026-12-25-T142-real-ipad-floating-keyboard (README.md).
- Needs a person: a Stream's picture moves smoothly on an iPad with a 120 Hz screen (B39, B41, T148). No iPad is attached to any machine here, and the Simulator cannot show it. The keyboard half passed in the iPad Pro 13 Simulator (T148, 2026-12-26).
- Needs a person: the split or undocked Soft keyboard on a real iPad keeps the Keyboard toolbar uncovered (B93, T153, T154). Use 0.4.0 or later, which has B93 and B97, and keep lumen full screen until B111 is fixed. No iPad is attached to any machine here, and an iPhone has no split keyboard. The iPad mini Simulator passed upright (2026-12-26), but once the toolbar was still behind the keyboard about 3 s after a drag up, cause unknown: watch for that. The sideways turn (B97) is fixed since 0.4.0 (`git tag --contains 45829a5` lists v0.4.0 and v0.4.1), so it is checked too. Steps in journal/2026-12-26-T153-real-ipad-split-keyboard (README.md). T154 (2026-12-26) looked again, also in the Mac's Xcode device list, and found no iPad, so it is asked of the person.

## Android phone (none is attached to this machine yet: the `android` shared tool, run by an agent once one is plugged in)

- Install the APK and use it; press Home and come back during a Stream, and the Stream goes on (F31, T31).
- Hardware decode on the phone: H.264, HEVC, AV1 and 10-bit pictures look right, and a new Stream shows its picture within seconds (F29, F28, R20, T49).
- When the decoder is reclaimed or the media service restarts during a Stream, the decoder-failure line shows and the picture keeps moving (B20, T53).
- Phone keyboard, Edge menu, Settings, one-time PIN form and Touch modes as in the iPhone group (F42, F43, F44, F46, F49).
- Trackpad mode: a finger moves the Host's pointer, taps click, two fingers scroll (F27, F38).
- Keyboard toolbar and Soft keyboard in a Stream: show, hide, type, and tap the Extra-keys row (F37, F33, K1).
- The Keyboard toolbar is one full-width row right on the Soft keyboard: its bottom edge touches the keyboard's top, it scrolls sideways under a finger (a drag never presses a key), and the hide button sits at the right end; in landscape with a camera cutout no button sits under the cutout (B14, B39).
- Press back to hide the Soft keyboard while Ctrl is latched; one tap brings it back with Ctrl not latched (B8).
- Delete on the Soft keyboard (Gboard) removes characters in Address and on the Host during a Stream (B13).
- Quick taps on Pair and Cancel change the screen at once (B10).
- With Developer options > Don't keep activities on: open lumen, press Home, open it again; the Host list shows (B15).
- Open lumen 20 times with Force stop in between; it opens every time (B17).
- Clipboard sync on the phone with a Host that allows it (F12).
- Turning the phone during a Stream follows the device in Portrait mode (F11).
- Discovery on the phone: a Host on the same LAN shows in the Host list (F14).
- Discovery over Tailscale on the phone: with Tailscale on and the phone off the home Wi-Fi (mobile data), open Hosts; a saved Host shows up over Tailscale (F22).
- Hear the Host's sound on the phone (F9).
- The new phone UI: the Host list, Add a computer sheet, pairing sheet and Settings screen look right, and Back leaves Settings and closes a sheet (F55).
- The look of the Host list, Settings, Add a computer, the pairing sheet, the key row and the Edge menu, in light and dark (F64a, F64b, F64c, F64e; T74a).
- Remove animations stops the spinner in the Host list (F64a; T74a).
- The key row rises with the keyboard, a swipe on it presses no key, and the three-dot panel opens (F64e, B39; T74a).
- Edge menu with the Soft keyboard up: every button is above the Soft keyboard or scrolls into view (B42a; T74a).
- Keep awake during a Stream (F67; T74a): leave a Stream untouched past the phone's screen timeout and the screen stays on; leave the Stream and it sleeps.
- Switch the phone between light and dark with lumen open; lumen follows at once (B70; T74a).
- Not run yet: a real MediaCodec failure, where every picture fails, resets and then replaces the decoder during a Stream (B77). T104 showed the method works on VideoToolbox (damaged frames fail with an error, they are not hidden), and T112 runs the same on the Android phone.

## Apollo (a Windows Host running Apollo; the Apollo test host in this desktop's windows-vm, started only with `scripts/apollo-host/up.sh`)

- Portrait mode with Apollo's Virtual display: the tall size is asked from the Host, also when turned mid-Stream (F11, T33).
- Apollo's Virtual display follows the lumen window when it is resized (F10).
- Clipboard sync from lumen-app both ways during a Stream (F12).
- A Stream with video encryption on (F24a).
- Text typed with a phone's Soft keyboard arrives on the Windows Host (T32; needs the iPhone rig as well as Apollo).
- Clipboard sync on the iPhone (UIPasteboard) during a Stream, both ways (F12; needs the iPhone rig as well as Apollo. Sunshine has no clipboard, so T56 could not run it).
- Touch passthrough from the iPhone: the Host gets touch packets, not mouse packets (F49; needs the iPhone rig as well as a Host that takes touch. The Test host takes none, so T56 saw it fall back to Direct touch).
- One-time PIN pairing from the iPhone: T56 checked the form with the Soft keyboard; the pairing itself needs Apollo. Against Sunshine, the form waits with no end (F46).
- Pair with Apollo's one-time PIN (T52 queued, after T46).
- A Host's own Virtual display setting (F48).
- The busy-computer restart against Apollo: the "too busy" message shows long enough to read and the Stream comes back (B21; the Test host run is T57's, see below).
- A Host command from the cheat sheet and the Edge menu: the Host's commands are listed and choosing one runs it (F59; T58, which needs the server command permission on the Client, set in Apollo's web page).
- Restart Apollo during a Stream: the picture comes back by itself (B46; T58).
- Freeze Apollo for about 25 s during a Stream: the Stream comes back (B47; T58).
- Unpair lumen on Apollo, then Connect: lumen says it no longer knows this device and offers Pair (B48; T58).
- Paste as typing arrives right on Windows (B44's Apollo part; T58).
- Pair with Apollo's one-time PIN when the Host's first saved address is dead; lumen pairs over the second (B69; T58).

## Mac (the MacBook Air, at the Mac with the screen unlocked)

- Use lumen by hand: the Host list shows, typing works, and a Stream shows the Host's picture (T27).
- Input grab: macOS asks for the Accessibility permission the first time, and then Super, Cmd+Tab and Ctrl+Esc reach the Host (F13).
- Key repeat: holding a key in a Stream repeats on the Host at the Mac's rate (T18, T36).
- Hear the Host's sound on the Mac (F9).
- Discovery on the Mac: a Host on the same LAN shows in the Host list (F14).
- Agents can run this group on the `mac` shared tool (runner.toml `[run.tools.mac]`, free check `scripts/mac-tool.sh`): the MacBook Air must answer ssh, have its lid open, be unlocked, and be left alone for 5 minutes, since the check presses keys and Cmd+Tab on it. `scripts/mac-check.sh` builds lumen on the Mac, streams from its own Test host, screenshots the Host list and the Stream, and checks that A, Super (Cmd), Cmd+Tab and Ctrl+Esc reach the Host while lumen stays the front app. Its first run waits on T75a: on 2026-12-17 the Mac's lid was closed (it was on battery and asleep), so the script has not run yet. Limit: lumen started over ssh inherits the ssh server's Accessibility permission, so the first-run Accessibility prompt of a lumen started from Finder is not seen by the check; that stays by hand.
- A 4:4:4 Stream that the GPU cannot decode: the Stats overlay names the software decoder (B33; T75a).
- With Reduce Motion on, the Host list's spinner stands still (F64a; T75a).
- Keep awake during a Stream (F67; T75a): leave a Stream untouched past the Mac's screen timeout and the screen stays on; leave the Stream and it sleeps.
- The build and host steps of `scripts/iphone-check.sh`, with the Mac answering (T97; T75a).
- Click through `lumen --lab` on the Mac: switch Phone/Desktop, pair a Fake Host, see its Stream (F79; T75a). Opening it in both layouts, and its tests, passed on GitHub's macOS (T140).

## Windows computer (a real one with a GPU; not the windows-vm, and not CI's runner, which has no GPU)

- D3D11VA hardware decode, and the GPU tests and decoded pictures through the presenter on D3D12 (F7, F8, T8).
- Key repeat: holding a key in a Stream repeats on the Host at Windows' rate (T18, T36).
- Input grab: Win, Alt+Tab and Ctrl+Esc reach the Host (F13).
- Hear the Host's sound on Windows (F9).
- Discovery on Windows: a Host on the same LAN shows in the Host list (F14).
- Match this screen asks for the monitor's rate (F62), Animation effects off stops the spinner (F64a), and a 4:4:4 Stream the GPU cannot decode names the software decoder in the Stats overlay (B33).
- Keep awake during a Stream (F67): leave a Stream untouched past the Windows screen timeout and the screen stays on; leave the Stream and it sleeps.
- Click through `lumen --lab` on a Windows computer with a GPU, as on the Mac: CI's Windows has no GPU. Opening it in both layouts, and its tests, passed on GitHub's Windows; the clicks passed under Wine (T140).
- Without a Windows computer: `scripts/windows-wine-check.sh keys` and `scripts/windows-wine-check.sh clipboard` run lumen under Wine on this desktop (T162). They passed 2026-12-27: Input grab keys reached the Host, the 75 Hz Match this screen rate was set, the software decoder was named, and text was copied from the Host through the Windows clipboard. Not a real Windows.
- `gh workflow run ci.yml -R FIZL0/lumen --ref main -f windows_check_only=true` runs `scripts/windows-check.ps1` on GitHub's real Windows (T162). The first run, 2026-12-27, failed before the script started: the step could not find the test host under Rust 1.101. Fixed in T166; still not run through (follow-up T169). The pictures are in the windows-check artifact, and from the next run on lumen.exe to try, with its DLLs, will be in the lumen-windows artifact (none made yet).
- For a person, on a real Windows computer with a GPU: the decoder's name, hardware (D3D11VA) for a 4:2:0 Stream and software for a 4:4:4 one the GPU cannot decode (Wine and CI have no D3D11VA); Win and Alt+Tab with Input grab turned on, which is off by default (lumen lets injected keys pass, so only a real keyboard shows it); and the screen staying on past the timeout (needs a real monitor).

## This desktop, at the keyboard (Linux)

- Keyboard and mouse reach the Host in a Stream, and the Cheat sheet and Stats overlay show (F10).
- Input grab on Wayland and on X11: Super, Alt+Tab and Ctrl+Esc act on the Host, not on this desktop (F13). Under Xwayland it depends on the compositor: sway does not hold them back there (T88).
- The one-time hint naming the Key combo prefix shows in the first Stream and not in the second (F41).
- The stats Key combo pressed three times: one line, the Full overlay (with received fps, IDR frames asked and audio packets lost), then nothing (F40a, F52).
- Each new Settings row in a real Stream: Sharp and Whole steps scaling, Input grab Fullscreen and Always, a Ctrl+Alt prefix (F48).
- Host key combos (F69) on the desktop: a Host key combo (Super+D) sent from the Cheat sheet with the prefix held, so the Host gets Super down, D down, D up, Super up. T100 runs this in the Wayland Stream of `scripts/desktop-check.sh` only; Xwayland, Xvfb and the person's own Hyprland are still by hand.
- T75 (2026-12-17) ran this group with `scripts/desktop-check.sh` in a headless sway of its own (nothing on the person's screen), with a virtual keyboard that uses the standard keymap (`scripts/desktop-check/vkbd.py`). Passed: the Stream shows; the first-Stream hint shows in the first Stream and not in the second (F41); the stats Key combo pressed three times gives the short line, the Full overlay (with received fps, IDR frames asked and audio lost), then nothing (F40a, F52); with Input grab on (Always), sway's own Super+T, Alt+Tab and Super+Esc shortcuts did not fire (F13, Wayland); A, Alt+Tab and Esc reached the Host. Failed: Super never reaches the Host, and Super+T arrives as a plain T (bug B32). Not covered: the mouse (wlrctl's virtual pointer never reached the window; T81), X11's grab (T81), and the person's own Hyprland rather than sway (still by hand). Also seen: the Stats overlay names the decoder ffmpeg-vaapi while a 4:4:4 Stream is decoded in software (B33).
- T81 (2026-12-17) added the mouse and X11 to `scripts/desktop-check.sh`, in the same headless sway. The mouse comes from `scripts/desktop-check/vpointer.py`: one persistent `zwlr_virtual_pointer_v1` (wlroots' wlr-virtual-pointer protocol; sway offers no `zwp_` one), made before lumen's window opens and warped to the window's middle. With Input grab on (pointer locked), the Host got relative moves summing to 40, -30 (as sent), a left button down and up, and a scroll of -240 (two notches down). Then a third Stream with no Wayland display, so lumen opens its window through sway's Xwayland (winit's X11 backend, grab by XGrabKeyboard): A, Super, T with Super held, Tab with Alt held and Esc reached the Host; sway's Super+T, Alt+Tab and Super+Esc shortcuts did not fire; lumen logged no grab failure. Full run: 28 pass lines, exit 0. Not covered: the person's own Hyprland (the check runs in sway), a real X session (only Xwayland), and the mouse under X11 (F10, F13).
- T83 (2026-12-17) added a fourth Stream on a standalone X server to `scripts/desktop-check.sh`: an Xvfb of its own (no Wayland, no window manager), fetched from Arch's xorg-server-xvfb package into a folder under `~/.cache/lumen/` named after the package file when it is not installed (no root needed). Xvfb has no DRI3, so the GPU's Vulkan driver cannot show a window there; lumen draws through Mesa's software Vulkan (lavapipe, from package vulkan-swrast, fetched the same way) on Xvfb only. Keys and the mouse go in through XTEST (`scripts/desktop-check/x11input.py`). A passive key grab on the root window stands in for a window manager's Super+T, Alt+Tab and Super+Esc shortcuts, and is checked first to fire with no Stream. Passed: lumen's window opened through X11 and showed the Stream; with Input grab on, the stand-in shortcuts did not fire; A, Super, T with Super held, Tab with Alt held and Esc reached the Host; no grab failure was logged; relative moves, a left click and a scroll reached the Host. Failed: the moves arrive doubled (80, -60 for 40, -30): bug B34 (lumen's X pointer grab makes the X server send each raw motion twice). The scroll also arrives doubled under XTEST, which only XTEST does (its wheel click is a real button with an emulated scroll motion), so only its direction is checked. Not covered: a real X session with a window manager on real hardware (F10, F13).
- T87 (2026-12-21) found that `scripts/desktop-check/vkbd.py` never told sway which modifiers were held (a
  virtual keyboard must say so itself), so sway's own Super+T, Alt+Tab and Super+Esc could not fire in the
  Wayland and Xwayland Streams of the earlier runs, and their "sway did not act" lines proved nothing. A control
  with no lumen: 0 of 3 shortcuts fired with the old vkbd.py, 3 of 3 with the fixed one. Re-run
  with the fixed one: on Wayland, Input grab does hold all three back and the Host gets the keys. Under sway's
  Xwayland it does not: sway acts on them, and the Host misses T, Tab and Esc, so the check ends with exit 1 there
  (T88). The Xvfb Stream passes.
- T88 (2026-12-21) found that Input grab under Xwayland depends on the compositor. Xwayland holds back the
  compositor's own shortcuts only when the compositor offers it the xwayland-keyboard-grab protocol
  (`zwp_xwayland_keyboard_grab_manager_v1`). sway 1.12 (wlroots 0.20.2) does not offer it, so sway acts on its
  Super+T, Alt+Tab and Super+Esc and the Host misses T, Tab and Esc, while A and Super reach it. XGrabKeyboard still returns success, so lumen
  logs no failure; since F66 it logs one line at the first grab that system keys may stay local. `scripts/desktop-check.sh` now starts Xwayland through a wrapper that keeps the list of what sway
  offers in `target/desktop-check/xwayland-globals.txt`. If the protocol is offered, the Xwayland Stream expects the
  same as the Wayland one; if not, it expects sway to act on all three and A and Super to reach the Host. The
  real X11 grab is covered by the Xvfb Stream. On a Wayland desktop lumen opens a Wayland window, where Input grab
  uses keyboard-shortcuts-inhibit, which sway supports, so Xwayland is only used when there is no Wayland display.
- T100 (2026-12-22) added a Host key combo step to `scripts/desktop-check.sh`, in the first (Wayland) Stream: the check's lumen.toml gets a `[[settings.host_combos]]` with `keys = "Super+D"`. A virtual keyboard fed step by step holds the prefix Ctrl+Alt+Shift; 1.5 s later a screenshot (target/desktop-check/sheet.png) shows the Cheat sheet, and its text, read back with tesseract, must hold a row "0 Super+D" under "Host key combos". Then 0 is pressed with the prefix held. Passed: the Host's debug log showed Super down, D down, D up, Super up, once each and in that order; no 0 key reached the Host; every key that went down came up, so nothing was left held. The prefix keys Ctrl, Alt and Shift reach the Host and are released before the combo, as for other Key combos. Three full runs had 51 pass lines each and exit 0. This covers the window's key handling (shell/stream_input.rs) that the offline tests leave out. Not covered: the Xwayland and Xvfb Streams (the combo step runs only in the Wayland Stream), and the person's own Hyprland. The script now needs tesseract (added to its `need` list).
- T164 (2026-12-27) added `scripts/hyprland-check.sh`: a private copy of the installed Hyprland 0.57.2, in a bwrap box inside a virtual-screen KWin, loads the person's own config with every shortcut replaced by a note that it fired. With no Stream, Super+T, Alt+Tab, Super+Tab and Super+Esc fire; with Input grab Always none fires, and the Host gets A, Super, T, Tab, Esc. Three full runs had 18 pass lines each and exit 0 (F13). Not covered: the running session with a real keyboard, and shortcuts with dont_inhibit.

## Ears (speakers on this desktop)

- Listen to the test tone: `cargo run -p lumen-audio --example play_tone`, and `-- 6` for 5.1 (F9).
- A Stream's sound through the speakers, and it keeps playing after the desktop was busy (C2, F10, B4, B7).
- Listen whether a 0.5 % speed change on music (Clock drift correction) can be heard (F17).

## A Host with two or more Host displays

- Switch Host displays during a Stream with the next_display Key combo, from a Foundation-Sunshine Host (F25).
  Waits on T79 (after T46, the Windows VM on the T490): Foundation-Sunshine ships for Windows only, and the Docker
  Test host cannot offer its display list. T79 gives that VM two displays and installs Foundation-Sunshine.

## A Host on the same LAN that sleeps with Wake-on-LAN on

- Wake it from the Wake button on its offline row in the Host list (F45, F50).
- The simulated check, `scripts/wake-check.sh` (T161), covers the Wake path in lumen's window: a Wake from an offline row,
  a restart during a Stream, and a Wake after a lost Stream. It gives lumen a virtual LAN whose far end is a sleeping
  computer's network card with the saved MAC. The row must turn online with nothing pressed. It does not cover a real
  network card, firmware or an operating system that sleep and wake. Only a real computer sleeping and waking is left for a person.

## A Host whose encoder offers 4:4:4

- A 4:4:4 Stream: sharp coloured text, right colours (F47). Agents run this now with `scripts/test-host/yuv444-live.sh` (T74 passed on 2026-12-17: RMSE 4:4:4 0.0148, 4:2:0 0.0714; see docs/test-host.md). T80 (2026-12-17) also checked the picture in lumen's window with `scripts/test-host/yuv444-window-live.sh` (RMSE 4:4:4 0.0147, 4:2:0 0.0842; headless sway on this desktop's AMD GPU only). Still open: the CPU use of software decoding on the T490. The T490 was offline on 2026-12-17; T48 already covers T490 runs.
- Hardware 4:4:4 HEVC decode on a GPU that has a 4:4:4 decoder (Intel Gen11 or later, or Windows D3D11). This desktop's AMD GPU and the T490's UHD 620 have none (F51, B23).

## Agents can run these now (no person needed)

- Done (T74, 2026-12-17): the 4:4:4 Stream check against the Test host, `scripts/test-host/yuv444-live.sh` (the 4:4:4 group above; its T490 part is still open).
- Done (T75, 2026-12-17): the desktop group in a headless sway, `scripts/desktop-check.sh` (see the desktop group above; Super fails, B32).
- The Mac group on the mac shared tool, `scripts/mac-check.sh` (T75a, waits for the Mac's lid to be open).
- Opening cost on the T490: copy the release test binary there and run `--ignored --nocapture opening_cost` (F24a; T48 queued, waits for the T490).
- Done (T56, 2026-12-16): the iPhone group above, with the iPhone 15 Pro rig. What it could not run is still listed there, with the reason.
- The Apollo group above, against the Apollo test host on this desktop (`--needs apollo`, `scripts/apollo-host/up.sh`; T58).
- Done (T57, 2026-12-15): the busy-computer restart (F54a) in the app window against the Test host passes; the message shows only about 0.3 s (B21).
- The keep-awake check on Linux, `scripts/keep-awake-check.sh` (F67): headless sway and Xvfb; the screen stays on during a Stream and idles with no lumen.
- Done (T111, 2026-12-22): F70's README package lists for Debian/Ubuntu and Fedora, built in containers on this desktop (Debian 13, Ubuntu 26.04.1, Fedora 45) with only the listed packages plus rustup: `cargo build --release -p lumen-app` and `scripts/install-linux.sh` passed in each, and no package was missing. Logs and the scripts to run it again are in journal/2026-12-22-T111-linux-package-lists.
- Done (T113, 2026-12-22): the README's Fedora alternative, `ffmpeg-devel` from RPM Fusion free, built in a fresh Fedora 45 container: `cargo build --release -p lumen-app` and `scripts/install-linux.sh` passed, and the binary links RPM Fusion's ffmpeg 9.0.3. Over an existing ffmpeg-free-devel a plain install conflicts, so the README now gives `dnf swap ffmpeg-free-devel ffmpeg-devel --allowerasing`, which was built after too. Log and scripts in journal/2026-12-22-T113-fedora-rpmfusion.
- Done (T117, 2026-12-24): Paste as typing on a Linux Host with a real uinput keyboard, `scripts/nested-host/check.sh` on this desktop (B44's Linux part; it replaces T103, whose T490 is gone). It runs a headless sway of its own and a second Sunshine of its own on base port 61989, which types through the kernel's uinput into a foot terminal there; the text typed was identical to the text copied, in three runs.
- Failed (T118, 2026-12-24): Paste as typing from lumen's window, by its Key combo, into the nested Host, `scripts/nested-host/window-check.sh` (the window path of T117's check, with the same text). 8 of 13 runs lost a run of characters (16 to 22 in most, 108 bytes once). Sunshine logged all 462 key packets in each of the 11 runs where they were counted (debug log, runs 4 to 14), passed and failed alike; the kernel's evdev buffer for the uinput keyboard overflowed before the Host's sway read it (in the 6 runs that watched for it, the 3 failed ones had SYN_DROPPED and the 3 passed ones none). This is bug B79, with the fix idea of pacing Paste as typing's key packets; the journal is journal/2026-12-24-T118-nested-host-window-paste.
- Done (T161, 2026-12-26): `scripts/wake-check.sh`, the Wake check with a simulated sleeping computer (see the Wake-on-LAN group above). It needs no person. All three cases pass with T161's fix; on main before it, the Wake case failed (the row stayed Offline until Look again).

## On the runner's list

The runner's Try these by hand list is what the T155 paragraph at the end of this section names. The numbered list below is the older one, from T55 and T60, kept for its history. Each of its items stands for a whole
group above (named after it), so whoever has the device works through that group. Phones and the Apollo Host are
left off where an agent can run the check once its tool is back.

1. Android phone: install the APK, connect to a Host, and see the picture within seconds; a finger moves the pointer, the Soft keyboard types and deletes, and sound plays (Android phone group: install, decode, Trackpad, delete, sound).
2. Android phone: during a Stream press Home and come back, and open lumen 20 times with Force stop in between; it opens and the Stream goes on (Android phone group: Home, Don't keep activities, Force stop, decoder recovery).
3. Android phone: the rest of the Android phone group: keyboard button and cutout, back key with Ctrl latched, quick taps, Edge menu, Settings, Touch modes, clipboard, turning, discovery, the new Host list and sheets, Back leaving Settings and closing sheets.
4. MacBook Air, unlocked: use lumen; the Host list shows, typing works, a Stream shows, and after the Accessibility prompt Super and Cmd+Tab reach the Host (Mac group). Agents can run most of it on the mac tool once the Mac is free (T75a); only the Accessibility prompt itself stays by hand.
5. A real Windows computer with a GPU: a Stream decodes in hardware, and Win, Alt+Tab and held keys reach the Host (Windows computer group). No Windows computer with a GPU is reachable from here (T75).
6. This desktop at the keyboard: in a Stream, input grab keeps Super and Alt+Tab on this desktop's own Hyprland. The rest of the group, the mouse and X11 (Xwayland and a standalone Xvfb) included, runs headless now (`scripts/desktop-check.sh`, T75, T81, T83), and Hyprland runs with `scripts/hyprland-check.sh` (T164), so nothing is left by hand for it but the running session with a real keyboard, which no script types into.
7. This desktop's speakers: a Stream's sound plays and keeps playing after the desktop was busy; the test tone; is a 0.5 % speed change on music heard? (Ears group).
8. Wake a sleeping Host on the same LAN with the Wake button in the Host list (Wake-on-LAN group).
9. A Host with two or more displays: switch displays with the next display Key combo (two Host displays group).
10. ~~A Host that offers 4:4:4: the Stream shows sharp coloured text in the right colours (4:4:4 group).~~ T74 runs it with the Test host (`scripts/test-host/yuv444-live.sh`), so it is no longer on this list.

T60 (2026-12-15) cut the list back to these ten: F22's Tailscale check went into the iPhone and Android phone
groups (T56 runs the iPhone one with the rig), and B21's Apollo check went into the Apollo group (T58 runs it).

T61 (2026-12-15) cut it to ten again: F55's iPhone check went into the iPhone group (T56 runs it with the rig) and its Android check into the Android phone group (item 3 above).

T65 (2026-12-16) cut it from 11 to 8: B25's iPhone check went into the iPhone group (T56 runs it with the rig),
B21's came back although the Apollo group already holds it (now "long enough to read"), and B23's hardware 4:4:4
decode check was already in the 4:4:4 group (F51). The runner's list also keeps the three Android phone checks
as one item (T62), so it holds items 1 to 3 as one and 4 to 10 as they are.

T68 (2026-12-16) cut it from 13 to 9. Items 1 to 3 (one item) and 4 to 10 stay, and one more joins them:
F56's pinch to zoom on a real phone (iPhone or Android), which needs a person to judge the feel; the rig can make a two-finger pinch since T156.
These went into the iPhone group: R31's and F57's home indicator checks (the same check, merged; F57 is not
built yet), and T67's Wi-Fi to mobile data check (T67 is still open). R28's "whether the sideways viewer is
fixed on the phone" was dropped: it is too vague to run, and R31 settled the sideways question (the picture
stays edge to edge and F57 hides the indicator), so the home indicator line covers it.

T74 (2026-12-17) takes 4:4:4 off this list: agents run it now with the Test host (`scripts/test-host/yuv444-live.sh`),
so item 10 is struck out. Android phone items 1 to 3 now wait on the `android` shared tool: a person plugs in a phone
once (docs/mobile.md, "The Android phone as a shared tool"), and agents run them after that (T74a). Item 9 (two
displays) waits on T79, because Foundation-Sunshine ships for Windows only.

T91 (2026-12-21) cut the runner's list from 24 entries (28 checks) to nine, under its limit of ten. The nine that stay: B7 speakers; F50 Wake a sleeping computer (now also: the row turns online without Look again, and the same after a restart during a Stream, from B45); F56 touch feel on the iPhone (now also F64d's slides and F64b's flick); B26 Wi-Fi to mobile data; T56's iPhone sound and home indicator swipe; F62 on Windows (rate, F64a's Animation effects off, and B33's decoder name); B39 iPad; and B44 Paste as typing on the person's own Linux computer (R55 was the same check). The iPhone 15 Pro ran F64a, F64b, F64c, F64e, B38b and F62's iPhone part that day (see **Already covered**). The Apollo checks went to T58, the Mac ones to T75a, the Android ones to T74a, B37 and F64c's PIN skeleton to T78, and B40's Xcode build to T69, which passed it on to T75a because the Mac was off. Dropped: B38a (it only measured; T94 reads the numbers on the phone), and R55 (a duplicate of B44).

T98 (2026-12-21) cut the runner's list from 17 checks in 14 entries, plus B72's, which landed during the task, down to 10 checks in 9 entries, under its limit of ten. Merged: B41's 120 Hz iPad Stream into B39's iPad line, and F67's Windows keep-awake check into F62's Windows line. Moved to T74a (Android phone): B42a (the Edge menu with the Soft keyboard up) and F67's Android keep-awake. Moved to T75a (Mac): F67's Mac keep-awake, and T97's build and host steps of `scripts/iphone-check.sh` with the Mac answering (its build step was already on T75a, so that is half a duplicate). Moved to T58 (Apollo on the T490): B69 (pairing with Apollo's one-time PIN when the Host's first saved address is dead). Kept unchanged: B7 speakers, F50, F56, B26, T56's two checks (iPhone sound and home indicator swipe), and B44. B68 (phone upright, Resolution at Follow window, Sunshine Host) passed on the iPhone and left the list. B72 landed during the task and joined it as a check only the person can do: on their own iPhone over Tailscale, where the Stream froze, the picture keeps changing, or a line says the connection is too slow and it moves again within seconds.

T102 (2026-12-21) cut the runner's list from 15 checks in 14 entries (T94, B76, B71, B77 and B70 had landed since T98) to 9 checks in 8 entries, under its limit of ten. Kept unchanged: B7 speakers, F50 Wake a sleeping computer, F56 touch feel, B26 Wi-Fi to mobile data, F62 on Windows, B39 iPad, and T56's home indicator line. Merged: B71's check (hear the Host's sound on the iPhone after 2 min on the Home screen and back) into T56's iPhone sound line (not a duplicate: both are still to do, in one sitting). Dropped as stale: T94's reading of the Stats while a Stream feels laggy. It only measures, like B38a, which T91 dropped; the lag B38a was about is fixed (B38b), and T94 read a healthy Stream's numbers. Moved off: B44 to T103 (Paste as typing on a Linux Host with a real uinput keyboard, on the T490's own Sunshine), and B76 and B77 to T104 (a real failed VideoToolbox decode, on the iPhone 15 Pro), because a person cannot cause such a failure either. B70's Android check (lumen follows light and dark at once) went to T74a. Nothing ran on a device in this task: the iPhone 15 Pro is held by other tasks, the T490 did not answer ssh, the Mac has been offline for a day, and no Android phone is attached.

T109 (2026-12-22) cut the runner's list from 22 checks in 21 entries down to 6 checks in 6 entries, under its limit of ten. Merged: B78's lumen.exe window and icon into F62's Windows line; the feel checks on the person's own iPhone (T56's home indicator swipe, B73's smooth Settings screen scroll at the Top refresh rate, F75's More keys panel slide, F72's Picture zoom following the pointer) into one line; and the person's own iPhone over Tailscale (T69's and T78's iPhone check over Tailscale, B73's Stream at the Top refresh rate over Tailscale, T106's move from Wi-Fi to mobile data) into one line, since the rig's iPhone is not on the tailnet and has no mobile service. Moved to T74a (Android phone): F65b's icon, F74's docked Keyboard toolbar, B74's lock and unlock, T108's reopen check with a lock screen. Moved to T75a (Mac): F65c's icon in Finder and the Dock. Moved to new check tasks: F73's End confirm popup and F76's Edge menu Option icons on the iPhone 15 Pro rig (T110), and F70's Debian/Ubuntu and Fedora builds in containers on this desktop (T111). Dropped: T70's 10-bit AV1 Stream, since lumen asks for 8-bit only, so there is nothing to try (noted in the iPhone group). Kept unchanged: B7 speakers, F50 wake, B39 iPad. The two older rolled-up groups (T74's and T75's) are left as they were.

T114 (2026-12-22) cut the runner's list from 11 checks in 11 entries down to 6 checks in 6 entries, under its limit of ten. Merged: T107's check (on the person's own iPhone over Tailscale, on the network where a Stream once froze, the picture keeps changing or the too-slow line shows and it moves again within seconds; from B72) into T106's own-iPhone-over-Tailscale line. Moved to new check task T115 (iPhone 15 Pro rig): T110's sideways End confirm popup and Edge menu against the renderer's sideways pictures, and F77's App row on a phone. Moved to T59 (Apollo test host) by plan note: F77's App row against an Apollo Host. Moved to T75a (Mac) by plan note: T104's VideoToolbox with damaged frames on the Mac. Dropped as a duplicate: R59's Edge menu icons and phone keyboard on touch (T110 passed the Edge menu icons on the iPhone, typing is in the iPhone rig check, and the Android phone's Edge menu and Soft keyboard are in T74a and T74's rolled-up group). Kept unchanged: B7 speakers, F50 wake, F62 Windows, B39 iPad, T56 feel on own iPhone. The two rolled-up groups (T74's, T75's) are left as they were; the runner does not count them.

T134 (2026-12-25) cut the runner's list from 10 checks to 6 and ran the checks agents can run. T129's LAN Stream from rycs passed, and B84's Ending box on the iPhone passed with the Test host paused. B7's Stream sound and test tone passed by machine; T135 fixes audio-check's timing after one failed run. Merged B83 into T56's own-iPhone line and B82's Windows copy into F62's Windows line. Queued B82 on X11 (T137) and macOS (T136). Filed B87 (the iPhone black screen after going to the background) and T138 (B39's keyboards in the iPad Simulator). Left B7 by ear, F50, F62, B39, T56 and T106, each with its reason. Journal: journal/2026-12-25-T134-by-hand-list.

T155 (2026-12-26) cut the runner's list from 12 checks to 7. Passed and dropped: F79's File task in the UI lab, run for real into a throwaway agent-runner demo project (B2 was filed there); B98's pointer in view on a Host with another screen shape, in the iPhone 18 Pro Simulator (also F81a1's turn check); B87a, stale. Merged F81b and F81a1 into T56's own-iPhone line, B94 and B97 into F82, and B90 into one Windows computer line. Brought back Hyprland's Super and Alt+Tab (T75), the Windows computer line and the real iPad floating keyboard line: agent-runner moves a check into a setup task when it names a missing "... host", so write "computer", not "the Host" or "a Host", in a by-hand check. Left for a person: B7, F50, T56, T106, B90, F82 and T75, each with its reason. Filed B99 (the iPhone check script counts only relative mouse packets) and T157 (the iPhone 15 Pro runs). Journal: journal/2026-12-26-T155-by-hand-list.

T164 (2026-12-27) ran the Hyprland check that T75 skipped, with `scripts/hyprland-check.sh` (see the desktop group above). With Input grab on, Super and Alt+Tab reached the Host and Hyprland did not act on them; with no Stream, its shortcuts fired. T75's Hyprland check has passed and leaves the by-hand list. Journal: journal/2026-12-27-T164-hyprland-grab-check.

## Already covered

These checks were run by a later task, or no longer apply. Nobody needs to do them.

- Apollo section of docs/test-host.md (T2): D1 wrote it; D4 had put the windows-vm off limits; T116 lifted that for the Apollo test host only (`scripts/apollo-host/up.sh`).
- Commands in that section against a live VM (D1): T17, T24 and T26 ran them.
- GPU tests on macOS (F8): T11 passed on the MacBook Air's Metal adapter.
- Build lumen-decode with FFmpeg on macOS (F7): CI's macOS job, T13.
- Decoded pictures through the presenter on Metal (T8): CI's macOS job ran decoded_frames.rs, T13.
- GPU tests on iOS and Android adapters (T7, and F8's mobile part): the colour tests passed on Linux and Metal; the phones' pictures are checked in a Stream (T4a, and the Android group above).
- Live-host packet capture (R1): T22, T23 and T26 ran Live checks against real Hosts.
- Sound from a real Host (F9): T28 decoded a tone from the Test host; T35 plays the Stream's sound in the Live check.
- A real Stream through PipeWire with the adaptive Jitter buffer (F17): T35's Live check plays it.
- A real Stream decoded (F4): T26 (Apollo), T28 and T4a.
- Apollo behaviour at the person's version (T16): T17 to T26 ran against the Apollo 0.4.6 release.
- Pair with a real Apollo Host (T15): T17, and T21 from main.
- pair_live against Apollo after the fix (B2): T21.
- Apollo-only serverinfo fields (F2): T21 read a real Apollo's serverinfo; T26 launched a Stream from it.
- iOS build reaching a Host over HTTPS (F21): T4a paired the iPhone over HTTPS.
- stream_live against Apollo (T22): T26 ran the same setup with video and audio on Apollo.
- Clipboard against a real Apollo Host (T24): T24 and T26 ran it on Apollo 0.4.6.
- Sound from the Apollo test host (D9's skipped check): T119 (audio_tone_live passed, 1500 Hz negative control failed as it must; B80 filed).
- B80's app check (T128, 2026-12-25): with a 1000 Hz tone playing in the VM, five `scripts/app-user.sh start apollo` runs in a row, each a Connect, a 12 s Stream and End Stream (Ctrl+Alt+Shift+Q), each logged decoded video frames and received audio packets in target/app-user/lumen.log: 130, 132, 131, 130 and 131 frames; 3542, 3542, 3542, 3558 and 3534 audio packets; the first audio packet 0.30 to 0.32 s after the Stream started. The log lines are new in T128: "first audio packet from the Host" and "Stream ended frames_decoded=N audio_packets=M".
- Sound inside the app's Streams (T128's skipped check, T133, 2026-12-25): five `APP_USER_SOUND=1 scripts/app-user.sh start apollo` runs in a row, each a 12 s Stream of the Apollo test host's 1000 Hz tone, recorded from lumen's own sink into target/app-user/sound.wav and checked with `scripts/tone-check.py sound.wav 1000`. The tone held in all five (93 to 111 tone windows of 100 ms each); the loudest frequency stayed between 993 and 1004 Hz; the weakest share of energy at the tone was 0.915; a 1500 Hz control failed. Nobody listened. Details in journal/2026-12-25-T133-app-sound-tone/README.md.
- B82's copy check on X11 (T137, 2026-12-25) passed, both after Ctrl+C and on focus loss alone after a menu copy, on sway's Xwayland. Journal: journal/2026-12-25-T137-host-copy-on-x11/README.md.
- Run the documented mobile build commands (R3): F31 and F32 built both apps.
- VideoToolbox decoding on an iPhone (F30), and Annex B output accepted by VideoToolbox (F28): T4a streamed 10 s on the iPhone, which decodes with VideoToolbox.
- iOS build and run on the iPhone (F32): T4a.
- Safe area in the iOS Simulator (F35, and its retry over ssh mba): T34 passed.
- Moving the Host's pointer by touch on an iPhone (F38): T4a (24 pointer moves, 2 button events).
- Stream from the iPhone over Tailscale (T4): T4a passed.
- Newly paired Host online without Refresh (B9): scripts/iphone-check.sh taps Connect without Refresh, and passed in T4a.
- Quick tap on Connect on the iPhone (B10): T4a's Connect started the Stream at once.
- Soft keyboard on a real iPhone (T32), and on iOS through egui and winit (K1): T4a typed through the Keyboard toolbar.
- Soft keyboard show and typing on an iPhone (F37): T4a.
- Several Streams on the Android emulator with no repeated flush lines (B16), and lumen_app decode debug lines with the log level raised (F39): T49 ran 5 Streams; the picture showed about 7 s after Connect each time. T53 then killed the emulator's codec service during a Stream, and the decoder-failure line came up (lumen did not recover: follow-up bug B20).
- Phone layout by picture (T66): `cargo test -p lumen-app --test phone_layout` draws the Stream view (a 1920x1080 Stream from a Host that cannot make a tall display, Portrait at Follow device, in the iPhone 15 Pro's 1179x2556 screen upright and 2556x1179 sideways), the Host list and the Edge menu offscreen with wgpu, writes PNGs (target/tmp/phone-layout), and checks the pixels: the desktop upright with its bright corner top left, the black bars where Scaling mode puts them, the picture clear of the status bar and Dynamic Island, and the Host list and Edge menu inside the Safe area. It fails if the picture is turned a quarter, as B25's was. The upright B25 check on the real iPhone above stays: this checks lumen's drawing, not the phone.

T56 (2026-12-16) ran these on the iPhone 15 Pro rig against the Test host. It read the Host's input from Sunshine's debug log, and the screen from screenshots. The journal (journal/2026-12-15-T56-iphone-checks) has the details.

- Extra-keys row in a Stream (F33): the Host got Esc, Tab, Ctrl+c, Alt+x, Super+e and the four arrows, each with the right modifiers, and the typed text as key presses.
- Keyboard toolbar after the Soft keyboard is hidden (B8): with Ctrl latched, hiding the keyboard and one tap on the docked toolbar's keyboard button bring it back with Ctrl not latched. An iPhone has no swipe-down hide: a swipe on the keyboard is swipe-typing. Going Home and back, iOS shows the keyboard again by itself, with Ctrl still latched.
- Turning the phone (T40, F11): the Host list fits in landscape, and during a Stream the picture follows the turn, upright and fitted.
- Discovery on the iPhone (F14): a fresh install listed two Hosts on the same LAN, marked Local network.
- Phone keyboard (F42, F74): with the Soft keyboard hidden, the Keyboard toolbar stays docked at the bottom; a three-finger tap opens the Soft keyboard; the ⋯ panel opens with the keyboard hidden too and sits above the toolbar.
- Edge menu (F43): a swipe in from the left edge opens it, a row (Stats) runs its action and closes it, and a tap beside it closes it. iOS has no system back swipe to compete with it.
- Settings (F44): open from the Host list and scroll through every group. The Portrait part failed: bug B30 above (fixed, and passed on the phone in T78).
- One-time PIN form with the Soft keyboard (F46): both fields take typing, the passphrase is masked, and the sheet moves above the keyboard. The pairing itself is in the Apollo group.
- Touch modes (F49, F53): Trackpad (tap, still long press, two-finger scroll, two-finger tap) and Direct touch (tap, long press for the right button, drag with the button held, two-finger scroll) sent the right packets. Touch passthrough fell back to Direct touch on a Host that takes no touch. Passthrough's own packets are in the Apollo group, and a long press then a drag is R32.
- Follow device held upright (B25): from Sunshine, the wide desktop is upright and fitted, with black bars above and below.

B4 and B7 were the same check; it is one line under Ears. F37's Android check said "no APK until F31 lands"; F31
has landed, so it is the Keyboard toolbar line under Android phone.

T91 (2026-12-21) ran these on the iPhone 15 Pro, with the rig's WebDriverAgent working again. The journal (journal/2026-12-21-T91-triage-by-hand-list) has the pictures.

- The dark look (F64a, F64b, F64c, F64e): the Host list while it searches and after, Settings, the Frame rate list, Add a computer, the pairing sheet, the connecting box, the Keyboard toolbar and the Edge menu are laid out right and clear of the Dynamic Island.
- The Keyboard toolbar's key row: a drag that starts on a key sent no key packets to the Host; a tap on Esc sent 2 (F64e, B39).
- B39's key row with a floating Soft keyboard and with a hardware keyboard on an iPad (T138, 2026-12-25): passed in the iPad Pro 13 Simulator, iPadOS 27.2, not on a real iPad. Journal: journal/2026-12-25-T138-ipad-keyboards-simulator/README.md.
- B39's Keyboard toolbar row passed again on 2026-12-26 (T148), with B88's change in KeyboardBridge.swift: the keyboard half in the iPad Pro 13 Simulator, iPadOS 27.2 (sideways, at the bottom of lumen's window, which iPadOS had made smaller than the screen). Journal: journal/2026-12-26-T148-ipad-key-row-simulator/README.md.
- Picture slide (F81a, F81a1, 2026-12-26) passed in the iPhone 18 Pro Simulator, iOS 27.2, upright and sideways, at the fit and at 2x, after a fix for a turned phone. A real iPhone is not checked. Journal: journal/2026-12-26-F81a1-picture-slide-simulator/README.md.
- Pointer in view on a Host with another screen shape (B98, 2026-12-26, T155): passed in the iPhone 18 Pro Simulator, iOS 27.2, with a 1920x1080 Test host, upright at 2x with the Soft keyboard up, and sideways, where the Host's pointer stopped at the desktop's edge and was not in the black bar. Not on a real iPhone. Journal: journal/2026-12-26-T155-by-hand-list.
- Frame rate at Match this screen: the log says screen_millihertz=120000 (fps=120), and the stats show 120 fps (F62, iPhone part).
- Reduce Motion: with it on, three screenshots of the searching Host list are pixel-identical where the skeleton rows and the spinner are; with it off they differ (F64a).
- A three-finger swipe up shows Stats in the first screenshot after it (B38b; Stream frames also redraw, so this does not prove the gesture's own redraw request).

T69 (2026-12-21) ran the whole `IPHONE_ME=T69 scripts/iphone-check.sh all` on the iPhone 15 Pro over the LAN, and it passed on the first run: build (on Linux, since the Mac did not answer), sign, host and phone steps. The phone step covered the new phone UI (F55): the grouped Host list, Add by address, pairing with the PIN from the digit boxes, a 10 s Stream of a changing desktop, pointer moves and typed text reaching the Host, and the Keyboard toolbar above the Soft keyboard. Not covered: the run over Tailscale.

F68 (2026-12-21) ran this on the iPhone 15 Pro against the Test host:

- Keyboard toolbar's Shift and the More keys panel's Home to PrintScreen (F68): the Host's debug log showed Ctrl+Shift+Esc as one chord (key codes A2, A0, 1B, modifiers 03 on Esc), then Home, End, PgUp, PgDn, Insert, Delete, PrintScreen, Shift+Right, and Ctrl+Shift+T typed on the Soft keyboard. Each key went down and up. The journal (journal/2026-12-21-F68-phone-more-keys) has the pictures.

F69a (2026-12-21) ran this on the iPhone 15 Pro: a Host key combo (Super+D) added on Settings > Input, sent from the More keys panel and the Edge menu in a Stream. The Host's log showed Super and D going down and up, and the Test host's windows hid, then came back. The combo was still there after lumen was restarted. The journal (journal/2026-12-21-F69a-host-key-combos-iphone) has the pictures.

T98 (2026-12-21) ran B68 on the iPhone 15 Pro against the Test host (Sunshine, 1920x1080 desktop) over the LAN, with Resolution at Follow window, and it passed. Upright, lumen asked for 2556x1438 and the desktop filled the full 1179 px width. Turned sideways, lumen set up a new Stream at 2556x1178, 0.15 s after the setup. Turned back, it asked for 2556x1438 again, and that Stream started 0.25 s after the setup. Screenshots came about every 0.35 s, and the picture never went away. After the turn back, the first two still showed the old Stream with a side bar of about 107 px on each side. The third, about 1.4 s after the turn was asked for, filled the width. The turns went through WebDriverAgent's orientation endpoint, not a hand. The picture is journal/2026-12-21-T98-triage-by-hand-list/iphone-turn.jpg.

T94 (2026-12-21) read the Stats overlay's last line, at Full, on the iPhone 15 Pro (B38a): decode is the largest stage, at about 6.8 ms, at 60 fps; the two readings said 0 and 2 frames replaced, and the whole minute had 47. The Stream was not laggy, so this is a healthy Stream's numbers, not the lag report. The wait from present to the screen, about 32 ms, is not on that line. The journal is journal/2026-12-21-T94-iphone-stage-times.

B71 (2026-12-21) ran this on the iPhone 15 Pro against the Test host over the LAN: switching to Home and back during a Stream. After the fix, a 10 s trip started the Stream 0.74 s after lumen was in the front, with no notice. A 2 min trip, with the Soft keyboard up, Ctrl latched and a 440 Hz tone playing on the Host, started it 0.73 s after, and Ctrl was no longer latched. A 1 s trip went on without a restart, and five trips of about 4 s in 35 s came back every time. Nobody listened to the sound. The before and after pictures and the notes are journal/2026-12-21-B71-stream-after-app-switch/README.md.

B70 (2026-12-21) ran this on the iPhone 15 Pro: lumen's light and dark follow the phone's mode, both when the mode changes while lumen runs and after a relaunch. Before the fix, the phone's light mode left lumen dark; after it, lumen was light in light mode and dark in dark mode, including when the phone changed while lumen was in the back. The Android 14 emulator passed the same switch and relaunch. The before and after pictures and the notes are journal/2026-12-21-B70-light-mode/README.md.

T106 (2026-12-22) passed the Wi-Fi off and on part of this on the iPhone 15 Pro over Tailscale, with the Test host bound to the desktop's Tailscale address. With Wi-Fi off during a Stream, the reconnecting notice showed in every screenshot of the outage, about 4 s after the Host went silent. Wi-Fi back on, the picture came back with the Stream never ended and the Host not picked again. The Stream resumed (/resume) 0.05 s after Wi-Fi came back in one run and 3.1 s after in the other, and played (PLAY 200) 0.16 s and 3.25 s after. The real move from Wi-Fi to mobile data is still on line 32. The pictures and the notes are journal/2026-12-22-T106-wifi-link-change-iphone/README.md.

T117 (2026-12-24) ran B44's Linux check on this desktop, without the T490. `scripts/nested-host/check.sh` starts a headless sway (never the person's live session) and a second Sunshine (the sunshine 2026.914.233613 package installed on this desktop, its own HOME, base port 61989, capture wlr, software encoder, no PulseAudio or session D-Bus), pairs lumen's `soft_keyboard_live` example with it, opens a first Stream with `stream_live` that sends no input (Sunshine makes its libvirtualhid uinput devices at the first Stream), then pastes through `clipboard::paste_as_typing` (LUMEN_LIVE_PASTE=1) into `cat > out.txt` in foot. The text had capitals, every ASCII symbol, a tab, trailing spaces and five lines (179 bytes, 456 packets); out.txt was byte for byte identical (cmp) in all three runs. Because uinput devices are seen by every compositor on the machine, the nested sway loads `scripts/nested-host/grab-only.c` (LD_PRELOAD), which grabs only the new Sunshine's devices (EVIOCGRAB) and refuses every input device that was there before. The person's desktop got no key press as a result of that grab (EVIOCGRAB gives the events to the grabbing reader alone); it was not seen by watching the person's session. The nested sway read none of the person's devices. Not covered: the lumen window's own Key combo path (the same `paste_as_typing`; B44 checked the window on the Test host), and non-US Host layouts.

T118 (2026-12-24) ran that window path on this desktop with `scripts/nested-host/window-check.sh`. A second headless sway of its own runs the Client side: lumen pairs a fresh identity with the nested Sunshine, opens a Stream, and pastes from its window with Ctrl+Alt+Shift+V, typed by a virtual keyboard on a Wayland protocol. The Host's `cat > out.txt` is then compared with the text copied (the T117 text, 179 bytes). It failed: 8 of 13 runs lost a run of characters, and the same text passed in 5. Sunshine logged all 462 key packets in each of the 11 runs where they were counted; in the 6 runs that watched for it, the 3 failed ones had SYN_DROPPED on the uinput keyboard and the 3 passed ones none, so the kernel dropped events before the Host's sway read them. This is bug B79, and the journal is journal/2026-12-24-T118-nested-host-window-paste. T117's "Not covered" item above, the lumen window's own Key combo path, is now covered, and it fails.
