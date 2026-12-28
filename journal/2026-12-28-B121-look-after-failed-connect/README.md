# B121: a Host the connect could not reach stays online until Look again

## What was reported

A connect to a Host that was off left its row online: the green dot stayed and there was no Wake button. The alert
said "Cannot Connect to lumen-test-host" (Connection reset by peer). The row stayed online until Look again was pressed.

## Why it happens

`on_connected` in shell/host_list.rs showed the alert only for `ConnectError::Other`. No look for Hosts followed, so
a Host that was unreachable during the connect stayed online in the Host list.

## Why B95's check missed it

B95 (and B45) look again after a Stream ends. This connect never reached a Stream, so `on_stream_end` is never
called and B95's fix does not run.

## Reproduced before the fix

On main (03cdf764), the live check failed:

- `scripts/app-user.sh start`, `host stop`, then click the row.
- The alert "Cannot Connect to lumen-test-host" (Connection reset by peer) came up. Cancel.
- 12 s later the row still had the green dot and "Added by address", and no Wake.

The two offline tests do not compile on main, since they call the new method. The live check is the failing check there.

## Fix

- `LookAgain::on_connect_failed` in shell/look_again.rs, called by `look_after_failed_connect` in shell/host_list.rs.
- One look at once, then one every 5 s until the Host answers.
- The looks go on under the alert and pause during a new connect.
- If a look was already running, a new one follows it. The old look's answers do not end the looks, since they may be
  from before the Host went off.
- A connect that fails after a Stream began being set up already went through `on_stream_end`, unchanged.
- A Host that answered but refused (another error) gets just the one look.

## Tests

- tests/host_look_again.rs: `a_host_a_connect_could_not_reach_shows_offline_and_online_again_by_itself` and
  `an_old_answer_does_not_end_the_looks_after_a_failed_connect`.
- Unit test in look_again.rs: `a_failed_connect_starts_no_second_wait`.
- host_look_again (6) and the look_again unit tests (14) pass.

## Not done

- A connect the person cancels while it still waits (before it fails) starts no look. The task asks only for a
  failed connect.

## After the fix

The same live check passes, with no press of Look again (after-fix.png, left to right):

- One Stream first, ended with Ctrl+Alt+Shift+Q; then `host stop`. 7 s later the row still has its green dot.
- Click the row: the alert comes up, and the row behind it already reads "Offline · can be woken" with Wake.
- Cancel: the row stays that way. `host start`: the row is online again within 12 s.

Straight after `start`, with no Stream before, the row turns "Offline" and online again too, but offers no Wake: lumen
learns a Host's MAC only from a connect that worked (`remember_mac`), and app-user.sh pairs a fresh Client. Look again
would show the same there. R69 had streamed first, so it saw Wake.

**Not verified**

- Phones and Windows/macOS by hand. The code is shared, with no platform cfg.
- The full workspace gate, which runs at the merge.
