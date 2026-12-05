# Known limitations

- **Word:** DOC and DOCX rendering is best effort. Complex layouts, legacy files, revisions, and complex-script spacing need more regression coverage. Installed fonts affect layout and substitutions can change wrapping. See [the engine notes](ENGINE-NOTES.md).
- **Excel:** The viewer displays stored cell values and cached formula results when available. It does not recalculate formulas or execute macros.
- **Linux and Windows:** The release workflow smoke-tests x86_64 packages. Linux binaries depend on the glibc baseline and working graphics drivers. See [distribution](DISTRIBUTION.md) and the [verification record](VERIFICATION.md) for the extent of testing.
- **Document access:** DuxViewer views local files. It does not edit source documents.
- **Text selection:** Image-only PDFs require an existing OCR text layer. Copying follows extracted text order; indentation and spacing depend on the source document and its layout. Word runs whose glyphs do not map one-to-one to characters are selected as whole runs. Page text is cached within 16 MiB, with an 8 MiB per-page selection-data limit and an 8 MiB clipboard-text limit. Selection across distant pages can be extended with Shift-click; edge-drag automatic scrolling is not implemented.

Use [GitHub Issues](https://github.com/bouajilaProg/duxviewer/issues) to report a reproducible limitation or discuss work on another platform.
