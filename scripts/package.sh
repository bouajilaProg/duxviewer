#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
build_args=(--locked --release)
package_name=duxviewer-linux-x86_64
case "${1:-}" in
  "") ;;
  --dev)
    DUXVIEWER_DEV_BRANCH=$(git symbolic-ref --quiet --short HEAD) || {
      echo 'Development packages require a checked-out branch.' >&2
      exit 1
    }
    export DUXVIEWER_DEV_BRANCH
    branch_slug=${DUXVIEWER_DEV_BRANCH//[^a-zA-Z0-9._-]/-}
    package_name="duxviewer-dev-$branch_slug-linux-x86_64"
    build_args+=(--features dev-build)
    ;;
  *)
    echo 'Usage: scripts/package.sh [--dev]' >&2
    exit 1
    ;;
esac

bash scripts/bundle-pdfium.sh
cargo build "${build_args[@]}"
package="dist/$package_name"
target_dir=${CARGO_TARGET_DIR:-target}
rm -rf "$package"
mkdir -p "$package/lib" "$package/licenses/pdfium"
install -m755 "$target_dir/release/duxviewer" "$package/duxviewer.new"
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
tar -czf "dist/$package_name.tar.gz" -C dist "$package_name"
(cd dist && sha256sum "$package_name.tar.gz" > "$package_name.tar.gz.sha256")
echo "Package: dist/$package_name.tar.gz"
