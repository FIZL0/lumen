#!/usr/bin/env bash
# Runs inside a fresh Fedora container: enables RPM Fusion free, installs README.md's Fedora list with
# `ffmpeg-devel` from RPM Fusion in place of `ffmpeg-free-devel`, plus only what rustup itself needs to download
# (curl, ca-certificates), then builds and installs lumen as the README says.
# Usage (by container.sh): inside.sh "<README package list, ffmpeg-devel variant>"
set -euxo pipefail
packages="$1"

# RPM Fusion's documented way to enable its free repository.
dnf install -y --setopt=install_weak_deps=False \
    "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm"

# shellcheck disable=SC2086
dnf install -y --setopt=install_weak_deps=False curl ca-certificates $packages

# Show which ffmpeg the build links against: it must be RPM Fusion's, not Fedora's ffmpeg-free.
# (dnf's transaction table above names the repository each package came from.)
rpm -q ffmpeg-devel
rpm -q ffmpeg-free-devel || echo "ffmpeg-free-devel is not installed"
pkg-config --modversion libavcodec libavformat libavutil

curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
# shellcheck disable=SC1091
. "$HOME/.cargo/env"

mkdir /work
tar -xf /src/lumen.tar -C /work
cd /work
cargo build --release --locked -p lumen-app
ldd target/release/lumen | grep -E 'libav(codec|format|util)'
# Which package owns the libavcodec the binary links: ffmpeg-libs (RPM Fusion), not libavcodec-free.
rpm -qf "$(ldd target/release/lumen | awk '/libavcodec/ {print $3}')"
scripts/install-linux.sh
ls -l "$HOME/.local/bin/lumen" "$HOME/.local/share/applications/lumen.desktop"
ls "$HOME"/.local/share/icons/hicolor/*/apps/lumen.png
echo "T113: build and install passed on $(. /etc/os-release && echo "$PRETTY_NAME") with RPM Fusion ffmpeg-devel"
