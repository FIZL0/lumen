# T69: scripts/iphone-check.sh all passes again, built on the Mac

Result: `IPHONE_ME=T69 TEST_HOST_BIND=<this desktop's LAN address> scripts/iphone-check.sh all` exited 0 with its PASS line on the first try, on 2026-12-22.

Why run it again: T69 was still open on the plan, though the 2026-12-21 run passed (journal/2026-12-21-T69-iphone-check-pass). Since then scripts/iphone-check.sh changed in B63, B75 and F74. F74 docks the Keyboard toolbar at the bottom while the Soft keyboard is hidden.

## What was done

- The Mac (`mba`) answered this time. The build step built the app on the Mac with Xcode, so the Mac build path that the 2026-12-21 run could not check is now checked.
- The sign step signed the app.
- The Test host came up on this desktop, bound to its LAN address. The Mac reached it on the LAN address at port 57989.
- Phone step:
  - A fresh install of lumen.
  - The Host list showed.
  - The Host was added by address. The PIN was read from the digit boxes on the first try. Pairing worked.
  - The Stream showed a changing desktop for 10 s (picture spread 77.3).
  - The Host decoded 62 pointer moves, 2 button events and the typed string exactly.
  - lumen.log was saved (20572 lines).
- The screenshots were looked at:
  - 06-stream-10s: the Keyboard toolbar is docked at the bottom, and the Soft keyboard is hidden (F74).
  - 08-typed: the toolbar sits right above the Soft keyboard.
- No step failed. No change was made to scripts/iphone-check.sh in this run.

## Checked

- The whole `scripts/iphone-check.sh all` on the iPhone 15 Pro, as above.

## Left behind

- lumen is installed on the phone, with the Test host saved.
- The Test host is stopped.
- The phone's lock is released.

## Not verified

- The run over Tailscale. TEST_HOST_BIND was the LAN address, as on 2026-12-21. The phone's own Tailscale state was not checked.
- B40's Xcode project build. It is not part of this script.
