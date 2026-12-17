# R32 trackpad long press then drag

## Finding
lumen-input is not at fault in its logic. Trackpad::moved_finger calls check_long_press before the slop test, so Began at 0, no tick, Moved past slop at >=500 ms gives ButtonDown then the move. Unit test long_press_then_first_move_past_slop_drags_without_tick (touch.rs) and app test long_press_holds_the_button_for_a_drag pass; ran cargo test -p lumen-input long_press: ok.

The one input lumen does not control is time: shell/touch.rs stamps each winit touch with Instant::now() when the shell handles it (now_ms), not the OS touch timestamp. The symptom (moves reach the Host, no press) means start_ms to the first Moved was under 500 ms as lumen saw it. A still long press works because the tick or the Ended time then carries the hold. So the likely cause is Began and Moved reaching the shell close together (the rig, or winit/iOS delivering them in one batch), not the recogniser. Not proven.

## Next
Filed a low T task to log touch phase and time_ms in shell/touch.rs, then a person runs the rig once. If Began and Moved arrive a hold apart, lumen is at fault and a B task follows; if they arrive together, use the OS timestamp or note the rig limit.

## Not verified
- Real iPhone behaviour: needs the phone and a build with the log, which this research task may not add (no code changes). Rig run left for the follow-up task.
