# DuxViewer demo script · Select and copy

**Length:** 38 seconds. Markdown, TXT, PDF, and Word each get a real drag selection and Ctrl+C. No music. Keep the existing matter-of-fact voice and a brisk, clicky rhythm.

## Direction

ENERGY 2 / RHYTHM 3 / MOTION 2 for the video. Keep the app's warm canvas, charcoal text, and yellow accent. The document remains the focal point. Use short format cuts, an eased pointer approach, a brief click ring, and a quick yellow underline reveal. These guide attention to the selection without covering it. No bouncing text or decorative floating elements.

Use a larger white arrow with a charcoal outline, anchored to the actual mouse coordinates. Show the click ring only at mouse-down. Keep the drag slow enough to follow, then hold the visible selection. Show the actual clipboard text in a clearly separate “Copied:” strip; never draw a fake selection or substitute invented copy results.

## Capture

Use the synthetic fixtures in `examples/selection-demo`, starting at `01-guide.md`, followed by `02-session.txt`, `03-reference.pdf`, and `04-project.docx`. Record the app at 1280 × 800 inside a 1440 × 1020 editorial frame. Frame annotations are video overlays, not app features.

| Time | On screen | Voice-over |
| --- | --- | --- |
| 0:00–0:09 | Markdown guide. Move to the fenced Rust block, drag across both lines including the indentation, Ctrl+C. Hold the selection and show clipboard text. | “Markdown, plain text, PDF, and Word. Select what you need. Here, copy the code with its indentation.” |
| 0:09–0:18 | Next File opens the TXT log. Select the indented detail line, Ctrl+C. Hold on the selection and copied text. | “Next, a plain-text log. Select the detail line and copy it. The leading spaces come along.” |
| 0:18–0:27 | Next File opens the PDF. Drag across “Select the sentence you need.” Ctrl+C. Show the actual copied sentence. | “In the PDF, drag across a sentence. Copy the selected text straight into your notes.” |
| 0:27–0:36 | Next File opens the Word document. Select the same sentence, Ctrl+C. Hold the visible selection and clipboard result. | “The same in Word. Select a sentence and copy it. Four formats, one reading flow. DuxViewer.” |
| 0:36–0:38 | Brief closing frame: DuxViewer / Markdown · TXT · PDF · Word. | Let the narration finish, then a quiet tail. |

## Audio and rendering

Use Puck, the voice selected by the existing `generate_voiceover.py` implementation. Its recorder comment mentions Fenrir, but the generation code uses Puck. Match against the approved audio when reviewing. Keep the same voice across every segment. Narration only: no music, sound bed, or added swooshes. The clicky feel comes from the cuts and pointer timing.

Generate narration with `scripts/narrate_selection_demo.py --key-file <secret-file> --output <audio-directory>`. The key is read from that file and never written into the project. Then run `scripts/record_selection_demo.py --audio <audio-directory>/narration.wav` with the app focused at the Markdown fixture. The default export is `assets/demo-selection.mp4`; the original demo is preserved. Copy evidence is saved beside the export as JSON.

## Review checks

Verify all four selections against the clipboard evidence. Markdown must retain both lines and leading spaces; TXT must retain its indentation; PDF and Word must return the selected sentence. Review the frame at each copy beat for legible selection and cursor placement. Check narration against the scene boundaries, inspect the encoded audio/video duration, and confirm no music is present. Stop and recapture any failed selection rather than masking it in the edit.
