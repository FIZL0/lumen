# By-hand checks

The checks that tasks could not run themselves, sorted by what each one needs. Triaged in T44 on 2026-12-14 from
the runner's by-hand list (77 checks from 61 tasks), against main at a89db93.

Each check is on one line, with the ids of the tasks that skipped it. Merged duplicates name every id. A check
that asked for several systems at once (for example "discovery on Windows, macOS, iOS and Android") is split into
one line per group, so each group holds everything one device needs; each of those lines is a different check. Checks that
later tasks already covered are listed at the end under **Already covered**, with the task that covered them, so
every one of the 77 is accounted for.

Three queued tasks will let agents run whole groups without a person:

- T45 registers the iPhone 15 Pro rig, so agents can run the **iPhone** checks with `scripts/iphone-check.sh`.
- T46 sets up an Apollo Host on the T490, so agents can run the **Apollo** checks.
- T47 records lumen's sound and checks it with a script, so the **Ears** checks need no listener.

## iPhone (the iPhone 15 Pro rig, docs/iphone.md)

- Extra-keys row in a Stream: tap Esc, Tab, Ctrl+key, Alt+key, Super and the arrows, and see the Host get each key and chord (F33).
- Keyboard toolbar after the system hides the Soft keyboard: show it, latch Ctrl, swipe the keyboard down; one tap brings it back with Ctrl not latched (B8).
- Turning the phone: the Host list in landscape, and turning the phone during a Stream follows the device in Portrait mode (T40, F11).
- Hear the Host's sound on the iPhone for 30 s of a Stream (B12).
- An AV1 Stream decoded through VideoToolbox on the iPhone 15 Pro (A17 Pro): picture and colours right (F36).
- Clipboard sync on the iPhone (UIPasteboard) with a Host that allows it (F12).
- Discovery on the iPhone: a Host on the same LAN shows in the Host list (F14).
- Type "lumen typed" with the Soft keyboard into a terminal on a Linux Host with working input, and see the words, not hex. T4a showed the Host gets the right key presses, but the Test host has no screen input to show them on (B11).

## Android phone (none is attached to this machine yet)

- Install the APK and use it; press Home and come back during a Stream, and the Stream goes on (F31, T31).
- Hardware decode on the phone: H.264, HEVC, AV1 and 10-bit pictures look right, and a new Stream shows its picture within seconds (F29, F28, R20).
- Trackpad mode: a finger moves the Host's pointer, taps click, two fingers scroll (F27, F38).
- Keyboard toolbar and Soft keyboard in a Stream: show, hide, type, and tap the Extra-keys row (F37, F33, K1).
- The keyboard button sits top right under the status bar; in landscape with a camera cutout nothing sits under the cutout (B14).
- Press back to hide the Soft keyboard while Ctrl is latched; one tap brings it back with Ctrl not latched (B8).
- Delete on the Soft keyboard (Gboard) removes characters in Address and on the Host during a Stream (B13).
- Quick taps on Pair and Cancel change the screen at once (B10).
- With Developer options > Don't keep activities on: open lumen, press Home, open it again; the Host list shows (B15).
- Open lumen 20 times with Force stop in between; it opens every time (B17).
- Clipboard sync on the phone with a Host that allows it (F12).
- Turning the phone during a Stream follows the device in Portrait mode (F11).
- Discovery on the phone: a Host on the same LAN shows in the Host list (F14).
- Hear the Host's sound on the phone (F9).

## Apollo (a Windows Host running Apollo; never the windows-vm on this desktop)

- Portrait mode with Apollo's Virtual display: the tall size is asked from the Host, also when turned mid-Stream (F11, T33).
- Apollo's Virtual display follows the lumen window when it is resized (F10).
- Clipboard sync from lumen-app both ways during a Stream (F12).
- A Stream with video encryption on (F24a).
- Text typed with a phone's Soft keyboard arrives on the Windows Host (T32).

## Mac (the MacBook Air, at the Mac with the screen unlocked)

- Use lumen by hand: the Host list shows, typing works, and a Stream shows the Host's picture (T27).
- Input grab: macOS asks for the Accessibility permission the first time, and then Super, Cmd+Tab and Ctrl+Esc reach the Host (F13).
- Key repeat: holding a key in a Stream repeats on the Host at the Mac's rate (T18, T36).
- Hear the Host's sound on the Mac (F9).
- Discovery on the Mac: a Host on the same LAN shows in the Host list (F14).

## Windows computer (a real one with a GPU; not the windows-vm, and not CI's runner, which has no GPU)

- D3D11VA hardware decode, and the GPU tests and decoded pictures through the presenter on D3D12 (F7, F8, T8).
- Key repeat: holding a key in a Stream repeats on the Host at Windows' rate (T18, T36).
- Input grab: Win, Alt+Tab and Ctrl+Esc reach the Host (F13).
- Hear the Host's sound on Windows (F9).
- Discovery on Windows: a Host on the same LAN shows in the Host list (F14).

## This desktop, at the keyboard (Linux)

- Keyboard and mouse reach the Host in a Stream, and the Cheat sheet and Stats overlay show (F10).
- Input grab on Wayland and on X11: Super, Alt+Tab and Ctrl+Esc act on the Host, not on this desktop (F13).

## Ears (speakers on this desktop)

- Listen to the test tone: `cargo run -p lumen-audio --example play_tone`, and `-- 6` for 5.1 (F9).
- A Stream's sound through the speakers, and it keeps playing after the desktop was busy (C2, F10, B4, B7).
- Listen whether a 0.5 % speed change on music (Clock drift correction) can be heard (F17).

## A Host with two or more Host displays

- Switch Host displays during a Stream with the next_display Key combo, from a Foundation-Sunshine Host (F25).

## Agents can run these now (no person needed)

- Opening cost on the T490: copy the release test binary there and run `--ignored --nocapture opening_cost` (F24a).

## Already covered

These checks were run by a later task, or no longer apply. Nobody needs to do them.

- Apollo section of docs/test-host.md (T2): D1 wrote it; the windows-vm is now off limits (D4).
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
- Run the documented mobile build commands (R3): F31 and F32 built both apps.
- VideoToolbox decoding on an iPhone (F30), and Annex B output accepted by VideoToolbox (F28): T4a streamed 10 s on the iPhone, which decodes with VideoToolbox.
- iOS build and run on the iPhone (F32): T4a.
- Safe area in the iOS Simulator (F35): T34 passed.
- Moving the Host's pointer by touch on an iPhone (F38): T4a (24 pointer moves, 2 button events).
- Stream from the iPhone over Tailscale (T4): T4a passed.
- Newly paired Host online without Refresh (B9): scripts/iphone-check.sh taps Connect without Refresh, and passed in T4a.
- Quick tap on Connect on the iPhone (B10): T4a's Connect started the Stream at once.
- Soft keyboard on a real iPhone (T32), and on iOS through egui and winit (K1): T4a typed through the Keyboard toolbar.
- Soft keyboard show and typing on an iPhone (F37): T4a.
- Several Streams on the Android emulator with no repeated flush lines (B16), and lumen_app decode debug lines with the log level raised (F39): T49 ran 5 Streams; the picture showed about 7 s after Connect each time. T53 then killed the emulator's codec service during a Stream, and the decoder-failure line came up (lumen did not recover: follow-up bug B20).

B4 and B7 were the same check; it is one line under Ears. F37's Android check said "no APK until F31 lands"; F31
has landed, so it is the Keyboard toolbar line under Android phone.
