# T193: triage the Try these by hand list (15 checks down to 8)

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

T195 is the parent they were split from.

## Dropped

- T182, a Local Network prompt that comes late by itself in a `scripts/iphone-check.sh` run. It cannot be made to
  happen on demand. T182 tried the helper alone with a real prompt, and it accepted the prompt. The loop is in every
  later run of the script, but the late prompt has never been seen in a full run. It is not a person's check.
- T189, three physical monitors on a Windows computer with Foundation-Sunshine and a graphics card. No such computer
  is in reach. It stays in `docs/checks.md`: the "A Host with two or more Host displays" group already says by hand
  only if such a Host turns up. Three virtual displays passed in T189.

## On the iPhone 15 Pro

Not run yet: waiting for the phone.

The iPhone 15 Pro is held by another project's session (`scripts/iphone-tool.sh` exits 75).

- V18, install the released 0.6.1 IPA and open a Stream.
- F90, tap Disconnect in the Edge menu.
- T96, touch against an Apollo Host that refuses touch, and the Edge menu there.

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
- The three iPhone checks (V18, F90, T96), for now.
