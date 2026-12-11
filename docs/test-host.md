# Virtual test host

lumen's virtual test host is a headless Sunshine running in a Docker container on this machine. Live checks
run against it, so they prove lumen against a real host protocol without touching a person's own hosts.
Agents must never point a live check at a person's host. Only the virtual test host is a valid target.

The scripts live in `scripts/test-host/`. This page covers how to run them.

## Requirements

- Linux with Docker, and BuildKit enabled (the Dockerfile uses heredocs).
- `curl`, `jq`, and `ss` (from iproute2).

## Start and stop

```
scripts/test-host/up.sh                    # build the image if needed, start the container, wait for serverinfo
curl http://127.0.0.1:57989/serverinfo     # serverinfo XML, hostname lumen-test-host
scripts/test-host/down.sh                  # remove the container
```

`up.sh` builds the image on first use, which takes a few minutes because it runs `apt install`. It starts the
container `lumen-test-host`, waits up to 60 s for serverinfo, and prints the URLs. It refuses to start if one of
the ports below is already in use on this machine.

`down.sh --purge` also deletes the state folder (see below).

## The image

`scripts/test-host/Dockerfile` builds on LizardByte's `lizardbyte/sunshine:latest-ubuntu-24.04`, pinned by digest.
At the time of writing the pin is Sunshine 2026.1210 (nightly). To move to a newer Sunshine, pull the new base
image and update the digest in the Dockerfile.

The image adds:

- Xvfb on display `:99`, at `TEST_HOST_RES` (default `1920x1080`),
- openbox, an xterm and an xclock,
- a PulseAudio null sink, so there is something to capture.

Sunshine's config is generated on first start:

- capture is `x11`, encoder is `software` (libx264). Only H.264 is offered; serverinfo shows no HEVC or AV1.
- the app list is only `Desktop`.

## Ports

The test host uses base port **57989**, not Sunshine's default 47989. This machine already runs the person's own
Sunshine on the default ports (47984, 47989, 47990, 48010), so the test host must not use them.
Change the base with `TEST_HOST_PORT` (between 1030 and 65500).

| Service           | Port (base 57989) | Protocol |
|-------------------|-------------------|----------|
| HTTPS             | 57984             | TCP      |
| HTTP (serverinfo) | 57989             | TCP      |
| Web UI            | 57990             | TCP      |
| RTSP              | 58010             | TCP      |
| Video, control, audio | 57998-58000   | UDP      |

All ports are published on `127.0.0.1` only.

Use host `127.0.0.1` and port **57989** for the check. Sunshine advertises `HttpsPort` 57984 in serverinfo.
Do not use `http://127.0.0.1:47989/serverinfo` in a check: that is the person's real host.

## State

`scripts/test-host/state/` holds the test host's state. It is gitignored and its mode is 700. It contains:

- `credentials.env`: the web UI user (`lumen`) and a random password, generated on first start. The container
  reads it from the mount, not from the environment.
- `host.env`: `TEST_HOST_ADDR` and `TEST_HOST_PORT`, which `pin.sh` reads.
- `home/`: Sunshine's config, its certificate, and the paired clients.

State survives `down.sh`. `down.sh --purge` deletes it. Never commit or log the contents of the state folder.

## Pairing without a person

Pairing needs a PIN, which normally a person types into Sunshine's web UI. A live check does this itself:

1. The client starts its pairing request: `/pair?...phrase=getservercert...`. It blocks until the PIN arrives. The
   client chooses the PIN.
2. The check runs `scripts/test-host/pin.sh <PIN> [device-name]`.

`device-name` is the `devicename=` the client sent. Without it, the one waiting request is used. `pin.sh` waits up
to `TEST_HOST_PIN_WAIT` seconds (default 30) for the request to appear. It exits 0 when Sunshine accepts the PIN.

This Sunshine lists waiting requests at `GET /api/pin` and needs the chosen request's `pairing_id` with the PIN.
Hosts without that list (older Sunshine, Apollo) get the PIN alone.

Verified: a throwaway Python client was paired this way. The PIN was accepted, and an HTTPS serverinfo call with
the client certificate showed `PairStatus 1` and an applist with `Desktop`.

If a client gives up halfway through pairing, Sunshine keeps that session and answers the next request from the
same client with 409 "A pairing session with this uniqueid already exists". Restart the host to clear it
(`scripts/test-host/down.sh` then `scripts/test-host/up.sh`; paired clients and credentials are kept).

The client half of pairing is lumen's own pairing code: the test host only scripts the person's half (the PIN).

## Looking at the virtual screen

```
docker exec -e DISPLAY=:99 lumen-test-host xwd -root -silent > desk.xwd
magick desk.xwd desk.png
```

Logs: `docker logs lumen-test-host`.

## Limits

- No `/dev/uinput` is passed into the container, on purpose. Uinput devices would appear on this machine's real
  desktop. Input sent from a stream reaches Sunshine but does not move anything on the virtual display.
- Audio is a null sink. Nothing is heard.
- Software encoding only.

## Optional: Apollo in the `windows-vm` container (not verified)

This section is not verified. Use it only for Apollo-only features, such as the virtual display and clipboard sync.

The VM is the Docker container `windows-vm`: dockurr/windows, Windows Server 2025 evaluation, 4 GB RAM. Access
details are in `~/.claude/ACCESS.md`:

- start with `docker start windows-vm`,
- ssh to 127.0.0.1:2222 with the key in `~/.local/share/windows-vm/`,
- the screen is at http://127.0.0.1:8006,
- stop with `docker stop windows-vm`.

Install Apollo inside the VM from its GitHub releases (github.com/ClassicOldSong/Apollo).

The container currently publishes only ports 22 and 8006, so Apollo's ports are not reachable from this machine.
An `ssh -L` tunnel can carry the TCP ports (serverinfo, pairing, web UI), but not the UDP stream ports. Streaming
needs the container recreated with Apollo's ports published on 127.0.0.1. Pick a base that is distinct from the
Linux test host and from 47984-48010, for example 52989. Do not recreate the VM without the person's OK, because
it is shared.

## Apollo in the Windows VM

For a Live check against Apollo, which is a Host and not the Test host. Verified in T17
(`journal/2026-12-11-T17-apollo-pairing/README.md`). Apollo is Windows only, so it runs in `windows-vm`.
Placeholders: `<user>`, `<pass>`, `<pin>`, `<name>`. Never write real values into the repo or a log.

1. Start the VM with `docker start windows-vm`. Its ssh is 127.0.0.1:2222, with the key in `~/.local/share/windows-vm/`.
2. Copy the Apollo installer (`Apollo-<version>.exe`, from github.com/ClassicOldSong/Apollo) into a new empty
   folder in the VM and run `Apollo-<version>.exe /S`. It installs to `C:\Program Files\Apollo` and runs as ApolloService.
3. Set the web UI login. Make `<user>` and `<pass>` locally, and keep them in a scratch file you delete afterwards.
   Run `sunshine.exe config\sunshine.conf --creds <user> <pass>` in `C:\Program Files\Apollo`, then restart ApolloService.
4. Open a tunnel with `ssh -N -L 58984:127.0.0.1:47984 -L 58989:127.0.0.1:47989 -L 58990:127.0.0.1:47990 -p 2222`
   to the VM. The local ports are 58984 (HTTPS), 58989 (HTTP) and 58990 (web UI).
5. Pair. `scripts/test-host/pin.sh` does not work for Apollo, because Apollo has no basic auth. Start the client with
   `cargo run -p lumen-crypto --example pair_live -- 127.0.0.1:58989 <pin> <name> <dir>`, with a random 4-digit PIN.
   Then enter the PIN through the web API, with `curl -k`:
   - `POST https://127.0.0.1:58990/api/login` with JSON `{"username":"<user>","password":"<pass>"}`. Keep the `auth` cookie.
   - `POST https://127.0.0.1:58990/api/pin` with JSON `{"pin":"<pin>","name":"<name>"}` and that cookie. Retry every second
     until it returns `{"status":true}`. A first try after 3 s returned false, because the request had not arrived yet.
6. Check with `curl -k --cert client-cert.pem --key client-key.pem https://127.0.0.1:58984/serverinfo`. Expect PairStatus 1.
7. Clean up. Close the tunnel. In the VM, run `"C:\Program Files\Apollo\Uninstall.exe" /S`, then remove the
   SudoMaker Virtual Display Adapter device and its driver package with `pnputil`. Delete `C:\Program Files\Apollo`
   and the installer. Delete the PIN, credentials and identity dir. Then run `docker stop windows-vm` if the VM was
   stopped before the check.
