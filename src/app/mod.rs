use crate::core::document::opened::OpenedDocument;
use crate::core::document::{Format, PageSize, Sheet};
use crate::core::services::folder;
use crate::core::services::{
    history::{Bookmark, History, HistoryScope, ReadingPosition},
    paths::AppPaths,
};
use crate::pages::document::{DocumentScroll, PageRenderKey};
use crate::pages::spreadsheet::SpreadsheetScroll;
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{ContextMenuExt, DropdownMenu, PopupMenuItem};
use gpui_component::notification::Notification;
use gpui_component::scroll::ScrollableElement;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme, Root, WindowExt};
use gpui_component::{
    Disableable, Icon, Selectable, Sizable,
    button::{Button, ButtonVariants},
};
use std::sync::{Arc, Mutex};
mod bookmarks;
pub mod branding;
mod files;
mod search;
pub(crate) mod settings;
mod shortcuts;
mod tabs;
mod theme;
mod window_state;
use crate::core::document::opened::OpenMode;
use files::{FilesPathInput, FilesSidebar};
use search::SearchUi;
use settings::{HistoryPreferences, OpenDestination, Preferences, ReadingPreferences, ZoomMode};
use std::{borrow::Cow, path::PathBuf};
use tabs::{DocumentTabs, Reader};
use theme::{BUNDLED_THEMES, BundledTheme};

struct Assets;
struct DocumentNotice;
const MIN_DOCUMENT_TOOLBAR_WIDTH: Pixels = px(640.);
const TIGHT_DOCUMENT_TOOLBAR_WIDTH: Pixels = px(700.);
const APP_ASSETS: &[(&str, &[u8])] = &[
    ("duck.svg", include_bytes!("../../assets/duck.svg")),
    (
        "icons/folder-back.svg",
        include_bytes!("../../assets/icons/folder-back.svg"),
    ),
    (
        "icons/folder-forward.svg",
        include_bytes!("../../assets/icons/folder-forward.svg"),
    ),
    (
        "icons/close.svg",
        include_bytes!("../../assets/icons/close.svg"),
    ),
    (
        "icons/arrow-up.svg",
        include_bytes!("../../assets/icons/arrow-up.svg"),
    ),
    (
        "icons/file.svg",
        include_bytes!("../../assets/icons/file.svg"),
    ),
    (
        "icons/folder.svg",
        include_bytes!("../../assets/icons/folder.svg"),
    ),
    (
        "icons/folder-open.svg",
        include_bytes!("../../assets/icons/folder-open.svg"),
    ),
    (
        "icons/arrow-left.svg",
        include_bytes!("../../assets/icons/arrow-left.svg"),
    ),
    (
        "icons/arrow-right.svg",
        include_bytes!("../../assets/icons/arrow-right.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../../assets/icons/check.svg"),
    ),
    (
        "icons/fit-width.svg",
        include_bytes!("../../assets/icons/fit-width.svg"),
    ),
    (
        "icons/fit-page.svg",
        include_bytes!("../../assets/icons/fit-page.svg"),
    ),
    (
        "icons/search.svg",
        include_bytes!("../../assets/icons/search.svg"),
    ),
];

fn toolbar_icon_button(
    id: &'static str,
    icon: &'static str,
    tooltip: impl Into<SharedString>,
) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .size(px(28.))
        .p_0()
        .tooltip(tooltip)
        .child(Icon::empty().path(icon).size(px(21.)))
}

actions!(
    duxviewer,
    [
        Open,
        ToggleFilesSidebar,
        CloseTab,
        FocusFilesPath,
        ClearRecentFiles,
        ClearReadingPositions,
        ClearSessionHistory,
        ToggleBookmark,
        PreviousFile,
        NextFile,
        Home,
        PreviousPage,
        NextPage,
        ScrollUp,
        ScrollDown,
        ZoomIn,
        ZoomOut,
        ToggleFullscreen,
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
        Ok(APP_ASSETS
            .iter()
            .find_map(|&(name, bytes)| (name == path).then_some(Cow::Borrowed(bytes))))
    }
    fn list(&self, prefix: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(APP_ASSETS
            .iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .map(|&(name, _)| name.into())
            .collect())
    }
}

pub struct Viewer {
    pub history: History,
    pub(crate) reader: Reader,
    tabs: DocumentTabs,
    history_finished: bool,
    restore_queue: Vec<PathBuf>,
    restoring_session: bool,
    show_welcome: bool,
    pub paths: AppPaths,
    window: AnyWindowHandle,
    pub loading: bool,
    pub generation: u64,
    pub(crate) markdown_zoom: f32,
    load_task: Option<Task<()>>,
    folder_watch: Option<Task<()>>,
    files_sidebar: FilesSidebar,
    files_path: FilesPathInput,
    pub focus: FocusHandle,
    pub images: crate::core::cache::ByteCache<PageRenderKey, crate::pages::document::RenderedPage>,
    #[cfg(feature = "flag")]
    pub(crate) linked_page_preview: Option<usize>,
    pub(crate) hovered_page_link: Option<crate::pages::document::HoveredPageLink>,
    pub pending: std::collections::HashSet<PageRenderKey>,
    pub render_errors: std::collections::HashMap<PageRenderKey, String>,
    pub page_input: Entity<InputState>,
    page_input_page: Option<usize>,
    pub cell_input: Entity<InputState>,
    pub page_text: crate::core::cache::ByteCache<usize, Arc<crate::core::document::text::PageText>>,
    pub text_pending: std::collections::HashSet<usize>,
    pub text_errors: std::collections::HashMap<usize, String>,
    pub search: SearchUi,
    preferences: Preferences,
}
impl Viewer {
    fn new(
        paths: AppPaths,
        preferences: Preferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let viewer = Self {
            reader: Reader::default(),
            tabs: DocumentTabs::default(),
            show_welcome: preferences.startup.show_welcome,
            preferences,
            history: History::load(&paths.state),
            history_finished: false,
            restore_queue: Vec::new(),
            restoring_session: false,
            paths,
            loading: false,
            generation: 0,
            markdown_zoom: 1.0,
            load_task: None,
            folder_watch: None,
            files_sidebar: FilesSidebar::default(),
            files_path: FilesPathInput::new(window, cx),
            focus: cx.focus_handle(),
            images: crate::core::cache::ByteCache::new(96 * 1024 * 1024),
            #[cfg(feature = "flag")]
            linked_page_preview: None,
            hovered_page_link: None,
            pending: Default::default(),
            render_errors: Default::default(),
            page_input: cx.new(|cx| InputState::new(window, cx).placeholder("Page #")),
            page_input_page: None,
            cell_input: cx.new(|cx| InputState::new(window, cx).placeholder("A1")),
            page_text: crate::core::cache::ByteCache::new(16 * 1024 * 1024),
            text_pending: Default::default(),
            text_errors: Default::default(),
            search: SearchUi::new(window, cx),
            window: window.window_handle(),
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
        if self.reader.text_reader.is_some() {
            self.move_text_page(delta, cx);
            return;
        }
        if let Some(page) = self
            .reader
            .page
            .checked_add_signed(delta)
            .filter(|p| *p < self.reader.pages.len())
        {
            self.navigate_document_page(page, None, cx);
        }
    }
    fn scroll_document(&mut self, distance: Pixels, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        if self.reader.text_preview.is_some() {
            let distance = distance * self.reading_prefs().scroll_factor();
            let offset = self.reader.text_scroll.offset();
            let y = (offset.y - distance)
                .min(px(0.))
                .max(-self.reader.text_scroll.max_offset().height);
            self.reader.text_scroll.set_offset(point(offset.x, y));
        } else if !self.reader.pages.is_empty() {
            self.scroll_paginated(distance, false, cx);
        }
        cx.notify();
    }
    pub fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.set_zoom(self.effective_document_zoom() * factor, cx);
    }
    fn set_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        let zoom = zoom.clamp(0.25, 3.0);
        if self
            .reader
            .text_reader
            .as_ref()
            .is_some_and(|reader| reader.is_markdown())
        {
            self.markdown_zoom = zoom;
        } else {
            self.reader.fit = ZoomMode::Custom;
            self.reader.zoom = zoom;
        }
        cx.notify();
    }
    fn set_fit(&mut self, fit: ZoomMode, cx: &mut Context<Self>) {
        self.reader.fit = fit;
        cx.notify();
    }
    fn jump_page(&mut self, cx: &mut Context<Self>) {
        match self.page_input.read(cx).value().trim().parse::<usize>() {
            Ok(page) if page > 0 && page <= self.reader.pages.len() => {
                self.navigate_document_page(page - 1, None, cx);
            }
            _ => self.show_notice(
                format!("Enter a page from 1 to {}.", self.reader.pages.len()),
                cx,
            ),
        }
        cx.notify();
    }
    fn go_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.reader.page = page;
        self.reader.page_list.scroll_to(ListOffset {
            item_ix: page,
            offset_in_item: px(0.),
        });
        cx.notify();
    }
    fn page_and_zoom_controls(
        &mut self,
        toolbar_width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.page_input_page != Some(self.reader.page) {
            self.page_input.update(cx, |input, cx| {
                input.set_value((self.reader.page + 1).to_string(), window, cx);
            });
            self.page_input_page = Some(self.reader.page);
        }
        let viewer = cx.entity().downgrade();
        let zoom_focus = self.focus.clone();
        let zoom_label = match self.reader.fit {
            ZoomMode::FitWidth => "Fit width".to_owned(),
            ZoomMode::FitPage => "Fit page".to_owned(),
            ZoomMode::ActualSize => "Actual size".to_owned(),
            ZoomMode::Custom => format!("{:.0}%", self.reader.zoom * 100.),
        };
        let compact = toolbar_width < px(900.);
        let tight = toolbar_width < TIGHT_DOCUMENT_TOOLBAR_WIDTH;
        let icon_size = px(if tight { 24. } else { 28. });

        div()
            .flex()
            .items_center()
            .flex_none()
            .gap(px(if tight {
                2.
            } else if compact {
                3.
            } else {
                6.
            }))
            .child(
                toolbar_icon_button("previous-page", "icons/arrow-left.svg", "Previous page")
                    .size(icon_size)
                    .disabled(self.reader.page == 0)
                    .on_click(cx.listener(|this, _, _, cx| this.move_page(-1, cx))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .pr_2()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().secondary)
                    .child(
                        div().w(px(if compact { 40. } else { 48. })).child(
                            Input::new(&self.page_input)
                                .small()
                                .bg(cx.theme().secondary),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .child(format!("/ {}", self.reader.pages.len())),
                    ),
            )
            .child(
                toolbar_icon_button("next-page", "icons/arrow-right.svg", "Next page")
                    .size(icon_size)
                    .disabled(self.reader.page + 1 >= self.reader.pages.len())
                    .on_click(cx.listener(|this, _, _, cx| this.move_page(1, cx))),
            )
            .child(div().w(px(1.)).h(px(18.)).bg(cx.theme().border))
            .child(
                Button::new("zoom-out")
                    .ghost()
                    .small()
                    .w(icon_size)
                    .px_0()
                    .label("−")
                    .tooltip("Zoom out")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1. / 1.25, cx))),
            )
            .child(
                Button::new("zoom-level")
                    .small()
                    .compact()
                    .w(px(if self.reader.fit == ZoomMode::ActualSize {
                        96.
                    } else if compact {
                        76.
                    } else {
                        84.
                    }))
                    .label(format!("{zoom_label} ▾"))
                    .tooltip("Zoom level")
                    .dropdown_menu(move |menu, _, _| {
                        let actual_size_viewer = viewer.clone();
                        let mut menu = menu
                            .action_context(zoom_focus.clone())
                            .item(PopupMenuItem::new("Actual size").on_click(
                                move |_, window, cx| {
                                    let _ = actual_size_viewer.update(cx, |this, cx| {
                                        this.focus.focus(window);
                                        this.set_fit(ZoomMode::ActualSize, cx);
                                    });
                                },
                            ))
                            .separator();
                        for percent in [25, 50, 75, 100, 125, 150, 200, 300] {
                            let viewer = viewer.clone();
                            menu = menu.item(PopupMenuItem::new(format!("{percent}%")).on_click(
                                move |_, window, cx| {
                                    let _ = viewer.update(cx, |this, cx| {
                                        this.focus.focus(window);
                                        this.set_zoom(percent as f32 / 100., cx);
                                    });
                                },
                            ));
                        }
                        menu
                    }),
            )
            .child(
                Button::new("zoom-in")
                    .ghost()
                    .small()
                    .w(icon_size)
                    .px_0()
                    .label("+")
                    .tooltip("Zoom in")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1.25, cx))),
            )
            .child(
                toolbar_icon_button("fit-width", "icons/fit-width.svg", "Fit width")
                    .size(icon_size)
                    .selected(self.reader.fit == ZoomMode::FitWidth)
                    .on_click(cx.listener(|this, _, _, cx| this.set_fit(ZoomMode::FitWidth, cx))),
            )
            .child(
                toolbar_icon_button("fit-page", "icons/fit-page.svg", "Fit page")
                    .size(icon_size)
                    .selected(self.reader.fit == ZoomMode::FitPage)
                    .on_click(cx.listener(|this, _, _, cx| this.set_fit(ZoomMode::FitPage, cx))),
            )
            .into_any_element()
    }
    pub(crate) fn home(&mut self, cx: &mut Context<Self>) {
        #[cfg(feature = "flag")]
        {
            self.linked_page_preview = None;
        }
        self.hovered_page_link = None;
        self.cancel_session_restore();
        self.show_welcome = true;
        self.park_reader();
        self.reset_reader_tasks(cx);
        self.files_sidebar.refresh_document_highlight();
        cx.notify();
    }
    pub fn open_dialog(&mut self, window: &Window, cx: &mut Context<Self>) {
        // GPUI's picker cannot specify a starting directory. Keep its default
        // behavior until there is a folder to pass to the native dialog.
        if let Some(directory) = self.files_sidebar.directory() {
            let picker = rfd::AsyncFileDialog::new()
                .set_parent(window)
                .set_title("Open File")
                .set_directory(directory)
                .pick_file();
            cx.spawn(async move |this, cx| {
                if let Some(file) = picker.await {
                    let _ = this.update(cx, |this, cx| this.open_path(file.path().into(), cx));
                }
            })
            .detach();
            return;
        }
        let task = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| match task.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.open_path(path, cx));
                }
            }
            Ok(Err(error)) => {
                let _ = this.update(cx, |this, cx| {
                    this.show_notice(format!("Cannot open file picker: {error}"), cx);
                });
            }
            _ => {}
        })
        .detach();
    }
    pub fn open_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.cancel_session_restore();
        match self.preferences.startup.open_in {
            OpenDestination::CurrentTab => self.load_path_as(path, None, OpenMode::Auto, true, cx),
            OpenDestination::NewTab => self.load_path_as(path, None, OpenMode::Auto, false, cx),
            OpenDestination::NewWindow => {
                let paths = self.paths.clone();
                if let Err(error) = open_viewer_window(
                    paths,
                    Some(LaunchTarget::Document(path, OpenMode::Auto)),
                    false,
                    cx,
                ) {
                    self.show_notice(format!("Cannot open a new window: {error:#}"), cx);
                }
            }
        }
    }

    pub(super) fn reload_with_delimiter(
        &mut self,
        path: PathBuf,
        delimiter: u8,
        cx: &mut Context<Self>,
    ) {
        self.cancel_session_restore();
        self.load_path_as(path, Some(delimiter), OpenMode::Auto, true, cx);
    }

    fn restore_next_document(&mut self, cx: &mut Context<Self>) {
        self.restoring_session = !self.restore_queue.is_empty();
        if let Some(path) = self.restore_queue.pop() {
            self.load_path_as(path, None, OpenMode::Auto, false, cx);
        }
    }

    fn cancel_session_restore(&mut self) {
        if std::mem::take(&mut self.restoring_session) {
            self.restore_queue.clear();
            self.load_task = None;
            self.loading = false;
        }
    }

    fn load_path_as(
        &mut self,
        path: PathBuf,
        delimiter: Option<u8>,
        mode: OpenMode,
        replace_tab: bool,
        cx: &mut Context<Self>,
    ) {
        self.load_document(path, delimiter, mode, replace_tab, None, cx);
    }

    fn load_document(
        &mut self,
        path: PathBuf,
        delimiter: Option<u8>,
        mode: OpenMode,
        replace_tab: bool,
        bookmark: Option<Bookmark>,
        cx: &mut Context<Self>,
    ) {
        let reuse_tab = bookmark.is_none() && delimiter.is_none() && matches!(mode, OpenMode::Auto);
        if reuse_tab && self.activate_tab(&path, cx) {
            self.restore_next_document(cx);
            return;
        }
        self.save_position();
        let private = self.preferences.history.private_reading
            || (delimiter.is_some() && self.reader.document_private);
        let reading = self.preferences.reading.clone();
        let remember_position = reading.remember_position;
        let bookmark = bookmark.filter(|_| !private);
        let bookmark_scroll = bookmark.as_ref().map(|bookmark| bookmark.scroll);
        let state = self.paths.state.clone();
        let generation = self.generation;
        let folder_revision = self.files_sidebar.revision;
        self.loading = true;
        let highlight_theme = cx.theme().highlight_theme.clone();
        let filename = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        let worker = cx.background_executor().spawn(async move {
            let started = std::time::Instant::now();
            let path = path.canonicalize()?;
            let mut document = OpenedDocument::open_as(&path, delimiter, mode)?;
            if let Some(bookmark) = &bookmark {
                anyhow::ensure!(
                    bookmark.position.page < document.pages().len(),
                    "The bookmarked page no longer exists"
                );
            }
            let history = (!private).then(|| History::load(&state));
            let saved = bookmark
                .map(|bookmark| bookmark.position)
                .or_else(|| history.as_ref().filter(|_| remember_position).and_then(|history| history.position(&path).cloned()));
            let revision = history.as_ref().map(History::position_revision);
            if let Some(saved) = &saved && document.format == Format::Excel {
                document.switch_sheet(saved.sheet.min(document.sheets().len().saturating_sub(1)))?;
            }
            let files = path.parent().and_then(|directory| {
                match folder::scan(directory, Some(&path)) {
                    Ok(contents) => Some(contents),
                    Err(error) => {
                        if !private {
                            tracing::warn!(%error, "Folder navigation unavailable");
                        }
                        None
                    }
                }
            });
            let text_reader = document
                .text_document_mut()
                .map(|text| crate::pages::text::TextReader::open(
                    text, saved.as_ref().map_or(0, |position| position.page), &highlight_theme,
                ))
                .transpose()?;
            tracing::info!(elapsed_ms = started.elapsed().as_millis() as u64, format = ?document.format, "Document opened");
            anyhow::Ok((document, path, files, saved, revision, text_reader))
        });
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok((document, path, files, saved, revision, text_reader)) => {
                        #[cfg(feature = "flag")]
                        {
                            this.linked_page_preview = None;
                        }
                        this.hovered_page_link = None;
                        if reuse_tab && this.activate_tab(&path, cx) {
                            this.restore_next_document(cx);
                            return;
                        }
                        this.start_reader(&path, replace_tab, cx);
                        if let Some(scroll) = bookmark_scroll {
                            this.reader.document_scroll.restore_bookmark(scroll);
                        }
                        this.reader.text_preview = document.plain_text().map(|text| {
                            if text.contents.is_empty() {
                                return "This file is empty.".into();
                            }
                            let fence = "~".repeat(
                                1 + text
                                    .contents
                                    .split(|ch| ch != '~')
                                    .map(str::len)
                                    .max()
                                    .unwrap_or(0)
                                    .max(2),
                            );
                            let header = match (document.format, text.truncated) {
                                (Format::Binary, true) => "Binary preview · first 4 KiB\n\n",
                                (Format::Binary, false) => "Binary preview\n\n",
                                (_, true) => "Plain-text preview · first 256 KiB\n\n",
                                _ => "",
                            };
                            format!("{header}{fence}\n{}\n{fence}", text.contents).into()
                        });
                        this.files_sidebar.document_opened(&path, files, folder_revision);
                        this.reader.pages = document.pages();
                        this.reader.sheets = document.sheets();
                        this.reader.format = Some(document.format);
                        this.markdown_zoom = 1.0;
                        this.reader.text_reader = text_reader;
                        this.reader.active_sheet = document.active_sheet();
                        (this.reader.fit, this.reader.zoom) = match (bookmark_scroll, saved.as_ref()) {
                            (Some(_), Some(saved)) => (ZoomMode::from_history(saved.fit), saved.zoom.clamp(0.25, 3.)),
                            _ => reading.opening_zoom(saved.as_ref()),
                        };
                        if let Some(saved) = saved {
                            this.reader.page = saved.page.min(this.reader.pages.len().saturating_sub(1));
                            if let Some(sheet) = this.reader.sheets.get(this.reader.active_sheet) {
                                this.reader.row = saved.row.min(sheet.rows.saturating_sub(1));
                                this.reader.spreadsheet_scroll
                                    .jump_to_column(saved.column.min(sheet.columns.saturating_sub(1)));
                                this.reader.grid_scroll
                                    .scroll_to_item(this.reader.row, ScrollStrategy::Top);
                            }
                        }
                        this.reader.page_list.reset(0);
                        this.reader.document_private = private;
                        this.reader.position_revision = revision;
                        if !private {
                            let preferences = &this.preferences.history;
                            let limit = preferences
                                .recent_enabled
                                .then_some(preferences.recent_limit);
                            if let Err(error) = this.history.touch(&path, limit) {
                                tracing::warn!(%error, "History could not be saved");
                            }
                        }
                        this.reader.current = Some(path);
                        this.reader.document = Some(Arc::new(Mutex::new(document)));
                    }
                    Err(error) if !this.restoring_session => {
                        this.show_document_error(format!("Cannot open {filename}: {error}."), cx);
                        if !private {
                            tracing::warn!(error = %format_args!("{error:#}"), "Cannot open document");
                        }
                    }
                    Err(_) => {}
                }
                this.restore_next_document(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }
}
impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_files_path(window, cx);
        self.sync_document_scroll();
        let reader_width = self.reader_pane_width(window);
        let toolbar_above_drawer = reader_width < MIN_DOCUMENT_TOOLBAR_WIDTH;
        let content = div()
            .relative()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .id("viewer")
            .key_context(if !self.reader.pages.is_empty() {
                "DuxViewer PaginatedDocument ScrollableDocument ZoomableDocument"
            } else if self
                .reader
                .text_reader
                .as_ref()
                .is_some_and(|reader| reader.is_markdown())
            {
                "DuxViewer ZoomableDocument"
            } else if self.reader.text_preview.is_some() {
                "DuxViewer ScrollableDocument"
            } else if !self.reader.sheets.is_empty() {
                "DuxViewer Spreadsheet"
            } else {
                "DuxViewer"
            })
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Open, window, cx| this.open_dialog(window, cx)))
            .on_action(
                cx.listener(|this, _: &ToggleFilesSidebar, window, cx| {
                    this.toggle_files(window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &CloseTab, _, cx| this.close_current_tab(cx)))
            .on_action(cx.listener(|this, _: &FocusFilesPath, window, cx| {
                this.focus_files_path(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ClearRecentFiles, _, cx| {
                this.clear_history(HistoryScope::Recent, cx)
            }))
            .on_action(cx.listener(|this, _: &ClearReadingPositions, _, cx| {
                this.clear_history(HistoryScope::Positions, cx)
            }))
            .on_action(cx.listener(|this, _: &ClearSessionHistory, _, cx| {
                this.clear_history(HistoryScope::Session, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleBookmark, _, cx| this.toggle_bookmark(cx)))
            .on_action(cx.listener(|this, _: &PreviousFile, _, cx| this.neighbor(-1, cx)))
            .on_action(cx.listener(|this, _: &NextFile, _, cx| this.neighbor(1, cx)))
            .on_action(cx.listener(|this, _: &Home, _, cx| this.home(cx)))
            .on_action(cx.listener(|_, _: &ToggleFullscreen, window, _| {
                window.toggle_fullscreen();
            }))
            .on_action(
                cx.listener(|this, _: &FitWidth, _, cx| this.set_fit(ZoomMode::FitWidth, cx)),
            )
            .on_action(cx.listener(|this, _: &FitPage, _, cx| this.set_fit(ZoomMode::FitPage, cx)))
            .on_action(cx.listener(|this, _: &CopyFilePath, _, cx| {
                if let Some(path) = &this.reader.current {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        path.to_string_lossy().into_owned(),
                    ));
                    this.show_notice("Document path copied", cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CopyLogPath, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    this.paths.logs.to_string_lossy().into_owned(),
                ));
                this.show_notice("Log directory path copied", cx);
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
                #[cfg(feature = "flag")]
                if this.linked_page_preview.take().is_some() {
                    cx.notify();
                    return;
                }
                this.hovered_page_link = None;
                this.reader.document_selection = None;
                this.reader.selecting_text = false;
                this.clear_search(window, cx);
            }))
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .on_action(cx.listener(|this, _: &Find, window, cx| this.open_search(window, cx)))
            .on_action(cx.listener(|this, _: &NextResult, _, cx| this.search_result(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousResult, _, cx| this.search_result(-1, cx)))
            .on_action(cx.listener(|this, _: &PreviousPage, _, cx| this.move_page(-1, cx)))
            .on_action(cx.listener(|this, _: &NextPage, _, cx| this.move_page(1, cx)))
            .on_action(cx.listener(|this, _: &ScrollUp, _, cx| this.scroll_document(px(-64.), cx)))
            .on_action(cx.listener(|this, _: &ScrollDown, _, cx| this.scroll_document(px(64.), cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom_by(1.25, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom_by(0.8, cx)))
            .on_action(cx.listener(|this, _: &CopySelection, _, cx| this.copy_selection(cx)))
            .on_action(cx.listener(|this, _: &SelectDocumentText, _, cx| {
                if let Some(page) = this.reader.pages.len().checked_sub(1) {
                    use crate::core::document::text::{TextPosition, TextSelection};
                    this.reader.document_selection = Some(TextSelection {
                        anchor: TextPosition { page: 0, offset: 0 },
                        head: TextPosition {
                            page,
                            offset: usize::MAX,
                        },
                    });
                    this.reader.selecting_text = false;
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
                    .children(self.document_tabs(cx))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .child(self.files_rail(cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h_0()
                                    .overflow_hidden()
                                    .when(
                                        self.reader.current.is_some() && toolbar_above_drawer,
                                        |content| {
                                            let width =
                                                window.viewport_size().width - files::RAIL_WIDTH;
                                            content.child(self.toolbar(width, window, cx))
                                        },
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_hidden()
                                            .children(self.files_drawer(window, cx))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .min_h_0()
                                                    .overflow_hidden()
                                                    .when(
                                                        self.reader.current.is_some()
                                                            && !toolbar_above_drawer,
                                                        |reader| {
                                                            reader.child(self.toolbar(
                                                                reader_width,
                                                                window,
                                                                cx,
                                                            ))
                                                        },
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_h_0()
                                                            .min_w_0()
                                                            .w_full()
                                                            .overflow_hidden()
                                                            .child(self.viewer_body(window, cx)),
                                                    ),
                                            ),
                                    ),
                            ),
                    ),
            );

        div()
            .relative()
            .size_full()
            .child(content)
            .children(Root::render_notification_layer(window, cx))
            .children(Root::render_dialog_layer(window, cx))
    }
}

impl Viewer {
    pub(crate) fn selection_context_menu(
        &self,
        content: impl ParentElement + Styled + IntoElement + 'static,
        enabled: bool,
    ) -> impl IntoElement {
        let focus = self.focus.clone();
        div()
            .id(("selection-context-menu", self.generation))
            .size_full()
            .child(content.context_menu(move |menu, _, _| {
                menu.action_context(focus.clone()).menu_with_enable(
                    "Copy",
                    Box::new(CopySelection),
                    enabled,
                )
            }))
    }

    fn viewer_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.loading {
            div()
                .p_8()
                .child("Opening document… You can open another file while this finishes.")
                .into_any_element()
        } else if self.reader.sheet_loading {
            div().p_8().child("Opening sheet…").into_any_element()
        } else if let Some(reader) = &self.reader.text_reader {
            self.text_reader(reader, window, cx)
        } else if let Some(text) = self.reader.text_preview.clone() {
            div()
                .id(("plain-text-scroll", self.reader.id))
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.reader.text_scroll)
                .p_4()
                .child(
                    TextView::markdown(("plain-text", self.reader.id), text, window, cx)
                        .selectable(true)
                        .h_auto(),
                )
                .vertical_scrollbar(&self.reader.text_scroll)
                .into_any_element()
        } else if !self.reader.pages.is_empty() {
            self.document_page(window, cx)
        } else if !self.reader.sheets.is_empty() {
            self.spreadsheet_page(window, cx)
        } else if self.show_welcome {
            self.welcome(window, cx)
        } else {
            div().size_full().into_any_element()
        }
    }

    pub(crate) fn show_notice(&self, message: impl Into<SharedString>, cx: &mut App) {
        let message = message.into();
        let handle = self.window;
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| window.push_notification(message, cx));
        });
    }

    fn show_document_error(&self, message: String, cx: &mut App) {
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                window.push_notification(Notification::error(message).id::<DocumentNotice>(), cx);
            });
        });
    }

    pub(crate) fn recent_files(&self) -> &[PathBuf] {
        if self.preferences.history.recent_enabled {
            let entries = self.history.recent();
            &entries[..entries.len().min(self.preferences.history.recent_limit)]
        } else {
            &[]
        }
    }

    pub(crate) fn clear_history(&mut self, scope: HistoryScope, cx: &mut Context<Self>) {
        match self.history.clear(scope) {
            Ok(()) => {
                if matches!(scope, HistoryScope::Positions | HistoryScope::Session) {
                    self.cancel_session_restore();
                }
                if matches!(scope, HistoryScope::Positions) {
                    self.disable_tab_history(false);
                    self.load_task = None;
                    self.loading = false;
                }
            }
            Err(error) => self.show_notice(format!("Cannot clear history: {error:#}"), cx),
        }
        cx.notify();
    }

    fn apply_history_preferences(
        &mut self,
        preferences: &HistoryPreferences,
        cx: &mut Context<Self>,
    ) {
        if preferences.private_reading && !self.preferences.history.private_reading {
            self.cancel_session_restore();
            self.disable_tab_history(true);
            self.load_task = None;
            self.loading = false;
        }
        if preferences.recent_limit != self.preferences.history.recent_limit
            && let Err(error) = self.history.trim_recent(preferences.recent_limit)
        {
            self.show_notice(format!("Cannot apply the recent-file limit: {error:#}"), cx);
        }
    }

    pub(crate) fn reading_prefs(&self) -> &ReadingPreferences {
        &self.preferences.reading
    }

    fn save_position(&mut self) {
        if !self.reading_prefs().remember_position
            || (self.reader.pages.is_empty()
                && self.reader.sheets.is_empty()
                && self.reader.text_reader.is_none())
        {
            return;
        }
        self.sync_document_scroll();
        if let (Some(path), Some(revision)) = (&self.reader.current, self.reader.position_revision)
        {
            let position = ReadingPosition {
                page: self
                    .reader
                    .text_reader
                    .as_ref()
                    .map_or(self.reader.page, |reader| reader.page()),
                sheet: self.reader.active_sheet,
                row: self.reader.row,
                column: self.reader.spreadsheet_scroll.first_column(),
                zoom: self.reader.zoom,
                fit: self.reader.fit.history_value(),
            };
            if let Err(error) = self.history.set_position(path, revision, position) {
                tracing::warn!(%error, "Reading position could not be saved");
            }
        }
    }

    fn remember_window(&self, window: &Window) {
        if self.preferences.startup.remember_window
            && let Err(error) = window_state::save(&self.paths.state, window)
        {
            tracing::warn!(%error, "Window bounds could not be saved");
        }
    }

    fn finish_history(&mut self) {
        if self.history_finished {
            return;
        }
        self.history_finished = true;
        if !self.preferences.history.clear_on_exit {
            self.save_position();
        }
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.finish_history();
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
                    this.show_notice(
                        format!("Cannot open logs folder: {error}. Use Copy log path instead."),
                        cx,
                    );
                });
            }
        })
        .detach();
    }

    fn menu_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let viewer = cx.entity().downgrade();
        let recent_files = self.recent_files().to_vec();
        let session_files = self.history.session().to_vec();
        let recent_enabled = self.preferences.history.recent_enabled;
        let private = self.preferences.history.private_reading;
        let has_recents = !self.history.recent().is_empty();
        let has_positions = self.history.has_positions();
        let has_session = !session_files.is_empty();
        let file_focus = self.focus.clone();
        let recent_focus = self.focus.clone();
        let view_focus = self.focus.clone();
        let theme_viewer = cx.entity().downgrade();
        let help_focus = self.focus.clone();
        let has_file = self.reader.current.is_some();
        let has_search = self.has_searchable_document();
        let has_pages = !self.reader.pages.is_empty();
        let bar = div()
            .w_full()
            .h(px(41.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .px_4()
            .bg(cx.theme().muted)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(branding::duck(20.))
                    .child(div().text_size(px(14.)).child("DuxViewer")),
            )
            .child(
                div()
                    .flex_none()
                    .mx_2()
                    .w(px(1.))
                    .h(px(20.))
                    .bg(cx.theme().border),
            )
            .child(
                Button::new("file-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("File")
                    .dropdown_menu(move |menu, _, _| {
                        let menu = menu.action_context(file_focus.clone())
                            .menu("Open…", Box::new(Open))
                            .menu_with_disabled("Close tab", Box::new(CloseTab), !has_file)
                            .menu("Home", Box::new(Home));
                        let menu = if has_file {
                            menu.menu("Copy file path", Box::new(CopyFilePath))
                        } else {
                            menu.label("Copy file path")
                        };
                        menu.separator().menu("Quit", Box::new(Quit))
                    }),
            )
            .child(
                Button::new("recent-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("Recent")
                    .dropdown_menu(move |menu, window, cx| {
                        let mut menu = menu.action_context(recent_focus.clone());
                        if recent_files.is_empty() {
                            menu = menu.label(if recent_enabled { "No recent files yet" } else { "Recent files are disabled" });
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
                        let viewer = viewer.clone();
                        let session_files = session_files.clone();
                        menu.separator()
                            .submenu("Session files", window, cx, move |mut menu, _, _| {
                                if session_files.is_empty() {
                                    return menu.label("No session files yet");
                                }
                                for path in &session_files {
                                    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
                                    let path = path.clone();
                                    let viewer = viewer.clone();
                                    menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                                        let _ = viewer.update(cx, |this, cx| this.open_path(path.clone(), cx));
                                    }));
                                }
                                menu
                            })
                            .separator()
                            .menu_with_disabled("Clear recent files", Box::new(ClearRecentFiles), !has_recents)
                            .menu_with_disabled("Clear saved reading positions", Box::new(ClearReadingPositions), !has_positions && !has_file)
                            .menu_with_disabled("Clear session history", Box::new(ClearSessionHistory), !has_session)
                    }),
            )
            .child(self.bookmarks_menu(cx))
            .child(
                Button::new("view-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("View")
                    .dropdown_menu(move |menu, window, cx| {
                        let viewer = theme_viewer.clone();
                        let fullscreen_label = if window.is_fullscreen() {
                            "Exit Fullscreen"
                        } else {
                            "Fullscreen"
                        };
                        menu.action_context(view_focus.clone())
                            .menu_with_disabled("Find text…", Box::new(Find), !has_search)
                            .separator()
                            .menu_with_disabled("Zoom in", Box::new(ZoomIn), !has_pages)
                            .menu_with_disabled("Zoom out", Box::new(ZoomOut), !has_pages)
                            .menu_with_disabled("Fit width", Box::new(FitWidth), !has_pages)
                            .menu_with_disabled("Fit page", Box::new(FitPage), !has_pages)
                            .separator()
                            .menu(fullscreen_label, Box::new(ToggleFullscreen))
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
                                                    this.show_notice("Theme changed for this session. The preference could not be saved.", cx);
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
                Button::new("settings-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("Settings")
                    .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
            )
            .child(
                Button::new("help-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("Help")
                    .dropdown_menu(move |menu, _, _| {
                        menu.action_context(help_focus.clone())
                            .menu("Open logs folder", Box::new(OpenLogs))
                            .menu("Copy log path", Box::new(CopyLogPath))
                    }),
            );
        let bar = bar.when(private, |bar| {
            bar.child(
                div()
                    .px_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Private reading"),
            )
        });
        #[cfg(feature = "dev-build")]
        let bar = {
            let branch = option_env!("DUXVIEWER_DEV_BRANCH").unwrap_or("local");
            let feature = option_env!("DUXVIEWER_DEV_FEATURE")
                .map(str::trim)
                .filter(|feature| !feature.is_empty());
            bar.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .pl_3()
                    .child(
                        Button::new("dev-banner")
                            .ghost()
                            .compact()
                            .small()
                            .max_w_full()
                            .cursor_pointer()
                            .tooltip("About this development build")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let message = match feature {
                                    Some(feature) => feature.to_owned(),
                                    None => format!("Development build for {branch}"),
                                };
                                this.show_notice(message, cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex_none()
                                            .px_2()
                                            .rounded(px(4.))
                                            .text_size(px(13.))
                                            .bg(cx.theme().warning)
                                            .text_color(cx.theme().warning_foreground)
                                            .child("DEV"),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(11.))
                                            .text_color(cx.theme().muted_foreground)
                                            .child(branch),
                                    ),
                            ),
                    ),
            )
        };
        bar.into_any_element()
    }

    fn toolbar(
        &mut self,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let previous_file = self.file_neighbor(-1).is_some();
        let next_file = self.file_neighbor(1).is_some();
        let filename = self
            .reader
            .current
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "DuxViewer".into());
        let has_pages = !self.reader.pages.is_empty();
        let show_search = self.has_searchable_document();
        let tight = width < TIGHT_DOCUMENT_TOOLBAR_WIDTH;

        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(41.))
            .gap(px(if tight { 4. } else { 8. }))
            .px(px(if tight { 8. } else { 16. }))
            .bg(cx.theme().background)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(show_search, |files| {
                        files.min_w(px(if tight { 110. } else { 132. }))
                    })
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px(280.))
                            .flex()
                            .items_center()
                            .child(
                                toolbar_icon_button(
                                    "previous-file",
                                    "icons/arrow-left.svg",
                                    "Previous file",
                                )
                                .disabled(!previous_file)
                                .on_click(cx.listener(|this, _, _, cx| this.neighbor(-1, cx))),
                            )
                            .child(
                                div()
                                    .id("toolbar-filename")
                                    .min_w_0()
                                    .truncate()
                                    .px_1()
                                    .text_size(px(13.))
                                    .tooltip({
                                        let filename = filename.clone();
                                        move |window, cx| {
                                            gpui_component::tooltip::Tooltip::new(filename.clone())
                                                .build(window, cx)
                                        }
                                    })
                                    .child(filename),
                            )
                            .child(
                                toolbar_icon_button(
                                    "next-file",
                                    "icons/arrow-right.svg",
                                    "Next file",
                                )
                                .disabled(!next_file)
                                .on_click(cx.listener(|this, _, _, cx| this.neighbor(1, cx))),
                            ),
                    ),
            )
            .when(has_pages, |toolbar| {
                toolbar.child(self.page_and_zoom_controls(width, window, cx))
            })
            .when(show_search, |toolbar| {
                let (search_width, search) = self.search_controls(width, cx);
                toolbar.child(
                    div()
                        .flex_1()
                        .min_w(search_width)
                        .flex()
                        .justify_end()
                        .child(search),
                )
            })
            .into_any_element()
    }
}

pub enum LaunchTarget {
    Document(PathBuf, OpenMode),
    Folder(PathBuf),
}

fn open_viewer_window(
    paths: AppPaths,
    target: Option<LaunchTarget>,
    startup: bool,
    cx: &mut App,
) -> anyhow::Result<()> {
    let preferences = cx.global::<Preferences>().clone();
    let bounds = (startup && preferences.startup.remember_window)
        .then(|| window_state::restore(&paths.state, cx))
        .flatten()
        .unwrap_or_else(|| Bounds::centered(None, size(px(1100.), px(800.)), cx));
    cx.open_window(
        WindowOptions {
            app_id: Some("dev.duxviewer.DuxViewer".into()),
            window_min_size: Some(size(window_state::MIN_WIDTH, window_state::MIN_HEIGHT)),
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
                let mut viewer = Viewer::new(paths, preferences, window, cx);
                cx.observe_global_in::<Preferences>(window, |viewer, window, cx| {
                    let preferences = cx.global::<Preferences>().clone();
                    let enable_window_restore = preferences.startup.remember_window
                        && !viewer.preferences.startup.remember_window;
                    viewer.apply_history_preferences(&preferences.history, cx);
                    viewer.preferences = preferences;
                    if enable_window_restore && window.is_window_active() {
                        viewer.remember_window(window);
                    }
                    cx.notify();
                })
                .detach();
                cx.observe_window_bounds(window, |viewer, window, _| {
                    if window.is_window_active() {
                        viewer.remember_window(window);
                    }
                })
                .detach();
                cx.observe_window_activation(window, |viewer, window, cx| {
                    if window.is_window_active() {
                        viewer.history = History::load(&viewer.paths.state);
                        viewer.remember_window(window);
                        cx.notify();
                    }
                })
                .detach();
                cx.on_app_quit(|viewer: &mut Viewer, _| {
                    viewer.finish_history();
                    std::future::ready(())
                })
                .detach();
                match target {
                    Some(LaunchTarget::Document(path, mode)) => {
                        viewer.load_path_as(path, None, mode, false, cx);
                    }
                    Some(LaunchTarget::Folder(path)) => {
                        viewer.browse_folder(path, None, cx);
                    }
                    None if startup
                        && viewer.preferences.startup.restore_session
                        && !viewer.preferences.history.private_reading
                        && !viewer.preferences.history.clear_on_exit =>
                    {
                        viewer.restore_queue = viewer.history.session().to_vec();
                        viewer.restore_next_document(cx);
                    }
                    None => {}
                }
                viewer
            });
            viewer.update(cx, |viewer, cx| {
                viewer.focus.focus(window);
                viewer.watch_folder(cx);
            });
            cx.new(|cx| Root::new(viewer, window, cx))
        },
    )?;
    Ok(())
}

pub fn run(target: Option<LaunchTarget>) {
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
            files::bind_path_keys(cx);
            cx.bind_keys([
                KeyBinding::new("tab", NextFocus, Some("DuxViewer")),
                KeyBinding::new("shift-tab", PreviousFocus, Some("DuxViewer")),
                KeyBinding::new("escape", Dismiss, Some("DuxViewer")),
            ]);
            let grid = Some("Spreadsheet && !Input");
            cx.bind_keys([
                KeyBinding::new("up", CellUp, grid),
                KeyBinding::new("down", CellDown, grid),
                KeyBinding::new("left", CellLeft, grid),
                KeyBinding::new("right", CellRight, grid),
                KeyBinding::new("shift-up", ExtendUp, grid),
                KeyBinding::new("shift-down", ExtendDown, grid),
                KeyBinding::new("shift-left", ExtendLeft, grid),
                KeyBinding::new("shift-right", ExtendRight, grid),
            ]);
            let preferences = Preferences::load(&paths.config);
            shortcuts::install(&preferences.shortcuts, cx);
            cx.set_global(preferences);
            let appearance = BundledTheme::load(&paths.config).config();
            BundledTheme::apply(&appearance, None, cx);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let state = paths.state.clone();
            cx.on_app_quit(move |cx| {
                if cx.global::<Preferences>().history.clear_on_exit
                    && let Err(error) = History::load(&state).clear_all()
                {
                    tracing::warn!(%error, "Document history could not be cleared on exit");
                }
                std::future::ready(())
            })
            .detach();
            if let Err(error) = open_viewer_window(paths, target, true, cx) {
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
