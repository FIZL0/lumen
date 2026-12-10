#!/usr/bin/env bash
# Shallow-clone the read-only reference sources into ref/ (git-ignored). Safe to re-run; updates existing clones.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p ref
clone() { # name url [branch]
  if [ -d "ref/$1/.git" ]; then git -C "ref/$1" pull -q --ff-only || true
  else git clone -q --depth 1 ${3:+-b "$3"} --recurse-submodules --shallow-submodules "$2" "ref/$1"; fi
}
clone voidlink https://github.com/The-Fried-Fish/VoidLink-previously-moonlight-zwm Integration
clone artemis https://github.com/ClassicOldSong/moonlight-android
clone apollo https://github.com/ClassicOldSong/Apollo
clone moonlight-common-c https://github.com/moonlight-stream/moonlight-common-c
clone moonlight-qt https://github.com/moonlight-stream/moonlight-qt
clone moonlight-android https://github.com/moonlight-stream/moonlight-android
clone sunshine https://github.com/LizardByte/Sunshine
