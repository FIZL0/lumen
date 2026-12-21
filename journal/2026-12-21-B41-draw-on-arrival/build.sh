#!/usr/bin/env bash
# Builds and signs lumen for the phone, and installs it over the one there (its pairing stays).
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
log=target/b41-build.log
journal/2026-12-21-B38b-stream-lag/ios-linux-build.sh target/iphone-check/Lumen.ipa target/iphone-check/new.ipa >"$log" 2>&1 ||
  { grep -A8 "^error" "$log"; exit 1; }
mv target/iphone-check/new.ipa target/iphone-check/Lumen.ipa
scripts/iphone-check.sh sign && . scripts/iphone-check.sh && u install "$out/Lumen-signed.ipa" --as-is
