# C4: split lumen-app's shell/mod.rs by area (2026-12-21)

Done: `crates/lumen-app/src/shell/mod.rs` (2125 lines) is split by area with no behaviour change, so open tasks stop waiting on one file.

## What was done

- `mod.rs` keeps the app state: UserEvent, Streaming, Screen, LumenApp and run.
- New files in `crates/lumen-app/src/shell/`: app_events, host_list, stream, portrait_mode, frames, draw, stream_input, input_grab, actions, phone_keys, clipboard_sync.
- Lines moved unchanged, except for pub(super), imports and rustfmt re-wraps. Six bits became methods: toggle_portrait, on_discovered, on_paired, on_woke, on_connected and take_soft_keyboard.
- A comment in `crates/lumen-app/tests/link_change.rs` now points to shell/stream.rs.
- Narrowed the files of open tasks B37, B38, B38a, B38b, B39, F60a, F61, F63, F64d and F65d with `plan edit`. F64d and F65d still list mod.rs, because they add modules that must be declared there.

## Decisions

- mod.rs had no test module, so no test moved.

## What failed on the way

- `cargo fmt -p lumen-app` also reformatted files outside the task. Those were restored.

## Checked

- Two one-off scripts, kept in the session scratchpad and not committed: one cut the files by line ranges; the other compared old and new code lines. The only differences are the method wrappers, mod lines and re-wraps.
- `cargo clippy -p lumen-app --all-targets`: clean.
- `scripts/check-targets.sh`: no errors or warnings. It runs `cargo check` only (no build, link or run) for the host, aarch64-apple-ios, aarch64-linux-android, x86_64-pc-windows-gnu and aarch64-apple-darwin.
- Test gate: `cargo test --locked --workspace` passed.
- Spec review: no behaviour change found. It noted a stale line reference in B37, now covered by a `plan note`.

## Not verified

- No live Stream or window was run after the split. The change is a code move, covered by compile and the offline tests.
- Android and iOS are type-checked only, through `cargo check`. Neither was built or linked.
