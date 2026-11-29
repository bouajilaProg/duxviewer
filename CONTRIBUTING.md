# Contributing to DuxViewer

DuxViewer is a native, open-source document viewer built with Rust and GPUI. You can help by reporting a compatibility problem, testing the desktop app, improving the documentation, or submitting a code change.

## Find something to work on

Browse [open issues](https://github.com/bouajilaProg/duxviewer/issues) and [good first issues](https://github.com/bouajilaProg/duxviewer/labels/good%20first%20issue). If your idea has no issue, open one before starting a large change. For a bug, include the app version, OS, steps to reproduce, and what you expected. See [known limitations](docs/limitations.md) for current compatibility boundaries.

## Send a pull request

We don’t accept AI-generated pull requests or PRs submitted by an AI agent. A human must author and submit every PR, review the full diff, run the relevant checks, and be able to explain the changes and respond to review.

1. Fork the repo and make a branch for one focused change.
2. Follow the [build guide](docs/building.md) to set up your machine.
3. Implement the change. Use the [source map](docs/architecture.md) to find the relevant component and add a regression test where it helps.
4. Run the relevant checks from the build guide. For engine changes, check rendering and packaging too. See [engine notes](docs/ENGINE-NOTES.md) for pins and [distribution](docs/DISTRIBUTION.md) for packaging.
5. Open a pull request with the problem, the result, and what you checked. Mention any limitations or checks you could not run.

## Document fixtures

Use synthetic files or public files with a license that permits redistribution. When validating that a backend leaves a document untouched, compare its bytes before and after opening or rendering it. Keep personal documents, logs, history, secrets, and bundled build output out of Git. Review logs and screenshots for private paths before sharing them.

See [verification](docs/VERIFICATION.md#optional-fixture-checks) for optional upstream fixture checks, the [code of conduct](CODE_OF_CONDUCT.md) for participation guidelines, and the [security policy](SECURITY.md) for sensitive reports.
