#!/usr/bin/env bash
# Renders lumen's app icon PNGs from the two masters in assets/icon/ (lumen.svg, square and opaque;
# lumen-rounded.svg, rounded corners, transparent outside). The PNGs are committed, so no build needs
# rsvg-convert or ImageMagick: run this again only when a master changes.
#
# Usage: scripts/icons.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
icon="$root/assets/icon"
set_dir="$root/ios/Sources/Assets.xcassets/AppIcon.appiconset"
mkdir -p "$icon/ios" "$set_dir"

# square SIZE OUT: the square master, alpha channel dropped (iOS refuses an app icon with one and rounds it itself)
square() { rsvg-convert --unlimited -w "$1" -h "$1" "$icon/lumen.svg" | magick png:- -background black -alpha remove -alpha off "$2"; }
# rounded SIZE OUT: the rounded master, transparent outside the corners
rounded() { rsvg-convert --unlimited -w "$1" -h "$1" "$icon/lumen-rounded.svg" -o "$2"; }

# iOS: one 1024 image in the asset catalog (Xcode makes every size from it); 120 and 180 as loose files for
# scripts/build-ios-linux.sh, which has no actool to compile the catalog.
square 1024 "$set_dir/AppIcon-1024.png"
square 120 "$icon/ios/AppIcon60x60@2x.png"
square 180 "$icon/ios/AppIcon60x60@3x.png"
for size in 16 32 48 64 128 256 512 1024; do
  rounded "$size" "$icon/lumen-$size.png"
done
echo "icons rendered into $icon and $set_dir"
