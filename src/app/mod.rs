use crate::core::document::opened::OpenedDocument;
use crate::core::document::{Format, PageSize, Sheet};
use crate::core::services::{
    history::{History, HistoryScope, ReadingPosition},
    paths::AppPaths,
};
use crate::pages::document::{DocumentScroll, PageRenderKey};
use crate::pages::spreadsheet::SpreadsheetScroll;
use gpui::{prelude::*, *};
use gpui_component::input::InputState;
use gpui_component::menu::ContextMenuExt;
use gpui_component::notification::Notification;
use gpui_component::scroll::ScrollableElement;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme, Root, WindowExt};
use gpui_component::{
    Icon, Selectable, Sizable,
    button::{Button, ButtonVariants},
};
use std::sync::{Arc, Mutex};
mod bookmarks;
pub mod branding;
mod files;
mod menu;
mod open_document;
mod search;
pub(crate) mod settings;
mod shortcuts;
mod startup;
mod tabs;
mod theme;
mod toolbar;
mod window_state;
use files::{FilesPathInput, FilesSidebar};
use search::SearchUi;
use settings::{HistoryPreferences, Preferences, ReadingPreferences, ZoomMode};
pub use startup::{LaunchTarget, run};
use std::path::PathBuf;
use tabs::{DocumentTabs, Reader};
use toolbar::{TIGHT_DOCUMENT_TOOLBAR_WIDTH, toolbar_icon_button};

struct DocumentNotice;
const MIN_DOCUMENT_TOOLBAR_WIDTH: Pixels = px(640.);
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
