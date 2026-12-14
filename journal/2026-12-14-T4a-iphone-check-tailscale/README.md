# T4a: iPhone live check over Tailscale

Not blocked any more. The person ran the two `sudo ufw route allow` commands from docs/iphone.md, and the Tailscale run works.

## First session

- Ran `scripts/iphone-check.sh host` with no `TEST_HOST_BIND`. The Test host came up bound to this desktop's
  Tailscale address, 100.90.204.78. The reach check failed: `mba cannot reach the test host at 100.90.204.78:57989`.
  So the ufw rules were still missing.
- `sudo -n true` said `a password is required`, so an agent could not add the rules.
- Stopped the Test host again, and blocked on the person.

## After the ufw rules

- Ran `scripts/iphone-check.sh all` with no `TEST_HOST_BIND`. The host step printed `mba reaches the test host at
  100.90.204.78:57989`. Install, add Host, pair, 10 s Stream and trackpad (24 pointer moves, 2 button events) all
  passed over Tailscale.
- The run then failed at the typing step: `the Host did not get ... (got "")`. The cause: the script only read
  unicode packets, but since B11 the Soft keyboard sends ASCII as key presses. Sunshine's log held 38 keyboard
  packets (19 characters, down and up), so the phone had sent the string correctly.
- Fix: `scripts/iphone-check.sh` now also keeps keyboard packets in `target/iphone-check/host-input.log`, and decodes
  key-down packets (Windows virtual key in the low byte of keyCode; US layout; Shift from the modifier bit or a held
  Shift key) together with unicode packets, in order.
- Checked the decoder offline on synthetic packets (Shift modifier, held Shift, symbols, unicode é, space, digit).
  It gave `Az!"'\é 9`, as expected.
- Reran `scripts/iphone-check.sh all`: PASS, exit 0, text `lumen-iphone-122009` decoded. The Test host was stopped
  afterwards.
- docs/iphone.md updated: the LAN form is now an alternative, the Tailscale pass is recorded, and the typed-text
  section describes keyboard and unicode packets.

## Not verified

- Seeing the typed string on the Host's screen: the Test host has no uinput on purpose, because input would reach
  this desktop. Sunshine's debug log proves the Host decoded it instead.
- Shift, symbols other than the hyphen, and characters outside the US layout were only checked on synthetic packets,
  not typed on the phone. The check types only lowercase letters, digits and a hyphen. Keys the decoder does not
  know (Enter, Tab, numpad, Caps Lock) are dropped; the check never types them.
