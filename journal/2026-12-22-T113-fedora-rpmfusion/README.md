# T113: README's Fedora list with RPM Fusion's ffmpeg-devel, built in a container

## Task

T111 built the README's default Fedora list (`ffmpeg-free-devel`) but skipped the alternative it names: `ffmpeg-devel`
from RPM Fusion. This task builds that alternative in a fresh Fedora container.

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

## Results

- Image `registry.fedoraproject.org/fedora:latest` = Fedora Linux 45. Passed, podman exit 0. Log: `fedora-rpmfusion-1.log`.
- dnf's transaction table shows `ffmpeg-devel 9.0.3-1.fc45` and `ffmpeg-libs` from `rpmfusion-free-updates`;
  `ffmpeg-free-devel` is not installed. libavcodec 63.1.103, libavutil 61.1.103.
- The build took 1m 04s. The binary links `/lib64/libavcodec.so.63` and `libavutil.so.61` (RPM Fusion's).
- In a fresh container the plain `dnf install ffmpeg-devel` needed no `--allowerasing`, because ffmpeg-free was
  never installed. Only the unrelated "unused workspace dependency `bytes`" cargo warning.

Failed attempts: in run 1, one informational line, `rpm -q --qf '... %{FROM_REPO}'`, printed "unknown tag" (rpm has
no such tag). It was followed by `|| true` and changed nothing. The script now runs plain `rpm -q ffmpeg-devel`;
the repository is read from dnf's table instead.

## Outcome

The README's RPM Fusion alternative works as written. README.md, scripts/install-linux.sh unchanged.

## To run again

From the repo root:

```
git archive -o /some/dir/lumen.tar HEAD
journal/2026-12-22-T113-fedora-rpmfusion/container.sh registry.fedoraproject.org/fedora:latest "ffmpeg-devel alsa-lib-devel pkgconf-pkg-config clang" /some/dir/lumen.tar
```

## Not verified

- Switching an existing Fedora install from `ffmpeg-free-devel` to RPM Fusion's `ffmpeg-devel` (that needs
  `dnf swap` or `--allowerasing`). The container started clean, so the README's line was not tested on a system
  that already had ffmpeg-free.
- RPM Fusion nonfree: not needed, `ffmpeg-devel` is in free.
- Running lumen's window and decoding a Stream with RPM Fusion's ffmpeg: no display or host in the container.
- The script fix after run 1 (dropping the bad `rpm --qf` line) was not rerun; it only changes a printed line.
