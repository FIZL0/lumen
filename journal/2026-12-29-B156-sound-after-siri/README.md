# B156 journal: sound in a Stream after Siri or a phone call (iPhone)

State: in progress. Not reproduced yet: the iPhone 15 Pro was locked by another project's task (`veil-T6`).

About "still broken after B71": `plan add` wrote that line by itself. B71 is about the Stream after an app switch, not
about sound after Siri or a call, so there is no missed B71 check to explain.

## Before the fix

The first build only watches and logs. It does nothing about an interruption, so it behaves as main does:

- `audio interruption: Began` and `Ended { should_resume }`, from iOS's interruption notification.
- `audio output is running` and `audio output has stopped running`, from the count of device callbacks.

`siri-check.sh` starts a Stream on the phone, opens Siri, closes it, and reads those lines. To run it:

1. `TEST_HOST_BIND=<LAN or Tailscale address> scripts/iphone-check.sh host`
2. `IPHONE_ME=B156 journal/2026-12-29-B156-sound-after-siri/siri-check.sh target/iphone-check/b156-before.ipa b156-before`

`b156-before.ipa` is this first build, signed. To make it again: `scripts/iphone-check.sh build`, then `sign`.

## Next

- If sound comes back by itself in the before run: write that down and close.
- If not: on `Ended`, reopen the output (`open_device` sets the session active again), put the decision in
  `crates/lumen-audio/src/interruption.rs` with a test in `tests/interruption.rs`, and run the same check again.

## Not verified

- Everything on the phone, so far. The iOS code compiles for `aarch64-apple-ios`.
