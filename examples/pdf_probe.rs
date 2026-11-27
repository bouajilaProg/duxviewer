use pdfium_render::prelude::*;
fn main() -> anyhow::Result<()> {
    let library = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(
        "vendor/pdfium/lib",
    ))?;
    let pdfium = Pdfium::new(library);
    let mut doc = pdfium.create_new_pdf()?;
    doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4())?;
    let bytes = doc.save_to_bytes()?;
    let doc = pdfium.load_pdf_from_byte_slice(&bytes, None)?;
    let page = doc.pages().get(0)?;
    let bitmap = page.render_with_config(&PdfRenderConfig::new().set_target_width(600))?;
    println!(
        "{} pages; first page {}x{}",
        doc.pages().len(),
        bitmap.width(),
        bitmap.height()
    );
    anyhow::ensure!(doc.pages().get(1).is_err(), "invalid page must fail");
    Ok(())
}
