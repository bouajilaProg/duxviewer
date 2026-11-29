"""Package the GitHub Pages site and render its contributor documentation."""

import argparse
import shutil
from pathlib import Path

import markdown

ROOT = Path(__file__).resolve().parent.parent
DOCUMENTS = {
    "guide": "CONTRIBUTING.md",
    "engines": "docs/ENGINE-NOTES.md",
    "distribution": "docs/DISTRIBUTION.md",
    "verification": "docs/VERIFICATION.md",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    output = parser.parse_args().output
    shutil.copytree(ROOT / "website", output)

    page = output / "contribute.html"
    template = page.read_text(encoding="utf-8")
    sections = []
    for section, source in DOCUMENTS.items():
        # Nest each document's headings below the page title.
        lines = (ROOT / source).read_text(encoding="utf-8").splitlines()
        content = "\n".join("#" + line if line.startswith("#") else line for line in lines)
        html = markdown.markdown(content, extensions=["fenced_code", "tables"])
        sections.append(f'<section id="{section}">\n{html}\n</section>')
    page.write_text(template.replace("<!-- contributor-documents -->", "\n".join(sections)), encoding="utf-8")


if __name__ == "__main__":
    main()
