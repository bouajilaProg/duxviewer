use gpui::{App, Bounds, Pixels, Window, WindowBounds, px};
use std::path::Path;

const FILE_NAME: &str = "window-bounds.json";
pub(super) const MIN_WIDTH: Pixels = px(680.);
pub(super) const MIN_HEIGHT: Pixels = px(480.);

pub(super) fn restore(state: &Path, cx: &App) -> Option<Bounds<Pixels>> {
    let file = std::fs::File::open(state.join(FILE_NAME)).ok()?;
    let bounds: Bounds<Pixels> = serde_json::from_reader(file).ok()?;
    (bounds.size.width >= MIN_WIDTH
        && bounds.size.height >= MIN_HEIGHT
        && cx.displays().iter().any(|display| {
            let display = display.bounds();
            display.contains(&bounds.origin)
                && bounds.size.width <= display.size.width
                && bounds.size.height <= display.size.height
        }))
    .then_some(bounds)
}

pub(super) fn save(state: &Path, window: &Window) -> anyhow::Result<()> {
    let WindowBounds::Windowed(bounds) = window.window_bounds() else {
        return Ok(());
    };
    std::fs::create_dir_all(state)?;
    let mut file = tempfile::NamedTempFile::new_in(state)?;
    serde_json::to_writer(&mut file, &bounds)?;
    file.persist(state.join(FILE_NAME))?;
    Ok(())
}
