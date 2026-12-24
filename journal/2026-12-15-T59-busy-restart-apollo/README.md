# T59: the busy-computer restart (F54a) in the app window, against Apollo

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
