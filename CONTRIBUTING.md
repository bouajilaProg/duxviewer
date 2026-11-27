# Contributing

Use Rust 1.90 or newer. Linux is the tested development target.

On Debian/Ubuntu, typical development packages are `build-essential`, `pkg-config`, `libfontconfig1-dev`, `libfreetype6-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libxcb1-dev`, `libx11-dev`, `libvulkan-dev`, `libssl-dev`, and a working Vulkan driver. On Arch use the corresponding base-devel, fontconfig, freetype2, wayland, libxkbcommon, libxkbcommon-x11, libxcb, libx11, vulkan-headers, vulkan-icd-loader and openssl packages. A desktop session is needed for the GUI; backend tests do not require one.

```sh
bash scripts/bundle-pdfium.sh
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo test --locked renders_pdf -- --ignored
```

Optional upstream-engine fixture checks are ignored in the default suite and require explicit local fixtures:

```sh
DUXVIEWER_FIXTURES=/path/to/calamine/tests cargo test opens_both_excel -- --ignored
DUXVIEWER_WORD_FIXTURE=/path/to/sample.docx cargo test renders_word_fixture -- --ignored
```

Use public, licensed test fixtures or synthetic fixtures. Never commit personal documents, logs, history, secrets, or bundled build outputs. Do not edit input documents during tests; compare their bytes when validating a backend. Engine dependencies are pinned; test rendering and packaging before updating them. The small vendored xattr compatibility patch is documented in `vendor/xattr/DUXVIEWER-PATCH.md`.

Keep presentation under `pages`, document logic under `lib`, and application coordination under `app`. Move one kanban card at a time through reviewable implementation and validation, and commit each completed card separately. Describe limitations and unavailable checks explicitly.
