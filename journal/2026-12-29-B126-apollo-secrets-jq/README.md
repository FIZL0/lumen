# B126: the Apollo login and PIN on jq's command line

Date: 2026-12-29. Branch `task/B126`.

Result: fixed in `scripts/apollo-host/pin.sh` and `scripts/apollo-host/unpair.sh`. The Apollo login and the Pairing PIN
now reach jq through its environment. The same leak in `scripts/apollo-host/foundation.sh` is not fixed here; it is
filed as B142.

## Question

Task B126: `pin.sh` and `unpair.sh` said the login never appears on a command line. But they gave jq the user and
password with `--arg`, and `pin.sh` gave it the PIN the same way. Anyone on the machine could read them in the process
list for a moment.

## Why T124's check missed it

T124 added `unpair.sh`. Its check only looked at what the scripts do: the Host list shows the Apollo test host, the App
drop-down lists three apps, and stop unpairs the Client. All of that works with the leak. Nothing looked at the
arguments of the commands the scripts run. T52's spec review found the same kind of leak in `otp.sh` and filed this
task; it fixed the login there.

## Reproduced

Before the fix, on main's code, two checks, both failing.

- Offline: a new test, `crates/lumen-app/tests/apollo_host_secrets.rs`. It runs both scripts with a made-up login and
  stand-ins for jq and curl that write down their arguments. Result: 0 passed, 2 failed. The failures were
  "made-up-user is on a command line: jq ... --arg u made-up-user --arg p made-up-password" and "jq ... --arg pin 4821".
- Live, on the Apollo test host, with a jq wrapper that reads its own `/proc` command line: the password was on jq's
  command line 1 time in `pin.sh` and 1 time in `unpair.sh`. The PIN was on it 6 times in `pin.sh`, because the script
  retries.

## The fix

jq gets the values as `env.APOLLO_USER`, `env.APOLLO_PASS` and `env.APOLLO_PIN`. Each is set only for that one jq call,
as in `otp.sh`.

- `pin.sh`: the login and the PIN go through the environment. The comment now says the PIN is still on this script's own
  command line, because that is how it is called (by `app-user.sh` and by hand). It works for one Pairing.
- `unpair.sh`: the login goes through the environment. The comment is corrected.
- A grep of both scripts finds no `--arg` with the login or the PIN left.

## After the fix

- The offline test passes 2 of 2.
- Live, on the Apollo test host:
  - `pin.sh` paired the Client `lumen-b126` and gave it every permission.
  - A live check streamed: 35 frames decoded.
  - `unpair.sh` unpaired the Client. A second `unpair.sh` said no Client was paired.
  - The jq wrapper saw 18 jq calls and no secret in any of them.
  - `down.sh` stopped the windows-vm.
- In both live runs, before and after the fix, the live check's first launch got 403. It beat `pin.sh`'s permission
  grant. This is known (T179) and was not caused by this change. The next launch streamed.

## A race in the new test

The spec review found that the PIN test could fail at random: the stand-in for curl ended without reading its input, so
jq could die of a closed pipe and `pin.sh` gave up. The stand-in now reads its input. Run 1000 times, 32 at once:
248 failures before, 0 after.

## Formatting

`cargo fmt --all` reformatted about 130 unrelated files, because the repo is not kept rustfmt-clean. That was reversed
before the commit. Format only the files a task changes, never the whole crate or repo.

## Follow-up

B142: `scripts/apollo-host/foundation.sh` gives jq the Pairing PIN with `--arg pin`, and again inside `--arg b`. It
needs the same change, with a test beside `apollo_host_secrets.rs`.

## Left in place

- The Apollo test host is stopped.
- No `lumen-b126` Client is paired on it.

## Not verified

none.
