# T59: the busy-computer restart (F54a) in the app window, against Apollo

Both checks passed on 2026-12-28, see the last section.

Date: 2026-12-15
Branch: task/T59

## Task

Run the check T57 skipped. This is the same busy-computer restart check as T57 (journal/2026-12-15-T57-busy-restart-window/), but against Apollo instead of the Test host (Sunshine).

## What was done

Looked for a way to reach an Apollo host. The only Apollo host is the `windows-vm` container. AGENTS.md says agents must never start it. ~/.claude/ACCESS.md lists no other Apollo host. So the check was not run.

No code changed.

## Status

Blocked. This needs a CONFIRM from a person, who can run it by hand:

1. Start Apollo.
2. Connect lumen-app to it.
3. Load the computer for about 6 s. For example, use a CPU stress tool on all cores.
4. Look for the status "This computer was too busy and the Host dropped the Stream: starting it again…".
5. With LUMEN_LOG=info, look for the log line "the Host dropped the Stream while this computer was busy; starting it again".
6. Check that the picture comes back.

T57's restart-window.sh shows the steps used against the Test host.

Note: B21 (filed by T57) says the status shows for only about 0.3 s. The person may miss it on screen. The log line is the surer sign.

**Not verified**: the whole check against Apollo. It needs the windows-vm container, which agents must not start.

## Reopened 2026-12-24: the Apollo test host on the T490

The task was reopened because the Apollo test host on the T490 may now be used by agents. Unlike the desktop's windows-vm, agents may use it. The shared tool is `apollo`, and docs/test-host.md has a section "Apollo test host on the T490".

The task also gained a second check, moved here by T114. With Apollo up, open its Host details in lumen. Check that the App row lists Apollo's apps. Then check that a chosen app is the one the Stream starts. F77 was checked against the Sunshine Test host only. Record both results in docs/checks.md once they are run.

On 2026-12-24, `scripts/apollo-host/tool.sh` exited 69 with: "the Apollo test host was never set up on this desktop: run scripts/apollo-host/up.sh". There is no host.env in the state folder.

`agent-runner device ssh t490 -- uptime` failed with: "ssh: connect to host omarchy-tp port 22: Connection timed out". So up.sh cannot run.

T46 sets up the Apollo test host. It is still open and waits for the T490 to come back. Its up.sh is not verified end to end.

Nothing was run. The task is blocked until T46 lands, so it is marked done --blocked --after T46.

When it goes on:

1. Run up.sh.
2. Pair a fresh identity with pin.sh.
3. Run T57's restart-window.sh steps with the Apollo address and port 57989 instead of the Test host. The up and down of the Test host are replaced.
4. Check the log line and the screenshots.
5. Open the Host details, check the App row, and start a chosen app.
6. Write both results into docs/checks.md.
7. Run down.sh after.

**Not verified** (2026-12-24): both checks. The T490 is offline and the Apollo test host was never set up.

## Run 2026-12-28: both checks pass

Host: Apollo 0.4.6 test host in this desktop's windows-vm (T116 moved it there from the T490), started with `scripts/apollo-host/up.sh`. lumen: release build of this branch (no code changed), `scripts/app-user.sh start apollo`, headless sway, 1920x1080, H.264 4:4:4, software decoding, default settings (Virtual display on).

`clock.ps1` (in this folder) shows a ticking UTC clock on the Host's screen. A scheduled task in the VM's console session runs it, so a live picture can be told from a frozen one.

What failed first: opening the clock with Super+R through the Stream showed nothing. The first clock window was not in the picture: with Virtual display on, Apollo streams a second display, and Windows opens windows on its primary one (T162 saw the same). The clock now moves itself to the streamed display.

`busy-apollo.sh` (in this folder) loads the computer as T57's `restart-window.sh` does: all lumen threads on one CPU with CPU weight 1, beside 20 busy loops at weight 10000, for 6 s. Then 61 screenshots about 0.23 s apart, then one 5 s later. One run.

### Check 1: busy-computer restart

Times UTC. Load 18:53:36.8 to 18:53:42.9. Apollo's log: CLIENT DISCONNECTED at :42.231. lumen's log, verbatim:

```
2026-12-28T18:53:42.890534Z  WARN lumen_proto::control: the control stream was not served (lumen got no CPU time) seconds=5.993281364440918
2026-12-28T18:53:44.876518Z  WARN lumen_proto::control: the Host stopped answering after lumen got no CPU time: the Stream is lost stalled_seconds=5.993281364440918
2026-12-28T18:53:44.980825Z  INFO lumen_app::shell::stream: the Host dropped the Stream while this computer was busy; starting it again
2026-12-28T18:53:45.020378Z  INFO lumen_app::shell::stream: the Stream started
```

The message "This computer was too busy and the Host dropped the Stream: starting it again…" is in every screenshot from 18:53:45.35 to 18:53:51.04 and gone at 18:53:51.28, so about 6 s. B21's fix holds.

The clock was frozen at 18:53:37 until the restart. It read 18:53:45 in the screenshot at 18:53:45.35, and kept ticking to the last screenshot (18:54:02). Audio packets came again at 18:53:45.338.

Picture: `busy-restart.png` (left to right, top to bottom: before, frozen, message at 45, 48 and 50 s, message gone, last).

### Check 2: App row (F77)

Host details' App drop-down listed Desktop (default), Steam Big Picture and Virtual Display (`app-list.png`). Apollo's `apps.json` holds Desktop and Steam Big Picture; Virtual Display is Apollo's built-in app. Steam Big Picture was chosen and Connect pressed. Apollo's log says `Spawning [steam://open/bigpicture]` and `Session resuming for app [Steam Big Picture]`, where the earlier Streams said `app [Desktop]`. The Stream's picture came. The log lines of the whole session are in `apollo-log.txt` (the VM's clock is 8 hours behind UTC, but for the first three lines).

### Afterwards

The scheduled tasks and T59 files were deleted from the VM, lumen-app-user was unpaired, and `down.sh` was run.

### Not verified

- Steam's own window: Steam is not installed in the VM, so the Stream showed the desktop. The proof is Apollo's log.
- Virtual Display chosen from the row (T173 streamed it).
- Whether sound was audible after the restart: no sound device in the session, only packets were seen.
- A naturally busy computer: the load was a starved cgroup on one CPU.
- X11, Windows, macOS and phone Clients.
