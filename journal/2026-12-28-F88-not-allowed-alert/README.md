# F88: the Cannot Connect alert says how to let this Client start a Stream on Apollo

When an Apollo Host refuses a Stream with "403 Permission denied", the Cannot Connect alert now says what to change on
the Host: "The computer has not allowed this device to start a Stream. On Apollo's web page, open PIN, edit this device,
turn on Launch Apps and save." Other refusals keep their own text, and the log keeps the technical reason.

## What was reported

Found in T52. A Client newly paired with Apollo, and not its first, has only the view and list Host permissions. Connect
failed with "launch: the Host refused the request: 403 Permission denied", which says nothing about what to do.

## Why it happens

Apollo's owner sets Host permissions for each Client. A new Client gets view and list only, so Apollo refuses the launch
request with 403.

## Fix

`plain_words` in crates/lumen-app/src/shell/ui/connecting.rs turns that refusal into the words above. The log still
gets the technical reason (`connect_failed`, unchanged).

The task named host_list.rs and failed_connect.rs. Neither needed a change: B122 put the alert's words in connecting.rs.

## Choices

- Matched on the code and the message ("403 Permission denied"). Read in Apollo's src/nvhttp.cpp (master, fetched
  2026-12-28). Apollo also answers 403 for mandatory encryption, where Launch Apps would not help, so that keeps its text.
- /resume with a Client that has neither view nor launch gets the same words. Launch Apps includes viewing, so the advice
  fits.
- "PIN" and "Launch Apps" are the English labels in Apollo's web page (en.json, pin.html). Other languages differ.
- "and save" is there because Apollo's page keeps an edit only once it is saved.

## Tests

- tests/mock_host/mod.rs: `refuse_start(code, message)`.
- tests/connect_alert.rs: two new tests. In one, 403 Permission denied shows the new words, on launch and on resume. In
  the other, a 403 for encryption and a 503 keep their text.
- connect_alert.rs is now skipped on iOS and Android, like the other tests that use the mock Host.
- All 5 tests in connect_alert.rs pass. The other mock Host tests (failed_connect_app, media_port_closed,
  retry_after_failed_connect, rtsp_sequence, stream_restart) pass too.

## Look

The transition_pictures picture test was rendered with its text set to the 403 reason, then put back. Phone light
(alert-phone.png) and desktop dark: the text fits in four lines, nothing cut off.

## Not verified

- A real Apollo Host (not run). The refusal's text is from T52's live run and Apollo's source.
- The alert's steps in Apollo's web page (read from its source only).
- Real phones, Windows and macOS (shared code, no platform cfg).
- The full workspace gate, which runs at the merge.
