# Building DuxViewer

Install Rust 1.90 or newer with rustfmt and Clippy. You also need Git and curl.

## Clone

```sh
git clone https://github.com/bouajilaProg/duxviewer.git
cd duxviewer
```

## Linux dependencies

These instructions target Linux x86_64, the architecture supported by the PDFium bundling script. Ubuntu 24.04 runs the Linux CI checks. Arch and Fedora / RHEL are documented source-build paths. Package availability may vary by release. Running the GUI requires a desktop session with a working Vulkan driver. Backend tests can run headlessly.

## Debian / Ubuntu

```sh
sudo apt update
sudo apt install -y build-essential pkg-config libfontconfig1-dev \
    libfreetype6-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
    libxcb1-dev libx11-dev libvulkan-dev libssl-dev
```

## Arch Linux

```sh
sudo pacman -S --needed base-devel pkgconf fontconfig freetype2 wayland \
    libxkbcommon libxcb libx11 vulkan-headers vulkan-icd-loader openssl
```

## Fedora / RHEL

```sh
sudo dnf install -y gcc gcc-c++ pkgconfig fontconfig-devel freetype-devel \
    wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel \
    libX11-devel vulkan-loader-devel openssl-devel
```

## Prepare PDFium

```sh
bash scripts/bundle-pdfium.sh
```

The bundling script fetches and verifies the pinned PDFium library. The Word, Excel, and CSV libraries build with Cargo.

## Build and run

```sh
cargo run --locked -- examples/samples/annual_report.pdf
```

`cargo run` builds the debug binary before launching it.

## Package a Linux development build

Run `bash scripts/package.sh --dev` from a branch checkout. The archive name
includes the branch, and the app shows `DEV` and the branch in its top bar.
Click either part of the banner to see a short message about the build. Set
`DUXVIEWER_DEV_FEATURE` when building to supply the feature or issue summary.
For a local development run with the same label:

```sh
DUXVIEWER_DEV_BRANCH="$(git branch --show-current)" \
DUXVIEWER_DEV_FEATURE="Markdown scrolling performance" \
cargo run --locked --features dev-build
```

The standard release packaging command uses the production UI.

## Checks

```sh
cargo fmt --all -- --check
cargo test --locked
cargo test --locked renders_pdf -- --ignored
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
```

## Windows dependencies

Install the Visual Studio C++ build tools, Windows SDK (including `fxc.exe`), PowerShell 7, and Python 3 for packaging. Set `GPUI_FXC_PATH` to the SDK's x64 `fxc.exe` if GPUI cannot find it.

## Prepare PDFium on Windows

```powershell
pwsh -File scripts/bundle-pdfium.ps1
```

## Build and run on Windows

```powershell
cargo run --locked -- examples/samples/annual_report.pdf
```

## Diagnostics and troubleshooting

`cargo run --locked -- --inspect examples/samples/annual_report.pdf` opens the file and renders the first page without a desktop session. Use `cargo run --locked -- --log-dir` to locate the logs. Set `RUST_LOG=duxviewer=debug,warn` for more detail.

If PDFium cannot load, rerun the bundling script for your platform. Debug builds look in `vendor/pdfium/lib`. For an unpackaged release build, point `DUXVIEWER_PDFIUM` at the shared library or use the platform packaging script. Check [distribution](DISTRIBUTION.md) for graphics drivers and runtime dependencies.

See [the verification record](VERIFICATION.md#optional-fixture-checks) for optional upstream fixture checks.
