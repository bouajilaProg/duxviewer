# DuxViewer kanban

Each completed card is committed separately. Validation evidence and limitations are recorded here and in the README.

## To do

- [ ] **02 · Local services:** terminal + rotating file logs, settings/history, natural folder navigation, tests.
- [ ] **03 · Document engines:** PDFium, docboss Word rendering, Excel/CSV reading, bounded page cache, backend tests.
- [ ] **04 · GPUI application:** welcome, document and spreadsheet pages; asynchronous loading; opening and folder navigation; reading controls.
- [ ] **05 · Reading workflow:** search, copy, sheet switching, position restoration, keyboard access, error recovery.
- [ ] **06 · Distribution:** bundled PDFium preparation, licenses, README, clean build and release workflow.
- [ ] **07 · Verification and publication:** formatting, tests, lint/build, runtime checks, public GitHub repository and push.

## In progress

None.

## Done

- [x] **01 · Foundation:** recorded the implementation plan, module structure, scope, and visual draft direction.

## Architecture

- `src/app`: application state, actions and GPUI lifecycle.
- `src/pages`: welcome, paged documents, spreadsheet presentation.
- `src/lib/document`: format detection, shared models and engine dispatch.
- `src/lib/backends`: PDF, Word, Excel and CSV adapters.
- `src/lib/services`: logging, history/settings, folder navigation.
- `src/lib/cache`: bounded rendered-page cache.

## Scope and acceptance

Linux first. Local read-only viewing of PDF, DOC/DOCX, XLS/XLSX and CSV. No source-file writes, formula calculation or macro execution. Runtime engines are compiled in or shipped beside the binary; no runtime downloads. Recent files and same-folder previous/next navigation are required. Both terminal and persistent rotating file logs are enabled by default.

Visible work takes priority; stale asynchronous results must not replace newer files. Cache memory is bounded. Large CSV files use indexed records rather than a full in-memory grid. Office layout fidelity is best effort and must be documented honestly.

## Validation plan

Exercise natural sorting and folder boundaries, history persistence and missing files, multiline CSV and delimiter handling, workbook cell values, Word layout/rendering, PDF rendering, cache eviction, stale task handling, logging, malformed files, source immutability and packaging. Run formatting, tests, clippy and a real application launch. Record unavailable checks rather than claiming success.
