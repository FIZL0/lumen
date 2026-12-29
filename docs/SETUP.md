# Changes outside the repo

This page records the changes made on machines outside the repo for the checks in these docs, and how to undo each.

## This desktop's windows-vm: Apollo test host (T116)

What changes on this desktop:

- The `windows-vm` container is recreated once, with extra port bindings on 127.0.0.1: TCP 27984, 27989, 27990 and
  28010, and UDP 27998-28010. Its image, settings and disk stay the same. The old container is renamed
  `windows-vm-before-apollo` until the new one boots and answers ssh.
- Apollo 0.4.6 is installed inside the VM as the service `ApolloService`, set to start automatically. It has the
  firewall rules `lumen-apollo-tcp` and `lumen-apollo-udp`, and the folder `C:\lumen-apollo`.
- `~/.local/share/lumen-apollo-host/` holds the state (mode 700): the web UI login and `host.env`.
- `~/.cache/lumen-apollo-host/` holds the pinned Apollo installer.
- VB-CABLE (VB-Audio Virtual Cable, driver pack 45) is installed inside the VM (T119): its signer certificate is in the
  `TrustedPublisher` store, and its setup files are in `C:\lumen-apollo\vbcable`. It gives the VM a sound device, so
  Apollo can send a Stream's sound. Without it, Apollo logs "Unable to initialize audio capture" and a Stream has no
  sound. To undo it, follow the VB-CABLE cleanup in docs/test-host.md, "Checking Apollo's clipboard".

Why: Apollo Live checks by agents. The T490 test bench was offline when this was made, so the Apollo test host went on this desktop. The T490 is back on the tailnet now, and the Apollo test host stays here.

What happens without it: no Apollo Live checks. The shared tool reports the Apollo test host as missing.

How to undo: `scripts/apollo-host/down.sh --purge` uninstalls Apollo from the VM and deletes the state folder. Then
delete `~/.cache/lumen-apollo-host/` by hand. The VM and its disk stay. To drop the extra port bindings too, recreate
`windows-vm` with only the bindings it had before: 127.0.0.1:2222 to port 22, and 127.0.0.1:8006.

The T490 set-up that T46 left (the container, its image and the folder) was removed on 2026-12-28, so nothing is left to undo there. Nothing on this desktop needs undoing for it.

## FIZL0 sideloading source lists lumen (T105)

What changed: in `~/repos/apps` (FIZL0/apps), `build.sh` has `<repo>` (here `lumen`) in its `REPOS` list, pushed to
main as "Add lumen to the source".

Why: the FIZL0 source (https://fizl0.github.io/apps/source.json) merges the `altstore-source.json` from each listed
repo's latest release. `scripts/release.sh` uploads that file and reruns the source's workflow.

What happens without it: the release still works, and AltStore users can add lumen's own source. The FIZL0 source
just leaves lumen out.

How to undo: remove `lumen` from `REPOS` in `~/repos/apps/build.sh`, then commit and push.

## The T490: Foundation test host (T79)

What changes on the T490:

- Docker is started if it is stopped (it is not enabled at boot), and the image `dockurr/windows`, pinned by digest,
  is pulled. `down` leaves Docker running.
- While the VM runs, the container `lumen-foundation-host` runs on the T490. It publishes its ports on the T490's LAN
  address: TCP 27984, 27989, 28010 and 2222, and UDP 27998-28010. The firewall is not changed.
- `~/.local/share/lumen-foundation-host/` (mode 700) holds the VM's disk (about 11 GB) and its `oem/` folder. The
  installer of Foundation-Sunshine is downloaded into `oem/` and checked by its sha256.
- A transient systemd unit, `lumen-foundation-awake`, holds a sleep inhibitor while the VM runs, until `down`.

On this desktop, the state folder of the same name holds the desktop's ssh key for the VM and `host.env`. The VM
itself is not on this desktop.

Why: the next display Key combo needs a Host that lists its displays, and only Foundation-Sunshine does that. It ships
for Windows only, so it needs a Windows VM. The T490 is the test bench, and the Docker test host cannot offer the
display list.

What happens without it: the next display Key combo has no live check. Item 9 of the runner's list stays with a
person, and bug B132 would be found by hand.

How to undo: `scripts/apollo-host/foundation.sh down --purge` stops the VM and deletes it, its image and the state here
and on the T490. If Docker was stopped before, stop it again with `sudo systemctl stop docker` on the T490.
