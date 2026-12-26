# Releasing lumen's iOS app

Run on the Linux desktop that builds the IPA (see docs/iphone.md for the Swift toolchain and iPhoneOS SDK),
with `gh` logged in as FIZL0:

```
scripts/release.sh --dry-run 0.1.0   # builds target/ios-release/lumen-ios.ipa and altstore-source.json, uploads nothing
scripts/release.sh 0.1.0             # the same, then the release
```

The real run creates the public GitHub release `v0.1.0` on FIZL0/lumen at HEAD (push it first) with
`lumen-ios.ipa` and `altstore-source.json`. Then it runs `gh workflow run source -R FIZL0/apps`, which
rebuilds the FIZL0 sideloading source (https://fizl0.github.io/apps/source.json). That source lists lumen in
`REPOS` in FIZL0/apps `build.sh`. AltStore and SideStore users can add the FIZL0 source, or lumen's own:
`https://github.com/FIZL0/lumen/releases/latest/download/altstore-source.json`.

In an agent-runner release task, only `agent-runner done` may push the task branch, and the release needs that
commit on GitHub. So do a `--dry-run` first, then `done`, then at once the real run in the foreground (under a
minute with a warm build), and check `gh release view vX.Y.Z` before `agent-runner finish`. In the background it is
cut off when the session ends, which is how 0.2.3 was never published. If the upload fails, fix it
and run the script again before `finish` (a half-made release shows as a Draft in `gh release list`).

The IPA is unsigned and uses the bundle id `io.github.fizl0.lumen`. The source takes `minOSVersion` from
`ios/project.yml`.
