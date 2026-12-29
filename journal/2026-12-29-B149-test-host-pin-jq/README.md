# B149: the Pairing PIN on command lines in the Test host and nested Host scripts

Date: 2026-12-29. Branch `task/B149`. Found in B142.

Result: fixed in `scripts/test-host/pin.sh`, `scripts/nested-host/check.sh` and `scripts/nested-host/window-check.sh`.
The Pairing PIN no longer goes on any jq or curl command line.

## Question

B142 fixed the same leak in `foundation.sh`. Three more scripts did the same thing. `pin.sh` gave jq the PIN with
`--arg pin`, so the process list showed it for a moment. The JSON body that held the PIN was then given to curl with
`-d "$body"`. That is the same leak again. So passing the PIN through jq's environment alone would not have been
enough.

## Reproduced

Before the fix, on main's unchanged `pin.sh`, a new test failed. The test is
`pin_sh_keeps_the_pin_off_every_command_line` in `crates/lumen-app/tests/test_host_secrets.rs`. Result: 0 passed,
1 failed, with "the PIN is on a command line". The two lines it caught were:

- `jq env:[ ] -nc --arg pin 4821 --arg name lumen-live-check --arg id 7 ...`
- `curl ... -d {"pin":"4821"} https://127.0.0.1:2/api/pin`

4821 is a made-up PIN. The test copies `pin.sh` to a temp folder beside a made-up `state/`, because the script reads
`state/` beside itself. The jq and curl there are stand-ins that write down their arguments.

## The fix

- The PIN is set in `TEST_HOST_PIN` (`pin.sh`) or `NESTED_HOST_PIN` (the two nested scripts). It is set for that one
  jq call only, and jq reads it as `env.X`.
- jq's output is piped to curl with `--data-binary @-`. The body is never a command-line argument.

## After the fix

- The test passes 1 of 1, with and without a device name. It also checks that the PIN reaches curl's stdin.
- With the real jq, the old and new `pin.sh` give the same body. This holds with and without a pairing id, and with a
  quote in the name.
- A grep under `scripts/` finds no jq `--arg` with the PIN, and no curl data argument with it.
- `bash -n` passed on all three scripts.

## Live checks

These were run here, on this desktop.

1. Test host up, and `stream_live` paired through the new `pin.sh`. The reply was `{"status":true}`, exit 0, and
   stream_live said OK. The Test host was taken down afterwards.
2. `nested-host/window-check.sh` with a debug lumen. It paired, and the check said PASS. The text was 179 bytes and
   identical.
3. `nested-host/check.sh`. It paired, and the first Stream finished. The later comparison FAILED. Part of the typed
   text was missing: characters were lost in lines 2 and 3. This happened after the Pairing, and this change does not
   touch that part. The check was run once only. Main's version was not run for comparison.

The loss matches the uinput event drop in T118 (`journal/2026-12-24-T118-nested-host-window-paste/README.md`), which
lost a run of characters in 8 of 13 runs. This run's `sway.log` has one SYN_DROPPED line too: the kernel dropped key
events of the nested Host's keyboard.

## Left as is

- The PIN is still on `pin.sh`'s own command line, because that is how the script is called.
- `check.sh` still gives the PIN to the `stream_live` example as an argument.
- curl's `-u user:pass` login was outside this task.

## Not verified

- shellcheck is not installed here. Only `bash -n` was run.
- The nested scripts have no offline test. They are covered by the grep and the live runs above.
