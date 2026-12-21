# T92: the tests find their samples at run time, not only by the compiled path

Done: `decode_sample`, `fallback_log` and `decoded_frames` read their samples at run time. A reused target folder with binaries from a deleted folder now runs.

## What was done

- `crates/lumen-decode/tests/decode_sample.rs`, `crates/lumen-decode/tests/fallback_log.rs`, `crates/lumen-render/tests/decoded_frames.rs`: `fixture()` reads `CARGO_MANIFEST_DIR` at run time, and falls back to the path compiled in with `env!("CARGO_MANIFEST_DIR")` when it is unset (a binary run by hand).

## Problem

- The three tests read their samples through `env!("CARGO_MANIFEST_DIR")`, a path baked in at compile time. A runner worktree whose target folder held binaries built in a since-deleted folder failed.

## Decisions

- The few lines are repeated in the three files, not put in a shared helper, since they are three separate test binaries in two crates.

## Checked

- Built the three binaries from a copy of the repo in another folder, then renamed that folder away. With `CARGO_MANIFEST_DIR` unset they failed with "No such file or directory" on the old path (the original fault). With it set to this checkout's crate folder, all passed (5, 1 and 2 tests).
- `cargo test --locked --workspace`: passed (exit 0, no failures).

## Not verified

- None.

## Same fault elsewhere, not changed here

- `crates/lumen-proto/src/http.rs` (const `FIXTURES`, line 792): the unit tests use the compiled path only. Filed as the follow-up task T101.
- `crates/lumen-decode/tests/mediacodec_sample.rs` also uses the compiled path, but it already has a `LUMEN_FIXTURES` run-time override and runs on Android only, so it was left.
