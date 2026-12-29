# B140: on macOS, lumen.app started from Finder lists no Tailscale computers

Outcome: lookup fixed and unit-tested on Linux; not yet run on a Mac.

## Cause

B86's findings on the MacBook: a lumen started from Finder has no `tailscale` on its PATH. The Mac app gives no
LocalAPI socket. Only /Applications/Tailscale.app is there. The failure is logged at debug level only, so nothing
shows.

## Reproduced (before the fix)

The tests ran against main's lookup, which only tries `tailscale` from the PATH. That lookup sits behind a new
function, `tailscale_cli_status(clis)`, so that a test can pass its own list. `cargo test -p lumen-proto --test discover`
gave 9 passed, 2 failed:

    macos_also_tries_the_tailscale_app: left: ["tailscale"], right: ["tailscale", "/Applications/Tailscale.app/Contents/MacOS/Tailscale"]
    a_missing_tailscale_cli_falls_back_to_the_app: called `Result::unwrap()` on an `Err` value: "No such file or directory (os error 2)"

This is the check the task names. It is not the empty Found nearby list on the Mac itself.

## Fix

In crates/lumen-proto/src/discover.rs:

- `tailscale_clis(os)` gives the CLIs to try. On macOS: the PATH one, then the app's.
- `tailscale_cli_status` tries each in order and moves on after any failure. The error names each CLI and why it
  failed.
- It picks by OS name at run time, so there is no new cfg arm.
- `TAILSCALE_BE_CLI=1` is set for the CLI. Tailscale issue 7140
  (https://github.com/tailscale/tailscale/issues/7140) reports that without it, the app's binary, started by a launch
  agent and not from a shell, opens another copy of the app and never answers. The path alone would therefore
  probably not have worked from Finder.
- The fake CLI, tests/fixtures/fake-tailscale-app.sh, fails when the variable is missing.

After: the same command gives 11 passed. `cargo check -p lumen-proto` passes for x86_64-pc-windows-gnu,
aarch64-apple-darwin, aarch64-apple-ios and aarch64-linux-android.

## Known from Tailscale's issues, not checked here

- https://github.com/tailscale/tailscale/issues/22894: since 1.106.3 the standalone app's CLI only works for users in
  the admin group. Another user still gets no Tailscale computers.
- https://github.com/tailscale/tailscale/issues/23420: a `serve status --json` call through the app's binary saves and
  removes a VPN configuration each time. Whether `status --json` does too is not known. lumen asks once per look at the
  Host list. After a Stream, that repeats every 5 s until the Host answers.

## Not verified

- The run on a Mac: lumen.app started from Finder, with the Tailscale app on, lists the Tailscale computers under
  Found nearby.
- Tried `ssh mba` on 2026-12-29: the connection timed out. B86 keeps this run.
