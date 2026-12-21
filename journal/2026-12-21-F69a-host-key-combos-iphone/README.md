# F69a: Host key combos on the iPhone (2026-12-21)

Done: F69's Host key combos work on the iPhone 15 Pro. One fault was found and fixed.

## Checked

- `IPHONE_ME=F69a TEST_HOST_BIND=<LAN address> KEEP_HOST=1 scripts/iphone-check.sh all` passed on the first run. The app was built on Linux, since the Mac did not answer.
- By hand, with the script's helpers:
  - Settings > Input > Host key combos > Add a combo. The name "Show desktop" was typed with the Soft keyboard up, through WebDriverAgent's typing, not key by key (soft-keyboard.jpg). Super and D were tapped, then Save. See settings.jpg.
  - A Stream was started. The combo was sent from the More keys panel (its first button) and from the Edge menu (under a "Host key combos" heading). See in-a-stream.jpg.
  - The Host's debug log for each of the two sends: key down 5B (Super), down 44 (D), up 44, up 5B. Modifiers 08 (Super) on D, and 10 on Super itself, which is lumen's extended-key flag. The lines, the same for both sends (action 3 is down, 4 is up):

    ```
    keyAction [00000003]  keyCode [805B]  modifiers [10]
    keyAction [00000003]  keyCode [8044]  modifiers [08]
    keyAction [00000004]  keyCode [8044]  modifiers [08]
    keyAction [00000004]  keyCode [805B]  modifiers [10]
    ```

  - The Test host's window manager acted on it. The first send hid its windows, and the second brought them back. See in-a-stream.jpg. So keys now reach the Test host's desktop. docs/test-host.md says they do not. The reason was not looked into.
  - The combo was still there after lumen was closed and started again, and after the rebuilt app was installed over the old one. In settings.jpg, the right picture is after the restart (Host key combos: 1), and the middle one after the new install.

## Fault fixed

The note under the list wrote "⋯" (U+22EF), which none of the app's fonts has. The phone drew an empty box. It now writes "…" (U+2026), which the font has. A new unit test, the_font_has_every_letter_of_the_notes in crates/lumen-app/src/shell/ui/host_combos.rs, checks the phone note and the desktop note. The fix was looked at on the phone (settings.jpg, middle).

## What went wrong on the way

iphone-check.sh's host step removes any container named lumen-test-host without asking whose it is. It removed the one task F67 was using at that moment, so F67's check was cut off. F69a's own Test host was then gone too soon after.

So the hand steps ran against a Test host of F69a's own. It was started with TEST_HOST_NAME and TEST_HOST_PORT set, and up.sh run directly. With another name, the script's phone step reports "no pointer move" at its end. The reason is that it reads the log of the container named lumen-test-host by its fixed name.

## State afterwards

- The phone lock was released.
- F69a's own Test host was removed.
- lumen stays installed on the iPhone with the combo in it, as after every iPhone check.

## Not verified

- Tapping the Soft keyboard's own keys one by one in the Name field. The spec review asked for it, but F67 held the phone by then, still after a minute's wait. Passed on to B63a, which runs on the phone.
- The app as Xcode builds it. The Mac did not answer.
- Over Tailscale. Only the LAN was tested.
- A real finger. These were WebDriverAgent's synthetic touches.
- Held sideways.
- An Android phone.
