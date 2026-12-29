# DuxViewer regression scenarios

For the shorter manual feature checklist, see [DuxViewer feature checklist](feature-checklist.md).

Enter **Working** or **Not Working** in the Status cell after checking each row. Leave it blank until you try it. In Notes, record the fixture, build, OS, and steps when they affect the result. Rows marked as reported regressions describe the expected result. The checklist includes desktop and headless checks.

## Opening files and previews

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| OPEN-01 | Start with no argument and see the welcome screen with default preferences. | |  |
| OPEN-02 | Launch with a file path and see that file open. | |  |
| OPEN-03 | Launch with a folder path and see that folder in the Files sidebar. | |  |
| OPEN-04 | Launch with `.` and see the current directory in the Files sidebar. | |  |
| OPEN-05 | Open the file picker from File → Open. | |  |
| OPEN-06 | Open the file picker from the welcome screen. | |  |
| OPEN-07 | Open the file picker with Ctrl+O. | |  |
| OPEN-08 | Select a file in the picker and see it open. | |  |
| OPEN-09 | Cancel the file picker and keep the current document. | |  |
| OPEN-10 | Drop a file from the desktop onto the viewer to open it. | |  |
| OPEN-11 | Drop multiple files and see the first file open. | |  |
| OPEN-12 | Open a PDF in the page reader. | |  |
| OPEN-13 | Open a DOC in the page reader. | |  |
| OPEN-14 | Open a DOCX in the page reader. | |  |
| OPEN-15 | Open an XLS in the grid. | |  |
| OPEN-16 | Open an XLSX in the grid. | |  |
| OPEN-17 | Open a CSV in the grid. | |  |
| OPEN-18 | Open an .md file as rendered Markdown. | |  |
| OPEN-19 | Open a .markdown file as rendered Markdown. | |  |
| OPEN-20 | Open a .txt file in the text reader. | |  |
| OPEN-21 | Open a supported file whose extension is uppercase. | |  |
| OPEN-22 | Open an unrecognized UTF-8 file and see a plain-text preview. | |  |
| OPEN-23 | Open an unrecognized binary file and see a hex preview. | |  |
| OPEN-24 | Launch with `--text` and see a text preview for a valid text file. | |  |
| OPEN-25 | Launch with `--binary` and see a hex preview for a text file. | |  |
| OPEN-26 | Open a missing path and see an error. | |  |
| OPEN-27 | Open a corrupt PDF that cannot fall back to a preview and see an error. | |  |
| OPEN-28 | Open a password-protected Office fixture and see an error that identifies the password requirement. | |  |
| OPEN-29 | Open a valid document after a failed open. | |  |
| OPEN-30 | Compare fixture bytes before and after viewing to verify read-only access. | |  |

## Files sidebar and folder navigation

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| FILES-01 | Open the Files sidebar with the rail button. | |  |
| FILES-02 | Close the Files sidebar with the rail button. | |  |
| FILES-03 | Toggle the Files sidebar with Ctrl+B. | |  |
| FILES-04 | Drag the sidebar divider to resize the panel. | |  |
| FILES-05 | Resize the window and check that the reader retains usable space. | |  |
| FILES-06 | Open a folder from the native folder picker. | |  |
| FILES-07 | Cancel the folder picker and keep the current directory. | |  |
| FILES-08 | Open a listed subfolder. | |  |
| FILES-09 | Navigate to the parent folder. | |  |
| FILES-10 | Go back to the previous folder. | |  |
| FILES-11 | Go forward after going back. | |  |
| FILES-12 | Open a different folder after going back and check that forward history is discarded. | |  |
| FILES-13 | Enter an absolute folder path and press Enter. | |  |
| FILES-14 | Enter a relative folder path and resolve it from the displayed folder. | |  |
| FILES-15 | Enter a path beginning with ~ and resolve it from the home directory. | |  |
| FILES-16 | Enter a file path in the address bar and open the file. | |  |
| FILES-17 | Focus the folder address with Ctrl+L. | |  |
| FILES-18 | See matching folder suggestions as you type. | |  |
| FILES-19 | See matching supported file suggestions as you type. | |  |
| FILES-20 | Move between path suggestions with the arrow keys. | |  |
| FILES-21 | Complete the selected path with Tab. | |  |
| FILES-22 | Choose a path suggestion with the mouse. | |  |
| FILES-23 | Press Escape while editing a path and restore the displayed path. | |  |
| FILES-24 | Submit a missing folder path and see an error. | |  |
| FILES-25 | See directories listed separately from files. | |  |
| FILES-26 | See unrelated unsupported files filtered out of the list. | |  |
| FILES-27 | See file2 sorted before file10. | |  |
| FILES-28 | Open a listed file with the mouse. | |  |
| FILES-29 | See the open file highlighted after opening it. | |  |
| FILES-30 | See the sidebar follow a file opened from a different folder. | |  |
| FILES-31 | Open the previous file with the toolbar button. | |  |
| FILES-32 | Open the next file with the toolbar button. | |  |
| FILES-33 | Open the previous file with Ctrl+Left. | |  |
| FILES-34 | Open the next file with Ctrl+Right. | |  |
| FILES-35 | See the previous-file button disabled at the first file. | |  |
| FILES-36 | See the next-file button disabled at the last file. | |  |
| FILES-37 | See a newly added supported file appear without reopening the folder. | |  |
| FILES-38 | See a removed file disappear without reopening the folder. | |  |
| FILES-39 | See the empty-folder state for a folder with no supported files or subfolders. | |  |

## Tabs, windows, and application actions

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| TABS-01 | Open a second document into the current tab with that destination selected. | |  |
| TABS-02 | Open a second document in a new tab with that destination selected. | |  |
| TABS-03 | Open a second document in a new window with that destination selected. | |  |
| TABS-04 | Click an inactive tab to switch to its document. | |  |
| TABS-05 | Reopen a file already in a tab and activate that tab. | |  |
| TABS-06 | Switch away and back and see the tab's previous page. | |  |
| TABS-07 | Switch away and back and see the tab's previous zoom. | |  |
| TABS-08 | Close an inactive tab using its close button. | |  |
| TABS-09 | Close the active tab using its close button. | |  |
| TABS-10 | Close the active tab from File → Close tab. | |  |
| TABS-11 | Close the last tab and see the welcome view. | |  |
| TABS-12 | Return Home using the File menu. | |  |
| TABS-13 | Return Home with Ctrl+H. | |  |
| TABS-14 | Copy the current document path using the File menu. | |  |
| TABS-15 | Quit from the File menu. | |  |
| TABS-16 | Quit with Ctrl+Q. | |  |
| TABS-17 | Move focus forward with Tab. | |  |
| TABS-18 | Move focus backward with Shift+Tab. | |  |

## PDF and Word reading

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| PAGE-01 | Draw the first PDF page at the correct aspect ratio. | |  |
| PAGE-02 | Draw the first Word page at the correct aspect ratio. | |  |
| PAGE-03 | Keep page content proportional after resizing the window. | |  |
| PAGE-04 | Recover a failed render with Retry page. | | Requires a controlled render failure. |
| PAGE-05 | Move to the previous PDF page with the toolbar button. | |  |
| PAGE-06 | Move to the next PDF page with the toolbar button. | |  |
| PAGE-07 | Move to the previous Word page with the toolbar button. | |  |
| PAGE-08 | Move to the next Word page with the toolbar button. | |  |
| PAGE-09 | Move to the previous page with Left. | |  |
| PAGE-10 | Move to the next page with Right. | |  |
| PAGE-11 | Move to the previous page with Page Up. | |  |
| PAGE-12 | Move to the next page with Page Down. | |  |
| PAGE-13 | Jump to a valid PDF page number. | |  |
| PAGE-14 | Jump to a valid Word page number. | |  |
| PAGE-15 | Enter page 0 and see a valid-range notice. | |  |
| PAGE-16 | Enter a page number beyond the end and see a valid-range notice. | |  |
| PAGE-17 | Enter nonnumeric page input and see a valid-range notice. | |  |
| PAGE-18 | See the previous-page button disabled on the first page. | |  |
| PAGE-19 | See the next-page button disabled on the last page. | |  |
| PAGE-20 | See the page number update when scrolling into another page. | |  |
| PAGE-21 | Increase the displayed PDF zoom percentage with toolbar +. | | Reported regression. |
| PAGE-22 | Increase the PDF page's displayed size with toolbar +. | | Reported regression. |
| PAGE-23 | Decrease the displayed PDF zoom percentage with toolbar −. | | Reported regression. |
| PAGE-24 | Decrease the PDF page's displayed size with toolbar −. | | Reported regression. |
| PAGE-25 | Keep a centered PDF page from drifting right during repeated zoom. | | Reported regression. |
| PAGE-26 | Keep the reading position stable when zooming an already-panned PDF. | | Reported regression. |
| PAGE-27 | Keep the reading position stable when zooming a PDF in a narrow window. | | Reported regression. |
| PAGE-28 | Zoom in on Word with toolbar +. | |  |
| PAGE-29 | Zoom out on Word with toolbar −. | |  |
| PAGE-30 | Zoom in on a PDF with Ctrl+Plus. | |  |
| PAGE-31 | Zoom out on a PDF with Ctrl+Minus. | |  |
| PAGE-32 | Zoom in on Word with Ctrl+Plus. | |  |
| PAGE-33 | Zoom out on Word with Ctrl+Minus. | |  |
| PAGE-34 | Select Actual size from the zoom menu. | |  |
| PAGE-35 | Select 25% from the zoom menu. | |  |
| PAGE-36 | Select 50% from the zoom menu. | |  |
| PAGE-37 | Select 75% from the zoom menu. | |  |
| PAGE-38 | Select 100% from the zoom menu. | |  |
| PAGE-39 | Select 125% from the zoom menu. | |  |
| PAGE-40 | Select 150% from the zoom menu. | |  |
| PAGE-41 | Select 200% from the zoom menu. | |  |
| PAGE-42 | Select 300% from the zoom menu. | |  |
| PAGE-43 | Stop zooming out at 25%. | |  |
| PAGE-44 | Stop zooming in at 300%. | |  |
| PAGE-45 | Fit a PDF to the reader width using the toolbar. | |  |
| PAGE-46 | Fit an entire PDF page inside the reader using the toolbar. | |  |
| PAGE-47 | Fit a Word document to the reader width using the toolbar. | |  |
| PAGE-48 | Fit an entire Word page inside the reader using the toolbar. | |  |
| PAGE-49 | Fit the reader width from View → Fit width. | |  |
| PAGE-50 | Fit the entire page from View → Fit page. | |  |
| PAGE-51 | Adjust fit when the Files sidebar opens. | |  |
| PAGE-52 | Scroll upward with Up. | |  |
| PAGE-53 | Scroll downward with Down. | |  |
| PAGE-54 | Scroll across page boundaries in continuous mode. | |  |
| PAGE-55 | Display one page at a time in single-page mode. | |  |
| PAGE-56 | Change the scroll speed and observe the new scroll distance. | |  |
| PAGE-57 | Lay out pages in one column. | |  |
| PAGE-58 | Lay out pages in facing spreads. | |  |
| PAGE-59 | Change the gap between pages. | |  |
| PAGE-60 | Crop empty margins with automatic cropping enabled. | |  |
| PAGE-61 | Retain the margins with automatic cropping disabled. | |  |
| PAGE-62 | Keep a blank page present when automatic cropping is enabled. | |  |
| PAGE-63 | Reach the last page with the document scrollbar. | |  |
| PAGE-64 | Pan a zoomed page horizontally. | |  |
| PAGE-65 | Show a PDF internal link's destination on hover when enabled. | |  |
| PAGE-66 | Show a PDF URL link's destination on hover when enabled. | |  |
| PAGE-67 | Hide link destinations on hover when the preference is off. | |  |
| PAGE-68 | Open an internal PDF page preview by clicking a link. | | Requires a build with the `flag` feature. |
| PAGE-69 | Close an internal link preview using Close. | | Requires a build with the `flag` feature. |
| PAGE-70 | Close an internal link preview using Escape. | | Requires a build with the `flag` feature. |

## PDF and Word text selection

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| SELECT-01 | Show a text-selection cursor over selectable page text. | |  |
| SELECT-02 | Select PDF text with a forward drag. | |  |
| SELECT-03 | Select PDF text with a reverse drag. | |  |
| SELECT-04 | Select Word text with a forward drag. | |  |
| SELECT-05 | Select Word text with a reverse drag. | |  |
| SELECT-06 | Extend a selection within a page with Shift-click. | |  |
| SELECT-07 | Extend a selection to another page with Shift-click. | |  |
| SELECT-08 | Select all PDF text with Ctrl+A. | |  |
| SELECT-09 | Select all Word text with Ctrl+A. | |  |
| SELECT-10 | Copy selected PDF text with Ctrl+C. | |  |
| SELECT-11 | Copy selected Word text with Ctrl+C. | |  |
| SELECT-12 | Copy selected document text from the context menu. | |  |
| SELECT-13 | Preserve non-ASCII characters when copying selected text. | |  |
| SELECT-14 | Keep the selection highlight aligned after zooming. | |  |
| SELECT-15 | Keep the selection highlight aligned with cropped page content. | |  |
| SELECT-16 | Clear a selection with Escape. | |  |
| SELECT-17 | Clear the selection when opening another document. | |  |
| SELECT-18 | Retry a failed text extraction with Retry text. | | Requires a controlled extraction failure. |

## Markdown and TXT reader

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| TEXT-01 | Render a Markdown heading. | |  |
| TEXT-02 | Render bold Markdown text. | |  |
| TEXT-03 | Render italic Markdown text. | |  |
| TEXT-04 | Render an unordered list. | |  |
| TEXT-05 | Render an ordered list. | |  |
| TEXT-06 | Render a fenced code block. | |  |
| TEXT-07 | Render a Markdown table. | |  |
| TEXT-08 | Render a local image resolved relative to the document. | |  |
| TEXT-09 | Show alt text for a missing image. | |  |
| TEXT-10 | Show alt text for a remote image. | |  |
| TEXT-11 | Display Markdown link labels as text. | |  |
| TEXT-12 | Increase rendered Markdown size with the zoom-in shortcut. | |  |
| TEXT-13 | Decrease rendered Markdown size with the zoom-out shortcut. | |  |
| TEXT-14 | Reach the right edge of a wide Markdown table after zooming. | | Reported regression. |
| TEXT-15 | Return to the left edge of a wide Markdown table after panning. | |  |
| TEXT-16 | Display TXT whitespace and indentation literally. | |  |
| TEXT-17 | Display Markdown-looking syntax literally in a TXT file. | |  |
| TEXT-18 | Increase TXT text size with zoom. | | Reported regression. |
| TEXT-19 | Decrease TXT text size with zoom. | | Reported regression. |
| TEXT-20 | Open a long Markdown file in the paged source view. | |  |
| TEXT-21 | Open a long TXT file in the paged source view. | |  |
| TEXT-22 | Go to the next source page using the button. | |  |
| TEXT-23 | Go to the previous source page using the button. | |  |
| TEXT-24 | Jump to a source page using the page-number field. | |  |
| TEXT-25 | See the empty-file state for an empty TXT file. | |  |
| TEXT-26 | See the empty-file state for an empty Markdown file. | |  |
| TEXT-27 | Select rendered Markdown text by dragging. | |  |
| TEXT-28 | Copy rendered Markdown text with its whitespace. | |  |
| TEXT-29 | Select TXT text by dragging. | |  |
| TEXT-30 | Copy TXT with its indentation and line breaks. | |  |

## Excel and CSV grids

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| GRID-01 | Display saved values in an XLS sheet. | |  |
| GRID-02 | Display saved values in an XLSX sheet. | |  |
| GRID-03 | Switch to the second sheet using its sheet tab. | |  |
| GRID-04 | Display a saved date as readable text. | |  |
| GRID-05 | Display a cached formula result. | |  |
| GRID-06 | Identify a formula with no cached result. | |  |
| GRID-07 | Show the empty-sheet state when switching to an empty worksheet. | |  |
| GRID-08 | Reset or update the grid selection when switching sheets. | |  |
| GRID-09 | See row numbers aligned with visible rows. | |  |
| GRID-10 | See column labels aligned with visible columns. | |  |
| GRID-11 | Read a CSV with comma auto-detection. | |  |
| GRID-12 | Read a CSV with semicolon auto-detection. | |  |
| GRID-13 | Read a TSV-style CSV with tab auto-detection. | |  |
| GRID-14 | Read a pipe-delimited CSV with pipe auto-detection. | |  |
| GRID-15 | Override the delimiter to comma. | |  |
| GRID-16 | Override the delimiter to semicolon. | |  |
| GRID-17 | Override the delimiter to tab. | |  |
| GRID-18 | Override the delimiter to pipe. | |  |
| GRID-19 | Display a quoted delimiter inside a CSV cell. | |  |
| GRID-20 | Display a quoted multiline CSV field as one cell. | |  |
| GRID-21 | Read the first CSV header or cell correctly when the file has a UTF-8 BOM. | |  |
| GRID-22 | Show and hide the CSV options controls. | |  |
| GRID-23 | Scroll vertically to a distant row. | |  |
| GRID-24 | Scroll horizontally with a trackpad gesture. | |  |
| GRID-25 | Scroll horizontally with Shift+wheel. | |  |
| GRID-26 | Move to earlier columns using the toolbar button. | |  |
| GRID-27 | Move to later columns using the toolbar button. | |  |
| GRID-28 | Drag the horizontal scrollbar to a distant column. | |  |
| GRID-29 | Jump to a valid cell using its A1 reference. | |  |
| GRID-30 | Reject an invalid cell reference. | |  |
| GRID-31 | Reject a cell reference outside the sheet bounds. | |  |
| GRID-32 | Retry a failed row load with Retry rows. | | Requires a controlled row-load failure. |
| GRID-33 | Select one cell with a click. | |  |
| GRID-34 | Extend a rectangular selection with Shift-click. | |  |
| GRID-35 | Show an appropriate cursor at the Excel box-selection target. | | Reported regression. |
| GRID-36 | Move the active cell up with Up. | |  |
| GRID-37 | Move the active cell down with Down. | |  |
| GRID-38 | Move the active cell left with Left. | |  |
| GRID-39 | Move the active cell right with Right. | |  |
| GRID-40 | Extend the selection upward with Shift+Up. | |  |
| GRID-41 | Extend the selection downward with Shift+Down. | |  |
| GRID-42 | Extend the selection left with Shift+Left. | |  |
| GRID-43 | Extend the selection right with Shift+Right. | |  |
| GRID-44 | Keep keyboard movement within the grid bounds. | |  |
| GRID-45 | Copy a single cell using Ctrl+C. | |  |
| GRID-46 | Copy a rectangular cell range as TSV using Ctrl+C. | |  |
| GRID-47 | Copy a range using the Copy button. | |  |
| GRID-48 | Quote cell values containing tabs or line breaks when copying a range. | |  |
| GRID-49 | Increase CSV grid size with zoom. | | Reported regression. |
| GRID-50 | Decrease CSV grid size with zoom. | | Reported regression. |
| GRID-51 | Keep CSV headers aligned after zooming. | | Reported regression follow-up. |
| GRID-52 | Keep CSV selection aligned after zooming. | | Reported regression follow-up. |
| GRID-53 | Increase XLSX grid size with zoom. | | Reported regression. |
| GRID-54 | Decrease XLSX grid size with zoom. | | Reported regression. |
| GRID-55 | Keep XLSX headers aligned after zooming. | | Reported regression follow-up. |
| GRID-56 | Keep XLSX selection aligned after zooming. | | Reported regression follow-up. |

## Find and result navigation

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| FIND-01 | Focus Find from the View menu. | |  |
| FIND-02 | Focus Find with Ctrl+F. | |  |
| FIND-03 | Find a word on a PDF page. | |  |
| FIND-04 | Find a word on a Word page. | |  |
| FIND-05 | Find a line containing a match in Markdown. | |  |
| FIND-06 | Find a line containing a match in TXT. | |  |
| FIND-07 | Find a matching CSV cell. | |  |
| FIND-08 | Find a matching XLSX cell in the active sheet. | |  |
| FIND-09 | Find a match with different letter casing. | |  |
| FIND-10 | See the match count for multiple results. | |  |
| FIND-11 | See a preview for a match late in a long page. | |  |
| FIND-12 | Highlight the matching location on a PDF page. | |  |
| FIND-13 | Highlight the matching grid cell. | |  |
| FIND-14 | Move to the next result using the toolbar button. | |  |
| FIND-15 | Move to the previous result using the toolbar button. | |  |
| FIND-16 | Move to the next result using F3. | |  |
| FIND-17 | Move to the previous result using Shift+F3. | |  |
| FIND-18 | Reveal an off-screen matching document page. | |  |
| FIND-19 | Reveal an off-screen matching spreadsheet row. | |  |
| FIND-20 | Reveal an off-screen matching spreadsheet column. | |  |
| FIND-21 | Show feedback for an empty query. | |  |
| FIND-22 | Show a no-matches state for a query with no hits. | |  |
| FIND-23 | Show a no-searchable-text state for an image-only PDF. | |  |
| FIND-24 | Clear the search with the toolbar clear button. | |  |
| FIND-25 | Clear the search with Escape. | |  |
| FIND-26 | Replace an in-flight search without showing results from the old query. | |  |
| FIND-27 | Switch files while searching without showing results from the old file. | |  |

## Bookmarks, recents, and session history

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| MARK-01 | Add a bookmark for the current page. | |  |
| MARK-02 | See the saved bookmark in the menu. | |  |
| MARK-03 | Open a bookmark and jump to its saved page. | |  |
| MARK-04 | Open a bookmark and restore its saved zoom. | |  |
| MARK-05 | Open a bookmark and restore its saved scroll offset. | |  |
| MARK-06 | Remove a bookmark for the current page. | |  |
| MARK-07 | Keep a bookmark after a restart. | |  |
| MARK-08 | Reopen a file from the welcome screen's recent list. | |  |
| MARK-09 | Reopen a file from the Recent menu. | |  |
| MARK-10 | Remove one file from the recent list. | |  |
| MARK-11 | Clear the entire recent list from the welcome screen. | |  |
| MARK-12 | Clear the entire recent list from the Recent menu. | |  |
| MARK-13 | Keep the recent list within the configured maximum. | |  |
| MARK-14 | Disable recent-file recording in Settings. | |  |
| MARK-15 | Restore a saved PDF page on reopen. | |  |
| MARK-16 | Restore saved PDF zoom on reopen. | |  |
| MARK-17 | Restore a saved text source page on reopen. | |  |
| MARK-18 | Restore a saved spreadsheet sheet on reopen. | |  |
| MARK-19 | Reopen a file from Recent → Session files. | |  |
| MARK-20 | Restore open documents at startup with session restore enabled. | |  |
| MARK-21 | Skip session restore at startup with the preference disabled. | |  |
| MARK-22 | Clear saved reading positions without clearing recents. | |  |
| MARK-23 | Clear session history without clearing recents. | |  |
| MARK-24 | Clear document history on exit with the preference enabled. | |  |
| MARK-25 | Keep private documents out of recents. | |  |
| MARK-26 | Keep private documents out of saved reading positions. | |  |
| MARK-27 | Keep private documents out of session history. | |  |
| MARK-28 | Disable bookmarks while private reading is active. | |  |
| MARK-29 | See the Private reading indicator when enabled. | |  |

## Settings and appearance

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| PREF-01 | Open Settings from the menu bar. | |  |
| PREF-02 | Switch to Startup & opening. | |  |
| PREF-03 | Switch to Reading. | |  |
| PREF-04 | Switch to Shortcuts. | |  |
| PREF-05 | Switch to History & privacy. | |  |
| PREF-06 | Apply a settings change. | |  |
| PREF-07 | Cancel a settings change. | |  |
| PREF-08 | Dismiss Settings with Escape. | |  |
| PREF-09 | Reset settings to defaults and apply. | |  |
| PREF-10 | Hide the welcome screen at startup with the preference disabled. | |  |
| PREF-11 | Restore window size after restart with the preference enabled. | |  |
| PREF-12 | Restore window position after restart with the preference enabled. | | Platform window manager support may vary. |
| PREF-13 | Keep reading-position restoration off when the preference is disabled. | |  |
| PREF-14 | Open a document at the saved custom default zoom. | |  |
| PREF-15 | Open a document in the saved default fit-width mode. | |  |
| PREF-16 | Open a document in the saved default fit-page mode. | |  |
| PREF-17 | Open a document in the saved default actual-size mode. | |  |
| PREF-18 | Remap one shortcut and trigger its action with the new mapping. | |  |
| PREF-19 | Clear a shortcut and check that the old key stops triggering the action. | |  |
| PREF-20 | See conflicting shortcuts identified. | |  |
| PREF-21 | Prevent applying conflicting shortcuts. | |  |
| PREF-22 | Cancel shortcut recording with Escape. | |  |
| PREF-23 | Retain a remapped shortcut after restart. | |  |
| PREF-24 | Keep document navigation shortcuts from stealing typing keys in an input. | |  |
| PREF-25 | Switch to Light and see the new colors. | |  |
| PREF-26 | Switch to Dark and see the new colors. | |  |
| PREF-27 | Switch to Catppuccin Mocha and see the new colors. | |  |
| PREF-28 | Switch to Tokyo Night and see the new colors. | |  |
| PREF-29 | Restore the selected theme after restart. | |  |

## Command-line interface and logging

| ID | Check | Status | Notes |
| --- | --- | --- | --- |
| CLI-01 | Run `--help` and see usage. | |  |
| CLI-02 | Run `--version` and see the app version. | |  |
| CLI-03 | Run `--log-dir` and see the log directory path. | |  |
| CLI-04 | Reject an unknown option with a failure exit code. | |  |
| CLI-05 | Reject `--inspect` with no file argument. | |  |
| CLI-06 | Reject an unexpected second positional path. | |  |
| CLI-07 | Run `--inspect` with no display available. | |  |
| CLI-08 | Get valid JSON on stdout from `--inspect`. | |  |
| CLI-09 | Inspect a PDF and check the page count. | |  |
| CLI-10 | Inspect a PDF and check the first-page render dimensions. | |  |
| CLI-11 | Inspect a DOCX and check the page count. | |  |
| CLI-12 | Inspect a DOCX and check the first-page render dimensions. | |  |
| CLI-13 | Inspect an XLSX and check the sheet dimensions. | |  |
| CLI-14 | Inspect a CSV and check the sheet dimensions. | |  |
| CLI-15 | Inspect Markdown and check the text byte count. | |  |
| CLI-16 | Inspect TXT and check the text byte count. | |  |
| CLI-17 | Inspect a missing file and see a failure exit code. | |  |
| CLI-18 | Write terminal diagnostics to stderr. | |  |
| CLI-19 | Write structured entries to a daily JSONL file. | |  |
| CLI-20 | Change log verbosity with `RUST_LOG`. | |  |
| CLI-21 | Keep terminal logging available when file logging cannot be initialized. | |  |
| CLI-22 | Open the log folder from Help. | |  |
| CLI-23 | Copy the log folder path from Help. | |  |
