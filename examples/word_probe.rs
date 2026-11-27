//! Engine feasibility probe, independent of the desktop UI.
fn main() -> anyhow::Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: cargo run --example word_probe -- FILE"))?;
    let document = docboss_pages::Document::new(docboss_core::open(path)?);
    let layout = document.layout();
    anyhow::ensure!(!layout.pages.is_empty(), "document has no pages");
    let page = docboss_render::render_page(&layout, 0, 1.0)?;
    println!(
        "{} pages; first page {}x{}; {} rendering diagnostics",
        layout.pages.len(),
        page.width,
        page.height,
        page.diagnostics.len()
    );
    Ok(())
}
