#!/usr/bin/env bash
# Runs inside a fresh Fedora container: installs the README's default list (ffmpeg-free-devel) first, enables
# RPM Fusion free, then tries the README's alternative on top, the way a person switching over would.
# Then swaps with --allowerasing and, when a repo tarball is mounted at /src/lumen.tar, builds lumen.
# Usage: podman run --rm -e CARGO_BUILD_JOBS=8 -v TAR:/src/lumen.tar:ro,Z -v "$PWD/swap.sh:/s.sh:ro,Z" IMAGE bash /s.sh
set -uxo pipefail
dnf install -y --setopt=install_weak_deps=False ffmpeg-free-devel alsa-lib-devel pkgconf-pkg-config clang
dnf install -y "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm"
echo "T113 swap: plain install of ffmpeg-devel over ffmpeg-free-devel"
dnf install -y --setopt=install_weak_deps=False ffmpeg-devel
echo "T113 swap: plain install exit $?"
rpm -q ffmpeg-devel ffmpeg-free-devel
set -e
echo "T113 swap: dnf swap with --allowerasing"
dnf swap -y --setopt=install_weak_deps=False ffmpeg-free-devel ffmpeg-devel --allowerasing
rpm -q ffmpeg-devel
if rpm -q ffmpeg-free-devel; then echo "T113 swap: ffmpeg-free-devel still installed"; exit 1; fi
if [ -f /src/lumen.tar ]; then
    dnf install -y --setopt=install_weak_deps=False curl ca-certificates
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
    mkdir /work
    tar -xf /src/lumen.tar -C /work
    cd /work
    cargo build --release --locked -p lumen-app
    rpm -qf "$(ldd target/release/lumen | awk '/libavcodec/ {print $3}')"
fi
echo "T113 swap: passed"
