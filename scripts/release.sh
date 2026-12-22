#!/usr/bin/env bash
# scripts/release.sh [--dry-run] VERSION — release lumen's iOS app (see docs/release.md):
# build the unsigned IPA on Linux, write its AltStore v2 source, create the GitHub release vVERSION on
# FIZL0/lumen with both files, then rebuild the FIZL0 source (FIZL0/apps). --dry-run stops before uploading.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
repo=FIZL0/lumen
dry=
[ "${1:-}" != --dry-run ] || { dry=1; shift; }
version="${1:-}"; version="${version#v}"
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] \
  || { echo "usage: scripts/release.sh [--dry-run] VERSION  (like 0.1.0)" >&2; exit 1; }
tag="v$version"
out="$root/target/ios-release"
mkdir -p "$out"

IOS_BUNDLE_ID=io.github.fizl0.lumen scripts/build-ios-linux.sh "$out/lumen-ios.ipa"

min_os="$(python3 -c 'import sys, yaml; print(yaml.safe_load(open(sys.argv[1]))["options"]["deploymentTarget"]["iOS"])' ios/project.yml)"
jq -n --arg v "$version" --arg date "$(date -u +%Y-%m-%d)" --arg min "$min_os" \
  --arg ipa "https://github.com/$repo/releases/download/$tag/lumen-ios.ipa" \
  --argjson size "$(stat -c %s "$out/lumen-ios.ipa")" \
  --arg src "https://github.com/$repo/releases/latest/download/altstore-source.json" '{
  name: "lumen", identifier: "io.github.fizl0.lumen", sourceURL: $src, website: "https://github.com/FIZL0/lumen",
  apps: [{ name: "lumen", bundleIdentifier: "io.github.fizl0.lumen", developerName: "FIZL0", category: "utilities",
           localizedDescription: "A remote-desktop client for Sunshine and Apollo hosts.",
           iconURL: "https://raw.githubusercontent.com/FIZL0/lumen/main/assets/icon/ios/AppIcon60x60@3x.png",
           versions: [{ version: $v, date: $date, downloadURL: $ipa, size: $size, minOSVersion: $min }] }],
  news: [] }' >"$out/altstore-source.json"
echo "wrote $out/lumen-ios.ipa and $out/altstore-source.json"

if [ -n "$dry" ]; then echo "dry run: nothing uploaded"; exit 0; fi
gh release create "$tag" -R "$repo" --target "$(git rev-parse HEAD)" --title "lumen $version" \
  --notes "lumen $version for iPhone and iPad (unsigned IPA). AltStore / SideStore source: https://github.com/$repo/releases/latest/download/altstore-source.json" \
  "$out/lumen-ios.ipa" "$out/altstore-source.json"
gh workflow run source -R FIZL0/apps
echo "$tag released; FIZL0/apps source rebuilding"
