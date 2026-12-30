# B156 journal: sound in a Stream after Siri or a phone call (iPhone)

Reproduced on the iPhone 15 Pro, and fixed: when iOS says an interruption has ended, lumen opens its sound output again.

About "still broken after B71": `plan add` wrote that line by itself. B71 is about the Stream after an app switch, not
about sound after Siri or a call, so there is no missed B71 check to explain.

## How it was reproduced

- Siri is off on this iPhone. `/wda/siri/activate` only opened the "Turn On Siri" page, and the sound was not
  interrupted. Turning Siri on accepts Apple's data terms, so it was left off.
- A ringing timer of the Clock app interrupts the sound with the same iOS notification
  (`AVAudioSessionInterruptionNotification`). `interruption-check.sh` starts a 45 s timer, starts a Stream, lets the timer
  ring, stops it, and reads lumen's audio lines 15 s later.
- The first build only watches and logs, and does nothing about an interruption, so it behaves as main does.

To run it: `scripts/iphone-check.sh host`, then `phone` once (it pairs), then
`IPHONE_ME=B156 journal/2026-12-29-B156-sound-after-siri/interruption-check.sh NAME SIGNED_IPA`.

## Before the fix: the check fails

The whole of it is in `before.log`. The times are UTC:

- 06:05:13 audio output is running
- 06:05:53 audio interruption: Began
- 06:05:54 audio output has stopped running
- 06:06:00 audio interruption: Ended { should_resume: true }
- nothing after that: `FAIL: the sound output did not run again`

That log was judged by the script's earlier, looser rule, and it failed even that.

The Stream itself went on, with its picture live.

## The fix

- `session.rs`: `watch` listens for iOS's interruption notification. Other platforms have none.
- `output.rs`: when an interruption ends, the supervisor thread drops the old output and opens a new one. That sets the
  audio session active again, and is tried again every second if it fails.
- `interruption.rs`: the decision, and `Pulse`, which says in the log when the output stops and runs again.
- The output is reopened even when iOS does not hint to resume. A Stream has no play button, so its sound would
  otherwise stay away until the next Stream.
- Tests: `crates/lumen-audio/tests/interruption.rs`.

## After the fix

Same check, same iPhone 15 Pro, 2026-12-30, fixed build: PASS. The whole log is in `after.log`. The times are UTC:

- 07:07:10 audio output is running
- 07:07:50 audio interruption: Began
- 07:07:51 audio output has stopped running
- 07:07:58.230 audio interruption: Ended { should_resume: true }
- 07:07:58.393 audio output reopened
- 07:07:59 audio output is running
- no stop in the 15 s watched after that

`scripts/iphone-check.sh`'s phone step also passed on this build.

`scripts/check-targets.sh` (all platforms compile) exited 0. It ran just before the last small logging change (the fresh callback count after a reopen). The iOS build was made after that change.

Spec review found no fault in the fix. It found two gaps, both fixed: the check script could pass on a line from before the interruption, and a short interruption might not log the output running again. The script now requires began, ended, reopened and running, in that order. The count of callbacks starts afresh at each reopen.

## Not verified

- Siri itself and a real phone call (Siri is off on the test phone, and it has no SIM service: it shows SOS).
- That sound is heard. The check reads that the output asks for samples again, not the speaker.
- An interruption that iOS never says has ended. Apple does not promise an end for each beginning.
