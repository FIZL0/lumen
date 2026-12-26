#!/usr/bin/env bash
# Opens the UI lab (lumen --lab) in the Desktop and in the Phone layout, each with one Fake Host, and pictures the
# screen after 20 s. For the CI workflow's "UI lab" job, on Windows (Git Bash) and macOS: it replaces the lab's own
# files, so it runs only where CI is set.
#
# Usage: scripts/lab-run.sh OUT_DIR      (after cargo build -p lumen-app)
# Exit status 1 when lumen exits by itself in either layout, or the screen cannot be pictured.
set -euo pipefail
[ -n "${CI:-}" ] || { echo "lab-run: only for CI: it replaces the UI lab's files" >&2; exit 1; }
out="$1"
mkdir -p "$out"

case "$(uname -s)" in
  Darwin)
    lab="$HOME/Library/Application Support/lumen-lab"
    exe=target/debug/lumen
    picture() { screencapture -x "$1"; }
    ;;
  *)
    lab="$(cygpath -u "$APPDATA")/lumen-lab/config"
    exe=target/debug/lumen.exe
    picture() {
      PICTURE="$(cygpath -w "$1")" powershell -NoProfile -Command '
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
        [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
        $bmp.Save($env:PICTURE)'
    }
    ;;
esac

ok=1
for layout in desktop phone; do
  mkdir -p "$lab"
  cat >"$lab/lab.toml" <<TOML
layout = "$layout"

[[hosts]]
name = "studio-pc"
unique_id = "00000000-0000-0000-0000-000000000001"
http_port = 48123
TOML
  LUMEN_LOG=info "$exe" --lab >"$out/$layout.log" 2>&1 &
  pid=$!
  sleep 20
  picture "$out/$layout.png" || { echo "lab-run: no picture of the $layout layout"; ok=0; }
  if kill -0 "$pid" 2>/dev/null; then
    echo "lab-run: $layout layout: open after 20 s"
    kill "$pid"
  else
    echo "lab-run: $layout layout: lumen exited"
    ok=0
  fi
  wait "$pid" 2>/dev/null || true
  cat "$out/$layout.log"
done
[ "$ok" = 1 ]
