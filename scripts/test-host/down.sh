#!/usr/bin/env bash
# Stop and remove lumen's virtual test host. See docs/test-host.md.
# Usage: scripts/test-host/down.sh [--purge]
#   --purge  also delete scripts/test-host/state/ (credentials, Sunshine's certificate, paired clients).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
name="${TEST_HOST_NAME:-lumen-test-host}"

if docker container inspect "$name" >/dev/null 2>&1; then
  docker rm -f "$name" >/dev/null
  echo "Removed container $name."
else
  echo "No container named $name."
fi

if [ "${1:-}" = "--purge" ]; then
  rm -rf "$here/state"
  echo "Deleted $here/state."
fi
