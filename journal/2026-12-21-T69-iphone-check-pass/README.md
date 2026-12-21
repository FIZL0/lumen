# T69: scripts/iphone-check.sh all passes on the iPhone 15 Pro

Result: `IPHONE_ME=T69 TEST_HOST_BIND=<this desktop's LAN address> scripts/iphone-check.sh all` exited 0 with its PASS line on the first run, on 2026-12-21. It took 2 min 16 s on the iPhone 15 Pro. The phone used the LAN because its Tailscale was off. The first try is in journal/2026-12-17-T69-iphone-check-run.

## What was done

- The Mac (`mba`) did not answer ssh. The app was built on Linux by `scripts/build-ios-linux.sh` (T97), and the sign step signed the IPA.
- The Test host came up on this desktop, bound to its LAN address.
- Phone step:
  - The Host list showed.
  - The Host was added by address. The PIN was read from the digit boxes on the first try. Pairing worked.
  - The Stream showed a changing desktop for 10 s (picture spread 60.1).
  - The Host decoded 33 pointer moves, 2 button events and the string typed on the Soft keyboard.
  - The Keyboard toolbar sat above the Soft keyboard.
- The screenshots were looked at.
- No step failed, so the phone step needed no fix. The only script change in T69 is T97's: the host step no longer fails when the Mac is off.
- B39's mis-tap ("Pair with Apollo's one-time PIN" taken for "Pair") did not recur. On its saved 02-address-typed screenshot, the lookup now finds the Pair button first (F64a's second OCR pass).

## Checked

- The whole `scripts/iphone-check.sh all` on the iPhone 15 Pro, as above.
- The rig's WebDriverAgent works again (T91).

## Left behind

- lumen is installed fresh on the phone, with the Test host saved.
- The Test host is stopped.
- The phone's lock is released.

## Not verified

- The run over Tailscale: the phone's Tailscale was off.
- The Mac build path, and B40's Xcode build: the Mac did not answer. Handed to T75a (the Mac checks).
