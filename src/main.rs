#![recursion_limit = "256"]

mod app;
#[path = "lib/mod.rs"]
mod core;
mod pages;

use std::path::PathBuf;

fn main() -> std::process::ExitCode {
    let paths = core::services::paths::AppPaths::discover();
    let _log_guard =
        match core::services::logging::init(paths.as_ref().ok().map(|p| p.logs.as_path())) {
            Ok(guard) => guard,
            Err(error) => {
                eprintln!("{error:#}");
                None
            }
        };
    if let Ok(paths) = &paths
        && let Err(error) = paths.create()
    {
        tracing::warn!("{error:#}");
    }
    if let Err(error) = run() {
        tracing::error!(%error, "Application failed");
        eprintln!("{error:#}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

fn run() -> anyhow::Result<()> {
    use core::document::opened::OpenMode;
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    match arguments.first().and_then(|s| s.to_str()) {
        Some("--help" | "-h") => println!(
            "DuxViewer - local read-only document viewer\n\nUsage: duxviewer [FILE|FOLDER]\n       duxviewer --text FILE\n       duxviewer --binary FILE\n       duxviewer --inspect FILE\n       duxviewer --log-dir\n       duxviewer --version\n\nUse duxviewer . to browse the current folder in the Files sidebar.\n\nFormats: PDF, DOC, DOCX, XLS, XLSX, CSV, Markdown, TXT and text or binary previews\nRUST_LOG overrides log verbosity. Terminal and rotating file logging are enabled by default."
        ),
        Some("--version" | "-V") => println!("duxviewer {}", env!("CARGO_PKG_VERSION")),
        Some("--log-dir") => println!(
            "{}",
            core::services::paths::AppPaths::discover()?.logs.display()
        ),
        Some("--inspect") => {
            anyhow::ensure!(arguments.len() == 2, "Usage: duxviewer --inspect FILE");
            let started = std::time::Instant::now();
            let path = std::path::Path::new(&arguments[1]);
            let document = core::document::opened::OpenedDocument::open(path, None)?;
            if let (core::document::Format::Text(format), Some(text)) =
                (document.format, document.text_document())
            {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "format": format!("{format:?}"),
                        "text_bytes": text.byte_len,
                        "elapsed_ms": started.elapsed().as_millis(),
                    }))?
                );
                return Ok(());
            }
            let pages = document.pages();
            let sheets = document.sheets();
            let rendered = if pages.is_empty() {
                None
            } else {
                let image = document.render(0, 720)?;
                Some((image.width, image.height))
            };
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({ "format": format!("{:?}", document.format), "pages": pages.len(), "sheets": sheets.iter().map(|s| serde_json::json!({"name": s.name, "rows": s.rows, "columns": s.columns})).collect::<Vec<_>>(), "first_page_pixels": rendered, "elapsed_ms": started.elapsed().as_millis() })
                )?
            );
        }
        Some(flag @ ("--text" | "--binary")) => {
            anyhow::ensure!(arguments.len() == 2, "Usage: duxviewer {flag} FILE");
            let mode = if flag == "--text" {
                OpenMode::Text
            } else {
                OpenMode::Binary
            };
            app::run(Some(app::LaunchTarget::Document(
                PathBuf::from(&arguments[1]),
                mode,
            )));
        }
        Some(flag) if flag.starts_with('-') => {
            anyhow::bail!("Unknown option. Run duxviewer --help for usage.")
        }
        _ => {
            anyhow::ensure!(
                arguments.len() <= 1,
                "Open one file or folder at a time. Run duxviewer --help for usage."
            );
            app::run(arguments.first().map(|argument| {
                let path = PathBuf::from(argument);
                if path.is_dir() {
                    app::LaunchTarget::Folder(path)
                } else {
                    app::LaunchTarget::Document(path, OpenMode::Auto)
                }
            }));
        }
    }
    Ok(())
}
