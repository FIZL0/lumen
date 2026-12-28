# B122: the Cannot Connect alert says in plain words what is wrong

The "Cannot Connect" alert now says in plain words what is wrong for two cases: a Host that does not answer, and a codec the
computer lacks. Other reasons keep their own text.

## What was reported

Found in R69. The "Cannot Connect" alert showed raw technical text, such as "Connection reset by peer (os error 104)".

## Why it happens

`Connect::fail` in shell/ui/connecting.rs showed the error text as it came.

## Reproduced before the fix

On main (a64d5a08), the new tests in crates/lumen-app/tests/connect_alert.rs:

- `a_stopped_computer_is_one_to_check` FAILED. The alert text was the raw reason.
- `a_codec_the_computer_lacks_is_one_to_change_in_settings` FAILED. The alert text was the raw reason.
- `other_reasons_stay_as_they_are` passed. It is a guard.

Live, with scripts/app-user.sh on main's code (before-fix.png, left HEVC, right stopped):

- Codec set to HEVC, then a click on the row gave "RTSP: the Host does not offer the HEVC codec".
- `host stop`, then a click gave "127.0.0.1:62989: could not reach the Host: error sending request: client error
  (SendRequest): connection error: Connection reset by peer (os error 104)".

## Fix

`plain_words` in shell/ui/connecting.rs:

- HEVC or AV1: "The computer does not offer HEVC. Set Codec to Auto in Settings."
- No answer (`HostError::Transport` or `Timeout`): "Cannot reach the computer. Check that it is on and connected to the
  network, and that Sunshine or Apollo is running on it."
- A wrong certificate keeps its technical text, since that computer did answer.
- Every other reason (a Host's refusal, RTSP timeouts, decoder errors) still shows its own text. The task names two
  cases, and hiding the rest would lose the only hint.

Choices:

- "The computer", not "this computer", because on screen "this computer" is the one lumen runs on.
- Errors reach the shell as text, so `plain_words` matches words. The tests build them from the real error types (a real
  request to a closing and to a closed port), so a wording change there fails the test.
- A /launch or /resume that times out keeps its own text: the Host was reached just before, so "check that it is on"
  would mislead. Found by the spec review, after the live check below; covered by the guard test.
- host_list.rs needed no change. `connect_failed` logs the technical reason before it goes to the alert, so
  scripts/network-drop-check.sh still reads it.

## After the fix

- The 3 tests in connect_alert.rs pass, and tests/transitions.rs (15) passes.
- The same live check shows both plain texts (after-fix.png).
- lumen.log still holds both technical lines: "the connect failed before the first picture: ...".

## Not verified

- Phones, Windows and macOS by eye. The code is shared, with no platform cfg.
- The AV1 text live (test only).
- A silent (timed out) Host live (test only).
- scripts/network-drop-check.sh was not run. Its log line's code is unchanged.
- The full workspace gate, which runs at the merge.
