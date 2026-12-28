# T175: live check of B115 on a real Apollo Host

Result: passed. T173's live check covered this case, in its case 4 (Apollo 0.4.6, lumen built at main d75d45c4). T175 did not run it a second time, and windows-vm was not started. No product code changed.

## What was checked

With Virtual display off for the Host, Apollo's built-in Virtual Display app left running, Connect asking for Desktop, and a resize from 1920x1080 to 960x1080. Expected: Black bars, and the line "To get the new shape, close the app and open it again."

## Evidence

Read again in this session, in journal/2026-12-28-T173-virtual-display-app-live-resize/:

- 4-desktop-asked-after.jpg shows the bars above and below, and the line at top left.
- lumen-reopened.log shows /resume on connect (08:02:50). On the resize it says "the Host's app stays open and keeps the Virtual display's shape", then /resume at 1080x960 (08:03:01). No /cancel until 08:03:20, when the app closed with End Stream (per T173's journal).

## Since that check

B119 landed after the live check and changed the same code. Its diff: with Desktop asked for, `runs_virtual_display_app` is false, so `Strategy::for_app` gives the same strategy as before. `SizeChange::choose` still sees the running app's uuid, so the choice is unchanged. The offline tests `resize_relaunch` and `portrait` passed on this branch, which has B119 (`cargo test --locked -p lumen-app --test resize_relaunch --test portrait`). The portrait test has a case for Desktop asked for while the built-in app runs.

## Earlier

The first session did not run it. It was blocked until T173 landed.

- `scripts/apollo-host/tool.sh` gave 69, as windows-vm was stopped ("Exited (143)").
- T175 has no `--needs apollo`. AGENTS.md lets only a task that holds that tool start the VM, so T175 may not start it.
- `agent-runner device take apollo` was refused (exit 2: this project uses no device named apollo; it uses: t490). The tag was not added to T175 from there.
- Filed T176 for the tool check problem: a task with `--needs apollo` waits while windows-vm is stopped, because tool.sh exits 69 and nothing starts the VM.

## Not verified

This case live on the code after B119. B119's own live run covered the built-in app and Desktop alone, not Desktop asked for while the built-in app runs. Why: T175 does not hold the apollo tool, and the reading plus offline tests show no change to this case.
