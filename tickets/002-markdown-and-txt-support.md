# 002 · Support Markdown and TXT files

Status: Backlog
Priority: After ticket 001

## Request

Open and read Markdown and plain-text files in DuxViewer.

## Scope

- Recognize `.md`, `.markdown`, and `.txt` extensions case-insensitively.
- Include these files in file opening, drag-and-drop and folder navigation workflows.
- Provide a read-only text view with selection, copying, scrolling and search.
- Render Markdown headings, paragraphs, lists, links and fenced code blocks; preserve TXT whitespace and Markdown code indentation.
- Define and document encoding handling, empty-file behavior and large-file limits. Show useful errors for unreadable or unsupported text encodings.
- Keep external content loading disabled by default; choose link and image behavior during implementation planning.
- Update format labels, CLI help, error messages and documentation consistently.

## Likely integration points

`src/lib/document/mod.rs`, `src/lib/document/opened.rs`, `src/lib/backends/`, `src/lib/services/folder.rs`, `src/pages/`, `src/app/`, and `src/main.rs`.

## Acceptance checks

- Open Markdown and TXT through each existing entry point and navigate between supported files in a mixed folder.
- Check empty files, UTF-8/Unicode, mixed-case extensions, multiline text and a large fixture.
- Verify Markdown structure and fenced code, TXT whitespace, text selection/copy and search.
- Verify errors remain recoverable and existing PDF, Word and spreadsheet workflows continue to work.

No implementation is requested for this ticket yet.
