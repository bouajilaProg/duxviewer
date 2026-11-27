use anyhow::{Context, Result};
use std::path::Path;
use tracing_appender::{
    non_blocking::WorkerGuard,
    rolling::{Builder, Rotation},
};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

pub fn init(directory: Option<&Path>) -> Result<Option<WorkerGuard>> {
    let file = directory.and_then(|directory| {
        if let Err(error) = std::fs::create_dir_all(directory) {
            eprintln!("File logging unavailable: {error}; continuing with terminal logs");
            return None;
        }
        match Builder::new()
            .rotation(Rotation::DAILY)
            .filename_prefix("duxviewer")
            .filename_suffix("jsonl")
            .max_log_files(7)
            .build(directory)
        {
            Ok(writer) => Some(tracing_appender::non_blocking(writer)),
            Err(error) => {
                eprintln!("File logging unavailable: {error}; continuing with terminal logs");
                None
            }
        }
    });
    let (file_writer, guard) = match file {
        Some((writer, guard)) => (Some(writer), Some(guard)),
        None => (None, None),
    };
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("warn,duxviewer=info")),
        )
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(file_writer.map(|writer| tracing_subscriber::fmt::layer().json().with_writer(writer)))
        .try_init()
        .map_err(|error| anyhow::anyhow!(error.to_string()))
        .context("Cannot initialize logging")?;
    std::panic::set_hook(Box::new(|info| {
        tracing::error!("Application panic: {info}")
    }));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "Starting DuxViewer");
    Ok(guard)
}
