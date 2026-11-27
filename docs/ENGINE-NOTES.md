# Engine evaluation

## Word

docboss commit `2bf47d5a96286e412424f4b2eb7d2eff41855418` is pinned because its reader/layout/raster crates were not all available on crates.io at evaluation time. `docboss-core` reads both formats; `docboss-pages` computes layout; `docboss-render` produces RGBA pixels. These compile into the app, without an office installation.

Executed `word_probe` against upstream's `libreoffice-rich.docx`: one page, 596 × 842 at scale 1, zero raster diagnostics. This verifies API feasibility, not pixel equivalence with Word. Complex layouts, font substitutions, revisions and legacy files still need fixture checks. Rendering uses installed fonts; missing fonts can change wrapping.

Upstream fixtures were used from a temporary clone and are not redistributed as user documents.
