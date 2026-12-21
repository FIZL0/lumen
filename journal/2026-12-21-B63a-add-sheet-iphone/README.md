# B63a: The Add a computer sheet on the iPhone (2026-12-21)

Done: the sheet and the iPhone check work on the iPhone 15 Pro. The script's positions were right, so none changed.

## Checked

- `IPHONE_ME=B63a TEST_HOST_BIND=<LAN address> scripts/iphone-check.sh all`: exit 0. It typed the address on the first
  try and paired. The Host got 34 pointer moves, 2 button events and the whole typed string.
- `02-address-typed` shows the sheet above the phone's own keyboard, with the address typed (add-sheet.jpg, left).
- By hand, with the script's helpers: "desk-pc" typed, then Cancel closed the sheet (middle), and it opened empty
  (right). The list of computers found nearby is painted over.
- Settings > Host key combos > Add a combo: the Soft keyboard's own keys tapped one by one in the Name field: t, a, l,
  l, delete, k, space, shift, q. The field shows "talk Q" (name-field-keys.jpg). This is what F69a skipped.

![Address typed, after Cancel, opened again](add-sheet.jpg)

![The Name field before and after the taps](name-field-keys.jpg)

## Failed on the way

The first run stopped in the phone step: "WebDriverAgent didn't answer". Its desktop side had ended with the session
that started it, and its app stayed stuck on the phone, so iFizBox's `ui-15.sh up` started no new one. Stopping the app
(`ios kill com.ryha.wda.xctrunner`) and running `up` again fixed it. docs/iphone.md has this under Gotchas. The fault is
in iFizBox's script; a lumen slot may not file a task there, so it is not filed.

## State afterwards

The phone's lock is free and the Test host is removed. lumen stays installed, with the removed Test host in its list,
as after every iPhone check. No combo was saved.

## Not verified

- The app as Xcode builds it: the Mac did not answer, so the app was built on Linux.
- Over Tailscale: only the LAN was used.
- A real finger: these were WebDriverAgent's touches.

Reproduced: there was no fault to reproduce. The task was a check of B63 on the phone, so `done` was given
`--reproduced obvious`.
