# T105: release script for the iOS app

- Added `scripts/release.sh [--dry-run] VERSION`. It builds the unsigned IPA with `scripts/build-ios-linux.sh`
  (`IOS_BUNDLE_ID=io.github.fizl0.lumen`) into `target/ios-release/lumen-ios.ipa`. It writes `altstore-source.json`
  in the same AltStore v2 shape as opentennis's `tools/release.sh` (on rycs), plus `category: "utilities"`. The
  icon is the 180 px `assets/icon/ios/AppIcon60x60@3x.png` at its raw.githubusercontent.com URL, and
  `minOSVersion` (17.0) comes from `ios/project.yml`. Then it runs `gh release create vVERSION -R FIZL0/lumen`
  with both files and `gh workflow run source -R FIZL0/apps`.
- The version date goes in `versions[].date`, the AltStore v2 field. The task said "versionDate", which is the
  old v1 name.
- Added `docs/release.md`.
- FIZL0/apps: added `lumen` to `REPOS` in `build.sh`, commit "Add lumen to the source", pushed to main.
- Checked: `scripts/release.sh --dry-run 0.1.0` built the IPA and wrote an `altstore-source.json` that `jq .` parses.

**Not verified**: the real `gh release create` upload and the `source` workflow run. Both are left to V1.
