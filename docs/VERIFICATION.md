# Verification record

## Text selection follow-up, 2026-12-05

`cargo test --locked`: 25 passed, 6 optional checks ignored. `cargo test --locked pdf -- --include-ignored`: all 4 PDF checks passed with bundled PDFium. Formatting and `cargo clippy --locked --all-targets -- -D warnings` passed.

The running Linux Wayland/Hyprland app was checked with native input and clipboard inspection: forward/reverse PDF selection copied `DuxViewer duck fixture`; Ctrl+A copied both PDF pages; Word drag selection copied `Synthetic fixture. Search for duck.`; Word select-all included both pages and Arabic text. Screenshots confirmed selection alignment after zoom and fit-page. Unicode byte boundaries, reversed page ranges, whitespace, empty text, geometry and invalid page indices have focused tests. Generation checks and selection clearing on open/home were inspected in code. Windows, other monitor scale factors, injected extraction errors and exhaustive rapid switching were not tested in this follow-up.

Scoped design review: Hard Gate PASS; Purpose Gate PASS (yellow marks selected text); Liveliness PASS (existing document focus and ENERGY 1 / RHYTHM 1 / MOTION 1 retained); Craftsmanship PASS (existing layout preserved, highlights inspected, copy behavior verified). No new artwork, navigation or decorative styling was introduced.

Local verification on 2026-11-27. This records executed checks and practical limits, not Office-equivalent fidelity.

Engine probes so far: PDFium opened a generated PDF and rendered at 600px wide; docboss rendered an upstream rich DOCX at 596 × 842 with zero raster diagnostics. Calamine opened upstream XLS and XLSX fixtures. Unit tests cover CSV quotes/multiline/BOM, sparse CSV seeks, delimiter overrides, history, folder ordering, invalid headers, Excel missing formula results and cache eviction.

`cargo test --locked`: **20 passed**, 4 explicitly ignored engine/fixture checks. With bundled PDFium and explicit upstream fixture paths, `cargo test --locked -- --include-ignored`: **24 passed, none ignored**. The synthetic Office/CSV integration test compares source bytes before/after opening, reading and rendering. It checks saved Excel formula values, date conversion, missing formula results, an empty sheet, two-page Word layout, and CSV values. Corrupt Office packages and invalid page geometry return controlled errors. Raster requests are capped at roughly 16 million pixels and 16,384px per side. Regression checks cover yellow BGRA branding, Word text after page breaks, and formula-only sheet bounds.

Explicit engine checks passed: bundled PDFium render; synthetic PDF text/render/source integrity and concurrent document ownership; upstream Calamine XLS/XLSX; upstream docboss Word 95 table rendering. An encrypted DOCX returned exit status 1 with a password-required diagnostic, without a crash. External fixtures stayed in temporary directories and are not published.

Formatting, `cargo clippy --locked --all-targets -- -D warnings`, debug build and optimized release build pass. The release executable and packaged executable have matching hashes. The archive checksum validates, the package contains its linked docs/assets and engine notices, and its PDF backend opens/renders from `/tmp` using the app-relative engine, without a development-library override.

## Desktop checks

The actual Linux Wayland/Hyprland application was exercised with native mouse/keyboard events, cropped app screenshots and clipboard inspection. Synthetic inputs and an isolated XDG state directory were used.

| Control / state | Observed result |
| --- | --- |
| Open picker, select Word file | Native portal opens; selected DOCX loads and renders. |
| Cancel picker | Existing document/sheet stays open. |
| Recent files, reopen, Remove, Clear history | Reopens the source; removal works; Clear leaves the empty welcome state and zero persisted entries. |
| Previous / Next file | Navigates CSV, Word, PDF and Excel in folder order; endpoints disable correctly. |
| Folder refresh | Adding a second CSV enables Next file automatically; clicking it opens the new file. |
| Word/PDF pages | Raster images appear with preserved proportions; next/previous, page entry, zoom and fit controls exercised. Fit-page uses measured viewport height. |
| Page text | Second Word page displays `Second page duck.` after fixing continued-paragraph extraction. |
| Search | Worksheet search highlights the matching cell; document search uses per-page text; previous/next controls and escape use the shared result flow. |
| Grid / sheets | Saved values, date text and explicit missing formula results appear. Empty tab shows the empty-sheet state; Data restores the populated grid. |
| CSV delimiters | Comma, semicolon, tab and pipe reload the source; returning to comma restores three columns. |
| Go to cell / selection / copy | B2 selects `42`; extending right copies quoted TSV containing `42` and the adjacent quoted text. |
| Log and document paths | Copy log path returns the isolated log directory; Copy file path returns the actual source path. Daily JSONL logs exist after normal exit. |
| Branding | Colored yellow duck, yellow action/selection accents, compact recent filenames and window title/app ID verified. |

Keyboard focus traversal is being checked separately before final handoff. External OS drag-and-drop, screen-reader announcements, every conditional retry scenario, and opening the log directory in every file manager have not been exhaustively automated. Those paths were inspected in code. The portal emitted a nonfatal zbus properties-cache warning in this desktop session; opening/canceling/selecting still worked.

## Coverage limits

This local verification session did not cover Windows or macOS builds, older-glibc binary compatibility, clean-machine installation, or pixel equivalence to Microsoft Office. The later GitHub release workflow smoke-tests extracted Linux and Windows packages against PDF, DOCX, XLSX, and CSV fixtures. The local archive requires glibc 2.44+; building from source uses the target system's baseline. Word text spacing for complex scripts/layouts is approximate.

See [Benchmarks](benchmarks.md) for the original performance observations.

## Optional fixture checks

Optional upstream-engine fixture checks are ignored in the default suite and require explicit local fixtures:

```sh
DUXVIEWER_FIXTURES=/path/to/calamine/tests cargo test opens_both_excel -- --ignored
DUXVIEWER_WORD_FIXTURE=/path/to/sample.docx cargo test renders_word_fixture -- --ignored
```

Use fixtures you have permission to share or synthetic files. See the [contributor guide](../CONTRIBUTING.md#document-fixtures).
