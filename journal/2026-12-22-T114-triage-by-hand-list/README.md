# T114 Triage the runner's Try these by hand list

Result: the list is back under its limit. It held 11 checks in 11 entries, over the limit of 10 (`[run] by_hand_max`). It now holds 6 checks in 6 entries. Nothing ran on a device in this task.

## What was done

The list is the runner's file `.runner/outcome/by-hand.json` in the main checkout. It is runner state and is not in git. A copy of the list from before the edit was kept in the session scratchpad only.

- Kept as they were: B7 desktop speakers, F50 Wake of a sleeping computer, F62 Windows, B39 iPad, T56 feel on the person's own iPhone.
- Merged into one line, one person in one sitting with one device: T107's check (B72's, on the person's own iPhone over Tailscale where the Stream froze) into T106's own-iPhone-over-Tailscale line.
- Moved to new check task T115 (iPhone 15 Pro rig): T110's sideways End confirm popup and Edge menu against the renderer's sideways pictures, and F77's App row on a phone.
- Moved to T59 (Apollo test host) by plan note: F77's App row against an Apollo Host.
- Moved to T75a (Mac) by plan note: T104's VideoToolbox with damaged frames on the Mac.
- Dropped as a duplicate: R59's Edge menu icons and phone keyboard on touch. T110 passed the Edge menu icons on the iPhone, typing is in the iPhone rig check, and the Android phone's Edge menu and Soft keyboard are in T74a and T74's rolled-up group.
- The two older rolled-up groups, T74's and T75's, were left as they are. The runner does not count them toward the limit.

`docs/checks.md` got a T114 paragraph under On the runner's list, and its two pointers to the newest paragraph now name T114.

## Decisions

- Checks that one person does in one sitting with one device are merged into one line, not dropped.
- The new lines avoid task ids. The runner drops a by-hand check as stale when it names a landed task next to a word such as "after" or "when", so T107's merged words say "where a Stream once froze" for that reason.
- The sideways check and the App row on a phone were filed as a rig task (T115) rather than run now. Each needs a Stream on the iPhone 15 Pro rig with screenshots, which is a task of its own.
- The Apollo part went to T59, because agents must not start the Apollo VM.

## What failed along the way

- The first `plan add` for T115 was refused as possibly the same work as T74a and T75a (the Android and Mac tasks). It is a different device, so it was added with `--force`.

## Not verified

- Nothing ran on a device in this task. The moved checks wait for their tools: the iPhone 15 Pro rig for T115, the Mac with its lid closed for T75a, and the Apollo VM stopped for T59.
- The edit to the list is outside git. If the runner rewrote the file at the same moment, the edit could be lost. The count was read back as 6 right after writing.
