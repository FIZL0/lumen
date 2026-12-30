# T207: sound in a Stream after Siri and a phone call, by hand

Result: not run. B156's by-hand check (the Stream's sound returns after Siri, and after a phone call, on the iPhone) needs a person's own iPhone and a release newer than v0.7.0. T207 waits for that release (`--until release:0.7.1`), then asks the person with a CONFIRM. Nothing in lumen changed.

## 2026-12-30

- Why the test iPhone 15 Pro cannot do it (B156's journal, journal/2026-12-29-B156-sound-after-siri, same day):
  - Siri is off. Turning it on accepts Apple's data terms, which is a person's choice.
  - The phone has no mobile service (its status bar shows SOS), so it cannot take a phone call.
- T207 did not drive the phone. Another project's task held it, and neither limit was rechecked.
- A FaceTime call was considered and not tried: it would place a call from the person's own Apple account.
- What stands already: B156's ringing Clock timer sends the same iOS interruption notification. With the fix, lumen's log shows the output reopened 0.16 s after the interruption ended (07:07:58.230 to 07:07:58.393 UTC) and running at 07:07:59.
- The fix is on main (1181d479, B156). No release has it yet: `git tag --contains 1181d479` lists none, and v0.7.0 (c85132ff) is older. On v0.7.0 the check would fail for a known reason.
- When T207 reopens: check that `git merge-base --is-ancestor 1181d479 <the new tag>` exits 0 and that the release has lumen-ios.ipa. The steps for the person are already written in the ask file, `.runner/asks/T207.json` of the main checkout. Then block with the CONFIRM.

## Not verified

These need the person's own iPhone, ears and hands.

- Sound after Siri.
- Sound after a real phone call.
- That the sound is heard. The check reads that the output asks for samples again, not the speaker.
- Whether iOS always says the interruption ended in those two cases. Without that notice lumen does not reopen the output.
