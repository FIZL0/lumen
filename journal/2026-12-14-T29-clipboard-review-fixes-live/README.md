# T29: run T26's spec-review fixes live

Date: 2026-12-14. Branch `task/T29`.

T29 was to run the check T26 skipped: its spec-review fixes in `crates/lumen-proto/examples/clipboard_live.rs`, run
against a live Apollo Host. The fixes are:

- the Opus decode error count in the printed counts line,
- a limit of 16 sends (`FULL_RETRIES`) to a full video decoder, where it looped with no limit before,
- disconnecting the control stream when video or audio setup (`Media::start`) fails.

## What was done

- Read T26's journal and the example. All three fixes are off the passing path: the error count only prints, the
  retry limit only matters when the decoder stays full, and the disconnect only runs when media setup fails. T26's
  passing runs (before the fixes) went through none of them except the printed line.
- Built and linted the example on the current main: `cargo clippy --locked -p lumen-proto --example clipboard_live
  -- -D warnings`: passed with no warnings.
- No code was changed.

## Why the live run was not done

- The only Apollo Host here is the `windows-vm` container. AGENTS.md says agents never start it, and a check that
  needs Apollo is left for a person.
- The Sunshine test host (`scripts/test-host`) cannot stand in: it has no `/actions/clipboard` endpoint. The example
  fails at step 1 (clipboard get with no Stream) before it starts a Stream.

## Not verified

1. The three fixes, run against a live Apollo Host. Needs a person to run the example as in `docs/test-host.md`
   ("Apollo in the Windows VM", with VB-CABLE for audio):
   `cargo run -p lumen-proto --example clipboard_live -- <host> 47989 <pairing-dir> [<PIN>]`. Expect `clipboard_live:
   OK` and the printed counts line ending in `audio: ... 0 errors`. The retry limit and the disconnect on media failure
   are error paths a normal run does not reach.
