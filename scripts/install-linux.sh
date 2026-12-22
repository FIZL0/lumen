#!/usr/bin/env bash
# Installs lumen for this user on Linux, so it opens from the desktop's launcher with its icon.
#
# Usage:
#   scripts/install-linux.sh                 build a release lumen and install it
#   scripts/install-linux.sh --binary PATH   install an already built lumen binary instead of building one
#   scripts/install-linux.sh --uninstall     remove every file the install added
#
# What it installs (nothing outside the user's home, no root):
#   ~/.local/bin/lumen
#   ${XDG_DATA_HOME:-~/.local/share}/applications/lumen.desktop
#   ${XDG_DATA_HOME:-~/.local/share}/icons/hicolor/<size>x<size>/apps/lumen.png, for each size in assets/icon/
#
# The installed desktop file runs lumen by its full path, so the launcher shows it even when ~/.local/bin is
# not on PATH. Uninstall leaves lumen's settings, paired Hosts and Client identity (~/.config/lumen) alone.
#
# Building needs Rust (cargo), pkg-config, clang and the FFmpeg and ALSA development packages: see README.md.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"

bin_dir="$HOME/.local/bin"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
app_file="$data_dir/applications/lumen.desktop"
icon_root="$data_dir/icons/hicolor"
sizes=(16 32 48 64 128 256 512 1024)

usage() {
    sed -n '4,7p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

# Path $1 as a desktop file's Exec value: one quoted argument (the Desktop Entry spec's quoting, % doubled),
# then the string escape every value gets (a backslash doubled).
desktop_exec() {
    local arg="$1"
    arg="${arg//\\/\\\\}"
    arg="${arg//\"/\\\"}"
    arg="${arg//\`/\\\`}"
    arg="${arg//\$/\\\$}"
    arg="${arg//%/%%}"
    arg="\"$arg\""
    printf '%s' "${arg//\\/\\\\}"
}

installed_files() {
    echo "$bin_dir/lumen"
    echo "$app_file"
    local size
    for size in "${sizes[@]}"; do
        echo "$icon_root/${size}x${size}/apps/lumen.png"
    done
}

# Removes folder $1 and its parents while they are empty, up to (not including) $2.
prune_dirs() {
    local dir="$1" stop="$2"
    while [[ "$dir" != "$stop" && "$dir" == "$stop"/* ]]; do
        rmdir "$dir" 2>/dev/null || return 0
        dir="$(dirname "$dir")"
    done
}

uninstall() {
    local file removed=0
    while read -r file; do
        if [[ -e "$file" || -L "$file" ]]; then
            rm -f -- "$file"
            echo "removed $file"
            removed=$((removed + 1))
            # Only the icon size folders are lumen's alone; ~/.local/bin and applications/ are shared.
            prune_dirs "$(dirname "$file")" "$icon_root"
        fi
    done < <(installed_files)
    if [[ "$removed" == 0 ]]; then
        echo "lumen is not installed for this user (nothing to remove)"
    fi
}

binary=""
mode=install
while [[ $# -gt 0 ]]; do
    case "$1" in
        --uninstall) mode=uninstall ;;
        --binary)
            [[ $# -ge 2 ]] || { echo "--binary needs a path" >&2; exit 2; }
            binary="$2"
            shift
            ;;
        -h | --help) usage; exit 0 ;;
        *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
    esac
    shift
done

if [[ "$mode" == uninstall ]]; then
    [[ -z "$binary" ]] || { echo "--uninstall takes no --binary" >&2; exit 2; }
    uninstall
    exit 0
fi

if [[ "$(uname -s)" != Linux ]]; then
    echo "scripts/install-linux.sh is for Linux; see README.md for the other platforms" >&2
    exit 1
fi

if [[ -z "$binary" ]]; then
    command -v cargo >/dev/null || { echo "cargo is not installed: install Rust from https://rustup.rs" >&2; exit 1; }
    echo "building lumen (release); the first build takes a few minutes"
    (cd "$root" && cargo build --release --locked -p lumen-app --bin lumen)
    binary="$root/target/release/lumen"
fi
[[ -x "$binary" ]] || { echo "no lumen binary at $binary" >&2; exit 1; }

install -Dm755 "$binary" "$bin_dir/lumen"
echo "installed $bin_dir/lumen"

for size in "${sizes[@]}"; do
    install -Dm644 "$root/assets/icon/lumen-$size.png" "$icon_root/${size}x${size}/apps/lumen.png"
done
echo "installed the icon under $icon_root"

# The committed desktop file runs plain `lumen`; the installed one names the installed binary, so the entry
# shows even where ~/.local/bin is not on the launcher's PATH.
mkdir -p "$(dirname "$app_file")"
exec_value="$(desktop_exec "$bin_dir/lumen")"
rewritten=0
: >"$app_file.tmp"
while IFS= read -r line || [[ -n "$line" ]]; do
    if [[ "$line" == "Exec=lumen" ]]; then
        line="Exec=$exec_value"
        rewritten=1
    fi
    printf '%s\n' "$line" >>"$app_file.tmp"
done <"$root/assets/linux/lumen.desktop"
if [[ "$rewritten" != 1 ]]; then
    rm -f -- "$app_file.tmp"
    echo "assets/linux/lumen.desktop has no 'Exec=lumen' line to point at the installed binary" >&2
    exit 1
fi
chmod 644 "$app_file.tmp"
mv -f "$app_file.tmp" "$app_file"
echo "installed $app_file"

case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "note: $bin_dir is not on PATH, so the lumen command needs its full path (the launcher works anyway)" ;;
esac
echo "done: open lumen from the launcher, or run lumen. Remove it with scripts/install-linux.sh --uninstall"
