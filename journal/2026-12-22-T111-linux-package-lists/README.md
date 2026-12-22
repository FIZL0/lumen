# T111: README's Linux package lists, built in containers

## Task

Build lumen in fresh containers with only the README.md package lists for Debian/Ubuntu and Fedora, plus rustup. Run `cargo build --release -p lumen-app` and `scripts/install-linux.sh`. If a package is missing or misnamed, fix the list.

Why: F70 could not check the lists, because this desktop is Arch. T109 moved the check here.

## How

- `container.sh` runs podman. It never uses the windows-vm container. It mounts a `git archive HEAD` tarball of the repo read-only, and mounts `inside.sh`.
- `inside.sh` does the following:
  - Installs the README list, plus curl and ca-certificates (only so rustup can be downloaded). Recommends and weak deps are off (apt `--no-install-recommends`, dnf `install_weak_deps=False`). That makes this check stricter than the README's plain command.
  - Installs rustup with the minimal profile.
  - Builds with `cargo build --release --locked -p lumen-app`.
  - Runs `scripts/install-linux.sh` as root (HOME=/root).
  - Lists the installed binary, the desktop file and the 8 icon sizes.
- `CARGO_BUILD_JOBS=8`.

## Results

All three runs exited 0. Each build took about 1 minute on this 16-core desktop.

- `docker.io/library/debian:stable` is Debian 13 (trixie): passed. clang 19 is the only compiler, with no gcc installed. clang provides the `cc` linker. Log: `debian-1.log`.
- `docker.io/library/ubuntu:latest` is Ubuntu 26.04.1 LTS: passed. clang 21, libavcodec-dev 8.0.1. Log: `ubuntu-1.log`.
- `registry.fedoraproject.org/fedora:latest` is Fedora 45: passed. ffmpeg-free-devel 9.0.3. clang pulls in gcc. Log: `fedora-1.log`.

Failed attempts: none.

## Outcome

No package is missing or misnamed. So README.md and `scripts/install-linux.sh` are unchanged. The only cargo warning is "unused workspace dependency `bytes`", which is unrelated.

## To run again

From the repo root:

```
git archive -o /some/dir/lumen.tar HEAD
journal/2026-12-22-T111-linux-package-lists/container.sh docker.io/library/debian:stable debian "<Debian list from README>" /some/dir/lumen.tar
```

For Ubuntu, use the image `docker.io/library/ubuntu:latest` with the family `debian` (the same apt steps). For
Fedora, use the image `registry.fedoraproject.org/fedora:latest` and the family `fedora`.

The exit codes are not in the logs: each run's podman exit code (0) was printed by the shell that started it. The
last line of each log, `T111: build and install passed on ...`, only prints when every step before it passed,
because inside.sh runs under `set -euxo pipefail`.

## Not verified

- The RPM Fusion `ffmpeg-devel` alternative that the README mentions for Fedora. Not tried; only the default Fedora list was checked.
- Running lumen's window in the containers. There is no display there, so the build and install were the check.
- Debian and Ubuntu releases older than the current ones above.
- The README's plain command with recommends on. The stricter no-recommends run that passed covers it.
- An install as a normal user with `sudo`. The containers ran everything as root (HOME=/root). The install
  script only writes under HOME, so the user does not change what it does.
- A system without `ca-certificates`. The check installed it so that rustup could download, and cargo used it too
  to fetch crates. Desktop installs have it already.
