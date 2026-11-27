use gpui::{prelude::*, *};

pub struct Viewer;
impl Render for Viewer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(0xf5f3ed)).text_color(rgb(0x24231f))
            .flex().flex_col().p_8().gap_4()
            .child(div().text_3xl().child("DuxViewer"))
            .child("Local documents. Read only.")
    }
}

pub fn run() {
    Application::new().run(|cx: &mut App| {
        cx.on_window_closed(|cx| { if cx.windows().is_empty() { cx.quit(); } }).detach();
        let bounds = Bounds::centered(None, size(px(1100.), px(800.)), cx);
        if let Err(error) = cx.open_window(WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("DuxViewer".into()), ..Default::default() }), ..Default::default()
        }, |_, cx| cx.new(|_| Viewer)) { tracing::error!(%error, "Cannot open application window"); cx.quit(); }
        if let Ok(milliseconds) = std::env::var("DUXVIEWER_SMOKE_MS").unwrap_or_default().parse::<u64>() {
            cx.spawn(async move |cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(milliseconds)).await;
                let _ = cx.update(|cx| cx.quit());
            }).detach();
        }
        cx.activate(true);
    });
}
