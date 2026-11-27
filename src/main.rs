mod app;
#[path = "lib/mod.rs"]
mod core;
mod pages;

fn main() {
    if let Err(error) = core::services::logging::init() {
        eprintln!("{error:#}");
    }
    app::run();
}
