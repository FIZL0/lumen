#!/usr/bin/env bash
# Packs a built lumen binary into an unsigned macOS disk image: lumen.app (Info.plist, the binary, and every
# non-system dylib it loads, such as Homebrew's FFmpeg) beside an /Applications link to drag it onto.
# The manual CI workflow (.github/workflows/ci.yml, job "macos-dmg") runs it on macos-15; it also runs
# on any Mac with Xcode's command line tools. macOS only: it needs otool, install_name_tool, codesign and
# hdiutil.
#
# Usage: scripts/macos-dmg.sh <lumen binary> <output folder>
#   e.g. scripts/macos-dmg.sh target/release/lumen target/dmg  ->  target/dmg/lumen-<version>-<arch>.dmg
#
# Build the binary with RUSTFLAGS="-C link-arg=-Wl,-headerpad_max_install_names": the rewritten library
# paths (@executable_path/../Frameworks/...) are longer than Homebrew's, and install_name_tool fails when
# the binary's header has no room for them. install_name_tool's warnings that a signature is now invalid
# are expected: the files are signed again below.
#
# No Developer ID signing and no notarizing. Each changed Mach-O file gets an ad-hoc signature
# (`codesign -s -`), which Apple Silicon needs before it runs any code at all; Gatekeeper still treats the
# app as from an unknown developer (README.md, "macOS").
set -euo pipefail

[ "$#" -eq 2 ] || { echo "usage: $0 <lumen binary> <output folder>" >&2; exit 2; }
bin="$1"
out="$2"
[ -f "$bin" ] || { echo "no binary at $bin" >&2; exit 1; }

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
[ -n "$version" ] || { echo "no workspace version in Cargo.toml" >&2; exit 1; }
arch="$(uname -m)"

mkdir -p "$out"
stage="$out/stage"
rm -rf "$stage"
app="$stage/lumen.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/lumen"
chmod 755 "$app/Contents/MacOS/lumen"
# The app icon: committed, made on Linux by scripts/icons.sh. In before the signing below, which seals it.
cp "$root/assets/icon/lumen.icns" "$app/Contents/Resources/lumen.icns"

frameworks="$app/Contents/Frameworks"

# The libraries a Mach-O file loads that are not part of macOS, one per line, as written in the file.
deps_of() {
  otool -L "$1" | tail -n +2 | awk '{print $1}' |
    grep -v -e '^/usr/lib/' -e '^/System/' -e '^@executable_path/' || true
}

# Where a dependency of $2 (a path in the file, possibly @rpath/ or @loader_path/) is on this machine.
resolve() {
  local dep="$1" from="$2" dir name
  dir="$(dirname "$from")"
  name="$(basename "$dep")"
  case "$dep" in
    @loader_path/*) echo "$dir/${dep#@loader_path/}" ;;
    @rpath/*)
      # Homebrew's libraries rarely use @rpath; look beside the file and in the Homebrew prefixes.
      for d in "$dir" /opt/homebrew/lib /usr/local/lib; do
        if [ -f "$d/$name" ]; then echo "$d/$name"; return; fi
      done
      echo "cannot find $dep (needed by $from)" >&2
      return 1
      ;;
    *) echo "$dep" ;;
  esac
}

# Copy every non-system library into Frameworks, then point each reference at the copy.
queue=("$app/Contents/MacOS/lumen")
fixed=()
while [ "${#queue[@]}" -gt 0 ]; do
  file="${queue[0]}"
  queue=("${queue[@]:1}")
  # The original path of a copied library, so its own @loader_path references resolve where it came from.
  src="$file"
  [ -f "$file.src" ] && src="$(cat "$file.src")"
  # Read the whole list before install_name_tool rewrites the file.
  deps="$(deps_of "$file")"
  while IFS= read -r dep; do
    [ -n "$dep" ] || continue
    name="$(basename "$dep")"
    # A library's own install name is listed first by otool -L; it is fixed with -id below.
    if [ "$file" != "$app/Contents/MacOS/lumen" ] && [ "$name" = "$(basename "$file")" ]; then
      continue
    fi
    if [ ! -f "$frameworks/$name" ]; then
      real="$(resolve "$dep" "$src")"
      real="$(cd "$(dirname "$real")" && pwd -P)/$(basename "$real")"
      echo "bundling $name (from $real)"
      cp -L "$real" "$frameworks/$name"
      chmod 644 "$frameworks/$name"
      echo "$real" > "$frameworks/$name.src"
      queue+=("$frameworks/$name")
    fi
    install_name_tool -change "$dep" "@executable_path/../Frameworks/$name" "$file"
  done <<< "$deps"
  if [ "$file" != "$app/Contents/MacOS/lumen" ]; then
    install_name_tool -id "@executable_path/../Frameworks/$(basename "$file")" "$file"
  fi
  fixed+=("$file")
done
rm -f "$frameworks"/*.src

# The bundled libraries set the oldest macOS the app runs on; Info.plist says it, so an older one tells the
# user why it will not open lumen.
min_macos="$("$here/macos-min-version.sh" needed "$app")"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>lumen</string>
  <key>CFBundleDisplayName</key><string>lumen</string>
  <key>CFBundleIdentifier</key><string>dev.lumen.desktop</string>
  <key>CFBundleExecutable</key><string>lumen</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>lumen</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>${min_macos}</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSLocalNetworkUsageDescription</key>
  <string>lumen connects to the computers you stream from on your network.</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
"$here/macos-min-version.sh" check "$app"

# install_name_tool breaks the signatures it touches; sign the libraries first, then the app around them.
for f in "${fixed[@]}"; do
  [ "$f" = "$app/Contents/MacOS/lumen" ] || codesign --force --sign - "$f"
done
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"

# Nothing outside macOS may be left in any file of the bundle.
for f in "$app/Contents/MacOS/lumen" "$frameworks"/*; do
  [ -f "$f" ] || continue
  left="$(otool -L "$f" | tail -n +2 | awk '{print $1}' |
    grep -v -e '^/usr/lib/' -e '^/System/' -e '^@executable_path/../Frameworks/' || true)"
  if [ -n "$left" ]; then
    echo "$(basename "$f") still loads from outside the app:" >&2
    echo "$left" >&2
    exit 1
  fi
done

ln -s /Applications "$stage/Applications"
dmg="$out/lumen-$version-$arch.dmg"
rm -f "$dmg"
hdiutil create -volname lumen -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dmg"
hdiutil verify "$dmg"
rm -rf "$stage"
echo "$dmg"
