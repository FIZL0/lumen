# B124: a second connect right after a failed one waits for the Host, then works

A connect right after a failed one used to fail with "RTSP: an encrypted RTSP message did not decrypt (wrong key or
damaged)". Now the Client waits for the Host to let go of the first try's Held session, then connects. The person can
end the wait.

## Cause

Sunshine and Apollo keep the pending session of a connect that never became a Stream. They keep it until the ping
timeout, 10 s by default. `session_raise` in `ref/sunshine/src/rtsp.cpp` silently ignores a new `/launch` or `/resume`
while that session is pending. The HTTP answer is still 200, so the Client does not notice.

RTSP is then answered with the first try's key. The Client's reply uses the new key, so it does not decrypt. After the
timeout the Host has no session at all, and it closes RTSP connections it has not read. So waiting alone is not
enough. The new key must be given again with `/resume`.

## What changed

- `crates/lumen-app/src/held_session.rs` (new): `HeldSession` decides for each RTSP error. It says one of three things:
  try RTSP again, send `/resume` first, or this is not a Held session, or the wait is over. It checks every 500 ms, for
  at most 15 s.
- `crates/lumen-app/src/session.rs`: `launch()` uses `HeldSession`. The person can end the Stream during the wait.
- The wait comes before the 4:4:4 to 4:2:0 fallback. Otherwise a Held session would count as the Host refusing 4:4:4,
  and the retry would lose 4:4:4.
- `crates/lumen-app/tests/retry_after_failed_connect.rs` (new): the tests, on the mock Host. The mock Host can now
  encrypt RTSP and hold a pending session, in `crates/lumen-app/tests/mock_host/pending.rs`.
- 4 unit tests in `held_session.rs`.

## Decisions

- Wait, rather than reuse the first try's key. Reuse would not help when another process or another Client holds the
  session. And it would seal different messages with the same AES-GCM key and nonce.
- Poll RTSP, not `/resume`. Each `/resume` makes Sunshine probe its encoders again.

## Checked

Failing on main's code, before the fix: `cargo test -p lumen-app --test retry_after_failed_connect` failed 3 of 3. Each
failed with "RTSP: an encrypted RTSP message did not decrypt (wrong key or damaged)":

- `a_second_try_works_once_the_host_lets_go_of_the_first`
- `a_second_try_keeps_its_chroma`
- `the_person_can_end_the_wait`

After the fix all 3 pass. So do `failed_connect_app`, `stream_restart`, `stop_app`, `chroma_fallback`,
`media_port_closed` and the lib tests. `scripts/check-targets.sh` passes.

Live check on a Test host (Sunshine, software encoder, no HEVC). It ran in its own container on port 58189, removed
afterwards. `lumen live-check` ran back to back, three tries:

| Try                    | Before                                  | After                                                              |
|------------------------|-----------------------------------------|--------------------------------------------------------------------|
| 1. Codec HEVC          | the Host does not offer the HEVC codec  | same                                                               |
| 2. HEVC again at once  | did not decrypt                         | the Host does not offer the HEVC codec, after 11 s (the true reason) |
| 3. H.264 at once       | did not decrypt                         | streams: 127 frames, 15 s in all, with 4 s of Stream               |

## Spec review

It found a race: the Host can let go just after it ignored the new `/launch`, before the first RTSP message. Then the
connection is closed unread and the connect failed. Fixed: lumen sends one `/resume` then
(`a_second_try_works_when_the_host_lets_go_at_once`, added after the fix).

The task's "still broken after B20" was added automatically. B20 is about an Android decoder that dies, so its check
never touched RTSP and could not have caught this.

## Limits

- The second try takes up to about 10 s longer. The connecting screen shows meanwhile.
- A Host with a ping timeout set above 15 s still fails with the old message.

## Found on the way, not caused by this

Within one connect, lumen restarts the RTSP sequence number at 0 with the same key when it asks again. That happens when
4:4:4 is refused and then 4:2:0 is asked. This change did not cause it. Filed as B125.

## Not verified

- Apollo, live. Its `rtsp.cpp` has the same `session_raise` code, but it was only read. The Apollo test host was not
  started.
- The connecting screen during the wait was not looked at. The Live check has no window.
