#!/usr/bin/env bash
set -euo pipefail

yes=false
desktop=false
local_archive=
while (( $# )); do
    case "$1" in
        --yes) yes=true; shift ;;
        --desktop) desktop=true; shift ;;
        --archive)
            if (( $# < 2 )); then echo 'Supply a path after --archive.' >&2; exit 2; fi
            local_archive=$2; shift 2 ;;
        *) echo "Usage: $0 [--yes] [--desktop] [--archive FILE]" >&2; exit 2 ;;
    esac
done

color= reset=
if [[ -t 1 && ! -v NO_COLOR && "${TERM:-}" != dumb ]]; then
    color=$'\e[1;33m'
    reset=$'\e[0m'
fi
log() { printf '%s[DuxViewer]%s %s\n' "$color" "$reset" "$1"; }
confirm() {
    local answer
    [[ -t 0 ]] || return 1
    printf '%s [y/N] ' "$1"
    read -r answer && [[ "$answer" == [yY] || "$answer" == [yY][eE][sS] ]]
}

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

log 'Checking platform and install location.'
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
    log 'Removed temporary files.'
}
trap cleanup EXIT

downloaded="$HOME/Downloads/$archive"
if [[ -z "$local_archive" && -f "$downloaded" && -f "$downloaded.sha256" ]] && ! $yes &&
    confirm "Use the package found at $downloaded?"; then
    local_archive=$downloaded
fi

if [[ -n "$local_archive" ]]; then
    log "Reading local package and checksum from $local_archive."
    if [[ ! -f "$local_archive" || ! -f "$local_archive.sha256" ]]; then
        echo 'Keep the archive and its matching .sha256 file in the same folder.' >&2
        exit 1
    fi
    cp -- "$local_archive" "$stage/$archive"
    cp -- "$local_archive.sha256" "$stage/$archive.sha256"
else
    log 'Downloading the latest Linux package from GitHub.'
    curl --fail --show-error --location --retry 3 --progress-bar "$base_url/$archive" -o "$stage/$archive"
    log 'Package downloaded. Fetching its checksum.'
    curl --fail --silent --show-error --location --retry 3 "$base_url/$archive.sha256" -o "$stage/$archive.sha256"
fi
log 'Verifying SHA-256 checksum.'
read -r expected _ < "$stage/$archive.sha256"
actual=$(sha256sum "$stage/$archive")
if [[ "${actual%% *}" != "$expected" ]]; then
    echo 'Download checksum mismatch. Rerun the installer to retry.' >&2
    exit 1
fi
log 'Checksum verified. Extracting the package.'
tar -xzf "$stage/$archive" -C "$stage"
candidate="$stage/$package"
test -x "$candidate/duxviewer"
test -f "$candidate/lib/libpdfium.so"

log 'Package extracted. Checking runtime libraries.'
# Install Ubuntu runtime libraries only when the executable or PDFium cannot link.
if ldd "$candidate/duxviewer" "$candidate/lib/libpdfium.so" 2>&1 | grep -F '=> not found' >&2; then
    if [[ -r /etc/os-release ]]; then
        . /etc/os-release
    fi
    if [[ "${ID:-}" == ubuntu && "${VERSION_ID:-}" == 24.04 ]]; then
        log 'Installing missing Ubuntu libraries. sudo may prompt for your password.'
        sudo apt-get update
        sudo apt-get install -y libfontconfig1 libfreetype6 libwayland-client0 \
            libwayland-cursor0 libwayland-egl1 libxkbcommon0 libxkbcommon-x11-0 \
            libxcb1 libx11-6 libvulkan1 libssl3t64
    else
        echo 'Install the missing runtime libraries with your distribution package manager, then retry.' >&2
        exit 1
    fi
fi
package_version=$("$candidate/duxviewer" --version)
log "Package version: $package_version."
if [[ -e "$app_dir" ]]; then
    installed_version=$("$app_dir/duxviewer" --version 2>/dev/null) || installed_version='unknown'
    log "Existing installation: $installed_version ($app_dir)."
    action=Install
    [[ "$installed_version" != "$package_version" ]] || action=Reinstall
    if ! $yes && ! confirm "$action $package_version over the existing installation?"; then
        log 'Installation cancelled. Your existing copy is still installed.'
        exit 0
    fi
fi

log "Installing into $app_dir."
if [[ -e "$app_dir" ]]; then
    mv -- "$app_dir" "$stage/previous"
fi
mv -- "$candidate" "$app_dir"
if [[ ! -L "$launcher" ]]; then
    ln -s -- "$app_dir/duxviewer" "$launcher"
fi
log "Command launcher ready at $launcher."

if $desktop || { ! $yes && confirm 'Create or refresh a desktop menu entry?'; }; then
    apps_dir="$data_dir/applications"
    # Exec requires quoting and a separate layer of desktop-entry string escaping.
    exec_path=${launcher//\\/\\\\}
    exec_path=${exec_path//\"/\\\"}
    exec_path=${exec_path//\$/\\\$}
    exec_path=${exec_path//\`/\\\`}
    exec_path=${exec_path//%/%%}
    exec_path=${exec_path//\\/\\\\}
    icon_path=${app_dir//\\/\\\\}/assets/duck.svg
    mkdir -p "$apps_dir"
    cat > "$apps_dir/duxviewer.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=DuxViewer
Comment=Read PDF, Word, Excel, and CSV files
Exec="$exec_path" %f
Icon=$icon_path
Terminal=false
Categories=Office;Viewer;
EOF
    log "Desktop menu entry ready at $apps_dir/duxviewer.desktop."
else
    log 'Desktop menu entry skipped.'
fi
log "Installation complete. Run $launcher to open DuxViewer."
