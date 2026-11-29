#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)-$(uname -m)" != Linux-x86_64 ]]; then
    echo 'This installer requires x86_64 Linux. On Windows, use scripts/install.ps1.' >&2
    exit 1
fi

base_url=https://github.com/bouajilaProg/duxviewer/releases/latest/download
package=duxviewer-linux-x86_64
archive="$package.tar.gz"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
bin_dir="$HOME/.local/bin"
app_dir="$data_dir/duxviewer"
launcher="$bin_dir/duxviewer"

mkdir -p "$data_dir" "$bin_dir"
if [[ -e "$launcher" || -L "$launcher" ]] && [[ "$(readlink "$launcher" || true)" != "$app_dir/duxviewer" ]]; then
    echo "An existing launcher at $launcher would be overwritten. Move it and rerun the installer." >&2
    exit 1
fi

stage=$(mktemp -d "$data_dir/.duxviewer-install.XXXXXXXX")
cleanup() {
    if [[ -d "$stage/previous" && ! -e "$app_dir" ]]; then
        mv -- "$stage/previous" "$app_dir" || return
    fi
    rm -rf -- "$stage"
}
trap cleanup EXIT

curl --fail --silent --show-error --location --retry 3 "$base_url/$archive" -o "$stage/$archive"
curl --fail --silent --show-error --location --retry 3 "$base_url/$archive.sha256" -o "$stage/$archive.sha256"
read -r expected _ < "$stage/$archive.sha256"
actual=$(sha256sum "$stage/$archive")
if [[ "${actual%% *}" != "$expected" ]]; then
    echo 'Download checksum mismatch. Rerun the installer to retry.' >&2
    exit 1
fi
tar -xzf "$stage/$archive" -C "$stage"
candidate="$stage/$package"
test -x "$candidate/duxviewer"
test -f "$candidate/lib/libpdfium.so"

# Install Ubuntu runtime libraries only when the executable or PDFium cannot link.
if ldd "$candidate/duxviewer" "$candidate/lib/libpdfium.so" 2>&1 | grep -F '=> not found' >&2; then
    if [[ -r /etc/os-release ]]; then
        . /etc/os-release
    fi
    if [[ "${ID:-}" == ubuntu && "${VERSION_ID:-}" == 24.04 ]]; then
        sudo apt-get update
        sudo apt-get install -y libfontconfig1 libfreetype6 libwayland-client0 \
            libwayland-cursor0 libwayland-egl1 libxkbcommon0 libxkbcommon-x11-0 \
            libxcb1 libx11-6 libvulkan1 libssl3t64
    else
        echo 'Install the missing runtime libraries with your distribution package manager, then retry.' >&2
        exit 1
    fi
fi
"$candidate/duxviewer" --version

if [[ -e "$app_dir" ]]; then
    mv -- "$app_dir" "$stage/previous"
fi
mv -- "$candidate" "$app_dir"
if [[ ! -L "$launcher" ]]; then
    ln -s -- "$app_dir/duxviewer" "$launcher"
fi
printf 'Installed. Run "%s" to open DuxViewer.\n' "$launcher"
