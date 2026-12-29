# T193: triage the Try these by hand list (15 checks down to 5)

The list is `.runner/outcome/by-hand.json` in the main checkout, not in git. No runner command edits one check, so it
is edited with a small script, as in T180.

When the work began the list had 15 checks. The task said 11; four more landed since.

## Moved to agent tasks

These need the android tool. No phone is on adb today: `scripts/android-tool.sh` exits 69. None of the five has run on
a real phone.

- B136, no raw error text on the Host list, and B139, the swipe Back opens the Edge menu, and B137, hardware keyboard
  arrows with the Soft keyboard up: T195a.
- B147 and B146, upright with Portrait on (the status bar, and the taskbar above the key row): T195b. Both need the
  Apollo test host too.

T195 is the parent they were split from. Its parts are T195a and T195b.

## Dropped

- T182, a Local Network prompt that comes late by itself in a `scripts/iphone-check.sh` run. It cannot be made to
  happen on demand. T182 tried the helper alone with a real prompt, and it accepted the prompt. The loop is in every
  later run of the script, but the late prompt has never been seen in a full run. It is not a person's check.
- T189, three physical monitors on a Windows computer with Foundation-Sunshine and a graphics card. No such computer
  is in reach. It stays in `docs/checks.md`: the "A Host with two or more Host displays" group already says by hand
  only if such a Host turns up. Three virtual displays passed in T189.

## Ran on the iPhone 15 Pro, passed, dropped

The iPhone 15 Pro was held by another project's session first (`scripts/iphone-tool.sh` exits 75). This session gave
up its slot and waited until the phone was free. `phone.sh` in this folder sends one step at a time, in pixels, phone
upright: the Edge menu is `swipe 3 1200 600 1200 0.3`, its Disconnect `tap 450 519`, the first Host row `tap 400 517`,
the second `tap 400 700`, and the probe's pad `tap 150|300|450 510`. Touch passthrough is picked in Settings, Touch.
Apollo's side is T58's `apollo.sh` (setup, state, teardown) and T96's `perm.sh`. The runs used a LAN address and released IPAs re-signed as com.ryha.lumen, on a fresh install. The touches were WebDriverAgent's.

V18, F90 and T96 are dropped from the list, as passed. The list now has 5 checks, all left for a person.

- V18 passed with 0.6.1, the released IPA the check names, and again with 0.6.2, the latest release. It ran
  against the Test host. `scripts/iphone-check.sh phone` passed whole both times: install, Add by address, Pairing,
  a changing picture for 10 s, 69 pointer moves, 2 button events and typed text right.
- F90 passed with 0.6.2 against the Test host. A swipe from the left edge opened the Edge menu. A tap on Disconnect
  showed the Host list. The Test host logged CLIENT DISCONNECTED and no /cancel. Connecting again sent /resume, and
  the desktop showed again. Picture: `disconnect.jpg` (the Edge menu, then the resumed Stream).
- T96 passed with 0.6.2 against the Apollo test host, with Touch passthrough and Virtual display. With every
  permission, 3 taps on the T58 probe's pad counted 3 touches in Windows. With touch refused (`perm.sh` mask
  0x71f1d00), 3 taps on the same places left the count at 3, so none went up. Mouse clicks stayed at 3 too, since
  Windows makes clicks out of touches. lumen showed "The Host does not let this device use: touch" as a notice at
  the start of the Stream and as a line at the top of the Edge menu. With everything allowed, the Edge menu has no
  such line. Picture: `touch-refused.jpg` (Edge menu allowed, the notice, Edge menu refused).

## Tried and failed

- One tap on the Apollo row landed on a heading. The "Paired with" message had closed and the list had moved up, so
  nothing happened. The row was tapped again.

## Left in place

- The test iPhone has 0.6.2 installed.
- The phone lock was given back, the Test host was removed, the Apollo Client was unpaired, the probe was removed,
  and windows-vm was stopped.
- The windows-vm container still publishes Apollo's ports on the LAN address, until the next
  `scripts/apollo-host/up.sh` run without `APOLLO_HOST_BIND`.
- The by-hand list was edited directly in runner state.

## Left for a person

- B7, the speakers, by ear.
- T56, the person's own iPhone, by feel.
- T106, the person's own iPhone over Tailscale and mobile data.
- T162, a real Windows computer with a graphics card.
- B111a, a real iPad mini with lumen in a small window.

## Not verified

- The 5 checks left for a person.
- The five Android checks (T195a, T195b).
- T182's late prompt.
- T189's three physical monitors.
- Real fingers: the touches were WebDriverAgent's.
- The IPA under its own bundle id and signature: the runs used the re-signed IPAs as com.ryha.lumen.
- Trackpad and Direct touch with touch refused.
- The run page's card: not looked at, since it is hidden while T193 is open.
