# B79 Paste as typing, paced

Result: fixed. Reproduced on main (4 of 6 runs lost text, each with SYN_DROPPED), and 10 of 10 runs pass with the fix, none with SYN_DROPPED.

## The bug

Paste as typing sent all of a paste's key packets at once. The text in T118 is 179 bytes, which is 456 key packets. Sunshine wrote them to its uinput keyboard in the same millisecond. The kernel's evdev buffer filled before the Host's compositor read it, so it dropped events (SYN_DROPPED), and runs of characters were lost. T118 found it.

## The fix

`crates/lumen-app/src/clipboard.rs` gets `TypingPace`. It is a queue with no IO. It releases `TYPING_BATCH` = 2 key packets every `TYPING_EVERY` = 2 ms. That is about one character per 2 ms. The 179-byte text takes about half a second. A paste at the 16 KiB limit takes tens of seconds.

- Other input sent while typed packets wait goes behind them, so the order is kept. It is not paced itself: it goes out with the batch before it. (The spec review found that the first version drained other input at the typing pace too, so mouse motion during a long paste would have lagged behind; fixed, and tested by `input_held_behind_a_paste_is_not_paced_itself`. 3 more live runs after the fix: all PASS, no SYN_DROPPED.)
- A second paste waits for the first.
- `crates/lumen-app/src/session.rs` gets `Command::Type` and `Session::type_packets`. The session task sends each batch on a tokio `sleep_until` timer in its select loop.
- `crates/lumen-app/src/shell/actions.rs` sends Paste as typing's packets through `type_packets`. Before, it sent them one by one with `send_input`.
- The ENet thread polls every 1 ms. The pace is not bunched up again there.

Why 2 per 2 ms: the brief said "a few keys per millisecond". One key press plus its release every 2 ms keeps each burst to a handful of evdev events. That is far under the evdev buffer (64 events or so), even when the compositor is slow for a few ms. It was not tuned further. It passed 10 of 10 at the first try.

## Before and after

Both runs use the nested Host check, `NESTED_HOST_LOG_LEVEL=debug scripts/nested-host/window-check.sh`. It types the text from lumen's window with its Key combo, and then compares the text.

The before run used a separate detached worktree of main (fc166e6). Its binary had none of the fix. The first release build in the task worktree had picked up edits in the middle of the build, so it was not used as the baseline. The command used `NESTED_HOST_LUMEN=<main binary>`.

- Before (main): 6 runs. Runs 1, 2, 3 and 5 FAIL, with 2, 1, 2 and 2 SYN_DROPPED lines. Runs 4 and 6 PASS with none. Sunshine got all 462 key packets in every run. Files: `before-main.txt` (one line per run), `before-run-1-output.txt` (a failing run's full output).
- After (fix, `target/release/lumen`): 10 runs. All PASS, with 0 SYN_DROPPED lines and 462 key packets each. Files: `after-fix.txt` (one line per run), `after-run-1-output.txt` (run 1's full output).

Sunshine logged 462 key packets in every run. So lumen sent them all, and the loss happened on the Host.

## Tests

`crates/lumen-app/tests/clipboard.rs` adds four tests:

- `a_long_paste_is_sent_a_few_keys_at_a_time`: T118's 179-byte text. All packets come in order, never more than one batch at a time, batches at least `TYPING_EVERY` apart, and under 1 s overall.
- `input_sent_during_a_paste_goes_after_it`
- `a_second_paste_waits_for_the_first`
- `input_held_behind_a_paste_is_not_paced_itself`

`cargo test -p lumen-app --test clipboard` passes 25 tests. Clippy on lumen-app shows no warning in the changed files.

These unit tests use the new API, so they cannot run on main. The before and after proof is the nested-host check.

## Not changed

`cargo fmt --check` is not clean for the crate on main either. Some of the failures are in other files. Others are lines in `session.rs` and `tests/clipboard.rs` that were already there. The new code was not reformatted, so the merge stays clean.

Soft keyboard text on phones is still sent unpaced (`commit_text`). It types a few characters at a time, so it is not the same burst. It was not changed.

## Not verified

- A real Linux Host on another machine. The T490 was not used. The nested Host on this desktop is the check the brief names.
- Apollo on Windows.
- Paste as typing on phones. It is the same code path, but it was not run on a device.

## What failed on the way

An accidental waiting command with no pid (a `tail --pid` on pid 1) was left. It ends by its own 30-minute timeout. It is harmless.

## Files

- `before-main.txt`: the six baseline runs, one line each.
- `before-run-1-output.txt`: a failing baseline run, with the grab lines, the two SYN_DROPPED lines and the diff.
- `after-fix.txt`: the ten fixed runs, one line each.
- `after-run-1-output.txt`: a passing fixed run, with no SYN_DROPPED line and PASS.
