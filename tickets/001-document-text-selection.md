# 001 · Select and copy text in PDF and Word documents

Status: Done
Priority: First

## Problem

Users cannot select or copy text, including code snippets, inside PDF, DOC, or DOCX pages.

## Investigation

- `src/pages/document.rs` renders each page as an image. It has search overlays but no text hit testing or selection handlers.
- PDF and Word backends already extract text for search, but expose no shared text geometry API for selection.
- `src/pages/spreadsheet.rs::copy_selection` only copies spreadsheet cells; the existing CopySelection action routes there.

## Planned change

1. Expose page text with character/cluster bounds in page coordinates from PDFium and the Word layout engine. Keep text order and geometry together, including spaces and line breaks.
2. Load selection data asynchronously, scoped to the current document generation. Keep it bounded alongside virtualized page rendering.
3. Add pointer hit testing, forward/backward drag selection, and visible highlights over rendered pages. Convert display coordinates correctly at every zoom and fit mode.
4. Route the copy action to document text selection for paged documents while preserving spreadsheet copying. Clear stale selection when opening or closing documents.
5. Preserve Unicode, indentation and line breaks as supported by source extraction. Handle ligatures and complex text clusters explicitly. Image-only PDFs have no selectable text without OCR; OCR is outside this ticket.

## Acceptance checks

- Select a word, partial line, and multiline code snippet in a PDF and a Word document, then copy the selected text to the clipboard.
- Verify forward/backward drags and selection spanning pages.
- Verify highlight alignment after zoom, fit-width, fit-page, scrolling, and display scaling.
- Verify Unicode, whitespace, blank pages, and document switching; stale asynchronous work must not restore an old selection.
- Verify search highlighting, scrolling, Ctrl+wheel zoom, and spreadsheet copying still work.
- Add focused tests for text ranges, coordinate mapping and backend extraction; run formatting, Rust checks and relevant tests, then perform desktop interaction checks where available.

## Result and verification

Implemented page text geometry in PDF/Word backends, asynchronous bounded caching, forward/reverse drag and Shift-click selection, highlights, Ctrl+C, Ctrl+A, and Escape. Opening a document or returning home clears selection data; stale worker completions are rejected by document generation. Spreadsheet copying keeps its existing route.

Verified on Linux Wayland/Hyprland using the running app and clipboard inspection: PDF forward/reverse drag, PDF/Word select-all across two pages, Word line copying, Unicode extraction, and highlight alignment after zoom and fit-page. Unit tests cover UTF-8 boundaries, cluster spans, reversed page ranges, whitespace, blank text, page breaks, backend geometry and invalid page indices.

`cargo test --locked`: 25 passed, 6 optional checks ignored. `cargo test --locked pdf -- --include-ignored`: 4 passed. Formatting and strict Clippy pass. Windows, display scaling on a different monitor, retry failures and exhaustive rapid-switch interaction checks were not exercised.

No edge-drag auto-scroll or OCR is included. Complex Word runs are selected as units because the engine provides no character cluster mapping. See `docs/limitations.md` for extraction and memory limits.
