"""Package the GitHub Pages site and reuse commands from the build guide."""

import argparse
from html import escape
from os import getenv
from pathlib import Path
import re
import shutil


ROOT = Path(__file__).resolve().parent.parent
DISTROS = {
    "arch": "Arch Linux",
    "debian": "Debian / Ubuntu",
    "fedora": "Fedora / RHEL",
}


def command_from_guide(guide, heading):
    """Read the shell block immediately below a named build guide heading."""
    pattern = rf"^## {re.escape(heading)}\n\n```sh\n(.*?)\n```$"
    match = re.search(pattern, guide, re.MULTILINE | re.DOTALL)
    if match is None:
        raise ValueError(f"Missing shell block under {heading!r} in docs/building.md")
    return match[1]


def highlight_shell(command):
    """Mark command names and flags in the build guide's shell snippets."""
    tokens = re.compile(
        r"(?P<command>^[ \t]*(?:sudo[ \t]+)?[\w-]+)"
        r"|(?P<flag>(?<!\S)-[\w-]+)"
        r"|(?P<comment>^[ \t]*\#.*)",
        re.MULTILINE,
    )
    parts = []
    start = 0
    for token in tokens.finditer(command):
        parts.append(escape(command[start:token.start()]))
        parts.append(f'<span class="shell-{token.lastgroup}">{escape(token[0])}</span>')
        start = token.end()
    parts.append(escape(command[start:]))
    return "".join(parts)


def command_block(guide, key, heading):
    command_id = f"command-{key}"
    return f"""<div class="install-command">
  <div class="command-bar">
    <span><strong class="command-title">{escape(heading)}</strong> <span class="command-language">Bash</span></span>
    <button type="button" data-copy-command="{command_id}" aria-label="Copy {escape(heading)} commands" hidden>Copy</button>
  </div>
  <pre tabindex="0" aria-label="{escape(heading)} commands"><code id="{command_id}">{highlight_shell(command_from_guide(guide, heading))}</code></pre>
  <div class="copy-status" role="status"></div>
</div>"""


def distro_commands(guide):
    tabs = []
    panels = []
    for key, heading in DISTROS.items():
        tabs.append(
            f'<button type="button" id="tab-{key}" aria-controls="distro-{key}">'
            f'{escape(heading)}</button>'
        )
        panels.append(
            f'<div id="distro-{key}" aria-labelledby="tab-{key}">'
            f'{command_block(guide, key, heading)}</div>'
        )
    return '\n'.join([
        '<div data-distro-setup>',
        '<div class="distro-tabs" aria-label="Linux distribution" hidden>',
        *tabs,
        '</div>',
        *panels,
        '</div>',
    ])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    guide = (ROOT / "docs/building.md").read_text(encoding="utf-8")
    template = (ROOT / "website/contribute.html").read_text(encoding="utf-8")
    version_file = "contribute-version.txt"
    version = (ROOT / "website" / version_file).read_text(encoding="utf-8").strip()
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError(f"Expected a MAJOR.MINOR.PATCH version in website/{version_file}")
    if commit := getenv("GITHUB_SHA"):
        version = f"{version}+{commit[:7]}"
    blocks = {
        "clone": command_block(guide, "clone", "Clone"),
        "distros": distro_commands(guide),
        "pdfium": command_block(guide, "pdfium", "Prepare PDFium"),
        "run": command_block(guide, "run", "Build and run"),
        "checks": command_block(guide, "checks", "Checks"),
    }
    for key, block in blocks.items():
        marker = f"<!-- setup-{key} -->"
        if template.count(marker) != 1:
            raise ValueError(f"Expected one {marker} in website/contribute.html")
        template = template.replace(marker, block)

    shutil.copytree(ROOT / "website", args.output)
    template = template.replace(
        "<!-- contribute-version -->",
        f'<meta name="contribute-version" content="{escape(version)}">',
    )
    (args.output / "contribute.html").write_text(template, encoding="utf-8")
    (args.output / version_file).write_text(version + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
