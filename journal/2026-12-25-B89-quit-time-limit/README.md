# B89: quitting lumen has a time limit

## Outcome

Quitting waits at most 2 s for network tasks (`QUIT_LIMIT`). Before, it waited forever on a task that never yields.

## Cause

Dropping a plain tokio Runtime waits until every running task yields. Under Wine, a Stream's UDP receive task
spins once the Fake Host's port is closed. T140's journal explains the spin. It was not traced further here.

## Fix

New file crates/lumen-app/src/shell/net_runtime.rs. `NetRuntime` wraps the Runtime. Its `Drop` calls
`shutdown_timeout(QUIT_LIMIT)`. It is a `Drop`, so error paths out of `run_with` get it too. The shell uses it in
shell/mod.rs.

The spin itself is not fixed. It was only ever seen under Wine.

## Before the fix (fails on main)

- Test `quit_returns_within_limit` in crates/lumen-app/tests/lab.rs, run with `NetRuntime` as a bare wrapper with
  no `Drop`. That is main's behaviour, as main has no `NetRuntime` to call. It FAILED after 10 s: "quitting still
  waits for a task that never yields".
- main's own lumen.exe (commit 39d10bc, debug, x86_64-pc-windows-gnu, FFmpeg) under Wine: `lumen --lab`, a paired
  Sunshine Fake Host, Stream running, Fake Host turned off, Lab window closed. It was STILL RUNNING after 30 s, when
  the wait stopped. One lumen-net thread was at 44% CPU, and the windows were still on screen.

## After the fix

- The test passes. All 7 lab tests pass on Linux.
- After the spec review the test waits for `QUIT_LIMIT` plus 3 s (for a busy machine), not a fixed 10 s.
- Same Wine steps with this branch's lumen.exe: the same lumen-net spin before closing. The process ended 2.7 s after
  the close click. That includes the 0.3 s the app gives a Stream to stop.
- One run each.
- Picture: wine-host-off-fixed-build.png in this folder shows the fixed build after the Fake Host was turned off,
  before closing.

## How the Wine check was set up

As in the T140 journal, but the paired Fake Host was seeded by a throwaway example that called `Lab::add` with
`paired: true`. Its folder was copied to `%APPDATA%\lumen-lab\config`. So only 4 pointer actions were needed: move
the Lab window, click Host, untick On, close.

## Decisions

- 2 s: tasks normally end in milliseconds, and 2 s is short enough not to feel stuck.
- The windows stay on screen for at most 2 s, because the runtime is dropped before the window. The order was left
  as it was.

## Not verified

- Real Windows. The spin was never seen there.
- The lab test `a_host_added_paired_connects_straight_away_and_is_kept_in_the_labs_own_files` under Wine was not
  rerun. It runs on tokio's own test runtime, not `NetRuntime`, so expect it to still hang there.
