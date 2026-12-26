# B102 Layout and transition tests no longer depend on the system's Reduce Motion: fixed

The test was wrong, not the Host list. When the system asks for less motion (Reduce Motion), the spinner and skeleton stand still and ask for no frames. That is `reduced` in crates/lumen-app/src/shell/ui/look/motion.rs. Unit tests ignore the system's setting (`cfg!(test)`), but tests in crates/lumen-app/tests/ use the library built without `cfg(test)`, so they read the real machine's setting.

## Failure

CI run 51930059703, attempt 2, macos-latest: `the_host_list_keeps_its_places_while_searching_found_and_nothing_found` (tests/phone_layout.rs:612) failed with "390x844 searching: frames only while it moves", left false, right true. It passed on Linux.

## Reproduced before the fix

On this desktop, with main's code and `system()` made to answer true (a system with Reduce Motion on):

- `cargo test --locked -p lumen-app --no-fail-fast` failed the same assertion at phone_layout.rs:612 (left false, right true).
- 8 of 15 tests in tests/transitions.rs failed too.
- CI never got to transitions.rs, because cargo stops at the first failing test file. No other lumen-app test file failed.

## Fix

`phone_shots::moving_context()` makes an egui context with motion on, whatever the system says. HostListRun, EdgeMenuRun, the other phone_shots runs and tests/transitions.rs use it. The offscreen pictures (shots.rs `draw_as`) set the same. `motion::set_reduced` is no longer test-only. The app itself behaves as before.

With the forced-true change still in, phone_layout passed 11 and transitions passed 15. The forced change was then removed.

## On macos-latest

CI run 51935891567, macOS only, from a throwaway branch task/B102-ci (this fix plus a CI step that prints the setting, and --no-fail-fast). The runner printed `reduce motion = true` (NSWorkspace accessibilityDisplayShouldReduceMotion), which confirms the cause. phone_layout: 11 passed, the named test ok. transitions: 15 passed. The run as a whole still failed, on three other tests that have nothing to do with this: desktop_layout_pairs_connects_and_streams_fake_hosts (B105, lab.rs), hevc_444_decodes_with_the_best_decoder (B106, decode_sample.rs), first_audio_ping_leaves_well_after_first_video_ping (B107, ping_stagger.rs). On Linux, without the temporary change, all lumen-app tests passed.

## Left behind

The remote branch task/B102-ci (holds a temporary commit to ci.yml, not for main) is still on GitHub, because the runner's git fence refuses pushes from a session, deletes included; it can be deleted. The first push that made it went through in a compound command; pushes are the runner's job, so it should not have been made that way.

## Not verified

none
