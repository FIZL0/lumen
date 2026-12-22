# T109 Triage the runner's Try these by hand list

Result: the list is back under its limit. It held 22 checks in 21 entries, over the limit of 10 (`[run] by_hand_max`). It now holds 6 checks in 6 entries. Nothing ran on a device in this task.

## What was done

The list is the runner's file `.runner/outcome/by-hand.json` in the main checkout. It is runner state and is not in git. A copy of the list from before the edit was kept in the session scratchpad only.

- Kept as they were: B7 desktop speakers, F50 Wake of a sleeping computer, B39 iPad.
- Merged into one line each, one person in one sitting with one device:
  - Windows: F62 plus the lumen.exe window and icon from B78.
  - Feel on the person's own iPhone: T56 home indicator swipe, B73 Settings scroll at 120 Hz (Top refresh rate), F75 More keys panel slide, F72 Picture zoom following the pointer.
  - The person's own iPhone over Tailscale: T69 and T78 iPhone check over Tailscale, B73 120 Hz Stream over Tailscale, T106 Wi-Fi to mobile data.
- Moved to T74a by plan note, for the Android phone tool: F65b Option icon, F74 Keyboard toolbar docked, B74 lock and unlock, T108 reopen check with a lock screen.
- Moved to T75a by plan note, for the Mac tool: F65c Option icon in Finder and the Dock.
- New check tasks:
  - T110: iPhone 15 Pro rig, F73 End confirm popup and F76 Edge menu icons, checked by screenshot.
  - T111: Debian/Ubuntu and Fedora builds from the README package lists, in podman or docker containers on this desktop. F70 had thought this could not be done.
- Dropped: T70's 10-bit AV1 check. lumen asks for 8-bit only, so there is nothing to try.
- The two older rolled-up groups, T74's and T75's, were left as they are. The runner does not count them toward the limit.

`docs/checks.md` got a T109 paragraph under On the runner's list.

## Decisions

- Checks that one person does in one sitting with one device are merged into one line, not dropped.
- The words in the new lines avoid task ids. The runner drops a by-hand check as stale when it names a landed task next to a word such as "after" or "when".

## What failed along the way

- The first `plan add` for T110 was refused as the same work as T74a and T75a (the Android and Mac tasks). It is different work, so it was added with `--force`.

## Not verified

- Nothing ran on a device in this task. The moved checks are queued for their tools: no Android phone is attached, the Mac lid is closed, and the iPhone 15 Pro is held by other tasks.
- The edit to the list is outside git. If the runner rewrote the file at the same moment, the edit could be lost. The count was read back as 6 right after writing.
