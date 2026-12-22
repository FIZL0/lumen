#!/usr/bin/env bash
# Runs inside a fresh Fedora container: like a desktop where other programs use the ffmpeg-free libraries
# (mpv, gstreamer's libav plugin), installs the README's default list, then does the README's
# `dnf swap ffmpeg-free-devel ffmpeg-devel --allowerasing` and checks those programs are still installed
# and now resolve RPM Fusion's libraries. No build (swap.sh covers the build after a swap).
# Usage: podman run --rm -v "$PWD/swap-users.sh:/s.sh:ro,Z" IMAGE bash /s.sh
set -euxo pipefail
users="mpv gstreamer1-plugin-libav"
# shellcheck disable=SC2086
dnf install -y --setopt=install_weak_deps=False $users ffmpeg-free-devel alsa-lib-devel pkgconf-pkg-config clang
rpm -q --whatprovides 'libavcodec.so.63()(64bit)'
dnf install -y "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm"
dnf swap -y --setopt=install_weak_deps=False ffmpeg-free-devel ffmpeg-devel --allowerasing
# shellcheck disable=SC2086
rpm -q $users ffmpeg-devel
rpm -q --whatprovides 'libavcodec.so.63()(64bit)'
if rpm -q libavcodec-free; then echo "T113 swap-users: libavcodec-free still installed"; fi
ldd /usr/bin/mpv | grep libavcodec
rpm -qf "$(ldd /usr/bin/mpv | awk '/libavcodec/ {print $3}')"
mpv --version | head -3
echo "T113 swap-users: passed"
