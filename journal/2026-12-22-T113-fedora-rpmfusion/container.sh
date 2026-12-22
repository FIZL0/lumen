#!/usr/bin/env bash
# Builds and installs lumen in a fresh Fedora container with README.md's Fedora list, RPM Fusion variant.
# Usage, from the repo root:
#   journal/2026-12-22-T113-fedora-rpmfusion/container.sh IMAGE "<packages>" TAR
# TAR is `git archive HEAD` of the repo, made beforehand. Uses podman; never the windows-vm container.
set -euo pipefail
image="$1" packages="$2" tar="$3"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec podman run --rm \
    -e CARGO_BUILD_JOBS=8 \
    -v "$tar:/src/lumen.tar:ro,Z" \
    -v "$here/inside.sh:/src/inside.sh:ro,Z" \
    "$image" bash /src/inside.sh "$packages"
