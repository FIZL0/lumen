# T183: everyday tasks on the phones, the iPad, Android and Windows

On 2026-12-28 the everyday tasks worked on the iPhone 15 Pro, the iPad Pro 13 Simulator and the Android 14 emulator, all against the Test host. Under Wine, lumen.exe passed its narrower check: a Stream and the keys. Three bugs were filed (B135 to B137). Nothing was used by hand on macOS: the MacBook Air did not answer ssh, but GitHub's CI passed there.

R69 used only the Linux desktop app after 122 landed changes. This task tried the same everyday tasks on the phone, iPad, macOS and Windows paths, on every machine reachable here.

Run from this branch's start: main 1f1dd642, version 0.5.2, against the Test host.

## iPhone 15 Pro (iOS 27.0.1), over the LAN address

- `scripts/iphone-check.sh` passed its build, sign and phone steps: a fresh install, adding the Host by address, Pairing, a 10 s Stream, 61 pointer moves, a click (2 button events), and typed text that arrived whole.
- The Stream used H.264 4:2:0 at 2556x1438. The picture was upright and unturned. It slid above the Soft keyboard.
- The first try stopped with "WebDriverAgent didn't answer". The kill and `up` in docs/iphone.md's Gotchas fixed it.
- Host switched off, then its row tapped: lumen showed the Cannot Connect alert in plain words (B122). The row said "Offline · can be woken" with a Wake button (B121).
- Host switched on: the row came back online by itself, and connecting worked.
- Host switched off for some seconds during a Stream: "The Host stopped answering ... reconnecting" showed, and then the picture came back by itself.
- Home screen and back: the Stream showed again.

## iPad Pro 13 Simulator, hardware keyboard

- The address was typed, then Pairing and a Stream. A, Tab, Esc, Right and Ctrl+C reached the Host. Pointer moves and a click worked.
- Turned sideways and back: the picture fitted each time, and the Keyboard toolbar covered none of it.
- Host switched off: a plain alert, and the row said Offline. Host switched on: the row came back online by itself.
- The row had no Wake. lumen saves the Host's MAC address at the first successful connect, and this iPad had only paired.

## Android 14 emulator (AVD hst34, x86_64)

- Pairing and a Stream. The emulator's software H.264 decoder was used.
- Pointer moves and a click. A letter and a space on the Soft keyboard.
- Nine hardware keys with the Soft keyboard hidden: Tab, the arrows, Esc, A, Enter and F5.
- Turned sideways and back. Home and back.
- Host switched off during a Stream: a reconnecting line showed. After 30 s the Host list showed with a message, and the row said Offline with Wake.
- Host switched on: the row came back online by itself, and connecting worked.
- Sideways, the status bar hides the top of the picture (B135). `android-sideways.jpg` in this folder shows it.
- Hardware Left and Right arrows did not reach the Host while the Soft keyboard was up (B137). Right missed 3 of 3, and Left missed 2 of 2.
- The Host list showed raw technical text in "Pairing failed: ..." and "Stream with ... ended: ..." (B136). The first came up when the Test host restart described below broke a Pairing, the second after the Host was off for 30 s during a Stream.

## Windows, under Wine

- The release lumen.exe was cross-built with FFmpeg (BtbN n8.1 lgpl shared).
- `scripts/windows-wine-check.sh` keys: all 11 checks passed (keys, Super, Alt+Tab, key repeat, 75 Hz, 4:4:4, and the software decoder).
- `scripts/windows-console-check.sh` passed all 4 checks with the build without FFmpeg that it makes itself. With the FFmpeg build it failed with exit code 53. That is taken to be the missing FFmpeg DLLs, not a lumen fault.

## macOS and Windows on GitHub

- CI run 52410793934 on main d86c5b6f passed `cargo test` on macos-latest and windows-latest, the Windows app run, and the macOS .dmg.
- No crate changed between that commit and this task.
- `scripts/check-targets.sh` passed here for iOS, Android, Windows and macOS.

## Filed

- B135: Android held sideways, the status bar hides the top of the picture (`android-sideways.jpg`).
- B136: raw technical text in "Pairing failed: ..." and "Stream with ... ended: ..." on the Host list.
- B137: Android, hardware Left and Right arrows do not reach the Host while the Soft keyboard is up (Right missed 3 of 3, Left 2 of 2).
- A C task for a leftover tracked file, `crates/lumen-app/tests/connect_alert.rs.orig`.
- T184 got a note that macOS `cargo test` passed on CI.

## Tried and failed

- The Wine check started a second Test host from the same worktree. It overwrote `scripts/test-host/state/host.env`, so `pin.sh` would have gone to the wrong port. Restarting the first Test host fixed it, but it broke a Pairing on Android that was in progress (that showed B136's message). The gotcha is in docs/test-host.md, under State.
- The macOS check was tried twice on the MacBook Air over ssh, 25 minutes apart. It did not answer either time.

## Not verified, and why

- lumen's window on a real Mac: the MacBook Air was off or asleep. T75a, T136, T143, T170 and T187 already wait for it, so no new task was filed.
- A real Android phone: none on USB. The emulator's decoder is software. T74a waits for one.
- A real iPad: none here. T163 asks the person.
- Real Windows with a graphics card: none reachable. Wine is not Windows, and hardware decoding was not run. The Windows VM is only for the Apollo Host.
- Resizing the window and the Host going off and on, under Wine: not tried. The Wine check pairs with lumen's `live-check` command, not in the window.
- The Apollo test host: not used in this pass, only the Test host. T177 turned the iPhone against it earlier the same day.
- Turning the iPhone: not repeated here. T157 and T177 did it on this phone the same day; the iPad and Android were turned here.
- The T490 and the other Linux machines were not used: they add no phone, Mac or Windows path.
- Hearing the sound on any device: needs a person. Logs show audio started on the iPhone, iPad and Android.
- Clipboard copy under Wine (needs the Apollo test host): not run again. T162 passed it on 2026-12-27.
- Ending the Stream from the Edge menu on the phones: not tried in this pass.

## Left in place

- The iPhone keeps this build of lumen (com.ryha.lumen), as every run of the check does.
- The Simulator device, the emulator's changes (read-only session) and the Test host are gone. Both locks are free.
