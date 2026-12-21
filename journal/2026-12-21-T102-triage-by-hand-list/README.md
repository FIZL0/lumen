# T102: triage of the runner's "Try these by hand" list (2026-12-21)

The list went from 15 checks in 14 entries (T94, B76, B71, B77 and, during the task, B70 had landed since T98) to 9 checks in 8 entries, under its limit of ten. B44 and B76/B77 moved off it to two new tasks, which run on devices that are not free yet. Nothing ran on a device in this task.

## What was done

- Filed two tasks with `agent-runner plan add`: T103 (Paste as typing on a Linux Host with a real uinput keyboard, on the T490's own Sunshine; needs t490; moved from B44) and T104 (make VideoToolbox really fail on the iPhone 15 Pro, with a throwaway build; needs iphone15; moved from B76 and B77).
- Changed docs/checks.md:
  - the two "holds only the ten" passages (the top of the file and the start of "On the runner's list") now point to the newest count, in the T102 paragraph;
  - the iPhone group's first line (hear the Host's sound, T56) now has B71's check (after 2 min on the Home screen and back);
  - a new line in the iPhone group for T104;
  - a new group "The T490's own Sunshine (a Linux Host with a real uinput keyboard)" after the Apollo group, with a line for T103;
  - a T102 paragraph after the T98 paragraph, before "Already covered".
- Added a plan note to T74a, and a line in the Android phone group, for B70.
- Edited the live list in the main checkout's runner folder.
- The list before and after the change is kept in this folder as by-hand.before.json and by-hand.after.json.
- Merged B71's check into T56's iPhone sound line. Both are still there to do, in one sitting.
- Dropped T94's check as stale: it only measures, like B38a, which T91 dropped, and the lag it was about is fixed (B38b).

## Where each entry went

| Where | Entries |
|---|---|
| Kept on the list (9 checks in 8 entries) | B7 speakers; F50 Wake a sleeping computer; F56 touch feel on the iPhone; B26 Wi-Fi to mobile data; T56 iPhone sound (with B71's check) and home indicator swipe; F62 on Windows; B39 iPad; B72 on the person's own iPhone |
| Dropped as stale | T94 Stats reading while a Stream feels laggy |
| Moved to T103 (T490's own Sunshine) | B44 Paste as typing on a Linux Host with a real uinput keyboard |
| Moved to T104 (iPhone 15 Pro) | B76 and B77 a real failed VideoToolbox decode |
| Moved to T74a (Android phone) | B70 lumen follows light and dark at once |

## What failed

- Nothing failed. No device was free or reachable: the iPhone 15 Pro is held or queued by other tasks (B73, then T99), the T490 did not answer ssh (`agent-runner device ssh t490 -- uptime`: Connection timed out), the Mac has been offline for a day, and no Android phone is attached.

## Not verified

- The kept checks were not run.
- A real MediaCodec failure (B77) has only a line in the Android phone group of docs/checks.md; it waits for T104's result.
- The two new tasks have not run. Pairing with the T490's Sunshine from this desktop was not tried. Whether damaged frames make VideoToolbox fail is not known.
- That the runner's page shows the new list after this lands.
