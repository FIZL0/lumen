#!/usr/bin/env bash
# Renders lumen's Android launcher icon from the square master assets/icon/lumen.svg: an adaptive icon
# (Android 8+; lumen's minSdk is 29, so no plain legacy PNG is needed) with two layers per density:
#   ic_launcher_background.png  the violet starburst (the JPEG embedded in the master)
#   ic_launcher_foreground.png  the white bulb (the master without that image), transparent around it
# A layer is 108 dp square, of which launchers show at most the middle 72 dp and promise only the middle
# 66 dp circle. The whole 1024 master is drawn into that middle 72 dp, so the bulb (at most 306 of 1024
# from the centre, about 22 dp) sits well inside the 33 dp safe radius and keeps the iOS proportions. The
# starburst is mirrored out to fill the outer 18 dp, which launchers show only while they animate.
# The PNGs are committed, so no build needs rsvg-convert or ImageMagick: run this again only when the
# master changes.
#
# Usage: scripts/icons-android.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
master="$root/assets/icon/lumen.svg"
res="$root/android/app/src/main/res"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT

# The starburst: the one base64 JPEG in the master.
grep -o 'base64,[A-Za-z0-9+/=]*' "$master" | head -n 1 | cut -c8- | base64 -d >"$work/starburst.jpg"
# The bulb: the master with its <image> element taken out.
sed -E 's#<image [^>]*/>##' "$master" >"$work/bulb.svg"
if grep -q '<image' "$work/bulb.svg"; then
  echo "icons-android: could not take the starburst image out of $master" >&2
  exit 1
fi

# The full 108 dp layer as 1536 px: the 1024 master fills the middle 72 dp (1024 * 108 / 72 = 1536).
magick "$work/starburst.jpg" -virtual-pixel mirror -define distort:viewport=1536x1536-256-256 \
  -distort SRT 0 +repage "$work/background-1536.png"
rsvg-convert --unlimited -w 1024 -h 1024 "$work/bulb.svg" |
  magick png:- -background none -gravity center -extent 1536x1536 "$work/foreground-1536.png"

# Density buckets and the pixel size of a 108 dp layer in each.
for pair in mdpi:108 hdpi:162 xhdpi:216 xxhdpi:324 xxxhdpi:432; do
  dpi="${pair%%:*}"
  size="${pair##*:}"
  dir="$res/mipmap-$dpi"
  mkdir -p "$dir"
  magick "$work/background-1536.png" -filter Lanczos -resize "${size}x${size}" -alpha off \
    -strip "$dir/ic_launcher_background.png"
  magick "$work/foreground-1536.png" -filter Lanczos -resize "${size}x${size}" \
    -strip "$dir/ic_launcher_foreground.png"
done
echo "Android launcher icon layers rendered into $res/mipmap-*"
