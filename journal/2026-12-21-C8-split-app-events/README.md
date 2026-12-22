# C8: split shell/app_events.rs

Done: the `ApplicationHandler` impl stays in `app_events.rs` as one-line delegations. Bodies moved unchanged into
inherent methods on `LumenApp`: `window_open.rs` (resumed, suspended), `window_events.rs` (window_event),
`user_events.rs` (user_event, device_event), `idle_wait.rs` (about_to_wait). `exiting` stayed.

Plan: B74 now names window_open.rs + gpu.rs; B73 names window_events.rs + idle_wait.rs instead of app_events.rs.
B71 is already ticked. `plan edit` replaces the whole text, so B73's "(still broken after B38b ...)" tail went with it.

Checked: `cargo check -p lumen-app` passes.

**Not verified**: none (the full gate runs in `done`).
