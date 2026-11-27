# Verification record

Implementation checks are in progress. This file records executed checks, their results and practical limits; it is not a claim of Office-equivalent fidelity.

Engine probes so far: PDFium opened a generated PDF and rendered at 600px wide; docboss rendered an upstream rich DOCX at 596 × 842 with zero raster diagnostics. Calamine opened upstream XLS and XLSX fixtures. Unit tests cover CSV quotes/multiline/BOM, sparse CSV seeks, delimiter overrides, history, folder ordering, invalid headers, Excel missing formula results and cache eviction.

`cargo test --locked`: 16 passed, 4 explicitly ignored engine/fixture checks. The synthetic Office/CSV integration test compares source bytes before/after opening, reading and rendering. It checks saved Excel formula values, date conversion, missing formula results, an empty sheet, two-page Word layout, and CSV values. Corrupt Office packages and invalid page geometry return controlled errors. Raster requests are capped at roughly 16 million pixels and 16,384px per side.

Explicit engine checks passed: bundled PDFium render; synthetic PDF text/render/source integrity and concurrent document ownership; upstream Calamine XLS/XLSX; upstream docboss Word 95 table rendering. An encrypted DOCX returned exit status 1 with a password-required diagnostic, without a crash. External fixtures stayed in temporary directories and are not published.

Formatting and `cargo clippy --locked --all-targets -- -D warnings` pass. Desktop interaction and final package verification are still in progress.
