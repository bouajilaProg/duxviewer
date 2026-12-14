# Selection demo verification

Recorded 2026-12-05 using the existing desktop debug build. App source was not changed for this video.

- Hard Gate PASS: real app selections recorded in all four formats; synthetic fixture content is labeled; no fabricated performance claims; final H.264/AAC export decodes without errors.
- Purpose Gate PASS: the yellow underline identifies each format, the brief click ring marks drag initiation, and the outlined pointer keeps the action visible. The clipboard strip displays actual captured clipboard contents.
- Liveliness PASS: ENERGY 2 / RHYTHM 3 / MOTION 2; four format cuts, eased pointer movement, brief underline reveals, and a two-second closing frame follow the written direction.
- Craftsmanship PASS: exact clipboard assertions passed for Markdown, TXT, PDF, and Word. Both media streams are 38 seconds. Inspected selection frames across the capture passes, including final TXT and Word frames after hiding the system cursor. Cursor visibility restored after capture. Audio uses four generated Puck narration segments, with no music input. Voice identity follows the existing generator configuration; a subjective listening comparison against the older demo has not been performed.

The export is `assets/demo-selection.mp4`. Narration captions are supplied as `assets/demo-selection.srt`. Exact clipboard results are in `assets/demo-selection.evidence.json`. Captions use scene timing rather than word-level alignment.
