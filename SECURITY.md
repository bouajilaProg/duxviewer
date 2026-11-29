# Security

If GitHub offers **Report a vulnerability** on the [repository Security tab](https://github.com/bouajilaProg/duxviewer/security), use it to send a private report. If that option is unavailable, this project has no documented private reporting channel. Please keep sensitive details and files out of public issues.

Include the affected DuxViewer version, platform, file format, and impact in a private report. Share a minimal synthetic sample if it helps explain the issue. Avoid sending personal documents, credentials, or logs with private paths.

DuxViewer reads untrusted local documents through format-specific parsers. Read-only access protects the original from edits by the viewer, but does not isolate a parser from malformed input. Document processing runs locally, and dependency pins are described in the [engine notes](docs/ENGINE-NOTES.md) and [distribution guide](docs/DISTRIBUTION.md).
