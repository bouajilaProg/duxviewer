"""Render the public GitHub release archive for the static site."""

from datetime import date
from html import escape
import json
from os import getenv
from urllib.error import HTTPError
from urllib.parse import quote, urljoin, urlsplit
from urllib.request import Request, urlopen


REPOSITORY = "bouajilaProg/duxviewer"
RELEASES_URL = f"https://github.com/{REPOSITORY}/releases"
PLATFORMS = (
    ("Linux", "duxviewer-linux-x86_64.tar.gz"),
    ("Windows", "duxviewer-windows-x86_64.zip"),
)


def github_release_data(path):
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "DuxViewer-Pages"}
    if token := getenv("GH_TOKEN"):
        headers["Authorization"] = f"Bearer {token}"
    request = Request(f"https://api.github.com/repos/{REPOSITORY}/releases{path}", headers=headers)
    with urlopen(request, timeout=20) as response:
        return json.load(response)


def public_releases():
    releases = []
    page = 1
    while True:
        batch = github_release_data(f"?per_page=100&page={page}")
        releases.extend(release for release in batch if not release["draft"] and release["published_at"])
        if len(batch) < 100:
            break
        page += 1

    try:
        latest = github_release_data("/latest")["tag_name"]
    except HTTPError as error:
        if error.code != 404:
            raise
        latest = None

    return sorted(releases, key=lambda release: release["published_at"], reverse=True), latest


def release_links(release, latest):
    tag = quote(release["tag_name"], safe="")
    tag_label = escape(release["tag_name"])
    links = []
    assets = {asset["name"]: asset["browser_download_url"] for asset in release["assets"]
              if asset["state"] == "uploaded"}
    for platform, name in PLATFORMS:
        for filename in (name, name + ".sha256"):
            url = assets.get(filename)
            if url != f"{RELEASES_URL}/download/{tag}/{filename}":
                continue
            if filename == name:
                style = ' class="button"' if latest else ""
                label = f"Download {platform}" if latest else f"Download {platform} {tag_label}"
            else:
                style = ""
                label = f"{platform} SHA-256"
            links.append(f'<li><a{style} href="{escape(url)}">{label}</a></li>')
    links.append(f'<li><a href="{RELEASES_URL}/tag/{tag}">Release on GitHub</a></li>')
    return '<ul class="release-links">' + "".join(links) + "</ul>"


def release_markdown():
    from markdown_it import MarkdownIt

    markdown = MarkdownIt("commonmark", {"html": False}).enable(["table", "strikethrough"])

    def resolve_link(self, tokens, index, options, env):
        token = tokens[index]
        href = token.attrGet("href")
        if href and not urlsplit(href).scheme and not href.startswith(("#", "//")):
            token.attrSet("href", urljoin(env["source_url"], href))
        return self.renderToken(tokens, index, options, env)

    def nest_heading(self, tokens, index, options, env):
        token = tokens[index]
        token.tag = f"h{min(6, int(token.tag[1:]) + 2)}"
        return self.renderToken(tokens, index, options, env)

    markdown.add_render_rule("link_open", resolve_link)
    markdown.add_render_rule("heading_open", nest_heading)
    markdown.add_render_rule("heading_close", nest_heading)
    return markdown


def release_archive(releases, latest):
    if not releases:
        return '<p>No releases are listed in this build. <a href="' + RELEASES_URL + '">See GitHub Releases</a>.</p>'

    markdown = release_markdown()
    versions = []
    entries = []
    for release in releases:
        tag = release["tag_name"]
        fragment = quote(tag, safe="")
        label = escape(tag)
        published = date.fromisoformat(release["published_at"][:10])
        display_date = f"{published.day} {published.strftime('%B %Y')}"
        current = tag == latest
        status = "Latest stable" if current else "Pre-release" if release["prerelease"] else ""
        metadata = f'<time datetime="{published.isoformat()}">{display_date}</time>'
        if status:
            metadata += f" · {status}"
        body = markdown.render(release["body"] or "", {
            "source_url": f"https://github.com/{REPOSITORY}/blob/{fragment}/",
        })
        versions.append(f'<li><a href="#{fragment}">{label}</a></li>')
        entries.append(f"""
<section class="release-entry" id="{label}" aria-labelledby="version-{fragment}">
  <h2 id="version-{fragment}"><a href="#{fragment}">{label}</a></h2>
  <p class="release-meta">{metadata}</p>
  <div class="release-body">{body}</div>
  {release_links(release, current)}
</section>""")
    return (
        '<nav class="release-index" aria-label="Release versions"><ul>'
        + "".join(versions) + "</ul></nav>" + "".join(entries)
    )


def latest_release_link(latest):
    if latest:
        return f'<a class="button button-quiet" href="releases.html#{quote(latest, safe="")}">What’s new in {escape(latest)}</a>'
    return '<a class="button button-quiet" href="releases.html">Release notes</a>'
