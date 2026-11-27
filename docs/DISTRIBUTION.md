# Distribution

The archive built in this workspace requires **glibc 2.44 or newer**, as verified from the executable's ELF symbol versions. It has been tested on the local Linux desktop only. Build from source on older distributions; the Ubuntu CI build uses its own system baseline. No claim of compatibility with every Linux distribution is made.

The initial package targets Linux x86_64, with GPUI's Vulkan renderer and Wayland/X11 support. Rust and Word/CSV/Excel libraries are compiled into the executable. PDFium is shipped at `lib/libpdfium.so` beside it. Do not copy only the executable out of a release archive.

PDFium binary source: bblanchon/pdfium-binaries, Chromium build 8179, `pdfium-linux-x64.tgz`.
SHA-256: `b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b`.

`bash scripts/bundle-pdfium.sh` explicitly downloads and verifies the engine during development/build, never at app runtime. `bash scripts/package.sh` builds and packages the executable, engine, upstream engine notices, dependency license files and metadata. A full license inventory is included in `licenses/dependencies.json`; consult upstream terms before redistributing modified dependencies.

The package relies on normal OS graphics/windowing libraries and installed fonts. “Self-contained” means no separate office suite, document engine, or runtime download; it does not mean independence from Linux, a Vulkan-capable driver, or system fonts. GPUI does not provide a software-renderer fallback here. Windows/macOS packages are not implemented yet.

For an explicit development override, `DUXVIEWER_PDFIUM` may point to a compatible PDFium shared library. Development builds also check `vendor/pdfium/lib`; release builds only use the app-relative library or the explicit override.
