# T116: the Apollo test host on this desktop

- The T490 is gone, so the Apollo test host moved to this desktop's `windows-vm` container. The person lifted the
  ban on `windows-vm` for this.
- `scripts/apollo-host/` now sets it up: `up.sh` starts the VM, installs Apollo 0.4.6 in it and waits for serverinfo.
  `down.sh` stops it, and `down.sh --purge` also uninstalls Apollo and deletes the desktop's state. `pin.sh` enters a
  pairing PIN, `tool.sh` is the shared-tool check, and `install.ps1` runs inside the VM. The T490 installer files
  (`oem/`) are deleted.
- `up.sh` recreates `windows-vm` once, because Docker cannot add ports to a running container. The new container keeps
  the image, settings, disk and the old bindings (ssh on 127.0.0.1:2222, the screen on 127.0.0.1:8006).
- The first run went as planned: the container was recreated, Apollo installed, serverinfo answered with Apollo's XML,
  and `pair_live` paired with `pin.sh` (steps 1-4). `down.sh`, then `tool.sh` gave 69. A second `up.sh` took about
  10 s and `tool.sh` gave 0. `lumen live-check` from the bridge address decoded the VM's desktop (see Not verified).
- Docs changed: `docs/test-host.md` (the Apollo section for this desktop, and the optional `windows-vm` section that
  now points at it), `docs/SETUP.md` (the changes made on this desktop, and how to undo them), and the
  "Apollo test host" entry in `GLOSSARY.md`.

## What failed

- The first `install.ps1` had a PowerShell comma-precedence bug in the port list. It was found on the first install and
  fixed, and `install.ps1` was rerun and ran cleanly.
- The brief's port 47989 is taken by this desktop's own Sunshine (47984-48010). Apollo uses base port 27989 instead
  (`APOLLO_HOST_PORT`). It is below the ephemeral range (32768 and up), so no outgoing connection holds it.
  The check that was run is `curl 127.0.0.1:27989/serverinfo`. A `curl localhost:47989` check would have reached the
  desktop's own Sunshine, not Apollo.
- A Stream through the published 127.0.0.1 ports paired, launched and kept its control stream (rtt 4 ms), but no
  video arrived in 10 s. The same identity through the container's bridge address (172.17.0.2:27989) decoded 78
  frames. The cause is somewhere in Docker's loopback UDP relay (docker-proxy) in front of dockurr's NAT; not dug
  further. So `up.sh` writes the bridge address to `host.env`, and Clients stream from there.
- The second Client paired got Apollo's default permissions (view and list), and its launch was refused with
  403 Permission denied. Apollo gives every permission only to its first paired Client. `pin.sh` now gives the
  Client it paired every permission through `/api/clients/update` once it shows up in `/api/clients/list`.

## Decisions

- Reuse `windows-vm` instead of a new Windows 11 container. A fresh Windows install takes 30-60 minutes, and the person
  named `windows-vm`.
- Recreate the container to publish the ports on 127.0.0.1, so serverinfo and the web UI have a fixed address (the
  brief's check is a localhost curl). Streams still use the bridge address (see above), which `up.sh` reads again on
  every run because it can change when the container restarts.
- The web UI (27990) is always on 127.0.0.1 only. The stream ports follow `APOLLO_HOST_BIND`, which defaults to
  127.0.0.1.

## Not verified

- The Stream's sound: `lumen live-check --no-audio` was used. Video was checked: a fresh identity paired through
  `pin.sh`, got every permission, and decoded 77 frames of the VM's desktop (1280x720, 9.5 fps, software H.264); the
  saved frame shows the Windows Server desktop.
- `APOLLO_HOST_BIND` with a tailnet or LAN address, for a phone or the Mac: it would publish Apollo on the network,
  and no check here needed it.
- `down.sh --purge`. It was not run, so the installed host stays.
- `AGENTS.md` still says never start `windows-vm`: filed as D8, not in this task's files.
