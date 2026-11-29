# DuxViewer

[![GitHub stars](https://img.shields.io/github/stars/bouajilaProg/duxviewer?style=flat&logo=github)](https://github.com/bouajilaProg/duxviewer/stargazers) [![Issues](https://img.shields.io/github/issues/bouajilaProg/duxviewer?style=flat&logo=github)](https://github.com/bouajilaProg/duxviewer/issues) [![License: MIT](https://img.shields.io/badge/license-MIT-brightgreen?style=flat)](LICENSE) [![Build Status](https://img.shields.io/github/actions/workflow/status/bouajilaProg/duxviewer/check.yml?branch=main&style=flat&logo=github)](https://github.com/bouajilaProg/duxviewer/actions/workflows/check.yml) [![Latest release](https://img.shields.io/github/v/release/bouajilaProg/duxviewer?style=flat&logo=github)](https://github.com/bouajilaProg/duxviewer/releases/latest) [![Rust](https://img.shields.io/badge/Rust-1.90%2B-orange?style=flat&logo=rust)](https://www.rust-lang.org/)

DuxViewer is a local, read-only desktop viewer for PDF, Word, Excel, and CSV files. It runs offline on Linux and Windows x86_64.

[**DuxViewer website**](https://bouajilaprog.github.io/duxviewer/) · [Downloads and demo](https://bouajilaprog.github.io/duxviewer/#download) · [Contribute and read the docs](https://bouajilaprog.github.io/duxviewer/contribute.html)

## Download & Install

**Linux x86_64** — download and run the Bash installer:

```sh
curl -fL https://raw.githubusercontent.com/bouajilaProg/duxviewer/main/scripts/install.sh -o duxviewer-install.sh && bash duxviewer-install.sh
```

Launch with `~/.local/bin/duxviewer`. On Ubuntu 24.04 the script uses `sudo` if it detects missing linked libraries. A working Vulkan driver is required.

**Windows x86_64** — run this in 64-bit Windows PowerShell:

```powershell
$installer = Join-Path $env:TEMP 'duxviewer-install.ps1'
Invoke-WebRequest -UseBasicParsing https://raw.githubusercontent.com/bouajilaProg/duxviewer/main/scripts/install.ps1 -OutFile $installer -ErrorAction Stop
powershell.exe -NoProfile -ExecutionPolicy Bypass -File $installer
```

If you create the shortcut, open **DuxViewer** from the Start menu. Otherwise, launch it from your local Programs folder. If the Microsoft Visual C++ runtime needs installing, Windows prompts for administrator approval.

The installers verify the archive, show progress, and ask before replacing an existing installation. They offer to use a package and its matching checksum from Downloads and to create a desktop menu entry or Start menu shortcut.

Prefer to extract the app yourself? Get the Linux `.tar.gz` or Windows `.zip` from the [latest release](https://github.com/bouajilaProg/duxviewer/releases/latest). Keep the executable beside its `lib/` folder. Linux release builds target Ubuntu 24.04 or compatible systems with Vulkan drivers. Windows 10/11 needs DirectX 11 capable graphics.

## Developer setup

Install Rust 1.90 or newer. Clone the repository:

```sh
git clone https://github.com/bouajilaProg/duxviewer.git
cd duxviewer
```

### Linux dependencies

#### Debian / Ubuntu / Linux Mint / Pop!_OS
```sh
sudo apt update
sudo apt install -y build-essential pkg-config libfontconfig1-dev \
    libfreetype6-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
    libxcb1-dev libx11-dev libvulkan-dev libssl-dev
```

#### Arch Linux / Manjaro / EndeavourOS
```sh
sudo pacman -S --needed base-devel pkgconf fontconfig freetype2 wayland \
    libxkbcommon libxcb libx11 vulkan-headers vulkan-icd-loader openssl
```

#### Fedora / RHEL
```sh
sudo dnf install -y gcc gcc-c++ pkgconfig fontconfig-devel freetype-devel \
    wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel \
    libX11-devel vulkan-loader-devel openssl-devel
```

Bundle PDFium and run a sample document:

```sh
bash scripts/bundle-pdfium.sh
cargo run --locked -- examples/samples/annual_report.pdf
```

### Windows dependencies

Install the Visual Studio C++ build tools, Windows SDK (including `fxc.exe`), PowerShell 7, and Python 3 for packaging. Set `GPUI_FXC_PATH` to the SDK's x64 `fxc.exe` if GPUI cannot find it.

```powershell
pwsh -File scripts/bundle-pdfium.ps1
cargo run --locked -- examples/samples/annual_report.pdf
```

The bundling scripts fetch pinned PDFium binaries and verify their checksums. Debug builds resolve PDFium from `vendor/pdfium/lib`. For an unpackaged release build, point `DUXVIEWER_PDFIUM` at the library explicitly or use the platform packaging script.

### Installer options

Pass `--archive FILE` on Linux or `-ArchivePath FILE` on Windows to use an explicit local archive. Put its matching `.sha256` file beside it. For unattended replacement, pass `--yes` or `-Yes`. Add `--desktop` or `-Shortcut` to create the corresponding menu entry.

## Checks and diagnostics

```sh
cargo fmt --all -- --check
cargo test --locked
cargo test --locked renders_pdf -- --ignored
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
```

`cargo run --locked -- --inspect examples/samples/annual_report.pdf` opens the file and renders the first page without a desktop session. Use `cargo run --locked -- --log-dir` to locate the logs. Set `RUST_LOG=duxviewer=debug,warn` for more detail.

See [CONTRIBUTING.md](CONTRIBUTING.md) for optional fixtures and [the verification record](docs/VERIFICATION.md) for checks and limitations.

## Packaging and releases

- Linux — `bash scripts/package.sh` writes `dist/duxviewer-linux-x86_64.tar.gz`.
- Windows — `pwsh -File scripts/package.ps1` writes `dist/duxviewer-windows-x86_64.zip`.

Both archives include PDFium, license notices, and a sibling SHA-256 checksum. Push a `v` tag matching the version in [Cargo.toml](Cargo.toml) to trigger the [release workflow](.github/workflows/release.yml). It tests the extracted archives before publishing them. A manual workflow run builds artifacts without publishing a release.

## Project layout

| Path | Purpose |
| --- | --- |
| [src/app/](src/app/) | GPUI lifecycle, actions, search state, and branding |
| [src/pages/](src/pages/) | Welcome screen, document view, and spreadsheet view |
| [src/lib/](src/lib/) | Document models, backend adapters, cache, and local services |
| [scripts/](scripts/) | Installers, PDFium bundling, packaging, and utilities |
| [website/](website/) | Static product site and contributor docs landing page |

## Contributing

Read the [contributor guide](CONTRIBUTING.md), [engine notes](docs/ENGINE-NOTES.md), and [distribution docs](docs/DISTRIBUTION.md). The [Contribute page](https://bouajilaprog.github.io/duxviewer/contribute.html) also publishes these docs with the verification record.

DuxViewer is released under the [MIT License](LICENSE).
