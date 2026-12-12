use crate::core::document::opened::OpenedDocument;
use crate::core::document::{Format, PageSize, Sheet};
use crate::core::services::folder;
use crate::core::services::{history::History, paths::AppPaths};
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{DropdownMenu, PopupMenuItem};
use gpui_component::{ActiveTheme, Root};
use gpui_component::{
    Disableable, Selectable, Sizable,
    button::{Button, ButtonVariants},
};
use std::sync::{Arc, Mutex};
pub mod branding;
mod search;
mod settings;
mod theme;
use search::SearchUi;
use std::{borrow::Cow, path::PathBuf};
use theme::{BUNDLED_THEMES, BundledTheme};

struct Assets;
actions!(
    duxviewer,
    [
        Open,
        PreviousFile,
        NextFile,
        Home,
        PreviousPage,
        NextPage,
        ZoomIn,
        ZoomOut,
        CopySelection,
        SelectDocumentText,
        CellUp,
        CellDown,
        CellLeft,
        CellRight,
        ExtendUp,
        ExtendDown,
        ExtendLeft,
        ExtendRight,
        Find,
        NextResult,
        PreviousResult,
        Dismiss,
        Quit,
        NextFocus,
        PreviousFocus,
        FitWidth,
        FitPage,
        CopyFilePath,
        OpenLogs,
        CopyLogPath
    ]
);
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            "duck.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/duck.svg"))),
            _ => None,
        })
    }
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec!["duck.svg".into()])
    }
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
    folder_watch: Option<Task<()>>,
    pub files: Vec<PathBuf>,
    pub focus: FocusHandle,
    pub page: usize,
    pub zoom: f32,
    pub images: crate::core::cache::ByteCache<(u64, usize, u32), Arc<RenderImage>>,
    pub pending: std::collections::HashSet<(u64, usize, u32)>,
    pub render_errors: std::collections::HashMap<(u64, usize, u32), String>,
    pub page_list: ListState,
    pub page_width: u32,
    pub fit: u8,
    pub page_input: Entity<InputState>,
    page_input_page: Option<usize>,
    pub cell_input: Entity<InputState>,
    pub active_sheet: usize,
    pub row: usize,
    pub column: usize,
    pub grid_rows: Vec<crate::core::document::Row>,
    pub grid_start: usize,
    pub visible_columns: std::ops::Range<usize>,
    pub loaded_columns: std::ops::Range<usize>,
    pub grid_pending: bool,
    pub grid_error: Option<String>,
    pub grid_scroll: UniformListScrollHandle,
    pub selection: Option<(crate::core::document::Cell, crate::core::document::Cell)>,
    pub selected_text: String,
    pub document_selection: Option<crate::core::document::text::TextSelection>,
    pub selecting_text: bool,
    pub page_text: crate::core::cache::ByteCache<usize, Arc<crate::core::document::text::PageText>>,
    pub text_pending: std::collections::HashSet<usize>,
    pub text_errors: std::collections::HashMap<usize, String>,
    pub search: SearchUi,
    pub search_visible: bool,
    pub recent_files_visible: bool,
    pub sheet_options_visible: bool,
    settings_visible: bool,
    arrow_page_navigation: bool,
}
impl Viewer {
    fn new(paths: AppPaths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let viewer = Self {
            search_visible: false,
            recent_files_visible: false,
            sheet_options_visible: false,
            settings_visible: false,
            arrow_page_navigation: settings::load_arrow_page_navigation(&paths.config),
            history: History::load(&paths.state),
            paths,
            current: None,
            document: None,
            pages: Vec::new(),
            sheets: Vec::new(),
            format: None,
            loading: false,
            generation: 0,
            load_task: None,
            folder_watch: None,
            files: Vec::new(),
            focus: cx.focus_handle(),
            page: 0,
            zoom: 1.0,
            images: crate::core::cache::ByteCache::new(96 * 1024 * 1024),
            pending: Default::default(),
            render_errors: Default::default(),
            page_list: ListState::new(0, ListAlignment::Top, px(300.)),
            page_width: 0,
            fit: 1,
            page_input: cx.new(|cx| InputState::new(window, cx).placeholder("Page #")),
            page_input_page: None,
            cell_input: cx.new(|cx| InputState::new(window, cx).placeholder("A1")),
            active_sheet: 0,
            row: 0,
            column: 0,
            grid_rows: Vec::new(),
            grid_start: 0,
            visible_columns: 0..0,
            loaded_columns: 0..0,
            grid_pending: false,
            grid_error: None,
            grid_scroll: UniformListScrollHandle::new(),
            selection: None,
            selected_text: String::new(),
            document_selection: None,
            selecting_text: false,
            page_text: crate::core::cache::ByteCache::new(16 * 1024 * 1024),
            text_pending: Default::default(),
            text_errors: Default::default(),
            search: SearchUi::new(window, cx),
            status: "Read only · files stay on this computer".into(),
        };
        cx.subscribe(
            &viewer.search.query,
            |this, _, event: &gpui_component::input::InputEvent, cx| {
                if matches!(event, gpui_component::input::InputEvent::PressEnter { .. }) {
                    this.start_search(cx);
                } else if matches!(event, gpui_component::input::InputEvent::Change) {
                    this.search.cancel();
                    cx.notify();
                }
            },
        )
        .detach();
        cx.subscribe(
            &viewer.page_input,
            |this, _, event: &gpui_component::input::InputEvent, cx| {
                if matches!(event, gpui_component::input::InputEvent::PressEnter { .. }) {
                    this.jump_page(cx);
                }
            },
        )
        .detach();
        cx.subscribe(
            &viewer.cell_input,
            |this, _, event: &gpui_component::input::InputEvent, cx| {
                if matches!(event, gpui_component::input::InputEvent::PressEnter { .. }) {
                    this.jump_cell(cx);
                }
            },
        )
        .detach();
        viewer
    }
    pub fn move_page(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(page) = self
            .page
            .checked_add_signed(delta)
            .filter(|p| *p < self.pages.len())
        {
            self.page = page;
            self.search.page_text = None;
            self.page_list.scroll_to(ListOffset {
                item_ix: page,
                offset_in_item: px(0.),
            });
            cx.notify();
        }
    }
    pub fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.fit = 0;
        self.zoom = (self.zoom * factor).clamp(0.25, 3.0);
        cx.notify();
    }
    fn jump_page(&mut self, cx: &mut Context<Self>) {
        match self.page_input.read(cx).value().trim().parse::<usize>() {
            Ok(page) if page > 0 && page <= self.pages.len() => {
                self.page = page - 1;
                self.search.page_text = None;
                self.page_list.scroll_to(ListOffset {
                    item_ix: self.page,
                    offset_in_item: px(0.),
                });
            }
            _ => self.status = format!("Enter a page from 1 to {}", self.pages.len()),
        }
        cx.notify();
    }
    fn reading_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.page_input_page != Some(self.page) {
            self.page_input.update(cx, |input, cx| {
                input.set_value((self.page + 1).to_string(), window, cx);
            });
            self.page_input_page = Some(self.page);
        }
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .flex_none()
            .gap(px(6.))
            .px(px(16.))
            .py(px(8.))
            .bg(cx.theme().muted)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("previous-page")
                    .ghost()
                    .small()
                    .label("‹")
                    .tooltip("Previous page")
                    .disabled(self.page == 0)
                    .on_click(cx.listener(|this, _, _, cx| this.move_page(-1, cx))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child("Page")
                    .child(div().w(px(56.)).child(Input::new(&self.page_input).small()))
                    .child(format!("/ {}", self.pages.len())),
            )
            .child(
                Button::new("next-page")
                    .ghost()
                    .small()
                    .label("›")
                    .tooltip("Next page")
                    .disabled(self.page + 1 >= self.pages.len())
                    .on_click(cx.listener(|this, _, _, cx| this.move_page(1, cx))),
            )
            .child(
                Button::new("zoom-out")
                    .ghost()
                    .small()
                    .label("−")
                    .tooltip("Zoom out")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1. / 1.25, cx))),
            )
            .child(
                Button::new("zoom-in")
                    .ghost()
                    .small()
                    .label("+")
                    .tooltip("Zoom in")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1.25, cx))),
            )
            .child(
                Button::new("fit-width")
                    .ghost()
                    .small()
                    .label("Fit width")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.fit = 1;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("fit-page")
                    .ghost()
                    .small()
                    .label("Fit page")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.fit = 2;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
    fn neighbor(&mut self, direction: isize, cx: &mut Context<Self>) {
        let Some(path) = self.current.clone() else {
            return;
        };
        let generation = self.generation;
        let worker = cx
            .background_executor()
            .spawn(async move { folder::neighbor(&path, direction) });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation { return; }
                match result { Ok(Some(path)) => this.open_path(path, cx), Ok(None) => { this.status = "No neighboring file. The folder may have changed; reopen the document to refresh.".into(); cx.notify(); }, Err(error) => { this.status = format!("{error:#}"); cx.notify(); } }
            });
        }).detach();
    }
    fn watch_folder(&mut self, cx: &mut Context<Self>) {
        self.folder_watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                let Ok((path, generation)) =
                    this.update(cx, |this, _| (this.current.clone(), this.generation))
                else {
                    break;
                };
                let Some(path) = path else {
                    continue;
                };
                let worker = cx
                    .background_executor()
                    .spawn(async move { folder::scan(&path) });
                if let Ok(files) = worker.await
                    && this
                        .update(cx, |this, cx| {
                            if this.generation == generation && this.files != files {
                                this.files = files;
                                cx.notify();
                            }
                        })
                        .is_err()
                {
                    break;
                }
            }
        }));
    }
    pub(crate) fn home(&mut self, cx: &mut Context<Self>) {
        self.recent_files_visible = false;
        self.settings_visible = false;
        self.clear_document_selection();
        self.save_position();
        self.search.cancel();
        self.pages.clear();
        self.sheets.clear();
        self.format = None;
        for image in self.images.clear() {
            cx.drop_image(image, None);
        }
        self.generation += 1;
        self.load_task = None;
        self.loading = false;
        self.current = None;
        self.document = None;
        self.status = "Read only".into();
        cx.notify();
    }
    pub fn open_dialog(&mut self, cx: &mut Context<Self>) {
        let task = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open document".into()),
        });
        cx.spawn(async move |this, cx| match task.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.open_path(path, cx));
                }
            }
            Ok(Err(error)) => {
                let _ = this.update(cx, |this, cx| {
                    this.status = format!("Cannot open file picker: {error}");
                    cx.notify();
                });
            }
            _ => {}
        })
        .detach();
    }
    pub fn open_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.load_path(path, None, cx);
    }
    pub fn load_path(&mut self, path: PathBuf, delimiter: Option<u8>, cx: &mut Context<Self>) {
        self.recent_files_visible = false;
        self.settings_visible = false;
        self.clear_document_selection();
        self.save_position();
        self.search.cancel();
        self.generation += 1;
        let generation = self.generation;
        self.page = 0;
        self.page_input_page = None;
        self.page_width = 0;
        self.pending.clear();
        self.render_errors.clear();
        self.active_sheet = 0;
        self.column = 0;
        self.row = 0;
        self.grid_rows.clear();
        self.grid_pending = false;
        self.grid_error = None;
        self.loaded_columns = 0..0;
        self.grid_scroll = UniformListScrollHandle::new();
        self.selection = None;
        self.selected_text.clear();
        for image in self.images.clear() {
            cx.drop_image(image, None);
        }
        self.loading = true;
        self.document = None;
        self.pages.clear();
        self.sheets.clear();
        self.format = None;
        self.status = "Opening document…".into();
        self.current = Some(path.clone());
        let recent = self.history.entries.clone();
        let worker = cx.background_executor().spawn(async move {
            let started = std::time::Instant::now();
            let path = path.canonicalize()?;
            let mut document = OpenedDocument::open(&path, delimiter)?;
            let saved = recent.into_iter().find(|entry| entry.path == path);
            if let Some(saved) = &saved && document.format == Format::Excel {
                document.switch_sheet(saved.sheet.min(document.sheets().len().saturating_sub(1)))?;
            }
            let files = folder::scan(&path).unwrap_or_else(|error| { tracing::warn!(%error, "Folder navigation unavailable"); Vec::new() });
            tracing::info!(elapsed_ms = started.elapsed().as_millis() as u64, format = ?document.format, "Document opened");
            anyhow::Ok((document, path, files, saved))
        });
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok((document, path, files, saved)) => {
                        this.files = files;
                        this.pages = document.pages();
                        this.sheets = document.sheets();
                        this.format = Some(document.format);
                        this.active_sheet = document.active_sheet();
                        if let Some(saved) = saved {
                            this.page = saved.page.min(this.pages.len().saturating_sub(1));
                            this.zoom = if saved.zoom.is_finite() {
                                saved.zoom.clamp(0.25, 3.)
                            } else {
                                1.
                            };
                            this.fit = saved.fit.min(2);
                            if let Some(sheet) = this.sheets.get(this.active_sheet) {
                                this.row = saved.row.min(sheet.rows.saturating_sub(1));
                                this.column = saved.column.min(sheet.columns.saturating_sub(1));
                                this.grid_scroll
                                    .scroll_to_item(this.row, ScrollStrategy::Top);
                            }
                        }
                        this.page_list.reset(this.pages.len());
                        this.page_list.scroll_to_reveal_item(this.page);
                        this.page_list.set_scroll_handler(cx.listener(
                            |this, event: &ListScrollEvent, _, cx| {
                                this.page = event.visible_range.start;
                                cx.notify();
                            },
                        ));
                        this.status = "Read only".into();
                        if let Err(error) = this.history.touch(&path) {
                            tracing::warn!(%error, "History could not be saved");
                        }
                        this.current = Some(path);
                        this.document = Some(Arc::new(Mutex::new(document)));
                    }
                    Err(error) => {
                        this.status = format!(
                            "Cannot open document: {error:#}. Choose another file or retry."
                        );
                        tracing::warn!(%error, "Cannot open document");
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}
impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .id("viewer")
            .key_context(if self.settings_visible || self.pages.is_empty() {
                "DuxViewer"
            } else if self.arrow_page_navigation {
                "DuxViewer PaginatedDocument ArrowPageNavigation"
            } else {
                "DuxViewer PaginatedDocument"
            })
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Open, _, cx| this.open_dialog(cx)))
            .on_action(cx.listener(|this, _: &PreviousFile, _, cx| this.neighbor(-1, cx)))
            .on_action(cx.listener(|this, _: &NextFile, _, cx| this.neighbor(1, cx)))
            .on_action(cx.listener(|this, _: &Home, _, cx| this.home(cx)))
            .on_action(cx.listener(|this, _: &FitWidth, _, cx| {
                this.fit = 1;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &FitPage, _, cx| {
                this.fit = 2;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CopyFilePath, _, cx| {
                if let Some(path) = &this.current {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        path.to_string_lossy().into_owned(),
                    ));
                    this.status = "Document path copied".into();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &CopyLogPath, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    this.paths.logs.to_string_lossy().into_owned(),
                ));
                this.status = "Log directory path copied".into();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenLogs, _, cx| this.open_logs(cx)))
            .on_action(cx.listener(|_, _: &NextFocus, window, cx| {
                window.focus_next();
                cx.notify();
            }))
            .on_action(cx.listener(|_, _: &PreviousFocus, window, cx| {
                window.focus_prev();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| {
                if this.settings_visible {
                    this.settings_visible = false;
                    this.focus.focus(window);
                    cx.notify();
                    return;
                }
                this.document_selection = None;
                this.selecting_text = false;
                this.search.cancel();
                this.search_visible = false;
                this.focus.focus(window);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Quit, window, _| {
                this.save_position();
                window.remove_window();
            }))
            .on_action(cx.listener(|this, _: &Find, window, cx| {
                if this.settings_visible {
                    return;
                }
                this.search_visible = true;
                this.search
                    .query
                    .update(cx, |input, cx| input.focus(window, cx));
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NextResult, _, cx| this.search_result(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousResult, _, cx| this.search_result(-1, cx)))
            .on_action(cx.listener(|this, _: &PreviousPage, _, cx| this.move_page(-1, cx)))
            .on_action(cx.listener(|this, _: &NextPage, _, cx| this.move_page(1, cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom_by(1.25, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom_by(0.8, cx)))
            .on_action(cx.listener(|this, _: &CopySelection, _, cx| this.copy_selection(cx)))
            .on_action(cx.listener(|this, _: &SelectDocumentText, _, cx| {
                if let Some(page) = this.pages.len().checked_sub(1) {
                    use crate::core::document::text::{TextPosition, TextSelection};
                    this.document_selection = Some(TextSelection {
                        anchor: TextPosition { page: 0, offset: 0 },
                        head: TextPosition {
                            page,
                            offset: usize::MAX,
                        },
                    });
                    this.selecting_text = false;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &CellUp, _, cx| this.move_cell(-1, 0, false, cx)))
            .on_action(cx.listener(|this, _: &CellDown, _, cx| this.move_cell(1, 0, false, cx)))
            .on_action(cx.listener(|this, _: &CellLeft, _, cx| this.move_cell(0, -1, false, cx)))
            .on_action(cx.listener(|this, _: &CellRight, _, cx| this.move_cell(0, 1, false, cx)))
            .on_action(cx.listener(|this, _: &ExtendUp, _, cx| this.move_cell(-1, 0, true, cx)))
            .on_action(cx.listener(|this, _: &ExtendDown, _, cx| this.move_cell(1, 0, true, cx)))
            .on_action(cx.listener(|this, _: &ExtendLeft, _, cx| this.move_cell(0, -1, true, cx)))
            .on_action(cx.listener(|this, _: &ExtendRight, _, cx| this.move_cell(0, 1, true, cx)))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first() {
                    this.open_path(path.clone(), cx);
                }
            }))
            .text_size(px(14.))
            .flex()
            .overflow_hidden()
            .child(
                div()
                    .w_full()
                    .flex_none()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(self.menu_bar(cx))
                    .when(
                        !self.settings_visible && self.current.is_some(),
                        |content| content.child(self.toolbar(cx)),
                    )
                    .when(
                        !self.settings_visible && self.document.is_some() && self.search_visible,
                        |d| d.child(self.search_bar(cx)),
                    )
                    .when(!self.settings_visible && !self.pages.is_empty(), |this| {
                        this.child(self.reading_controls(window, cx))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .w_full()
                            .overflow_hidden()
                            .child(if self.settings_visible {
                                self.settings_panel(cx)
                            } else if self.loading {
                                div()
                    .p_8()
                    .child("Opening document… You can open another file while this finishes.")
                    .into_any_element()
                            } else if let Some(text) = self.search.page_text.clone() {
                                let html = format!(
                                    "<p>{}</p>",
                                    text.replace('&', "&amp;")
                                        .replace('<', "&lt;")
                                        .replace('>', "&gt;")
                                        .replace('\n', "<br>")
                                );
                                div()
                                    .id("page-text-pane")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .p_8()
                                    .bg(cx.theme().background)
                                    .child(
                                        gpui_component::text::TextView::html(
                                            "extracted-text",
                                            html,
                                            window,
                                            cx,
                                        )
                                        .selectable(true),
                                    )
                                    .into_any_element()
                            } else if !self.pages.is_empty() {
                                self.document_page(window, cx)
                            } else if !self.sheets.is_empty() {
                                self.spreadsheet_page(window, cx)
                            } else {
                                self.welcome(window, cx)
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .px(px(12.))
                            .py(px(6.))
                            .flex_none()
                            .text_size(px(12.))
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(
                                div()
                                    .id("status-message")
                                    .flex_1()
                                    .min_w_0()
                                    .max_h(px(100.))
                                    .overflow_y_scroll()
                                    .child(self.status.clone()),
                            )
                            .child(
                                Button::new("open-logs")
                                    .ghost()
                                    .small()
                                    .label("Logs folder")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_logs(cx))),
                            )
                            .child(
                                Button::new("copy-log-path")
                                    .ghost()
                                    .small()
                                    .label("Copy log path")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            this.paths.logs.to_string_lossy().into_owned(),
                                        ));
                                        this.status = "Log directory path copied".into();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("copy-file-path")
                                    .ghost()
                                    .small()
                                    .label("Copy file path")
                                    .disabled(self.current.is_none())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(path) = &this.current {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                path.to_string_lossy().into_owned(),
                                            ));
                                            this.status = "Document path copied".into();
                                            cx.notify();
                                        }
                                    })),
                            ),
                    ),
            )
    }
}

impl Viewer {
    pub fn save_position(&mut self) {
        if self.loading || self.document.is_none() {
            return;
        }
        if let Some(path) = &self.current
            && let Some(entry) = self
                .history
                .entries
                .iter_mut()
                .find(|entry| &entry.path == path)
        {
            entry.page = self.page;
            entry.sheet = self.active_sheet;
            entry.row = self.row;
            entry.column = self.column;
            entry.zoom = self.zoom;
            entry.fit = self.fit;
            if let Err(error) = self.history.save() {
                tracing::warn!(%error, "Reading position could not be saved");
            }
        }
    }
}
impl Drop for Viewer {
    fn drop(&mut self) {
        self.save_position();
        self.search.cancel();
    }
}

impl Viewer {
    fn open_logs(&mut self, cx: &mut Context<Self>) {
        let path = self.paths.logs.clone();
        let worker = cx.background_executor().spawn(async move {
            std::fs::create_dir_all(&path)?;
            open::that(path)
        });
        cx.spawn(async move |this, cx| {
            if let Err(error) = worker.await {
                let _ = this.update(cx, |this, cx| {
                    this.status =
                        format!("Cannot open logs folder: {error}. Use Copy log path instead.");
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn menu_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let viewer = cx.entity().downgrade();
        let recent_files: Vec<_> = self
            .history
            .entries
            .iter()
            .take(crate::core::services::history::MAX_RECENT)
            .map(|entry| entry.path.clone())
            .collect();
        let file_focus = self.focus.clone();
        let recent_focus = self.focus.clone();
        let view_focus = self.focus.clone();
        let theme_viewer = cx.entity().downgrade();
        let help_focus = self.focus.clone();
        let has_file = self.current.is_some();
        let has_document = !self.settings_visible && self.document.is_some();
        let has_pages = !self.settings_visible && !self.pages.is_empty();
        let bar = div()
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(12.))
            .py(px(8.))
            .bg(cx.theme().muted)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(branding::duck(24.))
            .child(
                Button::new("file-menu")
                    .ghost()
                    .small()
                    .label("File ▾")
                    .dropdown_menu(move |menu, _, _| {
                        menu.action_context(file_focus.clone())
                            .menu("Open document…", Box::new(Open))
                            .menu("Home", Box::new(Home))
                            .menu_with_disabled("Copy file path", Box::new(CopyFilePath), !has_file)
                            .separator()
                            .menu("Quit", Box::new(Quit))
                    }),
            )
            .child(
                Button::new("recent-menu")
                    .ghost()
                    .small()
                    .label("Recent ▾")
                    .dropdown_menu(move |menu, _, _| {
                        let mut menu = menu.action_context(recent_focus.clone());
                        if recent_files.is_empty() {
                            return menu.label("No recent files yet");
                        }
                        for path in &recent_files {
                            let name = path
                                .file_name()
                                .unwrap_or(path.as_os_str())
                                .to_string_lossy()
                                .into_owned();
                            let path = path.clone();
                            let viewer = viewer.clone();
                            menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                                let _ =
                                    viewer.update(cx, |this, cx| this.open_path(path.clone(), cx));
                            }));
                        }
                        menu
                    }),
            )
            .child(
                Button::new("view-menu")
                    .ghost()
                    .small()
                    .label("View ▾")
                    .dropdown_menu(move |menu, window, cx| {
                        let viewer = theme_viewer.clone();
                        menu.action_context(view_focus.clone())
                            .menu_with_disabled("Find text…", Box::new(Find), !has_document)
                            .separator()
                            .menu_with_disabled("Zoom in", Box::new(ZoomIn), !has_pages)
                            .menu_with_disabled("Zoom out", Box::new(ZoomOut), !has_pages)
                            .menu_with_disabled("Fit width", Box::new(FitWidth), !has_pages)
                            .menu_with_disabled("Fit page", Box::new(FitPage), !has_pages)
                            .separator()
                            .submenu("Theme ›", window, cx, move |mut menu, _, cx| {
                                for choice in BUNDLED_THEMES {
                                    let config = choice.config();
                                    let current = cx.theme().theme_name() == &config.name;
                                    let label = if current {
                                        format!("{} (current)", config.name).into()
                                    } else {
                                        config.name.clone()
                                    };
                                    let viewer = viewer.clone();
                                    menu = menu.item(PopupMenuItem::new(label).on_click(
                                        move |_, window, cx| {
                                            let _ = viewer.update(cx, |this, cx| {
                                                BundledTheme::apply(&config, Some(window), cx);
                                                if let Err(error) = choice.save(&this.paths.config) {
                                                    tracing::warn!(%error, "Cannot save theme preference");
                                                    this.status = "Theme changed for this session. The preference could not be saved.".into();
                                                }
                                                cx.notify();
                                            });
                                        },
                                    ));
                                }
                                menu
                            })
                    }),
            )
            .child(
                Button::new("help-menu")
                    .ghost()
                    .small()
                    .label("Help ▾")
                    .dropdown_menu(move |menu, _, _| {
                        menu.action_context(help_focus.clone())
                            .menu("Open logs folder", Box::new(OpenLogs))
                            .menu("Copy log path", Box::new(CopyLogPath))
                    }),
            )
            .child(
                Button::new("reader-tab")
                    .ghost()
                    .small()
                    .label("Reader")
                    .selected(!self.settings_visible)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.settings_visible = false;
                        this.focus.focus(window);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("settings-tab")
                    .ghost()
                    .small()
                    .label("Settings")
                    .selected(self.settings_visible)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.settings_visible = true;
                        this.focus.focus(window);
                        cx.notify();
                    })),
            );
        #[cfg(feature = "dev-build")]
        let bar = bar.child(
            div()
                .min_w_0()
                .truncate()
                .rounded(px(4.))
                .px(px(8.))
                .py(px(3.))
                .text_size(px(12.))
                .bg(rgb(0xffdf84))
                .text_color(rgb(0x302200))
                .child(concat!("DEV · ", env!("DUXVIEWER_DEV_BRANCH"))),
        );
        bar.into_any_element()
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let position = self
            .current
            .as_ref()
            .and_then(|path| self.files.iter().position(|p| p == path));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(16.))
            .py(px(10.))
            .bg(cx.theme().background)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("open")
                    .ghost()
                    .small()
                    .label("Open")
                    .on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx))),
            )
            .child(
                Button::new("previous-file")
                    .ghost()
                    .small()
                    .label("‹")
                    .tooltip("Previous file")
                    .disabled(position.is_none_or(|i| i == 0))
                    .on_click(cx.listener(|this, _, _, cx| this.neighbor(-1, cx))),
            )
            .child(
                Button::new("next-file")
                    .ghost()
                    .small()
                    .label("›")
                    .tooltip("Next file")
                    .disabled(position.is_none_or(|i| i + 1 >= self.files.len()))
                    .on_click(cx.listener(|this, _, _, cx| this.neighbor(1, cx))),
            )
            .child(
                div().flex_1().min_w_0().truncate().child(
                    self.current
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|| "DuxViewer".into()),
                ),
            )
            .child(
                Button::new("toggle-search")
                    .ghost()
                    .small()
                    .label("Find")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.search_visible = !this.search_visible;
                        if !this.search_visible {
                            this.focus.focus(window);
                        }
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}

pub fn run(initial_path: Option<PathBuf>) {
    let paths = match AppPaths::discover() {
        Ok(paths) => paths,
        Err(error) => {
            tracing::error!(%error, "Application directories unavailable");
            return;
        }
    };
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            cx.bind_keys([
                KeyBinding::new("tab", NextFocus, Some("DuxViewer")),
                KeyBinding::new("shift-tab", PreviousFocus, Some("DuxViewer")),
            ]);
            cx.bind_keys([
                KeyBinding::new("escape", Dismiss, Some("DuxViewer")),
                KeyBinding::new("ctrl-q", Quit, Some("DuxViewer")),
            ]);
            cx.bind_keys([
                KeyBinding::new("ctrl-f", Find, Some("DuxViewer")),
                KeyBinding::new("f3", NextResult, Some("DuxViewer")),
                KeyBinding::new("shift-f3", PreviousResult, Some("DuxViewer")),
            ]);
            cx.bind_keys([
                KeyBinding::new("ctrl-o", Open, Some("DuxViewer")),
                KeyBinding::new("alt-left", PreviousFile, Some("DuxViewer")),
                KeyBinding::new("alt-right", NextFile, Some("DuxViewer")),
                KeyBinding::new("ctrl-h", Home, Some("DuxViewer")),
            ]);
            cx.bind_keys([
                KeyBinding::new("pageup", PreviousPage, Some("PaginatedDocument && !Input")),
                KeyBinding::new("pagedown", NextPage, Some("PaginatedDocument && !Input")),
            ]);
            let zoom_context = Some("PaginatedDocument && !Input");
            cx.bind_keys([
                KeyBinding::new("ctrl-=", ZoomIn, zoom_context),
                KeyBinding::new("ctrl-+", ZoomIn, zoom_context),
                KeyBinding::new("ctrl-shift-=", ZoomIn, zoom_context),
                KeyBinding::new("ctrl-shift-+", ZoomIn, zoom_context),
                KeyBinding::new("ctrl-add", ZoomIn, zoom_context),
                KeyBinding::new("ctrl--", ZoomOut, zoom_context),
                KeyBinding::new("ctrl-subtract", ZoomOut, zoom_context),
            ]);
            cx.bind_keys([
                KeyBinding::new("ctrl-c", CopySelection, Some("DuxViewer")),
                KeyBinding::new("ctrl-a", SelectDocumentText, Some("DuxViewer")),
                KeyBinding::new("up", CellUp, Some("DuxViewer")),
                KeyBinding::new("down", CellDown, Some("DuxViewer")),
                KeyBinding::new("left", CellLeft, Some("DuxViewer && !PaginatedDocument")),
                KeyBinding::new("right", CellRight, Some("DuxViewer && !PaginatedDocument")),
                KeyBinding::new("left", PreviousPage, Some("ArrowPageNavigation && !Input")),
                KeyBinding::new("right", NextPage, Some("ArrowPageNavigation && !Input")),
                KeyBinding::new("shift-up", ExtendUp, Some("DuxViewer")),
                KeyBinding::new("shift-down", ExtendDown, Some("DuxViewer")),
                KeyBinding::new("shift-left", ExtendLeft, Some("DuxViewer")),
                KeyBinding::new("shift-right", ExtendRight, Some("DuxViewer")),
            ]);
            let appearance = BundledTheme::load(&paths.config).config();
            BundledTheme::apply(&appearance, None, cx);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1100.), px(800.)), cx);
            if let Err(error) = cx.open_window(
                WindowOptions {
                    app_id: Some("dev.duxviewer.DuxViewer".into()),
                    window_min_size: Some(size(px(680.), px(480.))),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("DuxViewer".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |window, cx| {
                    window.set_window_title("DuxViewer");
                    let viewer = cx.new(|cx| {
                        let mut viewer = Viewer::new(paths, window, cx);
                        if let Some(path) = initial_path {
                            viewer.open_path(path, cx);
                        }
                        viewer
                    });
                    viewer.update(cx, |viewer, cx| {
                        viewer.focus.focus(window);
                        viewer.watch_folder(cx);
                    });
                    cx.new(|cx| Root::new(viewer, window, cx))
                },
            ) {
                tracing::error!(%error, "Cannot open application window");
                cx.quit();
            }
            if let Ok(milliseconds) = std::env::var("DUXVIEWER_SMOKE_MS")
                .unwrap_or_default()
                .parse::<u64>()
            {
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(milliseconds))
                        .await;
                    let _ = cx.update(|cx| cx.quit());
                })
                .detach();
            }
            cx.activate(true);
        });
}
