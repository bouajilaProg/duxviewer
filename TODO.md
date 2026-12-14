# DuxViewer kanban

Each card is one reviewable change with its own commit. Move a card to In progress before starting it, then to Done only after its acceptance check passes. Update this board in the same commit as the change. No batching several completed cards into one implementation commit. Record blocked work honestly rather than checking it off.

## To do

### Bootstrap


### Local services


### Document models and readers


### GPUI pages and file workflow


### Distribution and verification

- [ ] **44 · Create public GitHub repository and push.** Use `gh`, confirm public visibility and remote HEAD, and verify no private files or document fixtures were published accidentally.

## In progress

- [ ] **43 · Run desktop smoke checks.** Exercise every shipped control, loading/error states and rapid switching; measure representative large-file memory and first-content latency; record unavailable checks.
















































































## Done

- [x] **46 · Support Markdown and TXT.** Open, read, find, and copy text through the desktop viewer. See [ticket 002](tickets/002-markdown-and-txt-support.md).

- [x] **45 · Select and copy PDF/Word text.** Drag and Shift-click selection, highlights, Ctrl+C, Ctrl+A and Escape; verified with backend tests and Linux desktop clipboard checks. See [ticket 001](tickets/001-document-text-selection.md).

- [x] **38b · Refresh application focus navigation:** bind Tab/Shift+Tab in the viewer context, rerender focus styles and verify keyboard button activation in the desktop app.

- [x] **39b · Package linked documentation:** include README-linked docs and the duck asset, and make archive checksums usable after download.
- [x] **12a · Refresh folder boundaries automatically:** scan the open document's folder in the background every two seconds, discard stale scans and stop with the window.
- [x] **43f · Keep recent files within the window:** display bounded filenames and expose full paths through tooltips instead of oversized path buttons.
- [x] **43d · Keep Word text on its rendered page:** extract laid-out glyph runs so continued paragraphs are searchable on the correct page; add a page-break regression test.
- [x] **43e · Include uncached formulas in sheet bounds:** retain formula-only rows/columns in the grid's used range; test a formula outside the values range.
- [x] **43c · Correct SVG color channels:** convert the brand raster explicitly to GPUI's BGRA format and verify the yellow pixels.
- [x] **39a · Include engine license:** copy PDFium's root license in addition to its third-party notices; verified in the built package.

- [x] **43b · Fix reading-state recovery:** fit pages to the measured viewport, align page jumps to the top, populate searched-cell contents and stop repeated failed row requests.
- [x] **38a · Jump to a grid cell:** parse A1 addresses, validate sheet bounds and move selection/viewport; unit-test invalid and large addresses.
- [x] **43a · Fix duck rendering and window identity:** render the colored duck as an SVG image, set desktop app ID/title and a minimum window size; compile check passed.

- [x] **42 · Verify document integrity and errors.** Source hashes stay unchanged; corrupt/empty/encrypted fixtures return controlled errors; record actual results.
- [x] **41 · Add CI checks.** Formatting, tests, lint and build run with documented dependencies; engine-backed tests explicitly provision their engine.
- [x] **40 · Write user and contributor docs.** README covers install/run, formats and fidelity, shortcuts, logs, privacy, architecture and development commands; add project license.
- [x] **39 · Prepare bundled PDFium.** Explicit packaging step pins version and checksum, includes engine licenses, and produces an app-relative engine path; no runtime downloads.
- [x] **38 · Complete keyboard and focus behavior.** Tab order, Enter/Space, Escape and reading shortcuts work; focus and disabled states are visible.
- [x] **37 · Expose log location.** Open-log-folder and copy-log-path controls work; show failures without replacing the document.
- [x] **36 · Restore reading positions.** Reopen at saved page/sheet/scroll/zoom; clamp positions when a file changes.
- [x] **35 · Add grid search.** Search cell values without blocking interaction; jump to the matching sheet/row/cell.
- [x] **34 · Add document search.** Search extracted text with next/previous result navigation; disclose backend text limitations.
- [x] **33 · Add cell selection and copy.** Keyboard/mouse selection exposes full cell contents and copies tab-separated ranges.
- [x] **32 · Wire sheet switching.** Active tab matches displayed cells; empty sheets have an explicit state; parsing stays off the UI thread.
- [x] **31 · Build the spreadsheet grid.** Row/column headers align; vertical and horizontal viewport rendering handles large dimensions.
- [x] **30 · Virtualize document scrolling.** Render visible pages plus a small buffer; prioritize viewport requests; release obsolete image resources.
- [x] **29 · Add page navigation and zoom.** First/last boundaries work; zoom, fit-width and fit-page respect window resizing.
- [x] **28 · Show a rendered document page.** PDF and Word share the reading surface; preserve aspect ratio; show retryable render failures.
- [x] **27 · Wire previous/next file controls.** Buttons and shortcuts follow folder order, show boundary states and refresh folder contents.
- [x] **26 · Load documents off the UI thread.** Show loading state; a slow earlier request cannot replace a newer file; verify rapid switching.
- [x] **25 · Support file drops.** A supported dropped file opens; unsupported drops show a useful error.
- [x] **24 · Open files from picker and CLI.** Both paths use the same loading flow; canceling the picker preserves the current document.
- [x] **23 · Build the welcome page.** Open-file action and real recent entries; first launch explains how to open a document; no fabricated content.
- [x] **05 · Open a GPUI window.** App starts and closes on Linux; record graphics/build requirements.
- [x] **22 · Bound the page cache.** Evict by byte budget; keys include source identity, page and scale; test eviction and invalidation.
- [x] **21 · Render Word pages.** Connect the validated engine to the page model; verify text, image and table fixtures; document layout differences.
- [x] **20 · Render PDF pages.** Return page count, dimensions and pixels at requested scale; test first/last page and invalid page requests.
- [x] **04 · Validate PDFium loading.** Load a pinned local engine and render one fixture; missing engine produces an actionable error.
- [x] **19 · Read Excel cell values.** Preserve blank cells, dates and saved formula results; missing results are explicit; no recalculation or macros.
- [x] **18 · Read Excel sheet metadata.** List sheets and open the selected sheet; verify XLS and XLSX fixtures.
- [x] **17 · Add CSV parsing options.** Detect likely delimiter; changing delimiter reloads the grid; report invalid encoding with a useful recovery path.
- [x] **16 · Index large CSV files.** Record parser-safe offsets and fetch row windows without storing all cells; test seeking across multiline records.
- [x] **15 · Read CSV records.** Handle quotes, multiline fields, BOM and empty files; fixtures verify exact values.
- [x] **14 · Define page and grid models.** Keep backend types out of page UI; define page sizes, cell coordinates, sheet metadata and reading positions.
- [x] **13 · Detect formats and define errors.** Route supported inputs; reject unsupported/corrupt files clearly; test extension/signature mismatches.
- [x] **12 · Order and navigate folder files.** Natural ordering puts `file2` before `file10`; previous/next stop at boundaries; test deleted-current-file behavior.
- [x] **11 · Scan the current folder.** Return only supported regular files, excluding subfolders; handle mixed-case extensions and unreadable directories.
- [x] **10 · Add history removal.** Remove one entry or clear history without touching source documents; test both operations.
- [x] **01b · Brand direction:** apply the owner's duck branding and yellow accent to the visual specification; use charcoal text for contrast.

- [x] **09 · Persist recent files.** Reopening a path moves it to the front without duplicates; history is bounded and survives restart; test corrupt history recovery.
- [x] **08 · Add rotating file logging.** Terminal output remains enabled; file retention is bounded; unwritable log directory does not prevent startup.
- [x] **07 · Add terminal logging.** Startup and operation failures appear on stderr; `RUST_LOG` changes verbosity.
- [x] **06 · Resolve application directories.** Separate config, state, cache and logs using platform conventions; report directory creation failures.
- [x] **03 · Validate Word engine API.** Identify published docboss reader/layout/raster crates and versions; render one fixture without an office installation; record limitations before integration.
- [x] **02 · Create Rust package and module tree.** `app`, `pages`, and `lib/{document,backends,services,cache}` compile; commit the lockfile.
- [x] **01 · Foundation:** recorded the implementation plan, module structure, scope, and visual draft direction.
- [x] **01a · Refine kanban:** split the broad milestones into independently verifiable cards and require a commit per completed card.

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
