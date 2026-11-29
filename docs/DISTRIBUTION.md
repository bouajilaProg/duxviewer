# Distribution

GitHub Releases publishes portable x86_64 packages for Linux and Windows. Linux builds run on Ubuntu 24.04 and use GPUI's Vulkan renderer with Wayland or X11. Archives built on other distributions may require a newer glibc. Windows packages use DirectX 11 and may need the Microsoft Visual C++ runtime.

Rust and the Word, CSV, and Excel libraries compile into the executable. Keep the bundled PDFium library beside the executable in its `lib/` folder.

Linux PDFium binary source: bblanchon/pdfium-binaries, Chromium build 8179, `pdfium-linux-x64.tgz`.
SHA-256: `b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b`.

`bash scripts/bundle-pdfium.sh` explicitly downloads and verifies the engine during development/build, never at app runtime. `bash scripts/package.sh` builds and packages the executable, engine, upstream engine notices, dependency license files and metadata. A full license inventory is included in `licenses/dependencies.json`; consult upstream terms before redistributing modified dependencies.

The Windows bundling script uses the corresponding pinned x64 PDFium DLL. Run `pwsh -File scripts/package.ps1` to build and package for Windows. Both platforms include third-party notices and publish SHA-256 checksums.

The packages rely on system graphics drivers and installed fonts. The Linux installer can install missing linked libraries on Ubuntu 24.04. The Windows installer can prompt for administrator approval to install the Microsoft Visual C++ runtime. Both installers accept a local archive with its matching checksum.

For an explicit development override, `DUXVIEWER_PDFIUM` may point to a compatible PDFium shared library. Development builds also check `vendor/pdfium/lib`; release builds only use the app-relative library or the explicit override.

## Installer options

Pass `--archive FILE` on Linux or `-ArchivePath FILE` on Windows to use an explicit local archive. Put its matching `.sha256` file beside it. For unattended replacement, pass `--yes` or `-Yes`. Add `--desktop` or `-Shortcut` to create the corresponding menu entry.
