# DuxViewer source refactor plan

This plan describes the proposed file moves and the responsibility of each destination. The six splits below are implemented in the working tree. The goal is to make files easier to scan while preserving desktop behavior, CLI behavior, and compatibility with saved preferences and reading history.

## Proposed order

1. Split settings into preferences, storage, and the editor.
2. Split the Files sidebar into address input, navigation, and presentation.
3. Slim down the main app module, starting with menus and the toolbar.
4. Split the paged reader around layout, scrolling, rendering, and selection.
5. Split the spreadsheet reader around the viewport, sheet data, and selection.
6. Extract PDF text ordering and link handling from the PDFium adapter.

## 1. `src/app/settings.rs` → `src/app/settings/`

The original file, now split under its [module entry](../src/app/settings/mod.rs), defines preference types and defaults, reads and writes saved settings, and builds and applies the settings dialog.

| Destination | Responsibility | Why this belongs here |
| --- | --- | --- |
| `src/app/settings/mod.rs` | Declare the settings modules and expose the types and dialog entry point used by the app and readers. | Callers can keep using the existing settings module path. |
| `src/app/settings/preferences.rs` | Define startup, history, and reading preferences, defaults, and zoom handling. | Reading behavior and defaults are easy to find alongside the types they describe. |
| `src/app/settings/storage.rs` | Load and save preferences, normalize saved values, and read older settings formats. | Compatibility and round-trip tests can sit beside the persistence logic. |
| `src/app/settings/editor.rs` | Own the dialog entity, preference draft, subscriptions, navigation, and the Apply action. | Dialog lifecycle and persistence coordination stay with the state owner. |
| `src/app/settings/editor/panels.rs` | Render the startup, reading, and history panels and bind their controls to the draft. | Each settings group can be read without stepping through dialog lifecycle code. |
| `src/app/settings/editor/shortcuts_panel.rs` | Render the shortcut list and capture, clear, and validate bindings. | Shortcut interactions and their conflict display sit together. |

**Implemented.** The six settings tests cover current and legacy settings, shortcut defaults and remaps, and normalization of values read from disk.

## 2. `src/app/files.rs` → `src/app/files/`

The original file, now split under its [module entry](../src/app/files/mod.rs), owns the Files sidebar, its editable address bar, folder navigation and watching, and the drawer and row UI.

| Destination | Responsibility | Why this belongs here |
| --- | --- | --- |
| `src/app/files/mod.rs` | Own `FilesSidebar` state and expose its integration points to `Viewer`. | Folder location, selection, and sidebar size have one owner. |
| `src/app/files/path_input.rs` | Resolve paths, generate suggestions, handle completion keys, and render the address field and suggestions. | An address-bar change can be traced from input through resolution and submission in one file. |
| `src/app/files/navigation.rs` | Browse folders, manage back and forward history, watch the active directory, and find neighboring documents. | Folder transitions and live refreshes share the same navigation state and consistency rules. |
| `src/app/files/view.rs` | Render the rail, drawer, divider, and file rows. Handle resize gestures, active-row centering, and panel visibility. | Sidebar layout and interaction are discoverable together. |

**Implemented.** The eight Files sidebar tests cover address completion, folder history, selected-file tracking, and drawer sizing and scroll centering.

## 3. Slim down `src/app/mod.rs`

The original [app module](../src/app/mod.rs) defines `Viewer` and coordinates desktop startup, document opening, rendering, menus, and reader controls.

| Destination | Responsibility | Why this belongs here |
| --- | --- | --- |
| `src/app/mod.rs` | Retain `Viewer`, its window-level state, and the top-level render and view dispatch. | The app entry file becomes a readable map of desktop responsibilities. |
| `src/app/menu.rs` | Build the top-level menus and wire their actions to the existing handlers. | Menu labels, enablement, and action wiring can be scanned together. |
| `src/app/toolbar.rs` | Build the document toolbar and page and zoom controls. Keep the shared toolbar button helper accessible to its callers. | Responsive toolbar layout and the controls it displays are easy to find. |
| `src/app/open_document.rs` | Handle file dialogs, open and reload requests, background loading, and the document-open sequence for session restore. | Request setup, stale-result checks, and installing the new reader stay together. |
| `src/app/startup.rs` | Initialize GPUI and assets, open the initial window, and route the launch target. | Window creation and startup policy have a dedicated entry point. |

Extract the menu and toolbar before moving document opening and startup. Keep shortcut dispatch contexts intact, especially the paginated zoom context.

**Implemented.** The binary unit suite passed after extracting the menu, toolbar, document opening, and startup. Two unused helpers were removed during the app and paged-reader splits.

## 4. `src/pages/document.rs` → `src/pages/document/`

The original file, now split under its [module entry](../src/pages/document/mod.rs), owns the PDF and Word reader UI, page layout, scroll and bookmark offsets, bitmap loading, and text selection.

| Destination | Responsibility | Why this belongs here |
| --- | --- | --- |
| `src/pages/document/mod.rs` | Compose the document view, page spread, and individual page elements. Use the other modules for geometry, scrolling, and input behavior. | The reader's visual structure stays visible at its entry point. |
| `src/pages/document/layout.rs` | Calculate page and spread geometry, fit and crop margins, and page-to-view coordinates. | Rendering, selection, and links can use the same coordinate calculations. |
| `src/pages/document/scroll.rs` | Own document scroll state, scrollbar calculations, page navigation, and bookmark offset restoration. | Viewport movement and position restoration can be read together. |
| `src/pages/document/render.rs` | Request page bitmaps, handle render cache keys and failures, and apply worker results. | Cache behavior, in-flight requests, and stale results can be reviewed together. |
| `src/pages/document/selection.rs` | Request selectable page text and manage selection, highlighting, and copying. | Text interactions stay with the text cache and cross-page selection rules they use. |

Keep existing layout, margin-crop, scrollbar, and bookmark tests with their respective modules.

**Implemented.** The five paged-reader tests cover spread layout, crop coordinates, scrollbars, and bookmark restoration, including a bookmark offset longer than the current page.

## 5. `src/pages/spreadsheet.rs` → `src/pages/spreadsheet/`

The original file, now split under its [module entry](../src/pages/spreadsheet/mod.rs), builds the Excel and CSV grid, tracks visible cells, loads sheet data, and handles selection and copy.

| Destination | Responsibility | Why this belongs here |
| --- | --- | --- |
| `src/pages/spreadsheet/mod.rs` | Compose the grid, headers, sheet tabs, address controls, and viewport decoration. | The spreadsheet entry point shows what the user sees and how it is wired. |
| `src/pages/spreadsheet/viewport.rs` | Own scroll geometry, visible column calculations, wheel routing, and row prefetch ranges. | Viewport and prefetch calculations can be verified alongside their existing tests. |
| `src/pages/spreadsheet/data.rs` | Switch sheets and request visible data, then apply results to the matching document and sheet. | The data pipeline owns the checks that keep a previous request from populating the current sheet. |
| `src/pages/spreadsheet/selection.rs` | Handle cell-address jumps, keyboard movement, range selection, and clipboard output. | Cell interaction follows one path from navigation through copying. |

**Implemented.** The six spreadsheet viewport tests cover wheel routing, partial columns, reveal and clamp behavior, and buffered reads at the end of a sheet.

## 6. `src/lib/backends/pdf.rs` → `src/lib/backends/pdf/`

The original file, now split under its [module entry](../src/lib/backends/pdf/mod.rs), manages the PDFium worker and implements page rendering, text extraction, search, and annotation link lookup.

| Destination | Responsibility | Why this belongs here |
| --- | --- | --- |
| `src/lib/backends/pdf/mod.rs` | Own PDFium initialization, the worker and request protocol, and the public `PdfDocument` operations. | The PDFium document lifetime and request handling stay visible in one place. |
| `src/lib/backends/pdf/text_order.rs` | Order extracted glyphs into visible lines and build selection spans, including mixed left-to-right and right-to-left text. | Reading-order logic and its tests can be reviewed independently of the worker loop. |
| `src/lib/backends/pdf/links.rs` | Resolve page and URI link targets and calculate their page-relative hit areas. | Annotation handling has a clear home alongside its link tests. |

**Implemented.** The PDF tests cover draw order, mixed-direction text, unpositioned text, links, page rendering, search geometry, and selection geometry.

## How to carry out and record each split

- Make one reviewable move at a time and carry the existing tests with the responsibility they cover. Use the smallest visibility needed by existing callers.
- When converting a file to a directory module, replace the old file with the new `mod.rs` entry point and preserve the existing import path where practical.
- Keep feature behavior and file moves in separate commits. Check the settings migration, folder completion, page geometry, bookmark restoration, sheet switching, and PDF text-order tests as their modules move.
- Run the relevant unit tests after each move, then run the full all-features test suite after each original file has been split. Run desktop or end-to-end checks only with explicit authorization.
- Update the matching table after each split with the filenames that actually landed and a short reason for any departure from the plan. Record the commit and checks run under that section.


## Automated headless checks

[The CLI integration suite](../tests/inspect_cli.rs) launches the compiled binary with `--inspect` in a temporary directory. It checks the JSON contract and source-file preservation for PDF, Word, Excel, CSV, Markdown, TXT, and fallback previews. It also checks that bad arguments and missing files return a failure status and write diagnostics to stderr.

The [CI check workflow](../.github/workflows/check.yml) runs the normal suite and explicitly runs the PDFium-dependent tests after bundling PDFium. The external Excel fixture check still requires the upstream Calamine samples.

## Verification results

- Ran focused tests after each split, then ran the full default suite and an all-features suite with the available optional fixtures.
- The final combined run passed 76 tests, including all six headless CLI tests, the PDFium checks, and the optional Word render using the repository DOCX fixture. The optional Calamine test was filtered out because its upstream fixtures were unavailable.
- Formatting and strict Clippy passed for the default and all-features configurations. A history test assertion was updated to avoid cloning a path for a slice comparison.

## Architectural review follow-up

- The settings editor remains the single GPUI entity for the draft and subscriptions. Apply compares the draft with the original before updating the viewer, so the original preference snapshot does not need to be cloned for that update.
- [The document model](../src/lib/document/opened.rs) now keeps its backend and format fields private. Page and sheet readers borrow metadata slices. The desktop still takes an owned snapshot where it hands data from the document worker to the reader state.
- [Reader](../src/app/tabs.rs) still exposes state for several distinct views. Spreadsheet request and selection state is the next candidate for a dedicated owner. Verify tab parking, request completion for an inactive reader, and sheet dimension refreshes before changing the boundary.
