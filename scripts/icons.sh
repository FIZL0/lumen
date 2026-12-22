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
# Windows: lumen.ico from the rounded PNGs, embedded in lumen.exe by crates/lumen-app/build.rs.
magick "$icon"/lumen-{16,32,48,64,128,256}.png "$icon/lumen.ico"
# macOS: lumen.icns, copied into the app by scripts/macos-dmg.sh. Mac icons leave a clear margin round the
# shape (Apple's grid: an 824 px shape centred on a 1024 px canvas), so the rounded master is drawn at 824
# and padded with transparency, then scaled down for each smaller size.
mac="$(mktemp -d)"
trap 'rm -rf "$mac"' EXIT
rounded 824 "$mac/shape.png"
magick "$mac/shape.png" -background none -gravity center -extent 1024x1024 "$mac/mac-1024.png"
for size in 16 32 64 128 256 512; do
  magick "$mac/mac-1024.png" -filter Lanczos -resize "${size}x${size}" "$mac/mac-$size.png"
done
python3 -I "$root/scripts/icns.py" "$icon/lumen.icns" "$mac"/mac-*.png
echo "icons rendered into $icon and $set_dir"
