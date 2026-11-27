# DuxViewer

<img src="assets/duck.svg" width="64" height="64" alt="DuxViewer duck" />

A local, read-only document viewer in Rust and GPUI. Duck branding, yellow accents, and a document-first interface. Initial target: **Linux x86_64**. This is an early implementation, not a replacement for Office's complete layout engine.

## What it opens

| Format | Engine | Behavior and limits |
| --- | --- | --- |
| PDF | Bundled PDFium | Continuous pages, zoom/fit, page navigation, text search and a selectable extracted-text view. Scanned PDFs need OCR, which is not included. Password-protected PDFs are not supported yet. |
| DOC / DOCX | docboss, compiled into the app | Paged rendering and text extraction. Complex shapes, fonts, revisions and some legacy content can differ from Word. No LibreOffice installation. |
| XLS / XLSX | Calamine | Virtual row grid, sheet tabs, cell/range copy and current-sheet search. Uses saved formula values; does not recalculate, run macros, or reproduce charts and print layouts. General Excel cell styling is not reproduced. |
| CSV | Rust csv | Sparse record index, virtual rows/columns, automatic delimiter detection with overrides. UTF-8, including BOM; convert other encodings to UTF-8 first. |

Open through the picker, drop a file, or pass its path on the command line. Recent files remember page, zoom, sheet and coarse grid position. Previous/next file navigation reads the containing folder, sorts filenames naturally, skips subfolders, and stops at the ends. Missing files remain removable from history.

## Build and run

Rust 1.90+ and a Linux desktop with a Vulkan-capable graphics driver are required. Building requires the usual C/C++ toolchain, pkg-config, fontconfig/FreeType, Wayland/X11 and xkbcommon development packages. Package names vary by distribution; see [contributor instructions](CONTRIBUTING.md).

```sh
bash scripts/bundle-pdfium.sh
cargo run --locked
cargo run --locked -- /path/to/document.pdf
```

The explicit bundle step downloads a checksum-pinned engine. The running app never downloads an engine or uploads a document. Rust dependencies are downloaded at build time.

```sh
bash scripts/package.sh
tar -xzf dist/duxviewer-linux-x86_64.tar.gz
./duxviewer-linux-x86_64/duxviewer
```

Keep the executable and its `lib/` folder together. The release archive includes PDFium and dependency license notices. See [distribution details](docs/DISTRIBUTION.md). A public source repository does not imply a prebuilt GitHub Release is available.

## Controls

| Action | Shortcut / control |
| --- | --- |
| Open document | Ctrl+O |
| Jump to a cell | Enter an A1 address in Go to cell |
| Recent files | Ctrl+H |
| Previous / next file | Alt+Left / Alt+Right |
| Previous / next page | Page Up / Page Down |
| Zoom | Ctrl+= / Ctrl+− |
| Find | Ctrl+F, then Enter |
| Previous / next search result | Shift+F3 / F3 |
| Select cells | Click; Shift-click or Shift+Arrow to extend |
| Move selected cell | Arrow keys |
| Copy selected cells | Ctrl+C (up to 10,000 cells as quoted TSV) |
| Keyboard focus / activate | Tab, Shift+Tab; Enter / Space |
| Dismiss search/text view | Escape |
| Quit | Ctrl+Q |

Toolbar controls provide fit-width, fit-page and page-number entry. Spreadsheet column controls move the horizontal window without constructing every column. Search is case-insensitive: one result per matching document page, or matching cells on the current sheet, capped at 1,000 results. A missing saved formula result is shown explicitly.

## Logs and local data

Logs go to **stderr and daily JSONL files by default**, with at most seven log files retained. `RUST_LOG=debug` enables verbose diagnostics; `RUST_LOG=duxviewer=debug,warn` narrows them to this app.

```sh
cargo run -- --log-dir
cargo run -- --inspect /path/to/document.pdf
```

`--inspect` opens a document without a window and reports metadata, first-page rendering size where relevant, and elapsed time. It is useful for diagnosing engine/format failures.

On Linux, history/logs use `$XDG_STATE_HOME/duxviewer` (normally `~/.local/state/duxviewer`). Config and cache paths follow XDG conventions. The UI exposes **Logs folder**, **Copy log path**, and **Copy file path**. If file logging fails, terminal logging continues. Normal exits flush the log writer.

Document contents, cell values and passwords are not intentionally logged. Recent history contains full local paths and reading positions; logs can contain parser diagnostics, and verbose third-party logs may include system details. Review logs before sharing them. Clearing history does not delete source files or logs. The viewer never saves source documents, recalculates formulas or runs embedded macros.

## Architecture and performance

```text
src/
  main.rs                 startup and CLI
  app/                    GPUI lifecycle, actions, search state
  pages/                  welcome, document, spreadsheet
  lib/
    document/             shared models and engine dispatch
    backends/             PDF, Word, Excel, CSV adapters
    services/             paths, logging, history, folder navigation
    cache/                byte-bounded page image cache
```

Parsing/rendering runs off the UI thread. Stale file completions are discarded. Documents use virtual page rendering, at most two pending page renders, and a 96 MiB CPU image cache with GPU image eviction. CSV offsets are indexed every 256 records; only a row/column window is retained. Excel loads sheets on demand, but a selected sheet's values/formulas are materialized by Calamine. Word layout may process the full document before first display. These mechanisms are not a claim of constant memory for every input.

Follow the bite-sized [kanban](TODO.md), [engine evaluation](docs/ENGINE-NOTES.md), and [verification record](docs/VERIFICATION.md). See [CONTRIBUTING.md](CONTRIBUTING.md) for checks. MIT licensed application code; third-party engines retain their own licenses.

The locally built archive requires glibc 2.44+. Build from source for an older Linux distribution. Word page text uses the rendered glyph positions to infer word gaps and may differ from the document's logical text for complex scripts or layouts.
