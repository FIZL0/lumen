# B142: the Pairing PIN on jq's command line in foundation.sh

Date: 2026-12-29. Branch `task/B142`.

Result: fixed in `scripts/apollo-host/foundation.sh`. The Pairing PIN now reaches jq through its environment, in one jq
call instead of two.

## Question

Task B142, found in B126: `foundation.sh`'s `pin` gave jq the Pairing PIN with `--arg pin`, and again inside
`--arg b "$body"`. Anyone on the machine could read it in the process list for a moment.

## Why F79's check missed it

F79 built the UI lab. Its check drove the lab's own in-process Fake Hosts and took screenshots of the two layouts. It
never ran `foundation.sh` or any test host script, and it looked at no command's arguments. F79 did not claim to fix
this, so the link to it is not a fault in F79. The closer earlier task is B126: its test covered only `pin.sh` and
`unpair.sh`. It saw this leak in `foundation.sh` and filed it as B142.

## Reproduced

Before the fix, on main's `foundation.sh` (unchanged at that point), a new test in
`crates/lumen-app/tests/apollo_host_secrets.rs`:
`foundation_sh_pin_keeps_the_login_and_the_pin_off_every_command_line`. It runs the script with stand-ins for jq and ssh
that write down their arguments. Result: 2 passed, 1 failed:
"4821 is on a command line: jq env:[ ] -nc --arg pin 4821 --arg name some-client {pin: $pin, name: $name}". (4821 is a
made-up PIN.)

The jq stand-in, when given the PIN through its environment, answers with the PIN. So a later `--arg` that holds that
answer is caught too. The test also checks that the PIN does reach ssh's stdin.

## The fix

- The PIN is in `FOUNDATION_PIN`, set only for that one jq call, and read there as `env.FOUNDATION_PIN`.
- `tojson` makes the quoted string that curl's config needs, so the second jq call is gone. That is why there is no
  second value to pass through the environment.
- The PIN is still on `foundation.sh`'s own command line, because that is how the script is called. The comment says so.

## After the fix

- The test file passes 3 of 3.
- Main's script and the new one were run with the real jq and an ssh stand-in that saved its stdin. The curl config was
  byte for byte the same, for the Client names `some-client` and `My "odd" \ náme`.

## Tried that failed

The first ssh stand-in exited 1 when the PIN was missing, so the failing run retried for 60 s. It now always exits 0,
and the failing run takes 0.02 s.

## Follow-up

B149: the same leak in `scripts/test-host/pin.sh`, `scripts/nested-host/check.sh` and
`scripts/nested-host/window-check.sh`.

## Not verified

- A real Pairing with the Foundation test host on the T490 was not run. What the script sends is byte for byte the same
  as before.
- shellcheck is not installed here. Only `bash -n` was run, and it passed.
