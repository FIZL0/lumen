# B136: the Host list says in plain words when a Host cannot be reached

The "Pairing failed" and "Stream with NAME ended" messages on the Host list now say in plain words that the Host cannot be
reached. The raw text goes to the log only. Other reasons keep their own text.

## What was reported

Seen in T183 on Android. The Host list showed two raw messages:

- "Stream with ... ended: serverinfo: could not reach the Host: ... (os error 111)"
- "Pairing failed: could not reach the Host: ... client error (SendRequest): connection closed before message completed"

## Why B122 missed it

B122 only named the Cannot Connect alert. Its tests (tests/connect_alert.rs) build only that alert (`Connect::fail`).
Its check by hand stopped the Host before a click on the row, so a connect failed. Neither the test nor the check stopped
the Host during a Pairing or in the middle of a Stream.

Those two messages were built with their own format! in shell/host_list.rs (`on_paired`) and shell/stream.rs
(`on_session_event`). They never went through `plain_words`.

## Reproduced before the fix

On main (1d0b6fe7), live, with `scripts/app-user.sh start fresh`:

1. Add by address, then `host stop` while the PIN was shown. The Pairing failed. The message was "Pairing failed: could
   not reach the Host: error sending request: client error (SendRequest): connection closed before message completed".
   The log had no line about it. The picture is before-pairing.png.
2. Paired, then Connect, then `docker kill lumen-test-host-app` in the middle of a Stream, and about 35 s of waiting. The
   Stream ended. The message was "Stream with lumen-test-host ended: serverinfo: could not reach the Host: error sending
   request: client error (Connect): Connection reset by peer (os error 104)". The picture is before-stream.png.

The abrupt kill was chosen on purpose. After a graceful stop, lumen waits and then says "the Host stopped and did not come
back". That text was read in host_stop.rs. It was not run.

## Tests before the fix

Main has no function that a test can call for these two texts. So the two messages were first moved, unchanged, into
`pairing_failed` and `stream_ended` in shell/ui/connecting.rs. Then, in crates/lumen-app/tests/plain_messages.rs:

- `a_pairing_with_a_host_that_went_away_says_so_in_plain_words` FAILED.
- `a_stream_whose_host_went_away_says_so_in_plain_words` FAILED.
- `other_reasons_keep_their_words` passed. It is a guard.

## Fix

- `plain_words` now returns None for a reason that has no plain words. The alert and both messages use it.
- No answer from the Host gives this text: "Cannot reach the computer. Check that it is on and connected to the network,
  and that Sunshine or Apollo is running on it." The Pairing message reads "Pairing failed. ..." and the Stream message
  reads "Stream with NAME ended. ...". A full stop comes before the plain sentences.
- Other reasons keep the colon and their own text.
- An RTSP connection that broke or was refused (`RtspError::Io`, a Host that goes away after it answered the launch)
  gets the same text, in the alert too. The spec review found it still showed "os error". Its test,
  `a_host_that_goes_away_before_rtsp_says_so_in_plain_words`, FAILED before this part of the fix with "Stream with studio
  ended: RTSP: RTSP OPTIONS failed: Connection refused (os error 111)". An RTSP timeout keeps its own text.
- A wrong certificate keeps its technical text, as in B122: that computer did answer.
- New log lines, at warn level: "the Pairing failed: ..." and "the Stream ended: ...", each with the technical reason.

## After the fix

- The 4 tests in plain_messages.rs pass, and the 5 tests in connect_alert.rs pass.
- The same two live checks show the plain texts. The Pairing check is after-pairing.png and the Stream check is
  after-stream.png.
- lumen.log holds both technical reasons.

The tests cover the wording functions, not their two call sites. The live checks cover the call sites. The Stream test
builds its reason from a real request, plus the "serverinfo: " prefix. The reason is built this way because running_app
asks the Host again for 30 s first.

## Not verified

- Android by eye, where the messages were seen. The code is shared, with no platform cfg. The desktop showed the same
  texts before the fix.
- Phones, Windows and macOS.
- The RTSP case live (test only): it needs the Host to go away in the moment between launch and RTSP. It was added after
  the live checks above, which were not run again.
- The full workspace gate, which runs at the merge.
