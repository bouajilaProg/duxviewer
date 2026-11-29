"""Package the GitHub Pages site and reuse commands from the build guide."""

import argparse
from html import escape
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


def command_block(guide, key, heading):
    command_id = f"command-{key}"
    return f"""<div class="install-command">
  <div class="command-bar">
    <span>{escape(heading)}</span>
    <button type="button" data-copy-command="{command_id}" aria-label="Copy {escape(heading)} commands" hidden>Copy</button>
  </div>
  <pre tabindex="0" aria-label="{escape(heading)} commands"><code id="{command_id}">{escape(command_from_guide(guide, heading))}</code></pre>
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
    blocks = {
        "clone": command_block(guide, "clone", "Clone"),
        "distros": distro_commands(guide),
        "run": command_block(guide, "run", "Build and run"),
        "checks": command_block(guide, "checks", "Checks"),
    }
    for key, block in blocks.items():
        marker = f"<!-- setup-{key} -->"
        if template.count(marker) != 1:
            raise ValueError(f"Expected one {marker} in website/contribute.html")
        template = template.replace(marker, block)

    shutil.copytree(ROOT / "website", args.output)
    (args.output / "contribute.html").write_text(template, encoding="utf-8")


if __name__ == "__main__":
    main()
