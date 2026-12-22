#!/usr/bin/env bash
# Builds and installs lumen in a fresh container with only README.md's package list for that distro.
# Usage, from the repo root: journal/2026-12-22-T111-linux-package-lists/container.sh IMAGE debian|fedora "<packages>" TAR
# TAR is `git archive HEAD` of the repo, made beforehand. Uses podman; never the windows-vm container.
set -euo pipefail
image="$1" family="$2" packages="$3" tar="$4"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec podman run --rm \
    -e CARGO_BUILD_JOBS=8 \
    -v "$tar:/src/lumen.tar:ro,Z" \
    -v "$here/inside.sh:/src/inside.sh:ro,Z" \
    "$image" bash /src/inside.sh "$family" "$packages"
