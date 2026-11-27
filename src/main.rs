mod app;
#[path = "lib/mod.rs"]
mod core;
mod pages;

fn main() {
    let paths = core::services::paths::AppPaths::discover();
    let _log_guard = match core::services::logging::init(paths.as_ref().ok().map(|p| p.logs.as_path())) {
        Ok(guard) => guard,
        Err(error) => { eprintln!("{error:#}"); None }
    };
    if let Ok(paths) = &paths {
        if let Err(error) = paths.create() { tracing::warn!("{error:#}"); }
    }
    app::run();
}
