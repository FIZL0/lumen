# T134 Work through the "Try these by hand" list

Result: the list went from 10 checks to 6. T129 and B84 passed on real devices and were dropped. B7's machine part passed, and the check stays on the list only for the part that needs ears. B83 was merged into T56, and B82's Windows part into F62. B82's X11 and macOS runs were not done. They are queued as T137 and T136. Every check left on the list needs a person's hands, eyes or ears.

## Pictures

- [t129-rycs-lan-frame.png](t129-rycs-lan-frame.png): the T129 frame, shown on rycs.
- [b84-ending-hud.png](b84-ending-hud.png): the Ending box over the Stream, with the Test host paused.
- [b84-host-list-after.png](b84-host-list-after.png): the Host list after the Test host was unpaused.

## What was done

The list lives in `.runner/outcome/by-hand.json` in the main checkout. No runner command drops a single check, so it was edited directly.

### T129: APOLLO_HOST_BIND with a LAN address (serverinfo and a Stream from another machine)

The T490 did not answer ssh, so the other machine was rycs (omarchy-corsairai), another Linux PC on the same LAN. It is reached with `ssh rycs`.

- The Apollo test host was started with `APOLLO_HOST_BIND="127.0.0.1 <desktop LAN address>" scripts/apollo-host/up.sh`. Its VM was recreated.
- From rycs, `curl http://<desktop LAN address>:27989/serverinfo` returned 200 with state SUNSHINE_SERVER_FREE.
- The release `lumen` binary was copied to a scratch folder on rycs. rycs has the same FFmpeg 9.1 and no missing libraries.
- Pairing ran on rycs with `LUMEN_PAIR_PIN=<pin> lumen live-check <addr>:27989 --config <scratch dir> --no-audio`. Here, `scripts/apollo-host/pin.sh <pin> lumen` granted the permission.
- The first launch got 403 Permission denied. It ran before pin.sh's grant, the known Apollo race in docs/test-host.md.
- The second run passed: 10 s at 1280x720 H.264, 45.0 fps average, latency about 23 ms, input round trip 7.5 ms, 0 dropped. The frame is saved as t129-rycs-lan-frame.png (brightness spread 83.2).
- `scripts/apollo-host/up.sh` without APOLLO_HOST_BIND dropped the LAN ports (docker inspect shows none on the LAN address). `scripts/apollo-host/down.sh` stopped the VM. The scratch folder on rycs was deleted.

Result: passed. Dropped from the list.

### B84: End Stream in the Edge menu

This ran on the iPhone 15 Pro rig. The Mac did not answer, so the IPA was built on Linux and signed. The first run was `IPHONE_ME=T134 KEEP_HOST=1 TEST_HOST_BIND=<desktop LAN address> scripts/iphone-check.sh all`.

- Install, Add by address and pairing passed.
- The Stream step failed (picture spread 0.0). Right after the Connect tap the phone showed the app switcher with lumen's Stream in it, so the picture was arriving. lumen then went to the background. The device output shows Metal "Insufficient Permission (to submit GPU work from background)", and the 10 s shot was black.
- The phone's lock was free during this run. T171, a task of another project on this desktop, took it about 10 minutes after the run ended. So the cause of the app switcher is unknown. B87 was filed to find why lumen went to the background right after Connect and came back black instead of redrawing the Stream.

Later the phone was free. The lock was taken as T134, and the Test host was started with `scripts/iphone-check.sh host`. lumen opened, still paired. The Test host row was tapped and the Stream showed. A swipe in from the left edge opened the Edge menu. End Stream showed the End confirm popup ("End the Stream?"), and End was tapped.

- First try: the Test host closes the app faster than one screenshot (about 1 s). The first shot already showed the Host list.
- Second try: `docker pause lumen-test-host` ran just before End, so the Host's close hangs as a slow Host's would. Four shots over 4 s all show the "Ending the Stream…" box with its spinner over the Stream. After `docker unpause`, the next shot showed the Host list.

Result: passed. The phone lock was released with `ui-15.sh unlock`, and the Test host was stopped. Dropped from the list.

### B7: this desktop's speakers

`scripts/audio-check.sh` is an Audio check. The Test host plays a 1000 Hz tone into a PipeWire null sink. A CPU-busy stretch then starves lumen's audio threads.

- The first run failed: one 90 ms gap at 10.35 s, at the very end of the "before" window (4.8 to 10.4 s). The limit is 50 ms. Pitch and level were right before and after (998.9 and 999.9 Hz, -9 dBFS). Reading the script showed that busy_start is set only after lumen's audio threads are moved into the threaded cgroup and pinned. So a gap caused by that move counts as "before".
- The rerun passed: longest gap 10 ms before and 0 after, pitch 1000.3 and 999.3 Hz. T135 was filed to fix the check's timing.
- Test tone: `PIPEWIRE_NODE=<null sink> target/debug/examples/play_tone 2` and `... 6` (5.1) were recorded with parec and checked with `scripts/tone-check.py FILE 440`. Both were OK: 20 windows (2 s) of 440 Hz in a row.
- A first recording was cut to 1.3 s. parec was killed with SIGTERM and lost its buffer. With `--latency-msec=20` and SIGINT it kept all of the audio.

Result: the machine part passed. The check stays on the list for the part that needs ears: whether the sound comes out of the speakers, and whether a 0.5 % speed change on music can be heard.

### B83: merged, not run

The test iPhone cannot pinch, since that takes two fingers. Nothing of B83 could be tried without a pinch, because getting zoomed in at all needs the two-finger pinch the rig cannot make. B83 was merged into T56's own-iPhone line: "drag the pointer past each edge, and the view glides with it so the pointer stays on screen, also after you pinch-pan away from it". Dropped as its own item.

### B82: host-to-client copy on X11, Windows and macOS

Not run here. It was queued instead of run, because the X11 run needs an X11 session driver against the Apollo test host, and that driver does not exist yet. The runner itself hands agent-runnable checks to check tasks in the same way, so T137 (X11) and T136 (macOS) carry the result when they run. The Mac was in use the whole time.

- X11: the run needs an X11 session driver against the Apollo test host. That driver does not exist yet. B82's own run used an uncommitted driver.
- macOS: the Mac was in use. The mac tool showed that someone had used it seconds before.
- Queued: T137 (X11 on this desktop, Apollo test host) and T136 (macOS on the mac tool).
- Windows: needs a real Windows PC. It was merged into F62's Windows line.

Dropped as its own item.

## Kept on the list, with the reason

- B7, the sound by listening: see above.
- F50, Wake a sleeping computer: no Host here sleeps with Wake-on-LAN on. The ThinkPad is off, and the other PCs (such as rycs) run other work and are not Hosts.
- F62, on a Windows computer, with B82's Windows copy: no Windows PC with a graphics card is here. The windows-vm may only be streamed from, never used to run lumen (AGENTS.md).
- B39, the 120 Hz iPad line: smoothness needs a real iPad, and there is none here. The keyboards are also queued for the iPad Pro 13 Simulator on this desktop as T138, which first needs a Simulator build of lumen.
- T56, by feel on the person's own iPhone, with B83: the test iPhone's swipes reach lumen, not the system's Home gesture (a swipe in from the left edge does open lumen's Edge menu, as the B84 run shows). It cannot pinch or turn by hand, and smoothness is judged by eye.
- T106, on the person's own iPhone over Tailscale and mobile data: the test iPhone has no Tailscale and no mobile service.

Final list: 6 checks. 3 can be done anywhere, 1 on an iPad, and 2 on the iPhone 15 Pro. That is the runner's own grouping.

## Tried that failed

- Two `agent-runner plan add` commands started at the same time. Both said "the plan ... stayed locked 300s". One of them had still filed T136. The others were filed again one at a time (T135, T137).
- F62's first edit said "Apollo test host" in its reason. The runner then grouped the check under that tool. It was reworded.
- The T490 did not answer ssh (offline). rycs was used instead.
- The first Apollo launch got 403 (the permission race, see T129).
- The first B7 run failed on the timing of the check (see B7).
- The first iPhone run hit the app switcher and a background GPU error (see B84).

## Not verified

- F50, F62, B39, T56, T106 and B7's by-listening part were not run. Each needs a device or a person who is not here.
- B82 on X11, macOS and Windows was not run (T137, T136 and F62's line).
- The cause of the app switcher in the first iPhone run is not proven.
- The Apollo test host still keeps the Client "lumen" paired from rycs. Its identity on rycs was deleted. It was left because `scripts/apollo-host/unpair.sh` removes every Client of that name, including this desktop's own live-check Client.
- The iPhone keeps the lumen build from this branch installed. It is the same code as main.

## Spec review

A fresh reviewer read this journal against the task. What it flagged, and what was done:

- B82 was queued, not run. It stays queued, for the reason given under B82.
- B84's first failure had no fix task. B87 was filed to find why lumen went to the background.
- The reasons for the missing hardware were sharpened (see Kept on the list). B39's keyboards were given the iPad Pro 13 Simulator task T138.
- T56's reason said the rig cannot swipe from the edge. A swipe in from the left edge does open the Edge menu, so the reason was reworded.
- B7 passed on a rerun after failing once. T135 fixes the check's timing.
- B83 was not tried, because getting zoomed in at all needs a pinch.
