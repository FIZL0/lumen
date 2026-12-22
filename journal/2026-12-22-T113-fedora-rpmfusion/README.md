# T113: README's Fedora list with RPM Fusion's ffmpeg-devel, built in a container

## Task

T111 built the README's default Fedora list (`ffmpeg-free-devel`) but skipped the alternative it names: `ffmpeg-devel`
from RPM Fusion. This task builds that alternative in a fresh Fedora container, and the swap over an installed
`ffmpeg-free-devel`.

## How

Same method as T111 (journal/2026-12-22-T111-linux-package-lists), with its own scripts here:

- `container.sh` runs podman (never the windows-vm container), mounts a `git archive HEAD` tarball read-only and
  `inside.sh`.
- `inside.sh`:
  - enables RPM Fusion free the way RPM Fusion documents it (`dnf install` of
    `rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm`);
  - installs `ffmpeg-devel alsa-lib-devel pkgconf-pkg-config clang` plus curl and ca-certificates (for rustup only),
    weak deps off;
  - shows that `ffmpeg-free-devel` is not installed and prints the libav* versions from pkg-config;
  - installs rustup (minimal), runs `cargo build --release --locked -p lumen-app`, prints `ldd` for libav*, runs
    `scripts/install-linux.sh` as root and lists the binary, desktop file and icons.
- `swap.sh` starts from the README's default list with `ffmpeg-free-devel` installed, enables RPM Fusion free, tries
  a plain `dnf install ffmpeg-devel`, then runs `dnf swap ffmpeg-free-devel ffmpeg-devel --allowerasing`, then
  `cargo build --release --locked -p lumen-app`. Weak deps off, curl and ca-certificates added only for rustup.

## Results

- Run 1: image `registry.fedoraproject.org/fedora:latest` = Fedora Linux 45. Passed, podman exit 0. Log:
  `fedora-rpmfusion-1.log`.
- Run 2: `inside.sh` as committed after the spec review (it now also runs `rpm -q ffmpeg-devel` and `rpm -qf` on the
  libavcodec the binary links), run with the "To run again" command as written. Exit 0, `ffmpeg-devel-9.0.3-1.fc45`
  installed, `/lib64/libavcodec.so.63` owned by `ffmpeg-libs-9.0.3-1.fc45` (RPM Fusion). Log:
  `fedora-rpmfusion-2.log`.
- dnf's transaction table shows `ffmpeg-devel 9.0.3-1.fc45` and `ffmpeg-libs` from `rpmfusion-free-updates`;
  `ffmpeg-free-devel` is not installed. libavcodec 63.1.103, libavutil 61.1.103.
- The build took 1m 04s. The binary links `/lib64/libavcodec.so.63` and `libavutil.so.61` (RPM Fusion's).
- In a fresh container the plain `dnf install ffmpeg-devel` needed no `--allowerasing`, because ffmpeg-free was
  never installed. Only the unrelated "unused workspace dependency `bytes`" cargo warning.
- Swap case, `swap.sh`, log `swap-1.log`: on Fedora 45 with the default list and `ffmpeg-free-devel` installed, the
  plain `dnf install ffmpeg-devel` failed (exit 1) with "installed package ffmpeg-free-devel-9.0.3-1.fc45 conflicts
  with ffmpeg-free-devel provided by ffmpeg-devel". `dnf swap ffmpeg-free-devel ffmpeg-devel --allowerasing` removed
  `ffmpeg-free-devel` and its dependents and installed `ffmpeg-devel` and `ffmpeg-libs` 9.0.3. Then
  `cargo build --release --locked -p lumen-app` passed (1m 10s), and libavcodec is owned by `ffmpeg-libs`.
  `scripts/install-linux.sh` was not run in the swap container; runs 1 and 2 cover it.

Failed attempts: in run 1, one informational line, `rpm -q --qf '... %{FROM_REPO}' ffmpeg-devel libavcodec-devel`,
printed "unknown tag" (rpm has no such tag, and `libavcodec-devel` is not a package there). It was followed by `|| true`
and changed nothing. Run 2's script runs plain `rpm -q ffmpeg-devel`; the repository is read from dnf's table instead.

## Outcome

The README's RPM Fusion alternative works as written. Over an installed `ffmpeg-free-devel` the plain install conflicts,
so README.md's Fedora line now names enabling RPM Fusion and `dnf swap ffmpeg-free-devel ffmpeg-devel --allowerasing`,
which built. README.md changed; scripts/install-linux.sh unchanged.

## To run again

From the repo root:

```
git archive -o /some/dir/lumen.tar HEAD
journal/2026-12-22-T113-fedora-rpmfusion/container.sh registry.fedoraproject.org/fedora:latest "ffmpeg-devel alsa-lib-devel pkgconf-pkg-config clang" /some/dir/lumen.tar
```

The swap case, with TAR the `git archive` tarball from above:

```
podman run --rm -e CARGO_BUILD_JOBS=8 -v TAR:/src/lumen.tar:ro,Z -v "$PWD/journal/2026-12-22-T113-fedora-rpmfusion/swap.sh:/s.sh:ro,Z" registry.fedoraproject.org/fedora:latest bash /s.sh
```

## Not verified

- The swap on a real, non-container Fedora desktop. This desktop and the T490 run Arch. Instead, `swap-users.sh`
  (log `swap-users-1.log`) stood in for a desktop where other programs use the ffmpeg-free libraries. It installed
  mpv and gstreamer1-plugin-libav beside the default list (so `libavcodec.so.63` came from libavcodec-free) and then
  ran the README's swap. The swap removed only ffmpeg-free-devel, the lib*-free libraries and their -devel packages.
  mpv 0.41.0 and the gstreamer plugin stayed installed, and mpv now links `/lib64/libavcodec.so.63` from
  `ffmpeg-libs` (RPM Fusion). Exit 0. Rerun it with
  `podman run --rm -v "$PWD/journal/2026-12-22-T113-fedora-rpmfusion/swap-users.sh:/s.sh:ro,Z" registry.fedoraproject.org/fedora:latest bash /s.sh`.
- RPM Fusion nonfree: not needed, `ffmpeg-devel` is in free.
- Running lumen's window and decoding a Stream with RPM Fusion's ffmpeg: no display or host in the container.
