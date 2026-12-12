# DuxViewer website

Plain HTML and CSS with local assets and small JavaScript enhancements. The GitHub Pages build inserts setup commands from [the build guide](../docs/building.md) into the developer portal at `contribute.html`. Keep each reused shell block immediately after its named heading. The developer sidebar links to top-level sections. Within the active section, the contextual outline uses third-level headings with IDs.

- Edit `index.html`, `style.css`, and files in `assets/` directly.
- Open `index.html` locally to review the homepage. To preview the full site with setup commands, run `python3 scripts/build-website.py /path/to/new-output-directory` from the repository root and open the generated page. Serve the output directory with a static HTTP server for video and caption testing.
- Pushing website or contributor doc changes to `main` deploys through `.github/workflows/pages.yml`. The workflow can also run manually.
- GitHub Pages must use **GitHub Actions** as its publishing source in the repository's Pages settings.
- Public URL: https://bouajilaprog.github.io/duxviewer/

The user guide (`guide.html`) describes the current stable app. When Markdown and TXT support ships, update the guide, homepage format list and FAQ, and the developer architecture and format limitations together.

## Release notes

Add a versioned Markdown file under [docs/releases](../docs/releases/) before tagging. The [release workflow](../.github/workflows/release.yml) uses it as the GitHub release body. The [Pages workflow](../.github/workflows/pages.yml) rebuilds after a successful release workflow and when a release is published, edited, unpublished, or deleted in GitHub. It gets version names, publication dates, notes, packages, and checksums from GitHub Releases. Each version has a permanent fragment such as `releases.html#v0.1.2`.

To preview the archive locally, install `markdown-it-py==4.2.0` in a Python environment and add `--fetch-releases` to the site build command. The default build works offline and links to GitHub for release history.

Bump [contribute-version.txt](contribute-version.txt) with each change to the contribution page. GitHub Pages builds append the short commit SHA to the version automatically. The browser console and the published `contribute-version.txt` report the same build version.

Assets use relative URLs so the page works under GitHub Pages' `/duxviewer/` project path. Download buttons point directly to stable asset names on the latest GitHub release.

Design: existing duck brand and yellow (#f4c542) download actions, dark ink, white reading surface. System typography keeps the page close to the desktop utility. The document-format index and real app video introduce the product; a split feature section explains behavior; platform columns provide installation steps. ENERGY 1 / RHYTHM 2 / MOTION 1. The video plays only on request and has controls and captions.
