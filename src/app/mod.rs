use gpui::{prelude::*, *};
use gpui_component::{Root, Theme, ThemeMode};
use crate::core::services::{paths::AppPaths, history::History};
use std::{borrow::Cow, path::PathBuf};
use crate::core::document::opened::OpenedDocument;
use std::sync::{Arc, Mutex};

struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> { Ok(match path { "duck.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/duck.svg"))), _ => None }) }
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> { Ok(vec!["duck.svg".into()]) }
}

pub struct Viewer {
    pub history: History,
    pub paths: AppPaths,
    pub current: Option<PathBuf>,
    pub status: String,
    pub document: Option<Arc<Mutex<OpenedDocument>>>,
}
impl Viewer {
    fn new(paths: AppPaths) -> Self { Self { history: History::load(&paths.state), paths, current: None, document: None, status: "Read only · files stay on this computer".into() } }
    pub fn open_dialog(&mut self, cx: &mut Context<Self>) {
        let task = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Open document".into()) });
        cx.spawn(async move |this, cx| {
            match task.await {
                Ok(Ok(Some(paths))) => { if let Some(path) = paths.into_iter().next() { let _ = this.update(cx, |this, cx| this.open_path(path, cx)); } }
                Ok(Err(error)) => { let _ = this.update(cx, |this, cx| { this.status = format!("Cannot open file picker: {error}"); cx.notify(); }); }
                _ => {}
            }
        }).detach();
    }
    pub fn open_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let result = path.canonicalize().map_err(anyhow::Error::from).and_then(|path| Ok((OpenedDocument::open(&path, None)?, path)));
        match result {
            Ok((document, path)) => {
                self.status = format!("Opened {}", path.display());
                if let Err(error) = self.history.touch(&path) { tracing::warn!(%error, "History could not be saved"); }
                self.current = Some(path); self.document = Some(Arc::new(Mutex::new(document)));
            }
            Err(error) => { self.status = format!("{error:#}"); tracing::warn!(%error, "Cannot open document"); }
        }
        cx.notify();
    }
}
impl Render for Viewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(0xf5f3ed)).text_color(rgb(0x24231f))
            .id("viewer")
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first() { this.open_path(path.clone(), cx); }
            }))
            .text_size(px(14.)).flex().flex_col()
            .child(div().flex_1().min_h_0().child(self.welcome(cx)))
            .child(div().p_3().border_t_1().border_color(rgb(0xd8d4c9)).child(self.status.clone()))
    }
}

pub fn run() {
    let paths = match AppPaths::discover() { Ok(paths) => paths, Err(error) => { tracing::error!(%error, "Application directories unavailable"); return; } };
    Application::new().with_assets(Assets).run(move |cx: &mut App| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Light, None, cx);
        let theme = Theme::global_mut(cx);
        theme.colors.primary = rgb(0xf4c542).into();
        theme.colors.primary_foreground = rgb(0x24231f).into();
        theme.colors.primary_hover = rgb(0xe5b42e).into();
        theme.colors.primary_active = rgb(0xd9a51e).into();
        theme.colors.ring = rgb(0x55491f).into();
        cx.on_window_closed(|cx| { if cx.windows().is_empty() { cx.quit(); } }).detach();
        let bounds = Bounds::centered(None, size(px(1100.), px(800.)), cx);
        if let Err(error) = cx.open_window(WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("DuxViewer".into()), ..Default::default() }), ..Default::default()
        }, move |window, cx| {
            let viewer = cx.new(|cx| {
                let mut viewer = Viewer::new(paths);
                if let Some(path) = std::env::args_os().nth(1) { viewer.open_path(path.into(), cx); }
                viewer
            });
            cx.new(|cx| Root::new(viewer, window, cx))
        }) { tracing::error!(%error, "Cannot open application window"); cx.quit(); }
        if let Ok(milliseconds) = std::env::var("DUXVIEWER_SMOKE_MS").unwrap_or_default().parse::<u64>() {
            cx.spawn(async move |cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(milliseconds)).await;
                let _ = cx.update(|cx| cx.quit());
            }).detach();
        }
        cx.activate(true);
    });
}
