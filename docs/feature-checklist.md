# DuxViewer feature checklist

Mark each feature **Working** or **Not Working** after trying it. Leave the status blank until then. Use Notes for any format or build where the result differs.

See [regression scenarios](regression-scenarios.md) for individual checks and reported regressions.

Tested the existing DuxViewer 0.2.0 DEV main package on Linux/Wayland with an isolated profile. The linked-page-preview development package was also checked for internal link previews.

## Opening and organizing files

| User story | Status | Notes |
| --- | --- | --- |
| User can open DuxViewer to the welcome screen. | Working | Fresh isolated profile displayed the welcome screen. |
| User can open a file with the file picker. | Working | Opened sample.pdf from the welcome screen’s file picker. |
| User can drag and drop a file onto the viewer to open it. | Working | Dropped check.txt from Nemo into the viewer on Wayland. |
| User can open a file by passing its path on the command line. | Working | Launched directly with the path to large.txt. |
| User can view PDF, DOC/DOCX, XLS/XLSX, CSV, Markdown, and TXT files. | Working | Opened all listed formats. DOC and XLS fixtures were converted from the repository samples. |
| User can preview a file as plain text or hex. | Working | Verified raw Markdown with `--text` and hex bytes with `--binary`. |
| User can show, hide, and resize the Files sidebar. | Working | Toggled the Files rail and dragged the divider to widen the sidebar. |
| User can browse folders and go back or forward through folder history. | Working | Entered a subfolder and used both folder history arrows. |
| User can enter a file or folder path and use address bar suggestions to complete it. | Working | Completed a partial DOC path from the suggestions and submitted a full DOCX path. |
| User can open the previous or next file in the folder using the toolbar arrows. | Working | Moved between sample.doc and sample.xls using both toolbar arrows. |
| User can see the folder list update automatically when files are added or removed. | Working | Observed live-update.txt appear and disappear while its folder stayed open. |
| User can switch between documents and close them using tabs. | Working | Switched between open documents and closed a document tab. |
| User can choose whether documents open in the current tab, a new tab, or a new window. | Working | Verified current-tab replacement, new tabs, and a separate window. |
| User can return to the welcome screen from the File menu. | Working | File → Home showed the welcome screen with recent documents. |
| User can copy the current file path from the File menu. | Working | Verified the copied PDF path in the clipboard. |

## PDF and Word

| User story | Status | Notes |
| --- | --- | --- |
| User can view PDF and Word documents as pages. | Working | Rendered sample.pdf, sample.doc, and sample.docx as pages. |
| User can go to the previous or next page using the toolbar arrows. | Working | Used both page arrows on the two-page PDF. |
| User can jump to a page by entering its number. | Working | Entered page 2 in sample.pdf and page 3 in reading-positions.pdf. |
| User can zoom in and out of PDF and Word documents using the toolbar’s **+** and **−** buttons. | Working | Used the toolbar zoom controls on sample.pdf and Word documents. |
| User can zoom in and out of PDF and Word documents using keyboard shortcuts. | Working | Ctrl+= and Ctrl+− initially left page zoom unchanged in the packaged build. Both shortcuts changed zoom in PDF, DOC, and DOCX when retested on Wayland with the fix. |
| User can choose a zoom percentage from the toolbar menu. | Working | Selected 100% from the PDF toolbar menu. |
| User can fit the document to the reader width, fit a whole page, or view it at actual size. | Working | Verified Fit width, Fit page, and Actual size. |
| User can switch between continuous and single-page reading. | Working | Used the Reading settings to change from continuous scrolling to single page. |
| User can switch between a single column and facing pages. | Working | Switched from one column to facing pages and saw pages side by side. |
| User can automatically crop blank page margins. | Working | Enabled cropping and saw the white margins contract on the PDF and Word fixtures. |
| User can hover over a PDF link to see its destination. | Working | Hovering the direct internal link displayed Page 2. |
| User can click an internal PDF link to preview its destination page (requires a build with the `flag` feature). |  | Requires a confirmed `flag` build. The existing main and linked-page-preview packages did not show a preview when clicked. |
| User can select and copy text on PDF and Word pages. | Working | Selected page text and verified clipboard contents from PDF and DOC. |
| User can save, reopen, or remove a page bookmark. | Working | Saved a page bookmark, reopened it from the Bookmarks menu, and removed it. |

## Markdown and TXT

| User story | Status | Notes |
| --- | --- | --- |
| User can view formatted Markdown with local images. | Working | markdown-zoom.md rendered headings, list items, code, and the local image. |
| User can zoom in and out of rendered Markdown with keyboard shortcuts. | Working | Ctrl+= enlarged rendered Markdown and Ctrl+− reduced it. |
| User can read TXT with its original indentation. | Working | check.txt preserved four leading spaces. |
| User can navigate large TXT and Markdown files page by page in the source view. | Working | Paged through large TXT and Markdown fixtures in source view. |
| User can select and copy text from Markdown and TXT. | Working | Verified clipboard text from rendered Markdown and a TXT file. |

## Excel and CSV

| User story | Status | Notes |
| --- | --- | --- |
| User can scroll through spreadsheet rows and columns. | Working | Exercised scrolling on a 400-row, 80-column CSV. |
| User can switch Excel worksheets using the sheet tabs. | Working | Switched between Data and Empty in sample.xlsx. |
| User can view saved cell values, dates, and cached formula results. | Working | Verified numbers, a date, the cached result 63 in XLS, and the missing-result indicator in XLSX. |
| User can open a CSV with automatic delimiter detection or choose a delimiter manually. | Working | Automatically detected the semicolon delimiter in wide.csv. Choosing Comma manually changed the grid to one column. |
| User can jump to a spreadsheet cell by entering its address. | Working | Jumped to CA130 and verified that the grid selected R130C79. |
| User can select a single cell or a range of cells. | Working | Selected a cell and extended the selection to a two-by-two range. |
| User can copy selected cells as tab-separated values. | Working | Verified literal tabs between cells and newlines between rows in the clipboard. |

## Search and history

| User story | Status | Notes |
| --- | --- | --- |
| User can search for text in documents and spreadsheets. | Working | Searched for duck in sample.pdf and Duck in sample.xlsx. |
| User can preview search results and jump to the previous or next result. | Working | Observed highlighted PDF matches and used both result arrows. |
| User can reopen a document from the recent files list. | Working | Closed sample.pdf and reopened it from Recent. |
| User can resume a document at the saved reading position. | Working | reading-positions.pdf resumed on page 3 after restart. |
| User can restore open documents from the previous session at startup. | Working | Restart restored the open tabs. The file opened during private reading was absent. |
| User can clear recent files, saved reading positions, or session history. | Working | Used the three Recent menu clear actions in the isolated profile. |
| User can open documents without recording them in history by enabling private reading. | Working | Opened startup-session-notes.txt in private mode. It appeared in neither Recent nor the restored session. |
| User can set DuxViewer to clear document history on exit. | Working | Enabled Clear all document history on exit and verified empty recent, position, and session lists after quitting. |

## Settings and diagnostics

| User story | Status | Notes |
| --- | --- | --- |
| User can configure startup behavior and whether to remember window size and position. | Working | Changed startup options and enabled remembering window size and position. Geometry restoration was not verified under the tiling compositor. |
| User can set defaults for zoom, scrolling, and page layout. | Working | Applied Actual size, Single page, and Facing pages and observed them on documents. |
| User can change or clear keyboard shortcuts. | Working | Changed Previous page to F9 and cleared Next page. Both settings were retained after applying. |
| User can switch themes and keep the selected theme after restarting. | Working | Dark theme persisted after restarting the build. |
| User can inspect a file from the command line with `--inspect`. | Working | `--inspect` returned PDF metadata including the two-page count. |
| User can read diagnostics in the terminal or rotating log files. | Working | Observed terminal output and read the date-stamped JSONL log. Rollover was not exercised. |
| User can open the log folder or copy its path from the Help menu. | Working | Help opened the log directory and copied its exact path. |
