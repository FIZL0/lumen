# B123: a failed connect closes the app it started on the Host

A connect that fails before its first picture now closes the app it started on the Host. An app that ran before the
connect stays open.

## Cause

After the Host took `/launch`, any later failure in `crates/lumen-app/src/session.rs` returned its error. That
covers an RTSP refusal, a Control stream failure and a decoder failure. Nothing sent `/cancel`. So the app kept
running on the Host, and the next connect found it.

## What changed

- `crates/lumen-app/src/failed_connect.rs` (new):
  - `UnseenApp` holds the id of the app lumen launched and has shown no picture of yet. It lives in `Connected`
    (`hosts.rs`), and its clones share it. So a Stream started again on the same connection still knows the app.
  - `PictureWatch` is a sink wrapper. The first picture makes `UnseenApp` empty.
  - `close_app` asks `serverinfo` whether the app running is still the one the Stream started. `/cancel` closes
    whatever runs, so this check comes first. Then it sends `/cancel`, again when the Host refuses it (it may
    still be taking the Stream down). It takes at most 5 s in all.
- `crates/lumen-app/src/session.rs`:
  - `launch()` puts the app in `UnseenApp` after a `/launch`.
  - `run_with_fallback` calls `close_app` when the Stream ends with an error and `UnseenApp` holds an app.
  - An app launched here and then resumed for the 4:2:0 fallback still counts as its own.

## Decisions

- "Failed connect" lasts until the first picture. That is how the window defines it (`connect_failed` in
  `crates/lumen-app/src/shell/host_list.rs`). So a Stream that was set up but ended before a picture counts too.
  After a picture, the app is left open.
- The error is reported only after the close. So a quick retry's new app cannot be closed by it. The Host list row
  reads the Host as free by then. The cost: the alert can come up to 5 s late when the Host does not answer.

## Checked

Failing on main's code (before the fix): `cargo test -p lumen-app --test failed_connect_app` failed 3 of 6.

- `the_app_a_failed_connect_started_is_closed` failed. The requests were `/serverinfo` and `/launch`, with no
  `/cancel`.
- `another_app_that_runs_by_the_time_of_the_failure_stays_open` failed only because the new `serverinfo` question was
  missing. No app was closed wrongly there.
- `the_app_is_closed_when_the_stream_fails_before_its_first_picture` failed. The app was still running.

The other three tests guard apps that must stay open. They passed before too.

After the fix, all 6 pass, and so do 2 tests added after the spec review (below). `stream_restart`, `stop_app`, `chroma_fallback` and `media_port_closed` pass too.
`scripts/check-targets.sh` passes.

Live check on the Test host (Sunshine, software encoder, no HEVC). The Test host ran in a container of its own on
port 58189, removed afterwards. Codec was set to HEVC. Command: `lumen live-check`.

- Build from before the fix: "RTSP: the Host does not offer the HEVC codec". Afterwards `serverinfo` says
  `SUNSHINE_SERVER_BUSY`.
- Fixed build: same error. Afterwards `serverinfo` says `SUNSHINE_SERVER_FREE`.
- Fixed build with the app already running: same error. The Host is still BUSY. The app was left alone.

## Spec review

It found that a Stream dropped before its first picture and started again forgot that the app was its own, and that
`/cancel` was sent only once. Both are fixed: `the_app_is_closed_when_the_stream_started_again_fails_too` (it stops
and starts the Stream by hand, not by a real drop) and `a_refused_cancel_is_sent_again`. The Live check was run again
on the final code, with the same results.

## Found on the way, not caused by this

A second try within about 10 s of a failed one says "RTSP: an encrypted RTSP message did not decrypt (wrong key or
damaged)". The old build does it too.

Sunshine keeps the first try's pending session, and its key, until its ping timeout. `session_raise` in
`ref/sunshine/src/rtsp.cpp` does not overwrite a pending one. After 15 s the pending session is gone.

Follow-up: B124.

## Limits

- When the `/launch` reply itself is lost or times out, lumen does not know whether the app started. So it closes
  nothing.
- When the network drops before the first picture so often that lumen stops starting the Stream again, the app stays
  open: the window ends that Stream, not the session.

## Not verified

- An Apollo Host, live. Its `/cancel` code was only read: it behaves the same. But it needs the launch permission,
  and the Apollo test host was not started.
- The alert and the Host list row in the window were not looked at. The live check runs without a window.
