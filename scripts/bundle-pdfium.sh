#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)-$(uname -m)" != Linux-x86_64 ]]; then
  echo 'This packaging script currently supports Linux x86_64 only.' >&2
  exit 1
fi
version=8179
checksum=b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b
archive_dir=$(mktemp -d)
trap 'rm -rf "$archive_dir"' EXIT
curl --fail --location --retry 3 "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/$version/pdfium-linux-x64.tgz" --output "$archive_dir/pdfium.tgz"
printf '%s  %s\n' "$checksum" "$archive_dir/pdfium.tgz" | sha256sum --check --status
mkdir -p vendor/pdfium
tar -xzf "$archive_dir/pdfium.tgz" -C vendor/pdfium
test -f vendor/pdfium/lib/libpdfium.so
echo "Prepared PDFium $version (verified SHA-256)"
