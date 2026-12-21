# DuxViewer

![A golden duck in front of a document and a spreadsheet](docs/images/duxviewer-banner.jpg)

[![GitHub stars](https://img.shields.io/github/stars/bouajilaProg/duxviewer?style=flat&logo=github)](https://github.com/bouajilaProg/duxviewer) [![Issues](https://img.shields.io/github/issues/bouajilaProg/duxviewer?style=flat&logo=github)](https://github.com/bouajilaProg/duxviewer/issues) [![License: MIT](https://img.shields.io/badge/license-MIT-brightgreen?style=flat)](LICENSE) [![Build Status](https://img.shields.io/github/actions/workflow/status/bouajilaProg/duxviewer/check.yml?branch=main&style=flat&logo=github)](https://github.com/bouajilaProg/duxviewer/actions/workflows/check.yml) [![Latest release](https://img.shields.io/github/v/release/bouajilaProg/duxviewer?style=flat&logo=github)](https://github.com/bouajilaProg/duxviewer/releases/latest) [![Rust](https://img.shields.io/badge/Rust-1.90%2B-orange?style=flat&logo=rust)](https://www.rust-lang.org/)

DuxViewer is a local, read-only desktop viewer for PDF, Word, Excel, CSV, Markdown, and TXT files. It runs offline on Linux and Windows x86_64.

In PDF and Word documents, drag over text to select it, Shift-click to extend the selection, and press Ctrl+C to copy. Ctrl+A selects all document text; Escape clears the selection. Text selection requires an extractable text layer; scanned PDFs need OCR first.

Open UTF-8 `.md`, `.markdown`, and `.txt` files. Markdown shows formatted headings, lists, code, and local images. Relative image paths are resolved from the Markdown file’s folder. Remote or unavailable images show their alt text when provided. TXT shows literal text and indentation. Files larger than 128 KiB open in a paged source view. Use Find for matching line previews and Ctrl+C to copy selected text with its whitespace. Markdown links appear as text.

Choose **View → Theme** to switch between Light, Dark, Catppuccin Mocha, and Tokyo Night. DuxViewer remembers your choice across restarts.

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

See the [build guide](docs/building.md) for Linux and Windows dependencies, PDFium setup, build commands, checks, and diagnostics.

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
| [themes/](themes/) | Theme palettes bundled into the executable at build time |
| [scripts/](scripts/) | Installers, PDFium bundling, packaging, and utilities |
| [website/](website/) | Static product site and contributor docs landing page |

## Contributing

Start with the [Contribute page](https://bouajilaprog.github.io/duxviewer/contribute.html) or the [contributor guide](CONTRIBUTING.md). See [verification](docs/VERIFICATION.md) for recorded checks and [known limitations](docs/limitations.md) for compatibility details.

DuxViewer is released under the [MIT License](LICENSE).
