#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/bundle-pdfium.sh
cargo build --locked --release
package=dist/duxviewer-linux-x86_64
mkdir -p "$package/lib" "$package/licenses/pdfium"
cp target/release/duxviewer "$package/duxviewer"
cp vendor/pdfium/lib/libpdfium.so "$package/lib/"
cp -r vendor/pdfium/licenses/. "$package/licenses/pdfium/"
cp vendor/pdfium/LICENSE "$package/licenses/pdfium/LICENSE"
cp README.md LICENSE "$package/"
cargo metadata --locked --format-version 1 > dist/dependency-metadata.json
python3 scripts/collect-licenses.py dist/dependency-metadata.json "$package/licenses"
tar -czf dist/duxviewer-linux-x86_64.tar.gz -C dist duxviewer-linux-x86_64
sha256sum dist/duxviewer-linux-x86_64.tar.gz > dist/duxviewer-linux-x86_64.tar.gz.sha256
echo 'Package: dist/duxviewer-linux-x86_64.tar.gz'
