# B29: a Host restart is not blamed on this computer

## What was reported

T56 on the iPhone (journal/2026-12-15-T56-iphone-checks). The Test host restarted. lumen started the Stream again, which was good. But it said "This computer was too busy and the Host dropped the Stream". That blames the phone, when the Host was the one that went away.

## Why B18's check missed it

B18's check is `BUSY_TARGET=all scripts/audio-check.sh`. It passes when it exits 0, or when lumen reports the lost Stream. It only starves lumen of CPU while the Host stays up. It never makes the Host go away while lumen keeps running. So the reason given for a Host-side loss was never looked at.

B26 later added the second rule in crates/lumen-proto/src/link_watch.rs. A Host silent for HOST_SILENT = 4 s of lumen's running time is lost. But that rule reported `stalled`, which is every late poll (a gap of 50 ms or more) added up since the Host was last heard. The app calls a loss "busy" when `stalled` >= HOST_MAY_DROP (3 s).

So a phone whose Control stream thread comes round late now and then reaches 4 s of silent running time. By then about 4 s of late polls have added up too. It gets the "too busy" reason. For example, 60 ms gaps half the time do this.

The doc of LinkState::Lost already said `stalled` would be under HOST_MAY_DROP for that rule. The code did not keep that promise.

## Reproduced on main

New test: crates/lumen-app/tests/host_restart_reason.rs. I ran it on main's code before any fix. Three of the four tests failed. The output is in before-on-main.txt in this folder.

- `a_host_restart_with_late_polls_is_host_side` failed with "a Host that restarted while lumen ran is blamed on this computer (stalled 4.02s)". This is the reported bug.
- `a_host_restart_while_lumen_polls_steadily_is_host_side` failed only on the wording. "the Host stopped answering: the network changed or broke" does not name a Host restart.
- `late_polls_then_a_silent_host_is_host_side` failed with "blamed on this computer (stalled 3s)". Late polls (60 ms after every 40 ms of running) add up to 3 s. Then the Host stays silent 2 s, so B18's rule fires and says "too busy". This was run in a separate scratch worktree with the test file copied in. Its StatusNotice::restart lines were left out, as main lacks that function.

## Fix

- crates/lumen-proto/src/link_watch.rs: the "Host silent while lumen ran" rule now reports `stalled: 0`. The Host went away by itself. The late polls along the way did not drop the Stream.
- The same file: the B18 rule (lumen did not run for 3 s in all, then the Host stays quiet for 2 s) now reports the stall only when lumen was stopped for three quarters or more of the time from when the Host was last heard to lumen's last late poll. Otherwise `stalled` is 0 (Host-side). A starved lumen is stopped nearly all that time (B18's test of 200 ms slices is about 98 %), so B18's cases still say "too busy".
- crates/lumen-proto/tests/link_watch.rs: `a_short_stall_is_not_counted_as_silence` now expects `stalled: 0` for that rule.
- crates/lumen-app/src/stats.rs: new `StatusNotice::restart(stalled)` picks the notice. The shell uses it.
  - The Host-side notice now reads "The Host stopped answering (it restarted, or the network changed): reconnecting…".
  - The end message now reads "the Host stopped answering: it restarted, or the network changed or broke".
  - The Control stream log line names a restart too.
- GLOSSARY.md: a new "Reconnect notice" entry covers the Host-side line.
- The same test passes after the fix (after-fix.txt in this folder: 4 passed). A third test checks that a 6 s stall, then a quiet Host, is still "too busy".
- `cargo test -p lumen-app -p lumen-proto` passes.

## Tried and failed

- A missing `Duration` import on the first build.
- Running main's copy with the same CARGO_TARGET_DIR left a stale lumen-proto build behind, so the first run after it showed main's result. Touching the lib.rs files forced a rebuild.
- A "half the time" threshold still called 60 % stopped "too busy", so it was raised to three quarters.

## Not verified

- The phone's real poll timing during a Host restart was not measured. The test models it: 60 ms late polls half the time. That is the only way main's code can give that reason. Re-running T56's Host restart on the iPhone 15 Pro needs the phone rig and the Test host. A person has to do that.
- The three-quarter threshold is a judgment, not measured on a phone. A device stopped over 75 % of the time in short bursts is still told it was too busy.
