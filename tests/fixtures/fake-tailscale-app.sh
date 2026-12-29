#!/bin/sh
# Stands in for the command in the macOS Tailscale app's bundle: without TAILSCALE_BE_CLI=1 the real one opens the
# app instead of answering.
[ "$TAILSCALE_BE_CLI" = 1 ] || { echo "opened the app" >&2; exit 1; }
[ "$*" = "status --json" ] || { echo "unexpected arguments: $*" >&2; exit 2; }
exec cat "${0%/*}/tailscale-status.json"
