# Known limitations

- **Word:** DOC and DOCX rendering is best effort. Complex layouts, legacy files, revisions, and complex-script spacing need more regression coverage. Installed fonts affect layout and substitutions can change wrapping. See [the engine notes](ENGINE-NOTES.md).
- **Excel:** The viewer displays stored cell values and cached formula results when available. It does not recalculate formulas or execute macros.
- **Linux and Windows:** The release workflow smoke-tests x86_64 packages. Linux binaries depend on the glibc baseline and working graphics drivers. See [distribution](DISTRIBUTION.md) and the [verification record](VERIFICATION.md) for the extent of testing.
- **Document access:** DuxViewer views local files. It does not edit source documents.

Use [GitHub Issues](https://github.com/bouajilaProg/duxviewer/issues) to report a reproducible limitation or discuss work on another platform.
