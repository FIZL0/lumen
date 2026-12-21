# B71: a Stream comes back after an app switch on the iPhone (2026-12-21)

Result: fixed, and checked on the iPhone 15 Pro. Before the fix, a Stream that the phone left for 2 min ended and did not come back. A 10 s trip brought it back, but with the wrong notice. After the fix, the Stream started again 0.74 s after lumen was in the front (10 s trip) and 0.73 s after (2 min trip), with no wrong notice. Trips of 1 s and about 4 s also went well. Nobody heard the sound (see Not verified).

The task line's "still broken after B39" note is unrelated. The plan says so.

## Reproduced

The rig: iPhone 15 Pro (iOS 27.0.1), with the Test host (Sunshine) on this desktop over the LAN. The phone was upright. The build was made on Linux, as the Mac did not answer. Going Home and coming back went through WebDriverAgent.

On main's code, before the fix:

- 2 min away: FAILED. The Host list showed "Stream with lumen-test-host ended: the video stream stopped", still 9 s after the return. A tap on the Host was needed.
- 10 s away: the Stream came back about 2.3 s after the return. lumen waits 2 s of silence, then starts the Stream again. But the notice said "This computer was too busy and the Host dropped the Stream", which was wrong.
- Read from the code, not run: main also gives up after 3 such restarts within 120 s. So a fourth app switch would end the Stream.
- Also: main kept a latched Ctrl on the Keyboard toolbar over a trip Home (seen in T56).

## Cause

iOS suspends lumen about 1 s after it goes to the back, and later closes its sockets. The Host ends the Stream after its own 10 s timeout. lumen had no handling for this. The closed video socket was a plain error end, so the person went to the Host list.

## Fix

- New crates/lumen-app/src/background.rs: the decisions, with no platform code.
- Wired in crates/lumen-app/src/shell/app_events.rs (winit's Occluded event, on iOS only) and crates/lumen-app/src/shell/stream.rs (stream_to_back, stream_to_front, start_again).

The rules:

- Going to the back lets go of held keys, buttons and latches, as losing focus does on a computer.
- On return after 3 s or more, the Stream starts again at once, at the same size, with /resume. This is not counted as a busy restart. The Host's app is not ended, on Apollo either.
- Under 3 s, the Stream goes on. If it then ends within 5 s, it is started again once.
- A Stream that ended while lumen was in the back waits for the return.
- The time away is measured with the wall clock, because Instant stands still while an iPhone sleeps.
- A Stream the person ended does not come back.

## After the fix, on the phone

- 10 s away: the Stream started 0.74 s after lumen was in the front. No notice.
- 2 min away, with the Soft keyboard up, Ctrl latched and a 440 Hz tone playing on the Host: the Stream started 0.73 s after lumen was in the front. The first screenshot, 1.3 s after, was live. Ctrl was no longer latched. A "d" typed then reached the Host with modifiers 00.
- Sound: iOS's log says lumen's audio session went to playing (IsPlayingOutput YES). lumen logged "audio output started". Nobody listened.
- 1 s away: the Stream went on, with no restart.
- Five trips of about 4 s in 35 s: it came back every time.
- The 10 s and 2 min runs were made before the spec review's change (the ended-Stream rule). The short trips and the End Stream check were made on the final code.

Pictures in this folder: before-10s.jpg, after-10s.jpg, before-2min.jpg and after-2min.jpg. Each one is a row of screenshots: before Home, then about 1, 3, 5 and 9 s after the return.

End Stream, then Home at once, back after 6 s: the Host list showed, with no message, and the Stream did not come back.

## Tests

- crates/lumen-app/tests/background_resume.rs: 10 offline tests of the decisions.
- The wiring in the shell has no offline test, as it needs a window. The phone runs cover it.

## Spec review

- Found that a Stream still ending when the person left could come back. Fixed.
- Asked about a failed restart when Wi-Fi is not up yet. launch_or_resume::app_runs already asks the Host again for 30 s, so this is covered.
- Noted that an app ended on the Host while lumen is in the back is launched again on return. Left so.

## What failed on the way

- The rig's tunnel and WebDriverAgent were killed when the shell command that started them ended. Keeping them in one background task fixed it.
- The first 2 min run has no lumen log, as the device log stream gave nothing. Its screenshots are the proof.

## Not verified

- Hearing the sound on the phone (needs a person's ears).
- Locking the phone instead of pressing Home (same iOS events, not run).
- Apollo as the Host (no Apollo run).
- An iPad.
- Android has its own path, and was not changed.
