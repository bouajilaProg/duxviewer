# Architecture

DuxViewer is a Rust desktop application with a GPUI interface. The entry point starts the application or runs the headless inspection command. Both paths use the same document model.

| Source | Responsibility |
| --- | --- |
| [`src/main.rs`](../src/main.rs) | Initialize local paths and logging, then start GPUI or handle CLI arguments. |
| [`src/app/`](../src/app/) | Coordinate opening files, view state, actions, search, and GPUI lifecycle. |
| [`src/pages/`](../src/pages/) | Present the welcome, paged document, and spreadsheet views. |
| [`src/lib/document/`](../src/lib/document/) | Detect formats and expose pages, text, sheets, and rows through a shared model. |
| [`src/lib/backends/`](../src/lib/backends/) | Read and render documents through format-specific adapters. |
| [`src/lib/services/`](../src/lib/services/) and [`src/lib/cache/`](../src/lib/cache/) | Handle local paths, logging, history, folder navigation, and the bounded page cache. |

[`OpenedDocument::open`](../src/lib/document/opened.rs) dispatches PDFs to PDFium, DOC/DOCX to Docboss, XLS/XLSX to Calamine, and CSV to the Rust CSV reader. PDF and Word adapters return page pixels and extracted text. Excel and CSV adapters provide rows for the grid. Source files are opened for reading. App state and logs have their own local paths.

See [engine notes](ENGINE-NOTES.md) for dependency choices and [known limitations](limitations.md) for format and platform boundaries.
