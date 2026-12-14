# T4a: iPhone live check over Tailscale

Blocked on a person: this desktop's firewall must let Tailscale reach the test host's ports, and that takes sudo.

## What I did

- Ran `scripts/iphone-check.sh host` with no `TEST_HOST_BIND`. The test host came up bound to this desktop's
  Tailscale address, 100.90.204.78. The script's reach check failed: `mba cannot reach the test host at
  100.90.204.78:57989`. So the ufw rules from docs/iphone.md are still missing.
- `sudo -n true` says `a password is required`, so an agent can't add the rules.
- Stopped the test host again (`scripts/test-host/down.sh`).
- Blocked with BLOCKED and wrote the two commands to the ask file.

## Not verified

- The whole Tailscale run (`scripts/iphone-check.sh` exits 0 with no `TEST_HOST_BIND`): blocked by the firewall
  until the person runs the two `sudo ufw route allow` commands.
- Seeing the typed string on the Host's screen: the test host has no uinput on purpose, because input would reach
  this desktop. Sunshine's decode log shows the string instead, once the run gets that far.
