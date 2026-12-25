# T125: Try these by hand list triage

## What I did

The "Try these by hand" list had 11 checks. It was over the `[run] by_hand_max` limit of 10. The list lives in the runner state, `.runner/outcome/by-hand.json` in the main checkout. It is not in git. agent-runner has no command to drop one item, so I edited that file with a small script. A backup of the old file is in the session scratchpad.

The 11 checks came from B7, F50, F62, B39, T56, T106, T115, T48, D9, B80 and T124. The two older rolled-up groups (T74 and T75) are separate and were not counted.

Moved off the list, because an agent can run them on a shared tool here:

- T48 "opening cost on a low-end CPU": the reason ("the T490 is gone") is stale. The t490 is a device again. Filed T127 (`--needs t490`).
- D9 "APOLLO_HOST_BIND with a LAN address": filed T129 (`--needs apollo`).
- B80 "start a Stream with the lumen app from Apollo a few times while it plays sound": B80's own journal says the app was never run live against Apollo. T124's `scripts/app-user.sh start apollo` makes it runnable now. Filed T128 (`--needs apollo`).
- T124 "the 3-hour automatic end unpairs the Client": this is a machine check. Noted on the open task T126, which is the other T124 check on the same script.

Duplicate: T115 "turning the phone sideways by a real hand" is folded into T56's own-iPhone-by-feel line ("turn the phone sideways by hand, and lumen turns with it").

Kept for a person: B7 (desktop speakers, by ear), F50 (wake a sleeping computer), F62 (a real Windows computer), B39 (iPad), T56 (own iPhone by feel), T106 (own iPhone over Tailscale). B82 landed while I worked and added one check (host-to-client copy on X11, Windows and macOS). I kept it.

Result: 7 checks on the list, at most 10.

## Tried that failed

- `agent-runner device ssh t490 -- uname -a` gave "ssh: connect to host omarchy-tp port 22: Connection timed out". So T48's measurement could not run now. That is why it is T127.
- The plan add for the LAN bind check was first refused as similar to T46 (the old T490 Apollo plan). The refused add was then noted on T46 by mistake. I filed T129 with `--force` and added a note on T46 saying to ignore that line.
- I did not run the Apollo checks myself. Each needs its own session on the Apollo test host. D9 recreates the windows-vm container twice. B80's app check needs a tone in the VM and maybe a new log line. So they are filed as tasks instead.

## Not verified

- The run page's "Try these by hand" card was not looked at.
- The list shows again only once T125 lands, because the runner hides it while the triage task is open.
- The new tasks T127, T128 and T129, and the T126 note, have not been run.
