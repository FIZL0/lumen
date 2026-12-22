#!/usr/bin/env bash
# Runs inside a fresh distro container: installs README.md's package list for that distro, plus only what
# rustup itself needs to download (curl, ca-certificates), then builds and installs lumen as the README says.
# Usage (by container.sh): inside.sh debian|fedora "<README package list>"
set -euxo pipefail
family="$1"
packages="$2"

case "$family" in
    debian)
        export DEBIAN_FRONTEND=noninteractive
        apt-get update
        # shellcheck disable=SC2086
        apt-get install -y --no-install-recommends curl ca-certificates $packages
        ;;
    fedora)
        # shellcheck disable=SC2086
        dnf install -y --setopt=install_weak_deps=False curl ca-certificates $packages
        ;;
esac

curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
# shellcheck disable=SC1091
. "$HOME/.cargo/env"

mkdir /work
tar -xf /src/lumen.tar -C /work
cd /work
cargo build --release --locked -p lumen-app
scripts/install-linux.sh
ls -l "$HOME/.local/bin/lumen" "$HOME/.local/share/applications/lumen.desktop"
ls "$HOME"/.local/share/icons/hicolor/*/apps/lumen.png
echo "T111: build and install passed on $(. /etc/os-release && echo "$PRETTY_NAME")"
