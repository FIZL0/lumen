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
