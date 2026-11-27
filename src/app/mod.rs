use gpui::{prelude::*, *};
use gpui_component::{Root, Theme, ThemeMode};
use gpui_component::{button::{Button, ButtonVariants}, Disableable};
use crate::core::services::folder;
use crate::core::services::{paths::AppPaths, history::History};
use std::{borrow::Cow, path::PathBuf};
use crate::core::document::opened::OpenedDocument;
use crate::core::document::{PageSize, Sheet, Format};
use std::sync::{Arc, Mutex};

struct Assets;
actions!(duxviewer, [Open, PreviousFile, NextFile, Home]);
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
    pub pages: Vec<PageSize>,
    pub sheets: Vec<Sheet>,
    pub format: Option<Format>,
    pub loading: bool,
    pub generation: u64,
    load_task: Option<Task<()>>,
    pub files: Vec<PathBuf>,
    focus: FocusHandle,
    pub page: usize,
    pub zoom: f32,
    pub page_image: Option<Arc<RenderImage>>,
    pub image_key: Option<(u64, usize, u32)>,
    pub render_error: Option<String>,
}
impl Viewer {
    fn new(paths: AppPaths, cx: &mut Context<Self>) -> Self { Self { history: History::load(&paths.state), paths, current: None, document: None, pages: Vec::new(), sheets: Vec::new(), format: None, loading: false, generation: 0, load_task: None, files: Vec::new(), focus: cx.focus_handle(), page: 0, zoom: 1.0, page_image: None, image_key: None, render_error: None, status: "Read only · files stay on this computer".into() } }
    fn neighbor(&mut self, direction: isize, cx: &mut Context<Self>) {
        let Some(path) = self.current.clone() else { return; };
        let generation = self.generation;
        let worker = cx.background_executor().spawn(async move { folder::neighbor(&path, direction) });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation { return; }
                match result { Ok(Some(path)) => this.open_path(path, cx), Ok(None) => { this.status = "No neighboring file. The folder may have changed; reopen the document to refresh.".into(); cx.notify(); }, Err(error) => { this.status = format!("{error:#}"); cx.notify(); } }
            });
        }).detach();
    }
    fn home(&mut self, cx: &mut Context<Self>) { self.generation += 1; self.load_task = None; self.loading = false; self.current = None; self.document = None; self.status = "Read only".into(); cx.notify(); }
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
        self.generation += 1; let generation = self.generation;
        self.page = 0; self.page_image = None; self.image_key = None; self.render_error = None;
        self.loading = true; self.document = None; self.pages.clear(); self.sheets.clear(); self.format = None;
        self.status = "Opening document…".into(); self.current = Some(path.clone());
        let worker = cx.background_executor().spawn(async move {
            let started = std::time::Instant::now();
            let path = path.canonicalize()?;
            let document = OpenedDocument::open(&path, None)?;
            let files = folder::scan(&path).unwrap_or_else(|error| { tracing::warn!(%error, "Folder navigation unavailable"); Vec::new() });
            tracing::info!(elapsed_ms = started.elapsed().as_millis() as u64, format = ?document.format, "Document opened");
            anyhow::Ok((document, path, files))
        });
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation { return; }
                this.loading = false;
                match result {
                    Ok((document, path, files)) => {
                        this.files = files;
                        this.pages = document.pages(); this.sheets = document.sheets(); this.format = Some(document.format);
                        this.status = "Read only".into();
                        if let Err(error) = this.history.touch(&path) { tracing::warn!(%error, "History could not be saved"); }
                        this.current = Some(path); this.document = Some(Arc::new(Mutex::new(document)));
                    }
                    Err(error) => { this.status = format!("Cannot open document: {error:#}. Choose another file or retry."); tracing::warn!(%error, "Cannot open document"); }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}
impl Render for Viewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(0xf5f3ed)).text_color(rgb(0x24231f))
            .id("viewer")
            .key_context("DuxViewer").track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Open, _, cx| this.open_dialog(cx)))
            .on_action(cx.listener(|this, _: &PreviousFile, _, cx| this.neighbor(-1, cx)))
            .on_action(cx.listener(|this, _: &NextFile, _, cx| this.neighbor(1, cx)))
            .on_action(cx.listener(|this, _: &Home, _, cx| this.home(cx)))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first() { this.open_path(path.clone(), cx); }
            }))
            .text_size(px(14.)).flex().flex_col()
            .child(self.toolbar(cx))
            .child(div().flex_1().min_h_0().child(if self.loading {
                div().p_8().child("Opening document… You can open another file while this finishes.").into_any_element()
            } else if !self.pages.is_empty() { self.document_page(cx) } else { self.welcome(cx) }))
            .child(div().p_3().border_t_1().border_color(rgb(0xd8d4c9)).child(self.status.clone()))
    }
}

impl Viewer {
    fn toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let position = self.current.as_ref().and_then(|path| self.files.iter().position(|p| p == path));
        div().flex().flex_wrap().items_center().gap_2().p_3().bg(rgb(0xfffdf7)).border_b_1().border_color(rgb(0xd8d4c9))
            .child(svg().path("duck.svg").size_8())
            .child(Button::new("open").primary().label("Open").on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx))))
            .child(Button::new("home").label("Recent files").on_click(cx.listener(|this, _, _, cx| this.home(cx))))
            .child(Button::new("previous-file").label("Previous file").disabled(position.is_none_or(|i| i == 0)).on_click(cx.listener(|this, _, _, cx| this.neighbor(-1, cx))))
            .child(Button::new("next-file").label("Next file").disabled(position.is_none_or(|i| i + 1 >= this_file_count(&self.files))).on_click(cx.listener(|this, _, _, cx| this.neighbor(1, cx))))
            .child(div().flex_1().min_w_0().truncate().child(self.current.as_ref().and_then(|p| p.file_name()).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "DuxViewer".into())))
            .into_any_element()
    }
}
fn this_file_count(files: &[PathBuf]) -> usize { files.len() }

pub fn run() {
    let paths = match AppPaths::discover() { Ok(paths) => paths, Err(error) => { tracing::error!(%error, "Application directories unavailable"); return; } };
    Application::new().with_assets(Assets).run(move |cx: &mut App| {
        gpui_component::init(cx);
        cx.bind_keys([KeyBinding::new("ctrl-o", Open, Some("DuxViewer")), KeyBinding::new("alt-left", PreviousFile, Some("DuxViewer")), KeyBinding::new("alt-right", NextFile, Some("DuxViewer")), KeyBinding::new("ctrl-h", Home, Some("DuxViewer"))]);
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
                let mut viewer = Viewer::new(paths, cx);
                if let Some(path) = std::env::args_os().nth(1) { viewer.open_path(path.into(), cx); }
                viewer
            });
            viewer.update(cx, |viewer, _| viewer.focus.focus(window));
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
