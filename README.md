# DuxViewer

<p align="center">
  <img src="assets/duck.svg" width="96" height="96" alt="DuxViewer Duck Logo" />
</p>

<p align="center">
  <strong>A local, ultra-fast, read-only desktop document viewer in Rust and GPUI.</strong><br />
  Featuring signature duck branding, warm yellow accents, and a focused document-first interface.
</p>

<p align="center">
  <a href="#system-requirements">Requirements</a> &bull;
  <a href="#quick-start-setup">Setup & Quick Start</a> &bull;
  <a href="#supported-formats">Supported Formats</a> &bull;
  <a href="#controls-and-shortcuts">Shortcuts</a> &bull;
  <a href="#demo">Demo Video</a> &bull;
  <a href="#architecture">Architecture</a>
</p>

---

## Demo

![DuxViewer Demo](assets/demo.gif)

> 🎙️ **Voice-Over & Video Walkthrough:** Watch the full recording with synchronized male voice narration (Google Gemini 3.1 Flash TTS *Fenrir*) and subtitles at [assets/demo.mp4](assets/demo.mp4) or [assets/demo.webm](assets/demo.webm). Standalone narration audio is available at [assets/voiceover.mp3](assets/voiceover.mp3) (captions in [assets/demo.srt](assets/demo.srt)).
>
> 📁 **Interactive Samples:** Complex multi-page test documents are available in [`examples/samples/`](examples/samples/):
> - `annual_report.pdf` &mdash; 2-page styled technical report with benchmark tables and metrics
> - `quarterly_model.xlsx` &mdash; Multi-sheet budget model with 100 rows, formula calculations, and KPI summary
> - `project_charter.docx` &mdash; Word document with milestone table, typography, and bi-directional Arabic text
> - `transactions.csv` &mdash; 200+ transactional records with varied currencies and quoted multiline notes

---

## What DuxViewer Does

DuxViewer is built for reading documents instantly without launching heavy office suites. It runs completely offline on your local machine, never uploads files, and never modifies source documents.

- **Instant multi-format viewing:** Read PDFs, Word documents (.docx, .doc), Excel workbooks (.xlsx, .xls), and delimited data (.csv).
- **Fast GPU-accelerated rendering:** Powered by GPUI and Vulkan for buttery-smooth panning, virtual scrolling, and rapid layout rendering.
- **Interactive Find & Highlight:** Case-insensitive search across pages and sheets, with prominent yellow highlight rectangles on PDF pages, matching spreadsheet cells, and highlighted text excerpts.
- **Fluid Zoom & Geometry Controls:** Ctrl+Wheel or Ctrl+=/Ctrl+− zoom, Fit Width, Fit Page, and direct editable page jumping (`Page [1] / 23`).
- **Spreadsheet Virtual Grid:** Jump to cell addresses (e.g. `B2`), select cell ranges, copy up to 10,000 cells as quoted TSV (`Ctrl+C`), and navigate between workbook sheets.
- **Folder Navigation:** Move naturally through containing folders (`Alt+Left` / `Alt+Right`) without re-opening the file picker.
- **Persistent Recent History:** Quick `Recent` dropdown menu (`Ctrl+H`), compact labels with full-path tooltips, and automatic reading position memory.
- **Strict Privacy:** Zero telemetry, no cloud services, and read-only source handling.

---

## Supported Formats

| Format | Backend Engine | Capabilities & Boundaries |
| --- | --- | --- |
| **PDF** | Bundled PDFium | Continuous page rasterization, zoom/fit, direct page jumps, text search with highlight boxes, and selectable extracted-text views. Scanned PDFs require external OCR. |
| **DOC / DOCX** | docboss (compiled in) | Paged typography rendering, table formatting, and text extraction without requiring LibreOffice or Microsoft Word. Complex custom shapes and macros are not rendered. |
| **XLS / XLSX** | Calamine | Virtual row grid, multi-sheet tabs, cell selection, range copying, and sheet search. Displays saved formula values; does not execute VBA macros or recalculate formulas. |
| **CSV** | Rust `csv` | Sparse record index, virtual row/column windows, and automatic delimiter detection (comma, semicolon, tab, pipe) with live UI override. UTF-8 encoded. |

---

## System Requirements

- **Operating System:** Linux x86_64 (Wayland or X11)
- **Graphics:** Vulkan-capable graphics driver
- **Rust Toolchain:** Rust 1.90 or newer ([rustup](https://rustup.rs))
- **C/C++ Build Toolchain:** `gcc` / `clang`, `pkg-config`, `make`

### Distribution Packages

Install the required development libraries for your distribution:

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

---

## Quick Start & Setup

### 1. Clone the Repository

```sh
git clone https://github.com/bouajilaProg/duxviewer.git
cd duxviewer
```

### 2. Download Bundled PDFium Engine

DuxViewer uses a pinned, checksum-verified release of PDFium for PDF rendering. Run the bundling script once before building:

```sh
bash scripts/bundle-pdfium.sh
```

This verifies the SHA-256 checksum and places `libpdfium.so` and its license notices in `vendor/pdfium`.

### 3. Build and Run

Run directly with Cargo:

```sh
# Start with the welcome page
cargo run --locked --release

# Or open a document immediately
cargo run --locked --release -- path/to/document.pdf

# Or try with the provided rich sample documents
cargo run --locked --release -- examples/samples/annual_report.pdf
cargo run --locked --release -- examples/samples/quarterly_model.xlsx
```

### 4. Build Standalone Release Package

To generate a standalone portable distribution tarball containing the compiled executable, engine libraries, assets, and licenses:

```sh
bash scripts/package.sh
```

The resulting package is written to `dist/duxviewer-linux-x86_64.tar.gz` alongside its SHA-256 checksum. You can unpack and launch it on any compatible Linux system:

```sh
tar -xzf dist/duxviewer-linux-x86_64.tar.gz
./duxviewer-linux-x86_64/duxviewer
```

*Note: The executable and its `lib/` directory must remain alongside each other.*

---

## Controls and Shortcuts

| Action | Shortcut / Control | Description |
| --- | --- | --- |
| **Open File** | `Ctrl+O` | Opens the native desktop file picker |
| **Recent Files** | `Ctrl+H` | Opens the recent files menu with position restore |
| **Previous / Next File** | `Alt+Left` / `Alt+Right` | Moves between supported documents in the same directory |
| **Previous / Next Page** | `Page Up` / `Page Down` | Scrolls continuous pages |
| **Jump to Page** | Click `Page [X] / Y` | Edit current page number directly and press Enter |
| **Zoom In / Out** | `Ctrl+=` / `Ctrl+−` or `Ctrl+Wheel` | Adjusts zoom in 10% increments (50% to 300%) |
| **Fit Width / Fit Page** | Toolbar buttons | Automatically scales document to window dimensions |
| **Find in Document / Grid** | `Ctrl+F` | Opens search bar; highlights matching text and cells |
| **Next / Prev Search Match** | `F3` / `Shift+F3` | Navigates through matches |
| **Dismiss Search / Popover** | `Escape` | Closes search toolbar or active popovers |
| **Select Grid Cells** | Click or `Shift+Arrow` | Selects spreadsheet cells or ranges |
| **Copy Selection** | `Ctrl+C` | Copies selected cells (up to 10,000 cells) as TSV |
| **Go to Cell** | Enter address in toolbar | Type an A1 coordinate (e.g. `B2`) to jump immediately |
| **Keyboard Focus** | `Tab` / `Shift+Tab` | Cycles keyboard focus between interactive controls |
| **Quit** | `Ctrl+Q` | Closes DuxViewer |

---

## CLI Options & Diagnostics

DuxViewer includes command-line flags for automation and headless troubleshooting:

```sh
# Print the active log directory
cargo run -- --log-dir

# Open a document headlessly to verify parser and rendering performance
cargo run -- --inspect /path/to/document.pdf
```

### Logging & Local Data

- **Log location:** On Linux, logs and reading history are saved to `$XDG_STATE_HOME/duxviewer` (default: `~/.local/state/duxviewer/`).
- **Log rotation:** Daily JSONL log files are retained for up to 7 days.
- **Log level control:** Set `RUST_LOG=duxviewer=debug,warn` or `RUST_LOG=debug` for detailed engine diagnostics.
- **UI access:** The Help menu provides **Open logs folder**, **Copy log path**, and **Copy file path**.

---

## Architecture

```text
src/
  main.rs                 Startup, CLI parsing, and window orchestration
  app/                    GPUI lifecycle, actions, search state, and branding
  pages/                  
    welcome.rs            Welcome view with duck branding and recent history
    document.rs           Virtual document viewport (PDF & Word pages)
    spreadsheet.rs        Virtual row/column grid, cell selector, sheet tabs
  core/
    document/             Shared document models, formats, and engine dispatch
    backends/             Engine adapters (PDFium, docboss, Calamine, csv)
    services/             State, paths, logging, history, and folder navigation
    cache/                Memory-bounded CPU raster cache with eviction
```

- **Off-UI-Thread Processing:** Document loading and page rendering execute asynchronously so the user interface never freezes.
- **Virtual Scrolling & Image Cache:** Documents allocate visible pages plus a minimal buffer, backed by a 96 MiB byte-bounded cache.
- **Streaming Large Data:** CSV files index record offsets periodically; spreadsheets virtualize column and row layout.

---

## Verification & Testing

DuxViewer includes a suite of unit, integration, and engine regression tests:

```sh
# Run standard test suite
cargo test --locked

# Run code formatting check
cargo fmt --all -- --check

# Run linter
cargo clippy --locked --all-targets -- -D warnings

# Run engine fixture tests (including PDFium)
cargo test --locked -- --include-ignored
```

---

## License

DuxViewer application source code is released under the [MIT License](LICENSE). Third-party engines and dependencies retain their own respective licenses (see [licenses](licenses/) or `scripts/collect-licenses.py`).
