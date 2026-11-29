# DuxViewer website

Plain HTML and CSS with local assets. No framework, package installation, CSS CDN, or build step is required.

- Edit `index.html`, `style.css`, and files in `assets/` directly.
- Open `index.html` locally to review the page, or serve this directory with any static HTTP server for video and caption testing.
- Pushing changes to `website/` on `main` deploys through `.github/workflows/pages.yml`. The workflow can also run manually.
- GitHub Pages must use **GitHub Actions** as its publishing source in the repository's Pages settings.
- Public URL: https://bouajilaprog.github.io/duxviewer/

Assets use relative URLs so the page works under GitHub Pages' `/duxviewer/` project path. Download buttons point directly to stable asset names on the latest GitHub release.

Design: existing duck brand and yellow (#f4c542) download actions, dark ink, white reading surface. System typography keeps the page close to the desktop utility. The document-format index and real app video introduce the product; a split feature section explains behavior; platform columns provide installation steps. ENERGY 1 / RHYTHM 2 / MOTION 1. The video plays only on request and has controls and captions.
