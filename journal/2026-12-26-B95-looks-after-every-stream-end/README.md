# B95: the Host list looks again after every Stream ends

## What was reported

On an iPhone, 2026-12-26 at 00:25, the person ended a Stream. Sunshine hung on session end:
CLIENT DISCONNECTED at 00:24:35, then "Hang detected! Session failed to terminate in 10 seconds" at 00:24:45. It
dumped core and started again at 00:25:09. The Host's row stayed Offline until Look again was pressed.

## Why it happens

shell/stream.rs `on_session_event` asked for more looks only when the Stream ended with an error. A Stream the person
ended got the one look in `end_stream`. A Host that was still off for that look stayed Offline.

## Why B45's check missed it

B45 covered only a Stream lost with an error: the Test host was killed mid-Stream, with no End Stream. B45 chose
"a Stream the person ended starts no looks" on purpose, and had a test asserting it
(a_stream_the_person_ended_starts_no_looks, now removed). That test's helper also held its own copy of the window's
condition. So the test and the window agreed on the wrong rule.

## Reproduced before the fix

On main (326f87b), both checks FAILED:

- The offline test a_host_gone_after_the_person_ended_the_stream_shows_online_by_itself_once_back in
  crates/lumen-app/tests/host_look_again.rs: "lumen stopped looking for the Host, left: Stop, right: Later".
- The real app window on this desktop (scripts/app-user.sh, headless sway, Sunshine Test host): a Stream was open and
  the Test host was killed (docker kill). End Stream's Key combo (Ctrl+Alt+Shift+Q) was sent at once. About 38 s after
  the kill the Test host was started again (docker start). 15 s after it answered serverinfo, the row still said
  "Offline · can be woken" with a Wake button. Picture: before-main.png.

## Fix

- `LookAgain::on_stream_lost` is now `on_stream_end`. It takes what follows the Stream (`AfterStream`) and decides:
  more looks for every end, with an error or without one; none when the Stream starts again.
- The window calls it for every end: an error, the person's End Stream, a Host that forgot lumen, and Cancel while the
  Stream is being set up (`cancel_connect` in host_list.rs).
- The tests make the same two calls as the window (`StreamRestarts::after`, then `on_stream_end`), with no condition
  of their own. A first version called it from `end_stream` with no input; the spec review found that the tests would
  then not notice the old condition in the window. With the old rule put back inside `on_stream_end`, the new test
  fails: "lumen stopped looking for the Host, left: Stop, right: Later".

## Choices

- The number of looks is not limited, as in B45. A computer the person turns off right after ending the Stream is
  looked for every 5 s while the Host list is open, until it answers or is forgotten.
- In that case the message after Wake also says "It shows as on here once it has started."

## Known limit

Looks stop once the Host answers. So a Host that answers the first look and then crashes gets no more looks. Its row
keeps saying online until the next look.

## Offline check

crates/lumen-app/tests/host_look_again.rs:

- a_host_gone_after_the_person_ended_the_stream_shows_online_by_itself_once_back now passes.
- a_host_that_answers_the_first_look_after_a_stream_gets_no_more_looks passes, for a clean end and an error end.
  It also passes on the old code. It guards the limit; it does not prove the fix.
- That the window calls on_stream_end is covered by the live check only, not by an offline test.

## Live check after the fix

Same real app window and Test host, with the fix. 15 s after the Host answered, the row was online, with no Wake
button and no press of Look again. Picture: after.png.

## Not verified

- The iPhone itself. The code is shared and has no cfg, but the live check ran on the Linux desktop:
  another task held the phone (owl-F4) and another the iOS Simulator (B93). The change is not worth holding for them.
- A real Sunshine hang and core dump. The Test host was killed instead.
- macOS, Windows and Android.
