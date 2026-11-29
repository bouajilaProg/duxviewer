#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/bundle-pdfium.sh
cargo build --locked --release
package=dist/duxviewer-linux-x86_64
rm -rf "$package"
mkdir -p "$package/lib" "$package/licenses/pdfium"
install -m755 target/release/duxviewer "$package/duxviewer.new"
mv -f "$package/duxviewer.new" "$package/duxviewer"
cp vendor/pdfium/lib/libpdfium.so "$package/lib/libpdfium.so.new"
mv -f "$package/lib/libpdfium.so.new" "$package/lib/libpdfium.so"
cp -r vendor/pdfium/licenses/. "$package/licenses/pdfium/"
cp vendor/pdfium/LICENSE "$package/licenses/pdfium/LICENSE"
cp README.md LICENSE CONTRIBUTING.md TODO.md DESIGN.md "$package/"
mkdir -p "$package/docs" "$package/assets"
cp -r docs/. "$package/docs/"
cp assets/duck.svg "$package/assets/"
cargo metadata --locked --format-version 1 > dist/dependency-metadata.json
python3 scripts/collect-licenses.py dist/dependency-metadata.json "$package/licenses"
tar -czf dist/duxviewer-linux-x86_64.tar.gz -C dist duxviewer-linux-x86_64
(cd dist && sha256sum duxviewer-linux-x86_64.tar.gz > duxviewer-linux-x86_64.tar.gz.sha256)
echo 'Package: dist/duxviewer-linux-x86_64.tar.gz'
