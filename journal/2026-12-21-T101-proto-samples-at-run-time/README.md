# T101: the lumen-proto unit tests find their samples at run time, not only by the compiled path

Done: `fixture()` in `crates/lumen-proto/src/http.rs` reads its samples at run time. A reused target folder with a test binary from a deleted folder now runs.

## What was done

- `crates/lumen-proto/src/http.rs`: the unit tests' `fixture()` reads `CARGO_MANIFEST_DIR` at run time, and falls back to the path compiled in with `env!("CARGO_MANIFEST_DIR")` when it is unset. The `FIXTURES` const is gone. A failed read now names the path it tried.

## Problem

- The `FIXTURES` const was built from `env!("CARGO_MANIFEST_DIR")` at compile time, the same fault T92 fixed in three other test binaries. A reused target folder could hold a binary built in a folder that no longer exists.

## Decisions

- The same fix as T92, kept to this one file.

## Checked

- Built the lumen-proto unit test binary from a copy of the repo with this change, in a scratch folder, then renamed that folder away. With `CARGO_MANIFEST_DIR` unset, 5 tests failed with "No such file or directory" on the old path, so the compiled path is really gone.
- With `CARGO_MANIFEST_DIR` set to this checkout's `crates/lumen-proto`, all 40 tests passed.
- `cargo test --locked --workspace`, run as three parts side by side (unit, integration, doc): 814 passed, 0 failed,
  10 ignored.

## Not verified

- None.
