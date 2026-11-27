use anyhow::{Context, Result};
use tracing_subscriber::EnvFilter;

pub fn init() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with_writer(std::io::stderr)
        .try_init()
        .map_err(|error| anyhow::anyhow!(error.to_string()))
        .context("Cannot initialize logging")?;
    std::panic::set_hook(Box::new(|info| tracing::error!("Application panic: {info}")));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "Starting DuxViewer");
    Ok(())
}
