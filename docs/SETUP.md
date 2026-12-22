# Changes outside the repo

This page records the changes made on machines outside the repo for the checks in these docs, and how to undo each.

## T490 test bench: Apollo test host (T46)

What changes on the test bench:

- The Docker daemon is started with `sudo systemctl start docker`. It is not enabled, so a reboot stops it.
- A folder `~/.local/share/lumen-apollo-host/` holds the VM's disk, its OEM folder, and `vm.env` with the VM's account
  password (mode 700).
- A container `lumen-apollo-host` from dockurr/windows runs the Windows 11 VM with Apollo.
- Its ports are published on the test bench's tailnet address (base 57989). Its screen and ssh are on the bench's
  loopback only.

On this desktop, `~/.local/share/lumen-apollo-host/` holds the state: the web UI login, the VM's ssh key and
`host.env` (mode 700).

Why: Apollo checks run without loading this desktop, whose `windows-vm` is banned for its load.

What happens without it: no Apollo Live checks by agents.

How to undo: `scripts/apollo-host/down.sh --purge`. It stops the container, deletes the VM's disk and this desktop's
state. Docker on the test bench is left running until a reboot.

## FIZL0 sideloading source lists lumen (T105)

What changed: in `~/repos/apps` (FIZL0/apps), `build.sh` has `<repo>` (here `lumen`) in its `REPOS` list, pushed to
main as "Add lumen to the source".

Why: the FIZL0 source (https://fizl0.github.io/apps/source.json) merges the `altstore-source.json` from each listed
repo's latest release. `scripts/release.sh` uploads that file and reruns the source's workflow.

What happens without it: the release still works, and AltStore users can add lumen's own source. The FIZL0 source
just leaves lumen out.

How to undo: remove `lumen` from `REPOS` in `~/repos/apps/build.sh`, then commit and push.
