# B47: a Host freeze longer than about 9 s no longer ends the Stream

## What was reported

Finding X3 in docs/research/app-use-verdicts.md. After a Host freeze longer than about 9 s, the Stream ends with "launch: the Host refused the request: 400 An app is already running on this host". lumen does not resume it.

"Still broken after B26" in the task line: B26 fixed a link change, another cause. Its check (tests/link_change.rs) only looks at the Control stream and at the decision to restart. It never sends serverinfo, /launch or /resume, so it could not see this. B47 does not follow up on B26.

## Why it happens

session.rs `launch()` asked for a fresh serverinfo once, with a 5 s timeout. When that failed, it used the serverinfo from connect time, which says no app runs. So it sent /launch. The Host refused, because the app was still running.

## Reproduced before the fix

On main (229c21c), two ways.

1. Offline. The new tests in crates/lumen-app/tests/stream_restart.rs, with a new mock Host (tests/mock_host/mod.rs: pinned HTTPS, plain RTSP, ENet Control stream, no video). `cargo test --locked -p lumen-app --test stream_restart` failed 5 of the 6 new tests. The one that plays the reported freeze is a_host_that_answers_after_a_freeze_gets_a_resume ... FAILED: "got Ended(Err("launch: the Host refused the request: 400 An app is already running on this host")) after ["/serverinfo", "/launch"]". The sixth, no app running gets a /launch, passed as it should.
2. Live. The Test host (container lumen-test-host-b47, port 60689) was frozen with `docker pause` for 27 s, about 6 s into a Live check. The check printed "live-check FAILED: the Stream was lost after 33.3 s: launch: the Host refused the request: 400 An app is already running on this host".

## Fix

- New file crates/lumen-app/src/launch_or_resume.rs.
  - `app_runs` asks serverinfo again, 250 ms after each failure, for up to about 30 s (BACK_WITHIN, the same wait B46 gives a stopped Host; the last request may run up to 5 s past it). The connect-time answer is not used for this any more.
  - A Host that refuses the question (for example, the Client is no longer paired) ends the Stream at once, with its reason.
  - `launch_or_resume` sends /resume when an app runs, and /launch otherwise. When /launch is refused with "already running", it sends /resume.
- session.rs: ending the Stream while lumen waits for that answer now ends it at once, and nothing starts on the Host. Before, the end was only read after the setup. This was needed because the wait can now be 30 s.

## Checks after the fix

- Offline: the same test command, 15 pass.
- Live: the same 27 s freeze. Four serverinfo timeouts were logged, then the Stream resumed about 23 s after it was lost, at 60 fps to the end. The check printed "live-check OK ... started again 1 time(s)".
- The real app window (private headless sway, `lumen connect`), same 27 s freeze: the Reconnect notice shows while the Host is frozen, the picture runs again within 3 s of the Host's return, and the notice is gone 8 s later. In window.png, top to bottom: before, frozen, back, later (the clock shows that the picture runs).

## Limits and choices

- A Host that stays frozen for more than about 30 s after the Stream is lost still ends the Stream. It now ends with "serverinfo: the Host did not answer within 5s".
- The first connect waits the same way if the Host goes silent just after it answered.
- Input sent during the wait is dropped, not queued, because there is no Stream to take it.
- The tests take about 9 s. One waits out the real 5 s request timeout, and RSA keys are made in a debug build.

## Not verified

- Apollo live. Only its source was read: the same refusal text and code 400. Its VM is for a person, per AGENTS.md.
- Phones.
